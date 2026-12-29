//! PLN-13 · Der Ausführungsgrundriss auf seinem Blatt: keine Überlagerung,
//! keine offene Kante, der Satz „Ausführung“ und von Hand versetzte Maße.
use super::blattangaben::Befundart;
use super::*;
use crate::referenzgebaeude::{bauen, LISTE};
use crate::text::plantests::ueberdeckt;
use crate::text::schild::{Ansicht, Hand, Handlage, Sichtbar};

const ART: &str = "ausfuehrungsgrundriss";

fn grundrisse(p: &Plan) -> Vec<usize> {
    let ist = |s: &Sheet| s.views.iter().any(|v| matches!(&v.source, Source::Fach(a, _) if a == ART));
    (0..p.book.sheets.pages.len()).filter(|i| ist(&p.book.sheets.pages[*i])).collect()
}
/// Jedes Geschoss auf seinem Blatt aus dem Satz „Ausführung“.
fn blaetter_pruefen(nr: usize) {
    let _ = Plan::new(&Context::default());
    let mut p = bauen(&LISTE[nr]).unwrap();
    Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    let blaetter = grundrisse(&p);
    assert_eq!(blaetter.len(), crate::ausfuehrung::geschosse(&p.doc, &p.book, 50).len());
    assert!(!blaetter.is_empty());
    let mut fehler = Vec::new();
    for ix in blaetter {
        let blatt = &p.book.sheets.pages[ix];
        let l = layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap();
        let wo = format!("{} · {}", blatt.nr, blatt.name);
        assert_eq!(blatt.views[0].scale, 50, "{wo}");
        fehler.extend(l.errors.iter().map(|e| format!("{wo}: {e}")));
        fehler.extend(ueberdeckt(&l.page.d).into_iter().map(|e| format!("{wo}: {e}")));
        let offen = l.offen.iter().filter(|x| matches!(x.befund.art, Befundart::Mass | Befundart::Kette | Befundart::Oeffnung | Befundart::Schrift));
        fehler.extend(offen.map(|x| format!("{wo}: {}", x.befund.text)));
    }
    assert!(fehler.is_empty(), "{} Stellen\n{}", fehler.len(), fehler.join("\n"));
}
#[test]
fn wohnhaus_ohne_offene_masse_und_ueberlagerung() {
    blaetter_pruefen(0);
}
#[test]
fn umbau_ohne_offene_masse_und_ueberlagerung() {
    blaetter_pruefen(1);
}
#[test]
fn hotel_ohne_offene_masse_und_ueberlagerung() {
    blaetter_pruefen(2);
}

/// Der bisherige Plansatz bleibt beim Entwurf, ältere Projekte bekommen kein
/// Ausführungsblatt von selbst. Der Satz ist ein Schritt im Verlauf.
#[test]
fn entwurf_bleibt_ohne_ausfuehrungsgrundriss() {
    let _ = Plan::new(&Context::default());
    let mut p = bauen(&LISTE[0]).unwrap();
    let entwurf = |p: &Plan| crate::planblatt::grundriss(&p.doc, &p.book, &p.book.meta, 1).unwrap().marks.len();
    let vorher = entwurf(&p);
    Auftrag::Ableiten { raum: None }.ausfuehren(&mut p).unwrap();
    assert!(grundrisse(&p).is_empty());
    let blaetter = p.book.sheets.pages.len();
    Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    assert_eq!(grundrisse(&p).len(), crate::ausfuehrung::geschosse(&p.doc, &p.book, 50).len());
    assert_eq!(entwurf(&p), vorher);
    p.history(false);
    assert!(grundrisse(&p).is_empty());
    assert_eq!(p.book.sheets.pages.len(), blaetter);
}

/// Eine von Hand versetzte Maßzahl behält ihren Platz.
#[test]
fn versetzte_masszahl_bleibt_an_ihrem_platz() {
    const ZAHL: &str = "aussen:oben:0:0";
    let _ = Plan::new(&Context::default());
    let mut p = bauen(&LISTE[0]).unwrap();
    let schild = |p: &Plan| -> Sichtbar {
        let b = &p.book;
        let angebot = crate::ausfuehrung::geschosse(&p.doc, b, 50);
        let objekt = angebot.into_iter().map(|a| a.objekt).find(|o| crate::ausfuehrung::ebene(b, o) == Ok(1)).unwrap();
        let v = blattarten::Vorlage { doc: &p.doc, book: b, objekt: &objekt, massstab: 50, meta: &b.meta, zahlen: 0 };
        let mut z = (blattarten::finden(ART).unwrap().zeichnen)(&v).unwrap();
        let g = z.angaben.grundriss.unwrap();
        let hand = Hand { ansicht: Ansicht::Grundriss { ebene: g.ebene }, texte: &b.texte, abbildung: g.abbildung };
        crate::text::papierbild::ordnen(&mut z.bild, Some(&hand), None);
        z.bild.schilder.iter().find(|s| s.schluessel.as_deref() == Some(ZAHL)).unwrap().clone()
    };
    let vorher = schild(&p);
    let ort = Pt::new(vorher.anker.x, vorher.anker.y - 2.5);
    let lage = Handlage { ansicht: Ansicht::Grundriss { ebene: 1 }, schild: ZAHL.into(), anker: vorher.anker, ort };
    crate::text::Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(&mut p).unwrap();
    let nachher = schild(&p);
    assert_eq!(nachher.text, vorher.text);
    assert!(nachher.hand.is_some() && nachher.ort.dist(ort) < 2e-3, "{nachher:?}");
}
