'use strict'
// Testet exakt die entpackte lokale Anwendung und beide im Paket enthaltenen
// Sicherungen. Im Entwicklungsbaum kann der Browserlauf vorab ohne Paket laufen.
const {chromium}=require('playwright')
const assert=require('node:assert/strict')
const fs=require('node:fs'),path=require('node:path'),os=require('node:os')
const {pathToFileURL}=require('node:url')
const pkg=process.argv[2]||''
if(pkg&&!/^CAD-NG-\d+\.\d+\.\d+-[0-9A-F]{10}$/.test(pkg))throw Error('Ungültiger Paketname')
const src=pkg?path.resolve(__dirname,'../Paket',pkg,'Mobil'):__dirname
const base=pkg?src:path.resolve(__dirname,'../Test/AUF-02/Referenz')
const target=path.resolve(__dirname,'../Test/AUF-02',pkg||'Lokale-Vorprobe')
const bin=path.join(os.homedir(),'AppData/Local/ms-playwright/chromium_headless_shell-1217/chrome-headless-shell-win64/chrome-headless-shell.exe')
const pass='Nur für die lokale Probe · 3941'
const root=pathToFileURL(path.resolve(src,'Aufmass.html')).href
const cameraName='Chromium-Probe.kaufnahme'
const fail=[],steps=[]
function manifest(file){
  const c=require('node:crypto'),b=fs.readFileSync(path.join(base,file))
  const header=b.subarray(0,48),zero=Buffer.alloc(4)
  assert.equal(header.subarray(0,8).toString(),'KIONCAM1')
  assert.equal(header.readUInt32LE(12),600000)
  const key=c.pbkdf2Sync(pass,header.subarray(20,36),600000,32,'sha256')
  const cipher=c.createDecipheriv('aes-256-gcm',key,Buffer.concat([header.subarray(36,44),zero]))
  const msg=b.subarray(48,48+header.readUInt32LE(44))
  cipher.setAuthTag(msg.subarray(-16))
  cipher.setAAD(Buffer.concat([header,zero]))
  const p=JSON.parse(Buffer.concat([cipher.update(msg.subarray(0,-16)),cipher.final()]))
  return [p.id,p.revision,p.changed]
}
async function roundtrip(b,file,w,h){
  const c=await b.newContext({offline:true,isMobile:true,hasTouch:true,viewport:{width:w,height:h}})
  const p=await c.newPage()
  p.setDefaultTimeout(25000)
  p.on('request',req=>{if(/^https?:/.test(req.url())) fail.push('Netzversuch')})
  p.on('pageerror',err=>fail.push(err.message))
  await p.goto(root)
  await p.locator('[data-do=restore]').first().click()
  await p.locator('dialog [name=backup]').setInputFiles(path.join(base,file))
  await p.locator('dialog [name=pass]').fill(pass)
  await p.locator('dialog [type=submit]').click()
  await p.locator('dialog').waitFor({state:'hidden'})
  await p.locator('.face').waitFor()
  await p.reload()
  await p.locator('.face').waitFor()
  const check=await p.evaluate(async()=>{
    const db=await new Promise(r=>{const x=indexedDB.open('kionov-plan-aufnahme');x.onsuccess=()=>r(x.result)})
    const read=n=>new Promise(r=>{const x=db.transaction(n).objectStore(n).getAll();x.onsuccess=()=>r(x.result)})
    const list=await read('projects'),blobs=await read('files')
    const project=list[0]
    const hashes=[]
    for(const blob of blobs){
      const values=new Uint8Array(await crypto.subtle.digest('SHA-256',await blob.arrayBuffer()))
      hashes.push(Array.from(values,n=>n.toString(16).padStart(2,'0')).join(''))
    }
    db.close()
    return {stand:[project.id,project.revision,project.changed],projekte:list.length,name:project.name,masse:project.controls.map(m=>[m.role,m.mm]),belege:project.captures.map(f=>[f.name,f.ext,f.bytes]),hashes}
  })
  assert.equal(check.projekte,1)
  assert.deepEqual(check.stand,manifest(file))
  if(file===cameraName){
    assert.deepEqual(check.belege.map(f=>f[1]),['png','jpg'])
    assert.equal(check.masse.length,1)
    assert.equal(check.hashes.length,2)
  }else{
    assert.equal(check.name,'Kontrollraum')
    assert.deepEqual(check.belege,[['Messraum.ply','ply',207572]])
    assert.deepEqual(check.masse,[['scale',4000],['control',6000],['detail',1750],['fabrication',910]])
    assert.deepEqual(check.hashes,['4a717f8d6c1b145310472e6be877fcbfe4bd05dd92e85f6c762b3ac8d67368e4'])
  }
  if(await p.locator('#areas').isHidden())await p.locator('[data-do=menu]').first().click()
  await p.locator('#areas [data-do=go][data-id=files]').click()
  await p.locator('[data-do=evidence]').first().waitFor()
  await p.screenshot({path:path.join(target,file.replace('.kaufnahme','.png')),animations:'disabled'})
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1))
  steps.push({file,w,h,...check})
  await c.close()
}
;(async()=>{
  fs.mkdirSync(target,{recursive:true})
  const b=await chromium.launch({executablePath:bin})
  try{
    await roundtrip(b,'Raum.kaufnahme',320,568)
    await roundtrip(b,cameraName,390,844)
    assert.deepEqual(fail,[])
    const summary={ordner:pkg||'Entwicklung',offline:true,netzversuche:0,beispiele:steps}
    fs.writeFileSync(path.join(target,'Probe.json'),JSON.stringify(summary,null,2))
    console.log(JSON.stringify(summary))
  }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
