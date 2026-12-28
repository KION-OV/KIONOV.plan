//! BIM-25 · Die Sollwerte sind von Hand gerechnet, siehe
//! Test/BIM-25/Flachdach.md. Gefälle, Dicken, Regenspende, Leistungen und
//! Mindestmaße sind frei gewählte Prüfwerte ohne Normbezug.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{Ablauf, Aenderung, Attika, Flaeche, Form as Dachform, Kante, Linienart, Teil, FLACH};
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::{Angabe, Quelle};
use eframe::egui::Context;

mod agent; // KI-10
mod bedienung;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
#[track_caller]
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn werte(liste: &[(&str, f64)]) -> Block {
    let mut b = Block::default();
    for (k, wert) in liste {
        let quelle = Quelle { titel: "Synthetischer Prüfwert".into(), stand: "BIM-25".into(), fundstelle: String::new() };
        b.angaben.insert(k.to_string(), Angabe { wert: *wert, quelle });
    }
    b
}
/// Dach über diesem Umriss, Abläufe A, B, C. Mit Attika liegt deren Innenseite
/// 0,25 m hinter dem Umriss.
fn dach_ueber(ring: &[(f64, f64)], ablaeufe: &[(f64, f64)], attika: bool) -> Dach {
    let ring: Vec<Pt> = ring.iter().map(|p| pt(p.0, p.1)).collect();
    let mut kanten = vec![Kante::Giebel; ring.len()];
    kanten[0] = Kante::Traufe;
    let ablauf = |(i, p): (usize, &(f64, f64))| {
        let name = ["A", "B", "C"][i];
        Ablauf { id: format!("ablauf-{name}"), name: format!("Ablauf {name}"), ort: pt(p.0, p.1), durchmesser: None }
    };
    Dach {
        id: "dach-f".into(),
        name: "Dach 1".into(),
        level: "0".into(),
        traufe: 3.,
        ueberstand: 0.,
        typ: "gruendach-platte".into(),
        form: Dachform::Flach,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten, neigung: FLACH, profil: None }],
        gauben: Vec::new(),
        ablaeufe: ablaeufe.iter().enumerate().map(ablauf).collect(),
        flaechen: Vec::new(),
        waende: false,
        attika: attika.then_some(Attika { hoehe: 0.25, breite: 0.25, abdeckung: None }),
        traufholz: Default::default(),
    }
}
/// Dachfläche b × t ab dem Nullpunkt, mit Attika außen herum.
fn rechteck(b: f64, t: f64, ablaeufe: &[(f64, f64)]) -> Dach {
    dach_ueber(&[(-0.25, -0.25), (b + 0.25, -0.25), (b + 0.25, t + 0.25), (-0.25, t + 0.25)], ablaeufe, true)
}
const L_FORM: [(f64, f64); 6] = [(0., 0.), (10., 0.), (10., 4.), (4., 4.), (4., 10.), (0., 10.)];

fn weg(id: &str, art: Wegart, ort: (f64, f64), ueber: f64) -> Notweg {
    Notweg {
        id: id.into(),
        name: format!("Notweg {id}"),
        art,
        ort: pt(ort.0, ort.1),
        breite: if art == Wegart::Ablauf { 100. } else { 400. },
        hoehe: if art == Wegart::Ablauf { 0. } else { 100. },
        ueber,
        angaben: werte(&[("leistung", 2.5), ("druckhoehe", 35.)]),
    }
}
fn angabe(gefaelle: f64, dicke: f64, notwege: Vec<Notweg>) -> Flachdach {
    Flachdach { notwege, angaben: werte(&[("anschluss", 150.), ("spende", 300.)]), ..Flachdach::neu("dach-f", gefaelle, dicke) }
}
fn buch(mut d: Dach, g: Flachdach) -> Book {
    let mut b = Book::default();
    d.level = b.identity.part("storey", 0);
    b.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    b.flachdach.daecher.push(g);
    b
}
fn erg(d: Dach, g: Flachdach) -> Ergebnis {
    let b = buch(d, g);
    auswerten(&b, &b.flachdach.daecher[0]).unwrap()
}
#[track_caller]
fn meldet(e: &Ergebnis, stufe: Stufe, text: &str) {
    assert!(e.meldungen.iter().any(|m| m.stufe == stufe && m.text.contains(text)), "{text}: {:?}", e.meldungen);
}
fn linien(k: &Keil, art: Linienart) -> (usize, f64) {
    let l = k.linien.iter().filter(|l| l.art == art);
    (l.clone().count(), l.map(|l| l.a.dist(l.b)).sum())
}
/// Haus im Beispielprojekt mit L-Dach, Attika und zwei Abläufen.
fn l_haus() -> Dach {
    dach_ueber(&[(0., 0.), (8., 0.), (8., 2.), (12., 2.), (12., 8.), (0., 8.)], &[(2., 4.), (10., 4.)], true)
}
fn plan(d: Dach) -> Box<Plan> {
    plan_in(&Context::default(), d)
}
fn plan_in(c: &Context, mut d: Dach) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.replace(crate::beispiel::haus(), "BIM-25");
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    p
}
fn setzen(p: &mut Plan, g: Flachdach) {
    let mut b = p.book.clone();
    b.flachdach.daecher = vec![g];
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
}
/// Freistehendes Flachdach mit Gefälledämmung neben dem Haus, auch für den
/// Test der 3D-Ansicht.
pub(crate) fn anlage(p: &mut Plan) {
    let mut d = dach_ueber(&[(30., 0.), (36., 0.), (36., 5.), (30., 5.)], &[(33., 2.)], false);
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    let v = Vorgang::Gefaelle { dach: "dach-f".into(), gefaelle: 2., mindestdicke: 80., angaben: Block::default() };
    p.flachdach_setzen(&v).unwrap();
}

