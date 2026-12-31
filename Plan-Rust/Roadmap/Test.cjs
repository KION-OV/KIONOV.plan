const {chromium}=require('playwright')
const assert=require('node:assert/strict'),os=require('node:os'),path=require('node:path'),fs=require('node:fs'),{pathToFileURL}=require('node:url')
const entry=pathToFileURL(path.resolve(__dirname,'../Roadmap.html')).href
const rows=fs.readFileSync(path.resolve(__dirname,'../Roadmap.md'),'utf8').split(/\r?\n/).filter(s=>/^\| [A-Z]+-\d+ \|/.test(s)).map(s=>s.split('|').map(v=>v.trim()))
const complete=rows.filter(r=>r[3]==='Erledigt').length
const ready=rows.filter(r=>r[3]==='Geplant'&&r[6].split(',').every(id=>id.trim()==='–'||rows.some(dep=>dep[1]===id.trim()&&dep[3]==='Erledigt')))
const first=rows.find(r=>r[3]==='Aktiv')||ready[0]||rows.find(r=>r[3]!=='Erledigt')
const browser=process.argv.includes('--edge')?{channel:'msedge'}:{}
;(async()=>{
 const b=await chromium.launch({...browser})
 const issues=[]
 try{
 const p=await b.newPage({offline:true,viewport:{width:1440,height:900},reducedMotion:'reduce'})
 p.setDefaultTimeout(4000)
 p.on('pageerror',err=>issues.push(err.message))
 p.on('request',req=>{if(!/^(file|data|blob):/.test(req.url()))issues.push('External request '+req.url())})
 await p.goto(entry)
 await p.evaluate(()=>document.fonts.ready)
 const version=fs.readFileSync(path.resolve(__dirname,'../Cargo.toml'),'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1]
 assert((await p.innerText('#subtitle')).startsWith('Version '+version+' · '))
 const cards=p.locator('#tasks button')
 assert(await cards.count()>0)
 if(first)assert.equal(await p.locator('#tasks [data-id="'+first[1]+'"]').count(),1)
 await p.screenshot({path:path.resolve(__dirname,'../Test/Roadmap.png')})
 await p.click('#ready');assert.equal(await cards.count(),ready.length)
 assert.deepEqual(await p.locator('#tasks .start').evaluateAll(nodes=>nodes.map(el=>el.parentElement.dataset.id)),ready.map(r=>r[1]))
 await p.click('#clear');await p.fill('#q','Luftnetz')
 const ducts=rows.filter(r=>[r[2],r[7],r[8]].join(' ').toLowerCase().includes('luftnetz')).map(r=>r[1])
 assert(ducts.length>=2)
 assert.deepEqual(await cards.evaluateAll(nodes=>nodes.map(el=>el.dataset.id)),ducts)
 await p.fill('#q','LUE-02');assert.equal(await cards.count(),1)
 await p.click('#details [data-id="TGA-01"]');assert.match(await p.innerText('#details'),/3D-Netzstruktur/)
 await p.selectOption('#state','Erledigt');assert.equal(await cards.count(),complete)
 await p.click('#clear');await p.selectOption('#area','KI')
 const agentIds=rows.filter(r=>r[1].startsWith('KI-')).map(r=>r[1]).sort()
 for(let n=1;n<=17;n++)assert(agentIds.includes('KI-'+String(n).padStart(2,'0')))
 assert.deepEqual(await cards.evaluateAll(nodes=>nodes.map(el=>el.dataset.id).sort()),agentIds)
 await p.selectOption('#prio','P2');assert.equal(await cards.count(),0)
 await p.click('#clear');await p.click('[data-step="*"]');assert.equal(await cards.count(),rows.length)
 assert(rows.filter(r=>r[3]==='Aktiv').length<=3)
 for(const [section,n] of Object.entries({GPU:8,KER:9,AUF:16,DET:6,STR:18,EUR:10,IFC:14,KOD:7,PLN:19,LAND:15,ENT:5})){
   await p.selectOption('#area',section)
   assert.equal(await cards.count(),n)
 }
 for(const width of [1440,1280,1024,840,390]){
  await p.setViewportSize({width,height:820})
  await p.click('#clear');await p.click('[data-step="0.8"]');await p.click('#tasks [data-id="CAD-02"]')
  const over=await p.evaluate(()=>document.documentElement.scrollWidth-innerWidth)
  assert(over<=1,'Overflow '+width+' '+over)
  assert.match(await p.innerText('#details'),/Auswahlrahmen/)
  if(width===390)await p.click('#return')
 }
 await p.goto(entry+'#KI-03');await p.reload()
 assert.match(await p.innerText('#details'),/Detaillierung mit Abhängigkeiten/)
 await p.evaluate(()=>Object.defineProperty(navigator,'clipboard',{value:{writeText:async t=>{window.copied=t}},configurable:true}))
 await p.click('#copy')
 assert.match(await p.evaluate(()=>window.copied),/KI-03.*KI-02, BIM-04/)
 assert.deepEqual(issues,[])
 console.log('Offline Roadmap OK. '+rows.length+' Pakete, '+complete+' erledigt, Abhängigkeiten, 5 Breiten, Filter und Direktlink.')
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
