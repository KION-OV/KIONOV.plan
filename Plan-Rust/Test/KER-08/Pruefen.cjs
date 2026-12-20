// Unabhängige Prüfung der lokalen XYH-Abbildung, der KPLAN-Revision,
// der Kontrollpunkte und des IFC4-Weltbezugs mit eigener Matrixrechnung.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path')
const {DatabaseSync}=require('node:sqlite')
const name=process.argv[2]||'0.9.7'
assert(/^[a-zA-Z0-9._-]+$/.test(name)&&!name.startsWith('.'))
const dir=path.join(__dirname,name),read=f=>fs.readFileSync(path.join(dir,f),'utf8'),parse=f=>JSON.parse(read(f))
const db=new DatabaseSync(path.join(dir,'Vermessung.kplan'),{readOnly:true})
const saved=JSON.parse(Buffer.from(db.prepare('SELECT body FROM project WHERE id=1').get().body).toString())
const count=db.prepare('SELECT count(*) AS n FROM objects').get().n
assert.equal(count,116)
assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check,'ok')
db.close()
const frame=parse('Vermessung.json')
assert.deepEqual(saved.book.coordinates,frame.bezug)
const control=read('Abweichungen.csv').trim().split(/\r?\n/).slice(1).map(l=>l.split(';'))
assert.equal(control.length,5)
assert.equal(control.filter(x=>x[1]==='Pass').length,3)
const key=control.find(x=>x[0]==='K1')
assert.deepEqual(key.slice(-4).map(Number),[-3,-4,-2,5])
const cases=parse('Koordinaten.json')
assert.equal(cases.length,425)
let maxForward=0,maxInverse=0
for(const {abbildung:t,lokal:q,gitter:v,rueckweg:b} of cases){
  let angle=t.angle*Math.PI/180
  // Von der in CAD nach unten zeigenden Y-Achse auf ein mathematisch
  // rechtshändiges System wechseln. Mit einer homogenen Matrix drehen.
  const a=Math.cos(angle)*t.scale,c=Math.sin(angle)*t.scale
  const M=[[a,-c,0,t.grid[0]],[c,a,0,t.grid[1]],[0,0,1,t.grid[2]]]
  const u=[q[0]-t.local[0],t.local[1]-q[1],q[2]-t.local[2],1]
  const projected=M.map(r=>r.reduce((n,x,i)=>n+x*u[i],0))
  const diff=(x,y)=>Math.hypot(...x.map((v,i)=>v-y[i]))
  maxForward=Math.max(maxForward,diff(projected,v))
  maxInverse=Math.max(maxInverse,diff(b,q))
}
assert(maxForward<2e-8&&maxInverse<2e-8)
const local=read('Wohnhaus-lokal.ifc'),ifc=read('Wohnhaus.ifc')
const lines=(s,k)=>s.split(/\r?\n/).filter(t=>t.includes('='+k+'('))
const single=k=>{const a=lines(ifc,k);assert.equal(a.length,1);return a[0]}
const args=l=>l.slice(l.indexOf('(')+1,-2).split(',')
assert.equal(lines(local,'IFCMAPCONVERSION').length,0)
const [context,crs,...params]=args(single('IFCMAPCONVERSION'))
assert.equal(context,single('IFCGEOMETRICREPRESENTATIONCONTEXT').split('=')[0])
assert.equal(crs,single('IFCPROJECTEDCRS').split('=')[0])
assert(single('IFCPROJECTEDCRS').includes("Beispielgitter M1"))
const pt=args(single('IFCGEOMETRICREPRESENTATIONCONTEXT')).at(-1)
const rotated=ifc.split(/\r?\n/).find(l=>l.startsWith(pt+'=IFCDIRECTION(('))
const [nx,ny]=args(rotated).map(t=>Number(t.replace(/[()]/g,'')))
const azimuth=Math.atan2(nx,ny)*180/Math.PI
assert(Math.abs(azimuth-(Math.atan2(.6,.8)*180/Math.PI-2.2))<1e-7)
const [east,north,z,co,si,k]=params.map(Number)
assert.equal(k,1)
let maxIfc=0
for(const {role,local:p,grid:q} of frame.bezug.pairs){
  if(role!=='Tie')continue
  const [x,y,h]=[p[0],-p[1],p[2]]
  const converted=[east+k*(co*x-si*y),north+k*(si*x+co*y),z+k*h]
  maxIfc=Math.max(maxIfc,Math.hypot(...q.map((v,i)=>v-converted[i])))
}
assert(maxIfc<1e-7)
for(const name of ['IFCCARTESIANPOINT','IFCWALL','IFCWINDOW','IFCDOOR','IFCBUILDINGSTOREY']){
  const values=s=>lines(s,name).map(row=>row.substring(row.indexOf('=')).replace(/#\d+/g,'#')).sort()
  assert(values(ifc).length>0,name)
  assert.deepEqual(values(ifc),values(local))
}
let result={varianten:cases.length,objekte:count,vorwaerts_max_m:maxForward,rueckwaerts_max_m:maxInverse,ifc_passpunkte_max_m:maxIfc,nordwinkel_grad:azimuth,kontrolle_k1_mm:{lage:5,hoehe:-2},geometrie_identisch:true}
fs.writeFileSync(path.join(dir,'Gegenprobe.json'),JSON.stringify(result,null,2)+'\n')
console.log(result)
