// Die Laufzeit gehört zur Kamera. Die Rechnerstichproben werden getrennt
// angegeben, weil ein Zeitstempel keinem Einzelbild exakt zugeordnet ist.
const fs=require('node:fs'),path=require('node:path')
const dir=path.join(__dirname,'Dauer')
const data=JSON.parse(fs.readFileSync(path.join(dir,'Messung.json'),'utf8'))
const csv=fs.readFileSync(path.join(dir,'Rechner.csv'),'utf8').trim().split(/\r?\n/).slice(1)
const sys=csv.map(l=>l.split(';').map(Number)).filter(a=>a.length===8 && a.slice(1).every(Number.isFinite))
const tests=data.durchlaeufe
const q=(xs,f)=>xs.slice().sort((x,y)=>x-y)[Math.ceil(xs.length*f)-1]
const digits=x=>Math.round(x*100)/100
const stats=values=>({min:digits(q(values,0.00001)),median:digits(q(values,.5)),p95:digits(q(values,.95)),max:digits(q(values,1))})
function visits(rows){
  const seconds=rows.reduce((n,r)=>n+r.kamera.dauer_s,0)
  const total=rows.reduce((n,r)=>n+r.kamera.bilder,0)
  return {
    durchlaeufe:rows.length,sekunden:digits(seconds),bilder:total,bilder_pro_sekunde:digits(total/seconds),
    p95_im_ziel:rows.filter(r=>r.kamera.kamera_p95_ms<=20).length,
    p95_ms_pro_minute:stats(rows.map(r=>r.kamera.kamera_p95_ms)),
    bildrate_pro_minute:stats(rows.map(r=>r.kamera.bilder_pro_s)),
    gpu_aufrufe:rows.reduce((n,r)=>n+r.gpu_callbacks,0),
    ui_pro_minute_p95:stats(rows.map(r=>r.ui_p95_ms)),
    langsamste_minute:rows.reduce((a,r)=>r.kamera.kamera_p95_ms>a.kamera.kamera_p95_ms?r:a).lauf,
    geometrieuploads:rows.reduce((n,r)=>n+r.uploads_im_orbit,0)
  }
}
if(!tests.length||!sys.length)throw Error('Noch keine Messwerte')
const result={fassung:data.version,geraet:data.adapter.name,status:data.stand,gesamt:visits(tests),
  bewegungen:Object.fromEntries([...new Set(tests.map(r=>r.fall))].map(k=>[k,visits(tests.filter(r=>r.fall===k))])),
  raumberechnungen:tests.at(-1).raumlaeufe,
  rechner:{
    beginn_ab_start_s:sys[0][1],letzte_probe_s:sys.at(-1)[1],stichproben:sys.length,
    cpu_gesamt_prozent:stats(sys.map(r=>r[4])),cpu_ab_95_prozent:sys.filter(r=>r[4]>=95).length,
    frei_mib:stats(sys.map(r=>r[2])),verfuegbare_zusage_mib:stats(sys.map(r=>r[3])),
    cad_speicher_mib:stats(sys.map(r=>r[5])),cad_zusage_mib:stats(sys.map(r=>r[6]))
  },
  hinweise:['Reine Kamerafahrt, ohne Zeiten für Prüfbilder, Start und Wechsel.',
    'P95 ist je Minute aus den Zeitabständen im Renderpass berechnet. Die Verteilung der Minutenwerte ist kein globales P95.',
    'Die Rechnerwerte sind separat protokollierte Stichproben. Sie belegen keine Ursache eines bestimmten langsamen Bildes.',
    'Die Anzahl der Raumberechnungen ist der kumulierte Stand des Hintergrundprozesses.']}
console.log(JSON.stringify({stand:result.status,...result.gesamt,rechner:result.rechner}))
if(data.stand==='abgeschlossen'&&tests.length===120){
  fs.writeFileSync(path.join(__dirname,'Dauer-Last.json'),JSON.stringify(result,null,2)+'\n')
}
