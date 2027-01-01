// Nur der synthetische Integrationsfall schale_mit_oeffnung.
// Gegenrechnung des affinen Schubfeldes aus G und Q. Die Divergenz
// folgt aus dem Randfluss der linear interpolierten Knotendrehungen.
// Kein Zugriff auf die EC2- oder Feldroutinen des Programms.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = process.argv[2] || process.env.REBAR_PLATTE_ORDNER;
assert.ok(root && path.isAbsolute(root));
const dot = (a,b) => a.reduce((s,x,i) => s+x*b[i],0);
const nah = (a,b) => assert.ok(Math.abs(a-b) < 1e-6, `${a} weicht ab von ${b}`);
for (const land of ["DE","AT"]) {
    const r = JSON.parse(fs.readFileSync(path.join(root,land,"Bericht.json"),"utf8"));
    assert.equal(r.system.norm.country,land);
    const m = r.surfaceMembers.members.find(q => q.memberId === "P-01");
    assert.equal(m.thicknessM,0.24);
    const {youngKnM2:E,poisson:nu,rotationBubble,smoothed} = m.fieldModel;
    assert.equal(E,33e6);
    assert.equal(nu,0.2);
    assert.equal(smoothed,false);
    const lokal = p => m.basisXYZ.slice(0,2).map(a => dot(p,a));
    const fall = name => r.results[r.cases.indexOf(name)];
    const druck = name => fall(name).lager.reduce((s,q) => s+q[2],0);
    nah(druck("G"),114);
    nah(druck("Q"),38);
    let mitte = 0, spitze = {v:0};
    for (const q of r.designBasis.combinations.filter(q => q.kind === "ULS_STR")) {
        const lasten = Object.entries(q.factors).filter(([,k])=>k!==0);
        const summe = lese => lasten.reduce((s,[id,k]) => s+k*lese(fall(id)),0);
        for (const i of m.faceIndices) {
            const ids = r.faces[i][0];
            const p = ids.map(j => lokal(r.pointsM[j]));
            const w = ids.map(j => [0,1].map(a=>summe(f=>lokal(f.drehung[j])[a])));
            const [qx,qy] = [6,7].map(a => summe(f => f.mitte[i][a]));
            nah(qx,fall(q.case).mitte[i][6]);
            nah(qy,fall(q.case).mitte[i][7]);
            mitte = Math.max(mitte,Math.hypot(qx,qy));
            let rand = 0, flaeche = 0;
            for (let a=0;a<3;a++) {
                const b = (a+1)%3;
                const nx = p[b][1]-p[a][1], ny = p[a][0]-p[b][0];
                rand += nx*(w[b][0]+w[a][0])/2 + ny*(w[b][1]+w[a][1])/2;
                flaeche += dot(p[a],[nx,ny])/2;
            }
            const c = [0,1].map(j=>p.reduce((s,v)=>s+v[j]/3,0));
            // Skalierung des Schalenansatzes in gleichungen/src/feld.rs.
            const alpha = (-rand/flaeche) * E/(2*(1+nu)) * m.thicknessM * 5/12 * (rotationBubble ? 0.0006 : 1);
            for (const [j,[x,y]] of p.entries()) {
                const v = Math.hypot(qx-alpha*(y-c[1]),qy+alpha*(x-c[0]));
                if (v>spitze.v) spitze = {v,fall:q.case,element:i,knoten:ids[j],punkt:r.pointsM[ids[j]]};
            }
        }
    }
    const [x,y] = spitze.punkt;
    assert.ok([0,5].includes(x) && [0,4].includes(y));
    // Obere Grenze im synthetischen Materialmodell, selbst mit ρl = 0,02.
    // Unveränderte Stäbe Ø12 und Achsabstände 41/53 mm von der Oberfläche.
    const maxRd = 187 * Math.max(0.035*Math.sqrt(240),2*(land==="DE"?0.10:0.12)*Math.cbrt(60));
    assert.ok(spitze.v>maxRd && mitte<maxRd);
    console.log(JSON.stringify({land,mitte,spitze,maxRd,untergrenzeEta:spitze.v/maxRd}));
}
