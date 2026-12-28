//! BIM-23 · Abnahme am L-Haus: Flachdach mit Attika und zwei Abläufen. Die
//! Sollwerte sind von Hand gerechnet, siehe Test/BIM-23/Gruendach.md. Lasten,
//! Beiwerte, Streifenbreiten und Mindestmaße sind frei gewählte Prüfwerte ohne
//! Normbezug.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{innen, Ablauf, Aenderung, Attika, Form as Dachform, Kante, Teil, AUF_PLATTE, FLACH, TYPEN};
use crate::regenwasser::{Beiwert, Beleg, Entwaesserung, Fallrohr, Regen, Ziel};
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::{Angabe, Quelle};
use eframe::egui::Context;

mod agent; // KI-10
mod bauteile;
mod bedienung;

/// Wahre Fläche je Grundfläche bei 2 % Gefälle: √(1 + 0,02²).
const SCHRAEG: f64 = 1.000_199_980_004;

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
        let quelle = Quelle { titel: "Synthetischer Prüfwert".into(), stand: "BIM-23".into(), fundstelle: String::new() };
        b.angaben.insert(k.to_string(), Angabe { wert: *wert, quelle });
    }
    b
}
fn ablauf(id: &str, x: f64, y: f64) -> Ablauf {
    Ablauf { id: id.into(), name: format!("Ablauf {id}"), ort: pt(x, y), durchmesser: None }
}
/// L-Haus 12 × 8 m ohne die Ecke 4 × 2 m. Hinter der 0,25 m breiten Attika
/// bleiben 11,5 × 7,5 − 4 × 2 = 78,25 m² Dachfläche, Gefälle 2 % nach Y.
fn l_dach() -> Dach {
    let ring = vec![pt(0., 0.), pt(8., 0.), pt(8., 2.), pt(12., 2.), pt(12., 8.), pt(0., 8.)];
    let mut kanten = vec![Kante::Giebel; 6];
    kanten[0] = Kante::Traufe;
    Dach {
        id: "dach-l".into(),
        name: "Dach 1".into(),
        level: "0".into(),
        traufe: 3.,
        ueberstand: 0.,
        typ: "gruendach-platte".into(),
        form: Dachform::Flach,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten, neigung: FLACH, profil: None }],
        gauben: Vec::new(),
        ablaeufe: vec![ablauf("ab-west", 2., 4.), ablauf("ab-ost", 10., 4.)],
        flaechen: Vec::new(),
        waende: false,
        attika: Some(Attika { hoehe: 0.25, breite: 0.25, abdeckung: None }),
        traufholz: Default::default(),
    }
}
fn feld(id: &str, umriss: &[(f64, f64)]) -> Feld {
    Feld {
        id: id.into(),
        name: format!("Fläche {id}"),
        art: Art::Extensiv,
        umriss: umriss.iter().map(|p| pt(p.0, p.1)).collect(),
        schichten: Schichten { substrat: 100., draen: 25., schutz: 5., ..Default::default() },
        schwellen: None,
        angaben: werte(&[("trocken", 1.2), ("nass", 1.6), ("beiwert", 0.4), ("neigung", 5.), ("substrat", 80.)]),
    }
}
fn kuppel() -> Durchdringung {
    Durchdringung { id: "kuppel".into(), name: "Lichtkuppel".into(), ort: pt(4., 6.), breite: 1., tiefe: 1. }
}
const DACHWERTE: [(&str, f64); 7] = [
    ("rand", 0.5),
    ("ablauf", 0.4),
    ("durchdringung", 0.5),
    ("attika", 0.1),
    ("kies_trocken", 0.8),
    ("kies_nass", 0.9),
    ("kies_beiwert", 0.8),
];
fn begruenung() -> Gruendach {
    Gruendach { dach: "dach-l".into(), felder: vec![feld("gruen", &[])], kies: 50., durchdringungen: vec![kuppel()], rand: None, angaben: werte(&DACHWERTE) }
}
/// 300 l/(s·ha), Dachbeiwert 0,9 und je Ablauf ein Fallrohr.
fn regen() -> Entwaesserung {
    let beleg = || Beleg { quelle: "Synthetischer Prüfwert".into(), stand: "BIM-23".into() };
    let rohr = |id: &str, a: &str| Fallrohr {
        id: id.into(),
        name: format!("Fallrohr {id}"),
        ablaeufe: vec![a.into()],
        ziel: Some(Ziel::Einleitung { name: "Übergabeschacht".into() }),
        masse: Default::default(),
    };
    Entwaesserung {
        revision: 1,
        regen: Some(Regen { spende: 300., dauer: 5., beleg: beleg() }),
        beiwerte: [("dach-l".to_string(), Beiwert { wert: 0.9, typ: "gruendach-platte".into(), beleg: beleg() })].into(),
        fallrohre: vec![rohr("rohr-west", "ab-west"), rohr("rohr-ost", "ab-ost")],
        ..Default::default()
    }
}
fn buch(d: Dach, g: Option<Gruendach>) -> Book {
    let mut b = Book::default();
    let mut d = d;
    d.level = b.identity.part("storey", 0);
    let fit = b.volumes.fit.get_or_insert_with(Default::default);
    fit.daecher.push(d);
    fit.gruendaecher.extend(g);
    b.regenwasser = regen();
    b
}
/// Beispielhaus mit L-Dach, Begrünung und Entwässerung.
fn plan(g: Option<Gruendach>) -> Box<Plan> {
    plan_in(&Context::default(), g)
}
fn plan_in(c: &Context, g: Option<Gruendach>) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.replace(crate::beispiel::haus(), "BIM-23");
    let mut d = l_dach();
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    let mut b = p.book.clone();
    b.volumes.fit.as_mut().unwrap().gruendaecher.extend(g);
    b.regenwasser = regen();
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p
}
/// L-Dach mit Begrünung auf der Dachplatte des Beispielhauses.
pub(crate) fn haus_mit_gruendach() -> Box<Plan> {
    let mut p = plan(Some(begruenung()));
    p.book.house = Some(crate::gebaeude::House::new(&p.doc).unwrap());
    p
}
/// Dasselbe Dach auf dem obersten Geschoss eines anderen Gebäudes.
pub(crate) fn aufsetzen(b: &mut Book) {
    let mut d = l_dach();
    d.level = b.identity.part("storey", b.house.as_ref().unwrap().levels.len() - 1);
    let fit = b.volumes.fit.get_or_insert_with(Default::default);
    fit.daecher.push(d);
    fit.gruendaecher.push(begruenung());
}
fn erg(b: &Book) -> Ergebnis {
    auswerten(b, finden(b, "dach-l").unwrap()).unwrap()
}
fn meldet(e: &Ergebnis, stufe: Stufe, text: &str) -> bool {
    e.meldungen.iter().any(|m| m.stufe == stufe && m.text.contains(text))
}
/// Abfluss je Fallrohr in l/s, West und Ost.
fn abfluss(b: &Book) -> [Option<f64>; 2] {
    let a = crate::regenwasser::auswerten(b, &mut Default::default()).unwrap();
    ["rohr-west", "rohr-ost"].map(|id| a.fallrohre.iter().find(|f| f.id == id).unwrap().abfluss)
}

