//! PLN-11 · Abnahme mit den Sollwerten aus `Test/PLN-11/Handrechnung.md`.
use super::fassung::{Freigabe, Geoeffnet, Revision};
use super::revision::{abgleichen, prepare, Blattabgleich, Folge, Release};
use super::vergleich::Art;
use super::*;
use crate::anschlusskante::{Befehl, Freiraum};
use crate::text::schild::{Ansicht, Handlage};

fn muster() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    p.sheets = Default::default();
    p
}
fn person() -> Freigabe {
    Freigabe::neu("Mara Beispiel").unwrap()
}
fn ausgeben(p: &mut Plan) -> Release {
    let r = prepare(&p.doc, &p.book, &p.book.sheets, &person()).unwrap();
    p.book.sheets = r.sheets.clone();
    r
}
fn laibung(p: &mut Plan) {
    let freiraum = Freiraum { anschlag_seitlich: Some(40.), quelle: "Aufmaß".into(), ..Default::default() };
    p.freiraum(&Befehl::Setzen { teil: 18, freiraum }).unwrap();
}
fn abgleich(p: &Plan) -> Vec<Blattabgleich> {
    abgleichen(&p.doc, &p.book, &p.book.sheets).unwrap()
}
fn indizes(a: &[Blattabgleich]) -> Vec<&str> {
    a.iter().map(|a| a.index.as_str()).collect()
}
fn formen(a: &Blattabgleich) -> Vec<Rect> {
    a.bereiche.iter().filter(|b| b.art == Art::Form).map(|b| b.rahmen()).collect()
}
fn texte(p: &Plan, ix: usize) -> Vec<(String, Pos2)> {
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap();
    let text = |m: &Mark| match m {
        Mark::Text(p, t, ..) => Some((t.clone(), *p)),
        _ => None,
    };
    l.page.d.marks.iter().filter_map(text).collect()
}
/// Vergleicht mit x von, x bis, y von, y bis auf ein Zehntel Millimeter.
fn liegt(r: Rect, soll: [f32; 4]) {
    let ist = [r.left(), r.right(), r.top(), r.bottom()];
    assert!(ist.iter().zip(soll).all(|(a, b)| (a - b).abs() < 0.1), "{ist:?} statt {soll:?}");
}

