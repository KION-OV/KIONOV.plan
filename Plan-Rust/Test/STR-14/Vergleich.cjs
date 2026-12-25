// STR-14 · Dieselben Aufträge mit dem unveränderten STRUCT und mit der
// Bibliothek Tragwerk rechnen und jede Zahl vergleichen. Aufruf: siehe HILFE.
const fs = require('node:fs'), os = require('node:os'), path = require('node:path')
const assert = require('node:assert/strict')
const { createHash } = require('node:crypto'), { spawn } = require('node:child_process')

const HILFE = `node Vergleich.cjs --struct <Programm> --tragwerk <Programm> [Optionen]

  --fall A,B        nur Fälle, deren Kennung so beginnt, etwa Holz oder P27
  --faelle <Ordner> zusätzliche Entwürfe (*.json), PLAN-Datei gleichen Namens
                    oder die einzige .kplan im selben Ordner
  --ausgabe <Neu>   Rechendaten und Ergebnis in einem neuen Ordner behalten
  --zeitgrenze <s>  je Programmaufruf, Vorgabe 900
  --selbsttest      nur das Werkzeug und die Fälle prüfen, ohne Programme

Beendigung mit 0 nur, wenn alle Werte gleich sind. Zulässig ist allein, was
Faelle.json namentlich nennt: Ausnahmen, neue Textfelder, erwartete Ablehnungen.`

const sha = b => createHash('sha256').update(b).digest('hex')
const lesen = f => fs.readFileSync(f, 'utf8')
const HAUS = path.join(__dirname, '../../Tragwerk/tests/referenzhaus')
/** Jeder Eintrag, der einen Unterschied zulässt, nennt Ort und Grund. Neue
 *  Felder und erwartete Ablehnungen nennen auch ihre Quelle. */
function katalogPruefen(k) {
  const text = v => typeof v === 'string' && v.trim() !== ''
  for (const [liste, felder] of [['ausnahmen', ['fall', 'pfad', 'grund']], ['neueFelder', ['pfad', 'grund', 'quelle']], ['ablehnungen', ['fall', 'meldung', 'grund', 'quelle']]]) {
    for (const x of k[liste]) for (const f of felder) if (!text(x[f])) throw new Error(`Faelle.json · ${liste}: „${f}“ fehlt bei ${JSON.stringify(x)}`)
  }
  return k
}
const KATALOG = katalogPruefen(JSON.parse(lesen(path.join(__dirname, 'Faelle.json'))))

// ---------------------------------------------------------------- Vergleich
const kurz = v => { const s = Object.is(v, -0) ? '-0' : JSON.stringify(v) ?? 'fehlt'; return s.length > 90 ? s.slice(0, 87) + '…' : s }

/** Vergleicht zwei gelesene JSON-Werte vollständig. Zahlen müssen exakt gleich
 *  sein. Zulässig ist nur, was `ausnahmen` mit Pfad und beiden Werten nennt,
 *  und ein Text unter einem Pfad aus `neueFelder`, den STRUCT nicht kennt. */
