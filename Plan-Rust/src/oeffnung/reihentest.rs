//! BIM-27 · Öffnungsreihe: eine Halle mit 120 Fenstern in einem Schritt und
//! zurück bis zum leeren Blatt, Gleichstand mit einzeln gesetzten Öffnungen,
//! Ablehnung ohne Rest, Vorbild und KI-Agent.
use super::reihe::{Abschnitt, Reihe, HOECHSTENS, REIHENAUFTRAG};
use super::{Auftrag, Oeffnungen, Seite};
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind, Pt};
use eframe::egui::Context;
use serde_json::json;

fn raum() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.replace(super::tests::raum(), "Raum");
    p
}
fn abschnitt(wand: u32, erste: f64, abstand: f64, anzahl: usize) -> Abschnitt {
    Abschnitt { wand, erste, abstand, anzahl }
}
fn reihe(bauart: &str, breite: f64, abschnitte: Vec<Abschnitt>) -> Reihe {
    Reihe { bauart: Some(bauart.into()), breite: Some(breite), abschnitte, ..Reihe::default() }
}
fn fenster(p: &Plan) -> Vec<&Item> {
    p.doc.items.iter().filter(|i| i.kind.is_opening()).collect()
}
fn ganz(p: &Plan) -> (Doc, Oeffnungen) {
    (p.doc.clone(), p.book.oeffnungen.clone())
}
/// Die Abnahme zeichnet zwischendurch eine fremde Wand. Verglichen werden
/// deshalb nur die Öffnungen und ihre Ausstattung.
fn stand(p: &Plan) -> (Vec<Item>, Oeffnungen) {
    let offen = p.doc.items.iter().filter(|i| i.kind.is_opening()).cloned();
    (offen.collect(), p.book.oeffnungen.clone())
}

#[test]
fn halle_mit_120_fenstern_bis_zum_leeren_blatt() {
    let mut p = Plan::new(&Context::default());
    p.replace(Doc::default(), "Halle");
    let ecken = [(0., 0.), (80., 0.), (80., 80.), (0., 80.)].map(|(x, y)| Pt::new(x, y));
    let anfang = p.back.len();
    for i in 0..4 {
        let mut d = p.doc.clone();
        d.items.push(Item {
            id: i as u32 + 1,
            kind: Kind::Wall,
            a: ecken[i],
            b: ecken[(i + 1) % 4],
            thick: 0.36,
            height: 4.,
            ..Item::default()
        });
        let book = p.book.clone();
        p.try_commit_all(d, book, false).unwrap();
    }
    let vor = p.back.len();
    let r = reihe("fenster_dk", 1.2, (1..=4).map(|w| abschnitt(w, 3., 2.5, 30)).collect());
    let text = r.ausfuehren(&mut p).unwrap();
    assert!(text.starts_with("120 Fenster"), "{text}");
    assert_eq!(p.back.len(), vor + 1, "die ganze Reihe ist ein Schritt");
    assert_eq!(fenster(&p).len(), 120);
    assert_eq!(p.book.oeffnungen.0.len(), 120);
    for w in 1..=4u32 {
        let wand = p.doc.items.iter().find(|i| i.id == w).unwrap();
        let mut mitten: Vec<f64> = fenster(&p)
            .into_iter()
            .filter(|f| f.host == w)
            .map(|f| ((f.a + f.b) * 0.5).dist(wand.a))
            .collect();
        mitten.sort_by(f64::total_cmp);
        assert_eq!(mitten.len(), 30);
        assert!((mitten[0] - 3.).abs() < 1e-6 && (mitten[29] - 75.5).abs() < 1e-6, "{mitten:?}");
    }
    assert!(fenster(&p).iter().all(|f| (f.a.dist(f.b) - 1.2).abs() < 1e-6));

    let schritte = p.back.len() - anfang;
    assert!(schritte <= 5, "{schritte} Schritte");
    let voll = ganz(&p);
    for _ in 0..schritte {
        p.history(false);
    }
    assert!(p.doc.items.is_empty() && p.book.oeffnungen.is_empty(), "leeres Blatt");
    for _ in 0..schritte {
        p.history(true);
    }
    assert!(ganz(&p) == voll);
}

/// Die Reihe ergibt denselben Stand wie einzeln gesetzte Öffnungen.
#[test]
fn reihe_gleicht_einzeln_gesetzten_oeffnungen() {
    let (mut einzeln, mut gemeinsam) = (raum(), raum());
    for (wand, mitte) in [(1, 1.), (1, 3.), (1, 5.), (3, 2.)] {
        Auftrag::Setzen {
            wand,
            mitte,
            bauart: "fenster_2".into(),
            breite: Some(1.2),
            hoehe: None,
            bruestung: None,
            band: Some(Seite::Rechts),
            richtung: None,
            verschattung: None,
        }
        .ausfuehren(&mut einzeln)
        .unwrap();
    }
    let mut r = reihe("fenster_2", 1.2, vec![abschnitt(1, 1., 2., 3), abschnitt(3, 2., 0., 1)]);
    r.band = Some(Seite::Rechts);
    let vor = gemeinsam.back.len();
    r.ausfuehren(&mut gemeinsam).unwrap();
    assert_eq!(gemeinsam.back.len(), vor + 1);
    assert_eq!(gemeinsam.doc, einzeln.doc);
    assert_eq!(gemeinsam.book.oeffnungen, einzeln.book.oeffnungen);
}