#[test]
fn flaechen_volumen_last_und_abfluss_von_hand() {
    let b = buch(l_dach(), Some(begruenung()));
    let e = erg(&b);
    // West bis x = 6: 5,25 × 6,5 − 0,8² − 2² = 29,485 m².
    // Ost: 5,25 × 6,5 − 4 × 2 − 0,8² = 25,485 m².
    near(e.gesamt, 78.25, 1e-9);
    near(e.gruen, 29.485 + 25.485, 1e-6);
    near(e.durchdringung, 1., 1e-9);
    near(e.kies, 22.28, 1e-6);
    near(e.rest, 0., 1e-9);
    // Schichten über die geneigte Fläche.
    let f = &e.felder[0];
    let soll = [("Substrat", 5.497), ("Dränschicht", 1.37425), ("Schutzlage", 0.27485)];
    assert_eq!(f.lagen.len(), 3);
    for (l, (name, v)) in f.lagen.iter().zip(soll) {
        assert_eq!(l.name, name);
        near(l.volumen, v * SCHRAEG, 1e-6);
    }
    near(e.kies_volumen, 1.114 * SCHRAEG, 1e-6);
    // 54,97 · 1,2 + 22,28 · 0,8 = 83,788 und 54,97 · 1,6 + 22,28 · 0,9 = 108,004.
    near(e.last(false).unwrap(), 83.788 * SCHRAEG, 1e-5);
    near(e.last(true).unwrap(), 108.004 * SCHRAEG, 1e-5);
    // Höchste Stelle der Begrünung 1 cm unter der höchsten Dachhaut.
    near(f.attika.unwrap(), 0.25 + 0.01 - 0.13 * SCHRAEG, 1e-9);
    near(e.attika.unwrap(), f.attika.unwrap(), 1e-9);
    // Ohne Durchmesser zählt der Streifen ab der Ablaufmitte.
    assert_eq!(e.meldungen.len(), 1, "{:?}", e.meldungen);
    assert!(meldet(&e, Stufe::Hinweis, "2 Abläufe haben keinen Durchmesser"));
    // West (29,485 · 0,4 + 12,64 · 0,8 + 1 · 0,9) · 0,03 = 0,68418 l/s.
    // Ost (25,485 · 0,4 + 9,64 · 0,8) · 0,03 = 0,53718 l/s.
    let [west, ost] = abfluss(&b);
    near(west.unwrap(), 0.68418, 1e-6);
    near(ost.unwrap(), 0.53718, 1e-6);
}

