//! BAA-03 · Stufenloser Weg am Prüfhaus der Wegsuche. Nur synthetische
//! Maße und Grenzwerte. Bericht: Plan-Rust/Test/BAA-03/Stufenloser-Weg.md
//!
//! Eingang ist Tür 21 bei (0 | 1,5). Die Treppe in Raum B führt von (8 | 1)
//! im EG nach (5 | 1) im 1. OG.
use super::stufenlos::{anlagenschritt, wegschritt, wegstand, Wegstand, Zielbefund, VERFAHREN};
use super::tests::{frei, QUADRAT};
use super::wege::{Anlagenangabe, Anlagenart, Groesse, Haltangabe, Wegauftrag};
use super::Quelle;
use crate::app::Plan;
use crate::brandschutz::tisch::Tisch;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::rechnung::reproduziere;
use crate::stuetze::{Kante, Querschnitt, Stuetze};
use crate::wegsuche::grenzwert::Urteil;
use crate::wegsuche::tests::{angabe, haus_mit_treppe, nah, profil_waehlen, pt, zeichnung};
use crate::wegsuche::{ebenenname, raeume, Raum};
use eframe::egui::{Context, Key};

fn plan((doc, mut book): (Doc, Book)) -> Box<Plan> {
    profil_waehlen(&mut book, "1");
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "BAA-03 Prüfhaus");
    p
}
fn haus() -> Box<Plan> {
    plan(haus_mit_treppe())
}
fn tu(p: &mut Plan, a: Wegauftrag) {
    a.ausfuehren(p).unwrap();
}
/// Raum A liegt links von x = 4, Raum B rechts.
fn raum(p: &Plan, ebene: usize, links: bool) -> Raum {
    raeume(&p.doc, &p.book)
        .into_iter()
        .find(|r| r.ebene == ebene && (r.mitte.x < 4.) == links)
        .unwrap()
}
fn kennzeichnen(p: &mut Plan, ebene: usize, links: bool) {
    tu(p, Wegauftrag::EingangSetzen { tuer: 21 });
    let raum = raum(p, ebene, links).key;
    tu(p, Wegauftrag::RaumKennzeichnen { raum });
}
fn grenze(p: &mut Plan, groesse: Groesse, wert: f64) {
    let angabe = angabe(wert);
    tu(p, Wegauftrag::GrenzwertSetzen { groesse, angabe });
}
fn innentuer(p: &mut Plan, id: u32) {
    let bauart = "tuer_innen".to_string();
    crate::oeffnung::Auftrag::Bauart { id, bauart }
        .ausfuehren(p)
        .unwrap();
}
fn anlage(art: Anlagenart, unten: Pt, oben: Pt, breite: f64, lauf: Option<f64>) -> Anlagenangabe {
    let halt = |ebene, ort| Haltangabe { ebene, ort };
    Anlagenangabe {
        art,
        name: String::new(),
        halte: vec![halt(0, unten), halt(1, oben)],
        breite,
        lauf,
        quelle: Quelle {
            beleg: "Synthetisches Datenblatt".into(),
            stand: "Fassung A".into(),
        },
    }
}
fn aufzug(p: &mut Plan) {
    let ort = pt(9., 5.);
    let angabe = anlage(Anlagenart::Aufzug, ort, ort, 0.9, None);
    tu(p, Wegauftrag::AnlageAnlegen { angabe });
}
fn stand(p: &Plan) -> Wegstand {
    wegstand(&p.doc, &p.book).unwrap()
}
fn einer(s: &Wegstand) -> &Zielbefund {
    assert_eq!(s.befunde.len(), 1);
    &s.befunde[0]
}
fn offen(b: &Zielbefund) -> &str {
    match &b.urteil {
        Urteil::Offen(t) => t,
        u => panic!("Offen erwartet, ist {u:?}"),
    }
}
fn stuetze_in_der_tuer(p: &mut Plan) {
    // Steht im Raum B bündig vor Tür 11: x 4,10 bis 4,40, y 2,90 bis 4,10.
    let s = Stuetze {
        id: 4,
        ebene: 0,
        fuss: pt(4.25, 3.5),
        querschnitt: Querschnitt::Rechteck {
            breite: 0.3,
            tiefe: 1.2,
        },
        drehung: 0.,
        unten: Kante::GESCHOSS,
        oben: Kante::DECKE,
        stoff: "Test".into(),
        typ: "Test".into(),
    };
    p.book.tragwerk.stuetzen.insert(4, s);
}

