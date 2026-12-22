// QA-05 · verdichtet einen Messordner aus Messen.ps1 zu Kennwerten und Diagramm.
// Aufruf: node Auswerten.cjs <Messordner> <Name>
// Schreibt <Name>.json, <Name>-Abschnitte.csv und <Name>-Verlauf.svg neben dieses Skript.
'use strict'
const fs = require('node:fs'), path = require('node:path')
const [dir, name] = process.argv.slice(2)
if (!dir || !/^[A-Za-z0-9-]+$/.test(name || '')) throw Error('Aufruf: node Auswerten.cjs <Messordner> <Name>')
const lesen = f => fs.readFileSync(path.join(dir, f), 'utf8').replace(/^\uFEFF/, '')
const csv = f => {
  if (!fs.existsSync(path.join(dir, f))) return []
  const [kopf, ...zeilen] = lesen(f).trim().split(/\r?\n/)
  const k = kopf.split(';')
  return zeilen.filter(Boolean).map(z => Object.fromEntries(z.split(';').map((v, i) => [k[i], v === '' ? null : isNaN(+v) ? v : +v])))
}
const stand = JSON.parse(lesen('Stand.json'))
const herkunft = fs.existsSync(path.join(dir, 'Herkunft.json')) ? JSON.parse(lesen('Herkunft.json')) : null
// Lokale Pfade bleiben außerhalb des Repositorys.
if (herkunft?.argumente) herkunft.argumente = herkunft.argumente.map(a => a.replace(/^(--qa05-ablage=).*/, '$1<Ablage>'))
const abschnitte = csv('Abschnitte.csv'), wechsel = csv('Wechsel.csv'), rechner = csv('Rechner.csv')
const q = (xs, p) => { const s = xs.filter(x => x != null && Number.isFinite(x)).sort((a, b) => a - b); return s.length ? s[Math.max(1, Math.ceil(p * s.length)) - 1] : null }
const r2 = x => x == null ? null : Math.round(x * 100) / 100
const SZ = ['Wohnhaus', 'Büropark', 'Komplex', 'Punktwolke']
const GRENZE = { fps: 59.5, bild: 20, eingabe: 50, wechsel: 100 }

