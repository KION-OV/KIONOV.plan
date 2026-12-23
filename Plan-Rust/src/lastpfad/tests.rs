//! STR-01 · Abnahme Lastpfade. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/STR-01/Lastpfade.md
//!
//! Prüfhaus, Achsmaße in m, Wände 0,20 m dick, lichte Höhe 3,00 m, Decke
//! 0,33 m mit Fußboden, zwei gleiche Geschosse und ein Satteldach:
//!
//! ```text
//!   0        4              10
//! 0 +--------+--1------------+     Traufe über y = 0 und y = 6
//!   4        5               2     oben Wände 6 bis 10
//! 6 +--------+--3------------+
//! ```
//!
//! Die Platte unter dem Erdgeschoss ist als Bodenplatte zugeordnet.
use super::auflager::{Befund, Befundart, Zustand};
use super::rechenstand::VERFAHREN;
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach;
use crate::baukoerper::gruendung::Base;
use crate::detail::Book;
use crate::gebaeude::House;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::rechnung::reproduziere;
use crate::stuetze;
use eframe::egui::Context;

mod ablauf;
mod gegenprobe;

const OG: f64 = 3.33;

fn nah(ist: f64, soll: f64, was: &str) {
    assert!(
        (ist - soll).abs() < 2e-3,
        "{was}: Soll {soll:.4}, ist {ist:.4}"
    );
}
fn wand(id: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        thick: 0.2,
        height: 3.,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn zeichnung() -> Doc {
    Doc {
        items: vec![
            wand(1, (0., 0.), (10., 0.)),
            wand(2, (10., 0.), (10., 6.)),
            wand(3, (10., 6.), (0., 6.)),
            wand(4, (0., 6.), (0., 0.)),
            wand(5, (4., 0.), (4., 6.)),
        ],
    }
}
/// Prüfhaus ohne Dach und ohne Angaben. `unten_x` verschiebt die Innenwand
/// des Erdgeschosses, die obere bleibt bei x = 4.
fn rohbau(unten_x: f64) -> Box<Plan> {
    let mut doc = zeichnung();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let innen = doc.items.iter_mut().find(|i| i.id == 5).unwrap();
    (innen.a.x, innen.b.x) = (unten_x, unten_x);
    let mut book = Book {
        house: Some(h),
        ..Default::default()
    };
    let platte = Base::floor(&book, 0);
    book.volumes.footings.bases.push(platte);
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "STR-01 Prüfhaus");
    p
}
fn angeben(p: &mut Plan, waende: &[u32], tragend: bool) {
    Auftrag::Angeben {
        waende: waende.to_vec(),
        tragend,
        quelle: "Synthetischer Tragwerksplan".into(),
        stand: "2026-12-23".into(),
    }
    .ausfuehren(p)
    .unwrap();
}
/// Satteldach mit Traufen über den Wänden y = 0 und y = 6.
fn satteldach(p: &mut Plan) {
    let ring = vec![
        Pt::new(-0.1, -0.1),
        Pt::new(10.1, -0.1),
        Pt::new(10.1, 6.1),
        Pt::new(-0.1, 6.1),
    ];
    let d = dach::Dach {
        id: "dach-probe".into(),
        name: "Probedach".into(),
        level: p.book.identity.part("storey", 1),
        traufe: 3.4,
        ueberstand: 0.5,
        typ: dach::TYPEN[0].key.into(),
        form: dach::Form::Sattel,
        umriss: ring.clone(),
        teile: vec![dach::Teil {
            ring,
            kanten: vec![
                dach::Kante::Traufe,
                dach::Kante::Giebel,
                dach::Kante::Traufe,
                dach::Kante::Giebel,
            ],
            neigung: 30.,
        }],
        gauben: vec![],
        ablaeufe: vec![],
        flaechen: vec![],
    };
    p.dach_setzen(dach::Aenderung::Neu(d)).unwrap();
}
/// Alle Wände belegt tragend, mit Dach.
fn abnahme() -> Box<Plan> {
    let mut p = rohbau(4.);
    angeben(&mut p, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], true);
    satteldach(&mut p);
    p
}
fn stuetze(p: &mut Plan, ebene: usize, x: f64, y: f64) {
    stuetze::Auftrag::Stuetzen {
        ebene,
        typ: "S-STB30".into(),
        punkte: vec![Pt::new(x, y)],
        drehung: 0.,
    }
    .ausfuehren(p)
    .unwrap();
}
fn traeger(p: &mut Plan, ebene: usize, a: (f64, f64), b: (f64, f64), unter_decke: f64) {
    stuetze::Auftrag::Traeger {
        ebene,
        typ: "T-STB30-50".into(),
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        unter_decke,
    }
    .ausfuehren(p)
    .unwrap();
}
fn stand(p: &Plan) -> Auswertung {
    let a = auswerten(&p.doc, &p.book, None).unwrap();
    // Die Schritte rechnen aus ihren Eingaben nach, was die Ableitung sagt.
    let zahl_der = |z: Zustand| {
        a.bild
            .modell
            .teile
            .iter()
            .zip(&a.bild.staende)
            .filter(|(t, s)| t.geklaert && s.zustand == z)
            .count() as f64
    };
    let kreise = a
        .bild
        .befunde
        .iter()
        .filter(|b| b.art == Befundart::Kreis)
        .count() as f64;
    assert_eq!(
        a.wert("gesamt.unterbrochen"),
        zahl_der(Zustand::Unterbrochen) + kreise
    );
    assert_eq!(a.wert("gesamt.ungeklaert"), zahl_der(Zustand::Ungeklaert));
    a
}
fn unterbrechungen(a: &Auswertung) -> Vec<&Befund> {
    a.bild
        .befunde
        .iter()
        .filter(|b| b.art.unterbrechung())
        .collect()
}
fn einziger(a: &Auswertung) -> &Befund {
    let u = unterbrechungen(a);
    assert_eq!(u.len(), 1, "{u:#?}");
    u[0]
}
fn index(a: &Auswertung, titel: &str) -> usize {
    a.bild
        .modell
        .teile
        .iter()
        .position(|t| t.titel == titel)
        .unwrap_or_else(|| panic!("{titel} fehlt"))
}