function vergleichen(a, b, ausnahmen = [], neueFelder = []) {
  const aus = { zahlen: 0, werte: 0, fehler: 0, beispiele: [], groesste: 0, ort: '', genutzt: new Set(), neu: new Map() }
  const melden = (pfad, x, y) => {
    const i = ausnahmen.findIndex(e => e.pfad === pfad && Object.is(e.struct, x) && Object.is(e.tragwerk, y))
    if (i >= 0) return void aus.genutzt.add(i)
    if (x === undefined && typeof y === 'string' && neueFelder.some(e => e.pfad === pfad)) return void aus.neu.set(pfad, y)
    aus.fehler++
    if (aus.beispiele.length < 8) aus.beispiele.push(`${pfad} · STRUCT ${kurz(x)} · Tragwerk ${kurz(y)}`)
    if (typeof x === 'number' && typeof y === 'number') {
      const rel = Math.abs(x - y) / Math.max(Math.abs(x), Math.abs(y), Number.MIN_VALUE)
      if (rel > aus.groesste) { aus.groesste = rel; aus.ort = pfad }
    }
  }
  const gehen = (x, y, pfad) => {
    if (x !== null && y !== null && typeof x === 'object' && typeof y === 'object' && Array.isArray(x) === Array.isArray(y)) {
      if (Array.isArray(x)) {
        if (x.length !== y.length) melden(pfad + '/length', x.length, y.length)
        for (let i = 0; i < Math.min(x.length, y.length); i++) gehen(x[i], y[i], `${pfad}/${i}`)
      } else {
        for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) {
          const p = `${pfad}/${k}`
          if (!Object.hasOwn(x, k)) melden(p, undefined, y[k])
          else if (!Object.hasOwn(y, k)) melden(p, x[k], undefined)
          else gehen(x[k], y[k], p)
        }
      }
      return
    }
    aus.werte++
    if (typeof x === 'number') aus.zahlen++
    if (!Object.is(x, y)) melden(pfad, x, y)
  }
  gehen(a, b, '')
  return aus
}
/** Stellen, an denen ein Fach nicht gerechnet, sondern einen Grund genannt hat.
 *  Übernommene Eingaben zählen nicht. Bei Pfählen heißt dort ein Textfeld
 *  „block“ und beschreibt die Blockwerte. */
function sperren(d) {
  const aus = []
  const gehen = (v, pfad) => {
    if (v === null || typeof v !== 'object') return
    for (const [k, x] of Object.entries(v)) {
      if (k === 'input') continue
      if ((k === 'block' || k === 'blocked') && typeof x === 'string') aus.push(`${pfad}/${k} · ${x}`)
      else gehen(x, `${pfad}/${k}`)
    }
  }
  gehen(d, '')
  return aus
}

// ------------------------------------------------- Referenzhaus als .kplan
/** Verdichtet JSON ohne Zahlen neu zu schreiben und merkt sich die Textstellen
 *  der ersten drei Ebenen. So bleiben die Prüfwerte von PLAN erhalten. */
function verdichten(text) {
  let aus = '', i = 0
  const stellen = new Map()
  const zeichenkette = () => {
    const start = i++
    while (text[i] !== '"') i += text[i] === '\\' ? 2 : 1
    return text.slice(start, ++i)
  }
  const leer = () => { while (' \n\r\t'.includes(text[i]) && i < text.length) i++ }
  const wert = weg => {
    leer()
    const start = aus.length, c = text[i]
    if (c === '{' || c === '[') {
      const ende = c === '{' ? '}' : ']'
      aus += c; i++
      for (let n = 0; ; n++) {
        leer()
        if (text[i] === ende) break
        if (text[i] === ',') { aus += ','; i++; leer() }
        let k = n
        if (c === '{') { const s = zeichenkette(); k = JSON.parse(s); aus += s; leer(); assert.equal(text[i++], ':'); aus += ':' }
        wert([...weg, k])
      }
      aus += ende; i++
    } else if (c === '"') aus += zeichenkette()
    else {
      const m = /^[^\s,\]}]+/.exec(text.slice(i, i + 64))[0]
      i += m.length
      aus += m.replace(/e([+-]?)0+(\d)/, 'e$1$2')
    }
    if (weg.length && weg.length <= 3) stellen.set(weg.join('\0'), [start, aus.length])
  }
  wert([])
  return (...weg) => aus.slice(...stellen.get(weg.join('\0')))
}
const SCHEMA = [
  'CREATE TABLE project (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL) STRICT',
  'CREATE TABLE objects (token TEXT PRIMARY KEY, storey INTEGER NOT NULL, local_id INTEGER NOT NULL, kind TEXT NOT NULL, host TEXT, body BLOB NOT NULL) WITHOUT ROWID, STRICT',
  'CREATE TABLE revisions (number INTEGER PRIMARY KEY, parent TEXT NOT NULL, content TEXT NOT NULL, digest TEXT NOT NULL, objects INTEGER NOT NULL, written INTEGER NOT NULL, removed INTEGER NOT NULL) STRICT']
const u64 = n => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(n)); return b }
const u32 = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b }
const mitLaenge = b => [u64(b.length), b]
/** Stand 1 des Referenzhauses. Nur sein Prüfwert gehört zur Revisionsfolge. */
const ERSTER_INHALT = 'f37821425f8d0e83e287a1d36795f6df903ab0b63b119016e2ae99ae7b28fe3b'

