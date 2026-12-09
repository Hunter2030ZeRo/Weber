import { readFile, writeFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';

const field = value => value.replace(/\\/g, '\\\\').replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t');
// Desktop Entry general escaping is applied AFTER Exec argument quoting.
const argument = value => '"' + value.replace(/%/g, '%%').replace(/[\\"$`]/g, '\\$&') + '"';
const reservedNames = new Set(['application', 'lib', 'notices', 'patches', 'manifest.json', 'README.txt',
  'APPLICATION.txt', 'weber', 'weber-servo']);
export function validateExecutableName(name, windows = false) {
  if (windows && typeof name === 'string') {
    const stem = name.replace(/\.exe$/i, '');
    if (stem.endsWith('.') || reservedNames.has(stem.toLowerCase()) ||
        /^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(stem)) {
      throw new Error('Invalid application executable name');
    }
    name = stem + '.exe';
  }
  if (typeof name !== 'string' || !/^[-\w][\w.-]{0,239}$/.test(name) || reservedNames.has(name)) {
    throw new Error('Invalid application executable name');
  }
  return name;
}
export function desktopEntry(bundle, app, executable) {
  if (typeof app.id !== 'string' || !/^[\w.-]{1,200}$/.test(app.id) || typeof app.name !== 'string' || !app.name || app.name.length > 1024 || app.name.includes('\0')) throw new Error('Invalid launcher metadata');
  if (executable === `${app.id}.desktop`) throw new Error('Application executable conflicts with its desktop entry');
  const directory = resolve(bundle);
  if (directory.includes('\0')) throw new Error('Invalid launcher path');
  // GIO validates the executable BEFORE %% expansion. Use a fixed executable
  // and fixed shell program; all paths remain quoted argv data, never code.
  const launch = executable === undefined
    ? [join(directory, 'weber'), '--app', join(directory, 'application')]
    : [join(directory, validateExecutableName(executable))];
  const command = ['/bin/sh', '-c', 'exec "$@"', 'weber', ...launch].map(argument).join(' ');
  return `[Desktop Entry]\nType=Application\nVersion=1.0\nName=${field(app.name)}\nExec=${field(command)}\nTerminal=false\nStartupNotify=true\nCategories=Utility;\n`;
}
/** Generates a launcher only; does not install into the user's desktop. */
export async function launcher(bundle, output) {
  if (process.platform !== 'linux') throw new Error('Desktop entry generation requires Linux');
  const app = JSON.parse(await readFile(join(bundle, 'application/app.json'), 'utf8'));
  const runtime = await readFile(join(bundle, 'manifest.json'), 'utf8').then(JSON.parse, error => {
    if (error.code !== 'ENOENT') throw error;
    return {};
  });
  await writeFile(output, desktopEntry(bundle, app, runtime.applicationExecutable), { flag: 'wx' });
  console.log(`Desktop launcher ready: ${output}\nRegenerate after moving the bundle; install it as ${app.id}.desktop.`);
}
