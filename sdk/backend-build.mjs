import { readFile, writeFile, rm, realpath, stat } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { execFile, spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { promisify } from 'node:util';
import { sdk } from './toolchain.mjs';
import { inside, command, digest } from './project.mjs';

const MAX_EXECUTABLE_SIZE = 256 * 1024 * 1024;

async function projectFile(project, file) {
  if (typeof file !== 'string' || !inside(project, resolve(project, file))) {
    throw new Error('Backend input must be a file inside the project');
  }
  const canonical = await realpath(resolve(project, file));
  if (!inside(await realpath(project), canonical) || !(await stat(canonical)).isFile()) {
    throw new Error('Backend input must be a regular file inside the project');
  }
  return canonical;
}

async function cargoExecutable(project, manifest, bin, release) {
  const cargo = process.env.WEBER_CARGO ?? 'cargo';
  const args = ['build', '--locked', '--manifest-path', manifest, '--bin', bin, '--message-format=json-render-diagnostics'];
  if (release) args.push('--release');
  const child = spawn(cargo, args, { cwd: project, stdio: ['ignore', 'pipe', 'inherit'] });
  const exit = new Promise((done, reject) => {
    child.once('error', reject);
    child.once('close', (code, signal) => {
      if (code === 0) done();
      else reject(new Error(`Native backend build exited ${code ?? signal}`));
    });
  });
  const paths = new Set();
  const scan = (async () => {
    for await (const line of createInterface({ input: child.stdout, crlfDelay: Infinity })) {
      let message;
      try { message = JSON.parse(line); } catch { process.stderr.write(line + '\n'); continue; }
      if (message?.reason === 'compiler-artifact' && message.target?.name === bin &&
          message.target.kind?.includes('bin') && typeof message.executable === 'string') {
        paths.add(message.executable);
      }
    }
  })();
  await Promise.all([exit, scan]);
  if (paths.size !== 1) throw new Error(`Cargo did not report a unique executable for ${bin}`);
  return paths.values().next().value;
}

async function buildNative(project, spec, destination, release) {
  const { cargoManifest, bin, executable } = spec;
  const prebuilt = executable !== undefined;
  if (Object.keys(spec).some(key => !['runtime', 'cargoManifest', 'bin', 'executable'].includes(key)) ||
      (prebuilt ? cargoManifest !== undefined || bin !== undefined :
        typeof cargoManifest !== 'string' || typeof bin !== 'string' || !/^[a-zA-Z0-9_][\w-]{0,127}$/.test(bin))) {
    throw new Error('Native backend requires either executable or cargoManifest and bin');
  }
  const source = prebuilt ? await projectFile(project, executable) :
    await cargoExecutable(project, await projectFile(project, cargoManifest), bin, release);
  const metadata = await stat(source);
  if (!metadata.isFile() || metadata.size === 0 || metadata.size > MAX_EXECUTABLE_SIZE) {
    throw new Error('Native backend must be a regular executable of at most 256MiB');
  }
  const file = process.platform === 'win32' ? 'backend.exe' : 'backend';
  const bytes = await readFile(source);
  if (bytes.length > MAX_EXECUTABLE_SIZE) throw new Error('Native backend executable too large');
  await writeFile(join(destination, file), bytes, { mode: 0o755, flag: 'wx' });
  return { runtime: 'native', protocol: 1, file, sha256: digest(bytes) };
}

export async function buildBackend(project, config, destination, { release = true } = {}) {
  if (config.backend && typeof config.backend === 'object' && config.backend.runtime === 'native') {
    return buildNative(project, config.backend, destination, release);
  }
  if (config.backend === undefined) return undefined;
  if (typeof config.backend !== 'string' || !inside(project, resolve(project, config.backend))) {
    throw new Error('Bun backend must be an entry path inside the project');
  }
  const entry = resolve(project, config.backend);
  const bun = process.env.WEBER_BUN ?? 'bun';
  const version = (await promisify(execFile)(bun, ['--version'])).stdout.trim();
  const file = process.platform === 'win32' ? 'backend.exe' : 'backend';
  const main = join(destination, '.backend-entry.mjs');
  await writeFile(main, `import { serve } from ${JSON.stringify(join(sdk, 'backend-runner.mjs'))};\nawait serve(() => import(${JSON.stringify(entry)}));\n`);
  try { await command(bun, ['build', '--compile', main, '--outfile', join(destination, file)], { cwd: project }); }
  finally { await rm(main, { force: true }); }
  return { runtime: 'bun', bunVersion: version, file, sha256: digest(await readFile(join(destination, file))) };
}
