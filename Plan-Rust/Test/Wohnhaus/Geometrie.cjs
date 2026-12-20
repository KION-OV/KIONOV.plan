// Geometrische Gegenprobe des synthetischen Wohnhauses. Diese Datei
// ist absichtlich vom Rust-Kern und von der Layoutbibliothek unabhängig.
const path=require('node:path')
const fs=require('node:fs')
const assert=require('node:assert/strict')
const {DatabaseSync}=require('node:sqlite')
const version=process.argv[2]||'0.9.5-01'
assert.match(version,/^[0-9.-]+$/)
const file=path.join(__dirname,version,'Wohnhaus.kplan')
const db=new DatabaseSync(file,{readOnly:true,enableLoadExtension:false})
db.exec('PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;')
const body=row=>JSON.parse(Buffer.from(row.body).toString('utf8'))
assert.equal(db.prepare('pragma quick_check').get().quick_check,'ok')
const header=body(db.prepare('select body from project where id=1').get())
const list=db.prepare('select * from objects order by local_id').all()
db.close()
const book=header.book,h=book.house
assert.equal(h.datum.ground,1)
assert.equal(h.levels.length,3)
const elevations=[-2.88,0,3.33]
const near=(x,y,note)=>assert.ok(Math.abs(x-y)<1e-7,note+' · '+x+' und '+y)
for(let i=1;i<3;i++){
  const p=h.levels[i].plate
  near(elevations[i]-elevations[i-1],h.levels[i-1].clear+p.slab+p.finish,'Ebenenabstand')
}
const objects=new Map(list.map(row=>[row.token,row]))
const all=new Map(list.map(row=>[row.local_id,body(row)]))
assert.equal(all.size,list.length)
assert.equal(objects.size,list.length)
for(const row of list){
  const {item,parameters}=all.get(row.local_id)
  assert.equal(item.id,row.local_id)
  assert.ok(header.levels[row.storey].includes(item.id))
  if(parameters.opening){
    const ref=parameters.opening
    assert.equal(ref.host.project,book.meta.uid)
    assert.equal(row.host,ref.host.token)
    const host=objects.get(row.host)
    assert.equal(host.kind,'WALL')
    assert.equal(host.storey,row.storey)
    assert.equal(item.host,host.local_id)
    const {a,b}=all.get(item.host).item
    const l=Math.hypot(b.x-a.x,b.y-a.y)
    const project=p=>((p.x-a.x)*(b.x-a.x)+(p.y-a.y)*(b.y-a.y))/l
    const x=project(item.a),y=project(item.b)
    near(Math.abs(x-y),ref.width,'Öffnungsbreite')
    near((x+y)/2,ref.center,'Öffnungsmitte')
    assert.equal(x>y,ref.reversed)
  }
}
const roof=book.volumes.bodies.find(v=>v.kind==='roof')
assert.equal(roof.level,header.other.find(x=>x.slot==='storey/2').token)
const angle=roof.angle*Math.PI/180
const across=roof.ring.map(p=>-p.x*Math.sin(angle)+p.y*Math.cos(angle))
const slope=roof.pitch*Math.PI/180
const bottom=elevations[2]+h.levels[2].clear+h.roof.slab
const eaves=elevations[2]+roof.z
near(eaves-roof.depth/Math.cos(slope),bottom,'Fuge zur obersten Decke')
const ridge=eaves+(Math.max(...across)-Math.min(...across))*Math.max(roof.ridge,1-roof.ridge)*Math.tan(slope)
assert.ok(ridge>9.7&&ridge<9.8)
const stairs=h.stairs.find(s=>s.lower===1)
const door=all.get(127).item
const host=all.get(door.host).item
const width=door.a.x-host.thick/2-Math.max(stairs.start.x,stairs.end.x)-stairs.width/2
assert.ok(width>1)
near(door.a.x,door.b.x,'Öffnung Achse')
assert.ok(door.a.y>door.b.y,'Flügel zum Anbau öffnet in die falsche Richtung')
// Prüfpunkte auf den Öffnungsbögen in der Ebene der Zeichnung. Das ist
// eine Prüfung der Lesbarkeit. Die Lüftungssymbole liegen in Deckenhöhe.
for(const id of [126,127]){
  const {a,b}=all.get(id).item
  for(const other of [128,129]){
    const p=all.get(other).item.a
    for(let i=0;i<=180;i++){
      const t=i*Math.PI/360
      const x=a.x+(b.x-a.x)*Math.cos(t)-(b.y-a.y)*Math.sin(t)
      const y=a.y+(b.y-a.y)*Math.cos(t)+(b.x-a.x)*Math.sin(t)
      assert.ok(Math.hypot(p.x-x,p.y-y)>0.21,'Symbol am Türbogen '+other)
    }
  }
}
const result={objekte:all.size,oeffnungen:list.filter(r=>r.host).length,geschosse_m:elevations,
  bezug_dach_m:bottom,traufe_m:eaves,first_m:ridge,abstand_treppenlauf_zur_innenkante_m:width,
  pruefung:'Synthetische Modell- und Darstellungskontrolle. Keine baurechtliche Prüfung.'}
console.log(JSON.stringify(result))
fs.writeFileSync(path.join(__dirname,version+'-Geometrie.json'),JSON.stringify(result,null,2)+'\n')
