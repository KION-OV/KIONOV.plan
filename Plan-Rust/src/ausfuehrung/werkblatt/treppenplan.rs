//! PLN-16 · Treppenplan: Grundriss mit Steigungsnummern, Einmessung an den
//! Wänden und Deckenöffnung, darunter der Schnitt entlang der Lauflinie. So
//! stehen auch bei mehreren Läufen alle Steigungen und Auftritte in einem Bild.
use super::blatt::{ausschnitt, boden, feld, Blatt};
use super::schnitt::{dazu, Schnitt};
use super::treppendaten::{self, Treppendaten};
use crate::ausbau::geometrie::{aus_kontur, Flaeche};
use crate::ausfuehrung::hoehe::{Angabe, Stand};
use crate::ausfuehrung::mass::{Kette, KETTENABSTAND};
use crate::ausfuehrung::rohbau::{dot, Rohbau};
use crate::ausfuehrung::schraffur::Baustoff;
use crate::ausfuehrung::stift::{self, Stift, Strichart, ANGABE, TINTE};
use crate::kern::Pt;
use crate::planbuch::blattangaben::Bereich;
use crate::planbuch::blattarten::{self, Vorlage, Zeichnung};
use crate::planblatt::width;
use crate::treppe::{form::Abschnitt, form::Bauart, form::Seiten, Stair};
use eframe::egui::{pos2, vec2, Pos2, Vec2};

/// Umgebung der Treppe im Grundriss und Decke neben dem Lauf im Schnitt.
const UM: f64 = 0.60;
/// So weit reicht die Suche nach einer Wand für die Einmessung.
const WAND: f64 = 1.50;

pub(crate) fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    zeichnung(v).map(Blatt::abschluss)
}

/// Zentimeter mit bis zu zwei Nachkommastellen. Steigungen gehen selten auf.
fn cm(meter: f64, zahlen: usize) -> String {
    let t = blattarten::zahl(meter * 100., 2, zahlen);
    format!("{} cm", t.trim_end_matches('0').trim_end_matches([',', '.']))
}

pub(super) fn zeichnung(v: &Vorlage<'_>) -> Result<Blatt, String> {
    let (h, s) = treppendaten::treppe(v.book, v.objekt)?;
    let t = treppendaten::lesen(v.book, v.objekt)?;
    let mut b = Blatt::neu(v);
    let doc = h.doc(v.doc, s.lower);
    let rohbau = Rohbau::lesen(doc, v.book);
    let (tief, rand1) = grundriss(&mut b, s, &t, &rohbau);
    let rand2 = schnitt(&mut b, v, s, &t, tief + 30.);
    let x = rand1.max(rand2) + 14.;
    let r = b.felder(pos2(x, -b.mm(UM)), &t.name, &angaben(&b, s, &t), 120.);
    let y = r.bottom() + 8.;
    if t.gewendelt {
        // Ohne Maße an beiden Wangen lassen sich Keilstufen nicht anreißen.
        let zeilen: Vec<Vec<String>> = s
            .abschnitte()
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let (von, bis, _) = t.flaechen[i];
                let breit = [Abschnitt::laenge(&a.links), bis - von, Abschnitt::laenge(&a.rechts)];
                std::iter::once((i + 1).to_string()).chain(breit.map(|w| b.mass(w))).collect()
            })
            .collect();
        let kopf = ["Auftritt", "links", "Lauflinie", "rechts"];
        b.tabelle(pos2(x, y), "Auftritte an den Wangen, aufwärts gesehen", &kopf, &zeilen, 30.);
    }
    offene(&mut b, s, &t);
    let (lo, hi) = t.loch;
    // Die Übersicht zeigt die Treppe mit ihrer Deckenöffnung.
    let ecken = || s.abschnitte().into_iter().flat_map(|a| a.ecken);
    let rand = |f: fn(f64, f64) -> f64, p: Pt| ecken().fold(p, |m, e| Pt::new(f(m.x, e.x), f(m.y, e.y)));
    let (a, c) = (rand(f64::min, lo), rand(f64::max, hi));
    let ring = vec![a, Pt::new(c.x, a.y), c, Pt::new(a.x, c.y)];
    b.angaben.bereich = Some(Bereich::Flaeche { ebene: s.lower, ring });
    Ok(b)
}

