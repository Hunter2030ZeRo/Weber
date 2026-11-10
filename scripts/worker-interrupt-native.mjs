import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {mkdir,writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {launch,execute} from './native-desktop.mjs';
assert.ok(process.env.WEBER_TEST_DISPLAY?.startsWith('isolated GNOME'));
assert.ok(!process.env.DBUS_SESSION_BUS_ADDRESS?.includes('/run/user/'));
await mkdir('artifacts/monaco-optimization',{recursive:true});
const binary=resolve(process.env.WEBER_HOST??'target/optimized/release/weber-servo'),label=process.env.WEBER_OPT_LABEL??'worker-interrupt';
assert.match(label,/^[a-z0-9-]+$/);
const build=JSON.parse((await execute(binary,['--build-info'])).stdout);
const html=`<!doctype html><meta charset="utf-8"><p>Worker interrupt delivery regression</p><script>
const retained=[],errors=[];let liveErrors=0,terminated=0;
window.addEventListener('error',e=>{errors.push({source:'window',message:e.message});e.preventDefault()});
const run=(type,mode)=>new Promise((done,reject)=>{
 const worker=new Worker('/worker.js?mode='+mode,{type});retained.push(worker);
 const timeout=setTimeout(()=>reject(Error('Worker timed out: '+type+' '+mode)),5000);
 worker.onerror=e=>{e.preventDefault();if(mode==='live'&&e.message.includes('expected-live')){liveErrors++;worker.terminate();clearTimeout(timeout);done()}else errors.push({source:type,message:e.message})};
 worker.onmessage=e=>{if(e.data==='ready')worker.postMessage('go');if(e.data==='entered'){worker.terminate();terminated++;clearTimeout(timeout);done()}};
});
(async()=>{try{
 for(const type of ['classic','module']){await run(type,'live');for(let i=0;i<30;i++)await run(type,'interrupt');for(let i=0;i<10;i++)await run(type,'init')}
 await new Promise(done=>setTimeout(done,300));
 weberHostCall(JSON.stringify({action:'telemetry',data:{stage:'worker-interrupt-result',passed:errors.length===0&&liveErrors===2&&terminated===80,errors,liveErrors,terminated,retained:retained.length}}));
}catch(error){weberHostCall(JSON.stringify({action:'telemetry',data:{stage:'worker-interrupt-result',passed:false,error:String(error),errors}}))}
requestAnimationFrame(()=>requestAnimationFrame(()=>location.href='weber://close'))})();
</script>`;
const server=createServer((req,res)=>{
 if(req.url.startsWith('/worker.js')){res.writeHead(200,{'Content-Type':'text/javascript'});res.end(req.url.includes('mode=init')?"postMessage('entered');while(true){}":"onmessage=()=>{"+(req.url.includes('mode=live')?"throw new Error('expected-live')":"postMessage('entered');while(true){}")+"};postMessage('ready');");}
 else{res.writeHead(200,{'Content-Type':'text/html'});res.end(html)}
});await new Promise(done=>server.listen(0,'127.0.0.1',done));let app;
try{
 app=await launch({binary,url:'http://127.0.0.1:'+server.address().port,engine:'web',name:'monaco-optimization/'+label});
 const result=(await app.waitEvent(e=>e.data.stage==='worker-interrupt-result','Worker interrupt regression',60000)).data;
 await writeFile('artifacts/monaco-optimization/'+label+'.json',JSON.stringify({build,...result,trace:app.path},null,2));
 console.log(JSON.stringify(result));assert.equal(result.passed,true);assert.equal((await app.waitExit()).code,0);
}finally{if(app)await app.stop();await new Promise(done=>server.close(done))}
