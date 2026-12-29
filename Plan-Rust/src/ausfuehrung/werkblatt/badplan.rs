//! PLN-16 · Badplan: Grundriss und alle Wandseiten mit Objekten, Achsmaßen,
//! Anschlusshöhen, Vorwand, Belag und Bewegungsflächen. Die Wände stehen wie in
//! der Wandabwicklung (PLN-05) von innen gesehen im Uhrzeigersinn.
use super::baddaten::{self, dot, Bad, Bekleidung, Stelle, Wandseite};
use super::blatt::{ausschnitt, Blatt};
use crate::ausbau::geometrie::{aus_kontur, ebenen_doc};
use crate::ausfuehrung::hoehe::{Angabe, Stand};
use crate::ausfuehrung::kennung::Verzeichnis;
use crate::ausfuehrung::mass::{self, mm, Kette, KETTENABSTAND};
use crate::ausfuehrung::rohbau::Rohbau;
use crate::ausfuehrung::schraffur::Baustoff;
use crate::ausfuehrung::stift::{Stift, Strichart, ANGABE, RAUMNAME, TINTE};
use crate::kern::Pt;
use crate::planbuch::abwicklung;
use crate::planbuch::blattangaben::Bereich;
use crate::planbuch::blattarten::{Vorlage, Zeichnung};
use crate::planblatt::width;
use eframe::egui::{pos2, vec2, Pos2};

/// Wand im Grundriss rund um den Raum.
const UM: f64 = 0.35;
/// Breite einer Reihe von Wandseiten auf dem Papier in Millimetern.
const REIHE: f32 = 300.;
/// Schnitthöhe des Grundrisses über dem Fußboden.
const SCHNITT: f64 = 1.;
/// Ein Objekt in der Ecke wird über seine Kanten vermaßt, nicht über die Achse.
const ECKE: f64 = 0.06;

pub(crate) fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    zeichnung(v).map(Blatt::abschluss)
}

pub(super) fn zeichnung(v: &Vorlage<'_>) -> Result<Blatt, String> {
    let bad = baddaten::lesen(v.doc, v.book, v.objekt)?;
    let mut b = Blatt::neu(v);
    b.offen.clone_from(&bad.offen);
    let verzeichnis = Verzeichnis::lesen(v.doc, v.book);
    let (rechts, unten) = grundriss(&mut b, v, &bad);
    // Die Wandseiten einer Reihe stehen auf demselben fertigen Fußboden.
    let start = rechts + 16. + KETTENABSTAND;
    let oben = -b.mm(UM) - KETTENABSTAND * 2. - 12.;
    let (mut x, mut y0) = (start, oben + 13. + b.mm(bad.decke));
    let (mut tief, mut reihe) = (unten, oben);
    for (i, s) in bad.seiten.iter().enumerate() {
        if x > start && x + b.mm(s.laenge) > start + REIHE {
            x = start;
            y0 = reihe + 12. + 13. + b.mm(bad.decke);
        }
        let (r, t) = wandseite(&mut b, &bad, &verzeichnis, i, pos2(x, y0), x == start);
        x = r + 14. + KETTENABSTAND;
        reihe = reihe.max(t);
        tief = tief.max(t);
    }
    let y = tief + 12.;
    let links = -b.mm(UM);
    let ausbau = [bad.boden_id, bad.decke_id].into_iter().flatten();
    for id in ausbau.chain(bad.seiten.iter().flat_map(|s| &s.bekleidung).map(|x| x.id)) {
        if let Some(a) = verzeichnis.ausbau(id) {
            b.aufbau(a);
        }
    }
    b.angaben.bereich = Some(Bereich::Flaeche { ebene: bad.ort.ix, ring: bad.ort.raum.punkte.clone() });
    let felder = angaben(&b, &bad, &verzeichnis);
    let r = b.felder(pos2(links, y), &bad.ort.label, &felder, 110.);
    if !bad.objekte.is_empty() {
        let zeilen: Vec<Vec<String>> = (0..bad.objekte.len()).map(|i| objektzeile(&b, &bad, i)).collect();
        let kopf = ["Nr.", "Objekt", "Breite × Tiefe", "Oberkante", "Wand", "Achse ab Ecke links", "Trinkwasser", "Abwasser"];
        b.tabelle(pos2(r.right() + 8., y), "Objekte und Anschlüsse", &kopf, &zeilen, 40.);
    }
    Ok(b)
}

