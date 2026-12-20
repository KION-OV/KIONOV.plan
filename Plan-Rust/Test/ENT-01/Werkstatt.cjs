// Prüft eine lokal erzeugte Mappe. PDF und Bildschirmprobe liegen neben der Mappe.
const { chromium } = require('playwright')
const fs = require('node:fs'), path = require('node:path')
const { pathToFileURL } = require('node:url')
const assert = require('node:assert/strict')
const { createHash } = require('node:crypto')
async function run(folder) {
  const dir = path.resolve(folder)
  const read = name => fs.readFileSync(path.join(dir,name))
  const files = new Set()
  for (const line of String(read('SHA256.txt')).trimEnd().split(/\r?\n/)) {
    const [,digest,name] = line.match(/^([a-f0-9]{64})  ([a-z0-9]+\.[a-z]+)$/i) || []
    assert(name && !files.has(name), 'Ungültiger Eintrag im Manifest')
    files.add(name)
    assert.equal(createHash('sha256').update(read(name)).digest('hex'),digest,name)
  }
  for(const name of ['Werkstatt.html','Entwurf.kmoebel','Pruefen.txt','Material.csv','Teile.csv','Bohrungen.csv','Zukauf.csv']) assert(files.has(name),name)
  const {design,sha256} = JSON.parse(read('Entwurf.kmoebel'))
  const boards = design.boards
  const lines = name => String(read(name)).trimEnd().split(/\r?\n/).slice(1)
  assert.equal(lines('Teile.csv').length,boards.length)
  assert.equal(lines('Zukauf.csv').length,design.orders.length)
  assert.equal(lines('Bohrungen.csv').length,boards.reduce((n,a)=>n+a.holes.length,0))
  assert(files.has('Zuschnitt.csv') && files.has('Zuschnitt.html'))
  const drawers=design.system?.bays?.reduce((n,b)=>n+(b.wood?b.count:0),0)||0
  assert.equal(files.size,boards.length+9+(drawers?1:0))
  assert.equal(files.has('Schubkaesten.csv'),drawers>0)
  if(drawers){
    const boxRows=lines('Schubkaesten.csv')
    assert.equal(boxRows.length,drawers)
    const refs=new Set()
    for (const row of boxRows){
      const [id,...fields]=row.split(';')
      const [w,d,h,u,v,t,side,floor,play,rear,x,y,z]=fields.slice(0,13).map(Number)
      const [bayId,num]=id.split(' ')
      const i=Number(bayId.slice(1))-1
      const s=design.system,b=s.bays[i]
      assert(b.wood && +num.slice(1)<=b.count)
      assert.deepEqual([u,v,t],[w-2*side,d-2*side,h-floor])
      assert.equal(s.depth-s.front-s.back,d+rear)
      assert.equal(b.width,w+2*(play+s.thick))
      assert.deepEqual([side,floor,play,d],[b.wood.side,b.wood.floor,b.wood.play,b.wood.length])
      const parts=fields.slice(13).map((ref,index)=>{
        assert(!refs.has(ref))
        refs.add(ref)
        const part=boards[Number(ref.slice(1))-1]
        assert(part.name.startsWith(id+' '))
        const key = index===0 ? b.wood.bottom_product : b.wood.frame_product
        const products = { WisaPremium:'WISA-Birch Premium', GarnicaPoplar:'Garnica Efficiency Poplar B/BB I', Free:'Birkensperrholz' }
        assert.equal(part.substrate,products[key??'Free'])
        return part
      })
      assert.deepEqual(parts.map(a=>a.dims),[[w,d,floor],[side,d,t],[side,d,t],[u,side,t],[u,side,t]])
      assert.deepEqual(parts.map(a=>a.pos),[[x,y,z],[x,y,z+floor],[x+w-side,y,z+floor],[x+side,y,z+floor],[x+side,y+d-side,z+floor]])
      assert.equal(y+d,s.depth-s.front)
    }
  }
  const cut = lines('Zuschnitt.csv').map(line=>line.split(';'))
  assert.equal(cut.length,boards.length)
  const seen=new Set(), sheets=new Map()
  for(const [key,id,x,y,w,h,grain,material,decor,t,sx,sy,margin,kerf] of cut){
    assert(!seen.has(id))
    seen.add(id)
    const b=boards[Number(id.slice(1))-1]
    const [u,v]=b.dims.filter((_,i)=>i!==b.axis)
    const raw=[10*u-b.edge[0]-b.edge[1],10*v-b.edge[2]-b.edge[3]]
    if(b.grain)raw.reverse()
    assert.equal(grain,b.grain?'V':'U')
    assert.deepEqual([Math.round(w*10),Math.round(h*10)],raw)
    assert.equal(+t,b.dims[b.axis])
    assert.equal(material,'"'+b.substrate.replaceAll('"','""')+'"')
    if(b.substrate==='WISA-Birch Premium')assert.deepEqual([+sx,+sy],[2500,1250])
    if(b.substrate==='Garnica Efficiency Poplar B/BB I')assert.deepEqual([+sx,+sy],[2500,1220])
    if(key==='OFFEN'){assert(+w>sx-2*margin || +h>sy-2*margin);continue}
    assert(+x>=+margin && +y>=+margin && +x+ +w<=sx-margin+1e-6 && +y+ +h<=sy-margin+1e-6)
    if(!sheets.has(key))sheets.set(key,[])
    const others=sheets.get(key)
    for(const a of others){
      assert.equal(a.type,[material,decor,t].join('|'))
      assert(a.x+a.w+ +kerf<=+x+1e-6 || a.y+a.h+ +kerf<=+y+1e-6 || +x+ +w+ +kerf<=a.x+1e-6 || +y+ +h+ +kerf<=a.y+1e-6)
    }
    others.push({x:+x,y:+y,w:+w,h:+h,type:[material,decor,t].join('|')})
  }
  const ids = boards.map((a,i)=>{
    const id = 'T'+String(i+1).padStart(3,'0')
    const name = id+'.dxf'
    assert(files.has(name))
    const dxf = String(read(name))
    assert.equal(dxf.match(/\nLINE\n/g)?.length,4)
    assert.equal(dxf.match(/\nCIRCLE\n/g)?.length||0,a.holes.length)
    assert(dxf.endsWith('0\nEOF\n'))
    return id
  })
  const b = await chromium.launch(process.argv.includes('--edge')?{channel:'msedge'}:{})
  try {
    const p = await b.newPage({offline:true})
    const errors = []
    p.on('pageerror',err=>errors.push(err.message))
    p.on('request',req=>{if(!req.url().startsWith('file:'))errors.push(req.url())})
    await p.goto(pathToFileURL(path.join(dir,'Werkstatt.html')).href)
    for (const width of [1440,1024,720,390,900]){
      await p.setViewportSize({width,height:960})
      assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'Überbreite bei '+width)
      assert.equal(await p.locator('svg').count(),boards.length+drawers)
      assert.equal(await p.locator('section.box svg polygon').count(),drawers*15)
    }
    assert.deepEqual(await p.locator('section[id^=T]').evaluateAll(nodes=>nodes.map(n=>n.id)),ids)
    if(drawers){
      const first=p.locator('section.box').first()
      await first.screenshot({path:dir+'-Kasten.png'})
      const link=first.locator('svg a').first()
      const ref=await link.getAttribute('href')
      await link.click()
      assert(p.url().endsWith(ref))
    }
    if(ids.length){
      await p.locator('a[href="#T001"]').click()
      assert(p.url().endsWith('#T001'))
      await p.locator('#T001').screenshot({path:dir+'.png'})
    }
    await p.pdf({path:dir+'.pdf',printBackground:true,preferCSSPageSize:true})
    await p.locator('a[href="Zuschnitt.html"]').click()
    await p.waitForURL('**/Zuschnitt.html')
    for(const width of [1440,1024,720,390,900]){
      await p.setViewportSize({width,height:960})
      assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'Zuschnitt zu breit bei '+width)
      assert.equal(await p.locator('svg').count(),sheets.size)
      assert.equal(await p.locator('svg rect:not(.stock)').count(),cut.filter(a=>a[0]!=='OFFEN').length)
      assert.equal(await p.locator('svg .stock').count(),sheets.size)
      assert(await p.locator('svg .stock').evaluateAll(nodes=>nodes.every(n=>{
        const vb=n.ownerSVGElement.viewBox.baseVal
        const r=n.getBoundingClientRect()
        return r.height>0 && Math.abs(r.width/r.height-vb.width/vb.height)<0.001
      })))
    }
    // Papierformat und Ränder explizit setzen. Die Werkstatt druckt auf A4.
    const pdf=await p.pdf({path:dir+'-Zuschnitt.pdf',format:'A4',printBackground:true,
      margin:{top:'12mm',bottom:'12mm',left:'12mm',right:'12mm'},scale:0.85})
    const pages=(pdf.toString('latin1').match(/\/Type\s*\/Page\b/g)||[]).length
    if(sha256.startsWith('f01415d1ce') && cut.every(row=>row.slice(-4).join(';')==='2800;2070;10;3.2')){
      assert.equal(sheets.size,8)
      assert.equal(pages,9,'H1 · eine Übersicht und acht Plattenblätter')
    }
    if(sheets.size){
      await p.locator('#P0').screenshot({path:dir+'-Zuschnitt.png'})
      await p.locator('td a').first().click()
      assert(p.url().includes('Werkstatt.html#T'))
    }
    assert.deepEqual(errors,[])
    console.log(design.name,boards.length,'Teile,',files.size,'Dateien, 5 Breiten, offline OK.')
  } finally {await b.close()}
}
;(async()=>{const dirs=process.argv.slice(2).filter(s=>!s.startsWith('--'));assert(dirs.length);for(const d of dirs) await run(d)})().catch(err=>{console.error(err);process.exitCode=1})
