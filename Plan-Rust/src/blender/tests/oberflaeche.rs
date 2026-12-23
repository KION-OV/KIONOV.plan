//! Abnahme: eine gezielt geänderte Oberfläche zurückführen, alles andere
//! bleibt identisch. Dazu Verschneidung, Freiform und Geschosshöhe.
use super::*;

#[test]
fn eine_oberflaeche_aendern_und_alles_andere_behalten() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d).unwrap();
    assert!(q.sperren.is_empty(), "{:?}", q.sperren);
    let z = &q.zeilen[0];
    assert_eq!(z.stand, Stand::Geaendert, "{z:?}");
    assert!(z.fehler.is_empty(), "{:?}", z.fehler);
    let v = z.vergleich.as_ref().unwrap();
    let (n, weit) = v.bewegt.unwrap();
    assert_eq!(n, 2);
    nah(weit, 0.5, 1e-6);
    // Von Hand: 8 m³ + 4 · 2 · 0,5 / 2 = 10 m³.
    let neu = z.nachher.unwrap();
    nah(neu.volumen, 10., 1e-5);
    // Boden 8, Oberseite 2 · √16,25, Stirnseiten 2 und 3, zweimal 5 m².
    nah(z.vorher.flaeche, 28., 1e-9);
    nah(neu.flaeche, 23. + 2. * 16.25f64.sqrt(), 1e-5);
    assert_eq!(q.zeilen[1].stand, Stand::Unveraendert);
    assert_eq!(q.anzahl(Stand::Geaendert), 1);

    let (doc, vor) = (p.doc.clone(), p.book.clone());
    let koerper = vor.solids.mesh(&vor, 0., None).len();
    // Der unveränderte Sockel darf nicht mitgehen, auch nicht gemeinsam.
    let beide = Vorgang::Uebernehmen { teile: vec![1, 2] };
    assert!(p.blender_ausfuehren(&beide, Some(&q)).is_err());
    assert!(p.book == vor);
    let eine = Vorgang::Uebernehmen { teile: vec![1] };
    p.blender_ausfuehren(&eine, Some(&q)).unwrap();

    // Außer der neuen Variante ist das ganze Projektbuch gleich.
    assert!(p.doc == doc);
    let mut rest = p.book.clone();
    rest.blender.varianten.clear();
    assert!(rest == vor);
    assert_eq!(p.book.solids.mesh(&p.book, 0., None).len(), koerper);
    let w = &p.book.blender.varianten[0];
    let alt = &vor.blender.abgaben[0].teile[0];
    assert_eq!((w.quelle.clone(), w.teil), (alt.quelle.clone(), 1));
    assert_eq!(w.name, "Bank süd · Variante 1");
    assert_eq!(w.datei, DATEI);
    // Nicht bewegte Punkte sind bitgleich, ebenso alle Dreiecksverweise.
    let gleich = w
        .netz
        .punkte
        .iter()
        .zip(&alt.netz.punkte)
        .filter(|(a, b)| a == b)
        .count();
    assert_eq!(gleich, alt.netz.punkte.len() - 2);
    assert_eq!(w.netz.flaechen, alt.netz.flaechen);

    let nach = p.book.clone();
    p.history(false);
    assert!(p.book == vor);
    p.history(true);
    assert!(p.book == nach);
}

#[test]
fn varianten_zeigen_umbenennen_und_entfernen() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.25);
    let q = zurueck(&p, &d).unwrap();
    let eine = Vorgang::Uebernehmen { teile: vec![1] };
    p.blender_ausfuehren(&eine, Some(&q)).unwrap();
    // Dieselbe Datei noch einmal prüfen und ein zweites Mal übernehmen.
    let q = zurueck(&p, &d).unwrap();
    p.blender_ausfuehren(&eine, Some(&q)).unwrap();
    let id = p.book.blender.varianten[0].id.clone();
    assert_eq!(p.book.blender.varianten[1].name, "Bank süd · Variante 2");

    let je = p.book.blender.varianten[0].netz.flaechen.len();
    let zahl = |b: &Book, nur| b.blender.flaechen(b, 0., nur).len();
    assert_eq!(zahl(&p.book, None), 2 * je);
    let aus = Vorgang::Zeigen {
        variante: id.clone(),
        sichtbar: false,
    };
    let vor = p.book.blender.clone();
    p.blender_ausfuehren(&aus, None).unwrap();
    assert_eq!(zahl(&p.book, None), je);
    assert_eq!(zahl(&p.book, Some(0)), je);
    assert_eq!(zahl(&p.book, Some(1)), 0);
    assert!(!vor.gleiche_ansicht(&p.book.blender));
    assert_eq!(p.book.blender.sichtbare().varianten.len(), 1);

    let weg = Vorgang::AbgabeEntfernen {
        abgabe: q.abgabe.clone(),
    };
    assert!(p.blender_ausfuehren(&weg, None).is_err());
    for v in p.book.blender.varianten.clone() {
        p.blender_ausfuehren(&Vorgang::Entfernen { variante: v.id }, None)
            .unwrap();
    }
    p.blender_ausfuehren(&weg, None).unwrap();
    assert!(p.book.blender.is_empty());
    // Ohne festgehaltene Abgabe gibt es keine Rückgabe mehr.
    assert!(zurueck(&p, &d).is_err());
}