/// Abnahme: Der Weg zum Nutzungspunkt im Obergeschoss endet am Antritt der
/// Treppe. Mit einem Aufzug ist er durchgängig.
/// Von Hand: √(9² + 3,5²) im EG und √(1² + 3²) im OG von (9 | 5) nach (8 | 2).
#[test]
fn abnahme_unterbrochene_route_bis_zum_nutzungspunkt() {
    let mut p = haus();
    kennzeichnen(&mut p, 1, false);
    let angaben = frei(QUADRAT, 8., 2.);
    super::Auftrag::Anlegen { ebene: 1, angaben }
        .ausfuehren(&mut p)
        .unwrap();
    let s = stand(&p);
    let b = einer(&s);
    assert_eq!(b.nutzung, "BF-01");
    assert!(!b.erreicht);
    let u = b.stellen.last().unwrap();
    assert_eq!(u.ebene, 0);
    nah(u.ort.dist(pt(8., 1.)), 0., "Antritt der Treppe");
    assert!(u.grund.contains("fehlt eine Rampe oder ein Aufzug"));
    assert!(matches!(&b.urteil, Urteil::Abweichung(t) if *t == u.grund));
    // Der gezeigte Weg führt vom Eingang genau bis zu dieser Stelle.
    let w = b.weg.as_ref().unwrap();
    assert_eq!(w.tueren, [21, 11]);
    nah(w.punkte.last().unwrap().ort.dist(u.ort), 0., "Wegende");

    aufzug(&mut p);
    let s = stand(&p);
    let b = einer(&s);
    assert!(b.erreicht && b.stellen.is_empty(), "{:?}", b.stellen);
    let soll = 9_f64.hypot(3.5) + 1_f64.hypot(3.);
    nah(b.weg.as_ref().unwrap().laenge, soll, "Weg über den Aufzug");
    let name = wegschritt(&b.key);
    nah(
        s.rechnung.wert(&format!("{name}.laenge")).unwrap(),
        soll,
        "Rechenstand",
    );
    let lauf = s.rechnung.ergebnisse[&name].gueltig().unwrap();
    assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
    // Ohne Grenzwerte und Türausstattung bleibt das Urteil offen.
    assert!(offen(b).contains("Lichte Türbreite"));
    assert!(offen(b).contains("lichte Breite fehlt an Tür #21, #11"));
}

/// Türen licht 0,92 m, Aufzugtür 0,90 m.
#[test]
fn grenzfall_der_breiten_und_reihenfolge_der_stellen() {
    let mut p = haus();
    kennzeichnen(&mut p, 1, false);
    aufzug(&mut p);
    innentuer(&mut p, 21);
    innentuer(&mut p, 11);
    grenze(&mut p, Groesse::Durchgangsbreite, 1.);
    grenze(&mut p, Groesse::Tuerbreite, 0.9);
    assert_eq!(einer(&stand(&p)).urteil, Urteil::Eingehalten);
    // 0,91 m: Nur der Aufzug ist zu schmal.
    grenze(&mut p, Groesse::Tuerbreite, 0.91);
    let s = stand(&p);
    let b = einer(&s);
    assert_eq!(b.stellen.len(), 1);
    assert!(b.stellen[0].grund.starts_with("Aufzug 1: Breite 0,900 m"));
    nah(b.stellen[0].ort.dist(pt(9., 5.)), 0., "Ort des Aufzugs");
    // 0,93 m: Alle drei Stellen in Laufrichtung, die erste gibt den Grund.
    grenze(&mut p, Groesse::Tuerbreite, 0.93);
    let s = stand(&p);
    let b = einer(&s);
    let anfang: Vec<&str> = b
        .stellen
        .iter()
        .map(|u| u.grund.split(':').next().unwrap())
        .collect();
    assert_eq!(anfang, ["Tür #21 in EG", "Tür #11 in EG", "Aufzug 1"]);
    nah(b.stellen[0].ort.dist(pt(0., 1.5)), 0., "Mitte von Tür 21");
    assert_eq!(b.urteil, Urteil::Abweichung(b.stellen[0].grund.clone()));
}

