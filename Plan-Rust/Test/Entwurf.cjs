// Externe Nachkontrolle der beiden synthetischen Testausgaben. Die Ausdrücke
// gelten nur für den Zeilenaufbau dieser beiden Dateien, kein allgemeiner IFC-Leser.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const read=file=>fs.readFileSync(path.resolve(__dirname,file),'utf8')
const prior=JSON.parse(read('../Archiv/0.7/Test/Werkstatt.json'))
const plan=JSON.parse(read('Entwurf-Stand.json'))
assert.equal(plan.format_version,1)
assert.equal(plan.cad_ng.meta.uid,prior.cad_ng.meta.uid)
assert.equal(plan.items.length,prior.items.length+5)
assert.deepEqual(plan.cad_ng.house,prior.cad_ng.house)
assert.deepEqual(plan.cad_ng.tech,prior.cad_ng.tech)
assert.equal(plan.identities.length,new Set(plan.identities.map(i=>i.token)).size)
const current=id=>plan.items.find(i=>i.id===id)
for(const src of prior.items)assert.deepEqual(current(src.id),src)
const copies=new Map([[1,73],[2,74],[4,75],[20,76],[24,77]])
for(const [id,newId] of copies){
  const src=current(id),dst=current(newId)
  assert.equal(dst.kind,src.kind)
  assert.equal(dst.host,copies.get(src.host)||0)
  for(const field of ['a','b']){
    assert.equal(dst[field].x,src[field].x)
    assert(Math.abs(dst[field].y-src[field].y+9)<1e-8)
  }
  for(const field of ['height','thick','sill'])assert.equal(dst[field],src[field])
}
function index(file){
  const lines=read(file).split(/\r?\n/),ids=new Map(),steps=new Map(),openings=new Map(),inserts=new Map()
  for (const line of lines){
    const entity=line.match(/^#(\d+)=(IFC[A-Z]+)\('([0-3][\w$]{21})',/)
    if(!entity)continue
    const [,step,type,guid]=entity
    assert(!ids.has(guid),guid)
    ids.set(guid,type)
    if(['IFCWALL','IFCWINDOW'].includes(type)){
      const tag=line.match(/,#\d+,#\d+,'(\d+)',/)
      assert(tag,line)
      steps.set(Number(tag[1]),step)
    }
    const link=line.match(/,#(\d+),#(\d+)\);$/)
    if(type==='IFCRELVOIDSELEMENT')openings.set(link[2],link[1])
    if(type==='IFCRELFILLSELEMENT')inserts.set(link[2],link[1])
  }
  return {ids,steps,wall:id=>openings.get(inserts.get(steps.get(id)))}
}
const old=index('../Archiv/0.7/Test/Werkstatt.ifc'),out=index('Entwurf-Stand.ifc')
assert(old.ids.size>100)
for(const [id,type] of old.ids)assert.equal(out.ids.get(id),type,id)
for(const f of [20,24,76,77]){
  assert(out.steps.has(f)&&out.steps.has(current(f).host))
  assert.equal(out.wall(f),out.steps.get(current(f).host))
}
console.log('JSON und IFC stimmen überein. F-76 in Wand 74, F-77 in Wand 75. '+old.ids.size+' bestehende IFC-Kennungen samt Beziehungen erhalten. '+(out.ids.size-old.ids.size)+' neue Kennungen. '+plan.identities.length+' eindeutige Projektschlüssel.')
