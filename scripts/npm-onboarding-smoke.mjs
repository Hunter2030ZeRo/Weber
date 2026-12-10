import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { appendFile, mkdtemp, open, readFile, readdir, rename, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { npmCommand, root, runtimeExecutable, runtimePackageName, sdkPackageName, sdkScope, sdkVersion } from '../sdk/toolchain.mjs';

const execute = promisify(execFile);
const release = join(root, 'target/npm');
const metadata = JSON.parse(await readFile(join(release, 'release.json'), 'utf8'));
const work = await mkdtemp(join(root, 'target/npm-onboarding-'));
console.log(`Weber npm onboarding fixture: ${work}`);
const packages = new Map();
const hits = new Map();
for (const asset of metadata.packages) {
  const tarball = join(release, asset.file);
  const data = await readFile(tarball);
  assert.equal(createHash('sha256').update(data).digest('hex'), asset.sha256);
  assert.equal('sha512-' + createHash('sha512').update(data).digest('base64'), asset.integrity);
  const { stdout } = await execute('tar', ['-xOf', tarball, 'package/package.json']);
  packages.set(asset.name, { ...asset, tarball, manifest: JSON.parse(stdout) });
}
assert.ok(packages.has(`${sdkScope}/create-weber-app`) && packages.has(sdkPackageName) && packages.has(runtimePackageName));
const registry = createServer((request, reply) => {
  const path = decodeURIComponent(new URL(request.url, 'http://localhost').pathname);
  const name = path.slice(1);
  const asset = packages.get(name);
  if (asset) {
    const dist = { tarball: registryUrl + asset.file, integrity: asset.integrity };
    reply.setHeader('Content-Type', 'application/json');
    reply.end(JSON.stringify({ name, 'dist-tags': { latest: asset.version },
      versions: { [asset.version]: { ...asset.manifest, dist } } }));
    return;
  }
  const archive = [...packages.values()].find(item => item.file === name);
  if (!archive) { reply.writeHead(404).end(); return; }
  hits.set(archive.name, (hits.get(archive.name) ?? 0) + 1);
  reply.setHeader('Content-Length', archive.sizeBytes);
  createReadStream(archive.tarball).pipe(reply);
});
await new Promise(done => registry.listen(0, '127.0.0.1', done));
const registryUrl = `http://127.0.0.1:${registry.address().port}/`;

const project = join(work, 'new project');
const cache = join(work, 'Weber cache');
const npmrc = join(work, 'npmrc');
// Public npm serves the SDK and the dependency alias from the same registry.
await writeFile(npmrc, `${sdkScope}:registry=${registryUrl}\n@weber:registry=${registryUrl}\n`);
const env = { ...process.env, npm_config_userconfig: npmrc, npm_config_yes: 'true', npm_config_audit: 'false',
  npm_config_fund: 'false', npm_config_fetch_retries: '0', WEBER_CACHE_DIR: cache, XDG_DATA_HOME: join(work, 'data') };
delete env.WEBER_HOST;
delete env.WEBER_SDK_SPEC;
delete env.npm_config_offline;
let step = 0;

async function run(program, args, cwd, changes = {}, expected) {
  const logfile = join(work, `step-${++step}.log`);
  const log = await open(logfile, 'w');
  let failure;
  try {
    const child = spawn(program, args, { cwd, env: { ...env, ...changes }, stdio: ['ignore', log.fd, log.fd] });
    const timer = setTimeout(() => child.kill(), 50000);
    try {
      failure = await new Promise((done, reject) => {
        child.once('error', reject);
        child.once('close', (code, signal) => done(code === 0 ? undefined : code ?? signal));
      });
    } finally { clearTimeout(timer); }
  } finally { await log.close(); }
  const output = await readFile(logfile, 'utf8');
  if (expected) { assert.notEqual(failure, undefined, output); assert.match(output, expected); }
  else assert.equal(failure, undefined, output);
  return output;
}

const npm = (args, cwd = project, changes, expected) => run(...npmCommand(args), cwd, changes, expected);
const runtimeDirectory = join(cache, 'runtimes', sdkScope.slice(1), `${process.platform}-${process.arch}`, sdkVersion);
try {
  const defaultProject = join(work, 'default-app');
  const initializer = `${sdkScope}/weber-app@latest`;
  const expectedSdk = `npm:${sdkPackageName}@${sdkVersion}`;
  await npm(['create', initializer, defaultProject], work);
  const defaultPackage = JSON.parse(await readFile(join(defaultProject, 'package.json'), 'utf8'));
  assert.equal(defaultPackage.devDependencies['@weber/sdk'], expectedSdk);
  assert.ok(defaultPackage.dependencies['solid-js']);
  await npm(['create', initializer, project, '--', 'dom'], work);
  const pkg = JSON.parse(await readFile(join(project, 'package.json'), 'utf8'));
  assert.equal(pkg.devDependencies['@weber/sdk'], expectedSdk);
  await npm(['install', '--prefer-offline']);
  assert.equal(hits.get(runtimePackageName), undefined);
  await appendFile(join(project, 'src/main.ts'), String.raw`
import { closeWindow } from '@weber/sdk/window';
setTimeout(() => {
  const button = document.querySelector<HTMLButtonElement>('#add');
  if (!button) throw new Error('The generated DOM app did not mount');
  const host = window as unknown as { weberHostCall(message: string): void };
  host.weberHostCall(JSON.stringify({action:'telemetry', data:{stage:'npm-onboarding-ready'}}));
  closeWindow();
}, 250);
`);
  await npm(['run', 'check']);
  await npm(['run', 'build']);
  assert.equal(hits.get(runtimePackageName), undefined);
  const devTelemetry = join(work, 'dev.jsonl');
  const npmCache = join(work, 'fresh-npm-runtime-cache');
  assert.match(await npm(['run', 'dev'], project, { WEBER_TELEMETRY: devTelemetry, npm_config_cache: npmCache }), /Installing Weber runtime/);
  assert.match(await readFile(devTelemetry, 'utf8'), /npm-onboarding-ready/);
  assert.equal(hits.get(runtimePackageName), 1);
  assert.deepEqual(await readdir(resolve(runtimeDirectory, '..')), [sdkVersion]);

  const offline = { npm_config_offline: 'true' };
  assert.doesNotMatch(await npm(['run', 'start'], project, { ...offline, WEBER_TELEMETRY: join(work, 'start.jsonl') }), /Installing Weber runtime/);
  assert.match(await readFile(join(work, 'start.jsonl'), 'utf8'), /npm-onboarding-ready/);
  assert.doesNotMatch(await npm(['run', 'package'], project, offline), /Installing Weber runtime/);

  const relocated = join(work, 'relocated bundle');
  await rename(join(project, 'package'), relocated);
  const packagedRuntime = JSON.parse(await readFile(join(relocated, 'manifest.json'), 'utf8'));
  const packagedApp = JSON.parse(await readFile(join(relocated, 'application/app.json'), 'utf8'));
  assert.equal(packagedRuntime.applicationExecutable, `app-${packagedApp.id}`);
  const telemetry = join(work, 'packaged.jsonl');
  await run(join(relocated, packagedRuntime.applicationExecutable), [], work,
    { PATH: join(work, 'empty-path'), WEBER_CACHE_DIR: join(work, 'unused-cache'), WEBER_TELEMETRY: telemetry });
  assert.match(await readFile(telemetry, 'utf8'), /npm-onboarding-ready/);

  const cacheManifest = join(runtimeDirectory, 'manifest.json');
  const original = await readFile(cacheManifest, 'utf8');
  const corrupt = JSON.parse(original);
  corrupt.executableSha256 = '0'.repeat(64);
  await writeFile(cacheManifest, JSON.stringify(corrupt));
  try { await npm(['run', 'start'], project, offline, /Invalid Weber runtime cache.*Runtime file hash mismatch/); }
  finally { await writeFile(cacheManifest, original); }
  const overrideTelemetry = join(work, 'override.jsonl');
  await npm(['run', 'start'], project, { ...offline, WEBER_HOST: join(runtimeDirectory, runtimeExecutable()),
    WEBER_CACHE_DIR: join(work, 'absent-cache'), WEBER_TELEMETRY: overrideTelemetry });
  assert.match(await readFile(overrideTelemetry, 'utf8'), /npm-onboarding-ready/);
  assert.equal(hits.get(runtimePackageName), 1);

  const module = pathToFileURL(join(project, 'node_modules/@weber/sdk/runtime-install.mjs')).href;
  const raceCache = join(work, 'concurrent cache');
  const expectedRuntime = join(raceCache, 'runtimes', sdkScope.slice(1), `${process.platform}-${process.arch}`, sdkVersion);
  const install = () => run(process.execPath, ['--input-type=module', '-e',
    `import { host } from ${JSON.stringify(module)}; console.log(await host());`],
  project, { ...offline, npm_config_cache: npmCache, WEBER_CACHE_DIR: raceCache });
  for (const result of await Promise.all([install(), install()])) {
    assert.equal(result.trim().split('\n').at(-1), join(expectedRuntime, runtimeExecutable()));
  }
  assert.deepEqual(await readdir(resolve(expectedRuntime, '..')), [sdkVersion]);

  await writeFile(join(work, 'report.json'), JSON.stringify({ sdkVersion, passed: true, downloads: Object.fromEntries(hits),
    verified: ['npm create', 'runtime-free build', 'cold dev', 'offline start and package', 'relocation',
      'corrupt cache rejection', 'WEBER_HOST override', 'concurrent installation'] }, null, 2));
  console.log(`Weber npm onboarding passed: ${work}`);
} finally { await new Promise((done, reject) => registry.close(error => error ? reject(error) : done())); }
