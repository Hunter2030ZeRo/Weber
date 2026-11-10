import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {mkdir,writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {launch,execute} from './native-desktop.mjs';
assert.ok(process.env.WEBER_TEST_DISPLAY?.startsWith('isolated GNOME'));
assert.ok(!process.env.DBUS_SESSION_BUS_ADDRESS?.includes('/run/user/'));
await mkdir('artifacts/monaco-optimization',{recursive:true});
const label=process.env.WEBER_OPT_LABEL??'offset-geometry';
assert.match(label,/^[a-z0-9-]+$/);
const binary=resolve(process.env.WEBER_HOST??'target/optimized/release/weber-servo');
const build=JSON.parse((await execute(binary,['--build-info'])).stdout);
const html=`<!doctype html><meta charset="utf-8"><style>
body{margin:0}.other{position:absolute;width:20px;height:20px;left:300px}
#parent{position:relative;overflow:auto;width:300px;height:200px;border:2px solid}
#probe{position:absolute;left:17px;top:23px;width:120px;height:40px;padding:5px;border:3px solid;box-sizing:content-box}
</style><div id="parent"><div id="probe">measure</div></div><script>
const report=data=>weberHostCall(JSON.stringify({action:'telemetry',data}));
const parent=document.getElementById('parent'),probe=document.getElementById('probe');
const checks=[];const check=(name,yes)=>{checks.push({name,passed:!!yes});if(!yes)throw Error(name)};
try{
 for(let i=0;i<1500;i++){const el=document.createElement('div');el.className='other';el.style.top=(i%35*20)+'px';el.textContent='x';document.body.append(el)}
 check('border-box size',probe.offsetWidth===136&&probe.offsetHeight===56);
 check('positioned parent',probe.offsetParent===parent);
 check('position offsets',probe.offsetLeft===17&&probe.offsetTop===23);
 probe.style.transform='scale(2)';
 check('offset size ignores transform',probe.offsetWidth===136&&probe.offsetHeight===56);
 check('transformed rect still changes',Math.abs(probe.getBoundingClientRect().width-272)<0.1);
 probe.style.width='140px';probe.style.height='60px';
 check('pending layout is flushed',probe.offsetWidth===156&&probe.offsetHeight===76);
 probe.style.display='none';check('hidden has no box',probe.offsetWidth===0&&probe.offsetHeight===0&&probe.offsetParent===null);
 probe.style.display='block';probe.style.position='fixed';check('fixed parent is null',probe.offsetParent===null&&probe.offsetWidth===156);
 probe.style.position='absolute';probe.style.transform='none';
 parent.style.height='20px';parent.scrollTop=10;
 check('scroll preserves offset dimensions',probe.offsetWidth===156&&probe.offsetHeight===76);
 check('scroll preserves position offsets',probe.offsetLeft===17&&probe.offsetTop===23);
 probe.remove();check('detached has no box',probe.offsetWidth===0&&probe.offsetHeight===0&&probe.offsetParent===null);
 parent.append(probe);check('reattachment refreshes layout',probe.offsetWidth===156&&probe.offsetParent===parent);
 parent.style.display='none';check('hidden ancestor removes box',probe.offsetWidth===0&&probe.offsetParent===null);
 parent.style.display='block';
 const table=document.createElement('table'),row=table.insertRow(),cell=row.insertCell(),span=document.createElement('span');
 span.textContent='inline text';cell.append(span);document.body.append(table);
 check('static table cell parent',span.offsetParent===cell&&span.offsetWidth>0&&span.offsetHeight>0);
 table.remove();
 const flex=document.createElement('div');flex.style.cssText='display:flex;width:90px;height:70px';document.body.append(flex);
 check('flex dimensions',flex.offsetWidth===90&&flex.offsetHeight===70);
 flex.style.writingMode='vertical-rl';check('vertical physical dimensions',flex.offsetWidth===90&&flex.offsetHeight===70);
 flex.style.display='contents';check('display contents has no own box',flex.offsetWidth===0&&flex.offsetHeight===0&&flex.offsetParent===null);
 flex.remove();
 document.body.offsetWidth;
 const start=performance.now();let total=0;
 for(let i=0;i<300;i++){
   probe.style.transform='translateX('+(i%2)+'px)';
   total+=probe.offsetWidth+probe.offsetHeight+(probe.offsetParent===parent?1:0);
 }
 const durationMs=performance.now()-start;
 check('all dynamic reads correct',total===300*(156+76+1));
 // Position queries must still build the fresh spatial tree after the size-only reads.
 probe.style.left='31px';check('position query stays fresh',probe.offsetLeft===31);
 const rect=probe.getBoundingClientRect();check('rect sees last transform',Math.abs(rect.left-34)<0.1);
 report({stage:'geometry-result',passed:true,checks,iterations:300,durationMs});
}catch(error){report({stage:'geometry-result',passed:false,checks,error:String(error)})}
requestAnimationFrame(()=>requestAnimationFrame(()=>{location.href='weber://close'}));
</script>`;
const server=createServer((req,res)=>{res.writeHead(200,{'Content-Type':'text/html'});res.end(html)});
await new Promise(done=>server.listen(0,'127.0.0.1',done));let app;
try{
 app=await launch({binary,url:'http://127.0.0.1:'+server.address().port+'/',engine:'web',name:'monaco-optimization/'+label});
 const result=(await app.waitEvent(e=>e.data.stage==='geometry-result','geometry test',60000)).data;
 await writeFile('artifacts/monaco-optimization/'+label+'.json',JSON.stringify({build,...result,trace:app.path},null,2));
 assert.equal(result.passed,true,JSON.stringify(result));assert.equal((await app.waitExit()).code,0);
 console.log(JSON.stringify(result));
 const budget=process.argv.find(s=>s.startsWith('--budget-ms='))?.slice(12);
 if(budget)assert.ok(result.durationMs<=Number(budget),'Geometry cost '+result.durationMs+' exceeds budget '+budget);
}finally{if(app)await app.stop();await new Promise(done=>server.close(done))}