function hausSchreiben(ziel) {
  const { DatabaseSync } = require('node:sqlite')
  const text = lesen(path.join(HAUS, 'Projekt.json')), p = JSON.parse(text), stelle = verdichten(text)
  const projekt = Buffer.from(stelle('project'))
  const zeilen = Object.entries(p.rows).map(([token, r]) => ({ token, ...r, daten: Buffer.from(stelle('rows', token, 'payload')) }))
    .sort((a, b) => Buffer.compare(Buffer.from(a.token), Buffer.from(b.token)))
  const inhalt = sha(Buffer.concat([Buffer.from('KIONOV.plan/2/content\0'), ...mitLaenge(projekt), u64(zeilen.length),
    ...zeilen.flatMap(z => [...mitLaenge(Buffer.from(z.token)), u32(z.floor), u32(z.local), ...mitLaenge(Buffer.from(z.class)),
      ...mitLaenge(Buffer.from(z.host ?? '')), ...mitLaenge(z.daten)])]))
  const pruefwert = (nr, vor, inh, ...n) => sha(Buffer.concat([Buffer.from('KIONOV.plan/2/revision\0'), u64(nr), Buffer.from(vor), Buffer.from(inh), ...n.map(u64)]))
  const n = zeilen.length, d1 = pruefwert(1, '', ERSTER_INHALT, n, n, 0), d2 = pruefwert(2, d1, inhalt, n, 0, 0)
  assert.equal(d2, p.digest, 'Das Referenzhaus lässt sich nicht unverändert als .kplan schreiben.')
  const db = new DatabaseSync(ziel)
  db.exec(`PRAGMA application_id=${0x4b504c4e}; PRAGMA user_version=2;`)
  SCHEMA.forEach(s => db.exec(s))
  db.exec('BEGIN')
  db.prepare('INSERT INTO project VALUES(1,?)').run(projekt)
  const zeile = db.prepare('INSERT INTO objects VALUES(?,?,?,?,?,?)')
  zeilen.forEach(z => zeile.run(z.token, z.floor, z.local, z.class, z.host, z.daten))
  const rev = db.prepare('INSERT INTO revisions VALUES(?,?,?,?,?,?,?)')
  rev.run(1, '', ERSTER_INHALT, d1, n, n, 0)
  rev.run(2, d1, inhalt, d2, n, 0, 0)
  db.exec('COMMIT')
  db.close()
}
/** Der österreichische Entwurf unterscheidet sich nur in Land, Region und
 *  Normgrundlage. Prüfwerte beider Entwürfe stammen aus STRUCT. */
const LAENDER = {
  DE: [],
  AT: [['"country":"DE"', '"country":"AT"'], ['"region":"Bayern"', '"region":"Tirol"'],
    ['"basis":"DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"', '"basis":"ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"'],
    ['4ae31e9efb3b47af9102339a0b1959164970137b06c5e2a0382896accee5a947', '16426baf6e06a7252a9f6151f761fe5d51d8482e42f6fd7268de74e6199dd7a8']]
}
const ersetzen = (s, paare) => paare.reduce((t, [a, b]) => { assert.equal(t.split(a).length, 2, `Genau einmal erwartet: ${a}`); return t.replace(a, () => b) }, s)
function hausEntwurf(land) {
  const p = JSON.parse(lesen(path.join(HAUS, 'Projekt.json')))
  const quelle = { projekt_id: p.project.book.meta.uid, revision: `${p.project.book.meta.revision} · Stand ${p.nummer}`, digest: p.digest, beispiel: false }
  const system = ersetzen(verdichten(lesen(path.join(HAUS, 'STRUCT.json')))('system'), LAENDER[land])
  const fach = { bilanz: { korrektur: {}, waende: [false, false], lager: false }, modell: { n: 4, dick: false, gelenk: false }, vorgeschlagen: false, rechnen: false, last_a: 100, last_b: 100, vergroesserung: 1400, winkel: 29, netzlinien: true, kombinationen: [] }
  const entwurf = { system: null, auftrag: null, fach, notiz: '', markierung: null, vorschlag: null }
  return ersetzen(JSON.stringify({ format: 'kionov.fach/1', modul: 'struct', quelle, entwurf }), [['"system":null', `"system":${system}`]])
}

