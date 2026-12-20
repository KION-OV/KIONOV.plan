// BAU-01. Lokale Dateieinstiege der beiden synthetischen Ausgaben.
// Prüfumfang: Manifest und Dateien, PDF-Prüfung, aktuelle und alte Indizes,
// Pflichtfelder, drei Rückmeldungen, Bauteilwechsel und fünf Fensterbreiten.
// Start nach KIONOV_BAU_BELEGE mit node src/baustelle/Test.cjs [--edge].
'use strict';
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const { pathToFileURL } = require('node:url');
const { createHash } = require('node:crypto');
const root = path.resolve(__dirname, '../../Test/Baustelle');
const file = (n, name) => path.join(root, 'Ausgabe-0' + n, name);
const url = (n, name) => pathToFileURL(file(n, name)).href;
const edge = process.argv.includes('--edge');
const output = path.join(root, edge ? 'Browser-Edge' : 'Browser');
const bin = edge ? 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe' :
    path.join(os.homedir(), 'AppData/Local/ms-playwright/chromium_headless_shell-1217/chrome-headless-shell-win64/chrome-headless-shell.exe');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const read = f => JSON.parse(fs.readFileSync(f, 'utf8'));
const allowed = new Set();
const categories = ['Bautagebuch', 'Protokoll', 'Mangel'];
const fixtures = new Map();
for (const n of [1, 2]) {
    const m = read(file(n, 'Manifest.json'));
    const index = read(file(n, 'Planindex.json'));
    const names = ['Start.html','Planbuch.pdf','Planindex.json','Inter-Lizenz.txt','Pruefpunkte.bcfzip'];
    assert.deepEqual(m.files.map(f => f.name).sort(), names.sort());
    assert.equal(index.number, n);
    assert.equal(index.manifest, m.plan_manifest);
    for (const f of m.files) {
        const bytes = fs.readFileSync(file(n, f.name));
        assert.equal(bytes.length, f.bytes);
        assert.equal(sha(bytes), f.sha256);
        allowed.add(url(n, f.name));
    }
    assert.equal(sha(fs.readFileSync(file(n, 'Planbuch.pdf'))), index.pdf);
    assert.equal(sha(fs.readFileSync(file(n, 'Pruefpunkte.bcfzip'))), index.bcf);
    assert.equal(index.pages[0].index, n === 1 ? 'A' : 'B');
    assert(index.points[0].key.startsWith('BCF/'));
    fixtures.set(n, {m,index});
}
assert.equal(fixtures.get(1).index.project,fixtures.get(2).index.project);
assert.notEqual(fixtures.get(1).index.pdf,fixtures.get(2).index.pdf);
fs.mkdirSync(output, {recursive:true});

