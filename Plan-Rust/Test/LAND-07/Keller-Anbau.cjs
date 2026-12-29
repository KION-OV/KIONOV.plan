// Kontrolle zu Keller-Anbau.md mit Zellmittelpunkten. Der Rechenweg nutzt
// weder das Rust-Programm noch die Formeln des Prüfblatts: Jede Spalte wird
// Phase für Phase ausgehoben und verfüllt.
const assert = require('node:assert/strict')
const step = 0.01, a = step * step
const grund = 100
const schichten = [['Oberboden', 99.7], ['Kies', 98], ['Fels', 94]]
const rand = (x, y, [l, o, r, u]) => Math.max(l - x, x - r, o - y, y - u)
const im = (x, y, q) => rand(x, y, q) < 0
const keller = { sohle: [19.4, 13.4, 30.6, 22.6], haus: [20, 14, 30, 22], z: 97 }
const anbau = { sohle: [30, 14.4, 36.6, 20.6], haus: [30, 15, 36, 20], z: 98.5 }
const flaeche = (g, x, y) => g === anbau && x < 30 ? Infinity
  : g.z + Math.max(0, rand(x, y, g.sohle)) / 0.5
const p1 = {}, p3 = {}
let fuell2 = 0, rueck = 0, fuell4 = 0, offen = 0, belastet = 0
function boden(ziel, oben, unten) {
  let dach = grund
  for (const [name, uk] of schichten) {
    const h = Math.min(oben, dach) - Math.max(unten, uk)
    if (h > 0) ziel[name] = (ziel[name] || 0) + h * a
    dach = uk
  }
}
for (let i = 0; i < 2300; i++) for (let j = 0; j < 1400; j++) {
  const x = 17 + (i + 0.5) * step, y = 11 + (j + 0.5) * step
  const k = Math.min(grund, flaeche(keller, x, y))
  boden(p1, grund, k)
  if (x < 25) belastet += (grund - Math.max(k, 99)) * a
  const f = flaeche(anbau, x, y)
  offen += Math.max(0, k - f) * a
  let z = k
  if (!im(x, y, keller.haus)) { fuell2 += (grund - k) * a; z = grund }
  if (f < z) {
    rueck += Math.max(0, z - Math.max(f, k)) * a
    if (f < k) boden(p3, k, f)
    if (!im(x, y, anbau.haus)) fuell4 += (grund - f) * a
  }
}
const soll = [
  ['Phase 1 Oberboden', p1.Oberboden, 50.793], ['Phase 1 Kies', p1.Kies, 245.553667],
  ['Phase 1 Fels', p1.Fels, 113.573333], ['Phase 2 Hinterfüllung', fuell2, 169.92],
  ['Phase 3 aus Hinterfüllung', rueck, 18.12375], ['Phase 3 Kies', p3.Kies, 42.84],
  ['Phase 3 Oberboden', p3.Oberboden, 11.89125], ['Phase 3 Fels', p3.Fels || 0, 0],
  ['Phase 4 Hinterfüllung', fuell4, 27.855], ['Folgephase bei offener Grube', offen, 54.73125],
  ['Belastungsfläche', belastet, 80.186667],
]
for (const [name, ist, wert] of soll) {
  console.log(name.padEnd(30), ist.toFixed(4), 'Handrechnung', wert)
  assert(Math.abs(ist - wert) < 0.05, name)
}