/// Kürzel und Name einer Bekleidung, etwa `WB 01 · Installationsvorwand`.
fn kurz(v: &Verzeichnis, id: u32, name: &str) -> String {
    v.ausbau(id).map_or_else(|| name.to_owned(), |a| format!("{} · {name}", a.kuerzel))
}
/// Achse, oder bei einem Objekt in der Ecke seine beiden Kanten.
fn massstellen(t: &Stelle, laenge: f64) -> Vec<f64> {
    match t.achse {
        Some(a) if t.von > ECKE && t.bis < laenge - ECKE => vec![a],
        _ => vec![t.von, t.bis],
    }
}
/// Stationen einer Wandseite: Ecken, Achsen, Eckobjekte, Türen und Fenster.
fn stationen(s: &Wandseite) -> Vec<f64> {
    let mut out = vec![0., s.laenge];
    out.extend(s.stellen.iter().flat_map(|t| massstellen(t, s.laenge)));
    out.extend(s.oeffnungen.iter().flat_map(|o| [o.von, o.bis]));
    out
}

/// Wandstücke, die der Grundriss schneidet, ohne Türen und Fenster.
fn geschlossen(s: &Wandseite) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut x = 0.;
    let mut loecher: Vec<_> = s.oeffnungen.iter().filter(|o| o.unten < SCHNITT && o.oben > SCHNITT).collect();
    loecher.sort_by(|a, b| a.von.total_cmp(&b.von));
    for o in loecher {
        out.push([x, o.von]);
        x = o.bis;
    }
    out.push([x, s.laenge]);
    out.retain(|w| w[1] - w[0] > 1e-6);
    out
}
/// Platz für den Buchstaben der Wand: möglichst mittig, neben Objekten und
/// Öffnungen.
fn freie_stelle(s: &Wandseite) -> f64 {
    let belegt = |x: f64| {
        let drin = |von: f64, bis: f64| x > von - 0.06 && x < bis + 0.06;
        s.stellen.iter().any(|t| drin(t.von, t.bis)) || s.oeffnungen.iter().any(|o| drin(o.von, o.bis))
    };
    let anteile = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.18, 0.82, 0.1, 0.9];
    anteile.into_iter().map(|f| f * s.laenge).find(|x| !belegt(*x)).unwrap_or(s.laenge * 0.5)
}

fn anschluss(b: &mut Blatt, ort: Pos2, abwasser: bool) {
    let fein = b.stift(Stift::Mass);
    b.d.circle(ort, 1.1, if abwasser { TINTE } else { 0xffffff }, 0.);
    b.d.circle(ort, 1.1, TINTE, fein);
    let (key, kurz, text) = if abwasser {
        ("anschluss-aw", "AW", "Anschluss Abwasser, Höhe über OKFF")
    } else {
        ("anschluss-tw", "TW", "Anschluss Trinkwasser, Höhe über OKFF")
    };
    b.symbol(key, text, |d, _, m| {
        d.circle(m, 1.1, if abwasser { TINTE } else { 0xffffff }, 0.);
        d.circle(m, 1.1, TINTE, fein);
    });
    b.abkuerzung(kurz, if abwasser { "Abwasser" } else { "Trinkwasser" });
}