/// Unabhängiges Raster: Kein begrünter Punkt liegt in einem Streifen, jeder
/// andere Punkt ist Kies oder Durchdringung.
#[test]
fn begruenung_reicht_nirgends_in_die_streifen() {
    let e = erg(&buch(l_dach(), Some(begruenung())));
    let aussen = [pt(0.25, 0.25), pt(7.75, 0.25), pt(7.75, 2.25), pt(11.75, 2.25), pt(11.75, 7.75), pt(0.25, 7.75)];
    let abstand = |p: Pt| {
        let kante = |i: usize| {
            let (a, b) = (aussen[i], aussen[(i + 1) % 6]);
            let (r, l) = (b - a, a.dist(b));
            let t = (((p - a).x * r.x + (p - a).y * r.y) / (l * l)).clamp(0., 1.);
            p.dist(a + r * t)
        };
        (0..6).map(kante).fold(f64::MAX, f64::min)
    };
    let quadrat = |p: Pt, m: Pt| (p.x - m.x).abs().max((p.y - m.y).abs());
    let (mut gruen, n) = (0, 0.05);
    for i in 0..230 {
        for j in 0..150 {
            let p = pt(0.25 + (i as f64 + 0.5) * n, 0.25 + (j as f64 + 0.5) * n);
            if !innen(&aussen, p) {
                assert_eq!(e.aufteilung.an(p), None, "{p:?}");
                continue;
            }
            let frei = abstand(p) > 0.5
                && quadrat(p, pt(2., 4.)) > 0.4
                && quadrat(p, pt(10., 4.)) > 0.4
                && quadrat(p, pt(4., 6.)) > 1.;
            match e.aufteilung.an(p).expect("lückenlos") {
                Bereich::Feld(0) => {
                    assert!(frei, "Begrünung im Streifen bei {p:?}");
                    gruen += 1;
                }
                Bereich::Kies => {}
                Bereich::Durchdringung => assert!(quadrat(p, pt(4., 6.)) < 0.5),
                b => panic!("{b:?} bei {p:?}"),
            }
        }
    }
    near(gruen as f64 * n * n, 54.97, 0.3);
}

#[test]
fn verschobener_ablauf_zieht_streifen_und_regenwasser_mit() {
    let mut p = plan(Some(begruenung()));
    near(erg(&p.book).gruen, 54.97, 1e-6);
    p.dach_setzen(Aenderung::Ablauf { dach: "dach-l".into(), ablauf: ablauf("ab-west", 1., 4.) }).unwrap();
    // Grenze jetzt bei x = 5,5. Der Streifen am Ablauf liegt mit 0,15 × 0,8 m
    // im Randstreifen: West 4,75 × 6,5 − 4 − 0,52 = 26,355 m²,
    // Ost 5,75 × 6,5 − 8 − 0,64 = 28,735 m².
    let e = erg(&p.book);
    near(e.gruen, 26.355 + 28.735, 1e-6);
    near(e.gesamt, e.gruen + e.kies + e.durchdringung, 1e-6);
    let [west, ost] = abfluss(&p.book);
    near(west.unwrap(), (26.355 * 0.4 + 12.02 * 0.8 + 0.9) * 0.03, 1e-6);
    near(ost.unwrap(), (28.735 * 0.4 + 10.14 * 0.8) * 0.03, 1e-6);
}