/// Referenz: Dach bis Gründung ohne Unterbrechung.
#[test]
fn dach_bis_gruendung_ohne_unterbrechung() {
    let a = stand(&abnahme());
    assert!(a.bild.befunde.is_empty(), "{:#?}", a.bild.befunde);
    // 10 Wände, 2 Traufen, Dachplatte und Decke. Die Bodenplatte ist das Ziel.
    assert_eq!(a.wert("gesamt.bauteile"), 14.);
    assert_eq!(a.wert("gesamt.angeschlossen"), 14.);
    assert_eq!(a.wert("gesamt.unterbrochen"), 0.);
    // Traufe → Wand oben → Wand unten → Bodenplatte.
    let traufe = a
        .bild
        .modell
        .teile
        .iter()
        .position(|t| t.titel.contains("Traufe"))
        .unwrap();
    let arten: Vec<_> = a
        .bild
        .pfad(traufe)
        .iter()
        .map(|i| (a.bild.modell.teile[*i].art, a.bild.modell.teile[*i].ebene))
        .collect();
    use super::bauteile::Art;
    assert_eq!(arten[0], (Art::Dachkante, 1));
    assert!(arten.contains(&(Art::Wand, 1)));
    assert!(arten.contains(&(Art::Wand, 0)));
    assert!(arten.contains(&(Art::Bodenplatte, 0)));
}

/// Grenzfall des Auftrags: Stütze auf einer Decke ohne Unterzug.
#[test]
fn stuetze_auf_decke_ohne_unterzug() {
    let mut p = abnahme();
    stuetze(&mut p, 1, 7., 3.);
    let a = stand(&p);
    let b = einziger(&a);
    assert_eq!(b.art, Befundart::OhneUnterzug);
    assert_eq!((b.ebene, b.kennung().as_str()), (1, "U1"));
    nah(b.ort.x, 7., "Ort x");
    nah(b.ort.y, 3., "Ort y");
    nah(b.z, OG, "Höhe");
    assert_eq!(a.wert("punkte_1.unterbrochen"), 1.);

    // Ein Unterzug von Wand zu Wand unter der Stütze schließt den Pfad.
    traeger(&mut p, 0, (7., 0.), (7., 6.), 0.);
    let a = stand(&p);
    assert!(unterbrechungen(&a).is_empty(), "{:#?}", a.bild.befunde);
    let weg = a.bild.pfad(index(&a, "Stütze S-01"));
    assert!(weg.contains(&index(&a, "Träger T-01")));
    assert!(weg.contains(&index(&a, "Wand 1")) && weg.contains(&index(&a, "Wand 3")));
    assert_eq!(a.wert("gesamt.angeschlossen"), a.wert("gesamt.bauteile"));
}