/// Der Grenzwert für Durchgänge gilt nicht für Türen und umgekehrt.
#[test]
fn tuer_und_durchgang_haben_eigene_grenzwerte() {
    let mut p = plan((zeichnung(), Book::default()));
    kennzeichnen(&mut p, 0, false);
    innentuer(&mut p, 21);
    innentuer(&mut p, 11);
    grenze(&mut p, Groesse::Tuerbreite, 0.9);
    grenze(&mut p, Groesse::Durchgangsbreite, 1.4);
    assert_eq!(einer(&stand(&p)).urteil, Urteil::Eingehalten);
}

/// Unabhängige Gegenprobe zur versperrten Tür: Flutung auf einem Raster von
/// 5 cm, das nur die Rohmaße kennt.
#[test]
fn verstellte_tuer_wird_verortet_mit_gegenprobe() {
    let mut p = plan((zeichnung(), Book::default()));
    kennzeichnen(&mut p, 0, false);
    assert!(einer(&stand(&p)).erreicht);
    stuetze_in_der_tuer(&mut p);
    let s = stand(&p);
    let b = einer(&s);
    assert!(!b.erreicht);
    let u = b.stellen.last().unwrap();
    assert!((u.ort.x - 4.1).abs() < 1e-3, "{u:?}");
    assert!((3. ..=4.).contains(&u.ort.y));
    assert!(u.grund.contains(&p.book.tragwerk.stuetzen[&4].kennung()));

    // Zellmitten bei 0,025 + 0,05 · n.
    let flutung = |mit_stuetze: bool| -> Vec<(f64, f64)> {
        let mitte = |n: i32| 0.025 + 0.05 * f64::from(n);
        let frei = |i: i32, j: i32| {
            let (x, y) = (mitte(i), mitte(j));
            let innen = y > 0.1 && y < 5.9;
            let raum = innen && (x > 0.1 && x < 3.9 || x > 4.1 && x < 9.9);
            let tuer = x > 3.8 && x < 4.2 && y > 3. && y < 4.;
            let stuetze = x > 4.1 && x < 4.4 && y > 2.9 && y < 4.1;
            (raum || tuer) && !(mit_stuetze && stuetze)
        };
        let mut offen = vec![(10, 30)];
        let mut da = std::collections::BTreeSet::from([(10, 30)]);
        while let Some((i, j)) = offen.pop() {
            for q in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
                if frei(q.0, q.1) && da.insert(q) {
                    offen.push(q);
                }
            }
        }
        da.into_iter().map(|(i, j)| (mitte(i), mitte(j))).collect()
    };
    let weit = |zellen: &[(f64, f64)]| zellen.iter().map(|z| z.0).fold(0., f64::max);
    assert!(weit(&flutung(false)) > 9.8);
    let ende = weit(&flutung(true));
    assert!((ende - u.ort.x).abs() <= 0.05, "Flutung endet bei {ende}");
}

/// Fußboden in A 4,5 cm höher als in B.
#[test]
fn hoehenunterschied_an_einer_tuer_ist_eine_stufe() {
    use crate::ausbau::{Auftrag, Ort};
    let mut p = plan((zeichnung(), Book::default()));
    kennzeichnen(&mut p, 0, false);
    let a = Auftrag::Anlegen {
        ebene: 0,
        typ: "FB-04".into(),
        ort: Ort::Raum { punkt: pt(2., 3.) },
        waende: vec![],
    };
    p.book.ausbau = a.anwenden(&p.doc, &p.book).unwrap().0;
    let s = stand(&p);
    assert!(offen(einer(&s)).contains("Höhenunterschied an Türen"));
    grenze(&mut p, Groesse::Stufenhoehe, 0.045);
    assert!(einer(&stand(&p)).stellen.is_empty());
    grenze(&mut p, Groesse::Stufenhoehe, 0.044);
    let s = stand(&p);
    let u = &einer(&s).stellen[0];
    assert!(u
        .grund
        .contains("Tür #11 in EG: Höhenunterschied 0,045 m, höchstens 0,044 m"));
    nah(u.ort.dist(pt(4., 3.5)), 0., "Mitte von Tür 11");
}