// ------------------------------------------------------------------- Fälle
/** Legt alle Eingaben im Arbeitsordner an und gibt die Aufträge zurück. */
function faelleAnlegen(ordner, zusatz) {
  const ziel = n => path.join(ordner, n), aus = []
  const p27 = (id, text, args) => aus.push({ id, bereich: 'FEM', land: '–', text, args, ausgabe: 'stdout' })
  p27('P27-Pruefung', 'Testbau P27, Eingangskontrolle', ['--check'])
  for (const n of [2, 4, 6]) p27(`P27-Netz-${n}`, `Testbau P27, Netzstufe ${n}`, ['--fem', String(n)])
  const entwurf = f => aus.push({ ...f, ausgabe: 'datei' })
  hausSchreiben(ziel('Haus.kplan'))
  for (const land of ['DE', 'AT']) {
    const datei = ziel(`Haus-${land}.json`)
    fs.writeFileSync(datei, hausEntwurf(land))
    entwurf({ id: `Referenzhaus-${land}`, bereich: 'Gebäudelauf', land, text: 'Wohnhaus mit Anbau aus PLAN', datei, plan: ziel('Haus.kplan'), lastfaelle: 12, nachweis: 'plateBedding' })
  }
  for (const f of KATALOG.entwuerfe) entwurf({ ...f, datei: path.join(__dirname, 'Faelle', f.entwurf) })
  // Gegenprobe: Eine geänderte Eingabe ohne neue Bestätigung darf nicht rechnen.
  const alt = lesen(path.join(__dirname, 'Faelle/Rahmen-DE.json')), neu = alt.replace('"e_gpa":30.0', '"e_gpa":31.0')
  assert.notEqual(alt, neu)
  fs.writeFileSync(ziel('Unbestaetigt.json'), neu)
  entwurf({ id: 'Unbestaetigt', bereich: 'Bestätigung', land: 'DE', text: 'Geänderter Rahmen ohne neue Bestätigung', datei: ziel('Unbestaetigt.json'), abgelehnt: true })
  for (const [i, o] of zusatz.entries()) {
    const plaene = fs.readdirSync(o).filter(f => /\.kplan$/i.test(f))
    for (const f of fs.readdirSync(o).filter(f => /\.json$/i.test(f)).sort()) {
      const datei = path.resolve(o, f), name = path.basename(f, path.extname(f))
      let d; try { d = JSON.parse(lesen(datei)) } catch { continue }
      if (d.format !== 'kionov.fach/1' || d.modul !== 'struct') continue
      const plan = plaene.find(p => path.basename(p, path.extname(p)) === name) ?? (plaene.length === 1 ? plaene[0] : undefined)
      entwurf({ id: `Zusatz${i + 1}-${name}`, bereich: 'Zusatz', land: d.entwurf?.system?.norm?.country ?? '–', text: `Zusätzlicher Entwurf aus ${path.basename(path.resolve(o))}`, datei, plan: plan && !d.quelle.projekt_id.startsWith('struct-local-') ? path.resolve(o, plan) : undefined })
    }
  }
  assert.equal(new Set(aus.map(f => f.id)).size, aus.length, 'Kennungen der Fälle sind nicht eindeutig.')
  return aus
}

