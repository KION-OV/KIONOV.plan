// Externe Gegenprobe anhand der tatsächlich gespeicherten Dateien.
// Eingabe ist ausschließlich der Pfad des synthetischen Testlaufs.
const path=require('node:path')
const fs=require('node:fs')
const assert=require('node:assert/strict')
const hash=bytes=>require('node:crypto').createHash('sha256').update(bytes).digest('hex')
const dir=path.resolve(__dirname,process.argv[2]||'0.9.5-01')
const list=fs.readdirSync(dir)
const read=name=>fs.readFileSync(path.join(dir,name))
const text=name=>read(name).toString('utf8').replace(/^\uFEFF/,'')
function one(end) {
  const match=list.filter(f=>f.endsWith(end))
  assert.equal(match.length,1,end)
  return match[0]
}
function parse(name){
  return text(name).split(/\r?\n/).filter(Boolean).map(line=>{
    let val='',row=[],quoted=false
    for(let i=0;i<line.length;i++){
      const c=line[i]
      if(c==='"'&&quoted&&line[i+1]==='"'){val+=c;i++}
      else if(c==='"')quoted=!quoted
      else if(c===';'&&!quoted){row.push(val);val=''}
      else val+=c
    }
    assert.equal(quoted,false,'Unvollständige Zelle')
    row.push(val)
    return row
  })
}
const num=v=>Number(v.replace(',','.'))
const manifest=JSON.parse(text('Manifest.json'))
assert.equal(manifest.status,'DRAFT')
assert.equal(manifest.sheets,3)
for(const f of manifest.files){
  assert.equal(path.basename(f.name),f.name)
  assert.equal(read(f.name).length,f.bytes,f.name)
}
assert.equal(read('Wohnhaus.kplan').subarray(0,16).toString(),'SQLite format 3\0')
const pdf=read(one('.pdf')).toString('latin1')
assert.ok(pdf.startsWith('%PDF-'))
const pages=Array.from(pdf.matchAll(/\/MediaBox \[0 0 ([\d.]+) ([\d.]+)\]/g))
assert.equal(pages.length,3)
for(const [_,w,h] of pages){
  assert.ok(Math.abs(Number(w)*25.4/72-594)<.02)
  assert.ok(Math.abs(Number(h)*25.4/72-420)<.02)
}
const ifc=text(one('.ifc'))
const storeys=ifc.split(/\r?\n/).filter(l=>l.includes('=IFCBUILDINGSTOREY('))
assert.equal(storeys.length,3)
for (const z of [-2.88,0,3.33]){
  assert.ok(storeys.some(l=>Math.abs(Number(l.split(',').at(-1).split(')')[0])-z)<1e-6),'IFC-Z '+z)
}
const count=kind=>ifc.split('=IFC'+kind+'(').length-1
assert.equal(count('WALL')+count('WALLSTANDARDCASE'),39)
assert.equal(count('WINDOW')+count('DOOR'),38)
const phases=parse('Phasen.csv').slice(1)
assert.ok(phases.some(r=>r[0]==='Rückbau'&&r[1]==='EG'&&r[3]==='24'))
assert.ok(phases.some(r=>r[0]==='Neubau'&&r[1]==='EG'&&r[3]==='127'))
const star=phases.find(r=>r[0]==='Bestand'&&r[3]==='24')
const out=phases.find(r=>r[0]==='Rückbau'&&r[3]==='24')
const add=phases.find(r=>r[0]==='Neubau'&&r[3]==='127')
assert.equal(star[2],out[2])
assert.notEqual(add[2],star[2])
const rooms=parse(one('-Rooms.csv'))
assert.ok(rooms.some(row=>row.some(v=>v.includes('Wintergarten'))))
const pts=parse('Anschluesse.csv').slice(1)
const edges=parse('Strecken.csv').slice(1)
const nodes=new Map(pts.map(row=>[row[1],row]))
assert.equal(nodes.size,pts.length)
assert.equal(new Set(pts.map(r=>r[0])).size,7)
const elev={'1. UG':-2.88,'EG':0,'1. OG':3.33}
let vertical=0
for(const p of pts) {
  assert.ok(Object.hasOwn(elev,p[4]),p[4])
  assert.ok(Math.abs(num(p[9])-num(p[8])-elev[p[4]])<.002,p.join(' '))
}
for(const a of edges){
  const u=nodes.get(a[2]),v=nodes.get(a[3])
  assert.ok(u&&v,'Zielknoten fehlt')
  assert.equal(a[0],u[0])
  assert.equal(a[0],v[0])
  const length=Math.hypot(...[6,7,9].map(k=>num(u[k])-num(v[k])))
  assert.ok(Math.abs(length-num(a[6]))<.002,a.join(' '))
  if(u[4]!==v[4])vertical++
}
assert.equal(vertical,14)
const hierarchy=parse('Projektstruktur.csv').slice(1)
assert.ok(!hierarchy.some(r=>r[5]==='Bezug prüfen'))
assert.ok(hierarchy.some(r=>r[2].endsWith('/ Anbau')&&r[4].includes('#125')))
const measures = parse('Messungen.csv').slice(1)
assert.equal(measures.length,4)
for(const [id,expected,target,checked] of [[121,4000,20,'Im Zielbereich'],[122,6000,20,'Nachmessen'],[125,2800,5,'Im Zielbereich'],[127,1600,null,'Vor Ort prüfen']]){
  const m=measures.find(r=>r[0]==='WH-'+id)
  assert.ok(m,'Beleg #'+id)
  assert.equal(num(m[9]),expected)
  assert.equal(num(m[10]),expected-num(m[6]))
  assert.equal(m[11]?num(m[11]):null,target)
  assert.equal(m[12],checked)
  assert.equal(m[13],'')
}
assert.equal(new Set(measures.map(m=>m[4])).size,4)
assert.equal(measures.filter(m=>m[5]==='Kontrolle Gebäude').length,2)
assert.equal(measures.filter(m=>m[5]==='Kontrolle Detail').length,1)
assert.equal(measures.filter(m=>m[5]==='Fertigungsmaß').length,1)
const result={beispiel:'Wohnhaus mit Anbau',typ:'Synthetische Rechen- und Dateikontrolle',dateien:manifest.files.length,
  A2:pages.length,ebenen_m:elev,waende:39,türen_und_fenster:38,rueckbau:24,neubau:127,netzpunkte:pts.length,
  strecken:edges.length,geschosswechsel:vertical,zuordnungen:hierarchy.filter(r=>r[5]==='direkt').length,
  messungen:measures.length,nachmessen_mm:num(measures.find(m=>m[0]==='WH-122')[10]),
  kplan_sha256:hash(read('Wohnhaus.kplan')),ifc_sha256:hash(read(one('.ifc'))),pdf_sha256:hash(read(one('.pdf')))}
console.log(JSON.stringify(result))
fs.writeFileSync(path.join(__dirname,path.basename(dir)+'-Gegenprobe.json'),JSON.stringify(result,null,2)+'\n')
