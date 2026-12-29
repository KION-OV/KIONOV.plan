//! BIM-47 · Das Dach entsteht nach dem Wintergarten. Sollwerte in
//! Plan-Rust/Test/BIM-47/Handrechnung.md, Abschnitt 3.
use super::*;
use crate::baukoerper::dach::{daecher, vorgabe, Form};
use crate::platte::flaeche;

/// Haus 10 × 8 m mit Wintergarten an der Südwand, noch ohne Gebäude und Dach.
fn erst_der_garten() -> Box<Plan> {
    let mut p = leer("BIM-47");
    let (west, ost) = ((pt(0.2, 0.2), pt(0.2, 7.8)), (pt(9.8, 0.2), pt(9.8, 7.8)));
    zeichnen(&mut p, 2.8, &[(NORD, 0.4), (ost, 0.4), (SUED, 0.4), (west, 0.4)]).unwrap();
    let w = garten(angabe(&p));
    p.vorbau_setzen(&[w]).unwrap();
    p
}
fn flachdach(p: &mut Plan) -> String {
    let mut v = vorgabe(p, Form::Flach);
    v.ueberstand = 0.;
    p.dach_aus_gebaeude(pt(5., 4.), &v).unwrap()
}

#[test]
fn dach_nach_dem_wintergarten_endet_an_der_hauswand() {
    let mut p = erst_der_garten();
    p.create_building(None).unwrap();
    let h = p.book.house.as_ref().unwrap();
    near(flaeche(&h.levels[0].plate.outline), 72.96, "Z1 Bodenplatte");
    near(flaeche(&h.roof.outline), 72.96, "Z1 Dachplatte");

    let vorher = (p.doc.clone(), p.book.clone());
    let schritte = p.back.len();
    let bericht = flachdach(&mut p);
    assert_eq!(p.back.len(), schritte + 1, "Ein Rücknahmeschritt");
    assert!(!bericht.contains("Wintergarten"), "{bericht}");
    near(flaeche(&daecher(&p.book)[0].umriss), 80., "Z2");
    let s = stand(&p, "garten-1");
    assert!(s.gueltig() && s.hinweise.is_empty(), "{:?} {:?}", s.gruende, s.hinweise);

    // Dieselbe Lage wie bei einem Dach vor dem Wintergarten.
    let zuerst = haus();
    for q in &daecher(&zuerst.book)[0].umriss {
        assert!(daecher(&p.book)[0].umriss.iter().any(|x| x.dist(*q) < TOL), "{q:?}");
    }

    let (doc, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(daecher(&book), daecher(&p.book));
    assert_eq!((&doc, &book.vorbauten), (&p.doc, &p.book.vorbauten));

    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), vorher);
}

#[test]
fn dach_ueber_dem_wintergarten_wird_gemeldet() {
    let mut p = erst_der_garten();
    p.create_building(None).unwrap();
    let mut v = vorgabe(&p, Form::Flach);
    v.ueberstand = 0.;
    let bericht = p.dach_aus_umriss(vec![pt(0., 0.), pt(10., 0.), pt(10., 11.), pt(0., 11.)], &v).unwrap();
    assert!(bericht.contains("Hinweis zu Wintergarten Süd") && bericht.contains("überdeckt ihn auf 12,00 m²"), "{bericht}");
    let s = stand(&p, "garten-1");
    // Der Hinweis sperrt nichts, der Wintergarten bleibt gültig.
    assert!(s.gueltig(), "{:?}", s.gruende);
    assert_eq!(s.hinweise.len(), 1, "{:?}", s.hinweise);
    p.history(false);
    assert!(stand(&p, "garten-1").hinweise.is_empty());
}

#[test]
fn tiefer_ueberstand_schneidet_das_glasdach() {
    let mut p = erst_der_garten();
    p.create_building(None).unwrap();
    let mut v = vorgabe(&p, Form::Flach);
    v.ueberstand = 0.5;
    p.dach_aus_gebaeude(pt(5., 4.), &v).unwrap();
    // Auf dem Auflager bleibt über dem Glasdach Luft.
    assert!(stand(&p, "garten-1").hinweise.is_empty());
    // Einen Meter tiefer reicht der Überstand in das Glasdach.
    let mut b = p.book.clone();
    b.volumes.fit.as_mut().unwrap().daecher[0].traufe -= 1.;
    let s = auswerten(&p.doc, &b).into_iter().find(|s| s.id == "garten-1").unwrap();
    assert_eq!(s.hinweise.len(), 1, "{:?}", s.hinweise);
    assert!(s.hinweise[0].contains("schneidet das Glasdach"), "{:?}", s.hinweise);
}
