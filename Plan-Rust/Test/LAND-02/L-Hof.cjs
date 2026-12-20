// Unabhängige Flächen- und Volumenkontrolle im lokalen Koordinatensystem.
const { readFileSync } = require('node:fs')
const { join } = require('node:path')
const assert = require('node:assert/strict')
const lines = readFileSync(join(__dirname, 'L-Hof.csv'), 'utf8')
  .trim().split(/\r?\n/).filter(s=>!s.startsWith('#')).map(s=>s.split(';'))
const points = new Map(lines.filter(r=>r[0]==='P').map(([,id,...coords])=>[id,coords.map(Number)]))
const ring = lines.find(r=>r[0]==='G').slice(1).map(id=>points.get(id))
assert(ring.every(p=>p && p[2]===35))
const area = ring.reduce((sum,[x,y],i)=>{
  const [u,v] = ring[(i+1)%ring.length]
  return sum + x*v-y*u
},0)/2
assert.equal(Math.abs(area),1220)

// Dichtes Raster über dem L-förmigen Grundstück. Je Zelle zählt der
// tiefste Eingriff, auch wenn beide Baugruben dieselbe Zelle schneiden.
const step=0.01
function sample(secondX) {
  let volume=0
  for (let j=0;j<3000;j++) {
    const y=200+(j+0.5)*step
    const dy=Math.abs(y-210)-3
    for (let i=0;i<4500;i++) {
      const x=100+(i+0.5)*step
      if (x>132 && y>220) continue
      const dx=Math.min(Math.abs(x-110),Math.abs(x-secondX))-4
      volume+=Math.max(0,2-2*Math.max(dx,dy,0))*step*step
    }
  }
  return volume
}
const separate=sample(127)
const overlap=sample(119)
assert(Math.abs(separate-2*(124+8/3))<0.001)
assert(overlap<separate-1)
console.log({area,separate,overlap})
