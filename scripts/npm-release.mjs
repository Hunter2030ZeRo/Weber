// Build npm release artifacts without publishing them.
import { cp, mkdir, mkdtemp, open, readFile, rename, rm, writeFile, readdir } from 'node:fs/promises';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { basename, dirname, join, resolve } from 'node:path';
import { npmCommand, root, runtimeExecutable, runtimePackageName, runtimeTargetArch, runtimeTargetOs, sdkPackageName, sdkScope, sdkVersion } from '../sdk/toolchain.mjs';
import { atomicOutput, command, digest, localHost } from '../sdk/project.mjs';
import { copyRuntime } from '../sdk/runtime-package.mjs';

const execute = promisify(execFile);
const selected = process.argv[2] ?? localHost();
if (!selected) throw new Error('Pass the prepared Weber runtime executable or set WEBER_HOST');
const binary = resolve(selected);
const output = join(root, 'target/npm');
const info = JSON.parse((await execute(binary, ['--build-info'])).stdout);
if (!runtimeTargetOs || !runtimeTargetArch || info.targetOs !== runtimeTargetOs || info.targetArch !== runtimeTargetArch) throw new Error('Runtime target must match the npm release platform');
if (info.sdkWorkflowVersion !== sdkVersion || info.appExecutableProtocol !== 1) throw new Error(`Rebuild the native host for SDK ${sdkVersion} and appExecutableProtocol 1`);
if (info.fileDialogParentProtocol !== 1 || info.clipboardMaxTextBytes !== 262144 || info.storageMaxValueBytes !== 1048576) throw new Error(`Rebuild the native host for SDK ${sdkVersion} capabilities and data limits`);
if (info.aotAvailable !== false) throw new Error('The default npm runtime must be a JIT-only build');
for (const protocol of ['clipboardProtocol', 'browserClipboardProtocol', 'fileDialogProtocol', 'safeCutProtocol', 'closeRequestProtocol', 'diagnosticsProtocol', 'appIntegrationProtocol']) if (info[protocol] !== 1) throw new Error(`SDK ${sdkVersion} requires native ${protocol} 1; rebuild and prepare the current JIT host`);
await atomicOutput(output, 'release.json', async staging => {
  const work = await mkdtemp(join(dirname(staging), '.weber-npm-'));
  try {
    const sdk = join(work, 'sdk'), runtime = join(work, 'runtime'), createApp = join(work, 'create-app');
    await cp(join(root, 'sdk'), sdk, { recursive: true });
    await cp(join(root, 'create-app'), createApp, { recursive: true });
    await cp(join(root, 'examples'), join(sdk, 'templates'), { recursive: true, filter: path => !['node_modules', 'dist', 'package', 'target'].includes(basename(path)) });
    for (const directory of [sdk, createApp]) await cp(join(root, 'LICENSE'), join(directory, 'LICENSE'));
    const initializer = JSON.parse(await readFile(join(createApp, 'package.json'), 'utf8'));
    if (initializer.name !== `${sdkScope}/create-weber-app` || initializer.version !== sdkVersion ||
        initializer.dependencies[sdkPackageName] !== sdkVersion) throw new Error('The initializer and SDK must use the same scope and version');
    await copyRuntime(binary, runtime, info);
    const runtimeManifestPath = join(runtime, 'manifest.json');
    const runtimeManifest = JSON.parse(await readFile(runtimeManifestPath, 'utf8'));
    delete runtimeManifest.applicationExecutable;
    await writeFile(runtimeManifestPath, JSON.stringify(runtimeManifest, null, 2) + '\n');
    await writeFile(join(runtime, 'package.json'), JSON.stringify({
      name: runtimePackageName, version: sdkVersion, description: 'Weber JIT runtime for desktop applications',
      os: [process.platform], cpu: [process.arch], type: 'module', publishConfig: { access: 'public' },
      exports: { './package.json': './package.json' }, files: await readdir(runtime),
    }, null, 2));
    const packages = [];
    for (const directory of [sdk, runtime, createApp]) {
      const logPath = join(work, 'npm-pack.json');
      const log = await open(logPath, 'w');
      try {
        await command(...npmCommand(['pack', directory, '--pack-destination', staging, '--ignore-scripts', '--json']), { cwd: work, stdio: ['ignore', log.fd, 'inherit'] });
      } finally { await log.close(); }
      const metadata = JSON.parse(await readFile(logPath, 'utf8'));
      const [result] = Array.isArray(metadata) ? metadata : Object.values(metadata);
      if (result.version !== sdkVersion) throw new Error(`Unexpected version of ${result.name}`);
      if (directory === runtime && !result.files.some(file => file.path === runtimeExecutable())) throw new Error('npm pack omitted the runtime executable');
      // Preserve the documented name for the local initializer archive.
      const archiveName = directory === createApp ? 'weber-create-app' : result.name.split('/').at(-1);
      const file = `${archiveName}-${result.version}.tgz`;
      if (file !== result.filename) await rename(join(staging, result.filename), join(staging, file));
      packages.push({ name: result.name, version: result.version, file, integrity: result.integrity,
        sha256: digest(await readFile(join(staging, file))), sizeBytes: result.size, unpackedBytes: result.unpackedSize, files: result.files.map(file => file.path) });
    }
    if ((await readdir(staging)).length !== packages.length) throw new Error('Unexpected npm release output');
    await writeFile(join(staging, 'release.json'), JSON.stringify({ schemaVersion: 1, sdkVersion, runtime: info, packages, published: false }, null, 2));
  } finally { await rm(work, { recursive: true, force: true }); }
});
console.log(`Local npm artifacts: ${output}`);
