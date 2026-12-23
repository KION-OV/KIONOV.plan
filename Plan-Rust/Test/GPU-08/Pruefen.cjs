// Prüft Anforderung, Kamerabewegung, Bildschirmbilder, unveränderte
// Revisionsnummer und die getrennte, komprimierte Darstellungsdatei.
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


const crypto=require('node:crypto'),{DatabaseSync}=require('node:sqlite')
const folders=process.argv.slice(2)
const sha=b=>crypto.createHash('sha256').update(b).digest()
const collect=(folder)=>{
 assert(/^[a-zA-Z0-9._-]+$/.test(folder)&&!folder.startsWith('.'))
 const dir=path.join(__dirname,folder)
 const m=JSON.parse(fs.readFileSync(path.join(dir,'Messung.json'),'utf8'))
 assert.equal(m.laeufe.length,4)
 assert.notEqual(m.adapter.typ,'Cpu')
 const n=folder.includes('Komplex')?500000:107904
 const file=path.resolve(__dirname,'../KER-09',n===500000?'Komplex-0.9.6':'Speicher-0.9.6','Bueropark.kplan')
 const db=new DatabaseSync(file,{readOnly:true})
 const rev=db.prepare('SELECT number,digest FROM revisions ORDER BY number DESC LIMIT 1').get()
 assert.equal(db.prepare('SELECT count(*) AS n FROM objects').get().n,n);db.close()
 const cache=path.join(dir,'Arbeitsstaende','3D')
 const read=s=>fs.readFileSync(path.join(cache,fs.readdirSync(cache).find(f=>f.endsWith(s))))
 const packed=read('.kview'),pose=read('.blick')
 for(const v of [packed,pose])assert(sha(v.subarray(0,-32)).equals(v.subarray(-32)))
 const magic=packed.toString('ascii',0,8)
 assert(['KPLVIEW2','KPLVIEW3','KPLVIEW4','KPLVIEW5','KPLVIEW6'].includes(magic))
 const end=12+packed.readUInt32LE(8),head=JSON.parse(packed.toString('utf8',12,end))
 assert.equal(head.revision.digest,rev.digest)
 assert.equal(head.revision.number,rev.number)
 const data=zlib.inflateSync(packed.subarray(end,-32),{maxOutputLength:96*1024*1024})
 assert.equal(data.length,head.raw)
 let i=0,counts=[]
 const count=width=>{
   const len=data.readUInt32LE(i);i+=4+len*width;counts.push(len);assert(i<=data.length);return len
 }
 const breiten=head.schema>=4?[12,56,16,36,36,24,28]:[12,52,16,32,32,24,28]
 for(const [n,k] of breiten.entries()){
   const start=i+4,anzahl=count(k)
   // Ab Schema 5 folgen auf die Ecken der Flächen die Indizes und Abschnitte.
   if(n===2&&head.schema>=5){
     const j=i+4,indizes=data.readUInt32LE(i);i=j+2*indizes
     const t=i+4,abschnitte=data.readUInt32LE(i);i=t+12*abschnitte
     assert(i<=data.length&&indizes%3===0&&anzahl<=indizes&&start<j)
     let ecke=0,erster=0
     for(let q=0;q<abschnitte;q++){
       const [v,first,menge]=[0,4,8].map(x=>data.readUInt32LE(t+12*q+x))
       const ende=q+1<abschnitte?data.readUInt32LE(t+12*(q+1)):anzahl
       assert(v===ecke&&first===erster&&menge>0&&menge%3===0&&ende>v&&ende-v<=65536&&first+menge<=indizes)
       for(let z=first;z<first+menge;z++)assert(v+data.readUInt16LE(j+2*z)<ende)
       ecke=ende;erster+=menge
     }
     assert.equal(ecke,anzahl);assert.equal(erster,indizes)
   }
 }
 assert.equal(head.schema,+magic.at(-1))
 let instanzen=0,netze=0
 if(head.schema>=3){
   const points=count(16),start=i+4
   instanzen=count(24)
   for(let p=0;p<instanzen;p++){
     const off=start+24*p
     assert([0,4,8].every(x=>Number.isFinite(data.readFloatLE(off+x))))
     assert(Math.abs(Math.hypot(data.readFloatLE(off+12),data.readFloatLE(off+16))-1)<.0001)
     assert(data.readUInt32LE(off+20)>0)
   }
   const h=i+4; netze=count(28)
   let used=0,vertices=0
   for(let q=0;q<netze;q++){
     const [a,b,c,e,v,first,instances]=Array.from({length:7},(_,k)=>data.readUInt32LE(h+28*q+4*k))
     assert(a<=b && b<=c && c<=e && e>0 && e<=64)
     assert.equal(v,vertices); assert.equal(first,used)
     used+=instances; vertices+=8*e
     count(24);count(28)
   }
   assert.equal(instanzen,used);assert.equal(vertices,points)
 }
 assert.equal(i,data.length)
 assert(counts[0]>0&&counts[1]>1000&&counts[2]>0&&counts[3]>0&&counts[6]>0)
 const shots=new Set(),details=[]
 for(const [j,l] of m.laeufe.entries()){
  const a=l.messung
  assert.equal(a.disk,j>0)
  assert.equal(a.objects,n);assert.equal(a.revision,rev.number)
  assert.equal(l.revision.digest,rev.digest)
  assert.equal(l.projekt_bytes,fs.statSync(file).size)
  assert(a.preview_frames>=2)
  assert(a.first_ms>=a.decode_ms&&a.rotated_ms>a.first_ms&&a.rotated_ms<=a.checked_ms)
  assert(a.checked_ms<=l.uebernommen_ms+1&&l.uebernommen_ms<=l.details_und_cache_ms)
  assert(Math.abs(a.yaw_start-a.yaw_rotated)>.14)
  if(j)assert(Math.abs(Math.sin(a.yaw_start-m.laeufe[j-1].gespeicherte_richtung))<.00005)
  let frames=[]
  for(const name of ['Vorschau','Modell']){
    const file=String(j+1).padStart(2,'0')+'-'+name+'.png'
    const {w,h,out}=png(path.join(dir,file))
    assert.equal(w,1920);assert.equal(h,1200)
    const b=Buffer.alloc((w-720)*4*(h-500))
    let off=0,visible=0
    for(let y=270;y<h-230;y++){
        const s=(y*w+290)*4,p=s+(w-720)*4
        out.copy(b,off,s,p);off+=p-s
        for(let x=s;x<p;x+=4)if(out[x]<158&&out[x+1]<176)visible++
    }
    const hash=sha(b).toString('hex')
    assert(visible>300,file+' ohne erkennbare Geometrie')
    if(name==='Vorschau'){assert(!shots.has(hash));shots.add(hash)}
    frames.push({file,visible,hash})
  }
  assert.notEqual(frames[0].hash,frames[1].hash)
  details.push({start:a.disk?'vorbereitet':'erstmalig',erstes_bild_ms:a.first_ms,erste_drehung_ms:a.rotated_ms,geprueft_ms:a.checked_ms,modell_ms:l.uebernommen_ms,details_ms:l.details_und_cache_ms,frames})
 }
 const first=details[0].erste_drehung_ms,warm=details.slice(1).map(l=>l.erste_drehung_ms).sort((a,b)=>a-b)
 const summary={ordner:folder,magic,netze,instanzen,version:m.version,objekte:n,datei_byte:fs.statSync(file).size,cache_byte:packed.length,auswertung:counts,kalt_ms:first,warm_ms:warm,warm_median_ms:warm[1],erstes_ziel:first<=2000,wiederholungsziel:warm[2]<=500}
 fs.writeFileSync(path.join(dir,'Gegenprobe.json'),JSON.stringify({...summary,details},null,2)+'\n')
 return summary
}
console.log((folders.length?folders:['0.9.7-XXL-02','0.9.7-Komplex']).map(collect))
