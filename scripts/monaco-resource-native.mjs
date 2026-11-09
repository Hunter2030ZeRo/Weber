// Representative resource observations, not a cross-framework performance gate.
import assert from 'node:assert/strict';
import { readFile, writeFile, readdir } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { createHash } from 'node:crypto';
import { NativeKeys, launch, execute, delay, distribution } from './native-desktop.mjs';
import { fingerprint } from './source-fingerprint.mjs';

assert.ok(process.env.WEBER_TEST_DISPLAY?.startsWith('isolated GNOME'));
assert.ok(!process.env.DBUS_SESSION_BUS_ADDRESS?.includes('/run/user/'));
assert.ok(!process.env.WEBER_MEMORY_PROFILE && !process.env.WEBER_FRAME_PROFILE, 'Disable intrusive engine reporting');
assert.ok(!process.env.LD_PRELOAD, 'Measure the normal allocator/runtime path');
const prefix = process.env.WEBER_REPORT_PREFIX ?? '';
assert.match(prefix, /^[a-z0-9-]*$/);
const trials = Number(process.argv.find(arg => arg.startsWith('--trials='))?.slice(9) ?? 4);
assert.ok(Number.isInteger(trials) && trials >= 1 && trials <= 12);
assert.ok(process.argv.slice(2).every(arg => arg === `--trials=${trials}`));
const directory = 'artifacts/monaco-resource', output = join(directory, prefix + 'native.json');
const fixture = JSON.parse(await readFile(join(directory, 'workflow.json')));
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
for (const [file, digest] of Object.entries(fixture.sources)) assert.equal(hash(await readFile(join('compatibility/monaco-performance', file))), digest, file);
const manifest = JSON.parse(await readFile(join(fixture.application, 'app.json')));
for (const asset of Object.values(manifest.assets)) assert.equal(hash(await readFile(join(fixture.application, asset.file))), asset.sha256);
const binary = resolve(process.env.WEBER_HOST ?? 'target/optimized/release/weber-servo');
const build = JSON.parse((await execute(binary, ['--build-info'])).stdout);
assert.equal(build.sourceHash, (await fingerprint()).sourceHash, 'Rebuild after source changes');
assert.equal(build.profile, 'release'); assert.equal(build.uiEngine, 'spidermonkey'); assert.equal(build.aotAvailable, false);
const hz = Number((await execute('getconf', ['CLK_TCK'])).stdout.trim()); assert.ok(hz > 0);
const report = { passed: false, build, executableSha256: hash(await readFile(binary)), fixture, manifest,
  reclaimEnabled: process.env.WEBER_RECLAIM !== '0',
  display: process.env.WEBER_TEST_DISPLAY, clockTicksPerSecond: hz,
  hardware: { cpu: (await readFile('/proc/cpuinfo', 'utf8')).match(/^model name\s+: (.*)$/m)?.[1],
    kernel: (await execute('uname', ['-srmo'])).stdout.trim() }, trials: [],
  method: {
    startup: 'One unscored launch, then fresh scored processes. Warm filesystem; packaged 500-line plaintext editor, native first presentation after two rAFs. TypeScript Worker is requested separately by OS F7. No cold-cache, network or optical scanout claim.',
    resources: 'Six-second windows, 250ms sampling, after two-second settling. /proc smaps_rollup PSS/RSS/private/anon/file and process utime+stime (all threads), one logical core =100%. Default host reclamation unless WEBER_RECLAIM=0; no forced GC, allocator replacement or engine memory reporter. Sampling controller, private compositor, Fcitx and external GPU allocations excluded.',
    processTree: 'Assert no descendant processes across all application threads; native workers are application threads. Fail instead of silently omitting an unexpected child or unreadable process counters.',
    typing: '80 OS keycode A presses, approximately 14 characters/sec, focused actual editor, every model update acknowledged and followed by native presentation. Trusted native input to next distinct post-ack present is a proxy; not input-to-visible-pixel latency. Per-change telemetry adds work.',
    lifetime: '30 dispose/recreate cycles, model count checked each cycle, then explicit editor/model disposal and Worker termination. Monaco module/global registries stay loaded; no claim that editor disposal alone terminates shared workers, and no whole-app leak proof.',
    statistics: 'Per-process medians and ranges, not independent smaps samples or statistical confidence. CPU thread deltas attribute surviving threads only; exited thread CPU remains in process total. No Electron/native-GUI/AOT comparison.'
  } };
