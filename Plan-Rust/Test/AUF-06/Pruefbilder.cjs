// Synthetisches Wohnhaus mit Fassade, Tür, Fensterachsen, Vorbau, Geländer und Bepflanzung.
// Die sechs Aufnahmepositionen und das Tiefenbild liegen getrennt von den Eingangsmedien.
// Keine der Sollkoordinaten ist Teil der Merkmalsberechnung.
const fs=require('node:fs'),path=require('node:path'),zlib=require('node:zlib'),crypto=require('node:crypto'),cp=require('node:child_process')
const w=800,h=540,f=700
const dir=path.join(__dirname,'Eingang')
fs.mkdirSync(dir,{recursive:true})
const uint=n=>{let b=Buffer.alloc(4);b.writeUInt32BE(n);return b}
function png(rgb){
  const chunk=(s,data)=>{const a=Buffer.concat([Buffer.from(s),data]);return Buffer.concat([uint(data.length),a,uint(zlib.crc32(a))])}
  const scan=Buffer.alloc(h*(w*3+1))
  for(let y=0;y<h;y++)rgb.copy(scan,y*(w*3+1)+1,y*w*3,(y+1)*w*3)
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',Buffer.concat([uint(w),uint(h),Buffer.from([8,2,0,0,0])])),chunk('IDAT',zlib.deflateSync(scan)),chunk('IEND',Buffer.alloc(0))])
}
function spin(a,b,r){
  const x=Math.cos(a),y=Math.sin(a),z=Math.cos(b),v=Math.sin(b),s=Math.sin(r),c=Math.cos(r)
  return [[z*c,v*y*c-x*s,v*x*c+y*s],[z*s,v*y*s+x*c,v*x*s-y*c],[-v,z*y,z*x]]
}
function mix(x,y,k=0){
  let a=(Math.imul(x,1260719)^Math.imul(y,51239)^Math.imul(k,81223))>>>0
  a=Math.imul(a^(a>>>13),0x6eed0e9d)>>>0
  return ((a^(a>>>17))>>>0)/4294967296
}
const mod=(a,b)=>a-b*Math.floor(a/b)
let rgb=[0,0,0],depth=0
function ink(col,k=0){
  rgb[0]=(col>>16)+k;rgb[1]=((col>>8)&255)+k;rgb[2]=(col&255)+k
}
function cast(c,u,v){
  let x=0,y=0
  function at(z){depth=z;x=c[0]+u*(z-c[2]);y=c[1]+v*(z-c[2])}
  at(4.05)
  // Vorgarten, mehrere Höhen und lokales Mauerwerk.
  let a=Math.floor((x+1.79)/.093), b=Math.floor((y-.67)/.078)
  if(x<-1.14&&y>.54&&y<1.46){
    let m=mix(a,b)
    if(y>.56+.15*m&&m>.16){ink([0x4f775d,0x829e6b,0x496354,0x92a179,0x597455][Math.floor(m*5)],mix(61*a,41*b)*18);return}
  }
  if(x<-1.13&&x>-2.37&&y>=1.15&&y<=1.51){
     const j=Math.floor(y/.12)
     ink(mod(x+j*.2,.36)<.012||mod(y,.12)<.008?0x677374:0xa8aba5,Math.round(mix(Math.floor((x+j*.2)/.36),j)*39));return
  }
  at(5.25)
  if(x>1.55&&x<3.42&&y>-.55&&y<1.65){
    if(mod(x-1.55,.085)<.074){
      const i=Math.floor((x-1.55)/.085)
      const g=mod(y+i*.5,.34)
      ink(y<-.535||mod(x-1.55,.085)>.068?0x513a2b:0xab7250,Math.floor(mix(i,Math.floor(y*3+i*1.5))*48+Math.sin(g*17)*3))
      if(mod(x-1.55,.085)<.011)ink(0xe4c79e)
      return
    }
  }
  at(6.08)
  if(x>1.18&&x<1.58&&y>-.08&&y<1.7){
      ink(x<1.24?0x3e4543:0x735143,Math.floor(mix(Math.floor(x/.053),Math.floor(y/.065))*40))
      if(y>.055&&y<.56&&x>1.25&&x<1.54){
          ink(0x243b4c)
          if(y>.1&&y<.295&&x>1.3&&x<1.49)ink(0x92bbbd)
          if(Math.hypot(x-1.393,y-.425)<.053)ink(0xd8dedc)
      }
      return
  }
  at(6.7)
  const roof=y> -1.32 && y< -1.07 && Math.abs(x)<1.76
  if(roof){ink(y< -1.26?0x687e81:y> -1.12?0x132030:0x33404b);if(Math.abs(x)<1.65&&mod(x,.25)<.014)ink(0x778989);return}
  if(Math.abs(x)>1.49&&Math.abs(x)<1.64&&y> -1.08&&y<1.85){
      let j=Math.floor(y/.31)
      ink(mod(y,.31)<.012?0x777e81:0xb6b6ad,Math.floor(mix(j,x>0?1:0)*47))
      if(mod(y+.05,.31)<.028)ink(0x848786)
      return
  }
  at(7.84)
  if(Math.abs(x)>1.87&&Math.abs(x)<3.86&&y>-.93&&y<.075){
      if(y<-.87||y>-.006||mod(x,.13)<.025){ink(0x253d45);return}
  }
  at(8.65)
  const left=x<-1.1, right=x>1.1
  let k=Math.round(mix(Math.floor(x/.073),Math.floor(y/.073))*10)
  const border=Math.abs(x)
  if (border<1.17&&y>-.995&&y<1.81){
    const l=mod(x,.42),m=mod(y,.57)
    ink(0xac7b58,Math.round(mix(Math.floor(x/.42),Math.floor(y/.57))*26))
    if(l<.018||m<.012)ink(0x604331)
    if(border>1.04||y<-.87||y>1.75)ink(0x1b3842)
    if(border>.55&&border<.95&&y>-.76&&y<1.6){
        ink(0x293d43)
        if(border>.61&&border<.89&&mod(y,.56)>.055)ink(0x82a1a1,Math.floor(mix(Math.floor(y/.56),23)*52))
    }
    if(x>.185&&x<.231&&y>.21&&y<1.24)ink(0xfaf2d4)
    if(x<-.07&&x>-.32&&y>-.57&&y<-.38)ink(0x2f4d57)
    return
  }
  const along=mod(x+1.19,2.38)-1.19, level=mod(y+2.25,2.58)-1.29
  let pane=(left||right)&&Math.abs(along)<.79&&Math.abs(level)<.83
  if(pane){
     const id=Math.floor((x+1.19)/2.38)+54*Math.floor((y+2.25)/2.58)
     ink(0x29424d)
     if(Math.abs(along)<.695&&Math.abs(along)>.038&&Math.abs(level)<.747&&Math.abs(level+.16)>.033){
        ink(0x749499,Math.floor(mix((along<0?1:5)*Math.floor(level/.13),id)*56))
        if(y<-.43&&mod(y+id*.002,.092)<.019)ink(0xb9c2bd)
        if(mod(x,.219)<.019)ink(0xa6b8b2)
     }
     if(Math.abs(level)>.796)ink(0xfcf1dc)
     return
  }
  const ix=Math.floor((x+Math.floor(y/.164)*.22)/.44),iy=Math.floor(y/.164)
  if(y>1.78){at((1.78-c[1])/v+c[2]);ink(mod(x,.51)<.014||mod(depth,.52)<.02?0x747776:0xb4b5ac,Math.floor(mix(Math.floor(x/.51),Math.floor(depth/.52))*17));return}
  if(y>1.3){ink(0x898c8b,k*1.3);return}
  ink(mod(y,.164)<.008||mod(x+iy*.22,.44)<.009?0xc2bdb2:0xd9d3c3,Math.floor(mix(ix,iy)*30+k*.7))
}
const cameras=[
[-.78,-.095,.135,-.007,.019,-.003],
[-.46,-.01,.07,-.005,.011,-.001],
[-.14,.04,.018,-.003,.003,0],
[.145,.07,0,.001,-.003,.003],
[.449,.04,.06,.003,-.012,.003],
[.754,-.065,.12,.005,-.018,.001]]
const frames=[],truth=[]
for(const [i,t] of cameras.entries()){
  const pos=t.slice(0,3),r=spin(...t.slice(3)),out=Buffer.alloc(w*h*3),z=Buffer.alloc(w*h*2)
  for(let y=0;y<h;y++) for(let x=0;x<w;x++){
    let red=0,green=0,blue=0,dist=0
    for(let b=0;b<2;b++)for(let a=0;a<2;a++){
      let u=(x+.25+.5*a-w/2)/f,v=(y+.25+.5*b-h/2)/f,den=r[0][2]*u+r[1][2]*v+r[2][2]
      cast(pos,(r[0][0]*u+r[1][0]*v+r[2][0])/den,(r[0][1]*u+r[1][1]*v+r[2][1])/den)
      red+=rgb[0];green+=rgb[1];blue+=rgb[2];dist+=(depth-pos[2])/den
    }
    const j=y*w+x
    z.writeUInt16LE(Math.round(1000*dist/4),2*j)
    out[3*j]=Math.min(255,Math.round(red/4));out[3*j+1]=Math.min(255,Math.round(green/4));out[3*j+2]=Math.min(255,Math.round(blue/4))
  }
  const file='Fassade-0'+(i+1),data=png(out)
  fs.writeFileSync(path.join(dir,file+'.png'),data)
  fs.writeFileSync(path.join(dir,file+'.z'),zlib.deflateSync(z))
  frames.push(out)
  truth.push({file,pos,r,sha:crypto.createHash('sha256').update(data).digest('hex')})
}
function trans(args,data,max=18000000){
 let r=cp.spawnSync('ffmpeg',['-hide_banner','-nostdin','-loglevel','error','-threads','2','-filter_threads','1',...args],{windowsHide:true,maxBuffer:max,input:data})
 if(r.status!==0)throw Error(r.stderr.toString())
 return r.stdout
}
const gray=trans(['-pix_fmt','rgb24','-s',w+'x'+h,'-f','rawvideo','-i','pipe:0','-vf','gblur=sigma=6','-pix_fmt','rgb24','-f','rawvideo','pipe:1'],frames[2])
fs.writeFileSync(path.join(dir,'Unscharf.png'),png(gray))
const order=[0,0,1,-1,2,3,3,4,5]
const inputs=order.flatMap(k=>Array(6).fill(k===-1?gray:frames[k]))
function movie(ext,fast){
 const p=path.join(dir,'Rundgang.'+ext)
 trans(['-pix_fmt','rgb24','-s',w+'x'+h,'-r','15','-f','rawvideo','-i','pipe:0','-an','-threads','2','-pix_fmt','yuv420p','-c:v','libx264','-preset','veryfast','-crf','13',...(fast?['-movflags','+faststart']:[]),'-y',p], Buffer.concat(inputs))
}
movie('mp4',true);movie('mov',false)
fs.writeFileSync(path.join(dir,'Sollwerte.json'),JSON.stringify({w,h,f,order,truth},null,2)+'\n')
console.log('Sechs bekannte Kamerapositionen, ein unscharfes Bild, MOV und MP4 mit je 54 Bildern')
