#!/usr/bin/env node
import { readFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { init, check, command, host } from './project.mjs';
import { build, packageApp } from './build.mjs';
import { dev } from './dev.mjs';
import { sdkVersion } from './toolchain.mjs';
import { launcher } from './launcher.mjs';

async function main() {
  const [action, location, ...flags] = process.argv.slice(2);
  if (action === 'launcher') { if (!location || flags.length !== 1) throw new Error('Usage: launcher PACKAGE OUTPUT.desktop'); await launcher(resolve(location), resolve(flags[0])); return; }
  if (action === 'init') {
    const index = flags.indexOf('--backend');
    const backend = index === -1 ? undefined : flags[index + 1];
    const templates = index === -1 ? flags : flags.filter((_, position) => position !== index && position !== index + 1);
    if (!location || templates.length > 1 || templates[0]?.startsWith('-') ||
        (index !== -1 && !['bun', 'native'].includes(backend))) {
      throw new Error('Usage: init PROJECT [TEMPLATE] [--backend bun|native]');
    }
    await init(resolve(location), templates[0] ?? 'solid', backend);
    return;
  }
  if (action === 'dev') { if (!location || flags.length) throw new Error('Usage: dev PROJECT'); await dev(resolve(location)); return; }
  if (action === 'build') {
    if (!location || flags.some(flag => flag.startsWith('--') && flag !== '--aot') || flags.filter(flag => flag !== '--aot').length > 1) throw new Error('Usage: build PROJECT [OUTPUT] [--aot]');
    await build(resolve(location), resolve(flags.find(flag => flag !== '--aot') ?? join(location, 'dist')), flags.includes('--aot')); return;
  }
  if (action === 'check') { if (!location || flags.length) throw new Error('Usage: check PROJECT'); await check(resolve(location)); return; }
  if (action === 'panel') {
    if (!location || flags.length) throw new Error('Usage: panel APPLICATION');
    await command(host(false), ['--panel-app', resolve(location)], { cwd: process.cwd() }); return;
  }
  if (action === 'run') {
    if (!location || flags.some(flag => flag !== '--web')) throw new Error('Usage: run APPLICATION [--web]');
    const manifest = JSON.parse(await readFile(join(resolve(location), 'app.json'), 'utf8'));
    await command(host(Boolean(manifest.nativeUnit)), ['--app', resolve(location), ...flags], { cwd: process.cwd() }); return;
  }
  if (action === 'package') {
    if (!location || !flags[0] || (flags.length !== 1 && (flags.length !== 3 || flags[1] !== '--executable-name'))) throw new Error('Usage: package APPLICATION OUTPUT [--executable-name NAME]');
    await packageApp(resolve(location), resolve(flags[0]), flags[2]); return;
  }
  console.log(`Weber SDK ${sdkVersion} (Linux developer alpha)\ninit PROJECT [solid|dom|react|vue|svelte|angular|shell|node|native|windows|notes|workbench] [--backend bun|native]\ndev PROJECT\ncheck PROJECT\nbuild PROJECT [OUTPUT] [--aot]\nrun APPLICATION [--web]\npanel APPLICATION\npackage APPLICATION OUTPUT [--executable-name NAME]\nlauncher PACKAGE OUTPUT.desktop`);
  if (action && action !== '--help') throw new Error('Unknown SDK command');
}
main().catch(error => { console.error(error.message); process.exitCode = 1; });
