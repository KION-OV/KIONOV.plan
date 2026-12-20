// Bindet die bereitgestellten SVG-Symbole als hochauflösende Textur ein.
// Lokale Eingaben, keine Webinhalte. Das Programm benötigt keinen Browser.
const {chromium}=require('playwright')
const fs=require('node:fs'),path=require('node:path'),os=require('node:os')
const root=path.resolve(__dirname,'..')
const target=path.join(root,'assets')
const brand=path.resolve(root,'../../output/KIONOV')
const base=path.join(brand,'02 Grundlagen')
const symbols=path.join(base,'Symbole')
const icons=['PanelLeft','Search','Folder','Camera','Pencil','Layers','ChartSpline','LayoutGrid',
'FlaskConical','Eye','FileText','Settings','UserRound','History','Sparkles','ChevronDown',
'BookOpen','Check','CircleAlert','Plus','Download','X','Table2','ClipboardList']
const raw=icons.map(key=>fs.readFileSync(path.join(symbols,key+'.svg'),'utf8'))
const font=fs.readFileSync(path.join(base,'Schriften','Montserrat.woff2')).toString('base64')
const executablePath=path.join(os.homedir(),'AppData/Local/ms-playwright/chromium_headless_shell-1217/chrome-headless-shell-win64/chrome-headless-shell.exe')
;(async()=>{
 const b=await chromium.launch({executablePath})
 try{
  const p=await b.newPage({offline:true})
  const [sprite,word]=await p.evaluate(async ({raw,font})=>{
    const f=new FontFace('Mont','url(data:font/woff2;base64,'+font+')',{weight:'100 900'})
    document.fonts.add(f);await f.load()
    const canvas=document.createElement('canvas'),s=72
    canvas.width=8*s;canvas.height=3*s
    const c=canvas.getContext('2d')
    for(let i=0;i<raw.length;i++){
      const img=new Image()
      const svg=raw[i].replace('width="24"','width="72"').replace('height="24"','height="72"').replace('currentColor','white')
      img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(svg)
      await img.decode()
      c.drawImage(img,(i%8)*s,Math.floor(i/8)*s,s,s)
    }
    const sprite=canvas.toDataURL()
    canvas.width=288;canvas.height=144
    c.fillStyle='#112033';c.font='350 96px Mont';c.fillText('.plan',1,96)
    return [sprite,canvas.toDataURL()]
  },{raw,font})
  fs.writeFileSync(path.join(target,'KIONOV-Symbole.png'),Buffer.from(sprite.split(',')[1],'base64'))
  fs.writeFileSync(path.join(target,'KIONOV-Zusatz.png'),Buffer.from(word.split(',')[1],'base64'))
  fs.copyFileSync(path.join(symbols,'Lucide-Lizenz.txt'),path.join(target,'Lucide-Lizenz.txt'))
  fs.copyFileSync(path.join(brand,'01 Logos','PNG','KIONOV-Farbe.png'),path.join(target,'KIONOV-Farbe.png'))
  console.log(icons.length+' lokale Symbole und KIONOV.plan eingebunden.')
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
