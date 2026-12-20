// LAND-01 · Gegenrechnung für das Hanghaus ohne CAD-Bibliotheken.
// Alle Höhen in mm im Bezug H1, Grundriss in m. Die Ausgangsfläche ist eben.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const xs = [-10,-7,-3,0,8.18,8.55,10.1,12,16.5,20]
const ys = [-10,-2,0,2,4,8,11.5,20]
const natural = (x,y) => 640100 - 90*y + 10*x
const data = file => fs.readFileSync(path.join(__dirname,file),'utf8').trim()
  .split(/\r?\n/).filter(s=>/^[PK];/.test(s)).map(s=>s.split(';').slice(2).map(Number))
const points = data('Bestand.csv')
assert.equal(points.length,25)
for(const [x,y,z] of points) assert(Math.abs(natural(x,y)-1000*z)<1e-6)
const checks = data('Kontrolle.csv')
assert.deepEqual(checks.map(([x,y,z])=>Math.round(natural(x,y)-1000*z+1e-7)),[-4,3,-8,0])

// Für jedes Dreieck ist das Integral der linearen Höhendifferenz
// gleich Grundfläche mal Mittel der drei Eckwerte.
// Bei exakt halben Millimetern kann die Gleitkomma-Interpolation an
// gegenüberliegenden Rändern auf verschiedene Seiten runden.
function balance(cm,round=Math.round) {
  const door = 639960 + 10*cm
  const dz = ys.map((y,j)=>xs.map((x,i)=>{
    // Auch die interpolierten Randkoten werden im Zielnetz in mm angegeben.
    if(!j || !i || y===20 || x===20) return natural(x,y)-round(natural(x,y))
    let level
    if(i<=2) level = door - Math.max(0,y-4)*180
    else if(i<=4 && (j===2 || j===3)) level = door-140
    else if(j<=3) level = door + (2-y)*(natural(x,-10)-door)/12
    else if(i>=7) level = door - Math.max(0,y-8)*20
    else level = door - (y-2)*200
    return natural(x,y)-round(level)
  }))
  let total=0
  for(let j=1;j<ys.length;j++) for(let i=1;i<xs.length;i++) {
    const area = (xs[i]-xs[i-1])*(ys[j]-ys[j-1])
    // Gleiche Diagonalenlängen, die erste Punktkennung entscheidet.
    total += area*(2*dz[j-1][i-1]+dz[j-1][i]+dz[j][i-1]+2*dz[j][i])/6000
  }
  return total
}
const all = Array.from({length:81},(_,i)=>({cm:i-40,net:balance(i-40)}))
const best = all.reduce((a,b)=>Math.abs(a.net)<Math.abs(b.net)?a:b)
console.log({start:balance(0),plus30:balance(30),best})
assert.equal(best.cm,21)
for(const [cm,net] of [[0,113.72258],[21,-0.87547],[30,-49.98892]]) {
  const lo = balance(cm,x=>Math.round(x+1e-7))
  const hi = balance(cm,x=>Math.round(x-1e-7))
  console.log(cm,'cm · Rundungsintervall',lo,hi,'· Rust',net)
  assert(lo<=net+1e-8 && net<=hi+1e-8)
  assert(hi-lo<0.01)
  assert(Math.abs(balance(cm)-net)<0.005)
}
console.log('LAND-01 · 25 Messpunkte, 4 Kontrollen und 81 Höhenlagen nachgerechnet.')
