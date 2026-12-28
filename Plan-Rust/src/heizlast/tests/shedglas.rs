//! BIM-36 · Die Heizlast liest die Shedverglasung aus der Raumhülle. Sollwerte
//! aus Plan-Rust/Test/BIM-36/Shedverglasung.md.
use super::*;
use crate::baukoerper::dach::{
    shedglas::tests::{beispiel, halle},
    Aenderung,
};

const NAME: &str = "Dach 1 · Shedverglasung";

/// Raumhülle mit den Schlüsseln der Räume oben und unten im Plan.
fn lesen(doc: &Doc, book: &Book) -> (Raumhuelle, String, String) {
    let m = Raumhuelle::lesen(doc, book);
    let mut r: Vec<_> = m.zonen.iter().map(|z| (z.mitte.y, z.key.clone())).collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(r.len(), 2);
    let unten = r.remove(1).1;
    (m, r.remove(0).1, unten)
}
fn rechne(m: &Raumhuelle, werte: &[Auftrag]) -> Bilanz {
    let (h, _) = anwenden(werte, m, &Heizung::default()).unwrap();
    Bilanz::neu(m, &Lueftung::default(), &h, &mut Rechenstand::default()).unwrap()
}

#[test]
fn waermestrom_durch_die_shedverglasung() {
    let (mut p, dach) = halle(Some((Pt::new(0.18, 3.), Pt::new(9.82, 3.))));
    let (m, oben, unten) = lesen(&p.doc, &p.book);
    let mut werte = vec![
        projekt(Groesse::Aussentemperatur, -10.),
        projekt(Groesse::Erdreichtemperatur, 10.),
        projekt(Groesse::Luftwaerme, 0.34),
        temperatur(&oben, 20.),
        temperatur(&unten, 20.),
        wechsel(&oben, 0.5),
        wechsel(&unten, 0.5),
        uwert(&m, Art::Aussenwand, 0.2),
        uwert(&m, Art::Innenwand, 1.),
        uwert(&m, Art::Dach, 0.2),
        uwert(&m, Art::Boden, 0.3),
        Auftrag::Gegenseite { bauteile: bauteile(&m, Art::Dach), wert: 0., quelle: quelle() },
    ];
    // Ohne Eingabe bleibt der U-Wert offen.
    let b = rechne(&m, &werte);
    for key in [&oben, &unten] {
        let z = b.raum(key).unwrap();
        assert!(offen(z, &format!("U-Wert von {NAME} 1 fehlt")), "{:?}", z.offen);
        assert_eq!(z.summe, None);
    }

    let pruefe = |b: &Bilanz| {
        for (key, soll) in [(&oben, 194.113_994), (&unten, 323.523_323)] {
            let z = b.raum(key).unwrap();
            assert!(z.offen.is_empty(), "{:?}", z.offen);
            let glas = z.teile.iter().filter(|t| t.angaben.name.starts_with(NAME));
            let ist: f64 = glas.map(|t| t.phi.unwrap()).sum();
            assert!((ist - soll).abs() < 1e-5, "{ist} statt {soll}");
        }
    };
    // Mit belegten Angaben am Dach.
    p.dach_setzen(Aenderung::Shedglas { dach, angaben: Some(beispiel()) }).unwrap();
    pruefe(&rechne(&lesen(&p.doc, &p.book).0, &werte));
    // Oder mit einer Eingabe in der Heizlast, wenn am Dach nichts steht.
    p.history(false);
    werte.push(uwert(&m, Art::Fenster, 1.3));
    pruefe(&rechne(&m, &werte));
}
