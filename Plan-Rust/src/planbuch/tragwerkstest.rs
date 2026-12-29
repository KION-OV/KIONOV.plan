//! PLN-06 · Bewehrungs- und Montagepläne im Planbuch, über dieselben Aufträge
//! wie von Hand und beim Agenten.
use super::*;
use super::{blattarten, layout};
use crate::ausfuehrung::tragwerk::{muster, tests::mit_decke};

fn seiten(p: &Plan, art: &str) -> Vec<usize> {
    let ist = |s: &Sheet| s.views.iter().any(|v| matches!(&v.source, Source::Fach(a, _) if a == art));
    (0..p.book.sheets.pages.len()).filter(|&i| ist(&p.book.sheets.pages[i])).collect()
}
fn blatt(p: &Plan, ix: usize) -> layout::Layout {
    layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap()
}
fn hat(l: &layout::Layout, text: &str) -> bool {
    l.page.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t == text))
}

/// Abnahme PLN-06: Ändert sich das Modell, gilt das Blatt als veraltet und
/// zeigt bis zum Nachführen seinen festgehaltenen Stand.
#[test]
fn modellaenderung_macht_bewehrungsplan_und_biegeliste_alt() {
    let (mut p, _) = mit_decke(true);
    let a = Auftrag::aus_json(r#"{"auftrag":"ausfuehrungssatz"}"#).unwrap();
    let text = a.ausfuehren(&mut p).unwrap();
    let plaene = seiten(&p, "bewehrungsplan");
    let listen = seiten(&p, "biegeliste");
    assert_eq!((plaene.len(), listen.len()), (2, 2), "{text}");
    for &ix in plaene.iter().chain(&listen) {
        let l = blatt(&p, ix);
        assert!(l.errors.is_empty() && l.veraltet.is_empty(), "{:?} {:?}", l.errors, l.veraltet);
    }
    const STAEBE: &str = "28 Ø 10, Abstand 14,5 cm";
    assert!(hat(&blatt(&p, plaene[0]), STAEBE));

    let mut d = p.doc.clone();
    d.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap().thick += 0.05;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    for &ix in plaene.iter().chain(&listen) {
        assert!(!blatt(&p, ix).veraltet.is_empty(), "{}", p.book.sheets.pages[ix].nr);
    }
    assert!(hat(&blatt(&p, plaene[0]), STAEBE));
}

/// Einzelnes Blatt über den Auftrag des Agenten, mit einem Rücknahmeschritt.
#[test]
fn montageplan_ueber_den_auftrag() {
    let mut p = crate::ausfuehrung::tragwerk::tests::haus();
    muster::traeger(&mut p, 1, "T-HEA240", 1, Pt::new(2., 4.), Pt::new(6., 4.));
    let vorher = p.book.sheets.clone();
    let json = r#"{"auftrag":"ausfuehrungsblatt","zeichnung":"montageplan_stahl","gegenstand":"e1"}"#;
    Auftrag::aus_json(json).unwrap().ausfuehren(&mut p).unwrap();
    let ix = seiten(&p, "montageplan_stahl");
    assert_eq!(ix.len(), 1);
    assert!(p.book.sheets.pages[ix[0]].nr.starts_with("MS-"));
    let l = blatt(&p, ix[0]);
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    assert!(hat(&l, "229,4"));
    p.history(false);
    assert_eq!(p.book.sheets, vorher);
}

#[test]
fn neue_blattarten_haben_eindeutige_namen_und_kuerzel() {
    let arten = blattarten::BLATTARTEN;
    let namen: BTreeSet<_> = arten.iter().map(|a| a.name).collect();
    assert_eq!(namen.len(), arten.len());
    for (name, kuerzel) in [
        ("bewehrungsplan", "BW"),
        ("biegeliste", "BL"),
        ("montageplan_holz", "MH"),
        ("montageplan_stahl", "MS"),
        ("montageliste", "ML"),
    ] {
        let a = blattarten::finden(name).unwrap();
        assert!(a.ausfuehrung && a.kuerzel == kuerzel);
        assert_eq!(arten.iter().filter(|a| a.kuerzel == kuerzel).count(), 1, "{kuerzel}");
    }
}