/// 10 × 6 m, ein Ablauf in der Mitte, 2 %, 80 mm.
/// V = 60 · 0,08 + 0,02 · 168 = 8,16 m³.
#[test]
fn rechteck_mit_einem_ablauf() {
    let e = erg(rechteck(10., 6., &[(5., 3.)]), angabe(2., 80., vec![]));
    let k = &e.stand.keil;
    near(k.grund, 60., 1e-9);
    near(k.volumen, 8.16, 1e-9);
    near(k.mittlere(), 0.136, 1e-9);
    near(k.kleinste, 0.08, 1e-9);
    near(k.groesste, 0.18, 1e-9);
    near(k.dicke(pt(8., 3.)).unwrap(), 0.14, 1e-9);
    near(k.dicke(pt(5., 0.)).unwrap(), 0.14, 1e-9);
    assert_eq!(k.dicke(pt(11., 3.)), None);
    // Vier Kehlen unter 45° bis zur Längskante, keine Hochlinie.
    let (n, l) = linien(k, Linienart::Kehle);
    assert_eq!((n, k.linien.len()), (4, 4));
    near(l, 4. * 3. * std::f64::consts::SQRT_2, 1e-9);
    for l in &k.linien {
        near((l.zb - l.za).abs() / l.a.dist(l.b), 0.02 / std::f64::consts::SQRT_2, 1e-12);
    }
    assert!(k.stau.is_empty());
    // OK Attika 3 + 0,02 · 6,25 + 0,25 = 3,375 m. Aufbau unten 3 − 0,215 · √1,0004.
    let sohle = 3. - 0.215 * 1.0004_f64.sqrt();
    near(k.sohle, sohle, 1e-9);
    near(e.anschluss.unwrap(), 3.375 - (sohle + 0.005 + 0.18 + 0.01), 1e-9);
    near(e.ueber_abdichtung.unwrap(), e.anschluss.unwrap(), 1e-12);
    meldet(&e, Stufe::Warnung, "Teilfläche Ablauf A hat keinen Notweg");
    assert!(e.anstau().is_none());
}

/// 12 × 6 m, zwei Abläufe, 2 %, 60 mm. V = 72 · 0,06 + 0,02 · 144 = 7,2 m³.
#[test]
fn rechteck_mit_zwei_ablaeufen() {
    let e = erg(rechteck(12., 6., &[(3., 3.), (9., 3.)]), angabe(2., 60., vec![]));
    let k = &e.stand.keil;
    near(k.volumen, 7.2, 1e-9);
    near(k.mittlere(), 0.1, 1e-9);
    near(k.groesste, 0.12, 1e-9);
    near(k.einzug(0), 36., 1e-9);
    near(k.einzug(1), 36., 1e-9);
    near(k.sattel(0, 1).unwrap(), 0.12, 1e-9);
    // Eine waagrechte Hochlinie bei x = 6 m, acht Kehlen.
    let hoch: Vec<_> = k.linien.iter().filter(|l| l.art == Linienart::First).collect();
    assert_eq!(hoch.len(), 1);
    near(hoch[0].a.dist(hoch[0].b), 6., 1e-9);
    assert!((hoch[0].a.x - 6.).abs() < 1e-9 && (hoch[0].b.x - 6.).abs() < 1e-9);
    near(linien(k, Linienart::Kehle).1, 8. * 3. * std::f64::consts::SQRT_2, 1e-9);
}

