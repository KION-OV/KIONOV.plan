//! Grundriss einer Ebene mit Balkonen. Klicks setzen die Ecken im Formular
//! oder wählen einen Balkon.
use super::*;
use crate::app::{TEAL, WHITE};
use crate::erschliessung::fenster::grundriss::{bedienung, rahmen, unterlage, Tafel};

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { bild, blick, wahl, formular, ebene, .. } = e;
    let (ebene, bild) = (*ebene, bild.as_ref()?);
    let (book, neu) = match &bild.vorschau {
        Some(Ok(v)) => (&v.book, v.balkon),
        _ => (u.book, None),
    };
    let doc = u.book.house.as_ref().map_or(u.doc, |h| h.doc(u.doc, ebene));
    let mut grenzen = rahmen(doc, u.book, ebene, ansicht::rechtecke(book, ebene));
    if formular.is_some() {
        // Vor den Wänden bleibt Platz für einen neuen Balkon.
        let rand = Pt::new(2.5, 2.5);
        grenzen = (grenzen.0 - rand, grenzen.1 + rand);
    }
    let t = Tafel::neu(ui, groesse, blick, grenzen);
    unterlage(&t, doc, u.book, ebene);
    ansicht::malen(&t.p, u.doc, book, ebene, t.scale, neu.or(*wahl).map(|k| k.0), |q| t.map(q));
    if let Some(q) = formular.as_ref().and_then(Formular::ecke) {
        t.p.circle_filled(t.map(q), 4., WHITE);
        t.p.circle_stroke(t.map(q), 4., Stroke::new(2_f32, TEAL));
    }
    let hinweis = if formular.is_some() {
        "Klick setzt eine Ecke, an Wänden auf der Außenseite."
    } else {
        "Klick wählt einen Balkon."
    };
    let (wechsel, klick) = bedienung(ui, &t, u.book, ebene, "balkon-ebene-oben", hinweis, blick);
    wechsel.map(Tat::Ebene).or(klick.map(Tat::Klick))
}
