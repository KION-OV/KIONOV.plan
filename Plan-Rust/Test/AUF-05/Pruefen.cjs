// Unabhängige Kontrolle am exportierten KPLAN und an allen Originaldateien.
// Keine Aufrufe der Produktbibliotheken oder des Rust-Kalibrierverfahrens.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const {DatabaseSync}=require('node:sqlite'),{createHash}=require('node:crypto')
const run=process.argv[2]||'0.9.7'
assert(/^[a-zA-Z0-9._-]+$/.test(run)&&!run.startsWith('.'))
const dir=path.join(__dirname,run),read=f=>JSON.parse(fs.readFileSync(f,'utf8'))
const r=read(path.join(dir,'Pruefung.json'))
const t=read(path.join(__dirname,'Sollwerte.json'))
const sha=file=>createHash('sha256').update(fs.readFileSync(file)).digest('hex')
const distance=([x,y],[u,v])=>Math.hypot(x-u,y-v)
const close=(a,b,tol=1e-8)=>assert(Math.abs(a-b)<tol,JSON.stringify({a,b,tol}))
const db=new DatabaseSync(path.join(dir,'Kalibrierung.kplan'),{readOnly:true})
const saved=JSON.parse(Buffer.from(db.prepare('SELECT body FROM project WHERE id=1').get().body).toString())
assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check,'ok')
assert.equal(db.prepare('SELECT max(number) AS n FROM revisions').get().n,r.revision)
let count=db.prepare('SELECT count(*) AS n FROM objects').get().n
assert(count>0);db.close()
const catalog=saved.book.cameras,profile=catalog.items[catalog.active]
assert.deepEqual(profile,r.profil)
assert.equal(profile.origin,'Example')
assert.equal(profile.spacing_mm,25)
assert.equal(r.nutzung_am_bestand,false)
assert.equal(r.massstab_gebaeude,null)
assert.equal(profile.samples.length,10)
let lens=profile.lens,errors={}
assert.deepEqual(lens.size,t.camera.size)
for(const k of ['fx','fy','cx','cy','k1','k2','p1','p2']){
  errors[k]=lens[k]-t.camera[k]
  close(lens[k],t.camera[k],k[0]==='c'||k[0]==='f'?0.20:0.004)
}
function project([x,y],l){
 const s=x*x+y*y,c=1+s*(l.k1+l.k2*s)
 return [l.cx+l.fx*(x*c+2*l.p1*x*y+l.p2*(3*x*x+y*y)),l.cy+l.fy*(y*c+l.p1*(x*x+3*y*y)+2*l.p2*x*y)]
}
function direction([a,b,c,tx,ty,tz],i){
 const n=Math.hypot(a,b,c),u=a/n,v=b/n,w=c/n
 const co=Math.cos(n),si=Math.sin(n),d=1-co
 const x=i%8-3.5,y=Math.floor(i/8)-2.5
 const z=tz+x*(w*u*d-v*si)+y*(w*v*d+u*si)
 assert(z>0)
 return [(tx+x*(co+u*u*d)+y*(u*v*d-w*si))/z,(ty+x*(v*u*d+w*si)+y*(co+v*v*d))/z]
}
const checks=new Set([1,6,10,13,19,20,25,30,36,41,46])
let fitting=[],validation=[],centers=[],files=[]
for(let j=0;j<t.views.length;j++){
 const {photo,pose}=profile.samples[j],ideal=t.views[j]
 assert.equal(ideal.file,photo.name)
 assert.equal(ideal.sha256,photo.digest)
 assert.equal(ideal.sha256,sha(path.join(__dirname,'Messfeld',ideal.file)))
 assert.deepEqual(photo.size,lens.size)
 assert.equal(photo.centers.length,48)
 const first=photo.centers[0]
 const flip=distance(first,ideal.centers[47])<distance(first,ideal.centers[0])
 let deviations=[]
 for(let i=0;i<48;i++){
  const truth=ideal.centers[flip?47-i:i],measurement=photo.centers[i]
  const reproj=project(direction(pose,i),lens)
  const err=distance(reproj,measurement)
  ;(checks.has(i)?validation:fitting).push(err)
  const delta=distance(measurement,truth)
  centers.push(delta);deviations.push(delta)
  assert(delta<0.2,String(delta))
 }
 files.push({datei:photo.name,sha256:photo.digest,abweichung_max_px:Math.max(...deviations)})
}
function p95(a){return [...a].sort((a,b)=>a-b)[Math.ceil(0.95*a.length)-1]}
const rms=Math.sqrt(fitting.reduce((s,n)=>s+n*n,0)/fitting.length)
assert.equal(fitting.length,370);assert.equal(validation.length,110)
assert.equal(fitting.length,r.angepasst);assert.equal(validation.length,r.kontrollen)
close(rms,r.rms_px);close(p95(validation),r.kontrolle_p95_px);close(Math.max(...validation),r.kontrolle_max_px)
assert(p95(validation)<0.05)
assert.equal(r.raster.length,221)
const inverse=r.raster.map(s=>distance(project(s.strahl,lens),s.pixel))
assert(Math.max(...inverse)<1e-6)
const summary={version:r.version,revision:r.revision,modellobjekte:count,abweichung:errors,marken:centers.length,marken_max_px:Math.max(...centers),anpassung:fitting.length,rms_px:rms,kontrollen:validation.length,p95_px:p95(validation),max_px:Math.max(...validation),rueckprojektionen:inverse.length,rueckfehler_max_px:Math.max(...inverse)}
fs.writeFileSync(path.join(dir,'Gegenprobe.json'),JSON.stringify({...summary,files},null,2)+'\n')
console.log(summary)