/// L-Form 64 m², Ablauf im Winkel, 2 %, 100 mm.
/// V = 6,4 + 0,02 · (21,333 + 120 + 120) = 11,6267 m³.
#[test]
fn l_form_mit_einem_ablauf() {
    let e = erg(dach_ueber(&L_FORM, &[(2., 2.)], false), angabe(2., 100., vec![]));
    let k = &e.stand.keil;
    near(k.grund, 64., 1e-9);
    near(k.volumen, 6.4 + 0.02 * (64. / 3. + 240.), 1e-9);
    near(k.groesste, 0.26, 1e-9);
    assert!(k.stau.is_empty());
    // Der Ablauf am Ende eines Schenkels: Zwischen y = 4 und 6 m läuft das
    // Wasser gegen die einspringende Kante.
    let g = angabe(2., 100., vec![]);
    let k = keil::rechnen(&dach_ueber(&L_FORM, &[(8., 2.)], false), &g).unwrap();
    near(k.stau.iter().map(|(a, b)| a.dist(*b)).sum(), 2., 1e-9);
    assert!(k.stau.iter().all(|(a, b)| (a.x - 4.).abs() < 1e-9 && (b.x - 4.).abs() < 1e-9));
    // Mit Attika ist das eine Warnung, ein Ablauf im anderen Schenkel hilft.
    let mit = |o: &[(f64, f64)]| erg(dach_ueber(&L_FORM, o, true), angabe(2., 100., vec![]));
    meldet(&mit(&[(8., 2.)]), Stufe::Warnung, "gegen die Attika");
    assert!(mit(&[(8., 2.), (2., 8.)]).stand.keil.stau.is_empty());
}

/// Unabhängig von der Zerlegung gilt an jedem Punkt die kleinste Dicke aller
/// Abläufe: Mindestdicke + Gefälle × größerer Achsabstand.
#[test]
fn raster_bestaetigt_die_flaechen() {
    let gedreht = |p: (f64, f64)| (p.0 * 0.8 - p.1 * 0.6, p.0 * 0.6 + p.1 * 0.8);
    let rechteck = [(0., 0.), (12., 0.), (12., 7.), (0., 7.)].map(gedreht);
    let faelle = [
        (dach_ueber(&L_FORM, &[(1.5, 8.), (3., 2.), (8.5, 2.)], false), pt(1., 0.)),
        (dach_ueber(&L_FORM, &[(0.7, 0.9), (9., 3.1)], true), pt(1., 0.)),
        (dach_ueber(&rechteck, &[(3., 2.), (9., 2.), (7., 5.5)].map(gedreht), false), pt(0.8, 0.6)),
    ];
    for (d, u) in faelle {
        let k = keil::rechnen(&d, &angabe(1.5, 70., vec![])).unwrap();
        let (mut n, mut summe) = (0, 0.);
        for i in -80..=160 {
            for j in -10..=160 {
                let p = pt(i as f64 * 0.1 + 0.013, j as f64 * 0.1 + 0.027);
                if k.bei(p).1 > 0. {
                    continue;
                }
                let weite = |a: &Ablauf| {
                    let r = p - a.ort;
                    (r.x * u.x + r.y * u.y).abs().max((r.y * u.x - r.x * u.y).abs())
                };
                let soll = 0.07 + 0.015 * d.ablaeufe.iter().map(weite).fold(f64::INFINITY, f64::min);
                near(k.dicke(p).unwrap(), soll, 1e-9);
                n += 1;
                summe += soll;
            }
        }
        // Rasterpunkte ergeben Fläche und Volumen auf ein Prozent genau.
        near(n as f64 * 0.01 / k.grund, 1., 0.01);
        near(summe * 0.01 / k.volumen, 1., 0.01);
        near(k.einzug(0) + k.einzug(1) + k.einzug(2), k.grund, 1e-6);
        assert!(k.flaechen.iter().all(|f: &Flaeche| (f.ebene.steigung().dist(Pt::default()) - 0.015).abs() < 1e-12));
    }
}

