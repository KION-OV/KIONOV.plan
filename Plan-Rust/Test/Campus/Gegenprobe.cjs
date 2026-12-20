// Unabhängige Kontrolle der projektierten Büroflügel ohne Zugriff auf den Rust-Geometriekern.
const fs=require("node:fs"), path=require("node:path"), assert=require("node:assert/strict")
const crypto=require("node:crypto")
const read=p=>JSON.parse(fs.readFileSync(p,"utf8"))
const near=(x,y)=>assert.ok(Number.isFinite(x)&&Math.abs(x-y)<1e-5, x+" ungleich "+y)
const hash=v=>crypto.createHash('sha256').update(JSON.stringify(v)).digest('hex')
const all=[]
for (const [name,n,k,z] of [["klein",12,2,2],["mittel",30,6,4],["gross",40,12,8],["xxl",80,12,8]]){
    const file="Bueropark-"+name+".json"
    const model=read(path.join(__dirname,file)), proof=read(path.join(__dirname,name+".json"))
    const b=model.cad_ng, h=b.house
    assert.equal(h.active,0)
    assert.equal(h.levels.length,z)
    const keys=new Set(), targets=new Set()
    const counts={}
    for (const [level,story] of h.levels.entries()) {
        const items=level===h.active?model.items:story.plan.items
        const local=new Map(items.map(item=>[item.id,item]))
        for(const v of items){
            assert.ok(!keys.has(v.id)&&v.id>0)
            keys.add(v.id)
            counts[v.kind]=(counts[v.kind]||0)+1
            if (v.kind==="air"||v.kind==="light")targets.add(v.id)
            if(v.kind==="door"||v.kind==="window"){
                const wall=local.get(v.host)
                assert.equal(wall.kind,"wall")
                assert.equal(v.a.y,wall.a.y)
                assert.equal(v.b.y,wall.b.y)
                assert.ok(wall.a.x<v.a.x&&v.a.x<v.b.x&&v.b.x<wall.b.x)
                assert.ok(v.sill>=0&&v.height+v.sill<=wall.height)
                assert.equal(v.thick,wall.thick)
            }
        }
        // Randbüros, Mittelbüros und Flure einzeln aus den Innenmaßen aufsummieren.
        const area=k*(4*4.245*5.73+2*(n-2)*4.35*5.73+(4.5*n-0.36)*2.32)
        near(proof.geschosse_geprueft[level].flaeche_m2,area)
        assert.equal(proof.geschosse_geprueft[level].raeume,k*(2*n+1))
    }
    const cells=2*z*k*n
    assert.deepEqual(counts,{wall:3*cells+4*k*z,window:cells,door:cells,light:cells,air:cells})
    assert.equal(keys.size,proof.objekte)
    for(const node of b.tech.nodes)assert.ok(targets.delete(node.id))
    assert.equal(targets.size,0)
    assert.equal(new Set(model.identities.map(v=>v.token)).size,model.identities.length)
    // Beim Neuanlegen bekommt jede Probe eine eigene Projektkennung.
    delete b.meta.uid
    const reference=path.join(__dirname,"../../target/vorher-091/Test/Campus",file)
    let match=null
    if(fs.existsSync(reference)){
        const old=read(reference)
        delete old.cad_ng.meta.uid
        match=hash(model)===hash(old)
        assert.ok(match,"Änderung im Modell "+name)
    }
    all.push({name,anzahl:keys.size,klassen:counts,raeume:z*k*(2*n+1),vergleich_091:match,sha256_ohne_projektkennung:hash(model)})
}
console.log(JSON.stringify(all,null,2))