/// Liefert den rechten und den unteren Rand auf dem Papier.
fn grundriss(b: &mut Blatt, v: &Vorlage<'_>, bad: &Bad) -> (f32, f32) {
    let k = b.mm(1.);
    let punkte = &bad.ort.raum.punkte;
    let grenze = |f: fn(f64, f64) -> f64, start: f64| punkte.iter().fold([start; 2], |m, p| [f(m[0], p.x), f(m[1], p.y)]);
    let lo = grenze(f64::min, f64::INFINITY);
    let hi = grenze(f64::max, f64::NEG_INFINITY);
    let ort = move |p: Pt| pos2(k * (p.x - lo[0]) as f32, k * (p.y - lo[1]) as f32);
    let papier = |p: Pt| vec2(p.x as f32, p.y as f32);
    let weit = k * UM as f32;
    b.text(pos2(-weit, -weit - KETTENABSTAND * 2. - 12.), "Grundriss", RAUMNAME, true);

    if let Some(d) = ebenen_doc(v.doc, v.book, bad.ort.ix) {
        let rohbau = Rohbau::lesen(d, v.book);
        let (von, bis) = (lo.map(|x| x - UM), hi.map(|x| x + UM));
        for w in &rohbau.waende {
            let laengs = papier(w.u);
            let schichten: Vec<_> = if w.schichten.is_empty() {
                vec![(w.stoff, &w.voll)]
            } else {
                w.schichten.iter().map(|x| (x.stoff, &x.flaeche)).collect()
            };
            for (stoff, f) in schichten {
                b.flaeche(&ausschnitt(f, von, bis), stoff, laengs, &|p| ort(Pt::new(p[0], p[1])));
            }
        }
    }
    for f in &bad.flaechen {
        let ring: Vec<Pos2> = f.kontur.iter().map(|p| ort(*p)).collect();
        b.ring(&ring, Strichart::Verdeckt, Stift::Mass);
        let m = f.kontur.iter().fold(Pt::default(), |s, p| s + *p) * (1. / f.kontur.len().max(1) as f64);
        b.marke(ort(m), f.mass.as_str(), &format!("flaeche:{}", f.name));
        b.linienart(Strichart::Verdeckt, Stift::Mass, "bewegungsflaeche", "Rand einer Bewegungsfläche");
    }
    for (i, s) in bad.seiten.iter().enumerate() {
        let (u, n) = s.richtung();
        // Vorwand und Belag als Streifen vor der Wandfläche.
        let mut t0 = 0.;
        for x in &s.bekleidung {
            let p = |l: f64, t: f64| s.a + u * l + n * t;
            for [von, bis] in geschlossen(s) {
                let ring = [p(von, t0), p(bis, t0), p(bis, t0 + x.dicke), p(von, t0 + x.dicke)];
                b.flaeche(&aus_kontur(&ring), stoff(x), papier(u), &|p| ort(Pt::new(p[0], p[1])));
            }
            t0 += x.dicke;
        }
        // Buchstabe der Wandseite an ihrer Innenseite.
        let m = ort(s.a + u * freie_stelle(s) + n * (t0 + 0.08));
        let fein = b.stift(Stift::Mass);
        b.d.circle(m, 2.4, 0xffffff, 0.);
        b.d.circle(m, 2.4, TINTE, fein);
        b.fest(m, abwicklung::buchstabe(i));
    }
    for (i, o) in bad.objekte.iter().enumerate() {
        for r in &o.linien {
            b.ring(&r.map(ort), Strichart::Voll, Stift::Mass);
        }
        b.ring(&o.umriss.map(ort), Strichart::Voll, Stift::Ansicht);
        b.marke(ort((o.umriss[0] + o.umriss[2]) * 0.5), format!("{} {}", i + 1, o.art), &format!("objekt:{}", o.id));
    }
    for a in &bad.anschluesse {
        anschluss(b, ort(a.ort), a.abwasser);
    }
    // Außen je Seite eine Kette mit Achsen, bei Bedarf darüber das Ganze.
    for (i, s) in bad.seiten.iter().enumerate() {
        let (u, n) = s.richtung();
        let teile = stationen(s);
        for (j, reihe) in [teile, vec![0., s.laenge]].into_iter().enumerate() {
            if j == 1 && s.stellen.is_empty() && s.oeffnungen.is_empty() {
                continue;
            }
            let null = ort(s.a) - papier(n) * (weit + 8. + KETTENABSTAND * j as f32);
            let hilfe = papier(n) * if j == 0 { weit + 7. } else { 0. };
            b.kette(&Kette::neu(null, papier(u), &reihe, format!("bad:{}:{j}", abwicklung::buchstabe(i))).hilfslinien(vec![hilfe]));
        }
        // Tiefe vor der Vorwand steht im Raum, wo die Leitungen hinter ihr liegen.
        if let Some(vorwand) = s.vorwand() {
            let gegen = bad.ort.raum.punkte.iter().map(|p| dot(*p - s.a, n)).fold(0., f64::max);
            let start = ort(s.a + u * (s.laenge - 0.10));
            b.kette(&Kette::neu(start, papier(n), &[0., vorwand.dicke, gegen], format!("bad:{}:vorwand", abwicklung::buchstabe(i))));
        }
    }
    let mitte = ort(bad.ort.raum.mitte);
    b.hoehenzeichen(Stand::Fertig);
    b.hoehenzeichen(Stand::Roh);
    crate::ausfuehrung::hoehe::bodenkote(&mut b.d, &b.stil, mitte, Some(bad.z + bad.boden), Some(bad.z - bad.zone), "bad:boden");
    let rand = weit + 8. + KETTENABSTAND + 6.;
    let ecke = ort(Pt::new(hi[0], hi[1]));
    (ecke.x + rand, ecke.y + rand)
}
/// Höhe des fertigen Raumbodens über der Rohdecke.
fn bodendicke(bad: &Bad) -> f64 {
    bad.zone + bad.boden
}
/// Baustoff der sichtbaren Schicht. Eine Vorwand mit Hohlraum bleibt leer.
fn stoff(x: &Bekleidung) -> Option<Baustoff> {
    if x.vorwand { None } else { Some(if x.belag { Baustoff::Belag } else { Baustoff::Platte }) }
}