/// 10 × 6 m mit einem Ablauf. Überlauf am Rand bei (5 | 0): Dämmung dort
/// 140 mm, 20 mm über der Abdichtung, also 80 mm Anstau am Ablauf.
/// V = 4 · (0,08 · 12 − 0,02 · 28,5) = 1,56 m³ auf 8 × 6 m.
#[test]
fn anstau_bis_zum_ueberlauf() {
    let d = rechteck(10., 6., &[(5., 3.)]);
    let e = erg(d.clone(), angabe(2., 80., vec![weg("eins", Wegart::Ueberlauf, (5., 0.), 20.)]));
    let b = &e.stand.stau.becken[0];
    near(b.anstau, 0.08, 1e-9);
    near(b.wasserflaeche, 48., 1e-9);
    near(b.volumen, 1.56, 1e-9);
    // 60 m² · 300 l/(s·ha) = 1,8 l/s, abgeleitet bei 35 mm Druckhöhe.
    near(b.bedarf.unwrap(), 1.8, 1e-9);
    near(b.leistung.unwrap(), 2.5, 1e-9);
    near(b.betrieb.unwrap(), 0.115, 1e-9);
    assert_eq!(e.anstau().map(|a| (a.0 * 1000.).round()), Some(80.));
    assert!(e.meldungen.is_empty(), "{:?}", e.meldungen);
    // Am hohen Rand bei (10 | 3): 180 + 30 − 80 = 130 mm, das ganze Dach steht
    // unter Wasser. V = 60 · 0,13 − 0,02 · 168 = 4,44 m³.
    let e = erg(d.clone(), angabe(2., 80., vec![weg("ost", Wegart::Ueberlauf, (10., 3.), 30.)]));
    near(e.stand.stau.becken[0].anstau, 0.13, 1e-9);
    near(e.stand.stau.becken[0].volumen, 4.44, 1e-9);
    // Ohne Attika läuft es am tiefsten Rand über: 60 mm, Pyramide 36 · 0,06 / 3.
    let mut frei = dach_ueber(&[(0., 0.), (10., 0.), (10., 6.), (0., 6.)], &[(5., 3.)], false);
    let e = erg(frei.clone(), angabe(2., 80., vec![]));
    near(e.stand.stau.becken[0].anstau, 0.06, 1e-9);
    near(e.stand.stau.becken[0].volumen, 0.72, 1e-9);
    meldet(&e, Stufe::Hinweis, "keine Attika");
    frei.ablaeufe[0].ort = pt(5., 0.);
    near(erg(frei, angabe(2., 80., vec![])).stand.stau.becken[0].volumen, 0., 1e-9);
}

/// 12 × 6 m mit zwei Abläufen und nur einem Notweg.
#[test]
fn wasser_laeuft_ueber_die_hochlinie() {
    let d = rechteck(12., 6., &[(3., 3.), (9., 3.)]);
    // Überlauf im Westen bei 120 + 20 mm, die Hochlinie liegt bei 120 mm. Beide
    // Flächen bilden ein Becken. V = 72 · 0,08 − 0,02 · 144 = 2,88 m³.
    let e = erg(d.clone(), angabe(2., 60., vec![weg("west", Wegart::Ueberlauf, (0., 3.), 20.)]));
    let s = &e.stand.stau;
    assert_eq!((s.becken.len(), s.becken[0].gebiete.clone()), (1, vec![0, 1]));
    near(s.becken[0].anstau, 0.08, 1e-9);
    near(s.becken[0].volumen, 2.88, 1e-9);
    near(s.becken[0].grund, 72., 1e-9);
    meldet(&e, Stufe::Warnung, "Teilfläche Ablauf B hat keinen eigenen Notweg");
    assert_eq!(e.becken_name(&s.becken[0]), "Ablauf A und Ablauf B");
    // Notablauf 1 m neben Ablauf A: 80 + 20 mm. Dort 40 mm Anstau, Pyramide
    // 4 × 4 m. Bei B steigt das Wasser bis zur Hochlinie: 60 mm, 6 × 6 m.
    let e = erg(d.clone(), angabe(2., 60., vec![weg("mitte", Wegart::Ablauf, (4., 3.), 20.)]));
    let s = &e.stand.stau;
    assert_eq!(s.becken.len(), 2);
    near(s.becken[0].anstau, 0.04, 1e-9);
    near(s.becken[0].volumen, 16. * 0.04 / 3., 1e-9);
    near(s.becken[0].grund, 72., 1e-9);
    near(s.becken[0].bedarf.unwrap(), 2.16, 1e-9);
    near(s.becken[1].anstau, 0.06, 1e-9);
    near(s.becken[1].volumen, 0.72, 1e-9);
    near(s.becken[1].grund, 0., 1e-9);
    assert!(s.becken[1].bedarf.is_none());
    let g = angabe(2., 60., vec![weg("mitte", Wegart::Ablauf, (4., 3.), 20.)]);
    assert!(ergebnis::rechenweg(&e, &g, &s.becken[1])[0].contains("Hochlinie zu Ablauf A"));
    // Mit je einem Notweg ist nichts mehr zu beanstanden.
    let zwei = vec![weg("west", Wegart::Ueberlauf, (0., 3.), 20.), weg("ost", Wegart::Ueberlauf, (12., 3.), 20.)];
    let e = erg(d, angabe(2., 60., zwei));
    assert!(e.meldungen.is_empty(), "{:?}", e.meldungen);
    assert_eq!(e.stand.stau.becken.len(), 1);
    near(e.stand.stau.becken[0].leistung.unwrap(), 5., 1e-9);
}

