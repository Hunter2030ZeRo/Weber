import { resolve } from 'node:path';
import { init } from './project.mjs';

export const initArguments = 'PROJECT [TEMPLATE] [--backend bun|native]';

export async function initFromArgs([location, ...flags], usage) {
  if (location === '--help' || location === '-h') {
    console.log(usage);
    return;
  }
  const index = flags.indexOf('--backend');
  const backend = index === -1 ? undefined : flags[index + 1];
  const templates = index === -1 ? flags : flags.filter((_, position) => position !== index && position !== index + 1);
  if (!location || location.startsWith('-') || templates.length > 1 || templates[0]?.startsWith('-') ||
      (index !== -1 && !['bun', 'native'].includes(backend))) {
    throw new Error(usage);
  }
  await init(resolve(location), templates[0] ?? 'solid', backend);
}