/// Stütze 0,40 m neben der oberen: Die Achse liegt 0,25 m außerhalb der
/// 0,30 m breiten unteren Stütze.
#[test]
fn versetzte_stuetze_mit_mass() {
    let mut p = abnahme();
    stuetze(&mut p, 1, 7., 3.);
    stuetze(&mut p, 0, 7.4, 3.);
    let a = stand(&p);
    let b = einziger(&a);
    assert_eq!(b.art, Befundart::Versetzt);
    nah(b.versatz.unwrap(), 0.25, "Versatz");
    assert_eq!(b.andere, [index(&a, "Stütze S-02")]);

    // Die Suchweite ändert den Namen des Befunds, nie das Ergebnis.
    Auftrag::Suchweite { meter: Some(0.1) }
        .ausfuehren(&mut p)
        .unwrap();
    let eng = stand(&p);
    assert_eq!(einziger(&eng).art, Befundart::OhneUnterzug);
    assert_eq!(eng.wert("gesamt.unterbrochen"), 1.);

    // Exzentrisch, aber noch auf dem Querschnitt: Auflager mit Ausmitte.
    let mut p = abnahme();
    stuetze(&mut p, 1, 7., 3.);
    stuetze(&mut p, 0, 7.1, 3.);
    let a = stand(&p);
    assert!(unterbrechungen(&a).is_empty());
    let lauf = a.rechenstand.ergebnisse["punkte_1"].gueltig().unwrap();
    let ausmitte = lauf
        .zwischenwerte
        .iter()
        .find(|(k, _)| k.ends_with("/ausmitte"))
        .unwrap()
        .1;
    nah(ausmitte.0, 0.1, "Ausmitte");
}

/// Ohne Angabe trägt keine Wand, auch nicht mit der Planungsabsicht am
/// Wandfuß. Eine belegte Aussage „nicht tragend“ macht daraus eine
/// Unterbrechung.
#[test]
fn tragfunktion_wird_nie_angenommen() {
    let mut p = abnahme();
    Auftrag::Loesen { waende: vec![1] }
        .ausfuehren(&mut p)
        .unwrap();
    let mut book = p.book.clone();
    book.feet.insert(1, crate::platte::boden::Foot::Tragabsicht);
    let a = auswerten(&p.doc, &book, None).unwrap();
    assert!(unterbrechungen(&a).is_empty());
    assert_eq!(a.wert("gesamt.waende_ohne_angabe"), 1.);
    // Wand 6 steht über Wand 1.
    assert_eq!(a.wert("gesamt.ungeklaert"), 1.);
    let b = &a.bild.befunde[0];
    assert_eq!(
        (b.art, b.teil),
        (Befundart::Ungeklaert, index(&a, "Wand 6"))
    );
    assert_eq!(b.andere, [index(&a, "Wand 1")]);
    // Die Traufe darüber hat ein Auflager, ihr Pfad endet aber.
    assert_eq!(a.wert("gesamt.angeschlossen"), 11.);

    angeben(&mut p, &[1], false);
    let a = stand(&p);
    // Die Innenwand 5 teilt die offene Länge: 0,10 bis 3,90 und 4,10 bis 9,90.
    let u = unterbrechungen(&a);
    assert_eq!(u.len(), 2, "{u:#?}");
    for (b, laenge) in u.into_iter().zip([3.8, 5.8]) {
        assert_eq!(b.art, Befundart::OhneUnterzug);
        assert_eq!(b.teil, index(&a, "Wand 6"));
        assert!((b.laenge.unwrap() - laenge).abs() < 5e-3);
    }
    assert_eq!(a.wert("gesamt.unterbrochen"), 1.);
    assert_eq!(a.wert("gesamt.waende_ohne_angabe"), 0.);
}

/// Ganz ohne Angaben behauptet das Programm keinen einzigen Wandpfad.
#[test]
fn projekt_ohne_angaben_bleibt_offen() {
    let a = stand(&rohbau(4.));
    assert_eq!(a.wert("gesamt.waende_ohne_angabe"), 10.);
    assert_eq!(a.wert("gesamt.angeschlossen"), 0.);
    assert!(a.achsen.is_empty());
}