#[test]
fn befunde_zu_attika_und_notweg() {
    let d = rechteck(10., 6., &[(5., 3.)]);
    let mit = |w: Notweg, angaben: &[(&str, f64)]| erg(d.clone(), Flachdach { angaben: werte(angaben), ..angabe(2., 80., vec![w]) });
    let gut = || weg("eins", Wegart::Ueberlauf, (5., 0.), 20.);
    // Anschluss 395 mm.
    let e = mit(gut(), &[("anschluss", 400.), ("spende", 300.)]);
    meldet(&e, Stufe::Warnung, "bleiben 395 mm Anschlusshöhe über dem Belag. Nötig sind nach Eingabe 400 mm");
    // Fehlende Angaben sind offen, nichts wird angenommen.
    let e = mit(Notweg { angaben: Block::default(), ..gut() }, &[]);
    for t in ["Mindestanschlusshöhe fehlt", "Regenspende für den Notweg fehlt", "Abflussleistung fehlt", "Druckhöhe fehlt"] {
        meldet(&e, Stufe::Offen, t);
    }
    assert_eq!(e.offen(), 4);
    let b = &e.stand.stau.becken[0];
    assert!(b.bedarf.is_none() && b.leistung.is_none() && b.betrieb.is_none());
    // 60 m² · 500 = 3 l/s, der Notweg leitet 2,5 l/s ab.
    let e = mit(gut(), &[("anschluss", 150.), ("spende", 500.)]);
    meldet(&e, Stufe::Warnung, "leiten 2,50 l/s ab. Nötig sind 3,00 l/s");
    assert!(e.stand.stau.becken[0].betrieb.is_none());
    let gut_werte = [("anschluss", 150.), ("spende", 300.)];
    let e = mit(Notweg { ueber: 450., ..gut() }, &gut_werte);
    meldet(&e, Stufe::Warnung, "über die Attika, bevor der Notweg wirkt");
    meldet(&e, Stufe::Warnung, "ragt über die Oberkante der Attika");
    meldet(&mit(Notweg { hoehe: 30., ..gut() }, &gut_werte), Stufe::Warnung, "Druckhöhe ist größer");
    let ecke = Notweg { ort: pt(0.1, 0.), ..gut() };
    meldet(&mit(ecke, &gut_werte), Stufe::Warnung, "über das Ende der geraden Attika");
}

#[test]
fn unmoegliche_eingaben_werden_erklaert() {
    let fehler = |d: &Dach, g: &Flachdach| keil::rechnen(d, g).unwrap_err();
    let d = rechteck(10., 6., &[(5., 3.)]);
    let g = angabe(2., 80., vec![]);
    let enthaelt = |f: String, t: &str| assert!(f.contains(t), "{f}");
    enthaelt(fehler(&rechteck(10., 6., &[]), &g), "noch keinen Ablauf");
    enthaelt(fehler(&rechteck(10., 6., &[(5., 3.), (5.01, 3.)]), &g), "an derselben Stelle");
    enthaelt(fehler(&rechteck(10., 6., &[(5., 3.), (10.2, 3.)]), &g), "Ablauf B liegt außerhalb");
    enthaelt(fehler(&d, &angabe(0., 80., vec![])), "Gefälle");
    enthaelt(fehler(&d, &angabe(12., 80., vec![])), "Gefälle");
    enthaelt(fehler(&d, &angabe(2., 0., vec![])), "Mindestdicke");
    let mut steil = d.clone();
    steil.teile[0].neigung = 12.;
    enthaelt(fehler(&steil, &g), "kein Flachdach");
    let mut ziegel = d.clone();
    ziegel.typ = "ziegel-sparren-200".into();
    enthaelt(fehler(&ziegel, &g), "kein Flachdach");
    // Am Rand der Dachfläche ist ein Ablauf möglich.
    assert!(keil::rechnen(&rechteck(10., 6., &[(5., 0.)]), &g).is_ok());
    // Auch mehrere Schichten unter der Dämmung bleiben eben.
    let mut beton = d;
    beton.typ = "gruendach-beton".into();
    let k = keil::rechnen(&beton, &g).unwrap();
    assert_eq!(k.unter, [("Stahlbeton", 0.22), ("Dampfsperre", 0.005)]);
    near(k.unten() - k.sohle, 0.225, 1e-12);
}

