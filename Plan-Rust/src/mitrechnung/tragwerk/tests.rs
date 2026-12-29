//! LIVE-02 · Abnahme am Raum 7,20 × 5,00 m. Nur erfundene Modelle.
//! Sollwerte: Plan-Rust/Test/LIVE-02/Handrechnung.md
use super::*;
use crate::{
    app::Plan,
    detail::Book,
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    mitrechnung::{Guete, Stufe},
};
use eframe::egui::Context;
use tragwerk::ueberschlag::Ergebnis;

mod standortlasten; // LIVE-06

const MITTELWAND: u32 = 5;

fn wand(id: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        thick: 0.24,
        height: 2.6,
        ..Item::default()
    }
}
/// Zwei Geschosse, Decke über dem Erdgeschoss 18 cm dick.
fn haus(mittelwand: bool) -> Box<Plan> {
    let mut doc = Doc {
        items: vec![
            wand(1, (0., 0.), (7.2, 0.)),
            wand(2, (7.2, 0.), (7.2, 5.)),
            wand(3, (7.2, 5.), (0., 5.)),
            wand(4, (0., 5.), (0., 0.)),
        ],
    };
    if mittelwand {
        doc.items.push(wand(MITTELWAND, (3.6, 0.), (3.6, 5.)));
    }
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    h.levels[1].plate.slab = 0.18;
    laden(doc, h)
}
fn laden(doc: Doc, h: House) -> Box<Plan> {
    let book = Book {
        house: Some(h),
        ..Default::default()
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "LIVE-02 Prüfhaus");
    p
}
/// Die Mittelwand steht nur noch im Obergeschoss.
fn ohne_wand_darunter() -> Box<Plan> {
    let mut p = haus(true);
    let h = p.book.house.clone().unwrap();
    let mut doc = p.doc.clone();
    assert_eq!(h.active, 0);
    doc.items.retain(|i| i.id != MITTELWAND);
    p = laden(doc, h);
    p
}
fn modell(p: &Plan) -> Modellstand {
    Modellstand {
        doc: p.doc.clone(),
        book: p.book.clone(),
        revision: [0, 0],
    }
}
fn rechnen(p: &Plan) -> Stand {
    laufen(&modell(p), &Abbruch::default(), Some(&Speicher::default()))
        .unwrap()
        .unwrap()
}
fn sofort(p: &Plan) -> Stand {
    laufen(&modell(p), &Abbruch::default(), None).unwrap().unwrap()
}
fn ergebnis(m: &Modellstand, s: &Speicher) -> Ergebnis {
    let stop = Abbruch::default();
    let bild = crate::modellkern::tragwerksabbild(&m.doc, &m.book).unwrap();
    let plan = ::tragwerk::Plan::lesen(&bild, stop.zeichen()).unwrap();
    let e = eingaben::sammeln(m);
    ueberschlag::rechnen(&plan, &e.vorgaben, s, stop.zeichen()).unwrap().unwrap()
}
fn wert(s: &Stand, name: &str) -> f64 {
    let w = s.werte.iter().find(|w| w.name == name);
    w.unwrap_or_else(|| panic!("{name} fehlt in {:?}", s.werte)).wert
}
#[track_caller]
fn nah(ist: f64, soll: f64, tol: f64) {
    assert!((ist - soll).abs() <= tol, "{ist} statt {soll}");
}

#[test]
fn abnahmefall_gegen_handrechnung() {
    let p = haus(false);
    let r = ergebnis(&modell(&p), &Speicher::default());
    let d = &r.decken[0];
    assert!(!d.dach && d.geschoss == 0);
    nah(d.g, 6.185, 1e-6);
    nah(d.q, 1.5, 1e-9);
    nah(d.flaeche, 36., 1e-6);
    // Spannrichtung über die kurze Seite.
    let f = &d.felder[0];
    nah(f.spannweite, 5., 1e-6);
    nah(f.richtung[1].abs(), 1., 1e-6);
    // Die Wände des Obergeschosses stehen auf den unteren und zählen hier mit.
    nah(d.last[0], d.reaktion[0], 1e-4);
    nah(d.last[1], d.reaktion[1], 1e-4);
    let b = d.bemessung.as_ref().unwrap();
    nah(b.auslastung, 0.92, 0.01);
    assert_eq!(b.reicht, Some(0.17));

    let s = rechnen(&p);
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert_eq!((s.werte[0].name.as_str(), s.werte[0].einheit.as_str()), ("Auslastung", "%"));
    nah(wert(&s, "Decke über EG: Auslastung"), 92.2, 1.);
    assert!(s.meldungen.iter().all(|m| m.stufe == Stufe::Info), "{:?}", s.meldungen);
    // Fehlender Schnee bleibt offen und steht nie als null im Ergebnis.
    assert!(s.offen.iter().any(|o| o.contains("Schnee")));
    assert!(s.werte.iter().all(|w| !w.name.contains("Schnee")));
}

