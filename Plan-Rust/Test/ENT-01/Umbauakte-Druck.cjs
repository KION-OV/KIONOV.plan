// Lokaler H1-Test der aus Rust erzeugten A3-Mappe.
const {chromium}=require("playwright")
const path=require("node:path"),assert=require("node:assert/strict")
const {pathToFileURL}=require("node:url")
const dir=path.resolve(process.argv[2])
const table=name=>require("node:fs").readFileSync(path.join(dir,name+".csv"),"utf8").trim().split(/\r?\n/).slice(1).map(s=>s.split(";"))
const get=(phase,key)=>table("Phasen").filter(r=>r[0]===phase&&r[2]===key)
const areas=table("Bauteilflaechen")
assert.equal(areas.filter(r=>r[0]==="Neubau"&&r[1]==='"EG"'&&r[4]==="9.900").length,2)
assert.equal(areas.filter(r=>r[0]==="Bleibt"&&r[2].includes("Treppe")&&r[4]==="4.500").length,2)
const gap=get("Rückbau","teil/1/9")
assert.equal(gap.length,1)
assert.equal(get("Neubau","teil/1/9").length,0)
assert.equal(Number(gap[0][8].replace(",",".")),0.504)
assert.equal(table("Oeffnungen").filter(r=>r[0]==="Ziel"&&r[3]==="61"&&r[4]==="59").length,1)
assert(table("Raumflaechen").some(r=>r[0]==="Ziel"&&r[3]==="8.100"&&r[4]==="Innenkante"))
assert(table("Entscheidungen").some(r=>r[0]==="1"&&r[1]==="2"&&r[3]==="Nachmessen"))
const timed=require("node:fs").existsSync(path.join(dir,"Gruendung.pdf"))
if(timed){
 const chains=table("Massketten")
 for(const [phase,level,,id,host,width] of table("Oeffnungen")){
  const part=chains.find(r=>r[0]===phase&&r[1]===level&&r[2]===host&&r[6]==="Ö"+id)
  assert(part&&Number(part[5])===Math.round(Number(width)*1000),phase+" Ö"+id)
 }
 const rows=table("Fundamente").slice(4)
 const meters=s=>Number(s.replace(/^'/,"").replace(",","."))
 const slabs=rows.filter(r=>r[2]==="Bodenplatte")
 assert.equal(slabs.length,1)
 assert.equal(meters(slabs[0][13]),2.178)
 const strips=rows.filter(r=>r[2]==="Streifenfundament")
 assert.deepEqual(strips.map(r=>r[4]),["#58","#59","#60"])
 const bounds=[]
 let volume=0
 for(const r of strips){
  const [w,h,top,bottom,area,v,x,y,u,z]=r.slice(8).map(meters)
  assert.equal(top,meters(slabs[0][11]))
  assert(Math.abs(top-bottom-h)<1e-6)
  assert((x===u)!==(y===z))
  assert(Math.abs(Math.hypot(u-x,z-y)*w-area)<1e-6)
  assert(Math.abs(area*h-v)<1e-6)
  const dx=x===u?w/2:0,dy=y===z?w/2:0
  const a=Math.min(x,u)-dx,b=Math.max(x,u)+dx,c=Math.min(y,z)-dy,d=Math.max(y,z)+dy
  for(const [e,f,g,j] of bounds){
   const overlap=Math.max(0,Math.min(f,b)-Math.max(e,a))*Math.max(0,Math.min(j,d)-Math.max(g,c))
   assert(overlap<1e-6,"Doppeltes Eckvolumen")
  }
  bounds.push([a,b,c,d])
  volume+=v
 }
 assert(Math.abs(volume-15.486)<1e-6)
 const groups=new Map()
 for(const [phase,level,id,a,b,part,kind,total] of chains){
  const key=[phase,level,id].join("/")
  const g=groups.get(key)||{sum:0,end:0,total:+total}
  assert.equal(+a,g.end,key)
  assert.equal(+b-a,+part,key)
  assert(+part>0)
  g.end=+b
  g.sum+=+part
  groups.set(key,g)
 }
 for(const [key,g] of groups)assert.equal(g.sum,g.total,key)
 assert(groups.size>=50)
 console.log("Maßketten",groups.size)
 assert.deepEqual(table("Bauzeiten").map(r=>r.slice(0,2)),[["0","R8"],["1","R9"],["3","R10"],["6","R11"]])
 assert(table("Oeffnungen").some(r=>r[0]==="Ziel"&&r[3]==="16"&&r[5]==="1.250"))
 assert.equal(areas.filter(r=>r[0]==="Neubau"&&r[2].includes("Anbau F")).length,3)
}
;(async()=>{
 const b=await chromium.launch({channel:"msedge"})
 try{
 const page=await b.newPage({offline:true})
 await page.goto(pathToFileURL(path.join(dir,"Umbauakte.html")).href)
 await page.emulateMedia({media:"print"})
 const info=await page.evaluate(timed=>({
  pages:document.querySelectorAll("section").length,
  images:[...document.images].filter(el=>el.complete&&el.naturalWidth===1560).length,
  clipped:[...document.querySelectorAll("section")].flatMap((e,i)=>e.scrollHeight>e.clientHeight+1||e.scrollWidth>e.clientWidth+1?[i+1]:[]),
  stands:[...document.querySelectorAll("footer")].every(e=>e.innerText.includes("R2")&&e.innerText.includes(timed?"R11":"R5")),
  dimensions:[...document.querySelectorAll("text")].filter(e=>e.textContent.includes("15.000 m")).length,
  heights:[...document.querySelectorAll("text")].filter(e=>e.textContent.startsWith("OKFF")).length,
  rooms:[...document.querySelectorAll("text")].filter(e=>e.textContent.includes("m²")).length
 }),timed)
 console.log(info)
 if(timed)assert.equal(info.heights,6)
 assert.equal(info.images,7)
 assert(info.stands&&info.dimensions>0&&info.rooms>0&&info.pages>16)
 assert.deepEqual(info.clipped,[])
 await page.pdf({path:path.join(dir,"Umbauakte.pdf"),preferCSSPageSize:true,printBackground:true})
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
