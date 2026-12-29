//! PLN-11 · Abnahme mit den Sollwerten aus `Test/PLN-11/Handrechnung.md`.
use super::fassung::{Freigabe, Geoeffnet};
use super::revision::{abgleichen, prepare, Folge, Release};
use super::vergleich::Art;
use super::*;
use crate::anschlusskante::{Befehl, Freiraum};

fn muster() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    p.sheets = Default::default();
    p
}
fn ausgeben(p: &mut Plan) -> Release {
    let r = prepare(&p.doc, &p.book, &p.book.sheets, &Freigabe::neu("Mara Beispiel").unwrap()).unwrap();
    p.book.sheets = r.sheets.clone();
    r
}
fn laibung(p: &mut Plan) {
    let freiraum = Freiraum { anschlag_seitlich: Some(40.), quelle: "Aufmaß".into(), ..Default::default() };
    p.freiraum(&Befehl::Setzen { teil: 18, freiraum }).unwrap();
}
fn formen(p: &Plan, ix: usize) -> Vec<Rect> {
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap();
    l.abgleich.bereiche.iter().filter(|b| b.art == Art::Form).map(|b| b.rahmen()).collect()
}

#[test]
fn geaenderte_laibung_ist_genau_auf_ihren_blaettern_markiert() {
    let mut p = muster();
    ausgeben(&mut p);
    laibung(&mut p);
    let a = abgleichen(&p.doc, &p.book, &p.book.sheets).unwrap();
    let index: Vec<_> = a.iter().map(|a| a.index.as_str()).collect();
    assert_eq!(index, ["B", "B", "B", "A"]);
    assert_eq!(a[3].folge, Folge::Gleich);
    // Handrechnung: x von, x bis, y von, y bis.
    for (ix, soll) in [(1, [420.87, 435.11, 181.13, 216.13]), (2, [297.87, 312.11, 44.13, 79.13])] {
        let f = formen(&p, ix);
        assert_eq!(f.len(), 1, "{f:?}");
        let ist = [f[0].left(), f[0].right(), f[0].top(), f[0].bottom()];
        assert!(ist.iter().zip(soll).all(|(a, b): (&f32, f32)| (a - b).abs() < 0.1), "{ist:?} statt {soll:?}");
    }
    let f = formen(&p, 0);
    assert_eq!(f.len(), 2, "{f:?}");
    for r in &f {
        assert!((r.width() - 7.04).abs() < 0.1 && (r.height() - 4.42).abs() < 0.1, "{r:?}");
    }
    assert!((f[0].center().y - f[1].center().y).abs() - 41.34 < 0.1);
}
#[test]
fn verschobener_titel_ist_keine_modellaenderung() {
    let mut p = muster();
    ausgeben(&mut p);
    let s = &mut p.book.sheets;
    s.pages[1].views[2].x += 6.;
    s.pages[1].name = "Obergeschoss und Laibung".into();
    let a = abgleichen(&p.doc, &p.book, &p.book.sheets).unwrap();
    assert!(a.iter().all(|a| a.index == "A" && a.bereiche.is_empty()));
    assert_eq!(a[1].folge, Folge::Darstellung);
}
#[test]
fn ausgegebene_fassung_oeffnet_unveraendert() {
    let mut p = muster();
    let erste = ausgeben(&mut p);
    let vorher = Geoeffnet::aus_projekt(&erste.sheets, 1).unwrap().pdf().unwrap();
    laibung(&mut p);
    ausgeben(&mut p);
    assert_eq!(Geoeffnet::aus_projekt(&p.book.sheets, 1).unwrap().pdf().unwrap(), vorher);
    let zeile = p.book.sheets.pages[1].revisionen.last().unwrap();
    assert_eq!((zeile.index.as_str(), zeile.geprueft.as_str()), ("B", "Mara Beispiel"));
    let text = crate::detail::encode(&p.doc, &p.book);
    assert_eq!(crate::detail::decode(text.as_bytes()).unwrap().1.sheets, p.book.sheets);
}
#[test]
fn nur_eine_person_kann_freigeben() {
    for name in ["", " ", "KI-Agent", "Agent", "KI"] {
        assert!(Freigabe::neu(name).is_err(), "{name}");
    }
    assert!(Auftrag::aus_json(r#"{"auftrag":"freigeben","person":"Mara Beispiel"}"#).is_err());
}
