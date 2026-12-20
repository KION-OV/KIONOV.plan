// Lokaler Vergleich der drei synthetischen ENT-01-Prüfmappen. Keine Produkt- oder Kundendaten.
const fs = require('node:fs'), path = require('node:path')
const { createHash } = require('node:crypto')
const assert = require('node:assert/strict')
const { pathToFileURL } = require('node:url')
const { chromium } = require('playwright')
const [dest, ...folders] = process.argv.slice(2).filter(s=>!s.startsWith('--'))
assert(dest && folders.length===3 && !fs.existsSync(dest),'Neues Ziel, dann drei geprüfte H1-Mappen angeben')
const keys = new Map([
  ['549cfa5d2ef673e35ada68e1caf88ba4c04bd1a5893953d99e312bfcc7f2ac6f','A'],
  ['9b5fe7a119c7cd8358dfc3dc39283da53d435cc17f42802380145c940b4e4bf5','B'],
  ['259fd049582f772feed7af59011421601f63cbf77c0d5d475a8e022dcfa23581','C']
])
const kits = {}
for (const src of folders) {
  const raw=fs.readFileSync(path.join(src,'Entwurf.kmoebel'))
  const id=keys.get(createHash('sha256').update(raw).digest('hex'))
  assert(id && !kits[id])
  const blob=JSON.parse(raw)
  const files=String(fs.readFileSync(path.join(src,'SHA256.txt'))).trim().split(/\r?\n/)
  const entries = new Map()
  for (const row of files) {
    const [,hash,file]=row.match(/^([a-f0-9]{64})  ([a-z0-9]+\.[a-z]+)$/i)||[]
    assert(file && !entries.has(file))
    const data=fs.readFileSync(path.join(src,file))
    assert.equal(createHash('sha256').update(data).digest('hex'),hash)
    entries.set(file,data)
  }
  assert.equal(entries.size,blob.design.boards.length+9)
  assert(entries.get('Entwurf.kmoebel').equals(raw))
  const cut=String(entries.get('Zuschnitt.csv')).trimEnd().split(/\r?\n/).slice(1)
  const sheets=new Set(cut.map(s=>s.split(';')[0]))
  assert(cut.every(line=>line.endsWith(';2800;2070;10;3.2')))
  assert(!sheets.has('OFFEN'))
  kits[id]={src,entries,design:blob.design,sheets:sheets.size}
}
fs.mkdirSync(dest)
for(const [id,k] of Object.entries(kits)){
  fs.mkdirSync(path.join(dest,id))
  for(const [name,data] of k.entries) fs.writeFileSync(path.join(dest,id,name),data)
  fs.copyFileSync(path.join(k.src,'SHA256.txt'),path.join(dest,id,'SHA256.txt'))
  fs.copyFileSync(k.src+'.pdf',path.join(dest,id+'-Teile.pdf'))
  fs.copyFileSync(k.src+'-Zuschnitt.pdf',path.join(dest,id+'-Zuschnitt.pdf'))
}
function elevation(id){
  const k=kits[id], s=k.design.system
  const w=s.bays.reduce((sum,b)=>sum+b.width,0), h=s.toe+s.height+s.top
  assert(w===2700 && h===920)
  let x=0, g='<rect y="40" width="2700" height="780" fill="#243731"/><rect width="2700" height="40" fill="#b68e67"/><path d="M-50 920H2750" stroke="#859499" stroke-width="4"/>'
  for(const [i,b] of s.bays.entries()){
    if(b.kind==='Gap')g+='<rect x="'+x+'" y="40" width="'+b.width+'" height="780" fill="#f3f6f7"/><text x="'+(x+b.width/2)+'" y="458" fill="#52616e">Nische</text>'
    g+='<text x="'+(x+b.width/2)+'" y="1060">M0'+(i+1)+' · '+b.width+'</text>'
    x+=b.width
  }
  for(const [i,a] of k.design.boards.entries()){
    if(!/^M0[134] Front/.test(a.name))continue
    const [x,,z]=a.pos, [u,,v]=a.dims
    const ref='T'+String(i+1).padStart(3,'0')
    const color=a.decor===3?'#b3a89b':'#6f8677'
    g+='<a href="'+id+'/Werkstatt.html#'+ref+'"><title>'+ref+' · '+u+' × '+v+' mm</title><rect x="'+x+'" y="'+(h-z-v)+'" width="'+u+'" height="'+v+'" fill="'+color+'" stroke="#2c403c" stroke-width="4"/></a>'
  }
  return '<svg viewBox="-50 -10 2800 1120" text-anchor="middle" font-size="68" aria-label="Ansicht der Küchenfronten">'+g+'</svg>'
}
function links(id){
  return '<nav><a href="'+id+'/Werkstatt.html">Werkstatt</a><a href="'+id+'/Zuschnitt.html">Zuschnitt</a><a href="'+id+'-Teile.pdf">Teilblätter PDF</a><a href="'+id+'-Zuschnitt.pdf">Zuschnitt PDF</a></nav>'
}
function example(id,name){
  const k=kits[id]
  return '<section><small>'+id+'　/　'+k.design.boards.length+' Teile　·　'+k.sheets+' Rohplatten</small><h2>'+name+'</h2>'+elevation(id)+links(id)+'</section>'
}
const index=path.resolve(dest,'index.html')
fs.writeFileSync(index,`<!doctype html><html lang="de"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline'"><title>Wohnhaus am Hang · KIONOV.plan</title><style>
*{box-sizing:border-box}body{margin:0 auto;padding:24px 4%;max-width:1390px;background:#f3f6f7;color:#182f39;font:15px/1.5 'Segoe UI',sans-serif}header,footer,nav{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:12px}header{border-bottom:1px solid #ccd8dc;padding-bottom:16px}header b{font-size:21px;letter-spacing:-.8px}header i{font-weight:300;font-style:normal}small,header span{color:#08685f;font-weight:600}h1{font-size:clamp(25px,3vw,40px);margin:28px 0 0;letter-spacing:-1px}h2{font-size:clamp(18px,2vw,24px);margin:4px 0 18px;line-height:1.25}p{margin:4px 0 22px;color:#455b66}main{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:20px}section{padding:24px;background:white;border:1px solid #dfe7ea;border-radius:6px}svg{display:block;width:100%;margin-bottom:20px}svg a:hover rect,svg a:focus rect{stroke:#003339;stroke-width:16;filter:brightness(1.12)}nav{justify-content:flex-start;gap:12px 17px;font-size:14px}a{color:#08695f;text-underline-offset:3px}nav a:first-child{background:#08786e;color:white;border-radius:5px;text-decoration:none;padding:7px 12px}aside{margin:24px 0}footer{border-top:1px solid #ccd8dc;padding:18px 0}footer b{font-size:16px}@media(max-width:930px){main{grid-template-columns:1fr}section{padding:16px}}@media print{body{background:white}nav{display:none}main{grid-template-columns:1fr 1fr}*{print-color-adjust:exact}}</style>
<header><b>KIONOV<i>.plan</i></b><span>Wohnhaus am Hang　/　EG　/　Küche</span></header>
<h1>Vier Auszüge statt drei</h1><p>Beide Zeilen messen 2.700 × 630 × 920 mm. Ein Klick auf eine Front öffnet ihr Teilblatt.</p>
<main>${example('A','M03 in Eukalyptusgrün')}${example('B','M03 in Kaschmirgrau')}</main>
<aside><b>Für die Tischlerei</b><p>Variante B benötigt 0,681 m² zusätzliches Dekor U702. Die vier Fronten haben je 896 mm Fertigbreite. Zwei sind 192 mm hoch, zwei 193 mm. Restbestand prüfen. Das Rechenbeispiel verwendet ganze Platten mit 2.800 × 2.070 mm.</p>
<b>Entwurf zur Prüfung · keine Maschinenfreigabe</b><p>Die Ansichten zeigen die Fronten und die reservierte Gerätenische. Schubkästen, Beschläge, Geräteausschnitte, Anschlüsse und Sockelfüße bleiben offen. Dekore sind farblich angenähert.</p></aside>
<footer><b>C　/　Unterschrank mit acht Bodenträgerbohrungen</b>${links('C')}</footer></html>`)
async function verify(){
  const browser=await chromium.launch(process.argv.includes('--edge')?{channel:'msedge'}:{})
  try{
    const p=await browser.newPage({offline:true})
    await p.goto(pathToFileURL(index).href)
    for(const width of [390,720,1024,1280,1440]){
      await p.setViewportSize({width,height:900})
      assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth))
    }
    const links=await p.locator('a').evaluateAll(nodes=>nodes.map(a=>a.getAttribute('href')))
    assert.equal(links.length,27)
    for(const link of links){
      const [f,id]=link.split('#')
      assert(fs.existsSync(path.join(dest,f)))
      if(id)assert(String(fs.readFileSync(path.join(dest,f))).includes('id="'+id+'"'))
    }
    await p.screenshot({path:dest+'.png',fullPage:true})
    await p.locator('a[href="B/Werkstatt.html#T016"]').click()
    await p.waitForURL('**/Werkstatt.html#T016')
    console.log('Offline OK · 5 Breiten · 27 Links · B / T016')
  }finally{await browser.close()}
}
verify().catch(e=>{console.error(e);process.exitCode=1})
