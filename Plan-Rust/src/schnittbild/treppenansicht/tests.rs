//! Läufe hinter der Schnittebene. Sollwerte von Hand gerechnet, siehe
//! Plan-Rust/Test/BIM-16/Treppe.md. Das Prüfhaus ist frei erfunden.
use super::*;
use crate::schnitt::berechne;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
/// Vier Geschosse zu 3,00 m, Decke 0,30 m. Die Treppe im Erdgeschoss beginnt
/// bei x 3,00 und y 9,50 und steigt mit 18 Steigungen nach +x.
fn haus() -> (Doc, Book) {
    let (doc, mut book) = crate::fensterprobe::erschliessungsbild::modell();
    book.house.as_mut().unwrap().stairs.retain(|s| s.lower == 1);
    (doc, book)
}
fn wand(book: &mut Book, a: Pt, b: Pt, hoehe: f64) {
    let plan = &mut book.house.as_mut().unwrap().levels[1].plan;
    let id = plan.items.iter().map(|i| i.id).max().unwrap_or(0) + 500;
    plan.items.push(Item { id, kind: Kind::Wall, a, b, thick: 0.2, height: hoehe, ..Item::default() });
}
fn ansicht(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<Flaeche> {
    let p = berechne(&Doc::default(), a, b);
    sichtbar(book.house.as_ref().unwrap(), doc, book, &p, 1, (-1e3, 1e3))
}
/// Schnitt bei y = 6,00 mit Blick nach +y.
fn laengs(doc: &Doc, book: &Book) -> Vec<Flaeche> {
    ansicht(doc, book, pt(23., 6.), pt(-1., 6.))
}
fn summe(t: &[Flaeche]) -> f64 {
    t.iter().map(|t| inhalt(&t.ecken)).sum()
}
fn von(t: &[Flaeche], stufe: usize) -> f64 {
    t.iter().filter(|t| t.stufe == stufe).map(|t| inhalt(&t.ecken)).sum()
}

/// Auftritt 0,24, Steigung 1/6. Eine Stufe zeigt 0,24 · (1/12 + 0,10) = 0,044
/// m². Die Laufplatte der ersten endet am Boden: 0,24 · 0,8/6 = 0,032 m². Die
/// Decke beginnt bei 2,70 und lässt von der letzten 0,0128 m² übrig.
#[test]
fn lauf_hinter_der_ebene_von_hand_gerechnet() {
    let (doc, book) = haus();
    let t = laengs(&doc, &book);
    assert_eq!(t.len(), 17, "{t:?}");
    nah(von(&t, 0), 0.032);
    for j in 1..16 {
        nah(von(&t, j), 0.044);
    }
    nah(von(&t, 16), 0.0128);
    nah(summe(&t), 0.032 + 15. * 0.044 + 0.0128);
    // Die Schnittlinie beginnt bei x = 23, die Treppe bei 3,00. Die Unterseite
    // der letzten Stufe erreicht die Decke nach 0,8 Auftritten, sichtbar ist sie
    // bis 3,00 + 16,8 · 0,24 = 7,032.
    let (l, r) = spanne(t.iter().flat_map(|t| &t.ecken).map(|q| q[0]));
    nah(l, 23. - 7.032);
    nah(r, 20.);
    // Die Kante an der Decke gehört nicht zur Treppe.
    let oben = t.iter().find(|t| t.stufe == 16).unwrap();
    assert!(!oben.kanten.iter().any(|[a, b]| (a[1] - 2.7).abs() < 1e-6 && (b[1] - 2.7).abs() < 1e-6));
    // In Gegenrichtung liegt die Treppe im Rücken, dahinter ist nichts.
    assert!(ansicht(&doc, &book, pt(-1., 6.), pt(23., 6.)).is_empty());
}

/// Wand von x 4,00 bis 6,00 vor der Treppe. Von Stufe 4 bleiben 4 cm, von
/// Stufe 12 bleiben 12 cm sichtbar.
#[test]
fn wand_davor_verdeckt_nur_ihren_teil() {
    let (doc, mut book) = haus();
    wand(&mut book, pt(4., 8.), pt(6., 8.), 2.7);
    let t = laengs(&doc, &book);
    nah(von(&t, 3), 0.044);
    // Höhe 0,26667 − t/6 über t von 0 bis 1/6: 0,24 · 0,0421296.
    nah(von(&t, 4), 0.24 * (0.8 / 18. - 1. / 432.));
    for j in 5..12 {
        nah(von(&t, j), 0.);
    }
    // t von 0,5 bis 1: 0,24 · (0,13333 − 0,0625) = 0,017.
    nah(von(&t, 12), 0.017);
    nah(von(&t, 13), 0.044);

    // Hinter der Treppe stört dieselbe Wand nicht.
    let (doc, mut book) = haus();
    wand(&mut book, pt(4., 10.5), pt(6., 10.5), 2.7);
    nah(summe(&laengs(&doc, &book)), 0.7048);

    // Über eine 1,00 m hohe Brüstung bleibt der obere Teil sichtbar. Stufe 8
    // beginnt bei 1,2333 m, Stufe 6 liegt zwischen 0,90 und 1,1667 m.
    let (doc, mut book) = haus();
    wand(&mut book, pt(4., 8.), pt(6., 8.), 1.0);
    let t = laengs(&doc, &book);
    nah(von(&t, 5), 0.);
    // Unterkante 0,90 + t/6 erreicht 1,00 bei t = 0,6, Oberkante 1,16667.
    // 0,24 · (0,6 · 0,16667 + 0,4 · (0,16667 + 0,1) / 2) = 0,0368.
    nah(von(&t, 6), 0.0368);
    nah(von(&t, 8), 0.044);
}

/// Von vorn: Jede nähere Stufe liegt weiter unten und wird später gezeichnet.
#[test]
fn blick_die_treppe_hinauf() {
    let (doc, book) = haus();
    let t = ansicht(&doc, &book, pt(1., -1.), pt(1., 13.));
    assert_eq!(t.len(), 17);
    assert!(t.windows(2).all(|w| w[0].stufe > w[1].stufe), "{t:?}");
    let erste = t.last().unwrap();
    nah(inhalt(&erste.ecken), 1.04 / 6.);
    let (l, r) = spanne(erste.ecken.iter().map(|q| q[0]));
    nah(l, 9.98);
    nah(r, 11.02);
    let (_, hoch) = spanne(t[0].ecken.iter().map(|q| q[1]));
    nah(hoch, 2.7);
}

/// U-Treppe: Der Schnitt durch den ersten Lauf zeigt den zweiten dahinter.
/// Eine Wand im Treppenauge verdeckt ihn bis zu ihrer Höhe. Steigung 3,00 / 16
/// = 0,1875. Die letzte Stufe reicht bis 15 · 0,1875 = 2,8125 und steht in der
/// Deckenöffnung. Über einer 2,70 m hohen Wand bleiben 0,28 · 0,1125 = 0,0315
/// m², abzüglich des Dreiecks unter der Laufplatte 0,28 / 15 · 0,0125 / 2.
#[test]
fn zweiter_lauf_einer_u_treppe() {
    use crate::treppe::{form::Form, probe};
    let (doc, mut book) = haus();
    let mut s = probe::verschoben(probe::treppe(Form::UPodest), pt(8., 3.));
    s.lower = 1;
    let podest = s.abschnitte().iter().position(|t| t.podest).unwrap();
    book.house.as_mut().unwrap().stairs = vec![s];
    let (a, b) = (pt(8., 1.), pt(8., 11.));
    let oben = |t: &[Flaeche]| t.iter().filter(|t| t.stufe > podest).count();
    // Blick nach +x zum zweiten Lauf, danach in den Rücken.
    assert!(oben(&ansicht(&doc, &book, a, b)) > 3);
    assert_eq!(oben(&ansicht(&doc, &book, b, a)), 0);
    let offen = book.clone();
    wand(&mut book, pt(8.55, 1.), pt(8.55, 11.), 2.7);
    let t = ansicht(&doc, &book, a, b);
    assert_eq!(oben(&t), 1, "{t:?}");
    nah(von(&t, 14), 0.0315 - 0.28 / 15. * 0.0125 / 2.);
    // Eine Wand bis zur Oberkante der Decke verdeckt auch diesen Rest.
    let mut book = offen;
    wand(&mut book, pt(8.55, 1.), pt(8.55, 11.), 3.);
    assert_eq!(oben(&ansicht(&doc, &book, a, b)), 0);
}

/// Die Ansicht steht im Schnittbild, eine Schachtwand davor verdeckt sie.
#[test]
fn schnittbild_und_schachtwand() {
    let (doc, book) = haus();
    let linie = berechne(aktiv(&doc, &book), pt(23., 6.), pt(-1., 6.));
    let (bild, _) = zeichne(&doc, &book, &linie, None);
    assert!(!bild.marks.is_empty());

    let mut p = Box::new(crate::app::Plan::new(&eframe::egui::Context::default()));
    p.load_project(doc.clone(), book, "Treppenansicht");
    let angabe = crate::erschliessung::Schachtangabe {
        name: String::new(),
        von: 1,
        bis: 2,
        kontur: vec![pt(4., 7.), pt(6., 7.), pt(6., 8.), pt(4., 8.)],
        wand: 0.1,
        aufzug: None,
    };
    crate::erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(&mut p).unwrap();
    let t = laengs(&p.doc, &p.book);
    // Außen reicht der Schacht von x 3,90 bis 6,10.
    for j in 4..12 {
        nah(von(&t, j), 0.);
    }
    nah(von(&t, 2), 0.044);
    nah(von(&t, 13), 0.044);
}
fn aktiv<'a>(doc: &'a Doc, book: &'a Book) -> &'a Doc {
    let h = book.house.as_ref().unwrap();
    h.doc(doc, h.active)
}