/// Steigung von Hand: Geschosshöhe geteilt durch 50 m Lauflänge.
#[test]
fn rampe_mit_steigung_im_grenzfall() {
    let mut p = haus();
    kennzeichnen(&mut p, 1, false);
    let angabe = anlage(Anlagenart::Rampe, pt(9., 5.), pt(9., 3.), 1.5, Some(50.));
    tu(&mut p, Wegauftrag::AnlageAnlegen { angabe });
    let h = p.book.house.as_ref().unwrap();
    let hoehe = h.z(1) - h.z(0);
    let s = stand(&p);
    assert!(offen(einer(&s)).contains("Rampensteigung"));
    let steigung = format!("{}.steigung", anlagenschritt(1));
    nah(s.rechnung.wert(&steigung).unwrap(), hoehe / 50., "Steigung");
    let ueber = s.netz.verbindungen.last().unwrap();
    nah(ueber.laenge, 50_f64.hypot(hoehe), "schräge Länge");
    grenze(&mut p, Groesse::Rampensteigung, hoehe / 50.);
    assert!(einer(&stand(&p)).stellen.is_empty());
    grenze(&mut p, Groesse::Rampensteigung, hoehe / 50. - 0.001);
    let s = stand(&p);
    assert!(einer(&s).stellen[0].grund.starts_with("Rampe 1: Steigung"));
}

#[test]
fn fehlende_angaben_und_entfallene_bauteile() {
    let mut p = haus();
    let raum_oben = raum(&p, 1, false).key;
    let a = Wegauftrag::RaumKennzeichnen { raum: raum_oben };
    tu(&mut p, a);
    assert!(offen(einer(&stand(&p))).contains("kein Eingang"));
    let innen = Wegauftrag::EingangSetzen { tuer: 11 };
    assert!(innen
        .anwenden(&p.doc, &p.book)
        .unwrap_err()
        .contains("Freie"));

    let ort = pt(9., 5.);
    let gut = anlage(Anlagenart::Aufzug, ort, ort, 0.9, None);
    let mut ohne_quelle = gut.clone();
    ohne_quelle.quelle.stand.clear();
    let mut ein_halt = gut.clone();
    ein_halt.halte.pop();
    let mut kein_mass = gut.clone();
    kein_mass.breite = f64::NAN;
    let mut ohne_lauf = gut;
    ohne_lauf.art = Anlagenart::Rampe;
    for (angabe, grund) in [
        (ohne_quelle, "Quelle"),
        (ein_halt, "mindestens zwei"),
        (kein_mass, "Türbreite"),
        (ohne_lauf, "Länge der Läufe"),
    ] {
        assert!(angabe.binden(&p.book).unwrap_err().contains(grund));
    }

    // Ein Halt auf einem entfallenen Geschoss verbindet nichts mehr.
    tu(&mut p, Wegauftrag::EingangSetzen { tuer: 21 });
    aufzug(&mut p);
    assert!(einer(&stand(&p)).erreicht);
    let a = p.book.barrierefrei.wege.anlagen.get_mut(&1).unwrap();
    a.halte[1].geschoss = "entfallen".into();
    let s = stand(&p);
    assert!(!einer(&s).erreicht);
    assert!(s.hinweise.iter().any(|h| h.contains("entfernten")));
}

#[test]
fn veralten_ruecknahme_speichern_und_alte_projekte() {
    let mut p = haus();
    kennzeichnen(&mut p, 1, false);
    assert!(!einer(&p.stufenlos_stand().unwrap()).erreicht);
    let text = r#"{"auftrag":"anlage_anlegen","angabe":{"art":"aufzug","name":"Nord",
        "halte":[{"ebene":0,"ort":{"x":9.0,"y":5.0}},{"ebene":1,"ort":{"x":9.0,"y":5.0}}],
        "breite":0.9,"quelle":{"beleg":"Synthetisches Datenblatt","stand":"A"}}}"#;
    tu(&mut p, Wegauftrag::aus_json(text).unwrap());
    assert!(einer(&p.stufenlos_stand().unwrap()).erreicht);
    p.history(false);
    assert!(!einer(&p.stufenlos_stand().unwrap()).erreicht);
    p.history(true);

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.barrierefrei, p.book.barrierefrei);
    let (neu, alt) = (wegstand(&doc, &book).unwrap(), stand(&p));
    let (neu, alt) = (einer(&neu), einer(&alt));
    assert!(neu.erreicht && neu.key == alt.key);
    let laenge = |b: &Zielbefund| b.weg.as_ref().unwrap().laenge;
    nah(laenge(neu), laenge(alt), "Weg nach dem Laden");
    // Ohne Angaben steht nichts davon in der Datei.
    let leer = serde_json::to_value(super::wege::Wege::default()).unwrap();
    assert_eq!(leer, serde_json::json!({}));
}

