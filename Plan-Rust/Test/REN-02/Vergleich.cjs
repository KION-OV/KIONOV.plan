const {chromium}=require('playwright')
const assert=require('node:assert/strict'),os=require('node:os'),path=require('node:path'),fs=require('node:fs'),{pathToFileURL,fileURLToPath}=require('node:url')
const entry=pathToFileURL(path.resolve(__dirname,'Vergleich.html')).href
const browser=process.argv.includes('--edge')?{channel:'msedge'}:{}
;(async()=>{
 const b=await chromium.launch({...browser,headless:true,args:['--disable-background-networking']})
 try{
 const out=[]
 for(const [width,height,k] of [[1440,900,1],[1280,720,1],[904,690,1.5],[720,622,1.25],[390,844,1],[1130,648,1]]){
  const c=await b.newContext({offline:true,viewport:{width,height},deviceScaleFactor:k})
  const p=await c.newPage(),errs=[]
  p.on('pageerror',e=>errs.push(e.message))
  p.on('requestfailed',r=>errs.push(r.url()))
  p.on('request',r=>{if(!r.url().startsWith("file:///"))errs.push(r.url())})
  await p.goto(entry)
  await p.evaluate(()=>document.fonts.ready)
  const nav=p.locator('nav button')
  assert.equal(await nav.count(),6)
  const indexes=[]
  for(let i=0;i<6;i++){
   await nav.nth(i).click()
   await p.waitForFunction(i=>document.querySelectorAll('nav button')[i].getAttribute('aria-current')==='page',i)
   await p.evaluate(async()=>{await Promise.all([...document.images].map(im=>im.decode()));await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))})
   const n=await p.evaluate(()=>{
     const box=s=>document.querySelector(s).getBoundingClientRect()
     const imgs=['#left','#right'].map(k=>box(k))
     return {w:document.documentElement.scrollWidth,h:document.documentElement.scrollHeight,
        ok:imgs[0].width===imgs[1].width&&imgs[0].height===imgs[1].height&&imgs[0].x===imgs[1].x&&imgs[0].y===imgs[1].y&&Math.abs(imgs[0].width/imgs[0].height-1.6)<.002,
        img:[Math.round(imgs[0].width),Math.round(imgs[0].height)],logo:box('.brand img').width/box('.brand img').height,
        links:Array.from(document.links,a=>a.href)}
   })
   assert(n.ok&&n.w<=width+1&&n.img[0]>300,JSON.stringify({width,i,n}))
   for(const link of n.links){
     assert(link.startsWith("file:///"))
     assert(fs.statSync(fileURLToPath(link)).size>100)
   }
   const slider=p.locator('#split')
   if(i===0||i===1&&width===1280||width===390&&i===5){
    await p.screenshot({path:path.join(__dirname,'Vergleich-'+width+'-'+i+'.png'),fullPage:true})
   }
   await slider.focus()
   await p.keyboard.press('ArrowRight')
   assert.equal(await slider.inputValue(),'55')
   const r=await slider.boundingBox()
   await p.mouse.move(r.x+r.width*.55,r.y+r.height*.5);await p.mouse.down();await p.mouse.move(r.x+r.width*.78,r.y+r.height*.6,{steps:5});await p.mouse.up()
   assert(Math.abs(Number(await slider.inputValue())-78)<2)
   for(const [x,v] of [['left','100%'],['right','0%'],['both','78%']]){
     await p.locator('[data-mode='+x+']').click()
     const css=await p.locator('#pic').evaluate(e=>e.style.getPropertyValue('--at'))
     assert(Math.abs(parseInt(css)-parseInt(v))<2)
   }
   await p.locator('summary').click()
   assert.equal(await p.locator('details[open]').count(),1)
   await p.locator('summary').click()
   indexes.push({i,width:n.w,height:n.h,picture:n.img,links:n.links.length,aspect:n.logo})
  }
  await p.goto(entry+'#Innen')
  await p.waitForFunction(()=>document.querySelector('#title').textContent.includes('Erdgeschoss'))
  assert.deepEqual(errs,[])
  out.push({width,height,k,indexes})
  console.log(width,height,indexes.length,indexes[0].picture,indexes[0].aspect)
  await c.close()
 }
 fs.writeFileSync(path.join(__dirname,'Vergleich-Test.json'),JSON.stringify(out,null,2))
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
