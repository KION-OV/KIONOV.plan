// Aus den lokal geschriebenen Einzelwerten einen Vergleich ohne Rundung der Quelldaten bilden.
const fs=require('node:fs'),path=require('node:path')
const read=file=>fs.readFileSync(path.join(__dirname,file),'utf8').replace(/^\uFEFF/,'').trim()
const data=f=>JSON.parse(read(f+'.json'))
const fmt=(n,d=0)=>n.toLocaleString('de-DE',{minimumFractionDigits:d,maximumFractionDigits:d})
const rows=['klein','mittel','gross','xxl']
const now=rows.map(data),old=rows.map(n=>data('Referenz-091/'+n))
const extra=data('Unter-Last/xxl')
const metric=(r,name)=>r.messungen.find(m=>m.vorgang===name)
const line=(...xs)=>a.push('| '+xs.join(' | ')+' |')
const a=['# CAD NG 0.9.2 · Messwerte des Büroparks', '', 'Die Angaben zur Fläche beziehen sich auf die Innenkante aller Büros und Flure. Der Speicherwert ist der höchste während des Laufs beobachtete Arbeitssatz des CAD-Prozesses. Für die Modellmessung startet kein KI-Dienst.', '']
line('Projekt','Objekte gesamt','aktive Ebene','Geschosse','Räume gesamt','m² pro Ebene','JSON in MB','Spitze in MiB')
line('---','---:','---:','---:','---:','---:','---:','---:')
for(const r of now){
    if (!r.vollstaendig || r.messungen.length!==7)throw Error(r.name)
    line('[Modell '+r.name+'](Bueropark-'+r.name+'.json)',fmt(r.objekte),fmt(r.aktiv),r.geschosse,fmt(r.raeume_ist_aktiv*r.geschosse),fmt(r.innenflaeche_m2,4),fmt(r.bytes/1e6,2),fmt(Number(read(r.name+'-peak.txt')),1))
}
a.push('','## Bedienung in Millisekunden','','Die Tabellenfelder zeigen Median und 95. Perzentil in dieser Reihenfolge. Die erste Ausführung dient zum Aufwärmen. Es folgen die angegebenen Messungen. Bei fünf Durchläufen ist das 95. Perzentil der höchste Einzelwert.','')
line('Vorgang','Läufe',...rows.map(n=>'['+n+']('+n+'.json)'))
line('---','---:','---:','---:','---:','---:')
for(const m of now[3].messungen){
    line(m.vorgang,m.laeufe,...now.map(r=>{
        const v=metric(r,m.vorgang)
        return fmt(v.median_ms,2)+' / '+fmt(v.p95_ms,2)
    }))
}
a.push('','## Gleiche Modelle vor und nach den Änderungen','','Der alte Stand mit nachgerüsteter Messroutine konnte nur im kleinsten Modell Räume feststellen. Die beiden Zeitspalten beziehen sich auf die unveränderten Schritte im aktiven Grundriss, jeweils Median in ms.','')
line('Modell','Räume je Ebene 0.9.1 → 0.9.2','Ausschnitt 0.9.1 → 0.9.2','Verschieben mit Rücknahme 0.9.1 → 0.9.2','Datei in MB 0.9.1 → 0.9.2')
line('---','---:','---:','---:','---:')
for(let i=0;i<rows.length;i++){
    const x=old[i],y=now[i],delta=k=>fmt(metric(x,k).median_ms,2)+' → '+fmt(metric(y,k).median_ms,2)
    line('['+y.name+'](Referenz-091/'+y.name+'.json)',fmt(x.raeume_ist_aktiv)+' → '+fmt(y.raeume_ist_aktiv),delta('Planausschnitt'),delta('Fenster verschieben und zurücknehmen'),fmt(x.bytes/1e6,2)+' → '+fmt(y.bytes/1e6,2))
}
a.push('','## Einfluss weiterer Prozesse','','Ein zusätzlicher [XXL-Lauf mit gleichzeitigem Rust-Build](Unter-Last/xxl.json) dokumentiert die Schwankung. Die übrige Systemlast wurde nicht kontrolliert.','')
line('Vorgang','Median ohne eigenen Build in ms','Median während Build in ms')
line('---','---:','---:')
for(const m of now[3].messungen)line(m.vorgang,fmt(m.median_ms,2),fmt(metric(extra,m.vorgang).median_ms,2))
a.push('','[Prüfumfang und Grenzen](Pruefbericht.md) · [Datenvergleich](Gegenprobe.json)')
fs.writeFileSync(path.join(__dirname,'Messwerte.md'),a.join('\n')+'\n')
console.log(a.slice(10,21).join('\n'))