(async () => {
    const browser = await chromium.launch({executablePath:bin, headless:true,
        args:['--disable-background-networking','--disable-component-update','--no-first-run']});
    const errors = [], result = [], ids = new Set();
    try {
        const ctx = await browser.newContext({viewport:{width:1440,height:940},
            reducedMotion:'reduce',locale:'de-DE',offline:true,serviceWorkers:'block',acceptDownloads:true});
        const permit = u => u.startsWith('blob:') || u.startsWith('data:') || allowed.has(u.split('#')[0]);
        await ctx.route('**/*', route => {
            const u=route.request().url();
            if (permit(u)) return route.continue();
            errors.push('Gesperrter Zugriff auf ' + u);
            return route.abort('blockedbyclient');
        });
        ctx.on('request',req => { if (!permit(req.url())) errors.push('Fremdanfrage ' + req.url()); });
        ctx.on('page',p=>{
            p.on('pageerror',err=>errors.push(err.message));
            p.on('websocket',()=>errors.push('Unerwarteter WebSocket'));
        });
        const page=await ctx.newPage();
        page.setDefaultTimeout(7500);
        const capture = name => page.screenshot({path:path.join(output, name + '.png'),scale:'css'});
        const testSize=async (width,height) => {
            await page.setViewportSize({width,height});
            const bad=await page.evaluate(()=>{
                const over=document.documentElement.scrollWidth>innerWidth+1 ? ['Seite'] : [];
                for(const node of document.querySelectorAll('section,header,.sheet,input:not([type=file]),button,select,textarea')) {
                    const q=node.getBoundingClientRect();
                    if(q.width>0 && (q.x< -1 || q.right>innerWidth+1)) over.push(node.id||node.tagName);
                }
                return over;
            });
            assert.deepEqual(bad,[], 'Überbreite bei '+width+' px');
        };
        const status=async (selector, text) => {
            await page.locator(selector).filter({hasText:text}).waitFor({state:'visible'});
        };
        const attach = (key,n,f) => page.locator(key).setInputFiles(file(n,f));
        const artificial = (key,name,data) => page.locator(key).setInputFiles({
            name,mimeType:'application/json',buffer:Buffer.from(data,'utf8')});
        const open = async n => {
            const entry = url(n,'Start.html');
            await page.goto(entry,{waitUntil:'load'});
            await page.evaluate(()=>document.fonts.ready);
            assert.equal(page.url(),entry);
            assert.equal(await page.evaluate(()=>navigator.onLine),false);
            const {index}=fixtures.get(n);
            assert.equal(await page.locator('#project').innerText(),index.label);
            assert.equal(await page.locator('#pages a').count(),index.pages.length);
            for (const [k,p] of index.pages.entries()){
                const row=page.locator('#pages a').nth(k);
                assert.equal(await row.getAttribute('href'),'Planbuch.pdf#page='+(k+1));
                assert((await row.innerText()).includes(p.nr));
            }
            assert.equal(await page.locator('#bcf').getAttribute('href'),'Pruefpunkte.bcfzip');
            assert.equal(await page.locator('.primary').getAttribute('href'),'Planbuch.pdf');
        };
        const validate=async (n,category) => {
            const {index,m}=fixtures.get(n);
            const withPart=category!=='Bautagebuch';
            await page.selectOption('#category',category);
            await page.selectOption('#point',withPart?'0':'-1');
            assert.equal(await page.locator('#page').isDisabled(),withPart);
            assert.equal(await page.locator('#object').isVisible(),withPart);
            if(!withPart) await page.selectOption('#page','1');
            const fields={
                date:'2026-12-12',author:'Musterbüro Süd',place:'Hof · EG',
                owner:withPart?'Bauleitung':'',due:withPart?'2026-12-16':'',
                title:category+' · Tür am Hof',
                text:category==='Bautagebuch'?'Drei Personen vor Ort. Trockenbau abgeschlossen.':
                     category==='Protokoll'?'Türanschlag abgestimmt. Türliste aktualisieren.':
                     'Öffnungsrichtung weicht ab.\nAnschlag vor Montage prüfen.'
            };
            for(const [key,value] of Object.entries(fields)) await page.fill('#'+key,value);
            if(category==='Mangel'){
                await page.fill('#due','2026-12-01');
                await page.click('#submit');
                assert(await page.locator('#due:invalid').count()===1);
                await page.fill('#due',fields.due);
            }
            const [download]=await Promise.all([page.waitForEvent('download'),page.click('#submit')]);
            assert(download.url().startsWith('blob:'));
            assert.match(download.suggestedFilename(),/^Rueckmeldung-0[12]-[0-9a-f]{8}\.json$/);
            const filename='Rueckmeldung-'+category+'-0'+n+'.json';
            const local=path.join(output,filename);
            await download.saveAs(local);
            const reply=read(local);
            const chosen=withPart?index.points[0]:null;
            const sheet=withPart?index.pages.find(p=>p.nr===chosen.page):index.pages[1];
            assert.match(reply.id,/^[0-9a-f]{32}$/);
            assert(!ids.has(reply.id));ids.add(reply.id);
            assert.deepEqual(reply,{schema:1,id:reply.id,project:index.project,number:n,
                manifest:index.manifest,pdf:index.pdf,package:m.package,page:sheet.nr,index:sheet.index,
                point:chosen?.key??null,object:chosen?.objects[0]??null,category,...fields});
            await status('#out','Datei vorbereitet');
            result.push({filename,category,number:n,page:reply.page,index:reply.index,point:reply.point,sha256:sha(fs.readFileSync(local))});
        };

        await open(1);
        await page.click('#submit');
        assert(await page.locator('#author:invalid').count()===1);
        await page.click('#project');
        await artificial('#compare','kaputt.json','{');
        await status('#compareResult','gültige Datei');
        await artificial('#compare','fremd.json',JSON.stringify({...fixtures.get(2).index,project:'ANDERES-PROJEKT'}));
        await status('#compareResult','anderen Projekt');
        await attach('#compare',2,'Planindex.json');
        await status('#compareResult','veraltet');
        await attach('#pdf',2,'Planbuch.pdf');
        await status('#pdfResult','gehört nicht');
        assert(await page.locator('#submit').isDisabled());
        await page.evaluate(()=>window.scrollTo(0,0));
        await capture('Warnung');
        await attach('#pdf',1,'Planbuch.pdf');
        await status('#pdfResult','stimmen überein');
        assert(await page.locator('#submit').isEnabled());
        await validate(1,'Mangel');
        await open(2);
        await testSize(1440,940);
        await capture('Einstieg');
        await attach('#compare',2,'Planindex.json');
        await status('#compareResult','denselben Planstand');
        await attach('#compare',1,'Planindex.json');
        await status('#compareResult','älter');
        await attach('#pdf',2,'Planbuch.pdf');
        await status('#pdfResult','stimmen überein');
        await page.click('summary');
        assert((await page.innerText('#sha')).includes(fixtures.get(2).index.pdf));
        await page.click('summary');
        await validate(2,'Protokoll');
        await capture('Protokoll');
        for(const [w,h] of [[1280,800],[1024,700],[840,820],[390,844]]){
            await testSize(w,h);
            if(w===390){
                await page.locator('#objectLabel').scrollIntoViewIfNeeded();
                await capture('Mobil-Bezug');
            }
        }
        await validate(2,'Bautagebuch');
        await page.locator('#out').scrollIntoViewIfNeeded();
        await capture('Mobil-Meldung');
        await page.reload();
        await page.evaluate(()=>window.scrollTo(0,0));
        await capture('Mobil');
        // Getrennte Seite mit absichtlich nicht verfügbarem Dateischreiber.
        // Keine Veränderung der gelieferten HTML-Datei oder Download-API der Hauptseite.
        const blocked=await ctx.newPage();
        blocked.setDefaultTimeout(7500);
        await blocked.addInitScript(()=>{
            Object.defineProperty(URL,'createObjectURL',{value:()=>{throw new Error('Testsperre');}});
        });
        await blocked.goto(url(2,'Start.html'));
        for(const field of ['author','place','title','text']) await blocked.fill('#'+field,'Testeintrag');
        await blocked.click('#submit');
        await blocked.locator('#out').filter({hasText:'Datei konnte nicht erstellt werden'}).waitFor();
        assert.equal(await blocked.inputValue('#text'),'Testeintrag');
        await blocked.close();
        assert.deepEqual(errors,[]);
        assert.equal(result.length,categories.length);
        const report={browser:browser.version(),offline:true,external:errors,viewport:[1440,1280,1024,840,390],result};
        fs.writeFileSync(path.join(output,'Pruefung.json'),JSON.stringify(report,null,2));
        console.log('Offline-Dateieinstieg geprüft. Drei Rückmeldungen, zwei Ausgaben, fünf Breiten, keine externen Anfragen. '+output);
        await ctx.close();
    } finally {await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
