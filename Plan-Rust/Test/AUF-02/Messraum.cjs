'use strict'
// Unabhängiger Schreiber des Testcontainers. Alle Punkte stammen aus der
// unten definierten analytischen Raumgeometrie in Metern.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto')
const block=1024**2
const big=process.argv.includes('--gross'), file=big?'Raum-gross.kaufnahme':'Raum.kaufnahme'
const dir=path.resolve(__dirname,big?'../../target/Aufnahmeproben':'./Referenz')
fs.mkdirSync(dir,{recursive:true})
const dest=path.join(dir,file), name=big?'Kontrollraum · groß':'Kontrollraum'
const sha=()=>crypto.createHash('sha256')
const pass='Nur für die lokale Probe · 3941'
const ident=k=>sha().update('Probe-v1/'+name+'/'+k).digest('hex').slice(0,32)
const area=ident('area'),scan=ident('scan'),date=Date.UTC(2026,11,12,12,0)
const plyHeader=n=>Buffer.from(`ply\nformat binary_little_endian 1.0\ncomment synthetic room 4x6x2.8 m\nelement vertex ${n}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n`)
const n=big?900:48
// Je Fläche n² Punkte mit eigenen Farben. Boden-, Wand- und Deckenkanten
// kommen bewusst mehrfach vor. Die Koordinaten dienen der Kontrolle.
const count=6*n*n
const geometry=plyHeader(count)
function* parts(){
  let buf=Buffer.alloc(block),at=geometry.copy(buf),v=Buffer.alloc(15)
  for(let side=0;side<6;side++)for(let row=0;row<n;row++)for(let col=0;col<n;col++){
    const u=col/(n-1),w=row/(n-1)
    const x=side<2?side*4:4*u,y=side===2||side===3?(side-2)*6:side<2?6*u:6*w,z=side>=4?(side-4)*2.8:2.8*w
    v.writeFloatLE(x,0);v.writeFloatLE(y,4);v.writeFloatLE(z,8)
    v[12]=80+side*25;v[13]=120+Math.round(u*90);v[14]=130+Math.round(w*90)
    const len=Math.min(15,block-at)
    v.copy(buf,at,0,len);at+=len
    if(at===block){yield buf;buf=Buffer.alloc(block);at=v.copy(buf,0,len)}
  }
  if(at>0)yield buf.subarray(0,at)
}
const full=sha(),blocks=sha()
for(const b of parts()){full.update(b);blocks.update(sha().update(b).digest())}
const hash=full.digest('hex')
const m={version:1,id:ident('project'),name,revision:1,changed:date,areas:[{id:area,name:'Messraum',kind:'room',parent:null,to:null}],
captures:[{id:scan,area,side:'n',name:'Messraum.ply',ext:'ply',bytes:geometry.length+count*15,checksum:blocks.digest('hex'),captured:date,source:'file',width:0,height:0,sharpness:null,motion:[]}],
controls:[['scale','NW','NO',4000],['control','SW','NW',6000],['detail','Li','Re',1750],['fabrication','P1','P2',910]].map(([role,a,b,mm],i)=>({id:ident('c'+i),area,role,a,b,mm,sigma:2,evidence:'Referenz · M'+(i+1),image:scan,recorded:date+1000*i}))}
const json=Buffer.from(JSON.stringify(m))
const head=Buffer.alloc(48)
head.write('KIONCAM1');head.writeUInt32LE(1,8);head.writeUInt32LE(600000,12);head.writeUInt32LE(block,16)
crypto.randomFillSync(head,20,24);head.writeUInt32LE(json.length+16,44)
const k=crypto.pbkdf2Sync(pass,head.subarray(20,36),600000,32,'sha256')
let index=0
const seal=b=>{
  const seq=Buffer.alloc(4);seq.writeUInt32BE(index++)
  const c=crypto.createCipheriv('aes-256-gcm',k,Buffer.concat([head.subarray(36,44),seq]))
  c.setAAD(Buffer.concat([head,seq]))
  return Buffer.concat([c.update(b),c.final(),c.getAuthTag()])
}
const fd=fs.openSync(dest,'w')
try{
  fs.writeFileSync(fd,head);fs.writeFileSync(fd,seal(json))
  for(const b of parts())fs.writeFileSync(fd,seal(b))
}finally{fs.closeSync(fd);k.fill(0)}
const result={datei:file,modell:name,punkte:count,abmessungen_m:[4,6,2.8],dateilaenge:fs.statSync(dest).size,bytes_ply:m.captures[0].bytes,sha256_ply:hash,bloecke:index-1}
fs.writeFileSync(dest+'.json',JSON.stringify(result,null,2))
console.log(JSON.stringify(result))