/// Eine Wandseite von innen. `null` ist die linke Ecke auf OK Fertigfußboden.
/// Die erste einer Reihe trägt die Höhenkote. Liefert den rechten und den
/// unteren Rand.
fn wandseite(b: &mut Blatt, bad: &Bad, verzeichnis: &Verzeichnis, nr: usize, null: Pos2, erste: bool) -> (f32, f32) {
    let s = &bad.seiten[nr];
    let k = b.mm(1.);
    let ort = move |x: f64, z: f64| null + vec2(k * x as f32, -k * z as f32);
    let feld = |x: [f64; 2], z: [f64; 2]| [ort(x[0], z[0]), ort(x[1], z[0]), ort(x[1], z[1]), ort(x[0], z[1])];
    let c = abwicklung::buchstabe(nr);
    let key = format!("wand:{c}");
    let belag: Vec<String> = s.bekleidung.iter().map(|x| kurz(verzeichnis, x.id, &x.name)).collect();
    b.ueberschrift(ort(0., bad.decke) - vec2(0., 13.), &format!("Wand {c}"), &belag.join(", "));
    b.ring(&feld([0., s.laenge], [bad.boden, bad.decke]), Strichart::Voll, Stift::Schnitt);
    for x in &s.bekleidung {
        // Oberkante eines halbhohen Belags oder einer halbhohen Vorwand.
        if x.z[1] < bad.decke - 0.005 {
            b.linie(ort(0., x.z[1]), ort(s.laenge, x.z[1]), Strichart::Voll, Stift::Ansicht);
        }
    }
    // Die Vorwand einer Nachbarwand steht an der Ecke im Schnitt.
    let n = bad.seiten.len();
    for (nachbar, links) in [(&bad.seiten[(nr + n - 1) % n], true), (&bad.seiten[(nr + 1) % n], false)] {
        if let Some(w) = nachbar.vorwand() {
            let x = if links { w.dicke } else { s.laenge - w.dicke };
            b.linie(ort(x, w.z[0]), ort(x, w.z[1]), Strichart::Voll, Stift::Schnitt);
            b.linienart(Strichart::Voll, Stift::Schnitt, "vorwand-nachbar", "In der Wandansicht: Vorwand der Nachbarwand");
        }
    }
    for o in &s.oeffnungen {
        b.ring(&feld([o.von, o.bis], [o.unten, o.oben]), Strichart::Voll, Stift::Ansicht);
        b.marke(ort((o.von + o.bis) * 0.5, (o.unten + o.oben) * 0.5), o.nummer.as_str(), &format!("{key}:{}", o.nummer));
    }
    for t in &s.stellen {
        let o = &bad.objekte[t.objekt];
        let z = [o.unten + bad.boden, o.unten + bad.boden + o.mass[2]];
        // Was nur seitlich an die Wand stößt, erscheint gestrichelt.
        let art = if t.achse.is_some() { Strichart::Voll } else { Strichart::Verdeckt };
        b.ring(&feld([t.von, t.bis], z), art, Stift::Ansicht);
        if let Some(a) = t.achse {
            b.linie(ort(a, bad.boden) + vec2(0., 5.), ort(a, z[1]) - vec2(0., 6.), Strichart::Achse, Stift::Mass);
            b.linienart(Strichart::Achse, Stift::Mass, "achse", "Achse eines Sanitärobjekts");
        }
        // Der Name steht rechts neben der Achse, damit sie ihn nicht streicht.
        let name = format!("{} {}", t.objekt + 1, o.art);
        let weg = if t.achse.is_some() { width(&name, ANGABE, false) * 0.5 + 1.2 } else { 0. };
        b.marke(ort((t.von + t.bis) * 0.5, z[0]) + vec2(weg, -3.), name, &format!("{key}:objekt:{}", o.id));
        let oben = ort((t.von + t.bis) * 0.5, z[1]) - vec2(-5., 1.9);
        mass::angabe(&mut b.d, &b.stil, oben, "OK", mm(z[1] - bad.boden), 0., &format!("{key}:ok:{}", o.id), oben);
    }
    for &(i, x) in &s.anschluesse {
        let a = &bad.anschluesse[i];
        let p = ort(x, a.hoehe);
        anschluss(b, p, a.abwasser);
        let wort = if a.abwasser { "AW" } else { "TW" };
        // Trinkwasser steht rechts, Abwasser links. Beide liegen oft übereinander.
        let seite = if a.abwasser { -1. } else { 1. };
        let mitte = p + vec2(seite * 7.6, 0.);
        mass::angabe(&mut b.d, &b.stil, mitte, wort, mm(a.hoehe - bad.boden), 0., &format!("{key}:anschluss:{i}"), p);
    }
    // Kennungen für die Prüfung: Objekte, Öffnungen und Anschlüsse je Wand.
    let teil = |art: u32, i: usize| (nr as u32 + 1) * 10_000 + art * 1000 + i as u32;
    let mut kanten: Vec<(String, f64, u32)> = Vec::new();
    for t in &s.stellen {
        let name = format!("Wand {c}, {}", bad.objekte[t.objekt].art);
        kanten.extend(massstellen(t, s.laenge).into_iter().map(|x| (name.clone(), x, teil(1, t.objekt))));
    }
    for (i, o) in s.oeffnungen.iter().enumerate() {
        kanten.extend([o.von, o.bis].map(|x| (format!("Wand {c}, {}", o.nummer), x, teil(2, i))));
    }
    kanten.extend(s.anschluesse.iter().map(|&(i, x)| (format!("Wand {c}, Anschluss {}", bad.anschluesse[i].name), x, teil(3, i))));
    let teile: Vec<(f64, u32)> = kanten.iter().map(|k| (k.1, k.2)).collect();
    for (was, x, id) in kanten {
        b.zu_messen(was, Pt::new(1., 0.), x, id, ort(x, bad.boden));
    }
    // Waagrecht unter der Wand: Achsen und Öffnungen, darunter Anschlüsse.
    let y = ort(0., bad.boden).y;
    let mut kette = Kette::neu(pos2(null.x, y + 11.), vec2(1., 0.), &stationen(s), format!("{key}:achsen"))
        .hilfslinien(vec![vec2(0., -10.)]);
    for o in &s.oeffnungen {
        kette = kette.hoehe(o.von, o.bis, o.oben - o.unten);
    }
    b.kette_mit(&kette, &teile);
    let mut unten = y + 11.;
    let abweichend = s.anschluesse.iter().any(|(_, x)| !stationen(s).iter().any(|y| (x - y).abs() < 0.0005));
    if abweichend {
        unten += KETTENABSTAND;
        let mut st = vec![0., s.laenge];
        st.extend(s.anschluesse.iter().map(|x| x.1));
        b.kette_mit(&Kette::neu(pos2(null.x, unten), vec2(1., 0.), &st, format!("{key}:anschluesse")), &teile);
        b.text(pos2(ort(s.laenge, 0.).x + 2., unten), "Anschl.", ANGABE, false);
    }
    unten += KETTENABSTAND;
    b.kette(&Kette::neu(pos2(null.x, unten), vec2(1., 0.), &[0., s.laenge], format!("{key}:laenge")));
    // Senkrecht links: Belag und Vorwand, lichte Höhe.
    let mut hoehen = vec![bad.boden, bad.decke];
    hoehen.extend(s.bekleidung.iter().flat_map(|x| x.z).filter(|z| (bad.boden..=bad.decke).contains(z)));
    let hoch = vec2(0., -1.);
    b.kette(&Kette::neu(pos2(null.x - 8., null.y), hoch, &hoehen, format!("{key}:hoehen")).hilfslinien(vec![vec2(7., 0.)]));
    if erste {
        let x = ort(s.laenge, 0.).x + 3.;
        b.kote(pos2(x, y), bad.z + bad.boden, Stand::Fertig, Some(Angabe::Fertigboden), true, true, &format!("{key}:okff"));
    }
    (ort(s.laenge, 0.).x.max(null.x + if erste { k * s.laenge as f32 + 28. } else { 0. }), unten + 4.)
}

