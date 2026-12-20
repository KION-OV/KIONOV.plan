// H1 · unabhängige Rasterintegration mit Zellmittelpunkten.
// Verwendet die Geometrie des synthetischen Beispiels direkt in Metern.
const assert = require('node:assert/strict')
const xs = [-10,-7,-3,0,8.18,8.55,10.1,12,16.5,20]
const ys = [-10,-2,0,2,4,8,11.5,20]
const stock = (x,y) => 640.1 - 0.09*y + 0.01*x
function proposed(x,y) {
  let z
  if (Math.min(x,y) === -10 || Math.max(x,y) === 20) z = stock(x,y)
  else if (x >= -7 && x <= 0 && y >= 4) z = 639.96 - (y-4)*0.22
  else if (x <= -3) z = 639.96
  else if (x <= 8.18 && y >= 0 && y <= 2) z = 639.82
  else if (y <= 2) z = 639.96 + (2-y)*(stock(x,-10)-639.96)/12
  else if (x >= 12) z = 639.96 - Math.max(0,y-8)*0.02
  else z = 639.96 - (y-2)*0.2
  return Math.round(z*1000)/1000 + (x===16.5 && y===11.5 ? 0.25 : 0)
}
function sample(step) {
  let cut=0, fill=0, pit=0
  for (let j=1;j<ys.length;j++) for (let i=1;i<xs.length;i++) {
    const [x0,x1,y0,y1]=[xs[i-1],xs[i],ys[j-1],ys[j]]
    const nx=Math.ceil((x1-x0)/step), ny=Math.ceil((y1-y0)/step)
    const area=(x1-x0)*(y1-y0)/(nx*ny)
    const a=proposed(x0,y0), b=proposed(x1,y0), c=proposed(x0,y1), d=proposed(x1,y1)
    for (let row=0;row<ny;row++) for (let col=0;col<nx;col++) {
      const u=(col+0.5)/nx, v=(row+0.5)/ny
      const x=x0+u*(x1-x0), y=y0+v*(y1-y0)
      const z=u>v ? a*(1-u)+b*(u-v)+d*v : a*(1-v)+c*(v-u)+d*u
      const excavation=636.6+Math.max(0, Math.abs(x-6)-6.5, Math.abs(y-4)-4.5)/0.65
      cut+=area*Math.max(0,stock(x,y)-z)
      fill+=area*Math.max(0,z-stock(x,y))
      pit+=area*Math.max(0,z-excavation)
    }
  }
  return {cut,fill,pit}
}
const result=sample(0.01)
console.log('LAND-02 / LAND-07 · Raster bis 1 cm · m³',result)
for(const [key,expected] of Object.entries({cut:153.83751,fill:51.82761,pit:510.357})) {
  assert(Math.abs(result[key]-expected)<0.01,key)
}
