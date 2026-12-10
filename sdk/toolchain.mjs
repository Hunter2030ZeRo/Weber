import { createRequire } from 'node:module';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { existsSync, readFileSync } from 'node:fs';

export const root = fileURLToPath(new URL('../', import.meta.url));
export const sdk = fileURLToPath(new URL('.', import.meta.url));
export const checkout = existsSync(join(root, 'scripts/package.py')) && existsSync(join(root, 'app/package.json'));
const sdkManifest = JSON.parse(readFileSync(join(sdk, 'package.json'), 'utf8'));
export const sdkPackageName = sdkManifest.name;
export const sdkScope = sdkPackageName.split('/')[0];
export const sdkVersion = sdkManifest.version;
export const runtimeExecutable = (windows = process.platform === 'win32') => windows ? 'weber.exe' : 'weber';
const runtimeSuffix = `runtime-${process.platform}-${process.arch}`;
export const runtimePackageName = `${sdkScope}/weber-${runtimeSuffix}`;
export const runtimeTargetOs = { linux: 'linux', win32: 'windows', darwin: 'macos' }[process.platform];
export const runtimeTargetArch = { x64: 'x86_64', arm64: 'aarch64' }[process.arch];

export function npmCommand(args) {
  const entry = process.env.npm_execpath;
  if (entry && basename(entry) === 'npm-cli.js' && existsSync(entry)) return [process.execPath, [entry, ...args]];
  if (process.platform !== 'win32') return ['npm', args];
  // Invoke the script directly to avoid cmd.exe command-line interpretation.
  const bundled = join(dirname(process.execPath), 'node_modules/npm/bin/npm-cli.js');
  if (existsSync(bundled)) return [process.execPath, [bundled, ...args]];
  throw new Error('Could not locate npm. Run Weber through npm or install npm with Node.js.');
}
export function installedRuntime(project = process.cwd()) {
  for (const base of [resolve(project), sdk]) {
    const load = createRequire(join(base, 'package.json'));
    for (const name of [runtimePackageName, `@weber/${runtimeSuffix}`]) {
      try { return dirname(load.resolve(`${name}/package.json`)); }
      catch (error) { if (error.code !== 'MODULE_NOT_FOUND' && error.code !== 'ERR_PACKAGE_PATH_NOT_EXPORTED') throw error; }
    }
  }
}
export function resolveTool(name, project = process.cwd()) {
  const local = createRequire(join(resolve(project), 'package.json'));
  try { return local.resolve(name); }
  catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    if (!checkout) throw new Error(`Install ${name.split('/')[0]} in the application project before using Weber`);
    // Prepared-checkout fallback for the original SDK examples.
    return createRequire(join(root, 'app/package.json')).resolve(name);
  }
}
export async function importTool(name, project) {
  return import(pathToFileURL(resolveTool(name, project)).href);
}
export function packageDirectory(name, project) {
  return dirname(resolveTool(`${name}/package.json`, project));
}
