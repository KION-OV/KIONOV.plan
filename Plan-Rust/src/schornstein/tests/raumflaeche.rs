//! BIM-47 · Der Zug nimmt Räumen Grundfläche weg. Sollwerte in
//! `Test/BIM-47/Handrechnung.md`, Abschnitt 7.
use super::*;
use crate::teilgeschoss;

/// Raumfläche je Geschoss. Das Prüfhaus hat einen Raum je Geschoss.
fn flaechen(p: &Plan) -> [f64; 2] {
    let h = p.book.house.as_ref().unwrap();
    [0, 1].map(|i| {
        let r = teilgeschoss::raeume(h.doc(&p.doc, i), &p.book, i);
        assert_eq!(r.len(), 1);
        r[0].flaeche
    })
}
#[track_caller]
fn beide(p: &Plan, soll: [f64; 2]) {
    for (a, b) in flaechen(p).into_iter().zip(soll) {
        nah(a, b);
    }
}

#[test]
fn zug_verkleinert_die_raeume_aller_geschosse() {
    let mut p = leer();
    beide(&p, [69.56; 2]);
    probe::tu(&mut p, &probe::zug());
    beide(&p, [69.3664; 2]);

    // Mengen, Brandschutz und Flächenberechnung nennen denselben Wert.
    let s = crate::mengen::summen(&p.doc, &p.book, 1);
    nah(s.raumflaeche, 138.7328);
    nah(s.treppenoeffnung, 0.);
    for r in crate::brandschutz::raeume(&p.doc, &p.book) {
        nah(r.abzug, 0.1936);
    }
    for r in &crate::einheiten::rechnen(&p.doc, &p.book).raeume {
        nah(r.flaeche, 69.3664);
    }
    // Speichern und Öffnen, danach zurück.
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    let mut q = ohne_dach();
    q.load_project(d, b, "BIM-47");
    beide(&q, [69.3664; 2]);
    p.history(false);
    beide(&p, [69.56; 2]);
}

#[test]
fn nur_der_teil_im_raum_zaehlt() {
    let mut p = leer();
    probe::tu(&mut p, &probe::zug());
    let mut am = |x: f64, y: f64, fuss: f64| {
        let z = p.book.schornsteine.zuege.values_mut().next().unwrap();
        (z.ort, z.fuss) = (Pt::new(x, y), fuss);
        flaechen(&p)
    };
    // Zur Hälfte in der Westwand.
    let halb = am(0.3, 2.5, 0.);
    // Im Keller 0,50 m unter der Decke aufgehängt, darüber wie zuvor.
    let hoch = am(6., 2.5, 1.8);
    for (ist, soll) in halb.into_iter().chain(hoch).zip([69.4632, 69.4632, 69.56, 69.3664]) {
        nah(ist, soll);
    }
}

#[test]
fn im_luftraum_zaehlt_der_zug_nicht_doppelt() {
    let mut p = leer();
    probe::tu(&mut p, &probe::zug());
    // Luftraum 2 × 2 m um den Zug, offen ist der Boden des Erdgeschosses.
    let kontur = [(5., 1.5), (7., 1.5), (7., 3.5), (5., 3.5)].map(|(x, y)| Pt::new(x, y)).to_vec();
    teilgeschoss::auftrag::Auftrag::Bereich { art: teilgeschoss::Art::Luftraum, ebene: 0, bis: None, kontur }
        .ausfuehren(&mut p)
        .unwrap();
    beide(&p, [69.3664, 65.56]);
}
