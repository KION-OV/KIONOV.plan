// Eigene, unabhängige Bildgeneratoren. Die synthetische Kamera erzeugt
// keine Aufnahmen aus Büro- oder Kundendaten. Der Rust-Fit kennt die Werte nicht.
const fs=require('node:fs'),path=require('node:path'),zlib=require('node:zlib'),crypto=require('node:crypto'),assert=require('node:assert/strict')
const cp=require('node:child_process')
const w=1280,h=960
const camera={size:[w,h],fx:1140,fy:1128,cx:647,cy:473,k1:-.128,k2:.036,p1:.0013,p2:-.0019}
const samples=[
 [-.20,.10,.018,-.22,.1,9.3],[.32,.08,-.09,.5,.5,10.6],[-.12,.39,.07,-.76,-.07,10.5],
 [.27,-.28,.13,-.65,.21,10.3],[-.21,-.37,-.03,.86,.27,10.7],[.43,.17,-.012,-.2,-.92,10.9],
 [-.39,.22,.11,.44,.28,10.1],[.08,-.45,.07,-.55,-.56,11.3],
 [.23,.34,.025,.02,-.26,9.5],[-.38,-.24,-.14,.55,-.52,10.7]
]
const dir=path.join(__dirname,'Messfeld')
fs.mkdirSync(dir,{recursive:true})
const uint=(n,size=4)=>{let b=Buffer.alloc(size);b.writeUIntBE(n,0,size);return b}
function png(w,h,g){
 const chunk=(s,data)=>{
  let body=Buffer.concat([Buffer.from(s),data])
  return Buffer.concat([uint(data.length),body,uint(zlib.crc32(body))])
 }
 let y=Buffer.alloc((w+1)*h)
 for(let row=0;row<h;row++)g.copy(y,row*(w+1)+1,row*w,row*w+w)
 return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',Buffer.concat([uint(w),uint(h),Buffer.from([8,0,0,0,0])])),chunk('IDAT',zlib.deflateSync(y)),chunk('IEND',Buffer.alloc(0))])
}
function project(x,y,[a,b,c,tx,ty,tz]){
 // Zuerst um x, dann um y, zuletzt um z drehen. Der Kamerafit benutzt
 // gesondert bestimmte Achse-Winkel-Parameter statt dieser Eulerwinkel.
 const s=Math.sin,t=Math.cos
 let u=x*t(b)+y*s(a)*s(b),v=y*t(a),depth=tz-x*s(b)+y*s(a)*t(b)
 let X=(tx+u*t(c)-v*s(c))/depth,Y=(ty+u*s(c)+v*t(c))/depth
 let {fx,fy,cx,cy,k1,k2,p1,p2}=camera
 let d=X**2+Y**2,g=1+k1*d+k2*d*d
 return [cx+fx*(X*g+2*p1*X*Y+p2*(d+2*X*X)),cy+fy*(Y*g+2*p2*X*Y+p1*(d+2*Y*Y))]
}
function sample(pose,j){
 const gray=Buffer.alloc(w*h,242)
 const truth=[]
 for(let i=0;i<48;i++){
  const x=i%8-3.5,y=Math.floor(i/8)-2.5
  const p=project(x,y,pose)
  truth.push(p)
  assert(p[0]>25&&p[0]<w-25&&p[1]>25&&p[1]<h-25,JSON.stringify(p))
  // Lokal projizierte Ellipsen mit Subpixeldeckung. Die mathematischen
  // Kreismitten sind getrennt von den gerasterten Bildern dokumentiert.
  const du=project(x+.001,y,pose),dv=project(x,y+.001,pose)
  let A=(du[0]-p[0])*160,B=(dv[0]-p[0])*160,C=(du[1]-p[1])*160,D=(dv[1]-p[1])*160,det=A*D-B*C
  const r=Math.ceil(Math.max(Math.hypot(A,B),Math.hypot(C,D)))+1
  for(let jj=Math.floor(p[1])-r;jj<=Math.floor(p[1])+r;jj++){
   for(let ii=Math.floor(p[0])-r;ii<=Math.floor(p[0])+r;ii++){
    const dx=ii+.5-p[0],dy=jj+.5-p[1]
    let d=Math.hypot(D*dx-B*dy,A*dy-C*dx)/Math.abs(det)
    gray[jj*w+ii]=Math.round(20+222*Math.max(0,Math.min(1,(d-1)*Math.sqrt(Math.abs(det))+.5)))
   }
  }
 }
 return {png:png(w,h,gray),gray,truth}
}
function ffmpeg(args,data){
 let out=cp.spawnSync('ffmpeg',['-hide_banner','-loglevel','error','-nostdin','-threads','2',...args],{windowsHide:true,maxBuffer:16000000,input:data})
 if(out.status!==0)throw Error(out.error||out.stderr.toString('utf8'))
 return out.stdout
}
function box(name,...payload){
 const bytes=Buffer.concat(payload)
 return Buffer.concat([uint(bytes.length+8),Buffer.from(name),bytes])
}
function heic(input){
 const mp4=ffmpeg(['-f','image2pipe','-i','pipe:0','-an','-frames:v','1','-pix_fmt','yuv420p','-c:v','libx265','-x265-params','pools=1:frame-threads=1:log-level=error:keyint=1:repeat-headers=0','-crf','12','-tag:v','hvc1','-movflags','+frag_keyframe+empty_moov','-f','mp4','pipe:1'],input)
 function get(key) {
  const pos=mp4.indexOf(key)-4
  assert(pos>=0,key)
  return mp4.subarray(pos,pos+mp4.readUInt32BE(pos))
 }
 const config=get('hvcC'),media=get('mdat')
 const type=box('ftyp',Buffer.from('heic'),uint(0),Buffer.from('mif1heic'))
 const handler=box('hdlr',uint(0),uint(0),Buffer.from('pict'),Buffer.alloc(13))
 const first=box('pitm',uint(0),uint(1,2))
 const name=box('infe',uint(2<<24),uint(1,2),uint(0,2),Buffer.from('hvc1Bild\0'))
 const info=box('iinf',uint(0),uint(1,2),name)
 const shape=box('ispe',uint(0),uint(w),uint(h))
 const pixels=box('pixi',uint(0),Buffer.from([3,8,8,8]))
 const props=box('iprp',box('ipco',config,shape,pixels),box('ipma',uint(0),uint(1),uint(1,2),Buffer.from([3,129,2,3])))
 const meta=offset=>box('meta',uint(0),handler,first,box('iloc',uint(0),Buffer.from([68,0]),uint(1,2),uint(1,2),uint(0,2),uint(1,2),uint(offset),uint(media.length-8)),info,props)
 const result=Buffer.concat([type,meta(type.length+meta(0).length+8),media])
 const dec=ffmpeg(['-protocol_whitelist','pipe','-f','mov','-i','pipe:0','-frames:v','1','-pix_fmt','gray','-f','rawvideo','pipe:1'],result)
 assert.equal(dec.length,w*h)
 return result
}
let proof={camera,views:[]}
for(let i=0;i<samples.length;i++){
 const a=sample(samples[i],i)
 const extension=i===8?'jpg':i===9?'heic':'png'
 const file='Feld-'+String(i+1).padStart(2,'0')+'.'+extension
 const bytes=extension==='heic'?heic(a.png):extension==='jpg'?ffmpeg(['-f','image2pipe','-i','pipe:0','-frames:v','1','-q:v','2','-f','mjpeg','pipe:1'],a.png):a.png
 fs.writeFileSync(path.join(dir,file),bytes)
 proof.views.push({file,pose:samples[i],centers:a.truth,sha256:crypto.createHash('sha256').update(bytes).digest('hex')})
 console.log(file,bytes.length)
}
fs.writeFileSync(path.join(__dirname,'Sollwerte.json'),JSON.stringify(proof,null,2)+'\n')
