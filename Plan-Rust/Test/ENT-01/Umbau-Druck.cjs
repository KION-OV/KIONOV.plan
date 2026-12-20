// Lokaler Druck der vom H1-Dateitest erzeugten Vektorpläne.
const {chromium}=require("playwright")
const fs=require("node:fs"),path=require("node:path"),assert=require("node:assert/strict")
const dir=path.resolve(process.argv[2])
const views=["Bestand","Gelb-Rot","Endstand"]
const get=(id,name)=>{
 const file=path.join(dir,id+"-"+name+".svg")
 const svg=fs.readFileSync(file,"utf8")
 assert(svg.includes('width="420mm"')&&svg.includes('1:100'))
 assert(!/<script|href=|onload=/i.test(svg))
 if(name==="Endstand")assert(!/#ffd000|#cf1e25/.test(svg))
 return svg
}
const eg=get("01","Gelb-Rot")
assert(eg.includes("#ffd000")&&eg.includes("#cf1e25"))
const drawings=[["01","Erdgeschoss"],["Schnitt-A-A","Wandschnitt A–A"],["Schnitt-B-B","Wandschnitt B–B"],["00","Untergeschoss"],["02","Obergeschoss"]]
let body=""
for(const [id,title] of drawings){
 const cut=id.includes("Schnitt")
 const group=views.map((view,i)=>{
 const svg=get(id,view)
 let geometry=svg.slice(svg.indexOf("</g>")+4,-6).replace(/<text[^>]*>[^<]*<\/text>/g,"")
 // Referenzmaße nur für das kontrollierte H1-Blatt.
 if(cut){
  for(const [z,y] of [["+3,13",1319.5],["±0,00",1632.5],["−2,88",1920.5]]){
   assert([...geometry.matchAll(/<rect x="[^"]+" y="([^"]+)" width="[^"]+" height="([^"]+)"/g)].some(r=>Math.abs(Number(r[1])+Number(r[2])-y)<0.01))
   geometry+='<path d="M1460 '+y+'h1290" stroke="#68828f" stroke-width="1.5" stroke-dasharray="14 8"/><text x="1342" y="'+(y-10)+'" font-size="35" fill="#334a5a">'+z+'</text>'
  }
 }else{
  geometry+='<g fill="#334a5a" font-size="35" text-anchor="middle"><path d="M1500 2010h1200 M1500 1950v75 M2700 1950v75" fill="none" stroke="#597586" stroke-width="2"/><text x="2100" y="2056">12,00 m · Achsmaß</text></g>'
  if(id==="01"&&i===1){
   assert(geometry.includes('x1="1980"')&&geometry.includes('x1="2045"'))
   geometry+='<path d="M1980 1020V933 M2045 1020V933 M1960 949H2170" fill="none" stroke="#334a5a" stroke-width="2"/><text x="2190" y="961" font-size="38" fill="#334a5a">0,65 m</text>'
  }
 }
 geometry+='<g fill="#334a5a"><path d="M1360 2200h400 M1360 2180v20 M1560 2180v20 M1760 2180v20" fill="none" stroke="#334a5a" stroke-width="4"/><text x="1780" y="2210" font-size="32">4 m</text></g>'
 return '<div><h2>'+view+'</h2><svg width="124mm" height="126mm" viewBox="1325 697.5 1550 1575">'+geometry+'</svg></div>'
 }).join("")
 body+='<section><header><b>KIONOV<span>.plan</span></b><small>H1 &nbsp; / &nbsp; WOHNHAUS AM HANG &nbsp; / &nbsp; UMBAU</small></header><h1>'+title+'</h1><main>'+group+'</main><p><i></i>Bestand &emsp; <i style="background:#ffd000"></i>Abbruch &emsp; <i style="background:#cf1e25"></i>Neubau</p><article>'+(cut?"Schnitt durch Wände und Öffnungen. Decken, Dach und Gelände sind ausgeblendet.":id==="01"?"Wand 7 um 65 cm nach Osten versetzt. Tür 12 um 1,20 m nach Westen verschoben. Gestrichelte Linien markieren die Wandarbeiten.":"Auf diesem Geschoss bleiben Wände und Öffnungen unverändert.")+'</article><footer>Entwurf · Synthetischer Referenzstand · Keine Einreichung <b>A3 &nbsp; / &nbsp; 1:125 bei 100 %</b></footer></section>'
}
for(const [id] of drawings)for(const view of views)body+='<section class="full">'+get(id,view)+'</section>'
const html='<!doctype html><html lang="de"><meta charset="utf-8"><title>H1 · Umbau</title><style>@page{size:420mm 297mm;margin:0}*{box-sizing:border-box;print-color-adjust:exact}body{margin:0;color:#142734;background:#edeff1;font:4mm Arial}section{width:420mm;height:297mm;break-after:page;overflow:hidden;padding:15mm;background:white;margin:auto}section:last-child{break-after:auto}.full{padding:0}header,footer{display:flex;justify-content:space-between;align-items:center;border-bottom:.3mm solid #b2c5ca;padding-bottom:5mm}header b{font-size:7mm}span{color:#00788c}small{font-size:3.5mm;letter-spacing:.35mm}h1{font-size:11mm;margin:9mm 0}main{display:flex;justify-content:space-between}main div{border-top:.7mm solid #00788c}h2{font-size:5mm;margin:4mm 0}svg{display:block}i{display:inline-block;width:6mm;height:3mm;background:#1c1c1c;margin-right:2mm}p{margin:7mm 0}article{color:#334a5a}footer{margin-top:11mm;padding-top:5mm;border-top:.3mm solid #b2c5ca;border-bottom:0;font-size:3.5mm}@media screen{section{margin:10px auto}}</style>'+body+'</html>'
;(async()=>{
 const b=await chromium.launch({channel:"msedge"})
 try{
 const page=await b.newPage({offline:true})
 await page.setContent(html)
 assert.equal(await page.locator("section").count(),20)
 const clipped=await page.locator("section").evaluateAll(els=>els.filter(e=>e.scrollHeight>e.clientHeight+1).length)
 assert.equal(clipped,0)
 const out=path.join(dir,"H1-Umbau")
 fs.writeFileSync(out+".html",html)
 await page.pdf({path:out+".pdf",preferCSSPageSize:true,printBackground:true})
 console.log(out)
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