// ------------------------------------------------------------------ Aufruf
function starten(programm, args, heim, grenze) {
  return new Promise(fertig => {
    const js = /\.c?js$/i.test(programm)
    const kind = spawn(js ? process.execPath : programm, js ? [programm, ...args] : args,
      { windowsHide: true, timeout: grenze * 1000, env: { ...process.env, LOCALAPPDATA: heim, HOME: heim }, stdio: ['ignore', 'pipe', 'pipe'] })
    const out = [], err = []
    kind.stdout.on('data', b => out.push(b))
    kind.stderr.on('data', b => err.push(b))
    kind.on('error', e => fertig({ code: -1, out: '', err: e.message }))
    kind.on('close', (code, signal) => fertig({ code: code ?? -1, out: Buffer.concat(out).toString(), err: signal ? `Abgebrochen (${signal}), Zeitgrenze prüfen.` : Buffer.concat(err).toString().trim() }))
  })
}
async function fallRechnen(f, programme, ordner, grenze) {
  const laeufe = await Promise.all(Object.entries(programme).map(async ([name, programm]) => {
    const daten = path.join(ordner, `${f.id}.${name}.json`)
    const args = f.args ?? [...(f.plan ? [f.plan] : []), '--rechnen', f.datei, '--rechendaten', daten]
    const r = await starten(programm, args, path.join(ordner, 'heim'), grenze)
    if (r.code === 0 && f.ausgabe === 'stdout') fs.writeFileSync(daten, r.out)
    return { ...r, text: r.code === 0 && fs.existsSync(daten) ? lesen(daten) : null }
  }))
  return bewerten(f, laeufe)
}
/** Gleich ist ein Fall nur, wenn beide Programme rechnen, das Fach im Ergebnis
 *  steht und jeder Wert übereinstimmt. Zwei gleiche Absagen genügen nicht.
 *  Eine erwartete Ablehnung zählt für sich. STRUCT muss dabei rechnen und das
 *  Tragwerk genau die eingetragene Meldung nennen. */
function bewerten(f, [s, t], katalog = KATALOG) {
  const e = { id: f.id, bereich: f.bereich, land: f.land, text: f.text, zahlen: 0, sperren: [], ausnahmen: [], meldungen: [], gleich: false, erwartet: false }
  if (f.abgelehnt) {
    e.gleich = s.text === null && t.text === null && s.code === 1 && t.code === 1 && s.err !== '' && s.err === t.err
    e.meldungen = e.gleich ? [`Beide lehnen ab · ${s.err}`] : [`STRUCT ${s.code} · ${s.err}`, `Tragwerk ${t.code} · ${t.err}`]
    return e
  }
  const ablehnung = katalog.ablehnungen.find(x => x.fall === f.id)
  if (ablehnung && s.text !== null && t.text === null && t.code === 1 && t.err === ablehnung.meldung) {
    e.erwartet = true
    e.ausnahmen = [`Ablehnung erwartet · ${t.err} · ${ablehnung.grund} (${ablehnung.quelle})`]
    return e
  }
  if (ablehnung) e.meldungen.push(`Das Tragwerk soll hier ablehnen: ${ablehnung.meldung}`)
  for (const [name, r] of [['STRUCT', s], ['Tragwerk', t]]) if (r.text === null) e.meldungen.push(`${name} rechnet nicht (${r.code}) · ${r.err || 'keine Ausgabe'}`)
  if (s.text === null || t.text === null) return e
  let a, b
  try { a = JSON.parse(s.text); b = JSON.parse(t.text) } catch (x) { e.meldungen.push(`Ausgabe ist kein JSON · ${x.message}`); return e }
  const erlaubt = katalog.ausnahmen.filter(x => x.fall === f.id), neu = f.ausgabe === 'datei' ? katalog.neueFelder : []
  const v = vergleichen(a, b, erlaubt, neu)
  Object.assign(e, { zahlen: v.zahlen, werte: v.werte, abweichungen: v.fehler, sperren: sperren(a), bytegleich: s.text === t.text })
  e.ausnahmen = [...erlaubt.map(x => `${x.pfad} · ${x.grund}`), ...neu.filter(x => v.neu.has(x.pfad)).map(x => `${x.pfad} · „${v.neu.get(x.pfad)}“ · ${x.grund} (${x.quelle})`)]
  e.meldungen.push(...v.beispiele)
  if (v.fehler > v.beispiele.length) e.meldungen.push(`… insgesamt ${v.fehler} Abweichungen`)
  if (v.groesste) e.meldungen.push(`Größte relative Abweichung ${v.groesste.toExponential(2)} bei ${v.ort}`)
  if (v.genutzt.size < erlaubt.length) e.meldungen.push('Eine zugelassene Ausnahme kommt nicht mehr vor. Eintrag entfernen.')
  for (const x of neu) if (!v.neu.has(x.pfad)) e.meldungen.push(`${x.pfad} ist als neues Textfeld eingetragen, kommt so aber nicht vor. Eintrag prüfen.`)
  if (v.zahlen === 0) e.meldungen.push('Die Ausgabe enthält keine Zahlen.')
  if (f.nachweis && (a[f.nachweis] === undefined || a[f.nachweis] === null)) e.meldungen.push(`${f.nachweis} fehlt. Der Fall prüft sein Fach nicht.`)
  if (f.lastfaelle && a.cases?.length !== f.lastfaelle) e.meldungen.push(`${f.lastfaelle} Lastfälle erwartet, ${a.cases?.length} gerechnet.`)
  e.gleich = e.meldungen.length === 0
  return e
}
const urteil = e => e.gleich ? 'gleich' : e.erwartet ? 'abgelehnt wie erwartet' : 'FEHLER'
/** Gleiche, erwartet abgelehnte und fehlerhafte Fälle getrennt gezählt. */
function bilanz(liste) {
  const n = f => liste.filter(f).length
  return `${n(e => e.gleich)} von ${liste.length} Fällen gleich, davon ${n(e => e.gleich && e.ausnahmen.length)} mit zugelassenem Unterschied. ${n(e => e.erwartet)} abgelehnt wie erwartet, ${n(e => !e.gleich && !e.erwartet)} Fehler. ${liste.reduce((z, e) => z + e.zahlen, 0)} Zahlen verglichen, ${n(e => e.sperren.length)} Fälle mit Sperren.`
}
function tabelle(liste, programme) {
  const zeilen = liste.map(e => `| ${e.id} | ${e.bereich} | ${urteil(e)} | ${e.zahlen} | ${e.abweichungen ?? '–'} | ${e.sperren.length} |`)
  const hinweise = liste.filter(e => e.meldungen.length || e.sperren.length || e.ausnahmen.length).flatMap(e =>
    [`### ${e.id}`, '', ...e.meldungen.map(m => `- ${m}`), ...e.ausnahmen.map(m => `- Zugelassen: ${m}`), ...e.sperren.slice(0, 10).map(m => `- Sperre: ${m}`), ...(e.sperren.length > 10 ? [`- … insgesamt ${e.sperren.length} Sperren`] : []), ''])
  return ['# STR-14 · Vergleichslauf', '', ...Object.entries(programme).map(([n, p]) => `- ${n}: SHA-256 \`${sha(fs.readFileSync(p))}\``), '',
    bilanz(liste), '',
    '| Fall | Bereich | Ergebnis | Zahlen | Abweichungen | Sperren |', '| --- | --- | --- | ---: | ---: | ---: |', ...zeilen, '', ...hinweise].join('\n')
}

