// Same binary/workload; only the existing reclamation switch differs.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { openSync, closeSync } from 'node:fs';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { distribution, readEvents } from './native-desktop.mjs';

assert.ok(process.env.WEBER_TEST_DISPLAY?.startsWith('isolated GNOME'));
assert.ok(!process.env.WEBER_MEMORY_PROFILE && !process.env.WEBER_FRAME_PROFILE && !process.env.LD_PRELOAD);
const directory = 'artifacts/worker-reclaim'; await mkdir(directory, { recursive: true });
const trials = [], order = [false, true, true, false, false, true, true, false];
const report = { passed: false, order, trials,
  scope: 'Four fresh scored app processes per variant, interleaved off/on/on/off/off/on/on/off. Each invocation also has an unscored warmup. Identical runtime and packaged 500-line Monaco; only WEBER_RECLAIM differs. No engine reporter, preload, forced GC, global cache drop or allocator replacement. Memory samples within a process are correlated; finite workload, not an all-day or cross-framework claim.' };
const output = directory + '/comparison.json';
try {
  for (const [index, enabled] of order.entries()) {
    const prefix = `reclaim-${index}-${enabled ? 'on' : 'off'}-`, log = `${directory}/trial-${index}.log`;
    const fd = openSync(log, 'w');
    const child = spawn(process.execPath, ['scripts/monaco-resource-native.mjs', '--trials=1'], {
      env: { ...process.env, WEBER_RECLAIM: enabled ? '1' : '0', WEBER_REPORT_PREFIX: prefix }, stdio: ['ignore', fd, fd],
    }); closeSync(fd);
    const code = await new Promise((done, reject) => { child.once('error', reject); child.once('exit', done); });
    assert.equal(code, 0, log);
    const resultPath = `artifacts/monaco-resource/${prefix}native.json`, result = JSON.parse(await readFile(resultPath));
    assert.equal(result.passed, true); assert.equal(result.reclaimEnabled, enabled);
    if (trials.length) {
      assert.equal(result.executableSha256, trials[0].executableSha256);
      assert.equal(result.build.sourceHash, trials[0].build.sourceHash);
      assert.deepEqual(result.manifest, trials[0].manifest);
    }
    const scored = result.trials.filter(trial => trial.scored); assert.equal(scored.length, 1);
    const trial = scored[0], events = await readEvents(trial.trace);
    const releases = events.filter(e => e.data.stage === 'worker-runtime-released');
    const reclaims = events.filter(e => e.data.stage === 'memory-reclaim');
    assert.equal(releases.length, 32, 'All real editor/TypeScript workers report runtime teardown');
    if (enabled) assert.ok(reclaims.length > 0); else assert.equal(reclaims.length, 0);
    const workerCounts = trial.phases.map(phase => phase.samples.at(-1).threadCounters.filter(thread => thread.name.startsWith('WW:')).length);
    assert.deepEqual(workerCounts, [1, 2, 2, 2, 0]);
    trials.push({ index, enabled, log, resultPath, executableSha256: result.executableSha256,
      build: result.build, manifest: result.manifest, trial, workerCounts, reclaims: reclaims.map(e => e.data) });
    await writeFile(output, JSON.stringify(report, null, 2));
    console.log(JSON.stringify({ index, enabled, startupMs: trial.startup.spawnToEditorPresentMs,
      phases: trial.phases.map(p => ({ name: p.name, pssMiB: p.memoryMiB.pss.p50, cpuPercent: p.cpuPercentOfOneCore })) }));
  }
  report.summary = [false, true].map(enabled => {
    const own = trials.filter(trial => trial.enabled === enabled);
    return { enabled, startupMs: distribution(own.map(t => t.trial.startup.spawnToEditorPresentMs)),
      phases: own[0].trial.phases.map((p, index) => ({ name: p.name,
        pssMiB: distribution(own.map(t => t.trial.phases[index].memoryMiB.pss.p50)),
        cpuPercentOfOneCore: distribution(own.map(t => t.trial.phases[index].cpuPercentOfOneCore)) })),
      reclaimMs: enabled ? distribution(own.flatMap(t => t.reclaims.map(e => e.durationMs))) : null };
  });
  const [off, on] = report.summary;
  report.memoryGate = ['after-30-editors', 'disposed-idle'].map(name => {
    const savedMiB = off.phases.find(p => p.name === name).pssMiB.p50 - on.phases.find(p => p.name === name).pssMiB.p50;
    return { name, savedMiB, requiredMiB: 64, passed: savedMiB >= 64 };
  });
  assert.ok(report.memoryGate.every(gate => gate.passed), 'At least 64 MiB median PSS improvement at each teardown checkpoint');
  report.passed = true;
} catch (error) { report.error = String(error); throw error; }
finally { await writeFile(output, JSON.stringify(report, null, 2)); }
