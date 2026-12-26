//! DET-05 · Abnahmefälle der Detailstufen. Alle Beispiele sind synthetisch,
//! die Sollmaße stehen nachgerechnet in `Test/DET-05/Detailstufen.md`.
use super::*;
use crate::{
    anschlusskante::{ableiten, einbaulage, gezeichnet, Befehl, Freiraum},
    detail::{Basis, Book},
    kern::{Doc, Item, Kind, Pt},
    oeffnung::{vorlage, Ausstattung, Verschattung, Verschattungsart, Wandseite},
    papier::Mark,
};

const SCHNITTE: [Cut; 3] = [Cut::Sill, Cut::Jamb, Cut::Head];
/// Füllung der Anschlussfuge in jeder Zeichnungstiefe.
const FUGE: u32 = 0xf7edd6;

fn nah(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < 0.05, "{was}: {ist} statt {soll}");
}
/// Raum 6 × 4 m, 2,75 m hoch, Wände 36 cm. Fenster 10 in Wand 1.
pub(super) fn raum(breite: f64, hoehe: f64, bruestung: f64) -> Doc {
    let ecken = [(0., 0.), (6., 0.), (6., 4.), (0., 4.)];
    let mut items: Vec<Item> = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(a.0, a.1),
                b: Pt::new(b.0, b.1),
                thick: 0.36,
                height: 2.75,
                ..Item::default()
            }
        })
        .collect();
    let mut f =
        Item { id: 10, kind: Kind::Window, host: 1, thick: 0.36, height: hoehe, sill: bruestung, ..Item::default() };
    f.set_opening_span(&items[0], 3., breite);
    items.push(f);
    let d = Doc { items };
    crate::kern::validate(&d).unwrap();
    d
}
/// 10 Putz, 160 Mineralwolle, 175 Mauerwerk, 15 Putz. Rahmen ab 155.
fn aufbau() -> Spec {
    Spec { outside: 10., insulation: 160., core: 175., inside: 15., frame: 82., recess: 155., ..Spec::default() }
}
/// Fenstertyp mit 15 mm Fuge seitlich und oben, 30 mm unten, Rahmen 80 mm.
fn typ() -> Ausstattung {
    let mut a = vorlage("fenster_dk").unwrap().ausstattung();
    a.aussen = Wandseite::Minus;
    a
}
/// Buch mit Aufbau, Fenstertyp und 22 mm Fuge am Sturz.
pub(super) fn buch(doc: &Doc) -> Book {
    let mut book = Book::default();
    book.walls.insert(1, aufbau());
    book.oeffnungen.0.insert(10, typ());
    let freiraum = Freiraum { fuge_oben: Some(22.), quelle: "Synthetisch".into(), ..Freiraum::default() };
    Befehl::Setzen { teil: 10, freiraum }.anwenden(doc, &book).unwrap().0
}
fn texte(b: &Bild) -> Vec<&str> {
    b.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
fn stufen() -> impl Iterator<Item = Stufe> {
    MASSSTAEBE.into_iter().map(|m| Stufe::neu(m).unwrap())
}
/// Ausdehnung aller Flächen einer Farbe in Modellmillimetern.
fn flaechen(b: &Bild, farbe: u32) -> Vec<[f64; 2]> {
    b.marks
        .iter()
        .filter_map(|m| match m {
            Mark::Poly(v, f, ..) if *f == farbe => Some(v),
            _ => None,
        })
        .map(|v| {
            [0, 1].map(|i| {
                let lo = v.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
                let hi = v.iter().map(|p| p[i]).fold(f32::MIN, f32::max);
                ((hi - lo) / b.units_per_mm) as f64
            })
        })
        .collect()
}
/// Länge der Maßlinie zu einer Maßzahl in Modellmillimetern.
fn masslaenge(b: &Bild, text: &str) -> Option<f64> {
    let i = b.marks.iter().position(|m| matches!(m, Mark::Text(_, t, ..) if t == text))?;
    match b.marks.get(i.checked_sub(3)?)? {
        Mark::Line(a, c, ..) => Some(((a[0] - c[0]).hypot(a[1] - c[1]) / b.units_per_mm) as f64),
        _ => None,
    }
}

#[test]
fn geaendertes_rohbaumass_ist_in_allen_stufen_gleich() {
    // Breite, Höhe, Brüstung und die drei Zeilen der Maßtafel.
    for (rohbau, soll) in [
        ([1.2, 1.3, 0.9], ["1200 × 1300 mm", "+0,900 m", "+2,200 m"]),
        ([1.26, 1.385, 0.85], ["1260 × 1385 mm", "+0,850 m", "+2,235 m"]),
    ] {
        let doc = raum(rohbau[0], rohbau[1], rohbau[2]);
        let d = ableiten(&doc, &buch(&doc), 10).unwrap();
        for cut in SCHNITTE {
            let a = fensteranschluss(cut).unwrap();
            for stufe in stufen() {
                let m = masse(&d, a, stufe).unwrap();
                let erste: Vec<&str> = m[..3].iter().map(|m| m.wert.as_str()).collect();
                assert_eq!(erste, soll, "{stufe:?}");
                assert!(m[..3].iter().all(|m| m.inhalt == Inhalt::Rohbau));
                assert!(m[3..].iter().all(|m| m.inhalt != Inhalt::Rohbau));
                let b = zeichne(&d, &aufbau(), cut, stufe).unwrap();
                let t = texte(&b);
                assert!(soll.iter().all(|s| t.contains(s)), "{stufe:?}: {t:?}");
                // Auch die gezeichnete Länge stimmt, nicht nur die Zahl.
                if !stufe.knoten() {
                    let mm = rohbau[usize::from(cut != Cut::Jamb)] * 1000.;
                    nah(masslaenge(&b, &zahl(mm)).unwrap(), mm, "Maßlinie Rohbau");
                }
            }
        }
    }
}

#[test]
fn feinere_stufen_enthalten_alles_aus_den_groeberen() {
    let doc = raum(1.2, 1.3, 0.9);
    let d = ableiten(&doc, &buch(&doc), 10).unwrap();
    for cut in SCHNITTE {
        let a = fensteranschluss(cut).unwrap();
        let tafeln: Vec<Vec<Mass>> = stufen().map(|s| masse(&d, a, s).unwrap()).collect();
        for paar in tafeln.windows(2) {
            assert!(paar[1].iter().all(|m| paar[0].contains(m)), "{cut:?}");
        }
        assert_eq!(tafeln[5].len(), 3, "1:100 zeigt nur die Rohbaumaße");
        assert!(tafeln[2].len() > tafeln[3].len() && tafeln[3].len() > tafeln[4].len());
        let striche = |m| zeichne(&d, &aufbau(), cut, Stufe::neu(m).unwrap()).unwrap().marks.len();
        assert!(striche(100) < striche(20) && striche(10) < striche(5), "{cut:?}");
        // Kammern im Profil gibt es nur in 1:1.
        let kammern = |m| flaechen(&zeichne(&d, &aufbau(), cut, Stufe::neu(m).unwrap()).unwrap(), 0xffffff).len();
        assert!(kammern(1) > kammern(5), "{cut:?}");
    }
    assert_eq!(Stufe::neu(25), None);
    assert!(zeichne(&d, &aufbau(), Cut::Base, Stufe(5)).is_err());
}

#[test]
fn jede_kante_zeigt_ihre_eigene_fuge() {
    let doc = raum(1.2, 1.3, 0.9);
    let book = buch(&doc);
    let d = ableiten(&doc, &book, 10).unwrap();
    // Von Hand: 1200 − 2 × 15 und 1300 − 22 − 30.
    assert_eq!(d.stock, [1170., 1248.]);
    for m in [20, 10, 5, 1] {
        let fugen = |cut| flaechen(&zeichne(&d, &aufbau(), cut, Stufe(m)).unwrap(), FUGE);
        let zeigt = |cut, soll: [f64; 2]| {
            let f = fugen(cut);
            assert!(f.iter().any(|v| (v[0] - soll[0]).abs() < 0.05 && (v[1] - soll[1]).abs() < 0.05), "1:{m} {f:?}");
        };
        // Rahmentiefe 80 aus dem Fenstertyp statt 82 aus dem Aufbau.
        zeigt(Cut::Sill, [80., 30.]);
        zeigt(Cut::Head, [80., 22.]);
        zeigt(Cut::Jamb, [15., 80.]);
    }
    // Die Ansicht zum Bearbeiten verwendet dieselben Maße und sperrt sie.
    let b = Basis::read(&doc, 10).unwrap();
    for (cut, fuge) in [(Cut::Sill, 30.), (Cut::Jamb, 15.), (Cut::Head, 22.)] {
        let (s, fest) = gezeichnet(cut, &aufbau(), &b, &book);
        assert_eq!((s.gap, s.frame, s.overlap), (fuge, 80., aufbau().overlap));
        assert_eq!(fest, [4, 6]);
    }
}

#[test]
fn wandmodell_bestellmass_und_zeichnung_haben_denselben_stock() {
    let doc = raum(1.2, 1.3, 0.9);
    let mut book = buch(&doc);
    // Mit Aufsatzkasten: 1300 − 22 − 30 − 220 = 1028 mm Stockhöhe.
    for (kasten, soll) in [(None, 1248.), (Some(Verschattungsart::Rollladen), 1028.)] {
        book.oeffnungen.0.get_mut(&10).unwrap().verschattung = kasten.map(Verschattung::vorgabe);
        let d = ableiten(&doc, &book, 10).unwrap();
        assert_eq!(d.stock, [1170., soll]);
        let (wand, fenster) = (&doc.items[0], &doc.items[4]);
        let r = crate::schichten::rahmen_an(wand, &book, fenster).unwrap();
        nah((1.2 - 2. * r.fuge) * 1000., 1170., "Breite im Wandmodell");
        nah((1.3 - r.oben - r.unten) * 1000., soll, "Höhe im Wandmodell");
        nah(r.unten * 1000., 30., "Fuge unten im Wandmodell");
        nah(r.halb * 2000., 80., "Rahmentiefe im Wandmodell");
        let a = book.oeffnungen.zu(10).unwrap();
        let m = crate::oeffnung::wandform::masse_an(&book, fenster, wand, a);
        nah(m.stock[0] * 1000., 1170., "Bestellbreite");
        nah(m.stock[1] * 1000., soll, "Bestellhöhe");
        nah(m.stock_z[0] * 1000., 930., "UK Stock");
        let grob = texte_von(&d, 50);
        assert!(grob.contains(&format!("1170 × {soll:.0} mm")), "{grob:?}");
        assert_eq!(grob.iter().any(|t| t == "UK Kasten"), kasten.is_some());
    }
}
fn texte_von(d: &Fensteranschluss, m: u32) -> Vec<String> {
    let b = zeichne(d, &aufbau(), Cut::Head, Stufe(m)).unwrap();
    texte(&b).into_iter().map(str::to_owned).collect()
}

#[test]
fn ohne_eigene_angaben_bleibt_die_bisherige_geometrie() {
    let doc = raum(1.2, 1.3, 0.9);
    let mut book = Book::default();
    let s = aufbau();
    book.walls.insert(1, s.clone());
    let e = einbaulage(&book, 10, 1, &s);
    let (fuge, anschlag) = (s.gap as f64 / 1000., s.overlap as f64 / 1000.);
    // Bitgenau, damit bestehende Projekte keine neuen Prüfsummen bekommen.
    assert_eq!([e.fuge_seitlich, e.fuge_oben, e.fuge_unten], [fuge; 3]);
    assert_eq!([e.anschlag_seitlich, e.anschlag_oben, e.aufsatz], [anschlag, anschlag, 0.]);
    assert_eq!(e.rahmentiefe, s.frame as f64 / 1000.);
    let b = Basis::read(&doc, 10).unwrap();
    for cut in SCHNITTE {
        assert_eq!(gezeichnet(cut, &s, &b, &book), (s.clone(), vec![]));
    }
    let r = crate::schichten::rahmen_an(&doc.items[0], &book, &doc.items[4]).unwrap();
    assert_eq!([r.fuge, r.oben, r.unten], [fuge; 3]);
}

#[test]
fn grenzfaelle_bleiben_in_jeder_stufe_zeichenbar() {
    let bodentief = raum(1.2, 2.2, 0.);
    let klein = raum(0.4, 0.4, 1.5);
    let normal = raum(1.2, 1.3, 0.9);
    let mit = |doc: &Doc, freiraum: Freiraum, kasten: bool| {
        let mut book = Book::default();
        book.walls.insert(1, aufbau());
        if kasten {
            let mut a = typ();
            a.verschattung = Some(Verschattung::vorgabe(Verschattungsart::Rollladen));
            book.oeffnungen.0.insert(10, a);
        }
        if !freiraum.leer() {
            book = Befehl::Setzen { teil: 10, freiraum }.anwenden(doc, &book).unwrap().0;
        }
        ableiten(doc, &book, 10).unwrap()
    };
    let null = Freiraum {
        fuge_seitlich: Some(0.),
        fuge_oben: Some(0.),
        fuge_unten: Some(0.),
        anschlag_seitlich: Some(0.),
        anschlag_oben: Some(0.),
        quelle: "Grenzfall".into(),
    };
    let ungleich = Freiraum { fuge_oben: Some(50.), fuge_unten: Some(5.), ..null.clone() };
    for (name, d) in [
        ("bodentief", mit(&bodentief, Freiraum::default(), false)),
        ("klein", mit(&klein, Freiraum::default(), false)),
        ("ohne Fuge", mit(&normal, null, false)),
        ("ungleiche Fugen", mit(&normal, ungleich, false)),
        ("Aufsatzkasten", mit(&normal, Freiraum::default(), true)),
    ] {
        for cut in SCHNITTE {
            for stufe in stufen() {
                let b = zeichne(&d, &aufbau(), cut, stufe).unwrap();
                let g = stift::grenzen(&b);
                assert!(g.iter().all(|v| v.is_finite()) && g[0] < g[2] && g[1] < g[3], "{name} {cut:?} {stufe:?}");
                let bank = texte(&b).iter().any(|t| t.starts_with("Außenfensterbank"));
                assert!(!(name == "bodentief" && bank), "{stufe:?}");
            }
        }
    }
}

#[test]
fn schrift_ist_auf_dem_papier_ueberall_gleich_gross() {
    let doc = raum(1.2, 1.3, 0.9);
    let d = ableiten(&doc, &buch(&doc), 10).unwrap();
    for stufe in stufen() {
        let b = zeichne(&d, &aufbau(), Cut::Sill, stufe).unwrap();
        for m in &b.marks {
            if let Mark::Text(_, t, groesse, ..) = m {
                let papier = groesse / (b.units_per_mm * stufe.0 as f32);
                nah(papier as f64, 2.2, t);
            }
        }
    }
}