// -------------------------------------------------------------- Selbsttest
function selbsttest(ordner) {
  const a = { n: [1, 2.5, -0.1], t: 'x', o: { leer: null } }, kopie = () => structuredClone(a)
  assert.deepEqual([vergleichen(a, kopie()).fehler, vergleichen(a, kopie()).zahlen], [0, 3])
  const andere = [b => { b.n[1] = 2.5000000000000004 }, b => { b.n.push(1) }, b => { delete b.t }, b => { b.neu = 1 }, b => { b.o.leer = 0 }, b => { b.o = [] }, b => { b.n[0] = '1' }]
  for (const f of andere) { const b = kopie(); f(b); assert(vergleichen(a, b).fehler > 0, f.toString()) }
  assert.equal(vergleichen({ x: 0 }, { x: -0 }).fehler, 1)
  const regel = [{ pfad: '/t', struct: 'x', tragwerk: 'y' }], b = { ...kopie(), t: 'y' }
  assert.equal(vergleichen(a, b, regel).fehler, 0)
  assert.equal(vergleichen(a, { ...b, t: 'z' }, regel).fehler, 1)
  assert.deepEqual(sperren({ a: [{ block: 'Grund' }, { block: null, blocked: 3 }], input: { block: 'Text' } }), ['/a/0/block · Grund'])
  const lauf = (d, code = 0, err = '') => ({ code, err, text: d && JSON.stringify(d) })
  const f = { id: 'Probe', nachweis: 'n' }
  // Neues Textfeld: nur am genannten Ort, nur als Text, nur wenn STRUCT es nicht kennt.
  const feld = [{ pfad: '/neu', grund: 'Grund', quelle: 'Quelle' }], mit = (neu, mehr = {}) => ({ ...kopie(), neu, ...mehr })
  assert.equal(vergleichen(a, mit('Text'), [], feld).fehler, 0)
  assert.equal(vergleichen(a, mit('Text')).fehler, 1)
  for (const w of [12, null, true, ['Text'], { t: 'Text' }]) assert.equal(vergleichen(a, mit(w), [], feld).fehler, 1, JSON.stringify(w))
  assert.equal(vergleichen(a, mit('Text', { anders: 'Text' }), [], feld).fehler, 1)
  assert.equal(vergleichen(a, { ...kopie(), o: { leer: null, neu: 'Text' } }, [], feld).fehler, 1)
  assert.equal(vergleichen(mit('Text'), a, [], feld).fehler, 1)
  assert.equal(vergleichen(mit('Text'), mit('Anders'), [], feld).fehler, 1)
  assert.equal(vergleichen(a, mit('Text', { n: [1, 2.5000000000000004, -0.1] }), [], feld).fehler, 1)
  const kat = { ausnahmen: [], neueFelder: feld, ablehnungen: [{ fall: 'Ab', meldung: 'Nein', grund: 'Grund', quelle: 'Quelle' }] }
  const d = { ...f, ausgabe: 'datei' }
  assert(bewerten(d, [lauf(a), lauf(mit('Text'))], kat).gleich)
  assert(!bewerten(d, [lauf(a), lauf(a)], kat).gleich, 'Ein Eintrag, der nicht vorkommt, fällt auf.')
  assert(!bewerten(f, [lauf(a), lauf(mit('Text'))], kat).gleich, 'P27 kennt keine neuen Felder.')
  // Erwartete Ablehnung: nie gleich, nur mit genau dieser Meldung und nur im Tragwerk.
  const ab = (x, y) => { const e = bewerten({ ...d, id: 'Ab' }, [x, y], kat); assert(!e.gleich); return e.erwartet }
  assert(ab(lauf(a), lauf(null, 1, 'Nein')))
  assert(!ab(lauf(a), lauf(null, 1, 'Anders')))
  assert(!ab(lauf(a), lauf(null, 2, 'Nein')))
  assert(!ab(lauf(null, 1, 'Nein'), lauf(null, 1, 'Nein')))
  assert(!ab(lauf(a), lauf(mit('Text'))))
  assert(!bewerten(d, [lauf(a), lauf(null, 1, 'Nein')], kat).erwartet)
  for (const k of ['pfad', 'grund', 'quelle']) assert.throws(() => katalogPruefen({ ...kat, neueFelder: [{ ...feld[0], [k]: ' ' }] }))
  assert(bewerten(f, [lauf(a), lauf(a)]).gleich)
  assert(!bewerten({ ...f, nachweis: 'fehlt' }, [lauf(a), lauf(a)]).gleich)
  assert(!bewerten(f, [lauf(null, 1, 'Nein'), lauf(null, 1, 'Nein')]).gleich)
  assert(!bewerten({ ...f, abgelehnt: true }, [lauf(a), lauf(a)]).gleich)
  assert(!bewerten({ ...f, abgelehnt: true }, [lauf(null, 1, 'Nein'), lauf(null, 1, 'Anders')]).gleich)
  assert(bewerten({ ...f, abgelehnt: true }, [lauf(null, 1, 'Nein'), lauf(null, 1, 'Nein')]).gleich)
  const faelle = faelleAnlegen(ordner, [])
  for (const x of [...KATALOG.ausnahmen, ...KATALOG.ablehnungen]) assert(faelle.some(y => y.id === x.fall), `Unbekannter Fall ${x.fall}`)
  for (const x of faelle.filter(x => x.datei)) {
    const d = JSON.parse(lesen(x.datei)), q = d.quelle
    assert.equal(d.format, 'kionov.fach/1')
    assert(d.entwurf.system.bestaetigt.startsWith('sha256:') && d.entwurf.system.pruefer, x.id)
    if (x.plan) continue
    assert(q.projekt_id.startsWith('struct-local-') && !q.beispiel, x.id)
    assert.equal(q.digest, 'sha256:' + sha(JSON.stringify(q.projekt_id)), x.id)
  }
  const dateien = fs.readdirSync(path.join(__dirname, 'Faelle')).sort()
  assert.deepEqual(dateien, KATALOG.entwuerfe.map(x => x.entwurf).sort(), 'Ordner und Verzeichnis der Fälle weichen ab.')
  console.log(`Selbsttest bestanden · ${faelle.length} Fälle angelegt. Gerechnet wurde nichts.`)
}