#[test]
fn attika_und_neigung_werden_gemeldet() {
    // Attika 10 cm: 10 + 1 − 13,0026 = −2,0 cm.
    let mut d = l_dach();
    d.attika = Some(Attika { hoehe: 0.1, breite: 0.25, abdeckung: None });
    let e = erg(&buch(d, Some(begruenung())));
    assert!(meldet(&e, Stufe::Warnung, "Der Aufbau überragt die Attika um 2,0 cm"), "{:?}", e.meldungen);
    // Mindestüberstand 15 cm: Begrünung 13,0 cm, der Kies hat 20,0 cm.
    let mut g = begruenung();
    g.angaben.angaben.get_mut("attika").unwrap().wert = 0.15;
    let e = erg(&buch(l_dach(), Some(g)));
    assert!(meldet(&e, Stufe::Warnung, "Die Attika steht nur 13,0 cm über. Nötig sind nach Eingabe 15,0 cm"), "{:?}", e.meldungen);
    assert!(!meldet(&e, Stufe::Warnung, "Kiesstreifen"));
    // Zu steil und zu dünn.
    let mut g = begruenung();
    g.felder[0].angaben = werte(&[("neigung", 1.), ("substrat", 120.)]);
    let e = erg(&buch(l_dach(), Some(g)));
    assert!(meldet(&e, Stufe::Warnung, "mit 1,1° zu steil. Zulässig sind nach Eingabe 1,0°"), "{:?}", e.meldungen);
    assert!(meldet(&e, Stufe::Warnung, "mit 100 mm zu dünn. Nötig sind nach Eingabe 120 mm"));
    // Ein Satteldach mit 35° hat keine Attika.
    let mut d = l_dach();
    d.attika = None;
    d.form = Dachform::Sattel;
    d.umriss = vec![pt(0., 0.), pt(10., 0.), pt(10., 6.), pt(0., 6.)];
    let (t, g) = (Kante::Traufe, Kante::Giebel);
    d.teile = vec![Teil { ring: d.umriss.clone(), kanten: vec![t, g, t, g], neigung: 35., profil: None }];
    d.ablaeufe.clear();
    let mut gruen = begruenung();
    gruen.durchdringungen.clear();
    let e = erg(&buch(d, Some(gruen)));
    assert!(meldet(&e, Stufe::Warnung, "mit 35,0° zu steil"));
    assert!(meldet(&e, Stufe::Offen, "keine Attika"));
    // Der First bleibt begrünt: 9 × 5 m im Grundriss, in der Neigung mehr.
    near(e.gruen, 45., 1e-6);
    near(e.felder[0].dach, 45. / 35f64.to_radians().cos(), 1e-6);
}

#[test]
fn fehlende_angaben_bleiben_offen() {
    let mut g = begruenung();
    g.felder[0].angaben = Block::default();
    g.angaben = werte(&[("rand", 0.5)]);
    let mut b = buch(l_dach(), Some(g));
    let e = erg(&b);
    assert_eq!((e.last(false), e.last(true)), (None, None));
    for text in [
        "Eigenlast trocken fehlt",
        "Eigenlast wassergesättigt fehlt",
        "Abflussbeiwert fehlt",
        "Größte Dachneigung fehlt",
        "Mindestdicke des Substrats fehlt",
        "Streifen um Abläufe: Die Breite fehlt",
        "Streifen um Durchdringungen und Gauben: Die Breite fehlt",
        "Eigenlast Kies trocken fehlt",
        "Abflussbeiwert Kiesstreifen fehlt",
        "Mindestüberstand der Attika fehlt",
    ] {
        assert!(meldet(&e, Stufe::Offen, text), "{text}: {:?}", e.meldungen);
    }
    assert!(!e.meldungen.iter().any(|m| m.stufe == Stufe::Warnung));
    // Ohne Beiwert der Begrünung gibt es keinen Abfluss, auch nicht mit dem
    // Beiwert des Dachs.
    assert_eq!(abfluss(&b), [None, None]);
    // Ohne Begrünung gilt der Dachbeiwert für die ganze Fläche.
    b.volumes.fit.as_mut().unwrap().gruendaecher.clear();
    let [west, ost] = abfluss(&b);
    near(west.unwrap(), 43.125 * 0.9 * 0.03, 1e-9);
    near(ost.unwrap(), 35.125 * 0.9 * 0.03, 1e-9);
}