const szenarien = {}
for (const s of [...SZ, 'Gesamt']) {
  const b = stand.verteilung[`${s} · Bildzeit`], e = stand.verteilung[`${s} · Eingabe`], w = stand.verteilung[`${s} · Bildzeit beim Wechsel`]
  if (!b) continue
  const teile = abschnitte.filter(a => s === 'Gesamt' || a.szenario === s)
  szenarien[s] = {
    abschnitte: teile.length, bilder: b.anzahl,
    bilder_pro_s_median: r2(1000 / b.p50_ms), bild_p95_ms: r2(b.p95_ms), bild_p99_ms: r2(b.p99_ms), bild_max_ms: r2(b.max_ms),
    eingaben: e?.anzahl ?? 0, eingabe_p50_ms: r2(e?.p50_ms), eingabe_p95_ms: r2(e?.p95_ms), eingabe_max_ms: r2(e?.max_ms),
    ohne_wirkung: teile.reduce((n, a) => n + (a.ohne_wirkung || 0), 0),
    bild_p95_beim_wechsel_ms: r2(w?.p95_ms),
    abschnitte_bild_p95_bis_20: teile.filter(a => a.bild_p95_ms <= GRENZE.bild).length,
    abschnitte_eingabe_p95_bis_50: teile.filter(a => a.eingabe_p95_ms <= GRENZE.eingabe).length,
    schlechtester_abschnitt_bild_p95_ms: r2(q(teile.map(a => a.bild_p95_ms), 1)),
    laden_voll_ms_median: r2(q(teile.map(a => a.laden_voll_ms), 0.5)),
  }
}
const wechselarten = {}
for (const w of wechsel) {
  const k = `${w.szenario} · ${w.art}`
  ;(wechselarten[k] ??= []).push(w)
}
const wechselwerte = Object.fromEntries(Object.entries(wechselarten).map(([k, v]) => {
  const voll = v.map(x => x.vollstaendig_ms)
  return [k, {
    anzahl: v.length, ohne_abschluss: voll.filter(x => x == null).length,
    erstbild_p95_ms: r2(q(v.map(x => x.erstbild_ms), 0.95)),
    vollstaendig_p50_ms: r2(q(voll, 0.5)), vollstaendig_p95_ms: r2(q(voll, 0.95)), vollstaendig_max_ms: r2(q(voll, 1)),
    bis_100_ms: voll.filter(x => x != null && x <= GRENZE.wechsel).length,
  }]
}))
const g = szenarien.Gesamt || {}
const alleWechsel = wechsel.map(w => w.vollstaendig_ms)
const abnahme = {
  bilder_pro_s_median: { wert: g.bilder_pro_s_median, ziel: '≥ 60 (gewertet ab 59,5 bei 60-Hz-Anzeige)', erfuellt: g.bilder_pro_s_median >= GRENZE.fps },
  bild_p95_ms: { wert: g.bild_p95_ms, ziel: '≤ 20', erfuellt: g.bild_p95_ms <= GRENZE.bild },
  eingabe_p95_ms: { wert: g.eingabe_p95_ms, ziel: '≤ 50', erfuellt: g.eingabe_p95_ms <= GRENZE.eingabe },
  ansichtenwechsel_max_ms: { wert: r2(alleWechsel.some(x => x == null) ? null : q(alleWechsel, 1)), p95: r2(q(alleWechsel, 0.95)), ziel: '≤ 100 je Wechsel', erfuellt: alleWechsel.length > 0 && alleWechsel.every(x => x != null && x <= GRENZE.wechsel) },
}
const zahl = (k, i) => rechner.map(z => z[k]).filter(Number.isFinite)
const rech = rechner.length ? {
  proben: rechner.length,
  cpu_gesamt_prozent: { median: q(zahl('CPU_gesamt_Prozent'), 0.5), max: q(zahl('CPU_gesamt_Prozent'), 1) },
  frei_mib_min: q(zahl('Frei_MiB'), 0),
  cad_arbeitssatz_mib: { min: q(zahl('CAD_Arbeitssatz_MiB'), 0), max: q(zahl('CAD_Arbeitssatz_MiB'), 1), letzte: rechner.at(-1).CAD_Arbeitssatz_MiB },
  cad_privat_mib: { erste: rechner[0].CAD_Privat_MiB, max: q(zahl('CAD_Privat_MiB'), 1), letzte: rechner.at(-1).CAD_Privat_MiB },
  ki_arbeitssatz_mib_max: q(zahl('KI_Arbeitssatz_MiB'), 1),
} : null
const out = {
  paket: 'QA-05', lauf: path.basename(dir), version: stand.version, stand: stand.stand, fehler: stand.fehler,
  laufzeit_h: r2(stand.laufzeit_s / 3600), runden: stand.runden_abgeschlossen, navigation_s_je_abschnitt: stand.navigation_s_je_abschnitt,
  geraet: { adapter: stand.adapter, ...(herkunft || {}) }, ki: stand.ki, rekonstruktion: stand.rekonstruktion,
  abnahme, szenarien, wechsel: wechselwerte, rechner: rech, hinweise: stand.hinweise,
}
const ziel = __dirname
fs.writeFileSync(path.join(ziel, `${name}.json`), JSON.stringify(out, null, 2) + '\n')
const spalten = ['runde', 'szenario', 'ansicht', 'beginn_s', 'bilder', 'bilder_pro_s', 'bild_p50_ms', 'bild_p95_ms', 'bild_max_ms', 'eingaben', 'eingabe_p95_ms', 'eingabe_max_ms', 'wechsel_bild_p95_ms', 'laden_voll_ms', 'ki_antworten', 'rekonstruktionen']
fs.writeFileSync(path.join(ziel, `${name}-Abschnitte.csv`), [spalten.join(';'), ...abschnitte.map(a => spalten.map(k => a[k] ?? '').join(';'))].join('\n') + '\n')