fn objektzeile(b: &Blatt, bad: &Bad, i: usize) -> Vec<String> {
    let o = &bad.objekte[i];
    let hoehe = |abwasser: bool| {
        let h: Vec<String> = bad
            .anschluesse
            .iter()
            .filter(|a| a.abwasser == abwasser && a.objekt == Some(i))
            .map(|a| b.mass(a.hoehe - bad.boden))
            .collect();
        if h.is_empty() { super::typen::OFFEN.to_owned() } else { h.join(", ") }
    };
    let wand = bad.seiten.iter().enumerate().find_map(|(k, s)| {
        let t = s.stellen.iter().find(|t| t.objekt == i && t.achse.is_some())?;
        Some((abwicklung::buchstabe(k), t.achse?))
    });
    let (wand, achse) = wand.map_or_else(|| ("frei".to_owned(), "–".to_owned()), |(w, a)| (w, b.mass(a)));
    vec![
        (i + 1).to_string(),
        o.art.to_owned(),
        b.masse([o.mass[0], o.mass[1]]),
        b.mass(o.unten + o.mass[2]),
        wand,
        achse,
        hoehe(false),
        hoehe(true),
    ]
}

fn angaben(b: &Blatt, bad: &Bad, v: &Verzeichnis) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![
        ("Lichte Höhe".into(), b.mass(bad.decke - bad.boden)),
        ("Bodenaufbau ab Rohdecke".into(), b.mass(bodendicke(bad))),
    ];
    let offen = || super::typen::OFFEN.to_owned();
    let flaeche = |id: Option<u32>, name: &Option<String>| Some(kurz(v, id?, name.as_ref()?));
    out.push(("Boden".into(), flaeche(bad.boden_id, &bad.bodenbelag).unwrap_or_else(offen)));
    let decke = flaeche(bad.decke_id, &bad.deckenbekleidung);
    out.push(("Decke".into(), decke.unwrap_or_else(|| "keine Bekleidung eingetragen".into())));
    // Gleiche Bekleidungen mehrerer Wände stehen in einer Zeile.
    let mut arten: Vec<(&Bekleidung, Vec<String>)> = Vec::new();
    for (i, s) in bad.seiten.iter().enumerate() {
        for x in &s.bekleidung {
            match arten.iter_mut().find(|a| a.0.name == x.name && a.0.aufbau == x.aufbau && a.0.z == x.z) {
                Some(a) => a.1.push(abwicklung::buchstabe(i)),
                None => arten.push((x, vec![abwicklung::buchstabe(i)])),
            }
        }
    }
    for (x, waende) in arten {
        let bis = if x.z[1] < bad.decke - 0.005 {
            format!("bis {} über OKFF", b.mass(x.z[1] - bad.boden))
        } else {
            "raumhoch".into()
        };
        let art = if x.vorwand { "Vorwand" } else { "Wandbelag" };
        out.push((format!("{art} an Wand {}", waende.join(", ")), format!("{}, {}, {bis}", kurz(v, x.id, &x.name), b.mass(x.dicke))));
    }
    out.push(("Maße".into(), "waagrecht ab Wandfläche, ohne Vorwand und Belag".into()));
    for f in &bad.flaechen {
        let name = if f.name.is_empty() { "ohne Namen" } else { &f.name };
        out.push(("Bewegungsfläche".into(), format!("{name} · {}", f.mass)));
    }
    out
}