/// Ganz bedeckt braucht das Dach keinen eigenen Beiwert.
#[test]
fn dachbeiwert_nur_fuer_uebrige_flaeche() {
    let mut g = begruenung();
    let mut b = buch(l_dach(), Some(g.clone()));
    b.regenwasser.beiwerte.clear();
    assert!(crate::regenwasser::begruenung::dachbeiwert_noetig(&b, "dach-l"));
    let [west, ost] = abfluss(&b);
    assert_eq!(west, None, "Die Lichtkuppel braucht den Dachbeiwert");
    near(ost.unwrap(), 0.53718, 1e-6);
    g.durchdringungen.clear();
    b.volumes.fit.as_mut().unwrap().gruendaecher = vec![g];
    assert!(!crate::regenwasser::begruenung::dachbeiwert_noetig(&b, "dach-l"));
    // West ohne Kuppel: 33,485 m² Begrünung und 9,64 m² Kies.
    near(abfluss(&b)[0].unwrap(), (33.485 * 0.4 + 9.64 * 0.8) * 0.03, 1e-6);
}

/// Die Rückhaltung eines Retentionsdachs ist vorhandener Speicher in REG-02.
#[test]
fn retentionsdach_liefert_speicher() {
    use crate::regenwasser::speicher::{auswerten as rechnen, Anlage};
    use crate::trinkwasser::block::Posten;
    let mut g = begruenung();
    g.felder[0].art = Art::Retention;
    g.felder[0].schichten.retention = 40.;
    g.felder[0].angaben.angaben.extend(werte(&[("rueckhaltung", 30.)]).angaben);
    g.felder[0].angaben.wahl.insert(SPEICHERWAHL.0.into(), "getrennt".into());
    let mut b = buch(l_dach(), Some(g));
    // 54,97 m² · 30 l/m²
    near(erg(&b).felder[0].rueckhaltung.unwrap(), 1.6491, 1e-6);
    let mut rueck = werte(&[("drossel", 0.1), ("zuschlag", 1.2)]);
    rueck.posten.push(Posten {
        name: "D 10".into(),
        werte: [("dauer".to_string(), 10.), ("spende".to_string(), 210.)].into(),
        quelle: rueck.angaben["drossel"].quelle.clone(),
    });
    rueck.wahl.insert("ort".into(), "Musterort".into());
    rueck.wahl.insert("haeufigkeit".into(), "Prüfreihe".into());
    rueck.bezug.insert("rohr-west".into());
    b.regenwasser.rueckhaltung = rueck;
    let x = rechnen(&b, Anlage::Rueckhaltung).unwrap();
    // Nur die Fläche am Fallrohr West: 29,485 · 0,03 = 0,88455 m³.
    // Zulauf 22,806 m² · 210 / 10 000 · 600 s = 0,2873556 m³, Ablauf 0,06 m³.
    let v = |k: &str| x.wert(&format!("rueck-bilanz-000.{k}")).unwrap();
    near(v("zulauf"), 0.2873556, 1e-6);
    near(v("ueberlauf"), 0., 1e-9);
    near(v("speicher"), 0.2273556, 1e-6);
    assert!(x.meldungen.iter().any(|m| m.stufe == Stufe::Hinweis && m.text.contains("0,88 m³")), "{:?}", x.meldungen);
    // Enthält der Beiwert die Rückhaltung schon, zählt sie nicht doppelt. Ohne
    // diese Angabe bleibt sie offen.
    for (wahl, stufe, text) in [
        (Some("enthalten"), Stufe::Hinweis, "enthält die Rückhaltung des Dachs schon"),
        (None, Stufe::Offen, "fehlt, ob der Abflussbeiwert die Rückhaltung schon enthält"),
    ] {
        let mut b = b.clone();
        let w = &mut b.volumes.fit.as_mut().unwrap().gruendaecher[0].felder[0].angaben.wahl;
        w.clear();
        w.extend(wahl.map(|t| (SPEICHERWAHL.0.to_string(), t.to_string())));
        let x = rechnen(&b, Anlage::Rueckhaltung).unwrap();
        assert!(x.wert("rueck-bilanz-000.speicher").is_none());
        assert!(x.meldungen.iter().any(|m| m.stufe == stufe && m.text.contains(text)), "{:?}", x.meldungen);
        assert_eq!(meldet(&erg(&b), Stufe::Offen, "Es fehlt, ob der Abflussbeiwert"), wahl.is_none());
    }
    // Extensiv zählt nicht als Speicher.
    let fit = b.volumes.fit.as_mut().unwrap();
    fit.gruendaecher[0].felder[0].art = Art::Extensiv;
    let x = rechnen(&b, Anlage::Rueckhaltung).unwrap();
    assert!(x.wert("rueck-bilanz-000.speicher").is_none());
    // Fehlt die Rückhaltung am Retentionsdach, ist sie offen.
    let fit = b.volumes.fit.as_mut().unwrap();
    fit.gruendaecher[0].felder[0].art = Art::Retention;
    fit.gruendaecher[0].felder[0].angaben.angaben.remove("rueckhaltung");
    let x = rechnen(&b, Anlage::Rueckhaltung).unwrap();
    assert!(x.meldungen.iter().any(|m| m.stufe == Stufe::Offen && m.text.contains("Rückhaltung des Retentionsdachs fehlt")));
}