/// Abstand von `p` in Richtung `u` bis zur nächsten Wandkante.
fn wandabstand(waende: &[&Flaeche], p: Pt, u: Pt) -> Option<f64> {
    let quer = Pt::new(-u.y, u.x);
    let mut best: Option<f64> = None;
    for r in waende.iter().flat_map(|f| f.iter()).flatten() {
        for i in 0..r.len() {
            let lage = |q: [f64; 2]| {
                let d = Pt::new(q[0], q[1]) - p;
                (dot(d, u), dot(d, quer))
            };
            let (a, b) = (lage(r[i]), lage(r[(i + 1) % r.len()]));
            if a.1 * b.1 > 0. || (a.1 - b.1).abs() < 1e-9 {
                continue;
            }
            let x = a.0 - a.1 * (b.0 - a.0) / (b.1 - a.1);
            if (-0.002..=WAND).contains(&x) && best.is_none_or(|y| x < y) {
                best = Some(x.max(0.));
            }
        }
    }
    best
}

/// Grundriss mit der ersten Laufrichtung nach rechts oder unten, wie im
/// Geschoss. Liefert den unteren und den rechten Rand.
fn grundriss(b: &mut Blatt, s: &Stair, t: &Treppendaten, rohbau: &Rohbau) -> (f32, f32) {
    let abschnitte = s.abschnitte();
    let ecken: Vec<Pt> = abschnitte.iter().flat_map(|a| a.ecken.iter().copied()).collect();
    let grenze = |f: fn(f64, f64) -> f64, start: f64| {
        ecken.iter().chain([&t.loch.0, &t.loch.1]).fold([start; 2], |m, p| [f(m[0], p.x), f(m[1], p.y)])
    };
    let lo = grenze(f64::min, f64::INFINITY).map(|v| v - UM);
    let hi = grenze(f64::max, f64::NEG_INFINITY).map(|v| v + UM);
    let k = b.mm(1.);
    let ort = move |p: Pt| pos2(k * (p.x - lo[0]) as f32, k * (p.y - lo[1]) as f32);
    b.text(ort(Pt::new(lo[0], lo[1])) - vec2(0., 2. * KETTENABSTAND + 14.), "Grundriss", stift::RAUMNAME, true);

    for w in &rohbau.waende {
        let laengs = vec2(w.u.x as f32, w.u.y as f32);
        // Erst Putz und Dämmung, dann der Kern mit seiner kräftigen Kante.
        for (stoff, f) in w.schichten.iter().map(|x| (x.stoff, &x.flaeche)).chain([(w.stoff, &w.kern)]) {
            b.flaeche(&ausschnitt(f, lo, hi), stoff, laengs, &|p| ort(Pt::new(p[0], p[1])));
        }
    }
    for a in &abschnitte {
        let ring: Vec<Pos2> = a.ecken.iter().map(|p| ort(*p)).collect();
        b.ring(&ring, Strichart::Voll, Stift::Ansicht);
    }
    for g in s.gelaender_linien() {
        let zug: Vec<Pos2> = g.iter().map(|p| ort(*p)).collect();
        b.zug(&zug, Strichart::Voll, Stift::Schnitt);
    }
    let (l0, l1) = t.loch;
    let loch = [l0, Pt::new(l1.x, l0.y), l1, Pt::new(l0.x, l1.y)].map(ort);
    b.ring(&loch, Strichart::Darueber, Stift::Ansicht);
    b.linienart(Strichart::Darueber, Stift::Ansicht, "darueber", "Rand der Deckenöffnung über dem Lauf");

    // Lauflinie mit Kreis am Antritt und Pfeil am Austritt.
    let linie: Vec<Pos2> = s.linie().punkte.iter().map(|p| ort(*p)).collect();
    b.zug(&linie, Strichart::Voll, Stift::Mass);
    let breite = b.stift(Stift::Mass);
    if let [.., vor, ende] = linie[..] {
        b.d.circle(linie[0], 1., TINTE, breite);
        let u = (ende - vor).normalized();
        for q in [-1., 1.] {
            b.linie(ende, ende - u * 3. + vec2(-u.y, u.x) * q, Strichart::Voll, Stift::Mass);
        }
    }
    // Nummer der Steigung an ihrer Vorderkante, neben der Lauflinie.
    // Maßgebend ist die Kante selbst, auf einem Podest liegen Antritt und
    // Austritt oft nebeneinander.
    let neben = |k: (Pt, Pt), innen: Pt, seite: f64| {
        let n = einheit(Pt::new(k.0.y - k.1.y, k.1.x - k.0.x));
        let n = n * (if dot(n, innen - k.0) < 0. { -seite } else { seite });
        ort(k.0 + (k.1 - k.0) * 0.22) + vec2(n.x as f32, n.y as f32) * 2.2
    };
    for (i, a) in abschnitte.iter().enumerate() {
        let innen = a.ecken.iter().fold(Pt::default(), |s, p| s + *p) * (1. / a.ecken.len().max(1) as f64);
        b.fest(neben(a.vorne, innen, 1.), (i + 1).to_string());
        if i + 1 == abschnitte.len() {
            b.fest(neben(a.hinten, innen, -1.), (i + 2).to_string());
        }
    }
    let mass = b.stift(Stift::Mass);
    b.symbol("steigung", "Nummer der Steigung, aufwärts gezählt", |d, _, m| stift::schrift(d, m, "1", ANGABE, false, 0.));
    b.symbol("lauflinie", "Lauflinie, Kreis am Antritt, Pfeil am Austritt", |d, _, m| {
        d.circle(m - vec2(4., 0.), 1., TINTE, mass);
        d.line(m - vec2(3., 0.), m + vec2(5., 0.), mass, TINTE);
        for q in [-1., 1.] {
            d.line(m + vec2(5., 0.), m + vec2(2., q), mass, TINTE);
        }
    });

    // Maßketten im Achskreuz des ersten Laufs.
    let punkte = s.linie().punkte;
    let u = einheit(punkte[1] - punkte[0]);
    let u = if u.x.abs() >= u.y.abs() { u * u.x.signum() } else { u * u.y.signum() };
    let quer = Pt::new(-u.y, u.x);
    let waende: Vec<&Flaeche> = rohbau.waende.iter().map(|w| &w.voll).collect();
    let null = ecken[0];
    let mut rand = [ort(Pt::new(lo[0], hi[1])).y, ort(Pt::new(hi[0], lo[1])).x];
    let mut ohne_wand = Vec::new();
    for (nr, (r, q)) in [(u, quer), (quer, u * -1.)].into_iter().enumerate() {
        // Kanten der Läufe und Podeste in dieser Richtung.
        let mut kanten: Vec<f64> = Vec::new();
        if t.gewendelt {
            kanten.extend(spanne(&ecken, null, r));
        } else {
            let mut gruppe: Vec<Pt> = Vec::new();
            for (i, a) in abschnitte.iter().enumerate() {
                gruppe.extend(&a.ecken);
                if abschnitte.get(i + 1).is_none_or(|n| n.podest || a.podest) {
                    kanten.extend(spanne(&gruppe, null, r));
                    gruppe.clear();
                }
            }
        }
        let [von, bis] = spanne(&ecken, null, r);
        let mitte = |x: f64| {
            let am: Vec<Pt> = ecken.iter().copied().filter(|p| (dot(*p - null, r) - x).abs() < 1e-3).collect();
            am.iter().fold(Pt::default(), |s, p| s + *p) * (1. / am.len().max(1) as f64)
        };
        let vorn = wandabstand(&waende, mitte(von), r * -1.);
        let hinten = wandabstand(&waende, mitte(bis), r);
        if vorn.is_none() && hinten.is_none() {
            ohne_wand.push(["in Laufrichtung", "quer zum Lauf"][nr]);
        }
        let mut lang = kanten.clone();
        lang.extend(vorn.map(|x| von - x));
        lang.extend(hinten.map(|x| bis + x));
        let loch: Vec<f64> = spanne(&[l0, Pt::new(l1.x, l0.y), l1, Pt::new(l0.x, l1.y)], null, r).to_vec();
        // Die Ketten liegen außerhalb des gezeichneten Ausschnitts.
        let aussen = [Pt::new(lo[0], lo[1]), Pt::new(hi[0], lo[1]), Pt::new(hi[0], hi[1]), Pt::new(lo[0], hi[1])];
        let [q0, q1] = spanne(&aussen, null, q);
        let papier = |x: Pt| vec2(x.x as f32, x.y as f32);
        let name = ["lauf", "breite"][nr];
        for (i, (stationen, seite, reihe, wort)) in
            [(&lang, q1, 0, "Treppe"), (&loch, q0, 0, "Öffnung")].into_iter().enumerate()
        {
            let weg = if i == 0 { 1. } else { -1. };
            let fuss = ort(null + q * seite) + papier(q) * (weg * (9. + KETTENABSTAND * reihe as f32));
            let naechste = spanne(&ecken, null, q)[1 - i];
            let hilfe = papier(q) * (weg * -(9. + k * (seite - naechste).abs() as f32 - 1.5));
            b.kette(&Kette::neu(fuss, papier(r), stationen, format!("treppe:{name}:{i}")).hilfslinien(vec![hilfe]));
            // Das Wort steht am rechten oder unteren Ende auf dem Papier, auch
            // wenn der Lauf nach links oder oben führt.
            let quer = papier(r).x.abs() > 0.5;
            let vorwaerts = if quer { papier(r).x > 0. } else { papier(r).y > 0. };
            let letzte = if vorwaerts { stationen.iter().copied().fold(f64::NEG_INFINITY, f64::max) } else { stationen.iter().copied().fold(f64::INFINITY, f64::min) };
            let ende = fuss + papier(r) * (k * letzte as f32);
            let platz = if quer { vec2(3., 0.) } else { vec2(-width(wort, ANGABE, false) * 0.5, 4.) };
            b.text(ende + platz, wort, ANGABE, false);
            rand[0] = rand[0].max(fuss.y + 4.);
            rand[1] = rand[1].max(ende.x + 16.).max(fuss.x + 6.);
        }
    }
    if !ohne_wand.is_empty() {
        b.fehlt(format!("Einmessung {}: In der Nähe steht keine Wand. Lage aus dem Ausführungsgrundriss nehmen.", ohne_wand.join(" und ")));
    }
    (rand[0], rand[1])
}
fn einheit(p: Pt) -> Pt {
    p * Pt::default().dist(p).max(1e-9).recip()
}
fn spanne(p: &[Pt], null: Pt, r: Pt) -> [f64; 2] {
    p.iter().map(|p| dot(*p - null, r)).fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], x| [a.min(x), b.max(x)])
}