#[test]
fn eine_unpassende_oeffnung_verwirft_die_ganze_reihe() {
    let mut p = raum();
    reihe("fenster_dk", 1., vec![abschnitt(1, 3., 0., 1)]).ausfuehren(&mut p).unwrap();
    let (vorher, schritte) = (ganz(&p), p.back.len());
    let faelle = [
        // Die letzte Öffnung läge hinter dem Wandende.
        (reihe("fenster_dk", 1., vec![abschnitt(3, 1., 2., 4)]), "Wandanfang"),
        // Trifft das vorhandene Fenster.
        (reihe("fenster_dk", 1., vec![abschnitt(3, 1., 2., 2), abschnitt(1, 2.5, 0., 1)]), "Keine Änderung"),
        // Zwei Abschnitte überlappen sich gegenseitig.
        (reihe("fenster_dk", 1., vec![abschnitt(3, 1., 2., 2), abschnitt(3, 1.5, 0., 1)]), "Keine Änderung"),
        (reihe("fenster_dk", 1., vec![abschnitt(3, 1., 0.8, 3)]), "Achsabstand"),
        (reihe("fenster_dk", 1., vec![abschnitt(9, 1., 2., 2)]), "keine Wand 9"),
        (reihe("fenster_dk", 1., vec![]), "keine Öffnung"),
        (reihe("fenster_dk", 1., vec![abschnitt(1, 1., 2., HOECHSTENS + 1)]), "Höchstens"),
        (reihe("fenster_xy", 1., vec![abschnitt(1, 1., 2., 1)]), "unbekannt"),
        (Reihe { abschnitte: vec![abschnitt(3, 1., 2., 2)], ..Reihe::default() }, "Vorbild"),
    ];
    for (r, teil) in faelle {
        let e = r.ausfuehren(&mut p).unwrap_err();
        assert!(e.contains(teil), "{teil}: {e}");
        assert!(ganz(&p) == vorher && p.back.len() == schritte, "{e}");
    }
}

#[test]
fn vorbild_wiederholt_masse_und_ausstattung() {
    let mut p = raum();
    let mut r = reihe("fenster_2", 0.9, vec![abschnitt(1, 1., 0., 1)]);
    r.hoehe = Some(1.1);
    r.band = Some(Seite::Links);
    r.ausfuehren(&mut p).unwrap();
    let erstes = fenster(&p)[0].clone();
    let wand = p.doc.items.iter().find(|i| i.id == 1).unwrap().clone();
    // 6,00 − 1,00 − 0,45 = 4,55 m bis zum Wandende, also zwei weitere.
    assert_eq!(Reihe::platz(&erstes, &wand, 1.8, false), 2);
    assert_eq!(Reihe::platz(&erstes, &wand, 1.8, true), 0);
    assert_eq!(Reihe::platz(&erstes, &wand, 0., false), 0);
    Reihe::fortsetzen(&p.doc, erstes.id, 1.8, 2, false).unwrap().ausfuehren(&mut p).unwrap();
    let alle = fenster(&p);
    assert_eq!(alle.len(), 3);
    for (n, f) in alle.iter().enumerate() {
        assert!((((f.a + f.b) * 0.5).x - (1. + 1.8 * n as f64)).abs() < 1e-6, "{f:?}");
        assert_eq!((f.height, f.sill), (erstes.height, erstes.sill));
        assert_eq!(p.book.oeffnungen.zu(f.id), p.book.oeffnungen.zu(erstes.id));
    }
    // Eine einfache Öffnung bleibt auch in der Reihe einfach.
    let mut p = raum();
    let item = crate::kern::opening(&p.doc, 1, Pt::new(1., 0.), Kind::Window, 0.8).unwrap();
    assert!(p.execute(&[crate::kern::Op::Add { item }]));
    let id = fenster(&p)[0].id;
    Reihe::fortsetzen(&p.doc, id, 1.5, 2, false).unwrap().ausfuehren(&mut p).unwrap();
    assert_eq!(fenster(&p).len(), 3);
    assert!(p.book.oeffnungen.is_empty());
}

#[test]
fn ki_agent_setzt_dieselbe_reihe() {
    let gut = json!({"auftrag": "reihe", "bauart": "fenster_dk", "breite": 1.0,
        "abschnitte": [{"wand": 1, "erste": 1.0, "abstand": 2.0, "anzahl": 3}, {"wand": 3, "erste": 2.0, "abstand": 0, "anzahl": 1}]});
    let mut unbekannt = gut.clone();
    unbekannt["abschnitte"][0]["wand"] = json!(77);
    let v = ablauf(&mut raum(), &Fall { fach: &REIHENAUFTRAG, gut: gut.clone(), unbekannt, stand });
    assert_eq!(v.betroffen, ["Wand 1", "Wand 3"]);
    let inhalt = v.aenderungen[0].nachher.as_deref().unwrap();
    assert!(inhalt.starts_with("3 Fenster 1,00 × ") && inhalt.contains("von 1,00 bis 5,00 m"), "{inhalt}");
    assert!(v.unsicher.iter().any(|t| t.contains("der Bauart")), "{v:?}");

    let (mut hand, mut agent) = (raum(), raum());
    reihe("fenster_dk", 1., vec![abschnitt(1, 1., 2., 3), abschnitt(3, 2., 0., 1)]).ausfuehren(&mut hand).unwrap();
    (REIHENAUFTRAG.ausfuehren)(&mut agent, &gut.to_string()).unwrap();
    assert!(ganz(&hand) == ganz(&agent));

    // Ohne Abschnitte und mit fremden Feldern entsteht nichts.
    let mut ohne = gut.clone();
    ohne.as_object_mut().unwrap().remove("abschnitte");
    operation(&mut raum(), &REIHENAUFTRAG, &gut, Some((ohne, "abschnitte")), stand);
    let mut fremd = gut;
    fremd["preis"] = json!(100);
    assert!((REIHENAUFTRAG.vorschau)(&raum(), &fremd.to_string()).is_err());
}
