//! Bausteine der Ausführungspläne. Alle Sollwerte sind von Hand gerechnet,
//! siehe `Test/PLN-13/Handrechnung.md`.
use super::mass::{abschnitte, klartext, lesen, mm, ordnen, schreiben, ungenau, Kette, Zahl};
use super::schraffur::{fuellen, Baustoff};
use super::*;
use crate::planblatt::{Drawing, Mark};
use eframe::egui::{pos2, vec2, Pos2};

fn stil(schreibweise: Schreibweise) -> Stil {
    Stil { massstab: 50, schreibweise, sprachraum: Sprachraum::Deutschland, zahlen: 1 }
}
fn zahl(text: &str, hoch: &str) -> Zahl {
    Zahl { text: text.into(), hoch: hoch.into() }
}

#[test]
fn masse_wie_auf_der_baustelle() {
    let s = stil(Schreibweise::Baumass);
    for (n, text, hoch) in [
        (0, "0", ""),
        (5, "0", "5"),
        (90, "9", ""),
        (115, "11", "5"),
        (365, "36", "5"),
        (885, "88", "5"),
        (999, "99", "9"),
        (1000, "1,00", ""),
        (1135, "1,13", "5"),
        (2010, "2,01", ""),
        (12345, "12,34", "5"),
        (-115, "-11", "5"),
    ] {
        assert_eq!(schreiben(n, &s), zahl(text, hoch), "{n}");
        assert_eq!(lesen(&zahl(text, hoch), Schreibweise::Baumass), Some(n), "{n}");
    }
    let m = stil(Schreibweise::Millimeter);
    assert_eq!(schreiben(1135, &m), zahl("1135", ""));
    assert_eq!(lesen(&zahl("1135", ""), Schreibweise::Millimeter), Some(1135));
    assert_eq!(schreiben(2010, &Stil { zahlen: 2, ..s }).text, "2.01");
    assert_eq!(lesen(&zahl("2,0", ""), Schreibweise::Baumass), None);
    assert_eq!([klartext(1135, &s), klartext(365, &s), klartext(90, &s)], ["1,135 m", "36,5 cm", "9 cm"]);
    assert_eq!(klartext(365, &m), "365 mm");
}

/// Drei Drittel von 1 m sind 333,3 mm. Einzeln gerundet fehlte ein Millimeter.
#[test]
fn kette_ergibt_das_gesamtmass() {
    let s = [0.2, 0.2 + 1. / 3., 0.2 + 2. / 3., 1.2];
    assert_eq!(abschnitte(&s), [333, 334, 333]);
    assert_eq!(abschnitte(&s).iter().sum::<i64>(), mm(1.0));
    assert_eq!(ungenau(&s), [1]);
    assert_eq!(ordnen(vec![3., 1., 1.0002, f64::NAN, 2.]), [1., 2., 3.]);
}

#[test]
fn kette_schreibt_masse_und_hoehen() {
    let s = stil(Schreibweise::Baumass);
    let mut d = Drawing::default();
    let k = Kette::neu(pos2(10., 20.), vec2(1., 0.), &[0., 1.135, 1.5], "probe").hoehe(1.135, 0., 2.01);
    let g = k.zeichnen(&mut d, &s).unwrap();
    assert_eq!(g.zahlen, [zahl("1,13", "5"), zahl("36", "5")]);
    assert_eq!(g.hoehen, [Some(zahl("2,01", "")), None]);
    let texte: Vec<_> = d.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect();
    assert_eq!(texte, ["1,13", "5", "36", "5", "2,01"]);
    // 1,5 m sind bei 1:50 dreißig Millimeter.
    assert!((k.ort(&s, 1.5).x - 40.).abs() < 1e-4);
    // Zahl und Hochzahl wandern zusammen.
    assert_eq!(d.namen.len(), 3);
    assert_eq!(d.namen[0].bis - d.namen[0].von, 2);
    assert!(Kette::neu(pos2(0., 0.), vec2(1., 0.), &[1.], "leer").zeichnen(&mut d, &s).is_none());
}

fn laenge(d: &Drawing) -> f32 {
    d.marks
        .iter()
        .map(|m| if let Mark::Path(p, ..) = m { p.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() } else { 0. })
        .sum()
}
/// Quadrat 20 × 20 mm mit Loch 10 × 10 mm, eine Schar im Abstand 0,9 mm.
/// Die Linien füllen Fläche durch Abstand: (400 - 100) / 0,9 = 333 mm.
#[test]
fn schraffur_spart_loecher_aus() {
    let r = |a: f32, b: f32| vec![pos2(a, a), pos2(b, a), pos2(b, b), pos2(a, b)];
    let mut d = Drawing::default();
    let s = stil(Schreibweise::Baumass);
    fuellen(&mut d, &s, &[r(0., 20.), r(5., 15.)], Some(Baustoff::HolzLaengs), vec2(1., 0.));
    let l = laenge(&d);
    assert!((l - 333.3).abs() < 20., "{l}");
    for m in &d.marks {
        let Mark::Path(p, ..) = m else { panic!("Text in der Schraffur") };
        let c: Pos2 = p[0] + (p[1] - p[0]) * 0.5;
        assert!(!(c.x > 5. && c.x < 15. && c.y > 5. && c.y < 15.), "{c:?}");
    }
    let mut leer = Drawing::default();
    fuellen(&mut leer, &s, &[r(0., 20.)], None, vec2(1., 0.));
    assert!(leer.marks.is_empty());
}