/// Schnitt entlang der Lauflinie. `oben` ist der freie Rand auf dem Papier.
/// Liefert den rechten Rand.
fn schnitt(b: &mut Blatt, v: &Vorlage<'_>, s: &Stair, t: &Treppendaten, oben: f32) -> f32 {
    let k = b.mm(1.);
    let gelaender = &s.art.gelaender;
    let ueber = t.hoehe + if gelaender.seiten == Seiten::Keine { 0.2 } else { gelaender.hoehe + 0.1 };
    let y0 = oben + 8. + k * ueber as f32;
    let ort = move |p: [f64; 2]| pos2(k * p[0] as f32, y0 - k * p[1] as f32);
    b.text(pos2(-k * UM as f32, oben), "Schnitt entlang der Lauflinie", stift::RAUMNAME, true);

    let mut f = Schnitt::new();
    let stufen = t.stufen();
    let unterseite = t.unterseite();
    let fuss = unterseite.as_ref().map_or(0., |u| u[0][0]);
    if let Some(u) = &unterseite {
        let mut ring: Vec<Pt> = vec![Pt::new(0., -t.aufbau[0])];
        ring.extend(stufen.iter().chain(u.iter().rev()).map(|p| Pt::new(p[0], p[1])));
        ring.dedup_by(|a, b| a.dist(*b) < 1e-9);
        dazu(&mut f, Some(Baustoff::Stahlbeton), &aus_kontur(&ring));
    }
    // Decken: unten nur am Antritt, oben überall, wo keine Öffnung ist.
    if let Some(h) = &v.book.house {
        let platte = &h.levels[s.lower].plate;
        let (schichten, decke) = boden(platte, 0.);
        dazu(&mut f, Some(decke), &feld([-UM, -t.aufbau[0] - 0.1], [fuss + UM, -t.aufbau[0]]));
        for (z, stoff) in schichten {
            dazu(&mut f, Some(stoff), &feld([-UM, z[0]], [0., z[1]]));
        }
        let mut lagen: Vec<[f64; 2]> =
            t.decke.iter().map(|d| [if d[0] < 1e-6 { -UM } else { d[0] }, d[1]]).collect();
        lagen.push([t.laenge, t.laenge + UM]);
        let (schichten, decke) = boden(&h.levels[s.lower + 1].plate, t.hoehe);
        for x in lagen {
            dazu(&mut f, Some(decke), &feld([x[0], t.licht], [x[1], t.licht + t.rohdecke]));
            for (z, stoff) in &schichten {
                dazu(&mut f, Some(*stoff), &feld([x[0], z[0]], [x[1], z[1]]));
            }
        }
    }
    for (stoff, flaeche) in &f {
        b.flaeche(flaeche, *stoff, vec2(1., 0.), &ort);
    }
    if unterseite.is_none() {
        // Ohne bekannte Unterseite stehen nur die Trittkanten fest.
        let zug: Vec<Pos2> = stufen.iter().map(|p| ort(*p)).collect();
        b.zug(&zug, Strichart::Voll, Stift::Schnitt);
    }
    if gelaender.seiten != Seiten::Keine {
        for l in &t.laeufe {
            let z = |s: f64| (l.ab + 1) as f64 * t.steigung + (s - l.von) * t.steigung / l.auftritt() + gelaender.hoehe;
            let ende = l.bis - l.auftritt();
            b.linie(ort([l.von, z(l.von)]), ort([ende, z(ende)]), Strichart::Voll, Stift::Ansicht);
            let u = l.von + l.auftritt() * (l.auftritte / 2) as f64;
            let kette = Kette::neu(ort([u, 0.]), vec2(0., -1.), &[z(u) - gelaender.hoehe, z(u)], format!("gelaender:{}", l.ab));
            b.kette(&kette);
        }
    }
    if let (Some(u), Some(l)) = (&unterseite, t.laeufe.first()) {
        // Dicke der Laufplatte unter der Schräge.
        let m = (t.steigung / l.auftritt()) as f32;
        let x = l.von.max(u[0][0]) + (l.bis - l.von.max(u[0][0])) * 0.5;
        let d = t.bauart.laufplatte();
        let z = l.ab as f64 * t.steigung + f64::from(m) * (x - l.von) - d * f64::from((1. + m * m).sqrt());
        let winkel = -m.atan();
        let text = format!("Laufplatte {}", b.mass(d));
        stift::schrift(&mut b.d, ort([x, z]) + Vec2::angled(winkel + std::f32::consts::FRAC_PI_2) * 3., text, ANGABE, false, winkel);
    }
    // Durchgang an der engsten Stelle, über dem letzten Auftritt unter der Decke.
    if let Some(&(von, _, _)) = t.bedeckt.checked_sub(1).and_then(|i| t.flaechen.get(i)) {
        let z = t.bedeckt as f64 * t.steigung;
        let x = von + 0.06;
        b.kette(&Kette::neu(ort([x, 0.]), vec2(0., -1.), &[z, z + t.durchgang], "durchgang"));
        b.text(ort([x, z + t.durchgang * 0.5]) + vec2(2., 0.), "Durchgang", ANGABE, false);
    }

    // Waagrecht: jeder Auftritt, die Läufe, das Ganze.
    let grund = ort([0., -t.aufbau[0] - 0.1]).y;
    let einzeln: Vec<f64> = t.flaechen.iter().flat_map(|x| [x.0, x.1]).collect();
    let laeufe: Vec<f64> = t.laeufe.iter().flat_map(|l| [l.von, l.bis]).collect();
    let mehrere = !t.podeste.is_empty();
    let mut reihen = vec![(einzeln, "Auftritte", "auftritte")];
    if mehrere {
        reihen.push((laeufe, "Läufe und Podest", "laeufe"));
    }
    reihen.push((vec![0., t.laenge], "Lauflinie", "lauflinie"));
    for (i, (stationen, wort, key)) in reihen.iter().enumerate() {
        let unten = grund + 9. + KETTENABSTAND * i as f32;
        let null = pos2(ort([0., 0.]).x, unten);
        let hilfe = vec2(0., if i == 0 { grund - unten + 1. } else { 0. });
        b.kette(&Kette::neu(null, vec2(1., 0.), stationen, format!("schnitt:{key}")).hilfslinien(vec![hilfe]));
        b.text(pos2(ort([t.laenge, 0.]).x + 3., unten), *wort, ANGABE, false);
    }
    // Senkrecht: jede Steigung, die Läufe, die Geschosshöhe.
    let steigungen: Vec<f64> = (0..=t.steigungen).map(|i| i as f64 * t.steigung).collect();
    let mut spalten = vec![(steigungen, "Steigungen", "steigungen")];
    if mehrere {
        let hoehen = [0., t.hoehe].into_iter().chain(t.podeste.iter().map(|p| p.nach as f64 * t.steigung)).collect();
        spalten.push((hoehen, "Läufe", "laufhoehen"));
    }
    spalten.push((vec![0., t.hoehe], "Geschoss", "geschosshoehe"));
    for (i, (stationen, wort, key)) in spalten.iter().enumerate() {
        let x = ort([-UM, 0.]).x - 9. - (KETTENABSTAND + 2.) * i as f32;
        b.kette(&Kette::neu(pos2(x, y0), vec2(0., -1.), stationen, format!("schnitt:{key}")));
        // Abwechselnd in zwei Zeilen, damit die Wörter nebeneinander passen.
        let zeile = if i % 2 == 0 { 4. } else { 7.6 };
        b.text(pos2(x - width(wort, ANGABE, false) * 0.5, ort([0., t.hoehe]).y - zeile), *wort, ANGABE, false);
    }

    // Höhen über ±0,00. Die Treppe steht nur an einer Stelle im Haus.
    let abs = |z: f64| t.z[0] + z;
    b.kote(ort([-UM + 0.07, 0.]), abs(0.), Stand::Fertig, Some(Angabe::Fertigboden), true, true, "kote:unten");
    if t.aufbau[0] > 1e-6 {
        let p = ort([fuss + UM, -t.aufbau[0]]) + vec2(3., 0.);
        b.kote(p, abs(-t.aufbau[0]), Stand::Roh, Some(Angabe::Rohdecke), true, true, "kote:rohdecke");
    }
    let x = t.laenge + UM;
    for (z, stand, a, von_oben, key) in [
        (t.hoehe, Stand::Fertig, Angabe::Fertigboden, true, "kote:oben"),
        (t.licht + t.rohdecke, Stand::Roh, Angabe::Rohdecke, false, "kote:oben:roh"),
        (t.licht, Stand::Roh, Angabe::RohdeckeUnten, false, "kote:oben:unten"),
    ] {
        b.kote(ort([x, z]) + vec2(3., 0.), abs(z), stand, Some(a), von_oben, true, key);
    }
    for (i, p) in t.podeste.iter().enumerate() {
        let z = p.nach as f64 * t.steigung;
        b.kote(ort([p.von + (p.bis - p.von) * 0.2, z]), abs(z), Stand::Fertig, None, true, true, &format!("kote:podest:{i}"));
    }
    ort([x, 0.]).x + 38.
}

