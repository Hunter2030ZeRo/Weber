import { constants } from 'node:fs';
import { access, lstat, mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join, resolve } from 'node:path';
import { command, localHost } from './project.mjs';
import { verifyRuntimeFiles } from './runtime-package.mjs';
import { npmCommand, runtimeExecutable, runtimePackageName, runtimeTargetArch, runtimeTargetOs, sdkScope, sdkVersion } from './toolchain.mjs';

function cacheRoot() {
  if (process.env.WEBER_CACHE_DIR) return resolve(process.env.WEBER_CACHE_DIR);
  if (process.platform === 'darwin') return join(homedir(), 'Library/Caches/Weber');
  if (process.platform === 'win32') return join(process.env.LOCALAPPDATA || join(homedir(), 'AppData/Local'), 'Weber/Cache');
  const xdg = process.env.XDG_CACHE_HOME;
  return join(xdg && isAbsolute(xdg) ? xdg : join(homedir(), '.cache'), 'weber');
}

async function verifyRuntime(directory) {
  if (!(await lstat(directory)).isDirectory()) throw new Error('Expected a runtime directory');
  const pkg = JSON.parse(await readFile(join(directory, 'package.json'), 'utf8'));
  if (pkg.name !== runtimePackageName || pkg.version !== sdkVersion) throw new Error('Runtime package name or version does not match the SDK');
  const manifest = JSON.parse(await readFile(join(directory, 'manifest.json'), 'utf8'));
  const info = manifest.build;
  if (manifest.applicationExecutable || info?.targetOs !== runtimeTargetOs || info?.targetArch !== runtimeTargetArch ||
      info.sdkWorkflowVersion !== sdkVersion || info.aotAvailable !== false ||
      info.appIntegrationProtocol !== 1 || info.appExecutableProtocol !== 1) {
    throw new Error('Runtime manifest does not describe a compatible app-independent JIT host');
  }
  await verifyRuntimeFiles(directory, manifest);
  const binary = join(directory, runtimeExecutable());
  await access(binary, constants.X_OK);
  return binary;
}

async function cachedRuntime(directory) {
  // Only treat a missing directory as a cache miss. A missing file inside an
  // installed runtime is an integrity failure.
  try { await lstat(directory); }
  catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
  try { return await verifyRuntime(directory); }
  catch (error) { throw new Error(`Invalid Weber runtime cache at ${directory}: ${error.message}. Remove this cache entry to download it again.`, { cause: error }); }
}

export async function host(aot = false, project = process.cwd()) {
  const local = localHost(aot, project);
  if (local) return local;
  if (aot) throw new Error('Experimental AOT requires a prepared source checkout and an AOT-enabled WEBER_HOST');
  if (!runtimeTargetOs || !runtimeTargetArch) throw new Error(`No managed Weber runtime for ${process.platform}-${process.arch}. Set WEBER_HOST to a compatible build.`);

  const platform = join(cacheRoot(), 'runtimes', sdkScope.slice(1), `${process.platform}-${process.arch}`);
  const destination = join(platform, sdkVersion);
  const cached = await cachedRuntime(destination);
  if (cached) return cached;

  await mkdir(platform, { recursive: true, mode: 0o700 });
  const staging = await mkdtemp(join(platform, '.install-'));
  const spec = `${runtimePackageName}@${sdkVersion}`;
  try {
    await writeFile(join(staging, 'package.json'), '{"private":true}\n');
    console.log(`Installing Weber runtime ${spec}`);
    // npm validates the registry tarball's integrity before unpacking it.
    // https://docs.npmjs.com/cli/commands/npm-install/
    await command(...npmCommand(['install', '--global=false', '--no-save', '--no-package-lock', '--ignore-scripts',
      '--no-audit', '--no-fund', spec]), { cwd: staging });
    const candidate = join(staging, 'node_modules', runtimePackageName);
    await verifyRuntime(candidate);
    try { await rename(candidate, destination); }
    catch (error) {
      if (!['EEXIST', 'ENOTEMPTY', 'EPERM', 'EACCES'].includes(error.code)) throw error;
      const winner = await cachedRuntime(destination);
      if (winner) return winner;
      throw error;
    }
    return join(destination, runtimeExecutable());
  } catch (error) {
    throw new Error(`Could not install ${spec}: ${error.message}. Check your npm registry or set WEBER_HOST to a prepared host.`, { cause: error });
  } finally { await rm(staging, { recursive: true, force: true }); }
}