#[test]
fn verschneidung_geht_als_nettoform_hinaus() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(
        Doc {
            items: vec![wand()],
        },
        Book::default(),
        "CAD-12 Schnitt",
    );
    let mut b = p.book.clone();
    quader(&mut b, "ziel-1", "Block", [2., 3., 0.], [4., 2., 1.], 0);
    quader(&mut b, "werk-1", "Schacht", [3., 3.5, -1.], [1., 1., 3.], 0);
    let link = serde_json::json!({
        "name": "Aussparung", "tool": "werk-1", "targets": ["ziel-1"],
        "operation": "difference", "offset": [0., 0., 0.]
    });
    b.cuts
        .0
        .insert("schnitt-1".into(), serde_json::from_value(link).unwrap());
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let d = oeffnen(&abgeben(&mut p));
    let teile = &p.book.blender.abgaben[0].teile;
    assert_eq!(teile.len(), 1);
    assert_eq!(teile[0].quelle, Quelle::Verschneidung("ziel-1".into()));
    // Von Hand: 8 m³ − 1 · 1 · 1 m = 7 m³.
    let z = teile[0].netz.zustand();
    assert!(z.geschlossen(), "{z:?}");
    nah(z.volumen, 7., 1e-6);
    let q = zurueck(&p, &d).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Unveraendert, "{q:?}");
}

/// Grenzfall: Eine offene Fläche hat kein Volumen und darf Ränder haben.
#[test]
fn offene_freiformreferenz_behaelt_ihre_vorlage() {
    let mut p = projekt();
    p.sample_site();
    let mut d = oeffnen(&abgeben(&mut p));
    let nr = p.book.blender.abgaben[0]
        .teile
        .iter()
        .find(|t| t.quelle == Quelle::Freiform)
        .unwrap()
        .nr;
    let q = zurueck(&p, &d).unwrap();
    assert_eq!(q.anzahl(Stand::Unveraendert), 3, "{q:?}");
    d[nr as usize].punkte[2][2] += 0.4;
    let q = zurueck(&p, &d).unwrap();
    let z = q.zeile(nr).unwrap();
    assert_eq!(z.stand, Stand::Geaendert, "{z:?}");
    assert!(!z.vorher.geschlossen() && z.vorher.randkanten > 0);
    assert!(z.fehler.is_empty(), "{:?}", z.fehler);
    let platz = p.book.site.clone();
    let v = Vorgang::Uebernehmen { teile: vec![nr] };
    p.blender_ausfuehren(&v, Some(&q)).unwrap();
    assert!(p.book.site == platz);
    assert!(p.book.blender.varianten[0].ebene.is_none());
}

#[test]
fn variante_folgt_der_geschosshoehe() {
    let (doc, b) = crate::wohnhaus::project().unwrap();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.show_residence(doc, b);
    let mut b = p.book.clone();
    quader(&mut b, BANK, "Bank", [2., 3., 0.], [4., 2., 1.], 1);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let mut d = oeffnen(&abgeben(&mut p));
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d).unwrap();
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    p.blender_ausfuehren(&v, Some(&q)).unwrap();
    let tief = |b: &Book| {
        b.blender
            .flaechen(b, 0., Some(1))
            .iter()
            .flat_map(|f| f.points.map(|(_, z)| z))
            .fold(f64::MAX, f64::min)
    };
    let alt = p.book.house.as_ref().unwrap().z(1);
    nah(tief(&p.book), alt, 1e-9);
    assert!(p.book.blender.flaechen(&p.book, 0., Some(0)).is_empty());
    let mut b = p.book.clone();
    let h = b.house.as_mut().unwrap();
    h.datum.offset += 0.3;
    nah(h.z(1), alt + 0.3, 1e-9);
    nah(tief(&b), alt + 0.3, 1e-9);
    // Eine andere Geschosshöhe ist keine Änderung des Bauteils.
    let q = pruefen(&b, 0, DATEI, &exportieren(&d)).unwrap();
    assert!(q.zeilen[0].hinweise.is_empty(), "{:?}", q.zeilen[0]);
}
