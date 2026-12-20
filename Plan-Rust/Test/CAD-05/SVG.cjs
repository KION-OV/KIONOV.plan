// Geometrie im eigenständigen SVG nach dem Export im echten Browser lesen.
const {chromium}=require('playwright')
const assert=require('node:assert/strict')
const os=require('node:os'),fs=require('node:fs'),path=require('node:path')
const {pathToFileURL}=require('node:url')
const name=process.argv[2]||fs.readFileSync(path.join(__dirname,'Letzter-Kontur.txt'),'utf8').trim()
assert(/^0\.[\d.]+-(Kontur|Lokal)-\d+$/.test(name))
const folder=path.join(__dirname,name)
const bin=path.join(os.homedir(),'AppData/Local/ms-playwright/chromium_headless_shell-1217/chrome-headless-shell-win64/chrome-headless-shell.exe')
;(async()=>{
 const b=await chromium.launch({executablePath:bin})
 const issues=[]
 try{
  const p=await b.newPage({offline:true,viewport:{width:1440,height:900}})
  p.on('pageerror',err=>issues.push(err.message))
  p.on('request',req=>{if(!req.url().startsWith('file:'))issues.push('External request '+req.url())})
  await p.goto(pathToFileURL(path.join(folder,'Nische.svg')).href)
  const data=await p.evaluate(()=>{
   const paths=[...document.querySelectorAll('path')]
   if(paths.length!==1)throw Error('Ein Profil erwartet')
   const c=paths[0], pt=(x,y)=>new DOMPoint(x,y)
   const hit=(x,y)=>c.isPointInFill(pt(x,y))
   const bb=c.getBBox(), at=c.getPointAtLength(8+Math.PI/2)
   return {pfade:paths.length,zwischen:[hit(2,2),hit(2.64,2),hit(2.66,2),hit(1.5,4.5),hit(1.5,4.39),hit(6.99,3),hit(7.01,3),hit(3,5.74),hit(3,5.76)],bbox:[bb.x,bb.y,bb.width,bb.height],rand:c.getTotalLength(),bogenmitte:[at.x,at.y],regel:getComputedStyle(c).fillRule}
  })
  assert.deepEqual(issues,[])
  assert.deepEqual(data.zwischen,[false,false,true,false,true,true,false,true,false])
  assert.equal(data.regel,'evenodd')
  const near=(a,b,t)=>assert(Math.abs(a-b)<t,JSON.stringify([a,b,t]))
  data.bbox.forEach((v,i)=>near(v,[0,0,7,5.75][i],0.00005))
  data.bogenmitte.forEach((v,i)=>near(v,[7,3][i],0.002))
  near(data.rand,29.024947552513254,0.005)
  const result={ordner:name,chromium:b.version(),...data,extern:issues}
  fs.writeFileSync(path.join(folder,'SVG-Browser.json'),JSON.stringify(result,null,2))
  console.log(result)
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