const save = () => writeFile(output, JSON.stringify(report, null, 2)); await save();
function stat(text) {
  const end = text.lastIndexOf(')'), fields = text.slice(end + 2).trim().split(/\s+/);
  return { name: text.slice(text.indexOf('(') + 1, end), ticks: Number(fields[11]) + Number(fields[12]), start: fields[19], threads: Number(fields[17]) };
}
async function snapshot(pid, includeThreads = false) {
  const began = performance.now(), proc = stat(await readFile(`/proc/${pid}/stat`, 'utf8'));
  const tids = await readdir(`/proc/${pid}/task`), children = new Set(), threads = [];
  for (const tid of tids) {
    try {
      const list = await readFile(`/proc/${pid}/task/${tid}/children`, 'utf8');
      for (const child of list.trim().split(/\s+/).filter(Boolean)) children.add(child);
      if (includeThreads) threads.push({ tid, ...stat(await readFile(`/proc/${pid}/task/${tid}/stat`, 'utf8')) });
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  assert.equal(children.size, 0, 'Unexpected child process would invalidate process-only accounting');
  const rollup = await readFile(`/proc/${pid}/smaps_rollup`, 'utf8');
  const amount = name => { const match = rollup.match(new RegExp('^' + name + ':\\s+(\\d+)', 'm')); assert.ok(match, name); return Number(match[1]); };
  const point = { timeMs: Date.now(), monotonicMs: performance.now(), ticks: proc.ticks, start: proc.start,
    rssKiB: amount('Rss'), pssKiB: amount('Pss'), privateKiB: amount('Private_Clean') + amount('Private_Dirty'),
    anonKiB: amount('Pss_Anon'), fileKiB: amount('Pss_File'), threads: proc.threads,
    fds: (await readdir(`/proc/${pid}/fd`)).length, threadCounters: threads };
  assert.ok(point.pssKiB > 0 && point.rssKiB >= point.pssKiB && point.threads > 0);
  point.sampleWallMs = performance.now() - began; return point;
}
async function phase(app, name, activity) {
  const start = await snapshot(app.child.pid, true), samples = [start];
  // Bound concurrent sampling explicitly and propagate either activity or sampler failures.
  let finished = false;
  const sampling = (async () => { while (!finished) { await delay(250); if (!finished) samples.push(await snapshot(app.child.pid)); } })();
  sampling.catch(() => {});
  try { if (activity) await activity(); else await delay(6000); }
  finally { finished = true; await sampling; }
  const end = await snapshot(app.child.pid, true); samples.push(end);
  assert.equal(start.start, end.start); assert.ok(end.ticks >= start.ticks);
  const wallMs = end.monotonicMs - start.monotonicMs, cpuMs = (end.ticks - start.ticks) * 1000 / hz;
  const threadCpu = end.threadCounters.flatMap(thread => {
    const previous = start.threadCounters.find(old => old.tid === thread.tid && old.start === thread.start);
    return previous ? [{ name: thread.name, cpuMs: (thread.ticks - previous.ticks) * 1000 / hz }] : [];
  }).sort((a, b) => b.cpuMs - a.cpuMs);
  const memoryMiB = Object.fromEntries(['pss', 'rss', 'private', 'anon', 'file'].map(key => [key, distribution(samples.map(point => point[key + 'KiB'] / 1024))]));
  return { name, wallMs, cpuMs, cpuPercentOfOneCore: cpuMs / wallMs * 100, memoryMiB,
    fds: distribution(samples.map(point => point.fds)), threads: distribution(samples.map(point => point.threads)), threadCpu, samples };
}
let keys;
try {
  keys = await NativeKeys.open();
  for (let index = -1; index < trials; index++) {
    const app = await launch({ binary, application: fixture.application, engine: 'web', name: `monaco-resource/${prefix}trial-${index + 1}` }); keys.app = app;
    const trial = { index, scored: index >= 0, trace: app.path, phases: [] }; report.trials.push(trial); await save();
    try {
      const ready = await app.waitEvent(e => e.data.stage === 'ready', 'plain Monaco editor ready', 60000);
      assert.equal(ready.data.lines, 500);
      trial.initialWorkers = (await app.events()).filter(e => e.data.stage === 'resource-worker-created').map(e => e.data.label);
      assert.ok(!trial.initialWorkers.some(label => label === 'typescript' || label === 'javascript'), 'Do not initialize TS worker during UI startup');
      trial.viewport = ready.data.viewport;
      const first = await app.waitEvent(e => e.data.stage === 'first-app-present', 'first editor native presentation');
      trial.startup = { spawnToEditorPresentMs: first.unixTimeMs - app.spawnUnixMs, rustMainToEditorPresentMs: first.data.startupMs };
      await keys.activate();
      if (index >= 0) {
        await delay(2000); trial.phases.push(await phase(app, 'plaintext-idle'));
        await keys.key(65); const worker = await app.waitEvent(e => e.data.stage === 'resource-worker-ready', 'actual TS diagnostic reply', 60000);
        assert.equal(worker.data.lines, 500); assert.ok(worker.data.workers >= 1); trial.worker = worker.data;
        await delay(2000); trial.phases.push(await phase(app, 'typescript-idle'));
        const baseline = (await app.events()).length;
        trial.phases.push(await phase(app, 'native-typing', async () => {
          for (let i = 0; i < 80; i++) await keys.key(30);
          await app.waitEvent((e, position) => position >= baseline && e.data.stage === 'input-update' && e.data.changes === 80, '80 actual editor changes');
          const typed = await app.waitEvent((e, position) => position >= baseline && e.data.stage === 'resource-typing-done', 'actual inserted model text');
          assert.equal(typed.data.line, 'a'.repeat(80) + 'const line0: number = 0;');
          assert.equal(typed.data.length, ready.data.length + 80);
          await app.waitEvent((e, position) => position >= baseline && e.data.stage === 'input-present', 'native typed presentation');
        }));
        trial.inputPresentMs = distribution((await app.events()).slice(baseline).filter(e => e.data.stage === 'input-present').map(e => e.data.latencyMs));
        assert.ok(trial.inputPresentMs.n >= 75, 'Distinct presentations for the typed workload');
        await keys.key(66); const cycles = await app.waitEvent(e => e.data.stage === 'resource-cycles-done', '30 model/editor lifetimes', 90000);
        assert.equal(cycles.data.models, 1); assert.equal(cycles.data.cycles, 30); trial.cycles = cycles.data;
        await delay(2000); trial.phases.push(await phase(app, 'after-30-editors'));
        await keys.key(68); const disposed = await app.waitEvent(e => e.data.stage === 'resource-disposed', 'explicit worker termination');
        assert.equal(disposed.data.models, 0); trial.disposed = disposed.data;
        await delay(2000); trial.phases.push(await phase(app, 'disposed-idle'));
        const initial = trial.phases[1], final = trial.phases[3];
        trial.lifecycle = { pssIncreaseMiB: final.memoryMiB.pss.p50 - initial.memoryMiB.pss.p50,
          additionalFds: final.fds.p50 - initial.fds.p50, additionalThreads: final.threads.p50 - initial.threads.p50 };
        assert.ok(trial.lifecycle.additionalFds <= 4 && trial.lifecycle.additionalThreads <= 4, 'Bound editor resource accumulation');
      }
      await keys.key(88); assert.equal((await app.waitExit()).code, 0); trial.passed = true; await save();
      console.log(JSON.stringify({ trial: index, startup: trial.startup, phases: trial.phases.map(p => ({ name: p.name, pssMiB: p.memoryMiB.pss.p50, cpuPercent: p.cpuPercentOfOneCore, threads: p.threads.p50 })) }));
    } finally { keys.app = null; await app.stop(); }
  }
  const scored = report.trials.filter(trial => trial.scored);
  report.summary = {
    startupMs: distribution(scored.map(trial => trial.startup.spawnToEditorPresentMs)),
    workerFirstDiagnosticMs: distribution(scored.map(trial => trial.worker.durationMs)),
    phases: scored[0].phases.map((phase, index) => ({ name: phase.name,
      pssMiB: distribution(scored.map(trial => trial.phases[index].memoryMiB.pss.p50)),
      rssMiB: distribution(scored.map(trial => trial.phases[index].memoryMiB.rss.p50)),
      cpuPercentOfOneCore: distribution(scored.map(trial => trial.phases[index].cpuPercentOfOneCore)) })),
    lifecyclePssIncreaseMiB: distribution(scored.map(trial => trial.lifecycle.pssIncreaseMiB)),
    inputPresentProxyMs: distribution(scored.map(trial => trial.inputPresentMs.p50))
  };
  report.passed = true; await save(); console.log(JSON.stringify(report.summary, null, 2));
} catch (error) { report.error = String(error); await save(); throw error; }
finally { if (keys) await keys.close(); }
