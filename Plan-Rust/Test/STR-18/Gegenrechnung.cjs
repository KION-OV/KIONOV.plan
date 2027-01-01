// Reproduzierbare Kontrollwerte für die synthetischen Rust-Tests.
// Ohne Projektdateien und ohne Zugriff auf PLAN. Kein Freigabeverfahren.
"use strict";
const assert = require("node:assert/strict");
let anzahl = 0;
function pruefe(name, wert, soll) {
    assert.ok(Number.isFinite(wert) && Math.abs(wert - soll) < 1e-9,
        name + " · erwartet " + soll + ", berechnet " + wert);
    console.log(name + " · " + Number(wert.toFixed(9)));
    anzahl++;
}

// DE · Rechteck 4 × 2 m. Vorgegebenes dreieckiges Pressungsfeld
// 0 bis 200 kPa auf x = -1 bis +2. Integration mit zwei Gaußpunkten.
// Die Rust-Rechnung geht den umgekehrten Weg von N und M zum Kontakt.
let n = 0, m = 0;
for (const xi of [-1 / Math.sqrt(3), 1 / Math.sqrt(3)]) {
    const x = 0.5 + 1.5 * xi;
    const dn = (x + 1) * 200 / 3 * 1.5 * 2;
    n += dn;
    m += x * dn;
}
pruefe("DE · Vertikalkraft aus Pressung [kN]", n, 600);
pruefe("DE · Moment aus Pressung [kNm]", m, 600);
pruefe("DE · Druckfreie Fläche [m²]", (4 - 3) * 2, 2);
pruefe("DE · Resttorsion nach Transport [kNm]", 25 - 10 * m / n, 15);
pruefe("DE · Wirksame Pressung [kPa]", n / (2 * (4 - 2 * m / n)), 150);
pruefe("DE · Mindestmoment Innenstütze [kNm/m]", 500 / 8, 62.5);
pruefe("DE · Breite X [m]", 8 * 3 / 10, 2.4);
pruefe("DE · Breite Y [m]", 6 * 3 / 10, 1.8);

// AT · Rückrechnung aus Gesamtsetzung am Mittelpunkt und Fremdanteil.
// 8 m², 10.000 kN/m³, 0,50 m Beton, 0,50 m Überdeckung.
// Grundwasser 0,75 m über der Sohle. 0,25 m Überdeckung unter Wasser.
const gesamt = 6, nachbar = 3;
const federkraft = (gesamt - 2.1) / 1000 * 10000 * 8;
const zusatz = 8 * (0.50 * 24 + 0.25 * 18 + 0.25 * 20 - 0.75 * 10);
pruefe("AT · Auflast des Oberbaus aus Setzung [kN]", federkraft - zusatz, 200);
pruefe("AT · Differenz am Vergleichspunkt [mm]", gesamt - nachbar, 3);
pruefe("AT · Separat aufzunehmende Zugkraft [kN]", 300 - zusatz, 188);

// Sturz. Überprüfung der beiden Auflagerkräfte und der Momentenlinie
// durch beide Freischnitte in 1-mm-Schritten.
let maximum = 0;
for (let i = 0; i <= 4000; i++) {
    const x = i / 1000, y = 4 - x;
    const links = 10 * x - x * x - 8 * Math.max(0, x - 1);
    const rechts = 6 * y - y * y - 8 * Math.max(0, y - 3);
    assert.ok(Math.abs(links - rechts) < 1e-10);
    maximum = Math.max(maximum, rechts);
}
pruefe("Sturz · Biegemoment [kNm]", maximum, 9);
pruefe("Abfangung · G je Linie einschließlich Eigengewicht [kN]", 2 * (2.3 * 2 + 1.25), 11.7);
pruefe("Deckenausschnitt · G [kN]", (6 * 8 - 1) * 2, 94);
pruefe("Deckenausschnitt · Q [kN]", (6 * 8 - 1) * 1.5, 70.5);

// Torsion bei symmetrischen Lasteinleitungen längs Y im Abstand 0,20 m.
// Schnittgleichgewicht der beiden für den Test festgelegten Kräfte.
pruefe("Stützenfuß · Hx [kN]",35 - 15,20);
pruefe("Stützenfuß · T [kNm]",0.10 * 35 + 0.10 * 15,5);
pruefe("Stützenfuß · Maximale Ausnutzung",35 / 25,1.4);

// Orthogonale Grundrisse über Einheitsquadrate statt Polygonschnitt.
for (const [lage, achse, soll] of [["Ecke", 0, [13, 15.5, 8.5]], ["T-Stoß", 2, [12, 24, 8]]]) {
    const summe = [0, 0, 0];
    for (let x = -0.5; x < 4; x++)
        for (let y = -0.5; y < 3; y++)
            if ((x > 0 && y < 1) || (Math.abs(x - achse) < 1 && y > 0)) {
                summe[0]++;
                summe[1] += x;
                summe[2] += y;
            }
    ["Fläche [m²]", "∫x dA [m³]", "∫y dA [m³]"].forEach((titel, i) =>
        pruefe(lage + " · " + titel, summe[i], soll[i]));
}
// Gauß-Integration über die 13 Einheitsquadrate der L-Sohle.
// Pro Quadrat zwei Stützstellen je Achse, auch für die ersten
// Momente der linearen Pressung exakt.
let kraft = 0, mx = 0, my = 0, pMin = Infinity, pMax = -Infinity;
const rand = 1 / Math.sqrt(12);
const druck = (x, y) => 100 + 2 * x - 3 * y;
for (let x = -0.5; x < 4; x++)
    for (let y = -0.5; y < 3; y++) {
        if (!(x > 0 && y < 1 || x < 1 && y > 0)) continue;
        for (const i of [-1, 1])
            for (const j of [-1, 1]) {
                const u = x + i * rand, v = y + j * rand;
                const f = druck(u, v) / 4;
                kraft += f;
                mx -= f * v;
                my += f * u;
                const ecke = druck(x + i / 2, y + j / 2);
                pMin = Math.min(ecke, pMin);
                pMax = Math.max(ecke, pMax);
            }
    }
pruefe("L-Sohle · N [kN]", kraft, 1305.5);
pruefe("L-Sohle · Mx im Ursprung [kNm]", mx, -788.5);
pruefe("L-Sohle · My im Ursprung [kNm]", my, 1550 + 2 * 133 / 3 + 0.75);
pruefe("L-Sohle · pmin [kPa]", pMin, 89);
pruefe("L-Sohle · pmax [kPa]", pMax, 111);
console.log(anzahl + " Kontrollwerte stimmen. Die Rust-Tests sind gesondert auszuführen.");
