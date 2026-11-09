// OS-thread reclamation must not depend on GC collecting the Worker wrapper.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile, readdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { launch, NativeKeys, execute, waitFor, delay } from './native-desktop.mjs';
import { fingerprint } from './source-fingerprint.mjs';

assert.ok(process.env.WEBER_TEST_DISPLAY?.startsWith('isolated GNOME'));
assert.ok(!process.env.DBUS_SESSION_BUS_ADDRESS?.includes('/run/user/'));
const binary = resolve(process.env.WEBER_HOST ?? 'target/optimized/release/weber-servo');
const build = JSON.parse((await execute(binary, ['--build-info'])).stdout);
assert.equal(build.sourceHash, (await fingerprint()).sourceHash);
const cases = ['idle', 'busy', 'early', 'self-close', 'nested'];
const html = `<!doctype html><meta charset="utf-8"><p>Native Worker lifetime regression</p><script>
const report=data=>weberHostCall(JSON.stringify({action:'telemetry',data}));
const retained=[];let next=0,busy=false,lateMessages=0;
window.addEventListener('error',e=>report({stage:'failure',message:e.message}));
window.addEventListener('unhandledrejection',e=>report({stage:'failure',message:String(e.reason)}));
window.addEventListener('keydown',async e=>{
 if(e.key==='F12'){location.href='weber://close';return;}
 if(e.key==='F8'){
  const worker=new Worker('/worker.js?mode=busy');retained.push(worker);
  await new Promise(resolve=>worker.onmessage=resolve);
  report({stage:'worker-owner-close-ready'});return;
 }
 if(e.key!=='F7')return;
 e.preventDefault();if(busy)throw Error('Overlapping worker cases');busy=true;
 const mode=${JSON.stringify(cases)}[next++];if(!mode)throw Error('Unexpected worker case');
 for(let i=0;i<3;i++){
  const worker=new Worker('/worker.js?mode='+mode);retained.push(worker);let terminated=false;
  const ready=new Promise(resolve=>{worker.onmessage=()=>{if(terminated)lateMessages++;else resolve();};worker.onerror=e=>report({stage:'failure',message:e.message});});
  if(mode!=='early')await ready;
  terminated=true;worker.terminate();worker.terminate();worker.postMessage('after-termination');
 }
 report({stage:'worker-case-done',mode,retained:retained.length,lateMessages});busy=false;
});
requestAnimationFrame(()=>requestAnimationFrame(()=>report({stage:'ready'})));
</script>`;
const server = createServer((request, response) => {
  const url = new URL(request.url, 'http://localhost');
  if (url.pathname === '/') { response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(html); return; }
  if (url.pathname !== '/worker.js') { response.writeHead(404).end(); return; }
  const mode = url.searchParams.get('mode');
  const script = mode === 'nested' ? "const child=new Worker('/worker.js?mode=idle');child.onmessage=()=>postMessage('ready');" :
    "onmessage=()=>postMessage('late');postMessage('ready');" + (mode === 'busy' ? 'while(true){}' : mode === 'self-close' ? 'close();' : '');
  response.writeHead(200, { 'Content-Type': 'text/javascript' }).end(script);
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const report = { passed: false, build, cases: [], display: process.env.WEBER_TEST_DISPLAY,
  reclaimEnabled: process.env.WEBER_RECLAIM !== '0',
  scope: 'Three workers each: idle, executing an infinite JS loop, termination immediately after construction, self-close then terminate, and a parent owning an idle child. Retain every JS Worker wrapper, repeat terminate and postMessage after termination, require actual OS worker threads to exit without GC. HTTP native window; not all worker fetch failures, module teardown or lifetime conformance.' };
let app, keys;
async function workers() {
  const result = [];
  for (const tid of await readdir(`/proc/${app.child.pid}/task`)) {
    try {
      const name = (await readFile(`/proc/${app.child.pid}/task/${tid}/comm`, 'utf8')).trim();
      if (name.startsWith('WW:')) result.push({ tid, name });
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  return result;
}
try {
  app = await launch({ binary, engine: 'web', url: `http://127.0.0.1:${server.address().port}/`, name: 'monaco-resource/worker-lifetime' });
  report.trace = app.path; keys = await NativeKeys.open(); keys.app = app;
  await app.waitEvent(e => e.data.stage === 'ready', 'worker fixture ready'); await keys.activate();
  const baseline = await workers(); assert.equal(baseline.length, 0);
  assert.ok(!(await app.events()).some(e => e.data.stage === 'memory-reclaim'), 'No reclamation before resource release');
  for (const [index, mode] of cases.entries()) {
    await keys.key(65);
    const result = await app.waitEvent(e => e.data.stage === 'worker-case-done' && e.data.mode === mode, mode + ' termination', 15000);
    assert.equal(result.data.retained, (index + 1) * 3); assert.equal(result.data.lateMessages, 0);
    const start = performance.now();
    await waitFor(async () => (await workers()).length === 0, mode + ' OS worker thread exit', 5000);
    await delay(100);
    assert.equal((await workers()).length, 0);
    report.cases.push({ ...result.data, remainingWorkers: await workers(), observedReclaimMs: performance.now() - start });
  }
  await waitFor(async () => (await app.events()).filter(e => e.data.stage === 'worker-runtime-released').length >= 18,
    'all runtime releases reach the embedder');
  if (process.env.WEBER_RECLAIM !== '0') {
    await app.waitEvent(e => e.data.stage === 'memory-reclaim', 'coalesced worker reclamation');
  }
  const events = await app.events();
  report.runtimeReleases = events.filter(e => e.data.stage === 'worker-runtime-released').length;
  assert.equal(report.runtimeReleases, 18, 'Every worker, including nested children, releases its runtime');
  report.reclaims = events.filter(e => e.data.stage === 'memory-reclaim').map(e => e.data);
  if (process.env.WEBER_RECLAIM === '0') assert.equal(report.reclaims.length, 0);
  await keys.key(66);
  await app.waitEvent(e => e.data.stage === 'worker-owner-close-ready', 'busy worker before owner closure');
  assert.equal((await workers()).length, 1);
  await keys.key(88); assert.equal((await app.waitExit()).code, 0);
  report.ownerCloseWithBusyWorker = true;
  assert.ok(!(await app.events()).some(e => e.data.stage === 'failure'));
  report.passed = true; console.log('Worker lifetime: 5/5 native cases, runtime release/reclamation and owner closure with a busy worker passed.');
} catch (error) { report.error = String(error); if (app?.child.exitCode === null) report.remainingWorkers = await workers(); throw error; }
finally {
  await writeFile('artifacts/monaco-resource/worker-lifetime.json', JSON.stringify(report, null, 2));
  if (keys) await keys.close(); if (app) await app.stop(); await new Promise(done => server.close(done));
}