#[test]
fn baustoffe_aus_namen() {
    for (name, stoff) in [
        ("Stahlbeton", Some(Baustoff::Stahlbeton)),
        ("Beton unbewehrt", Some(Baustoff::Beton)),
        ("Porenbeton PP2", Some(Baustoff::Mauerwerk)),
        ("Holzfaserdämmung", Some(Baustoff::DaemmungWeich)),
        ("Gefälledämmung XPS", Some(Baustoff::DaemmungHart)),
        ("Zementestrich", Some(Baustoff::Estrich)),
        ("Dachziegel", Some(Baustoff::Belag)),
        ("Brettsperrholz", Some(Baustoff::HolzQuer)),
        ("Stehfalzblech", Some(Baustoff::Stahl)),
        ("Dampfsperre", Some(Baustoff::Bahn)),
        ("Irgendwas", None),
    ] {
        assert_eq!(Baustoff::aus_name(name), stoff, "{name}");
    }
}

#[test]
fn kuerzel_je_sprachraum() {
    use hoehe::Angabe::*;
    let k = |s| [Bruestung, Fertigboden, Rohdecke, RohdeckeUnten].map(|a| a.kuerzel(s));
    assert_eq!(k(Sprachraum::Deutschland), ["BRH", "OKFF", "OKRD", "UKD"]);
    assert_eq!(k(Sprachraum::Oesterreich), ["PH", "FBOK", "RDOK", "DUK"]);
    assert_eq!(k(Sprachraum::Suedtirol), k(Sprachraum::Deutschland));
    assert_eq!(Bruestung.erklaerung(Sprachraum::Suedtirol), "Brüstungshöhe / altezza del parapetto");
}

/// Ohne Wahl steht nichts in der Projektdatei, ältere Dateien öffnen sich.
#[test]
fn vorgabe_bleibt_ungespeichert() {
    let b = Book::default();
    let v = serde_json::to_value(&b).unwrap();
    assert!(v.get("ausfuehrung").is_none());
    let alt: Book = serde_json::from_value(v).unwrap();
    assert!(alt.ausfuehrung.is_empty());
    let neu = Vorgaben { schreibweise: Schreibweise::Millimeter, ..Default::default() };
    let t = serde_json::to_string(&neu).unwrap();
    assert_eq!(t, r#"{"schreibweise":"millimeter"}"#);
    assert_eq!(serde_json::from_str::<Vorgaben>(&t).unwrap(), neu);
}

/// Zwei Wände, die sich an der Gehrung um 0,2 mm verfehlen, geben eine Ecke
/// ohne schrägen Strich. Eine echte Nische von 5 cm bleibt.
#[test]
fn haarspalt_an_der_gehrung_wird_geschlossen() {
    let p = crate::kern::Pt::new;
    let a = vec![vec![vec![[0., 0.], [4., 0.], [3.7, 0.3], [0.3, 0.3]]]];
    let b = vec![vec![vec![[0., 0.0002], [0.3, 0.2999], [0.3, 3.], [0., 3.]]]];
    let ecke = super::rohbau::sammeln([&a, &b].into_iter());
    assert_eq!((ecke.len(), ecke[0].len()), (1, 1));
    // Kein Punkt des Umrisses liegt auf der Gehrung zwischen den Ecken.
    let schraeg = |q: &[f64; 2]| (q[0] - q[1]).abs() < 0.001 && q[0] > 0.01 && q[0] < 0.29;
    let kanten = |r: &Vec<[f64; 2]>| {
        (0..r.len()).any(|i| {
            let (s, t) = (r[i], r[(i + 1) % r.len()]);
            schraeg(&[(s[0] + t[0]) * 0.5, (s[1] + t[1]) * 0.5])
        })
    };
    assert!(!kanten(&ecke[0][0]), "{ecke:?}");
    // Vier Wände um einen Raum, an einer Ecke mit durchgehendem Spalt: Es
    // bleiben der äußere Umriss und der Raum als zwei Rechtecke.
    let ring = [[0., 0.], [4., 0.], [4., 3.], [0., 3.], [0., 0.0002], [0.3, 0.3002], [0.3, 2.7], [3.7, 2.7], [3.7, 0.3], [0.3, 0.3]];
    let raum = super::rohbau::ohne_spalt(vec![vec![ring.to_vec()]]);
    assert_eq!(raum[0].iter().map(Vec::len).collect::<Vec<_>>(), [4, 4], "{raum:?}");
    let nische = crate::ausbau::geometrie::aus_kontur(&[
        p(0., 0.), p(1., 0.), p(1., 0.3), p(0.55, 0.3), p(0.55, 0.1), p(0.5, 0.1), p(0.5, 0.3), p(0., 0.3),
    ]);
    let danach = super::rohbau::sammeln([&nische].into_iter());
    assert_eq!(danach[0][0].len(), 8);
}
