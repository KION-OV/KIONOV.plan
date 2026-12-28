//! BIM-27 · Zwei Treppen im selben Geschosspaar: Kennung, Öffnung, Mengen,
//! Planblatt, IFC, Speichern und Prüfregeln. Die Sollwerte stehen mit
//! Rechenweg in `Test/BIM-27/Referenzgrundlagen.md`.
use super::auftrag::Auftrag;
use super::{Kennung, Stair, JE_PAAR};
use crate::app::Plan;
use crate::ausgabe::Meta;
use crate::detail;
use crate::gebaeude::House;
use crate::kern::Pt;
use eframe::egui::Context;

fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-7, "{ist} statt {soll}");
}
fn haus(p: &Plan) -> &House {
    p.book.house.as_ref().unwrap()
}
/// Zweiter Lauf mit 1,00 m Breite, 1,90 m neben dem Musterlauf.
pub(crate) fn lauf_b() -> Stair {
    Stair { nr: 1, start: Pt::new(8.75, 7.10), end: Pt::new(8.75, 3.02), width: 1.0, ..Stair::sample() }
}
/// Musterhaus mit beiden Treppen über den gemeinsamen Treppenauftrag.
pub(crate) fn zwei_in(ctx: &Context) -> Plan {
    let mut p = Plan::new(ctx);
    p.sample_house();
    for treppe in [Stair::sample(), lauf_b()] {
        Auftrag::Setzen { treppe }.ausfuehren(&mut p).unwrap();
    }
    p.notice = None;
    p
}
fn zwei() -> Plan {
    zwei_in(&Context::default())
}

#[test]
fn jede_treppe_hat_kennung_und_oeffnung() {
    let mut p = zwei();
    let h = haus(&p);
    assert_eq!(h.stairs, [Stair::sample(), lauf_b()]);
    assert_eq!(h.freie_nr(0), 2);
    nah(h.treppe(0usize).unwrap().area(), 3.4944);
    nah(h.treppe(Kennung { lower: 0, nr: 1 }).unwrap().area(), 3.3696);
    nah(h.cut_area(1), 6.8640);
    nah(h.cut_area(0), 0.);
    nah(h.net_m3(1), 17.84992);
    let loecher = h.loecher(1);
    assert_eq!(loecher.len(), 2);
    nah(loecher[0].0.x - loecher[1].1.x, 0.80);

    // Die erste Treppe entfällt. Die zweite behält Nummer und Öffnung, eine
    // neue übernimmt die freie Nummer 0.
    Auftrag::Entfernen { geschoss: 0, nr: 0 }.ausfuehren(&mut p).unwrap();
    assert_eq!(haus(&p).stairs, [lauf_b()]);
    assert_eq!(haus(&p).freie_nr(0), 0);
    nah(haus(&p).cut_area(1), 3.3696);
    let e = Auftrag::Entfernen { geschoss: 0, nr: 0 }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("Keine Treppe"), "{e}");
    // Ein Auftrag an die zweite Treppe lässt die erste stehen.
    p.history(false);
    Auftrag::Breite { geschoss: 0, nr: 1, breite: 0.9 }.ausfuehren(&mut p).unwrap();
    assert_eq!(haus(&p).treppe(0usize), Some(&Stair::sample()));
    nah(haus(&p).treppe(Kennung { lower: 0, nr: 1 }).unwrap().width, 0.9);
    for _ in 0..3 {
        p.history(false);
    }
    assert!(haus(&p).stairs.is_empty(), "je Treppe ein Schritt");
}

#[test]
fn pruefregeln_fuer_mehrere_treppen() {
    let p = zwei();
    let mit = |b: Stair| {
        let mut h = haus(&p).clone();
        h.stairs = vec![Stair::sample(), b];
        h.check_stairs(&p.doc)
    };
    let bei = |x: f64| {
        let b = lauf_b();
        Stair { start: Pt::new(x, b.start.y), end: Pt::new(x, b.end.y), ..b }
    };
    mit(lauf_b()).unwrap();
    assert!(mit(Stair { nr: 0, ..lauf_b() }).unwrap_err().contains("dieselbe Kennung"));
    // Läufe überlagern sich: 10,00 + 0,50 liegt hinter 10,65 − 0,52.
    assert!(mit(bei(10.0)).unwrap_err().contains("überlagern"));
    // Läufe frei, die Öffnungen berühren sich: 9,55 + 0,54 = 10,65 − 0,56.
    assert!(mit(bei(9.55)).unwrap_err().contains("brauchen Abstand"));
    // 5 cm Steg zwischen den Öffnungen genügen.
    mit(bei(9.50)).unwrap();
    // Mehr Treppen als vorgesehen.
    let mut h = haus(&p).clone();
    h.stairs = (0..=JE_PAAR as u32).map(|nr| Stair { nr, ..lauf_b() }).collect();
    assert!(h.check_stairs(&p.doc).is_err());
}

