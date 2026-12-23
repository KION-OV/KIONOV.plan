//! Unabhängige Gegenprobe. Sie kennt nur die Rohmaße der Zeichnung, tastet
//! die Wandachsen in kurzen Schritten ab und benutzt keine Funktion des
//! Moduls.
use super::*;

const SCHRITT: f64 = 0.002;

struct Rechteck {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}
/// Grundfläche einer achsparallelen Wand.
fn grundflaeche(w: &Item) -> Rechteck {
    let h = w.thick * 0.5;
    let (qx, qy) = if (w.a.x - w.b.x).abs() < 1e-9 {
        (h, 0.)
    } else {
        (0., h)
    };
    Rechteck {
        x0: w.a.x.min(w.b.x) - qx,
        x1: w.a.x.max(w.b.x) + qx,
        y0: w.a.y.min(w.b.y) - qy,
        y1: w.a.y.max(w.b.y) + qy,
    }
}
/// Länge der oberen Wandachsen, unter denen keine der unteren Wände liegt.
fn offene_laenge(oben: &[Item], unten: &[&Item]) -> f64 {
    let flaechen: Vec<Rechteck> = unten.iter().map(|w| grundflaeche(w)).collect();
    let mut offen = 0.;
    for w in oben {
        let l = ((w.b.x - w.a.x).powi(2) + (w.b.y - w.a.y).powi(2)).sqrt();
        let n = (l / SCHRITT).round() as usize;
        for i in 0..n {
            let s = (i as f64 + 0.5) / n as f64;
            let (x, y) = (w.a.x + (w.b.x - w.a.x) * s, w.a.y + (w.b.y - w.a.y) * s);
            let getroffen = flaechen
                .iter()
                .any(|r| x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1);
            if !getroffen {
                offen += l / n as f64;
            }
        }
    }
    offen
}
fn obere(p: &Plan) -> Vec<Item> {
    p.book.house.as_ref().unwrap().doc(&p.doc, 1).items.clone()
}

/// Die untere Innenwand wandert von x = 4,00 bis 5,50. Offene Länge und
/// Versatz müssen zu den Rohmaßen passen.
#[test]
fn versetzte_waende_gegen_raster() {
    for x in [4., 4.05, 4.3, 4.9, 5.5] {
        let mut p = rohbau(x);
        angeben(&mut p, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], true);
        let a = stand(&p);
        let unten: Vec<&Item> = p.doc.items.iter().collect();
        let soll = offene_laenge(&obere(&p), &unten);
        let ist = a.wert("linien_1.laenge_offen");
        // Raster ±2 mm und Randzugabe 1 mm an jedem der Anschlüsse.
        assert!(
            (ist - soll).abs() < 0.02,
            "x = {x}: {ist:.3} statt {soll:.3}"
        );
        if x <= 4.1 {
            assert!(unterbrechungen(&a).is_empty(), "x = {x}");
            continue;
        }
        // Von Hand: 6 m abzüglich zweimal 0,10 m auf den Außenwänden.
        nah(ist, 5.798, "offene Länge der Innenwand");
        let b = einziger(&a);
        nah(b.laenge.unwrap(), ist, "Länge im Befund");
        nah(b.ort.x, 4., "Ort x");
        nah(b.ort.y, 3., "Ort y");
        let abstand = x - 0.1 - 4.;
        if abstand <= SUCHWEITE {
            assert_eq!(b.art, Befundart::Versetzt, "x = {x}");
            nah(b.versatz.unwrap(), abstand, "Versatz");
        } else {
            assert_eq!(b.art, Befundart::OhneUnterzug, "x = {x}");
        }
    }
}

/// Jede Kombination tragender und nicht tragender Wände im Erdgeschoss.
#[test]
fn alle_wandkombinationen_gegen_raster() {
    for auswahl in 0..32_u32 {
        let mut p = rohbau(4.);
        angeben(&mut p, &[6, 7, 8, 9, 10], true);
        let traegt = |id: &u32| auswahl & (1 << (id - 1)) != 0;
        let (ja, nein): (Vec<u32>, Vec<u32>) = (1..=5).partition(traegt);
        if !ja.is_empty() {
            angeben(&mut p, &ja, true);
        }
        if !nein.is_empty() {
            angeben(&mut p, &nein, false);
        }
        let a = stand(&p);
        let unten: Vec<&Item> = p.doc.items.iter().filter(|w| ja.contains(&w.id)).collect();
        let soll = offene_laenge(&obere(&p), &unten);
        let ist = a.wert("linien_1.laenge_offen");
        assert!(
            (ist - soll).abs() < 0.04,
            "Auswahl {auswahl:05b}: {ist:.3} statt {soll:.3}"
        );
    }
}