#[test]
fn jede_operation_ist_ein_ruecknehmbarer_schritt() {
    let mut p = plan(l_haus());
    let dach = || "dach-f".to_string();
    let start = p.book.flachdach.clone();
    let neu = Vorgang::Notweg { dach: dach(), notweg: Notweg { id: String::new(), name: String::new(), ..weg("x", Wegart::Ueberlauf, (0.6, 4.), 30.) } };
    let e = p.flachdach_setzen(&neu).unwrap_err();
    assert!(e.contains("Zuerst Gefälle"), "{e}");
    let mut staende = vec![start];
    let mut schritt = |p: &mut Plan, v: &Vorgang| {
        let schritte = p.back.len();
        p.flachdach_setzen(v).unwrap();
        assert_eq!(p.back.len(), schritte + 1, "{v:?}");
        staende.push(p.book.flachdach.clone());
    };
    let gefaelle = Vorgang::Gefaelle { dach: dach(), gefaelle: 2., mindestdicke: 80., angaben: werte(&[("anschluss", 150.)]) };
    schritt(&mut p, &gefaelle);
    schritt(&mut p, &neu);
    // Der Überlauf rückt an die Innenseite der Attika.
    let w = p.book.flachdach.daecher[0].notwege[0].clone();
    assert_eq!(w.name, "Notüberlauf 1");
    assert!(w.ort.dist(pt(0.25, 4.)) < 1e-9 && kennung_ok(&w.id));
    schritt(&mut p, &Vorgang::Notweg { dach: dach(), notweg: Notweg { ueber: 50., ..w.clone() } });
    assert_eq!(p.book.flachdach.daecher[0].notwege.len(), 1);
    schritt(&mut p, &Vorgang::NotwegEntfernen { dach: dach(), id: w.id });
    schritt(&mut p, &Vorgang::Entfernen { dach: dach() });
    assert!(p.book.flachdach.is_empty());
    for soll in staende.iter().rev().skip(1) {
        p.history(false);
        assert!(p.book.flachdach == *soll);
    }
    // Ein Vorgang ohne Wirkung, ein ferner Überlauf und ein veralteter
    // Vorschlag ändern nichts.
    let w = p.flachdach_pruefen(&gefaelle).unwrap();
    p.flachdach_setzen(&gefaelle).unwrap();
    assert!(p.flachdach_pruefen(&gefaelle).err().unwrap().contains("ändert nichts"));
    let fern = Vorgang::Notweg { dach: dach(), notweg: weg("fern", Wegart::Ueberlauf, (4., 4.), 30.) };
    assert!(p.flachdach_pruefen(&fern).err().unwrap().contains("mehr als 1 m"));
    p.replace(crate::beispiel::haus(), "Neu");
    assert!(p.flachdach_uebernehmen(w).unwrap_err().contains("inzwischen geändert"));
    // JSON hin und zurück.
    let text = serde_json::to_string(&fern).unwrap();
    assert!(text.contains("\"vorgang\":\"notweg\""), "{text}");
    assert_eq!(serde_json::from_str::<Vorgang>(&text).unwrap(), fern);
}

