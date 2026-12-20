const fs=require("node:fs");
const path=require("node:path");
const { chromium }=require("playwright");
const {pathToFileURL}=require("node:url");
(async()=>{
const dir=process.argv[2]||"0.9.7";
if(!/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(dir))throw Error("Prüfordner");
const folder=path.join(__dirname,dir);
const browser=await chromium.launch({headless:true,args:["--disable-gpu","--disable-background-networking","--disable-component-update"]});
try{
const ctx=await browser.newContext({offline:true,viewport:{width:1250,height:910},deviceScaleFactor:1});
let page=await ctx.newPage();await page.route(/^https?:/,r=>r.abort());
for(let name of ["Detail-121","Detail-122","Detail-124","Detail-125","Schnitt"]){
let file=path.join(folder,name+".svg");
let content=fs.readFileSync(file,"utf8");
if(/<(?:script|foreignObject|image|use)|\bonload\s*=/i.test(content))throw Error("Unerwartetes SVG");
await page.goto(pathToFileURL(file).href);
const edges=await page.evaluate(()=>{
let svg=document.documentElement;if (svg.nodeName!=="svg")throw Error("SVG");
let view=svg.viewBox.baseVal;
if(!view.width||!view.height)throw Error("Fehlender Bildrahmen");
let mx=Math.min(1220/view.width,900/view.height);
svg.style.width=(view.width*mx)+"px";svg.style.height=(view.height*mx)+"px";
let r=svg.getBoundingClientRect();
return [...svg.querySelectorAll("text")].filter(t=>{let b=t.getBoundingClientRect();return b.left<r.left-.5||b.top<r.top-.5||b.right>r.right+.5||b.bottom>r.bottom+.5}).map(t=>t.textContent)
});
console.log(name," · Texte außerhalb",edges);
await page.locator("svg").screenshot({path:path.join(folder,name+".png")});
if(edges.length)process.exitCode=1;
}
}finally{await browser.close()}
})().catch(err=>{console.error(err.message);process.exitCode=1})
