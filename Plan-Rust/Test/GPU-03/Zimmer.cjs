// Kontrolle der beiden Zimmerfahrten aus den tatsächlich gespeicherten
// Windows-Fensterbildern. Die Lage der Leuchte folgt aus dem Büroraster.
const fs=require('node:fs'),path=require('node:path'),zlib=require('node:zlib'),assert=require('node:assert/strict')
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

const q=(xs,f)=>[...xs].sort((a,b)=>a-b)[Math.ceil(f*xs.length)-1]
const results=[]
for(const [folder,n,bays,wings,storeys] of [['Zimmer-XXL',107904,80,12,8],['Zimmer-Komplex',500000,89,16,25]]){
 const dir=path.join(__dirname,folder)
 const m=JSON.parse(fs.readFileSync(path.join(dir,'Messung.json'),'utf8'))
 assert.equal(m.stand,'abgeschlossen',m.fehler||folder)
 assert.equal(m.adapter.software,false)
 assert.equal(m.durchlaeufe.length,2)
 const [start,zoom]=m.durchlaeufe
 for(const r of [start,zoom]){
   assert.equal(r.objekte,n)
   assert.equal(r.geschosse,storeys)
   assert.equal(r.dach,false)
   assert.equal(r.uploads_im_orbit,0)
   assert.equal(r.pfad,'WGPU')
   assert.equal(r.gpu_callbacks,r.kamera.bilder)
   const times=r.kamera.abstaende_ms
   assert.equal(times.length,r.kamera.bilder-1)
   assert.equal(q(times,.95),r.kamera.kamera_p95_ms)
   assert.notEqual(r.Ruhe.crc32,r.Bewegung.crc32)
   for(const take of [r.Ruhe,r.Bewegung]){
     assert.equal(path.basename(take.datei),take.datei)
     const {out,w,h}=png(path.join(dir,take.datei))
     assert.deepEqual([w,h],[1920,1200])
     const [a,b,c,d]=take.modellbereich_px
     assert.ok(a>=0&&c<=w&&a<c&&b>=0&&d<=h&&b<d)
     let crc=0
     for(let y=b;y<d;y++)crc=zlib.crc32(out.subarray((y*w+a)*4,(y*w+c)*4),crc)
     assert.equal(crc,take.crc32)
   }
 }
 assert.equal(zoom.zimmer.geschoss,storeys-1)
 assert.deepEqual(zoom.zimmer.mitte_m,[(bays-3)*4.5+2.25,(wings-2)*21+3])
 const light=(storeys-1)*wings*(14*bays+4)+(wings-2)*(14*bays+4)+(bays-3)*7+6
 assert.equal(zoom.zimmer.leuchte,light)
 assert.ok(zoom.ziel.abweichung_px<=1&&zoom.ziel.pixel_pro_meter>=20)
 const [a,b,c,d]=zoom.Bewegung.modellbereich_px
 const {out,w,h}=png(path.join(dir,zoom.Bewegung.datei))
 // Oben sind 58, unten 54 Pixel ausgenommen. Die Deckenleuchte hängt
 // 1,37 m oberhalb der Raumzielhöhe von 1,55 m.
 const expected=[(a+c)/2,(b+d-4)/2-1.37*Math.cos(zoom.pitch_ende)*zoom.ziel.pixel_pro_meter]
 let nL=0,sx=0,sy=0
 const x0=Math.floor(expected[0]),y0=Math.floor(expected[1])
 for(let y=y0-20;y<y0+21;y++) for(let x=x0-20;x<x0+21;x++){
   const off=4*(w*y+x)
   const [r,g,b]=out.subarray(off,off+3)
   if(r>115&&r-g>36&&g-b>30&&b<90){nL++;sx+=x+.5;sy+=y+.5}
 }
 assert.ok(nL>2,'Im Zielbild fehlt das Leuchtensymbol bei '+expected+' in '+folder)
 const at=[sx/nL,sy/nL]
 const err=Math.hypot(at[0]-expected[0],at[1]-expected[1])
 assert.ok(err<=4,'Das sichtbare Symbol liegt '+err.toFixed(2)+' Pixel neben der Erwartung')
 const x=zoom.letztes_bild
 assert.ok(x.instanzen_nach_sichttest>0 && x.instanzen_nach_sichttest<start.letztes_bild.instanzen_nach_sichttest)
 const round=x=>Math.round(x*100)/100
 results.push({ordner:folder,version:m.version,objekte:n,geschoss:storeys-1,leuchte:light,
   position_m:zoom.zimmer.mitte_m,projektion_px:expected.map(round),symbol_px:at.map(round),
   symbolabweichung_px:round(err),farbpixel:nL,zoom:round(zoom.ziel.zoom),px_pro_meter:round(zoom.ziel.pixel_pro_meter),
   instanzen_gesamt:x.instanzen_vor_sichttest,instanzen_im_ziel:x.instanzen_nach_sichttest,
   zeiten:[start,zoom].map(r=>({name:r.fall,median_fps:round(1000/q(r.kamera.abstaende_ms,.5)),
     mittel_fps:round(r.kamera.bilder_pro_s),p95_ms:round(r.kamera.kamera_p95_ms),uploads:r.uploads_im_orbit}))})
}
fs.writeFileSync(path.join(__dirname,'Zimmer-Gegenprobe.json'),JSON.stringify(results,null,2)+'\n')
console.log(JSON.stringify(results))
