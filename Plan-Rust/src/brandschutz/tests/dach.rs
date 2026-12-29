//! BIM-47 · Lichtkuppel und Lüfter in der Abschnittsgrenze zum Dach.
//! Handrechnung in Plan-Rust/Test/BIM-47/Handrechnung.md, Abschnitt 1.
use super::*;
use crate::brandschutz::teile::Bauteilart;
use crate::dacheinbau::tests::platte::{flachdach_ueber, im_flachdach};
use crate::dacheinbau::Art;

const DACH1: Paar = [BA1, Seite::Aussen];
const DACH2: Paar = [BA2, Seite::Aussen];

/// BA 1 liegt oben links, BA 2 oben rechts. Die zweite Kuppel sitzt mittig
/// über der Wand zwischen beiden.
fn dachhaus() -> Box<Plan> {
    let mut p = haus();
    flachdach_ueber(&mut p, 10., 6.);
    anlegen(&mut p, "West", &[(1, A)]);
    anlegen(&mut p, "Ost", &[(1, B)]);
    p
}
fn einsetzen(p: &mut Plan) {
    p.dacheinbau_setzen(&[
        im_flachdach(Art::Lichtkuppel, "kuppel-a", "Lichtkuppel 1", 7.5, 4.),
        im_flachdach(Art::Lichtkuppel, "kuppel-b", "Lichtkuppel 2", 4., 4.5),
        im_flachdach(Art::Luefter, "luefter", "Lüfter 1", 2., 3.),
    ])
    .unwrap();
}
fn hinweis(a: &Auswertung, teil: &str) -> bool {
    a.grenzen.hinweise.iter().any(|h| h.contains(teil))
}

#[test]
fn einbauten_gehen_von_der_dachflaeche_ab() {
    let mut p = dachhaus();
    let leer = stand(&p);
    nah(wert(&leer, DACH1, "decke_netto"), 24., "Dach BA 1");
    nah(wert(&leer, DACH2, "decke_netto"), 32., "Dach BA 2");
    assert!(!hinweis(&leer, "öffnet das Dach"));

    einsetzen(&mut p);
    let a = stand(&p);
    for (paar, einbauten, netto) in [(DACH1, 0.751_272, 23.248_728), (DACH2, 2.159_568, 29.840_432)] {
        assert!((wert(&a, paar, "decke_einbauten") - einbauten).abs() < 1e-5);
        assert!((wert(&a, paar, "decke_netto") - netto).abs() < 1e-5);
        nah(wert(&a, paar, "decke_oeffnungen"), 0., "keine offene Stelle");
    }
    assert!(a.grenzen.luecken.is_empty(), "{:?}", a.grenzen.luecken);
    let teile = a.grenzen.bauteile(&p.book);
    // Die Kuppel über der Wand gehört zu beiden Abschnitten.
    let anzahl = |key: &str| teile.iter().filter(|b| b.key == key && b.art == Bauteilart::Dacheinbau).count();
    assert_eq!(["dacheinbau/kuppel-a", "dacheinbau/kuppel-b", "dacheinbau/luefter"].map(anzahl), [1, 2, 1]);
    assert!(hinweis(&a, "Lichtkuppel 1 öffnet das Dach über BA 2 auf 1,44 m²."), "{:?}", a.grenzen.hinweise);
    assert!(hinweis(&a, "Lichtkuppel 2 liegt über BA 1 und BA 2."));
    assert!(hinweis(&a, "Lüfter 1 öffnet das Dach über BA 1 auf 0,03 m²."));
    // Im Schnitt ist die Kuppel bei y 4 von x 6,9 bis 8,1 gestrichelt.
    let s = schnitt(&a.grenzen, Pt::new(0., 4.), Pt::new(10., 4.));
    assert!(s.linien.iter().any(|l| l.offen && (l.von[0] - 6.9).abs() < 1e-5 && (l.bis[0] - 8.1).abs() < 1e-5));

    p.history(false);
    let a = stand(&p);
    nah(wert(&a, DACH1, "decke_netto"), 24., "nach Rücknahme");
    assert_eq!(a.eingaberevision, leer.eingaberevision);
}

#[test]
fn beleg_zur_lichtkuppel_mit_speichern_und_ruecknahme() {
    let mut p = dachhaus();
    einsetzen(&mut p);
    let ohne = p.book.brandschutz.clone();
    for art in [Belegart::Anforderung, Belegart::Vorhanden] {
        let wert = Wert { minuten: 30., klasse: String::new(), quelle: "Prüfwert".into(), stand: "BIM-47".into() };
        Auftrag::Belegen { bauteil: "dacheinbau/kuppel-a".into(), art, wert }.ausfuehren(&mut p).unwrap();
    }
    assert!(!hinweis(&stand(&p), "Lichtkuppel 1 öffnet"));
    assert!(hinweis(&stand(&p), "Lichtkuppel 2 öffnet"));
    let (doc, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(book.brandschutz, p.book.brandschutz);
    let a = auswerten(&doc, &book, None).unwrap();
    assert!((wert(&a, DACH2, "decke_netto") - 29.840_432).abs() < 1e-5);
    p.history(false);
    p.history(false);
    assert_eq!(p.book.brandschutz, ohne);
    assert!(hinweis(&stand(&p), "Lichtkuppel 1 öffnet"));
}

#[test]
fn leitung_durch_den_luefter_hat_dort_ihren_durchbruch() {
    let mut p = dachhaus();
    einsetzen(&mut p);
    let z = p.book.house.as_ref().unwrap().z(1);
    let steig = |tag: &str, x: f64, y: f64, mass: [f64; 2]| Strecke {
        tag: tag.into(),
        system: "Probe".into(),
        mass,
        von: (Pt::new(x, y), z + 1.),
        bis: (Pt::new(x, y), z + 6.),
    };
    let strecken = [
        steig("S-90", 2., 3., [0.1, 0.1]),
        steig("S-91", 2., 3., [0.25, 0.25]),
        steig("S-92", 7.5, 4., [0.1, 0.1]),
        steig("S-93", 1., 1., [0.1, 0.1]),
    ];
    let mut g = ableiten(&p.doc, &p.book);
    let d = durchdringungen(&p.book, &strecken, &mut g);
    assert_eq!(d.iter().map(|d| d.leitung.as_str()).collect::<Vec<_>>(), ["S-93"]);
    let oeffnung = |i: usize| g.deckendurchgaenge[i].oeffnung.clone().unwrap();
    assert_eq!(g.deckendurchgaenge.len(), 2);
    assert_eq!(oeffnung(0), ("Lüfter 1".to_owned(), true));
    assert_eq!(oeffnung(1), ("Lüfter 1".to_owned(), false));
    assert!(g.hinweise.iter().any(|h| h.contains("S-92") && h.contains("Lichtkuppel 1")));
}