#[test]
fn mittelwand_senkt_die_auslastung() {
    let (ohne, mit) = (rechnen(&haus(false)), rechnen(&haus(true)));
    let name = "Decke über EG: Auslastung";
    assert!(wert(&mit, name) < wert(&ohne, name));
    let r = ergebnis(&modell(&haus(true)), &Speicher::default());
    let d = &r.decken[0];
    nah(d.felder[0].spannweite, 3.6, 1e-6);
    nah(d.bemessung.as_ref().unwrap().schlankheit, 0.51, 0.01);
    assert!(r.waende.iter().all(|w| w.ohne_auflager < 0.01));
}

#[test]
fn geloeschte_wand_darunter_warnt_mit_sprung() {
    let p = ohne_wand_darunter();
    let oben = p.book.house.as_ref().unwrap();
    let oben = oben.levels[1].plan.items.iter().find(|i| {
        i.kind == Kind::Wall && (i.a.x - 3.6).abs() < 1e-6 && (i.b.x - 3.6).abs() < 1e-6
    });
    let ort = Some((1, oben.unwrap().id));
    for s in [sofort(&p), rechnen(&p)] {
        let m: Vec<_> = s.meldungen.iter().filter(|m| m.ort == ort).collect();
        assert_eq!(m.len(), 1, "{:?}", s.meldungen);
        assert_eq!(m[0].stufe, Stufe::Warnung);
        assert!(m[0].text.contains("ohne Auflager") && m[0].text.contains("5,00 m"));
        assert!(m[0].rat.is_some());
    }
    assert!(wert(&rechnen(&p), "Decke über EG: Auslastung") >= 92.);
}

#[test]
fn faustwert_nennt_spannweite_und_dicke() {
    let mut p = haus(false);
    p.book.house.as_mut().unwrap().levels[1].plate.slab = 0.12;
    let s = sofort(&p);
    assert_eq!(s.guete, Guete::Ueberschlag);
    let m = s.meldungen.iter().find(|m| m.text.starts_with("Die Decke über EG"));
    let m = m.unwrap();
    assert_eq!(m.text, "Die Decke über EG spannt 5,00 m, dafür sind 12 cm knapp.");
    assert!(m.rat.as_ref().unwrap().contains("17 cm"));
    assert!(m.ort.is_some_and(|o| o.0 == 0));
}

#[test]
fn projektangabe_ersetzt_startannahme() {
    let mut p = haus(false);
    let vorher = ergebnis(&modell(&p), &Speicher::default());
    let decke = p.book.identity.key("slab/1");
    crate::agent::tragwerk::tests::annehmen(&mut p, &decke, "nutzungskategorie", serde_json::json!("B1"));
    let m = modell(&p);
    let r = ergebnis(&m, &Speicher::default());
    nah(vorher.decken[0].q, 1.5, 1e-9);
    nah(r.decken[0].q, ueberschlag::kategorielast("B1").unwrap(), 1e-9);
    assert!(r.decken[0].q > 1.5);
    // Der Überschlag selbst ändert am Projekt nichts.
    assert!(p.book.tragwerksstand.stand.is_none());
}

#[test]
fn unveraenderte_decken_werden_wiederverwendet() {
    let s = Speicher::default();
    assert_eq!(ergebnis(&modell(&haus(true)), &s).wiederverwendet, 0);
    assert_eq!(ergebnis(&modell(&haus(true)), &s).wiederverwendet, 2);
    // Unten fehlt eine Wand. Die Dachdecke darüber bleibt gleich.
    assert_eq!(ergebnis(&modell(&ohne_wand_darunter()), &s).wiederverwendet, 1);
}

#[test]
fn abbruch_und_leeres_projekt() {
    let m = modell(&haus(false));
    let a = Abbruch::default();
    a.setzen();
    assert!(Tragwerk.rechne(&m, &a).unwrap().is_none());
    assert!(Tragwerk.sofort(&m, &a).unwrap().is_none());
    let leer = Modellstand {
        doc: Doc::default(),
        book: Book::default(),
        revision: [0, 0],
    };
    let s = Tragwerk.rechne(&leer, &Abbruch::default()).unwrap().unwrap();
    assert!(s.guete == Guete::Offen && s.werte.is_empty() && !s.offen.is_empty());
}

/// BIM-27 · Hotel und Büro haben mehrere Treppen je Geschoss.
#[test]
fn alle_referenzgebaeude_lassen_sich_mit_jeder_treppe_lesen() {
    for g in crate::referenzgebaeude::LISTE {
        let m = modell(&crate::referenzgebaeude::bauen(g).unwrap());
        let bild = crate::modellkern::tragwerksabbild(&m.doc, &m.book).unwrap();
        let plan = ::tragwerk::Plan::lesen(&bild, Abbruch::default().zeichen()).unwrap_or_else(|e| panic!("{}: {e}", g.name));
        let treppen = plan.teile.iter().filter(|t| t.art == "Treppe").count();
        assert_eq!(treppen, m.book.house.as_ref().unwrap().stairs.len(), "{}", g.name);
        let s = laufen(&m, &Abbruch::default(), None).unwrap().unwrap();
        assert!(!s.meldungen.is_empty() || !s.werte.is_empty() || !s.offen.is_empty(), "{}", g.name);
    }
}