async function haupt() {
  const o = { faelle: [], zeitgrenze: '900' }, args = process.argv.slice(2)
  while (args.length) {
    const k = args.shift()
    if (k === '--help' || k === '-h') return console.log(HILFE)
    if (k === '--selbsttest') { o.selbsttest = true; continue }
    if (!['--struct', '--tragwerk', '--fall', '--faelle', '--ausgabe', '--zeitgrenze'].includes(k) || !args.length) throw new Error(`Unbekannte oder unvollständige Angabe: ${k}\n\n${HILFE}`)
    if (k === '--faelle') o.faelle.push(args.shift()); else o[k.slice(2)] = args.shift()
  }
  const grenze = Number(o.zeitgrenze)
  if (!(grenze > 0)) throw new Error('Die Zeitgrenze ist eine positive Zahl in Sekunden.')
  const temp = !o.ausgabe
  if (!temp && fs.existsSync(o.ausgabe)) throw new Error('Für die Ausgabe einen neuen Ordner wählen.')
  if (!o.selbsttest && !(o.struct && o.tragwerk)) throw new Error(HILFE)
  const programme = o.selbsttest ? {} : { STRUCT: path.resolve(o.struct), Tragwerk: path.resolve(o.tragwerk) }
  for (const p of Object.values(programme)) if (!fs.existsSync(p)) throw new Error(`Programm fehlt: ${p}`)
  const ordner = temp ? fs.mkdtempSync(path.join(os.tmpdir(), 'str-14-')) : path.resolve(o.ausgabe)
  fs.mkdirSync(path.join(ordner, 'heim'), { recursive: true })
  try {
    if (o.selbsttest) return selbsttest(ordner)
    const wahl = o.fall?.split(',').map(s => s.trim()).filter(Boolean)
    const faelle = faelleAnlegen(ordner, o.faelle).filter(f => !wahl || wahl.some(w => f.id.startsWith(w)))
    if (!faelle.length) throw new Error('Kein Fall passt zur Auswahl.')
    const pruefwerte = Object.values(programme).map(p => sha(fs.readFileSync(p)))
    if (pruefwerte[0] === pruefwerte[1]) console.log('Hinweis: Beide Angaben sind dasselbe Programm. Das prüft nur die Wiederholbarkeit.')
    const liste = []
    for (const f of faelle) {
      const start = Date.now(), e = await fallRechnen(f, programme, ordner, grenze)
      liste.push(e)
      console.log(`${urteil(e)} · ${e.id} · ${e.zahlen} Zahlen${e.sperren.length ? ` · ${e.sperren.length} Sperren` : ''} · ${((Date.now() - start) / 1000).toFixed(1)} s`)
      e.meldungen.forEach(m => console.log(`    ${m}`))
      e.ausnahmen.forEach(m => console.log(`    Zugelassen: ${m}`))
    }
    const fehler = liste.filter(e => !e.gleich && !e.erwartet).length
    if (!temp) {
      fs.writeFileSync(path.join(ordner, 'Ergebnis.md'), tabelle(liste, programme))
      fs.writeFileSync(path.join(ordner, 'Ergebnis.json'), JSON.stringify(liste, null, 1))
    }
    console.log(bilanz(liste) + (wahl ? ' Auswahl, kein vollständiger Lauf.' : ''))
    if (fehler) process.exitCode = 1
  } finally {
    if (temp) fs.rmSync(ordner, { recursive: true, force: true })
  }
}
haupt().catch(e => { console.error(e.message); process.exitCode = 2 })
