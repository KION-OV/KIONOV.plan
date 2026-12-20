'use strict'
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),assert=require('node:assert/strict')
const {DatabaseSync}=require('node:sqlite')
const key=process.argv[2]||'0.9.6'
if(!/^\d+\.\d+\.\d+(-\d+)?$/.test(key))throw Error('Ordnername prüfen')
const dir=path.join(__dirname,key)
const report=JSON.parse(fs.readFileSync(path.join(dir,'Ergebnis.json'),'utf8'))
const expected=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../../target/Aufnahmeproben/Raum-gross.kaufnahme.json'),'utf8'))
function digest(b){return crypto.createHash('sha256').update(b).digest()}
const check=name=>{
  const file=path.join(dir,name+'.kplan')
  const db=new DatabaseSync(file,{readOnly:true})
  const data=JSON.parse(Buffer.from(db.prepare('SELECT body FROM project WHERE id=1').get().body).toString())
  const rows=db.prepare('SELECT number,objects,written,removed FROM revisions ORDER BY number').all()
  const sql=db.prepare('PRAGMA integrity_check').get()
  db.close()
  assert.equal(sql.integrity_check,'ok')
  assert.equal(rows.at(-1).objects,116)
  const expectedRows=name==='Wohnhaus'?[[1,116,116,0],[2,116,0,0]]:[[1,116,116,0],[2,115,0,1],[3,116,1,0]]
  assert.deepEqual(rows.map(r=>[r.number,r.objects,r.written,r.removed]),expectedRows)
  const {media,survey}=data.book
  assert.equal(media.length,2)
  assert.equal(survey.observations.length,5)
  const last=survey.observations.at(-1)
  assert.equal(last.measured_mm,1750)
  assert.equal(last.sigma_mm,2)
  assert.equal(last.role,'detail')
  assert.equal(last.segment.element.id,124)
  assert.equal(last.mobile.project,media[0].data.id)
  assert.equal(last.mobile.measure,media[0].data.controls[2].id)
  const folder=file+'.Daten'
  assert.equal(fs.readdirSync(folder).length,3)
  const info=[]
  for(const entry of media)for(const f of entry.data.captures){
    const sha=entry.hashes[f.id];assert.match(sha,/^[a-f0-9]{64}$/)
    const b=fs.readFileSync(path.join(folder,sha+'.bin'))
    assert.equal(b.length,f.bytes)
    assert.equal(digest(b).toString('hex'),sha)
    const fragments=[]
    for(let i=0;i<b.length;i+=1048576)fragments.push(digest(b.subarray(i,i+1048576)))
    assert.equal(digest(Buffer.concat(fragments)).toString('hex'),f.checksum)
    if(f.ext==='ply'){
      assert.equal(sha,expected.sha256_ply)
      assert.equal(sha,report.scan_sha256)
      assert.equal(b.length,expected.bytes_ply)
      assert.equal(fragments.length,expected.bloecke)
      assert(b.length>64*1024**2)
      const start=b.indexOf('end_header\n')+11
      assert.equal(b.length-start,expected.punkte*15)
      const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity]
      for(let i=start;i<b.length;i+=15)for(let k=0;k<3;k++){
        const v=b.readFloatLE(i+4*k)
        min[k]=Math.min(min[k],v);max[k]=Math.max(max[k],v)
      }
      assert(min.every(n=>n===0))
      assert(max.every((n,k)=>Math.abs(n-expected.abmessungen_m[k])<.000001))
    }
    info.push({name:f.name,bytes:b.length,sha256:sha})
  }
  const bytes=fs.statSync(file).size
  assert(bytes<1048576)
  return {name,bytes,rows,info}
}
const original=check('Wohnhaus'),copy=check('Kopie')
assert.deepEqual(original.info,copy.info)
const csv=fs.readFileSync(path.join(dir,'Feldbuch.csv'),'utf8')
assert(csv.includes('1750,000000')&&csv.includes('Mobiles Aufmaß'))
const result={typ:'Unabhängige lokale Kontrolle via SQLite, SHA-256 und PLY',version:report.version,original,copy,punkte:expected.punkte,abmessungen_m:expected.abmessungen_m}
fs.writeFileSync(path.join(__dirname,key+'-Gegenprobe.json'),JSON.stringify(result,null,2))
console.log(JSON.stringify({version:report.version,kplan:original.bytes,medien:original.info.map(f=>f.bytes),punkte:expected.punkte,revisionen:original.rows.length,kopie:copy.rows.length,aufnahmeGeometrieZeilen:original.rows[1].written}))