/// LIVE-05 · Sollwerte: Plan-Rust/Test/LIVE-05/Handrechnung.md
#[test]
fn referenzumbau_zeigt_balken_und_sparren() {
    let p = crate::referenzgebaeude::bauen(&crate::referenzumbau::GEBAEUDE).unwrap();
    let r = ergebnis(&modell(&p), &Speicher::default());
    let balken = r.decken.iter().filter_map(|d| d.holzlage.as_ref()?.regel.as_ref());
    let w = balken.max_by(|a, b| a.auslastung.total_cmp(&b.auslastung)).unwrap();
    assert_eq!(w.grund, ueberschlag::Grund::Durchbiegung);
    nah(w.spannweite, 5., 0.05);
    // 1,79 ohne Trennwände auf den Balken. Mit ihnen wird es nur mehr.
    assert!(w.auslastung > 1.75, "{w:?}");

    let dach = r.daecher.iter().find(|d| d.regel.is_some()).unwrap();
    assert!(dach.angenommen);
    let w = dach.regel.as_ref().unwrap();
    nah(w.spannweite, 7.07, 0.05);
    nah(w.durchbiegung, 2.56, 0.08);

    let s = rechnen(&p);
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert_eq!(s.werte[0].name, "Auslastung");
    let hinweis = |t: &str| s.meldungen.iter().any(|m| m.text.contains(t) && m.rat.is_some());
    assert!(hinweis("Die Balken der") && hinweis("Die Sparren von"), "{:?}", s.meldungen);
    let angenommen = |t: &str| s.annahmen.iter().any(|a| a.contains(t));
    assert!(angenommen("C24") && angenommen("First"), "{:?}", s.annahmen);
    assert!(s.offen.iter().any(|o| o.contains("Schwingungen")));
}

/// LIVE-05 · Stützen und ein ergänzter Unterzug im Referenzbüro.
#[test]
fn referenzbuero_zeigt_stuetzen_unterzug_und_durchstanzen() {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzbuero::GEBAEUDE).unwrap();
    let ohne = ergebnis(&modell(&p), &Speicher::default());
    let stuetzen = |g: usize| ohne.staebe.iter().filter(move |s| s.stuetze && s.geschoss == g);
    assert_eq!(stuetzen(0).count(), 4);
    // Jede Decke gibt nach unten Last dazu.
    let last = |g: usize| stuetzen(g).map(|s| s.last).sum::<f64>();
    assert!((1..4).all(|g| last(g - 1) > last(g)));
    for s in stuetzen(0) {
        nah(s.laenge, 3.09, 0.02);
        nah(s.last / s.auslastung.unwrap(), 1402., 14.);
    }
    let d = ohne.decken[0].durchstanzen.groesste.as_ref().unwrap();
    assert!(d.last > 0.);
    nah(d.mit.unwrap(), d.ohne / 1.4, 1e-9);

    let traeger = crate::stuetze::Auftrag::Traeger {
        ebene: 0,
        typ: "T-STB30-50".into(),
        a: Pt::new(24., 7.5),
        b: Pt::new(30., 7.5),
        unter_decke: 0.,
    };
    traeger.ausfuehren(&mut p).unwrap();
    let mit = ergebnis(&modell(&p), &Speicher::default());
    let t = mit.staebe.iter().find(|s| !s.stuetze).unwrap();
    assert!(!t.lose && t.stoff == Some(ueberschlag::Stoff::Beton));
    nah(t.laenge, 6., 1e-6);
    assert!(t.last > 0. && t.auslastung.is_some_and(|a| a > 0.), "{t:?}");
}

/// Zeitmessung an den Referenzgebäuden, Ziel unter 2 s. Nur mit Optimierung
/// aussagekräftig: `cargo test --release zeiten_referenzgebaeude -- --ignored --nocapture`
#[test]
#[ignore]
fn zeiten_referenzgebaeude() {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.;
    println!("| Gebäude | Stufe 1 ms | Stufe 2 ms | Wiederholung ms | Auslastung |");
    println!("| --- | ---: | ---: | ---: | ---: |");
    for g in crate::referenzgebaeude::LISTE {
        let m = modell(&crate::referenzgebaeude::bauen(g).unwrap());
        let speicher = Speicher::default();
        let mut zeiten = vec![];
        let mut letzter = None;
        for s in [None, Some(&speicher), Some(&speicher)] {
            let t = std::time::Instant::now();
            letzter = laufen(&m, &Abbruch::default(), s).unwrap();
            zeiten.push(ms(t));
        }
        let a = letzter.unwrap().werte.first().map_or("offen".into(), |w| format!("{:.0} {}", w.wert, w.einheit));
        println!("| {} | {:.0} | {:.0} | {:.0} | {a} |", g.name, zeiten[0], zeiten[1], zeiten[2]);
    }
}
