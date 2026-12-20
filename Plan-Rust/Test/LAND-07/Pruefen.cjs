// Vergleich für H1 am Hang. Aus dem Rust-Test kommt nur das Zielgelände
// vor dem Aushub. Schnitt, Bodenschichten und Mengen werden hier mit
// Zellmittelpunkten berechnet, unabhängig von der Polyederzerlegung.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const fixture = path.join(__dirname, 'Zielnetz.json')
const mesh = JSON.parse(fs.readFileSync(fixture, 'utf8'))
const near = (a,b,eps) => assert(Math.abs(a-b) < eps, a+' statt '+b)
const step = .01
const cols = 2200, rows = 1800
const grid = new Float64Array(rows * cols).fill(NaN)
for (const [[x,y,z],[p,q,r],[a,b,c]] of mesh) {
  const den = (p-x)*(b-y)-(q-y)*(a-x)
  assert(Math.abs(den)>1e-10)
  const left = Math.max(0, Math.floor((Math.min(x,p,a)+4)/step))
  const right = Math.min(cols, Math.ceil((Math.max(x,p,a)+4)/step))
  const start = Math.max(0, Math.floor((Math.min(y,q,b)+4)/step))
  const until = Math.min(rows, Math.ceil((Math.max(y,q,b)+4)/step))
  for (let j=start;j<until;j++) for(let i=left;i<right;i++){
    const dx = (i+.5)*step-4-x, dy=(j+.5)*step-4-y
    const u = (dx*(b-y)-dy*(a-x))/den
    const v = (dy*(p-x)-dx*(q-y))/den
    if(u>=-1e-10 && v>=-1e-10 && u+v<=1+1e-10)
      grid[j*cols+i] = z + u*(r-z)+v*(c-z)
  }
}
// Strahlen von B1 zum Rechteck B2 bis B5. An jeder Seite liegen zwei
// bekannte Schichttiefen. Linear bis zum Messpunkt in der Mitte auswerten.
function horizon(x,y) {
  const east=(x-6)/11, west=(6-x)/12, north=(4-y)/10, south=(y-4)/12
  const t = Math.max(east,west,north,south)
  if (t>1) return null
  if (t===0) return [.35,2.1,5]
  const u = (12+(x-6)/t)/23, v=(10+(y-4)/t)/22
  const edge = t===north ? .30+.20*u : t===south ? .26+.16*u :
    t===east ? .50-.08*v : .30-.04*v
  return [.35+t*(edge-.35),2.1+t*(2*edge-.4),5+t*(1+edge)]
}
const totals = [[0,0,0,0],[0,0,0,0]]
function add(acc,top,base,stock,depths) {
  if(top<=base) return
  let rest = top-base
  if (depths) {
    let high = stock
    for(let i=0;i<3;i++){
      const low = stock-depths[i]
      const overlap = Math.max(0,Math.min(top,high)-Math.max(base,low))
      acc[i] += overlap*step*step
      rest -= overlap
      high = low
    }
  }
  acc[3] += rest*step*step
}
for(let j=0;j<rows;j++) for(let i=0;i<cols;i++){
  const z = grid[j*cols+i]
  assert(Number.isFinite(z))
  const x=(i+.5)*step-4,y=(j+.5)*step-4
  // Sechseck mit zwei schrägen Flanken, danach Rechteck.
  const run = Math.max(0,-x,x-12,-y,y-9,(2*x-3*y-18)/Math.sqrt(13),
    (2*x+3*y-45)/Math.sqrt(13))
  const h1 = Math.min(z,636.6+run/.65)
  const h2 = Math.min(h1,636.2+Math.max(0,Math.abs(x-12)-2.5,Math.abs(y-7)-2)/.65)
  if(z===h2) continue
  assert(i>0 && j>0 && i<cols-1 && j<rows-1, 'Raster zu klein')
  const s = 640.1-.09*y+.01*x, depths=horizon(x,y)
  add(totals[0],z,h1,s,depths)
  add(totals[1],h1,h2,s,depths)
}
// Tatsächlich aus dem Editor ausgegebenes, auf 0,001 m³ gerundetes Prüfblatt.
const report = fs.readFileSync(path.join(__dirname, 'Beispiel.txt'), 'utf8')
assert(report.includes('Vorschau') && report.includes('Fachprüfung offen'))
const phases = [...report.matchAll(/^Phase (\d+) · neuer Aushub ([\d.]+) m³\r?\n((?:[^\n]+\n){4})Wiedereinbau ([\d.]+) · Abfuhr ([\d.]+) · Zufuhr ([\d.]+) m³ · Restvorrat ([\d.]+) m³/gm)]
assert.equal(phases.length,2)
let stockpile = 0
for(let phase=0;phase<2;phase++){
  const sum=totals[phase].reduce((a,b)=>a+b)
  console.log('Phase',phase+1,'m³',sum,'Oberboden, Kies, Schluff, unbekannt',totals[phase])
  const [,id,quantity,materials,reuse,haul,supply,balance] = phases[phase]
  assert.equal(Number(id),phase+1)
  near(sum,Number(quantity),.01)
  const rows = materials.trim().split(/\r?\n/)
  totals[phase].forEach((m,k)=>{
    const [name,amount,unit] = rows[k].split(/\s+/)
    assert.equal(name,['Oberboden','Kies','Schluff','Unbekannt'][k])
    assert.equal(unit,'m³')
    near(m,Number(amount),.01)
  })
  assert.equal(Number(supply),phase===0 ? 0 : 8)
  stockpile += sum - Number(reuse) - Number(haul)
  near(stockpile, Number(balance),.01)
}
// Numerischer Vergleich für den frei angenommenen homogenen Einzelfall.
const beta=Math.atan(1/.65)
const sigma=20*.5*Math.cos(beta)**2
const tau=20*.5*Math.sin(beta)*Math.cos(beta)
const factor=(3+(sigma-2)*Math.tan(Math.PI/6))/tau
console.log('Einzelfall, keine Freigabe', {sigma,tau,factor})
near(factor,Number(report.match(/^F = ([\d.]+) · Ziel/m)[1]),.00005)
assert(report.includes('Vergleichsziel unterschritten'))