/// Eingang und Raum ankreuzen, Unterbrechung im Plan sehen, Aufzug mit
/// Rechtsklick anschließen und eintragen.
#[test]
fn bedienung_vom_eingang_bis_zum_aufzug() {
    let mut t = Tisch::neu(|c| {
        let (doc, book) = haus_mit_treppe();
        let mut p = Box::new(Plan::new(c));
        p.load_project(doc, book, "BAA-03 Bedientest");
        p
    });
    let oben = raum(&t.p, 1, false);
    let titel = format!("{} · {}", oben.label, ebenenname(&t.p.book, 1));
    t.p.run_entry_action(crate::einstieg::Action::Bewegungsflaechen);
    t.klick("Stufenloser Weg");
    t.anker("Eingänge");
    t.waehle("Eingang #21 · EG");
    t.waehle(&titel);
    let w = &t.p.book.barrierefrei.wege;
    assert!(w.eingaenge.contains(&21) && w.ziele.contains_key(&oben.key));
    t.rollen("bis hinter die Raumtür");
    t.klick("bis hinter die Raumtür");
    t.rollen("fehlt eine Rampe oder ein Aufzug");
    assert!(t.texte().iter().any(|(x, _)| x == "Unterbrechung"));

    t.rechts(pt(9., 2.));
    t.klick("Rampe oder Aufzug hier anschließen …");
    t.waehle("Hält in allen Geschossen hier");
    t.tippen("Lichte Türbreite in m", "0,9");
    t.tippen("Datenblatt oder Planung", "Synthetisches Datenblatt");
    t.tippen("Fassung der Quelle", "Fassung A");
    t.waehle("Aufzug eintragen");
    let a = &t.p.book.barrierefrei.wege.anlagen[&1];
    assert_eq!((a.halte.len(), a.breite), (2, 0.9));
    assert!(einer(&t.p.stufenlos_stand().unwrap()).erreicht);
    t.taste(Key::Z, true);
    assert!(t.p.book.barrierefrei.wege.anlagen.is_empty());
}

/// BIM-16: Ein gezeichneter Aufzug verbindet die Geschosse ohne Eingabe. Eine
/// eingetippte Anlage an derselben Stelle zählt nicht doppelt.
#[test]
fn gezeichneter_aufzug_zaehlt_einmal() {
    let mut p = haus();
    kennzeichnen(&mut p, 1, false);
    assert!(!einer(&stand(&p)).erreicht);
    // Licht 1,60 × 1,70 m im Raum B, Tür nach links, Mitte (7,70 | 4,85).
    let text = r#"{"auftrag":"schacht","angabe":{"von":0,"bis":1,"wand":0.1,
        "kontur":[{"x":7.7,"y":4.0},{"x":9.3,"y":4.0},{"x":9.3,"y":5.7},{"x":7.7,"y":5.7}],
        "aufzug":{"kabine_breite":1.1,"kabine_tiefe":1.4,"tuerseite":3,"tuer_breite":0.9,"tuer_hoehe":2.0,
            "halte":[0,1],"grube":0.0,"kopf":2.4,"vorplatz":1.2}}}"#;
    crate::erschliessung::Auftrag::aus_json(text).unwrap().ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    let b = einer(&s);
    assert!(b.erreicht && b.stellen.is_empty(), "{:?}", b.stellen);
    assert_eq!(s.anlagen.len(), 1);
    let id = s.anlagen[0].id;
    assert!(crate::erschliessung::bauteil(id).is_some());
    assert!(s.anlagen[0].titel.contains("SC-01"), "{}", s.anlagen[0].titel);
    // 0,10 m Wand und 0,60 m halbe Tiefe der freien Fläche vor der Tür.
    nah(s.anlagen[0].halte[0].1.dist(pt(7., 4.85)), 0., "Anschluss");
    let ort = pt(6.8, 4.6);
    let angabe = anlage(Anlagenart::Aufzug, ort, ort, 0.8, None);
    tu(&mut p, Wegauftrag::AnlageAnlegen { angabe });
    let s = stand(&p);
    assert_eq!(s.anlagen.len(), 1, "Eingetippt und gezeichnet zählen einmal");
    assert!(crate::erschliessung::bauteil(s.anlagen[0].id).is_none());
    // An anderer Stelle ist es eine zweite Anlage.
    let ort = pt(4.9, 4.6);
    let angabe = anlage(Anlagenart::Aufzug, ort, ort, 0.8, None);
    tu(&mut p, Wegauftrag::AnlageAnlegen { angabe });
    assert_eq!(stand(&p).anlagen.len(), 2);
}
