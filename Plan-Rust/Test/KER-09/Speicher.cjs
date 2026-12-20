'use strict'
// Unabhängige Prüfung der Reihenfolge, Prüfwerte und Endgeometrie mit Node.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),assert=require('node:assert/strict')
const {DatabaseSync}=require('node:sqlite')
const name=process.argv[2]||'Speicher-0.9.6'
if(!/^(Speicher|Komplex)-\d+\.\d+\.\d+(-\d+)?$/.test(name))throw Error('Ordnername prüfen')
const big=name.startsWith('Komplex-')
const dir=path.join(__dirname,name)
const report=JSON.parse(fs.readFileSync(path.join(dir,'Vergleich.json'),'utf8'))
const file=path.join(dir,'Bueropark.kplan')
const db=new DatabaseSync(file,{readOnly:true})
const sql=s=>db.prepare(s)
const n=big?500000:107904
const hash=()=>crypto.createHash('sha256')
function u64(n){const b=Buffer.alloc(8);b.writeBigUInt64LE(BigInt(n));return b}
function u32(n){const b=Buffer.alloc(4);b.writeUInt32LE(n);return b}
function feed(h,v){if(typeof v==='string')v=Buffer.from(v,'utf8');h.update(u64(v.length)).update(v)}
assert.equal(sql('PRAGMA integrity_check').get().integrity_check,'ok')
const header=sql('SELECT body FROM project WHERE id=1').get().body
const all=sql('SELECT * FROM revisions ORDER BY number').all()
assert.equal(all.length,big?3:11)
let prev=''
for(const [i,r] of all.entries()){
  assert.equal(r.number,i+1)
  assert.equal(r.parent,prev)
  assert.equal(r.objects,n)
  assert.equal(r.written,i?1:n)
  assert.equal(r.removed,0)
  assert.equal(r.digest,hash().update('KIONOV.plan/2/revision\0').update(u64(i+1)).update(prev).update(r.content).update(u64(n)).update(u64(r.written)).update(u64(0)).digest('hex'))
  if(i)assert.equal(r.content,all[i%2].content)
  prev=r.digest
}
assert.notEqual(all[0].content,all[1].content)
const h=hash().update('KIONOV.plan/2/content\0')
feed(h,header);h.update(u64(n))
let count=0
// Node 23 kann eine nur über den Iterator erreichbare Anweisung vorzeitig
// freigeben. Die Anweisung bis zum letzten Datensatz in Reichweite halten.
const reader=sql('SELECT * FROM objects ORDER BY token')
for(const row of reader.iterate()){
  feed(h,row.token);h.update(u32(row.storey)).update(u32(row.local_id))
  feed(h,row.kind);feed(h,row.host||'');feed(h,row.body)
  count++
}
assert.equal(typeof reader.iterate,'function')
assert.equal(count,n)
assert.equal(h.digest('hex'),all.at(-1).content)
assert.equal(report.objekte,n)
assert.equal(report.rueckpruefung,true)
const object=sql('SELECT * FROM objects WHERE token=?').get(report.fenster.token)
const final=JSON.parse(Buffer.from(object.body))
assert.equal(final.item.id,report.id)
assert.equal(object.kind,'WINDOW')
assert.deepEqual(final.parameters.opening,report.vorher)
assert.equal(report.nachher.host.token,object.host)
assert.ok(Math.abs(report.nachher.center-report.vorher.center-.125)<1e-10)
if(!big){
  const original=fs.readFileSync(path.resolve(__dirname,'../Campus/Bueropark-xxl.json'))
  assert.equal(hash().update(original).digest('hex'),report.quelle)
  const entry=JSON.parse(original).items.find(o=>o.id===report.id)
  assert.deepEqual(final.item,entry)
} else {
  assert.ok(fs.statSync(file).size>64*1024*1024)
  const media=JSON.parse(Buffer.from(header)).book.media
  assert.equal(media.length,1)
  const ids=Object.values(media[0].hashes)
  assert.equal(ids.length,2)
  for(const id of ids){
    assert.match(id,/^[a-f0-9]{64}$/)
    assert.equal(hash().update(fs.readFileSync(path.join(file+'.Daten',id+'.bin'))).digest('hex'),id)
  }
}
assert.equal(report.schritte.length,all.length-1)
for(const [i,s] of report.schritte.entries()){
  assert.equal(s.stand.number,i+2)
  assert.equal(s.stand.digest,all[i+1].digest)
  assert.equal(s.geschrieben,1)
  assert.equal(s.gelesen,s.mit_sitzung?1:n*2)
  assert.equal(s.codiert,s.mit_sitzung?1:n)
  assert.ok(s.ms>0)
}
const timing=withSession=>{
  const a=report.schritte.filter(s=>s.mit_sitzung===withSession).map(s=>s.ms).sort((a,b)=>a-b)
  return a.length ? {n:a.length,min:a[0],median:+((a[(a.length-1)>>1]+a[a.length>>1])*.5).toFixed(2),max:a.at(-1)} : null
}
const result={datei:name,byte:fs.statSync(file).size,objekte:n,revisionen:all.length,fenster:report.id,integritaet:'ok',inhalte:2,mit_sitzung_ms:timing(true),ohne_sitzung_ms:timing(false),ohne_aenderung_ms:report.ohne_aenderung_ms,oeffnen_ms:report.oeffnen_ms,erneut_oeffnen_ms:report.erneut_oeffnen_ms}
db.close()
fs.writeFileSync(path.join(__dirname,name+'-Gegenprobe.json'),JSON.stringify(result,null,2)+'\n')
console.log(JSON.stringify(result))
