//! PLN-11 · Vergleich an kleinen Zeichnungen mit Sollwerten von Hand.
use super::*;

const TINTE: u32 = 0x172b3b;
/// Rahmen 100 × 50 mm mit einer Trennlinie bei `x`.
fn bild(x: f32) -> Drawing {
    let mut d = Drawing::default();
    d.border(Rect::from_min_max(pos2(0., 0.), pos2(100., 50.)), TINTE, 0.25);
    d.line(pos2(x, 0.), pos2(x, 50.), 0.25, TINTE);
    d
}
fn gegen(alt: &Drawing, neu: &Drawing, art: Lesart) -> Vergleich {
    vergleichen(alt, neu, neu, art)
}

#[test]
fn verschobene_linie_ergibt_einen_bereich_mit_rand() {
    let v = gegen(&bild(20.), &bild(21.), Lesart::Zeichnung);
    // x 20 bis 21, y 0 bis 50, jeweils 2 mm Rand.
    assert_eq!(v.bereiche.len(), 1, "{v:?}");
    let (r, soll) = (v.bereiche[0].rahmen(), Rect::from_min_max(pos2(18., -2.), pos2(23., 52.)));
    assert!(r.min.distance(soll.min) < 0.05 && r.max.distance(soll.max) < 0.05, "{r:?}");
    assert!(gegen(&bild(20.), &bild(20.01), Lesart::Zeichnung).gleich());
}
#[test]
fn wandernder_nullpunkt_ist_keine_aenderung() {
    let mut neu = bild(20.);
    neu.translate(vec2(7., 3.));
    assert!(gegen(&bild(20.), &neu, Lesart::Zeichnung).gleich());
}
#[test]
fn geteilte_linie_und_verdeckte_linie_zaehlen_nicht() {
    let mut geteilt = bild(20.);
    geteilt.marks.pop();
    geteilt.line(pos2(20., 0.), pos2(20., 30.), 0.25, TINTE);
    geteilt.line(pos2(20., 30.), pos2(20., 50.), 0.25, TINTE);
    assert!(gegen(&bild(20.), &geteilt, Lesart::Zeichnung).gleich());
    let verdeckt = |x: f32| {
        let mut d = bild(20.);
        d.line(pos2(x, 10.), pos2(x, 40.), 0.25, TINTE);
        d.fill(Rect::from_min_max(pos2(50., 5.), pos2(90., 45.)), 0xffffff);
        d
    };
    assert!(gegen(&verdeckt(60.), &verdeckt(70.), Lesart::Zeichnung).gleich());
}
#[test]
fn andere_zerlegung_derselben_flaeche_ist_keine_aenderung() {
    let ecken = [pos2(10., 10.), pos2(40., 10.), pos2(40., 30.), pos2(10., 30.)];
    let flaeche = |dreiecke: [[usize; 3]; 2]| {
        let mut d = bild(60.);
        for t in dreiecke {
            d.path(t.map(|i| ecken[i]), 0xe5e8e7, 0.);
        }
        d
    };
    let (a, b) = (flaeche([[0, 1, 2], [0, 2, 3]]), flaeche([[0, 1, 3], [1, 2, 3]]));
    assert!(gegen(&a, &b, Lesart::Zeichnung).gleich());
}
#[test]
fn text_zaehlt_mit_inhalt_und_nicht_mit_seinem_platz() {
    let namen = |a: &str, b: &str, dx: f32| {
        let mut d = bild(50.);
        d.text(25. + dx, 25., a, 2.5, TINTE, false, 0);
        d.text(75., 25., b, 2.5, TINTE, false, 0);
        d
    };
    let alt = namen("Bad", "Küche", 0.);
    assert!(gegen(&alt, &namen("Bad", "Küche", 6.), Lesart::Zeichnung).gleich());
    let wert = gegen(&alt, &namen("Bad", "Wohnen", 0.), Lesart::Zeichnung);
    assert!(wert.bereiche.len() == 1 && wert.bereiche[0].art == Art::Angabe, "{wert:?}");
    assert!((wert.bereiche[0].rahmen().center().x - 75.).abs() < 0.1);
    // Vertauschte Räume sind zwei geänderte Angaben.
    assert_eq!(gegen(&alt, &namen("Küche", "Bad", 0.), Lesart::Zeichnung).bereiche.len(), 2);
}
#[test]
fn neue_listenzeile_schiebt_die_uebrigen_nur_weiter() {
    let liste = |zeilen: &[(&str, &str)]| {
        let mut d = Drawing::default();
        for (i, (nr, name)) in zeilen.iter().enumerate() {
            d.text(5., 10. + 6. * i as f32, *nr, 2.5, TINTE, false, 0);
            d.text(40., 10. + 6. * i as f32, *name, 2.5, TINTE, false, 0);
        }
        d
    };
    let alt = liste(&[("1", "Tür"), ("2", "Fenster")]);
    let v = gegen(&alt, &liste(&[("0", "Tor"), ("1", "Tür"), ("2", "Fenster")]), Lesart::Liste);
    assert_eq!(v.bereiche.len(), 2, "{v:?}");
    assert!(v.bereiche.iter().all(|b| (b.rahmen().center().y - 10.).abs() < 0.1) && !v.entfallen);
    let v = gegen(&alt, &liste(&[("1", "Tür")]), Lesart::Liste);
    assert!(v.bereiche.is_empty() && v.entfallen);
    let v = gegen(&alt, &liste(&[("1", "Tür"), ("2", "Glaswand")]), Lesart::Liste);
    assert_eq!(v.bereiche.len(), 1);
}
