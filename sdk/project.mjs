import { readFile, writeFile, mkdir, cp, readdir, mkdtemp, rename, rm, realpath } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { dirname, resolve, relative, join, isAbsolute, sep } from 'node:path';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { importTool, resolveTool, root, sdk, checkout, sdkVersion, installedRuntime, runtimeExecutable, runtimePackageName, packageDirectory } from './toolchain.mjs';
import { projectDependencies } from './framework.mjs';
import { weber } from './vite.mjs';

export const digest = bytes => createHash('sha256').update(bytes).digest('hex');
export const inside = (parent, path) => { const part = relative(parent, path); return part !== '' && part !== '..' && !part.startsWith('..' + sep) && !isAbsolute(part); };
export const command = (program, args, options = {}) => new Promise((resolveRun, reject) => {
  const child = spawn(program, args, { cwd: root, stdio: 'inherit', ...options });
  child.once('error', reject);
  child.once('close', (code, signal) => code === 0 ? resolveRun() : reject(new Error(`${program} exited ${code ?? signal}`)));
});
export function host(aot = false, project = process.cwd()) {
  if (process.env.WEBER_HOST) return resolve(process.env.WEBER_HOST);
  const runtime = installedRuntime(project);
  if (runtime && !aot) return join(runtime, runtimeExecutable());
  const windows = process.platform === 'win32';
  const prepared = checkout && (windows ? [
    'target/package/weber/weber.exe', 'target/release/weber-servo.exe', 'target/debug/weber-servo.exe',
  ] : process.platform === 'darwin' ? [
    'target/package/weber/weber', 'target/release/weber-servo', 'target/debug/weber-servo',
  ] : [
  ...(aot ? ['target/package/weber-platform-aot/weber'] : ['target/package/weber-clipboard-jit/weber', 'target/package/weber-foundation-jit/weber', 'target/package/weber-platform-jit/weber']),
  ...(aot ? ['target/package/weber-beta-aot/weber'] : ['target/package/weber-beta-jit/weber']),
  'target/package/weber-bun/weber', 'target/package/weber-vite/weber', 'target/debug/weber-servo', 'target/package/weber-framework/weber',
  ]).map(path => join(root, path)).find(existsSync);
  if (prepared) return prepared;
  throw new Error(aot ? 'Experimental AOT requires a prepared source checkout and an AOT-enabled WEBER_HOST' : `Native runtime missing: install ${runtimePackageName} from the local Weber runtime tarball, or set WEBER_HOST to a prepared host`);
}
export async function metadata(project) {
  const config = JSON.parse(await readFile(join(project, 'weber.json'), 'utf8'));
  if (config.schemaVersion !== 1 || !/^[\w.-]{1,200}$/.test(config.id) || typeof config.name !== 'string' || !config.name || typeof config.version !== 'string' || typeof config.entry !== 'string') throw new Error('Invalid weber.json application metadata');
  const entry = resolve(project, config.entry);
  if (!inside(project, entry) || !inside(await realpath(project), await realpath(entry))) throw new Error('Application entry must be inside its project');
  return { config, entry };
}
export async function check(project) {
  const dependencies = await projectDependencies(project);
  if (dependencies['svelte-check']) {
    const directory = packageDirectory('svelte-check', project);
    const pkg = JSON.parse(await readFile(join(directory, 'package.json'), 'utf8'));
    await command(process.execPath, [join(directory, typeof pkg.bin === 'string' ? pkg.bin : pkg.bin['svelte-check']), '--tsconfig', join(project, 'tsconfig.json'), '--fail-on-warnings'], { cwd: project }); return;
  }
  if (dependencies['@angular/compiler-cli']) {
    const directory = packageDirectory('@angular/compiler-cli', project);
    const pkg = JSON.parse(await readFile(join(directory, 'package.json'), 'utf8'));
    await command(process.execPath, [join(directory, pkg.bin.ngc), '--project', join(project, existsSync(join(project, 'tsconfig.app.json')) ? 'tsconfig.app.json' : 'tsconfig.json'), '--noEmit'], { cwd: project }); return;
  }
  const compiler = resolveTool(dependencies['vue-tsc'] ? 'vue-tsc/bin/vue-tsc.js' : 'typescript/bin/tsc', project);
  if (existsSync(join(project, 'tsconfig.json'))) {
    await command(process.execPath, [compiler, '--project', join(project, 'tsconfig.json'), '--noEmit'], { cwd: project }); return;
  }
  // Compatibility for SDK 0.2 projects without their own TypeScript config.
  const directory = await mkdtemp(join(tmpdir(), 'weber-sdk-check-'));
  const solidRoot = dependencies['solid-js'] ? packageDirectory('solid-js', project) : null;
  const config = { compilerOptions: { strict: true, noEmit: true, target: 'ES2022', module: 'ESNext', moduleResolution: 'Bundler', jsx: dependencies.react ? 'react-jsx' : 'preserve', ...(solidRoot ? { jsxImportSource: 'solid-js' } : {}), lib: ['ES2022', 'DOM', 'DOM.Iterable'], types: [], skipLibCheck: true,
    paths: { ...(solidRoot ? { 'solid-js': [solidRoot], 'solid-js/*': [join(solidRoot, '*')] } : {}), '@weber/runtime': [join(sdk, 'runtime.ts')], '@weber/solid': [join(sdk, 'solid.ts')], '@weber/dom': [join(sdk, 'dom.d.ts')] } },
    include: [join(project, '**/*.ts'), join(project, '**/*.tsx'), ...(dependencies['vue-tsc'] ? [join(project, '**/*.vue')] : [])], exclude: [join(project, 'dist'), join(project, 'node_modules')] };
  try { await writeFile(join(directory, 'tsconfig.json'), JSON.stringify(config)); await command(process.execPath, [compiler, '--project', join(directory, 'tsconfig.json')]); }
  finally { await rm(directory, { recursive: true, force: true }); }
}
export async function withTarget(project, engine, work) {
  const previous = { WEBER_BUILD_ENGINE: process.env.WEBER_BUILD_ENGINE, WEBER_PROJECT_ROOT: process.env.WEBER_PROJECT_ROOT };
  process.env.WEBER_BUILD_ENGINE = engine; process.env.WEBER_PROJECT_ROOT = project;
  try { return await work(); }
  finally { for (const [key, value] of Object.entries(previous)) { if (value === undefined) delete process.env[key]; else process.env[key] = value; } }
}
export async function viteConfig(project, action) {
  const vite = await importTool('vite', project);
  const loaded = await vite.loadConfigFromFile({ command: action, mode: action === 'serve' ? 'development' : 'production' }, undefined, project);
  const config = loaded?.config ?? {};
  const flatten = async plugins => (await Promise.all((plugins ?? []).map(async plugin => Array.isArray(await plugin) ? flatten(await plugin) : await plugin))).flat(Infinity).filter(Boolean);
  const plugins = await flatten(config.plugins);
  if (!plugins.some(plugin => plugin.name === 'weber:bindings')) {
    const hasSolid = plugins.some(plugin => plugin.name.startsWith('solid'));
    if (process.env.WEBER_BUILD_ENGINE === 'aot' && hasSolid) throw new Error('For AOT, replace solid() with weber() from @weber/sdk/vite');
    config.plugins = [...plugins, await weber({ project, ...(hasSolid ? { solid: false } : {}) })];
  } else config.plugins = plugins;
  if (config.root && resolve(project, config.root) !== project) throw new Error('Weber currently requires the Vite root to be the application directory');
  return { vite, config: { ...config, root: project, configFile: false } };
}
export async function atomicOutput(destination, marker, work) {
  if (existsSync(destination) && (await readdir(destination)).length && !existsSync(join(destination, marker))) throw new Error('Output directory contains files from outside a recognized Weber build/package');
  await mkdir(dirname(destination), { recursive: true });
  const staging = await mkdtemp(join(dirname(destination), '.weber-build-')), backup = staging + '-previous';
  try {
    await work(staging);
    if (existsSync(destination)) await rename(destination, backup);
    try { await rename(staging, destination); }
    catch (error) { if (existsSync(backup)) await rename(backup, destination); throw error; }
    await rm(backup, { recursive: true, force: true });
  } finally { await rm(staging, { recursive: true, force: true }); }
}
export async function init(project, template, backend) {
  if (!['solid', 'dom', 'react', 'vue', 'svelte', 'angular', 'shell', 'node', 'native', 'windows', 'notes', 'workbench'].includes(template)) throw new Error('Template must be solid, dom, react, vue, svelte, angular, shell, node, native, windows, notes or workbench');
  if (existsSync(project)) throw new Error('Project directory already exists');
  if (!checkout && !process.env.WEBER_SDK_SPEC) throw new Error(`This SDK preview is not published: set WEBER_SDK_SPEC=file:/absolute/path/to/weber-sdk-${sdkVersion}.tgz before init`);
  const defaultBackend = { node: 'bun', native: 'native' }[template];
  if (backend && defaultBackend && backend !== defaultBackend) throw new Error(`The ${template} template requires its ${defaultBackend} backend`);
  const templates = join(checkout ? root : sdk, checkout ? 'examples' : 'templates');
  const copy = (source, destination) => cp(source, destination, {
    recursive: true, filter: path => !['dist', 'node_modules', 'target'].includes(path.split(sep).at(-1))
  });
  await copy(join(templates, template), project);
  if (backend && !defaultBackend) {
    const preset = join(templates, backend === 'bun' ? 'node' : 'native');
    const { backend: entry } = JSON.parse(await readFile(join(preset, 'weber.json'), 'utf8'));
    await copy(join(preset, 'backend'), join(project, 'backend'));
    const manifest = join(project, 'weber.json');
    const config = JSON.parse(await readFile(manifest, 'utf8'));
    await writeFile(manifest, JSON.stringify({ ...config, backend: entry }, null, 2) + '\n');
  }
  const spec = JSON.parse(await readFile(join(sdk, 'defaults.json'), 'utf8'));
  const framework = ['shell', 'native'].includes(template) ? 'dom' : ['dom', 'react', 'vue', 'svelte', 'angular'].includes(template) ? template : 'solid';
  const solid = framework === 'solid';
  const packages = {
    solid: ['solid-js'], dom: [], react: ['react', 'react-dom'], vue: ['vue'], svelte: ['svelte'],
    angular: ['@angular/core', '@angular/common', '@angular/platform-browser', '@angular/forms', 'rxjs', 'tslib'],
  }[framework];
  const dependencies = Object.fromEntries(packages.map(name => [name, spec[name]]));
  const tools = ['vite', 'typescript', ...{
    solid: ['vite-plugin-solid'], dom: [], react: ['@vitejs/plugin-react', '@types/react', '@types/react-dom'],
    vue: ['@vitejs/plugin-vue', 'vue-tsc'], svelte: ['@sveltejs/vite-plugin-svelte', 'svelte-check'],
    angular: ['@analogjs/vite-plugin-angular', '@angular/build', '@angular/compiler', '@angular/compiler-cli'],
  }[framework]];
  await writeFile(join(project, 'package.json'), JSON.stringify({ name: 'weber-app', private: true, type: 'module', scripts: {
    dev: 'weber dev .', check: 'weber check .', build: 'weber build .', start: 'weber run dist',
    package: 'npm run build && weber package dist package',
    ...(solid || template === 'dom' ? { 'build:aot': 'weber build . --aot', 'package:aot': 'npm run build:aot && weber package dist package' } : {}),
  }, dependencies, devDependencies: { '@weber/sdk': process.env.WEBER_SDK_SPEC ?? `file:${sdk}`, ...Object.fromEntries(tools.map(name => [name, spec[name]])) } }, null, 2));
  const plugins = {
    react: { name: 'react', module: '@vitejs/plugin-react', named: false },
    vue: { name: 'vue', module: '@vitejs/plugin-vue', named: false },
    svelte: { name: 'svelte', module: '@sveltejs/vite-plugin-svelte', named: true },
    angular: { name: 'angular', module: '@analogjs/vite-plugin-angular', named: false },
  };
  const plugin = plugins[framework];
  const angularConfig = framework === 'angular' ? 'import { fileURLToPath } from "node:url";\n' : '';
  const pluginCall = framework === 'angular' ? `angular({ tsconfig: fileURLToPath(new URL('./tsconfig.app.json', import.meta.url)) })` : plugin ? `${plugin.name}()` : '';
  const pluginImport = plugin ? `import ${plugin.named ? `{ ${plugin.name} }` : plugin.name} from "${plugin.module}";\n` : '';
  await writeFile(join(project, 'vite.config.mjs'), angularConfig + pluginImport + `import { weber } from "@weber/sdk/vite";\nexport default { ${framework === 'angular' ? 'resolve: { mainFields: ["module"] }, ' : ''}plugins: [${plugin ? `${pluginCall}, ` : ''}weber()] };\n`);
  const { config } = await metadata(project);
  await writeFile(join(project, 'index.html'), `<!doctype html>\n<html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"></head><body><div id="aot-dom-root"></div><script type="module">import "./${config.entry}"; import { mount } from "@weber/sdk/dev"; mount();</script></body></html>\n`);
  await writeFile(join(project, 'tsconfig.json'), JSON.stringify({ compilerOptions: { strict: true, noEmit: true, target: 'ES2022', module: 'ESNext', moduleResolution: 'Bundler',
    ...(solid ? { jsx: 'preserve', jsxImportSource: 'solid-js' } : template === 'react' ? { jsx: 'react-jsx' } : template === 'vue' ? { jsx: 'preserve' } : {}),
    lib: ['ES2022', 'DOM', 'DOM.Iterable'], types: ['vite/client', ...(framework === 'svelte' ? ['svelte'] : [])], skipLibCheck: true,
    ...(framework === 'angular' ? { experimentalDecorators: true, useDefineForClassFields: false, importHelpers: true } : {}),
    paths: { '@weber/dom': ['./node_modules/@weber/sdk/dom.d.ts'], '@weber/runtime': ['./node_modules/@weber/sdk/runtime.ts'],
      ...(solid ? { '@weber/solid': ['./node_modules/@weber/sdk/solid.ts'], 'solid-js': ['./node_modules/solid-js'], 'solid-js/*': ['./node_modules/solid-js/*'] } : {}) } }, include: ['src'] }, null, 2));
  if (framework === 'angular') await writeFile(join(project, 'tsconfig.app.json'), JSON.stringify({ extends: './tsconfig.json', compilerOptions: { noEmit: false, outDir: './.angular/out' }, angularCompilerOptions: { strictTemplates: true, strictInjectionParameters: true, strictInputAccessModifiers: true }, include: ['src/**/*.ts'] }, null, 2));
  await writeFile(join(project, '.gitignore'), 'node_modules/\ndist/\npackage/\npackage.app/\nbackend/target/\n.angular/\n');
  console.log(`Created ${template} application: ${project}\nInstall dependencies with npm install, then npm run dev.`);
}