#[test]
fn geaenderte_laibung_ist_genau_auf_ihren_blaettern_markiert() {
    let mut p = muster();
    ausgeben(&mut p);
    let vorher = [texte(&p, 1), texte(&p, 2)];
    laibung(&mut p);
    let a = abgleich(&p);
    assert_eq!(indizes(&a), ["B", "B", "B", "A"]);
    assert_eq!(a[3].folge, Folge::Gleich);
    // Schnitt und Ansichten lesen den Anschlag nicht.
    assert_eq!(a.iter().map(|a| a.was.len()).collect::<Vec<_>>(), [1, 1, 1, 0]);
    for (ix, soll) in [(1, [420.87, 435.11, 181.13, 216.13]), (2, [297.87, 312.11, 44.13, 79.13])] {
        let f = formen(&a[ix]);
        assert_eq!(f.len(), 1, "{f:?}");
        liegt(f[0], soll);
        // Vier Angaben sind neu und jede steht in einer Markierung. Rahmen,
        // die sich berühren, fasst das Programm zusammen.
        let mut frei = vorher[ix - 1].clone();
        let mut neu = texte(&p, ix);
        neu.retain(|(t, _)| match frei.iter().position(|(v, _)| v == t) {
            Some(i) => {
                frei.remove(i);
                false
            }
            None => t != "B", // Zeichen an der Wolke
        });
        assert_eq!(neu.len(), 4, "{neu:?}");
        for (t, ort) in &neu {
            assert!(a[ix].bereiche.iter().any(|b| b.rahmen().contains(*ort)), "{t} bei {ort:?}");
        }
    }
    let f = formen(&a[0]);
    assert_eq!(f.len(), 2, "{f:?}");
    assert_eq!(a[0].bereiche.len(), 2);
    for r in &f {
        assert!((r.width() - 7.04).abs() < 0.1 && (r.height() - 4.42).abs() < 0.1, "{r:?}");
    }
    // Mitten bei 11,83 und 53,17 mm unter dem Nullpunkt.
    assert!(((f[0].center().y - f[1].center().y).abs() - 41.34).abs() < 0.1, "{f:?}");
}
#[test]
fn verschobene_ansicht_und_neuer_name_sind_keine_modellaenderung() {
    let mut p = muster();
    ausgeben(&mut p);
    let blatt = &mut p.book.sheets.pages[1];
    blatt.views[2].x += 6.;
    blatt.name = "Obergeschoss und Laibung".into();
    let a = abgleich(&p);
    assert!(a.iter().all(|a| a.index == "A" && a.bereiche.is_empty()));
    assert_eq!(a[1].folge, Folge::Darstellung);
    // Danach liegt die Wolke an der Laibung genau 6 mm weiter rechts.
    laibung(&mut p);
    let f = formen(&abgleich(&p)[1]);
    assert_eq!(f.len(), 1, "{f:?}");
    liegt(f[0], [426.87, 441.11, 181.13, 216.13]);
}
#[test]
fn versetzte_beschriftung_und_neues_datum_lassen_den_index_stehen() {
    let mut p = muster();
    ausgeben(&mut p);
    let mut m = p.book.meta.clone();
    m.scale = 50;
    let d = crate::planblatt::grundriss(&p.doc, &p.book, &m, 0).unwrap();
    let raum = |s: &&crate::text::schild::Sichtbar| s.schluessel.as_deref().is_some_and(|k| k.starts_with("raum:"));
    let s = d.schilder.iter().find(raum).expect("Raumstempel");
    let lage = Handlage {
        ansicht: Ansicht::Grundriss { ebene: 0 },
        schild: s.schluessel.clone().unwrap(),
        anker: s.anker,
        ort: Pt::new(s.ort.x + 0.8, s.ort.y),
    };
    crate::text::Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.texte.lagen.len(), 1);
    let a = abgleich(&p);
    assert!(a.iter().all(|a| a.index == "A" && a.bereiche.is_empty()));
    assert_eq!(a[0].folge, Folge::Darstellung);
    p.book.meta.date = "2027-01-15".into();
    assert!(abgleich(&p).iter().all(|a| a.index == "A" && a.folge == Folge::Darstellung));
    // Eine Ausgabe ohne neuen Index ist möglich, ihr Protokoll nennt kein Blatt.
    ausgeben(&mut p);
    assert!(p.book.sheets.log[1].sheets.is_empty());
    assert!(p.book.sheets.pages.iter().all(|p| p.revisionen.len() == 1));
    // Ganz ohne Änderung gibt es keine Ausgabe.
    assert!(prepare(&p.doc, &p.book, &p.book.sheets, &person()).is_err());
}
#[test]
fn ausgegebene_fassung_oeffnet_unveraendert() {
    let mut p = muster();
    ausgeben(&mut p);
    let vorher = Geoeffnet::aus_projekt(&p.book.sheets, 1).unwrap().pdf().unwrap();
    laibung(&mut p);
    ausgeben(&mut p);
    // `pdf` prüft außerdem die Prüfsumme des ausgegebenen Planbuchs.
    assert_eq!(Geoeffnet::aus_projekt(&p.book.sheets, 1).unwrap().pdf().unwrap(), vorher);
    let zweite = Geoeffnet::aus_projekt(&p.book.sheets, 2).unwrap();
    assert_ne!(zweite.pdf().unwrap(), vorher);
    let zeile = p.book.sheets.pages[1].revisionen.last().unwrap();
    assert_eq!((zeile.index.as_str(), zeile.geprueft.as_str()), ("B", "Mara Beispiel"));
    assert!(zeile.text.contains("Laibung"), "{}", zeile.text);
    assert_eq!(p.book.sheets.pages[3].revisionen.len(), 1);
    // Speichern und Öffnen erhält beide Fassungen.
    let text = crate::detail::encode(&p.doc, &p.book);
    assert_eq!(crate::detail::decode(text.as_bytes()).unwrap().1.sheets, p.book.sheets);
}
#[test]
fn projekt_aus_frueherer_version_bleibt_lesbar() {
    let mut p = muster();
    let neu = serde_json::to_string(&p.book.sheets).unwrap();
    assert!(!neu.contains("revisionen") && !neu.contains("aenderung") && !neu.contains("fassung"));
    ausgeben(&mut p);
    // So sieht eine Ausgabe ohne festgehaltene Fassung aus.
    let s = &mut p.book.sheets;
    s.log[0].fassung = None;
    for blatt in &mut s.pages {
        blatt.revisionen.clear();
    }
    s.aufraeumen();
    assert!(s.staende.is_empty());
    let text = crate::detail::encode(&p.doc, &p.book);
    assert!(!text.contains("\"fassung\""));
    p.book.sheets = crate::detail::decode(text.as_bytes()).unwrap().1.sheets;
    assert!(Geoeffnet::aus_projekt(&p.book.sheets, 1).is_err());
    assert!(abgleich(&p).iter().all(|a| a.folge == Folge::Gleich && a.grob));
    laibung(&mut p);
    let a = abgleich(&p);
    assert_eq!(indizes(&a), ["B", "B", "B", "A"]);
    // Markiert ist dann die ganze Ansicht.
    assert!(a[1].bereiche.len() == 1 && a[1].bereiche[0].art == Art::Ansicht);
}
#[test]
fn ausgabe_ist_ein_schritt_und_das_paket_laesst_sich_oeffnen() {
    let mut p = muster();
    let dir = std::env::temp_dir().join(format!("revision-{}", crate::ausgabe::uid()));
    std::fs::create_dir(&dir).unwrap();
    let vorher = p.book.sheets.clone();
    let r = prepare(&p.doc, &p.book, &vorher, &person()).unwrap();
    r.save(&mut p, &vorher, &dir).unwrap();
    let ordner = std::fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
    let eintrag = p.book.sheets.log[0].clone();
    let paket = Geoeffnet::aus_paket(&eintrag, &ordner).unwrap();
    assert_eq!(paket.pdf().unwrap(), Geoeffnet::aus_projekt(&p.book.sheets, 1).unwrap().pdf().unwrap());
    assert_eq!(paket.blatt(0).unwrap().errors, Vec::<String>::new());
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.sheets, vorher);
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.sheets.log[0], eintrag);
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn agent_setzt_den_kurztext_ueber_denselben_weg() {
    let mut p = muster();
    ausgeben(&mut p);
    laibung(&mut p);
    let text = r#"{"auftrag":"aenderungstext","blatt":"A-02","text":"Laibung vertieft"}"#;
    let vorher = p.book.sheets.clone();
    let v = (FACHAUFTRAG.vorschau)(&p, text).unwrap();
    assert!(v.betroffen.iter().any(|b| b.contains("A-02")));
    assert_eq!(p.book.sheets, vorher, "Die Vorschau ändert nichts");
    (FACHAUFTRAG.ausfuehren)(&mut p, text).unwrap();
    let mut von_hand = vorher.clone();
    von_hand.aenderung_setzen("A-02", "Laibung vertieft").unwrap();
    assert_eq!(p.book.sheets, von_hand);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.sheets, vorher);
    assert!(p.apply_step(true).unwrap());
    ausgeben(&mut p);
    let blatt = &p.book.sheets.pages[1];
    assert_eq!(blatt.revisionen.last().unwrap().text, "Laibung vertieft");
    assert!(blatt.aenderung.is_empty());
    let lang = serde_json::json!({"auftrag": "aenderungstext", "blatt": "A-02", "text": "x".repeat(81)});
    assert!((FACHAUFTRAG.vorschau)(&p, &lang.to_string()).is_err());
}
#[test]
fn nur_eine_person_kann_freigeben() {
    for name in ["", " ", "KI-Agent", "Agent", "KI", "KIONOV"] {
        assert!(Freigabe::neu(name).is_err(), "{name}");
    }
    let p = muster();
    let text = r#"{"auftrag":"freigeben","person":"Mara Beispiel"}"#;
    assert!((FACHAUFTRAG.vorschau)(&p, text).is_err());
    assert!(!(FACHAUFTRAG.schema)().to_string().contains("freigeben"));
}
#[test]
fn plankopf_zeigt_die_letzten_vier_ausgaben() {
    let mut p = muster();
    for i in 0..5 {
        let zeile = Revision {
            index: format!("X{i}"),
            datum: "2026-12-29".into(),
            text: format!("Stand {i}"),
            geprueft: "Mara Beispiel".into(),
        };
        p.book.sheets.pages[3].revisionen.push(zeile);
    }
    // Blatt D-02 ist A3, 420 × 297 mm: Die Tabelle beginnt bei 420 − 179 − 93
    // = 148 mm, die erste Zeile hat ihre Mitte bei 297 − 38 + 6 + 3 = 268 mm.
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 3).unwrap();
    let ort = |t: &str| {
        l.page.d.marks.iter().find_map(|m| match m {
            Mark::Text(p, x, ..) if x == t => Some(*p),
            _ => None,
        })
    };
    let neueste = ort("X4").expect("Neueste Zeile");
    assert!((neueste.y - 268.).abs() < 1e-3 && (148.0..157.0).contains(&neueste.x), "{neueste:?}");
    assert!(ort("X1").is_some() && ort("X0").is_none());
}
