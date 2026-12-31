// Das Markdown ist die einzige redaktionelle Quelle. Die HTML-Datei läuft offline.
const fs=require('node:fs'),path=require('node:path')
const root=path.resolve(__dirname,'..'),read=file=>fs.readFileSync(path.join(root,file),'utf8')
const source=read('Roadmap.md').replace(/\r/g,'')
const stages=[],tasks=[],index=new Map()
for(const line of source.split('\n')){
  const h=line.match(/^### ([\d.]+) · (.+)$/)
  if(h){stages.push({key:h[1],label:h[2],goal:''});continue}
  const stage=stages.at(-1)
  if(!stage)continue
  if(line.startsWith('## '))break
  if(!line.startsWith('|')){if(!stage.goal && line.trim())stage.goal=line;continue}
  const row=line.split('|').slice(1,-1).map(s=>s.trim())
  if(['ID','---'].includes(row[0]))continue
  const [id,title,status,priority,size,need,body,test]=row
  if(row.length!==8||!row.every(Boolean)||!/^([A-Z]+)-\d+$/.test(id)||index.has(id)||!['Erledigt','Geplant','Aktiv','In Prüfung','Blockiert'].includes(status)||!/^P[012]$/.test(priority)||!['S','M','L'].includes(size)) throw Error('Paket prüfen '+line)
  const deps=need==='–'?[]:need.split(',').map(d=>d.trim())
  const task={id,title,status,priority,size,deps,body,test,step:stage.key,area:id.split('-')[0]}
  tasks.push(task); index.set(id,task)
}
const seen=new Set()
function check(id,prev=[]){
  if(prev.includes(id))throw Error('Zirkuläre Abhängigkeit '+prev.concat(id).join(' → '))
  if(seen.has(id))return
  const t=index.get(id)
  if(!t)throw Error('Unbekannte Aufgabe '+id)
  for(const d of t.deps){
    check(d,prev.concat(id))
    if(t.status==='Erledigt'&&index.get(d).status!=='Erledigt')throw Error('Offene Voraussetzung bei '+id)
  }
  seen.add(id)
}
for (const {id} of tasks)check(id)
if(tasks.filter(t=>t.status==='Aktiv').length>3)throw Error('Höchstens drei Arbeitspakete gleichzeitig aktiv')
for(const t of tasks){
 if(t.deps.includes(t.id)||t.deps.length!==new Set(t.deps).size)throw Error('Voraussetzungen prüfen '+t.id)
}
if(!tasks.length||stages.some(s=>!s.goal||!tasks.some(t=>t.step===s.key)))throw Error('Unvollständige Stufe')
const date=source.match(/^Stand (\d{1,2}\. [A-Za-zÄÖÜäöüß]+ \d{4}) ·/m)
if(!date)throw Error('Stand in Roadmap.md prüfen')
const version=read('Cargo.toml').match(/^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:[-+][\w.+-]+)?)"/m)?.[1]
if(!version||!source.includes('Entwicklungsstand '+version+' ·'))throw Error('Version in Roadmap.md und Cargo.toml abgleichen')
const html=read('Roadmap/Vorlage.html').replace('<!-- STAND -->',date[1]).replace('<!-- VERSION -->',version).replace('/*DATEN*/',()=>JSON.stringify({stages,tasks}).replace(/</g,'\\u003c'))
fs.writeFileSync(path.join(root,'Roadmap.html'),html)
console.log(stages.length+' Stufen, '+tasks.length+' Pakete, '+tasks.filter(t=>t.status==='Erledigt').length+' erledigt. Alle Abhängigkeiten geprüft.')