#[test]
fn projekte_mit_und_ohne_gefaelle() {
    let p = plan(l_haus());
    let ohne = serde_json::to_value(&p.book).unwrap();
    assert!(ohne.get("flachdach").is_none());
    let alt: Book = serde_json::from_value(ohne.clone()).unwrap();
    assert!(alt.flachdach.is_empty());
    assert_eq!(serde_json::to_value(&alt).unwrap(), ohne);
    let mut p = p;
    let g = angabe(2., 80., vec![weg("west", Wegart::Ueberlauf, (0.25, 4.), 30.)]);
    setzen(&mut p, g.clone());
    let neu: Book = serde_json::from_str(&serde_json::to_string(&p.book).unwrap()).unwrap();
    assert_eq!(finden(&neu, "dach-f"), Some(&g));
    // Passt das Dach nicht mehr, meldet es die Dachänderung. Das Projekt bleibt
    // offen und alle Ansichten zeigen wieder den gleichmäßig dicken Aufbau.
    assert_eq!(ersetzte(&p.book).len(), daecher(&p.book)[0].flaechen.len());
    for id in ["ablauf-A", "ablauf-B"] {
        let v = Aenderung::AblaufEntfernen { dach: "dach-f".into(), id: id.into() };
        let text = p.dach_setzen(v).unwrap();
        assert_eq!(text.contains("Flachdachgefälle prüfen") && text.contains("noch keinen Ablauf"), id == "ablauf-B", "{text}");
    }
    assert!(ersetzte(&p.book).is_empty());
    assert!(p.book.flachdach.pruefe().is_ok());
    // Mit dem Dach geht auch die Angabe.
    p.dach_setzen(Aenderung::Loeschen { dach: "dach-f".into() }).unwrap();
    assert!(p.book.flachdach.is_empty());
    p.history(false);
    assert_eq!(p.book.flachdach.daecher.len(), 1);
}

/// BIM-24: Eine Lichtkuppel, im Grundriss 1,2 × 1,2 m bei 8 / 3, unterbricht die
/// Dämmung. Das Gefälle steigt dort nur nach Osten, die Dicke in der Mitte ist
/// 0,08 + 0,02 · 3 = 0,14 m.
/// Grund 60 − 1,44 = 58,56 m², V = 8,16 − 1,44 · 0,14 = 7,9584 m³.
#[test]
fn dacheinbau_unterbricht_die_gefaelledaemmung() {
    let voll = buch(rechteck(10., 6., &[(5., 3.)]), angabe(2., 80., vec![]));
    let w = 1.0004_f64.sqrt();
    let b = crate::dacheinbau::tests::lichtkuppel_in(&voll, "dach-f", pt(8., 3.), 1.2, 1.2 * w);
    let e = auswerten(&b, &b.flachdach.daecher[0]).unwrap();
    near(e.netto.grund, 58.56, 1e-9);
    near(e.netto.volumen, 7.9584, 1e-9);
    near(e.netto.mittlere(), 7.9584 / 58.56, 1e-12);
    near(e.netto.geneigt, 58.56 * w, 1e-9);
    // Der Gefälleplan selbst bleibt gleich.
    near(e.stand.keil.volumen, 8.16, 1e-9);

    let zeilen = mengenzeilen(&b, &b.meta);
    near(zeilen[0].flaeche, 58.56, 1e-9);
    near(zeilen[1].dicke * zeilen[1].flaeche, 7.9584, 1e-9);
    near(zeilen[2].flaeche, 58.56 * w, 1e-9);

    // Schnitt durch die Kuppel: 10 − 1,2 m, keine Lage läuft durch.
    let s = schnitt(&b, pt(-1., 3.), pt(11., 3.));
    near(s.koerper.iter().map(|l| l.x1 - l.x0).sum(), 8.8, 1e-9);
    assert!(s.koerper.iter().chain(&s.lagen).all(|l| l.x1 < 8.4 + 1e-9 || l.x0 > 9.6 - 1e-9));

    // Der Körper mit den Laibungen umschließt genau die Schichten:
    // 58,56 · (0,005 + 0,010) + 7,9584 = 8,8368 m³.
    let d = &daecher(&b)[0];
    let inhalt: f64 = flaechennetz(&b, d, 0.)
        .iter()
        .map(|f| {
            let [p, q, r] = f.points.map(|(p, z)| [p.x, p.y, z]);
            (p[0] * (q[1] * r[2] - q[2] * r[1]) + p[1] * (q[2] * r[0] - q[0] * r[2]) + p[2] * (q[0] * r[1] - q[1] * r[0])) / 6.
        })
        .sum();
    near(inhalt, 58.56 * 0.015 + 7.9584, 1e-6);
}

