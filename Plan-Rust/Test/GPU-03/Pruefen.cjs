// Maschinenlesbare Prüfwerte, ohne externen Prozess oder npm-Pakete.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const files=process.argv.slice(2)
const sets=files.length?files:['Referenz','Komplex','Probelauf']
const result=[]
function quantile(a,f){
  const copy=a.slice().sort((x,y)=>x-y)
  return copy[Math.max(0,Math.ceil(copy.length*f)-1)]
}
function round(x){return Math.round(x*100)/100}
function parse(folder) {
  assert.ok(['Referenz','Komplex','Probelauf','Dauer','Vergleich'].includes(folder))
  const dir=path.join(__dirname,folder)
  const data=JSON.parse(fs.readFileSync(path.join(dir,'Messung.json'),'utf8'))
  assert.equal(data.stand,'abgeschlossen',data.fehler||folder)
  assert.equal(data.adapter.software,false)
  const runs=data.durchlaeufe
  const endurance=folder==='Dauer'||folder==='Probelauf'
  assert.equal(runs.length,folder==='Dauer'?120:['Referenz','Vergleich'].includes(folder)?8:2)
  let work=0
  const groups=new Map()
  for (const [i,r] of runs.entries()){
    if(endurance){
      assert.ok(r.raumlaeufe>work)
      work=r.raumlaeufe
      assert.equal(r.lauf,i+1)
      if(folder==='Dauer')assert.ok(r.kamera.dauer_s>=60)
    }
    assert.equal(r.objekte,folder==='Komplex'?500000:r.modell==='Büropark XXL'?107904:70)
    assert.equal(r.uploads_im_orbit,0)
    for(const frame of [r.Ruhe,r.Bewegung]){
      assert.ok(frame.kontrastpunkte>100)
      if(folder!=='Vergleich')assert.deepEqual(frame.bild_px,[1920,1200])
      if(!frame.datei){assert.ok(folder==='Dauer'&&i>=2&&i<118);continue}
      assert.equal(path.basename(frame.datei),frame.datei)
      const png=fs.readFileSync(path.join(dir,frame.datei))
      assert.equal(png.readUInt32BE(0),0x89504e47)
      assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20)],frame.bild_px)
    }
    assert.notEqual(r.Ruhe.crc32,r.Bewegung.crc32)
    const m=r.kamera,gpu=r.pfad==='WGPU'
    assert.ok(m.bilder>1)
    assert.equal(r.gpu_callbacks,gpu?m.bilder:0)
    assert.equal(r.cpu_vorschauen,gpu?0:m.bilder)
    if(!endurance){
      assert.equal(m.abstaende_ms.length,m.bilder-1)
      assert.equal(m.kamera_p95_ms,quantile(m.abstaende_ms,.95))
    }
    if(gpu && r.objekte>=100000) {
      const shown=r.letztes_bild
      assert.ok(shown.instanzen_nach_sichttest>0 && shown.instanzen_nach_sichttest<shown.instanzen_vor_sichttest)
      if(i===0&&folder!=='Vergleich'){
        assert.ok(r.erstansicht_ms>0 && r.erstansicht_ms<=r.ansicht_bereit_ms)
      }
    }
    if(!groups.has(r.fall))groups.set(r.fall,[])
    groups.get(r.fall).push(r)
  }
  for(const [name,rows] of groups){
    const total=rows.reduce((s,x)=>s+x.kamera.dauer_s,0)
    const frames=rows.reduce((s,x)=>s+x.kamera.bilder,0)
    const first=rows[0]
    const values=rows.map(r=>r.kamera.kamera_p95_ms)
    const samples=rows.flatMap(r=>r.kamera.abstaende_ms||[])
    const interval=samples.length?quantile(samples,.5):null
    result.push({lauf:folder,ansicht:name,anzahl:rows.length,objekte:first.objekte,
      dauer_s:round(total),bilder:frames,mittel_bilder_s:round(frames/total),
      median_bilder_s:interval?round(1000/interval):null,
      p95_max_ms:round(Math.max(...values)),p95_median_ms:round(quantile(values,.5)),
      abschnitte_bis_20_ms:values.filter(v=>v<=20).length,
      erste_ansicht_ms:round(first.erstansicht_ms),alle_details_ms:round(first.ansicht_bereit_ms),
      aufbau:first.erstansicht,geometrie_uploads:rows.reduce((s,r)=>s+r.uploads_im_orbit,0),
      raumberechnungen:endurance?work:null,auflösung:first.Ruhe.bild_px,adapter:data.adapter.name})
  }
}
sets.forEach(parse)
const dest=sets.length===1?sets[0]+'-Auswertung.json':'Auswertung.json'
fs.writeFileSync(path.join(__dirname,dest),JSON.stringify(result,null,2)+'\n')
console.table(result.map(r=>[r.lauf,r.ansicht,r.anzahl,r.mittel_bilder_s,r.p95_max_ms,r.erste_ansicht_ms,r.alle_details_ms]))