fn angaben(b: &Blatt, s: &Stair, t: &Treppendaten) -> Vec<(String, String)> {
    let z = b.stil.zahlen;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut zeile = |name: &str, wert: String| out.push((name.into(), wert));
    zeile("Bauart", s.art.bauart.label().into());
    zeile("Geschosshöhe", b.mass(t.hoehe));
    zeile("Steigungen", format!("{} × {} = {}", t.steigungen, cm(t.steigung, z), b.mass(t.hoehe)));
    for (i, l) in t.laeufe.iter().enumerate() {
        let name = if t.laeufe.len() > 1 { format!("Lauf {}", i + 1) } else { "Auftritte".into() };
        let mut wert = format!("{} × {} = {}", l.auftritte, cm(l.auftritt(), z), b.mass(l.laenge()));
        if t.laeufe.len() > 1 {
            wert = format!("{} Steigungen, {wert}", l.steigungen);
        }
        zeile(&name, wert);
    }
    for p in &t.podeste {
        zeile("Podest", format!("{} in der Lauflinie, Oberkante {} über Antritt", b.mass(p.bis - p.von), b.mass(p.nach as f64 * t.steigung)));
    }
    zeile("Laufbreite", b.mass(t.breite));
    zeile("Schrittmaß", format!("2 × {} + {} = {}", cm(t.steigung, z), cm(t.auftritt, z), cm(t.schrittmass(), z)));
    zeile("Neigung", format!("{}°", blattarten::zahl(t.neigung(), 1, z)));
    if let Some(i) = t.innenauftritt {
        zeile("Kleinster Auftritt", format!("{} an der Innenseite", b.mass(i)));
    }
    let frei = if t.bedeckt == 0 { "Lauf liegt ganz in der Deckenöffnung".into() } else { b.mass(t.durchgang) };
    zeile("Durchgangshöhe", frei);
    let (lo, hi) = t.loch;
    zeile("Deckenöffnung", b.masse([hi.x - lo.x, hi.y - lo.y]));
    if t.bauart == Bauart::Massiv {
        zeile("Laufplatte", format!("{} rechtwinklig zum Lauf, ab innerer Stufenecke", b.mass(t.bauart.laufplatte())));
    } else {
        zeile("Aufbau", t.bauart.aufbau().into());
    }
    let g = &s.art.gelaender;
    if g.seiten != Seiten::Keine {
        zeile("Geländer", format!("{} aufwärts, {} über Stufenvorderkante", g.seiten.label().to_lowercase(), b.mass(g.hoehe)));
    }
    out
}

fn offene(b: &mut Blatt, s: &Stair, t: &Treppendaten) {
    if s.art.gelaender.seiten == Seiten::Keine {
        b.fehlt("Geländer und Handlauf sind nicht eingegeben.");
    } else {
        b.fehlt("Handlauf mit Profil, Wandabstand und Enden führt das Modell nicht.");
    }
    b.fehlt("Unterschneidung ist nicht eingegeben.");
    b.fehlt("Dicke des Stufenbelags ist nicht eingegeben. Alle Stufenmaße gelten fertig, die Rohstufen folgen erst daraus.");
    if t.bauart != Bauart::Massiv {
        b.fehlt(format!("Wangen und Trittstufen der {} sind nicht als Bauteile modelliert. Der Schnitt zeigt nur die Trittkanten.", s.art.bauart.label()));
    } else if t.gewendelt {
        b.fehlt("Die Unterseite der gewendelten Laufplatte ist nicht festgelegt. Der Schnitt zeigt nur die Trittkanten.");
    } else {
        b.fehlt("Bewehrung, Auflager und Schalldämmung der Laufplatte stehen nicht auf diesem Blatt.");
    }
    if let Some(h) = s.auftritt_hinweis() {
        b.fehlt(h);
    }
}