#[test]
fn eigene_umrisse_und_uebriges_dach() {
    // Intensiv auf 3 × 3 m im Osten, der Rest extensiv.
    let mut g = begruenung();
    let mut i = feld("beet", &[(7., 4.5), (9., 4.5), (9., 6.5), (7., 6.5)]);
    i.art = Art::Intensiv;
    g.felder.push(i);
    let e = erg(&buch(l_dach(), Some(g.clone())));
    near(e.felder[1].grund, 4., 1e-9);
    near(e.felder[0].grund, 54.97 - 4., 1e-6);
    // Ohne die Fläche für das übrige Dach bleibt der Rest frei.
    g.felder.remove(0);
    let e = erg(&buch(l_dach(), Some(g)));
    near(e.gruen, 4., 1e-9);
    near(e.rest, 78.25 - 1. - 4., 1e-6);
    assert!(meldet(&e, Stufe::Hinweis, "73,25 m² Dachfläche sind nicht begrünt"));
}

#[test]
fn jede_operation_ist_ein_ruecknehmbarer_schritt() {
    let mut p = plan(None);
    let start = p.book.clone();
    let dach = || "dach-l".to_string();
    let neu = Feld { id: String::new(), ..feld("x", &[]) };
    let vorgaenge = |id: &str| {
        [
            Vorgang::Angaben { dach: dach(), kies: 50., angaben: werte(&DACHWERTE), rand: None },
            Vorgang::Durchdringung { dach: dach(), durchdringung: kuppel() },
            Vorgang::DurchdringungEntfernen { dach: dach(), id: "kuppel".into() },
            Vorgang::FeldEntfernen { dach: dach(), id: id.into() },
            Vorgang::Entfernen { dach: dach() },
        ]
    };
    p.gruendach_setzen(&Vorgang::Feld { dach: dach(), feld: neu, dachtyp: None }).unwrap();
    let id = finden(&p.book, "dach-l").unwrap().felder[0].id.clone();
    assert!(kennung_ok(&id));
    let mut staende = vec![start.volumes.clone(), p.book.volumes.clone()];
    for v in vorgaenge(&id) {
        let schritte = p.back.len();
        p.gruendach_setzen(&v).unwrap();
        assert_eq!(p.back.len(), schritte + 1, "{v:?}");
        staende.push(p.book.volumes.clone());
    }
    assert!(alle(&p.book).is_empty());
    for soll in staende.iter().rev().skip(1) {
        p.history(false);
        assert!(p.book.volumes == *soll);
    }
    // Ein Vorgang ohne Wirkung und ein veralteter Vorschlag ändern nichts.
    let v = vorgaenge("")[0].clone();
    let w = p.gruendach_pruefen(&v).unwrap();
    p.gruendach_setzen(&v).unwrap();
    assert!(p.gruendach_pruefen(&v).err().unwrap().contains("ändert nichts"));
    p.replace(crate::beispiel::haus(), "Neu");
    assert!(p.gruendach_uebernehmen(w).unwrap_err().contains("inzwischen geändert"));
}