// Diagramm: zwei Felder mit je eigener Achse, Abschnitts-p95 über der Laufzeit.
const FARBE = { Wohnhaus: '#257de0', 'Büropark': '#f47230', Komplex: '#00b894', Punktwolke: '#f2a600' }
const W = 960, H = 640, L = 64, R = 150, T = 48, PH = 230, GAP = 70
const tmax = Math.max(1, ...abschnitte.map(a => a.beginn_s / 60))
const x = t => L + (t / tmax) * (W - L - R)
const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;')
let svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" font-family="Segoe UI, Arial, sans-serif" font-size="12">\n<rect width="${W}" height="${H}" fill="#ffffff"/>\n`
svg += `<text x="${L}" y="24" font-size="15" font-weight="600" fill="#191919">QA-05 · ${esc(name)} · p95 je Abschnitt über ${r2(out.laufzeit_h)} h</text>\n`
const feld = (oben, titel, key, grenze) => {
  const werte = abschnitte.map(a => a[key]).filter(Number.isFinite)
  const ymax = Math.max(grenze * 1.6, Math.ceil(Math.min(q(werte, 1) ?? grenze, grenze * 5) / 10) * 10)
  const y = v => oben + PH - (Math.min(v, ymax) / ymax) * PH
  let s = `<text x="${L}" y="${oben - 10}" font-weight="600" fill="#191919">${esc(titel)}</text>\n`
  for (let k = 0; k <= 4; k++) {
    const v = (ymax / 4) * k
    s += `<line x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}" stroke="#e6e6e6"/><text x="${L - 8}" y="${y(v) + 4}" text-anchor="end" fill="#666666">${r2(v)}</text>\n`
  }
  s += `<line x1="${L}" x2="${W - R}" y1="${y(grenze)}" y2="${y(grenze)}" stroke="#191919" stroke-dasharray="5 4"/><text x="${W - R + 6}" y="${y(grenze) + 4}" fill="#191919">Ziel ${grenze} ms</text>\n`
  for (const sz of SZ) {
    const pts = abschnitte.filter(a => a.szenario === sz && Number.isFinite(a[key]))
    if (!pts.length) continue
    if (pts.length > 1) s += `<polyline fill="none" stroke="${FARBE[sz]}" stroke-width="2" points="${pts.map(a => `${x(a.beginn_s / 60).toFixed(1)},${y(a[key]).toFixed(1)}`).join(' ')}"/>\n`
    for (const a of pts) s += `<circle cx="${x(a.beginn_s / 60).toFixed(1)}" cy="${y(a[key]).toFixed(1)}" r="4" fill="${FARBE[sz]}" stroke="#ffffff" stroke-width="2"/>\n`
  }
  return s
}
svg += feld(T + 30, 'Bildzeit p95 je Abschnitt (ms)', 'bild_p95_ms', GRENZE.bild)
svg += feld(T + 30 + PH + GAP, 'Eingabe p95 je Abschnitt (ms)', 'eingabe_p95_ms', GRENZE.eingabe)
const unten = T + 30 + 2 * PH + GAP
for (let k = 0; k <= 5; k++) {
  const t = (tmax / 5) * k
  svg += `<text x="${x(t)}" y="${unten + 18}" text-anchor="middle" fill="#666666">${Math.round(t)}</text>\n`
}
svg += `<text x="${(L + W - R) / 2}" y="${unten + 38}" text-anchor="middle" fill="#666666">Laufzeit in Minuten</text>\n`
SZ.forEach((sz, i) => {
  svg += `<circle cx="${W - R + 14}" cy="${T + 60 + i * 20}" r="5" fill="${FARBE[sz]}"/><text x="${W - R + 26}" y="${T + 64 + i * 20}" fill="#191919">${esc(sz)}</text>\n`
})
svg += '</svg>\n'
fs.writeFileSync(path.join(ziel, `${name}-Verlauf.svg`), svg)
console.log(JSON.stringify({ stand: out.stand, laufzeit_h: out.laufzeit_h, runden: out.runden, abnahme, ki: stand.ki.antworten, rek: stand.rekonstruktion.laeufe }, null, 1))
