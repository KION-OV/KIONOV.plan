// Das PNG der CAD-Anwendung ist RGBA8 ohne Interlacing. Dekodiert werden nur
// lokal erzeugte Prüfaufnahmen. Die Bildpunkte selbst bleiben unverändert.
const fs=require('node:fs'),path=require('node:path'),zlib=require('node:zlib'),assert=require('node:assert/strict')
const file=(...names)=>path.join(__dirname,...names)
const read=(...names)=>JSON.parse(fs.readFileSync(file(...names),'utf8'))
const base=read('Grundlage','Messung.json')
const run=read('Messung.json')
const f=(n,d=1)=>Number(n).toLocaleString('de-DE',{minimumFractionDigits:d,maximumFractionDigits:d})
const png=name=>{
 const b=fs.readFileSync(name)
 assert.equal(b.toString('ascii',1,4),'PNG')
 const w=b.readUInt32BE(16),h=b.readUInt32BE(20)
 assert.equal(b.readUInt8(24),8)
 assert.equal(b.readUInt8(25),6)
 assert.equal(b.readUInt8(28),0)
 assert(w>0&&w<=8192&&h>0&&h<=8192)
 const parts=[]
 for(let i=8;i<b.length;){
  const n=b.readUInt32BE(i),tag=b.toString('ascii',i+4,i+8)
  if(tag==='IDAT')parts.push(b.subarray(i+8,i+8+n))
  i+=n+12
 }
 const raw=zlib.inflateSync(Buffer.concat(parts),{maxOutputLength:(w*4+1)*h})
 const out=Buffer.alloc(w*h*4)
 let i=0,j=0
 for(let y=0;y<h;y++){
  const mode=raw[i++]
  assert(mode<5)
  for(let x=0;x<w*4;x++){
   const a=x<4?0:out[j-4],b=y?out[j-w*4]:0,c=y&&x>=4?out[j-w*4-4]:0,p=a+b-c
   const pa=Math.abs(a-p),pb=Math.abs(b-p),pc=Math.abs(c-p)
   const pred=mode===0?0:mode===1?a:mode===2?b:mode===3?Math.floor((a+b)/2):pa<=pb&&pa<=pc?a:pb<=pc?b:c
   out[j++]=(raw[i++]+pred)&255
  }
 }
 assert.equal(i,raw.length)
 return {out,w,h}
}
function compare(a,b){
 if(a.Ruhe.crc32===b.Ruhe.crc32)return {abweichend:0,ueber_16:0,mittel:0}
 if(String(a.Ruhe.modellbereich_px)!==String(b.Ruhe.modellbereich_px)||String(a.Ruhe.bild_px)!==String(b.Ruhe.bild_px))return null
 const before=png(file('Grundlage',a.Ruhe.datei)),after=png(file(b.Ruhe.datei))
 const [x0,y0,x1,y1]=b.Ruhe.modellbereich_px,n=(x1-x0)*(y1-y0)
 let changed=0,strong=0,error=0
 for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){
  const k=4*(y*before.w+x)
  let diff=0
  for(let j=k;j<k+3;j++){const v=Math.abs(before.out[j]-after.out[j]);error+=v;diff=Math.max(diff,v)}
  if(diff)changed++
  if(diff>16)strong++
 }
 return {abweichend:changed/n,ueber_16:strong/n,mittel:error/(n*3)}
}
function audit(batch){
 assert.equal(batch.stand,'abgeschlossen')
 assert.equal(batch.adapter.software,false)
 assert.equal(batch.durchlaeufe.length,8)
 assert.equal(new Set(batch.durchlaeufe.map(x=>x.fall)).size,8)
 for(const x of batch.durchlaeufe){
  const t=x.kamera, intervals=[...t.abstaende_ms].sort((a,b)=>a-b)
  assert.equal(intervals.length,t.bilder-1)
  assert.equal(intervals[Math.ceil(intervals.length*0.95)-1],t.kamera_p95_ms)
  assert.equal(x.uploads_im_orbit,0)
  assert.equal(x.gpu_callbacks+x.cpu_vorschauen,t.bilder)
  if(x.pfad==='WGPU')assert.equal(x.gpu_callbacks,t.bilder)
  assert.notEqual(x.Ruhe.crc32,x.Bewegung.crc32)
  assert(t.dauer_s>=3)
 }
}
audit(base);audit(run)
const table=[],check=[]
for(const x of run.durchlaeufe){
 const before=base.durchlaeufe.find(v=>v.fall===x.fall)
 assert.equal(before.objekte,x.objekte)
 for(const k of ['pan','zoom','pitch','yaw_start','yaw_ende','dach','abstand_m','orbit_rad_pro_s'])assert.deepEqual(before[k],x[k])
 const u=x.letztes_bild
 if(u)assert(u.instanzen_vor_sichttest>=u.instanzen_nach_sichttest)
 const label=x.fall.replaceAll('-',' · ')
 const t=x.kamera
 table.push('| ['+label+']('+x.Ruhe.datei+') | '+f(before.kamera.bilder_pro_s)+' | '+f(t.bilder_pro_s)+' | '+f(t.kamera_p50_ms,2)+' | '+f(t.kamera_p95_ms,2)+' | '+(x.ui_p95_ms==null?'–':f(x.ui_p95_ms,2))+' | '+f(x.ansicht_bereit_ms,0)+' |')
 if(x.pfad==='WGPU'){
  const diff=compare(before,x)
  check.push({fall:x.fall,statisch:diff,letztes_bild:u,ohne_upload:x.uploads_im_orbit===0,p95_ziel:t.kamera_p95_ms<=20})
 }
}
const report=['# GPU-01 und GPU-03 · Vergleich am Windows-Fenster','',
 'Version '+run.version+' auf '+run.adapter.name+' über '+run.adapter.backend+' mit Treiber '+run.adapter.treiberinfo+'. Die Aufnahmen zeigen das echte Programmfenster mit '+run.durchlaeufe[0].Ruhe.bild_px.join(' × ')+' Pixeln. Sichtbar gezeichnete Modellfläche und Bildschirmgröße sind unterschiedliche Messgrößen.','',
 'Jeweils drei Sekunden mit gleicher Kamerafahrt, ein kleiner Wohnbau und 107.904 synthetische Objekte. Gemessen wird der zeitliche Abstand zwischen Renderaufrufen bzw. übernommenen CPU-Vorschauen. Die GPU-Zeit auf dem Chip, Eingabelatenz und auf dem Monitor ausgegebene Bilder sind nicht separat gemessen. Keine der acht Fahrten hat die Geometrie erneut hochgeladen.','',
 '| Ansicht | Zuerst pro s | Jetzt pro s | Median ms | p95 ms | UI p95 ms | Bereit ms |','|---|---:|---:|---:|---:|---:|---:|',...table,'',
 '„Bereit“ beginnt beim Anlegen der jeweiligen Ansicht. Bei einem Modellwechsel ist die Erzeugung der synthetischen Daten im Speicher enthalten. Die Messung belegt weder die Dauer eines Dateistarts noch die Zeit für die Erkennung des Grafikgeräts. Die Spalte UI erfasst die Bedienlogik vor der Übergabe an den Renderer.','',
 '## Sichtprüfung','',
 ...check.map(x=>'- '+x.fall.replaceAll('-',' · ')+'. '+(x.letztes_bild?f(x.letztes_bild.instanzen_nach_sichttest,0)+' von '+f(x.letztes_bild.instanzen_vor_sichttest,0)+' Körperinstanzen blieben am Ende der Fahrt sichtbar oder möglicherweise sichtbar. ':'')+(x.statisch?'Im unveränderten Blick vor der Fahrt weichen '+f(x.statisch.ueber_16*100,4)+' % der verglichenen Bildpunkte um mehr als 16 von 255 Stufen in mindestens einem Farbkanal ab.':'Die Bildausschnitte haben unterschiedliche Abmessungen. Ein direkter Pixelvergleich ist nicht möglich.')),'',
 'Die Prüfung verdeckter Geometrie verwendet ausschließlich blickdichte, vollständig geschlossene rechteckige Platten. Bei Ausschnitten und schrägen Konturen verzichtet sie vorsorglich auf diese Abkürzung. Raster, Schatten und die Glasdarstellung unterscheiden sich vom CPU-Detailbild. Die Prüfung vergleicht dieselben GPU-Ansichten vor und nach der Änderung.','',
 '[Messreihe](Messung.json) · [Ausgangsstand](Grundlage/Messung.json) · [Pixelvergleich](Bildvergleich.json)','']
fs.writeFileSync(file('Pruefbericht.md'),report.join('\n'))
fs.writeFileSync(file('Bildvergleich.json'),JSON.stringify(check,null,2))
console.log(table.join('\n'))
console.log(check.map(x=>[x.fall,x.statisch?.ueber_16,x.letztes_bild?.instanzen_nach_sichttest]))