#[test]
fn dachtyp_ohne_doppelte_schichten() {
    let mut p = plan(None);
    p.dach_setzen(Aenderung::Typ { dach: "dach-l".into(), typ: AUF_PLATTE.into() }).unwrap();
    let alt = daecher(&p.book)[0].dachtyp();
    assert!(!geeignet(alt));
    let feld = feld("gruen", &[]);
    let v = |dachtyp: Option<&str>| Vorgang::Feld { dach: "dach-l".into(), feld: feld.clone(), dachtyp: dachtyp.map(Into::into) };
    let e = p.gruendach_setzen(&v(None)).unwrap_err();
    assert!(e.contains("Gründach · auf Dachplatte"), "{e}");
    let schritte = p.back.len();
    p.gruendach_setzen(&v(Some(passender_typ(AUF_PLATTE).key))).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Dachtyp und Begrünung in einem Schritt");
    let neu = daecher(&p.book)[0].dachtyp();
    assert_eq!(neu.key, "gruendach-platte");
    // Kein Beton, kein Kies und kein Substrat im Dachtyp.
    for (name, _) in neu.schichten {
        assert!(!["Beton", "beton", "Kies", "Substrat"].iter().any(|x| name.contains(x)), "{name}");
    }
    p.history(false);
    assert!(alle(&p.book).is_empty());
    assert_eq!(daecher(&p.book)[0].typ, AUF_PLATTE);
    // Wechselt der Dachtyp später, bleibt die Begrünung mit einer Warnung.
    let mut d = l_dach();
    d.typ = AUF_PLATTE.into();
    let e = erg(&buch(d, Some(begruenung())));
    assert!(meldet(&e, Stufe::Warnung, "eigene Deckschicht"));
    assert!(TYPEN.iter().filter(|t| t.key.starts_with("gruendach-") && t.key != "gruendach-extensiv").all(geeignet));
}

#[test]
fn ungueltige_eingaben_werden_abgelehnt() {
    let p = plan(Some(begruenung()));
    let pruefe = |f: Feld| p.gruendach_pruefen(&Vorgang::Feld { dach: "dach-l".into(), feld: f, dachtyp: None }).err().unwrap();
    assert!(pruefe(feld("zweite", &[])).contains("Nur eine Fläche"));
    let mut f = feld("gruen", &[]);
    f.angaben = werte(&[("trocken", 2.), ("nass", 1.)]);
    assert!(pruefe(f).contains("trockene Eigenlast"));
    let mut f = feld("gruen", &[]);
    f.schichten.substrat = 0.;
    assert!(pruefe(f).contains("Substrats fehlt"));
    // Zwei Umrisse über 1 × 2 m.
    let mut g = begruenung();
    g.felder = vec![feld("eins", &[(2., 5.), (5., 5.), (5., 7.), (2., 7.)])];
    let p = plan(Some(g));
    let v = Vorgang::Feld { dach: "dach-l".into(), feld: feld("zwei", &[(4., 5.), (6., 5.), (6., 7.), (4., 7.)]), dachtyp: None };
    let e = p.gruendach_pruefen(&v).err().unwrap();
    assert!(e.contains("überdecken sich um 2,00 m²"), "{e}");
}

#[test]
fn projekte_mit_und_ohne_begruenung() {
    // Ohne Begrünung steht nichts Neues in der Datei.
    let ohne = serde_json::to_value(plan(None).book.clone()).unwrap();
    assert!(!ohne.to_string().contains("gruendaecher"));
    let alt: Book = serde_json::from_value(ohne).unwrap();
    assert!(alle(&alt).is_empty());
    let p = plan(Some(begruenung()));
    let text = serde_json::to_string(&p.book).unwrap();
    let neu: Book = serde_json::from_str(&text).unwrap();
    assert_eq!(finden(&neu, "dach-l"), Some(&begruenung()));
    // Mit dem Dach geht auch die Begrünung, ohne Dach ist sie ungültig.
    let mut p = p;
    p.dach_setzen(Aenderung::Loeschen { dach: "dach-l".into() }).unwrap();
    assert!(alle(&p.book).is_empty());
    p.history(false);
    assert_eq!(alle(&p.book).len(), 1);
    assert!(pruefen(&[begruenung()], &[]).is_err());
}