/// 3D, Schnitt, Mengen und Bericht zeigen dieselbe Dämmung.
#[test]
fn raum_schnitt_mengen_und_bericht() {
    let mut p = plan(rechteck(10., 6., &[(5., 3.)]));
    let volumen = |p: &Plan| p.book.volumes.mesh(&p.book, 0., true).len();
    let vorher = volumen(&p);
    setzen(&mut p, angabe(2., 80., vec![weg("ost", Wegart::Ueberlauf, (10., 3.), 30.)]));
    assert_ne!(volumen(&p), vorher);
    let d = &daecher(&p.book)[0];
    let netz = flaechennetz(&p.book, d, 0.);
    let k = keil::rechnen(d, finden(&p.book, "dach-f").unwrap()).unwrap();
    // Körpervolumen aus den Deckflächen: 60 m² Boden und Decke, die Decke
    // um Dampfsperre, Dämmung und Abdichtung höher.
    let farben = |f: &&crate::baukoerper::Face| f.color[0] < f.color[2] && f.color != [54, 91, 111];
    let inhalt: f64 = netz
        .iter()
        .filter(farben)
        .map(|f| {
            let [a, b, c] = f.points;
            let grund = ((b.0.x - a.0.x) * (c.0.y - a.0.y) - (b.0.y - a.0.y) * (c.0.x - a.0.x)) / 2.;
            grund * ((a.1 + b.1 + c.1) / 3. - k.sohle)
        })
        .sum();
    near(inhalt.abs(), 8.16 + 60. * 0.015, 1e-6);

    // Längsschnitt durch Ablauf und Überlauf.
    let s = schnitt(&p.book, pt(-1., 3.), pt(11., 3.));
    let keile: Vec<_> = s.lagen.iter().filter(|l| l.name == "Gefälledämmung").collect();
    assert_eq!(keile.len(), 2);
    for l in &keile {
        near(l.unten[0], l.unten[1], 1e-12);
    }
    near(keile[0].x1 - keile[0].x0, 5., 1e-9);
    let flaeche: f64 = keile.iter().map(|l| (l.x1 - l.x0) * (l.oben[0] - l.unten[0] + l.oben[1] - l.unten[1]) / 2.).sum();
    near(flaeche, 2. * 5. * 0.13, 1e-9);
    assert_eq!(s.lagen.iter().filter(|l| l.name == "Dampfsperre").count(), 1);
    assert_eq!(s.oeffnungen.len(), 1);
    near(s.oeffnungen[0].x0, 11., 1e-6);
    near(s.oeffnungen[0].oben[0] - s.oeffnungen[0].unten[0], 0.1, 1e-9);
    near(s.oeffnungen[0].unten[0], k.abdichtung(0.21) + crate::baukoerper::dach::wand::hoehe_von(&p.book, 0), 1e-9);

    let zeilen = mengenzeilen(&p.book, &p.book.meta);
    assert_eq!(zeilen.len(), 3);
    near(zeilen[1].dicke * zeilen[1].flaeche, 8.16, 1e-9);
    near(zeilen[2].flaeche, 60. * 1.0004_f64.sqrt(), 1e-9);
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows.len(), 3);
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));

    // Der Bericht nennt Rechenweg und Quelle, das Tragwerk liest den Anstau.
    let f = dateien(&p.book);
    assert_eq!(f[0].0, "Flachdachgefaelle.txt");
    let t = String::from_utf8(f[0].1.clone()).unwrap();
    for text in [
        "80 bis 180 mm, im Mittel 136,0 mm · 8,160 m³",
        "Anstau am Ablauf = 180 Dämmung am Notweg ost + 30 über Abdichtung − 80 am Ablauf = 130 mm",
        "Wassermenge = 60,00 m² benetzte Fläche × 74,0 mm mittlere Tiefe = 4,440 m³",
        "Regenwasser = 300,0 l/(s·ha) × 60,00 m² ÷ 10 000 = 1,80 l/s",
        "Anstau im Betrieb = 130 + 35 Druckhöhe = 165 mm am Ablauf",
        "Synthetischer Prüfwert",
    ] {
        assert!(t.contains(text), "{text}: {t}");
    }
    let a = anstau(&p.book, "dach-f").unwrap();
    assert_eq!((a.len(), a[0].ablaeufe.clone()), (1, vec![("ablauf-A".to_string(), "Ablauf A".to_string())]));
    near(a[0].tiefe, 0.13, 1e-9);
    near(a[0].betrieb.unwrap(), 0.165, 1e-9);
    near(a[0].flaechen.iter().map(|(r, e)| keil::inhalt(r, *e).1).sum(), 4.44, 1e-9);
    assert!(anstautexte(&p.book)[0].contains("bis 130 mm tief, 4,44 m³ auf 60,00 m²"));
    // Ohne Notweg bleibt der Anstau offen.
    setzen(&mut p, angabe(2., 80., vec![]));
    assert!(anstau(&p.book, "dach-f").unwrap_err().contains("hat keinen Notweg"));
    assert!(anstautexte(&p.book)[0].contains("Anstau offen"));
}