#[test]
fn dateien_mit_einer_treppe_bleiben_gleich() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    Auftrag::Setzen { treppe: Stair::sample() }.ausfuehren(&mut p).unwrap();
    let eine = serde_json::to_string(&haus(&p).stairs).unwrap();
    assert!(!eine.contains("\"nr\""), "{eine}");
    let alt = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(alt.as_bytes()).unwrap();
    assert_eq!(detail::encode(&d, &b), alt);

    Auftrag::Setzen { treppe: lauf_b() }.ausfuehren(&mut p).unwrap();
    let neu = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(neu.as_bytes()).unwrap();
    assert_eq!(b.house.as_ref().unwrap().stairs, [Stair::sample(), lauf_b()]);
    assert_eq!(detail::encode(&d, &b), neu);
    // Ein Auftrag ohne Nummer meint wie bisher die erste Treppe.
    let a = Auftrag::aus_json(r#"{"auftrag":"entfernen","geschoss":0}"#).unwrap();
    assert_eq!(a.kennung(), Kennung::from(0usize));
}

#[test]
fn mengen_ziehen_beide_oeffnungen_ab() {
    let p = zwei();
    let m = Meta { lang: 2, ..Meta::default() };
    let t = crate::mengen::tables(&p.doc, &p.book, &m);
    let decke = t[1].rows.iter().find(|r| r.iter().any(|c| c.starts_with("P-02 "))).unwrap();
    assert_eq!(&decke[4..], ["88.0000", "6.8640", "81.1360", "17.8499"]);
    let raeume: f64 = t[0].rows.iter().filter(|r| r[0] == decke[0]).map(|r| r[5].parse::<f64>().unwrap()).sum();
    assert!((raeume - 6.8640).abs() < 2e-4, "{raeume}");
    let treppen = t.iter().find(|t| t.title == "Stairs").unwrap();
    assert_eq!(treppen.rows.len(), 2);
    assert!(treppen.rows[0][1].starts_with("T-01 ") && treppen.rows[1][1].starts_with("T-02 "));
}

#[test]
fn planblatt_nennt_beide_treppen_und_die_summe_der_oeffnungen() {
    let mut p = zwei();
    let m = Meta::default();
    let blatt = |p: &Plan| String::from_utf8(crate::planblatt::pdf(&p.doc, &p.book, &m).unwrap()).unwrap();
    assert_eq!(blatt(&p).matches("(Treppe)").count(), 2);
    assert!(p.switch_floor(1));
    let og = blatt(&p);
    assert!(!og.contains("(Treppe)"));
    assert!(og.contains("6,86"), "Summe der Deckenöffnungen");
}

/// Zeile der Treppe mit diesem Kennzeichen, ohne die laufende Nummer davor.
fn treppenzeile(ifc: &str, kennzeichen: &str) -> Option<String> {
    let marke = format!("'{kennzeichen}'");
    let zeile = ifc.lines().find(|l| l.contains("=IFCSTAIR(") && l.contains(&marke))?;
    let kennung = zeile.split_once("('")?.1.split_once('\'')?.0;
    Some(kennung.to_owned())
}

#[test]
fn ifc_fuehrt_zwei_treppen_mit_bleibenden_kennungen() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    Auftrag::Setzen { treppe: Stair::sample() }.ausfuehren(&mut p).unwrap();
    let ifc = |p: &Plan| crate::ifc_check::checked(&p.doc, &p.book, &p.book.meta).unwrap();
    let (eine, _) = ifc(&p);
    Auftrag::Setzen { treppe: lauf_b() }.ausfuehren(&mut p).unwrap();
    let (beide, inhalt) = ifc(&p);
    assert_eq!(inhalt.kinds["IFCSTAIR"], 2);
    assert_eq!(inhalt.kinds["IFCSTAIRFLIGHT"], 2);
    for flaeche in ["IFCAREAMEASURE(3.4944)", "IFCAREAMEASURE(3.3696)"] {
        assert!(beide.contains(flaeche), "{flaeche}");
    }
    // Die Decke hat zwei innere Ränder.
    let raender = |ifc: &str, n: usize| {
        ifc.lines()
            .filter(|l| l.contains("=IFCARBITRARYPROFILEDEFWITHVOIDS("))
            .filter_map(|l| l.rsplit_once('('))
            .any(|(_, innen)| innen.matches('#').count() == n)
    };
    assert!(raender(&eine, 1) && raender(&beide, 2));

    // Die erste Treppe behält ihre Kennung, wenn die zweite dazukommt, und die
    // zweite, wenn die erste entfällt.
    let a = treppenzeile(&eine, "STAIR-0").unwrap();
    let b = treppenzeile(&beide, "STAIR-0-1").unwrap();
    assert_eq!(treppenzeile(&beide, "STAIR-0").unwrap(), a);
    assert_ne!(a, b);
    Auftrag::Entfernen { geschoss: 0, nr: 0 }.ausfuehren(&mut p).unwrap();
    let (rest, inhalt) = ifc(&p);
    assert_eq!(inhalt.kinds["IFCSTAIR"], 1);
    assert_eq!(treppenzeile(&rest, "STAIR-0"), None);
    assert_eq!(treppenzeile(&rest, "STAIR-0-1").unwrap(), b);
}