/// Das Ausgabepaket nennt die Eigenlast mit ihrer Quelle.
#[test]
fn ausgabepaket_mit_last_und_quelle() {
    assert!(dateien(&buch(l_dach(), None)).is_empty());
    let f = dateien(&buch(l_dach(), Some(begruenung())));
    assert_eq!(f[0].0, "Gruendach.txt");
    let t = String::from_utf8(f[0].1.clone()).unwrap();
    for text in ["wassergesättigt 108,03 kN", "Fläche gruen · Eigenlast wassergesättigt", "Synthetischer Prüfwert", "Attika über Aufbau · 13,0 cm"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

/// 3D, Schnitt und Mengen zeigen denselben Aufbau wie die Auswertung.
#[test]
fn raum_schnitt_und_mengen() {
    let p = plan(Some(begruenung()));
    let d = &daecher(&p.book)[0];
    let netz = flaechennetz(&p.book, alle(&p.book), d, 0.);
    // Deckflächen über dem Grundriss, senkrechte Flächen zählen nicht.
    let grund = |f: &crate::baukoerper::Face| {
        let [a, b, c] = f.points.map(|x| x.0);
        ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() / 2.
    };
    let summe: f64 = netz.iter().map(grund).sum();
    near(summe, 77.25, 1e-5);
    let hoch = netz.iter().flat_map(|f| f.points.map(|x| x.1)).fold(f64::MIN, f64::max);
    // Dachhaut an der Traufe 3,00 m, 7,25 m Abstand ab der Wandflucht.
    let oben = d.attika_oben().unwrap();
    near(oben - hoch, 0.12997, 1e-4);

    // Schnitt bei y = 4: Kies, Begrünung, Ablauf West, Begrünung, Ablauf Ost.
    let lagen = schnitt(&p.book, pt(-1., 4.), pt(13., 4.));
    let laenge = |name: &str| lagen.iter().filter(|l| l.name == name).map(|l| l.x1 - l.x0).sum::<f64>();
    near(laenge("Substrat"), 10.5 - 1.6, 1e-6);
    near(laenge("Dränschicht"), 10.5 - 1.6, 1e-6);
    near(laenge("Kies"), 1. + 1.6, 1e-6);
    assert_eq!(lagen.iter().filter(|l| l.name == "Substrat").count(), 3);

    let e = erg(&p.book);
    let zeilen = mengenzeilen(&p.book, &p.book.meta);
    assert_eq!(zeilen.len(), 4);
    near(zeilen[0].dicke * zeilen[0].flaeche, e.felder[0].lagen[0].volumen, 1e-9);
    near(zeilen[3].dicke * zeilen[3].flaeche, e.kies_volumen, 1e-9);
}

/// BIM-24, BIM-26: Eine Lichtkuppel aus den Dacheinbauten zählt wie die eigene
/// Durchdringung an derselben Stelle. Ein Wartungsweg bleibt ohne Begrünung.
#[test]
fn dacheinbau_und_wartungsweg_sind_ausgeschnitten() {
    let eigen = erg(&buch(l_dach(), Some(begruenung())));
    let mut g = begruenung();
    g.durchdringungen.clear();
    let leer = buch(l_dach(), Some(g.clone()));
    assert!(erg(&leer).gruen > eigen.gruen + 1.);
    // Die Länge zählt in der Dachneigung, im Grundriss bleibt genau 1 m.
    let b = crate::dacheinbau::tests::lichtkuppel_in(&leer, "dach-l", pt(4., 6.), 1., SCHRAEG);
    let e = erg(&b);
    near(e.gruen, 54.97, 1e-6);
    near(e.durchdringung, 1., 1e-6);
    near(e.kies, eigen.kies, 1e-6);
    // Wie im Handbeispiel bleibt nur der Hinweis zu den Abläufen.
    assert_eq!(e.meldungen.len(), 1, "{:?}", e.meldungen);
    assert!(meldet(&e, Stufe::Hinweis, "2 Abläufe haben keinen Durchmesser"));
    // Ohne Breite des Streifens ist die Fläche vorläufig.
    let mut ohne = b.clone();
    ohne.volumes.fit.as_mut().unwrap().gruendaecher[0].angaben.angaben.remove("durchdringung");
    assert!(meldet(&erg(&ohne), Stufe::Offen, "Durchdringungen"), "{:?}", erg(&ohne).meldungen);

    // Weg 3 m lang und 0,6 m breit, quer zum Gefälle im Grundriss 0,6 / 1,0002.
    let b = crate::dachsicherheit::tests::weg_in(&b, "dach-l", 0.6, &[(5.5, 6.), (8.5, 6.)]);
    let e = erg(&b);
    let weg = 3. * 0.6 / SCHRAEG;
    near(e.gruen, 54.97 - weg, 1e-6);
    near(e.rest, weg, 1e-6);
    near(e.gesamt, e.gruen + e.kies + e.durchdringung + e.rest, 1e-6);
    assert!(meldet(&e, Stufe::Hinweis, "1,80 m² bleiben für Wartungswege"), "{:?}", e.meldungen);
    assert_eq!(e.meldungen.len(), 2, "{:?}", e.meldungen);
}
