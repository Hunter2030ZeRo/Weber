#!/usr/bin/env node
import { initArguments, initFromArgs } from '@weber/sdk/init';

try {
  await initFromArgs(process.argv.slice(2), `Usage: npm create @weber/app -- ${initArguments}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
