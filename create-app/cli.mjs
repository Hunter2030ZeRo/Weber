#!/usr/bin/env node
import { initArguments, initFromArgs } from '@hunter2030zero/sdk/init';

try {
  await initFromArgs(process.argv.slice(2), `Usage: npm create @hunter2030zero/app -- ${initArguments}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