/// Freies Trägerende, danach eine Stütze darunter.
#[test]
fn traeger_mit_freiem_ende() {
    let mut p = abnahme();
    traeger(&mut p, 0, (7., 0.), (7., 3.), 0.);
    let a = stand(&p);
    let b = einziger(&a);
    assert_eq!(b.art, Befundart::Fehlt);
    nah(b.ort.y, 3., "freies Ende");
    stuetze(&mut p, 0, 7., 3.);
    assert!(unterbrechungen(&stand(&p)).is_empty());
}

/// Der Träger liegt an der richtigen Stelle, aber 0,20 m unter der Decke.
#[test]
fn hoehenluecke_unter_der_decke() {
    let mut p = abnahme();
    stuetze(&mut p, 1, 7., 3.);
    traeger(&mut p, 0, (7., 0.), (7., 6.), 0.2);
    let a = stand(&p);
    let b = einziger(&a);
    assert_eq!(b.art, Befundart::Hoehenluecke);
    nah(b.versatz.unwrap(), 0.2, "Höhenabstand");
}

/// Ohne zugeordnete Bodenplatte endet jeder Pfad an der untersten Platte.
/// Das ist ein Befund, nicht einer je Wand.
#[test]
fn fehlende_gruendung_ist_ein_befund() {
    let mut p = abnahme();
    let mut book = p.book.clone();
    book.volumes.footings.bases.clear();
    p.book = book;
    let a = stand(&p);
    assert_eq!(einziger(&a).art, Befundart::Gruendung);
    assert_eq!(a.wert("gesamt.angeschlossen"), 0.);
}

/// Balken in x-Richtung liegen auf den Wänden x = 0, 4 und 10. Fallen die
/// Wände 4 und 5 weg, fehlt ein Ende. Gleiche Befunde werden ein Eintrag.
#[test]
fn holzbalkendecke_wird_je_balken_verfolgt() {
    let mut p = abnahme();
    let mut book = p.book.clone();
    book.house.as_mut().unwrap().levels[1]
        .plate
        .holzbalken(Some(crate::platte::balken::Balkenlage::default()));
    p.book = book;
    let a = stand(&p);
    use super::bauteile::Art;
    let balken = a
        .bild
        .modell
        .teile
        .iter()
        .filter(|t| t.art == Art::Balken)
        .count();
    assert!(balken >= 9, "{balken} Balken auf 6 m bei 0,625 m Abstand");
    assert!(
        a.bild
            .modell
            .teile
            .iter()
            .zip(&a.bild.staende)
            .filter(|(t, _)| t.art == Art::Balken)
            .all(|(_, s)| s.gegruendet),
        "{:#?}",
        a.bild.befunde
    );
    angeben(&mut p, &[4, 5], false);
    let a = stand(&p);
    let offen = a.wert("staebe_0.unterbrochen");
    assert!(offen >= 7., "{offen} Balken ohne zweites Auflager");
    let gebuendelt = unterbrechungen(&a)
        .into_iter()
        .filter(|b| b.text.contains("Balken betroffen"))
        .count();
    assert!((1..=3).contains(&gebuendelt));
}

/// Tragachsen aus den belegten Wänden, von links nach rechts und von oben
/// nach unten.
#[test]
fn tragachsen_mit_abstaenden() {
    let mut p = abnahme();
    let a = stand(&p);
    let namen: Vec<&str> = a.achsen.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(namen, ["1", "2", "3", "A", "B"]);
    for (i, soll) in [(0, 0.), (1, 4.), (2, 10.)] {
        nah(a.achsen[i].von.x, soll, "Achse in y-Richtung");
        assert_eq!(a.achsen[i].ebenen.len(), 2);
    }
    let d: Vec<f64> = super::achsen::abstaende(&a.achsen)
        .into_iter()
        .map(|(_, _, d)| d)
        .collect();
    assert_eq!(d.len(), 3);
    for (ist, soll) in d.into_iter().zip([4., 6., 6.]) {
        nah(ist, soll, "Achsabstand");
    }
    // Zwei Stützen ohne Wand auf ihrer Linie bilden eine neue Reihe.
    stuetze(&mut p, 0, 7., 2.);
    stuetze(&mut p, 0, 7., 4.);
    let a = stand(&p);
    assert_eq!(a.wert("achsen.anzahl"), 6.);
    let neu = a.achsen.iter().find(|x| x.name == "3").unwrap();
    nah(neu.von.x, 7., "Stützenreihe");
}
