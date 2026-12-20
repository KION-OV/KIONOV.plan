//! Bezug zu den Wandformen aus BIM-10: schräge Laibung und geneigter
//! Wandkopf. Die Wandform bleibt bei der Wand gespeichert, hier wird sie nur
//! gelesen.
use super::{kennung, komma, masse, Ausstattung, Kastenlage, Lage, Masse, R};
use crate::detail::Book;
use crate::kern::{Doc, Item};

/// Aufweitung der Laibung außen gegenüber der Rohbauöffnung, links und
/// rechts in der Ansicht von innen. Negativ verengt die Öffnung außen.
pub(crate) fn laibung(book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> [f64; 2] {
    let Some(s) = book.volumes.forms.0.get(&wand.id).and_then(|p| p.openings.get(&item.id)) else {
        return [0., 0.];
    };
    // `start` liegt zum Wandanfang hin.
    let lage = Lage::neu(item, wand, a.aussen);
    let u = wand.b - wand.a;
    if u.x * lage.rechts.x + u.y * lage.rechts.y > 0. {
        [s.start, s.end]
    } else {
        [s.end, s.start]
    }
}

/// Maße wie `masse`, zusätzlich mit der Laibung der Wandform: Fensterläden
/// schlagen an der äußeren Laibungskante an und teilen sich die äußere
/// Öffnungsbreite.
pub(crate) fn masse_an(book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> Masse {
    let mut m = masse(item, a);
    m.laibung = laibung(book, item, wand, a);
    if let Some((anzahl, mass)) = &mut m.laden {
        let breite = m.rohbau[0] + m.laibung[0] + m.laibung[1];
        *anzahl = if breite > 0.9 { 2 } else { 1 };
        mass[0] = breite / *anzahl as f64;
    }
    m
}

/// Niedrigste Oberkante der Wand über der Öffnung. Ohne Wandform die
/// Wandhöhe der Zeichnung.
pub(crate) fn wandkopf(doc: &Doc, book: &Book, item: &Item, wand: &Item) -> f64 {
    let Some(profil) = book.volumes.forms.0.get(&wand.id) else {
        return wand.height;
    };
    let Ok(form) = profil.from_plan(doc, book, wand.id) else {
        return wand.height;
    };
    let Some(loch) = form.holes.iter().find(|h| h.id == item.id) else {
        return wand.height;
    };
    let mut kopf = f64::MAX;
    for q in [0., 1.] {
        for s in loch.interval(q) {
            kopf = kopf.min(form.top(s.clamp(0., form.length()), q));
        }
    }
    kopf
}

/// Prüfung gegen die Wandform: Öffnung und Sturzkasten bleiben unter dem
/// Wandkopf, mit schräger Laibung bleibt außen Platz für den Behang.
pub(crate) fn pruefe(doc: &Doc, book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> R<()> {
    if !book.volumes.forms.0.contains_key(&wand.id) {
        return Ok(());
    }
    let wer = kennung(item);
    let m = masse_an(book, item, wand, a);
    let kopf = wandkopf(doc, book, item, wand);
    let sturzkasten = a.verschattung.and_then(|v| v.kasten).is_some_and(|k| k.lage == Kastenlage::Sturz);
    let oben = if sturzkasten { m.kasten_z[1] } else { m.sturz };
    if oben > kopf + 1e-9 {
        return Err(format!(
            "{wer}: {} reicht bis {} m, der Wandkopf der Wand {} liegt hier bei {} m.",
            if sturzkasten { "Der Sturzkasten" } else { "Die Öffnung" },
            komma(oben, 3),
            wand.id,
            komma(kopf, 3)
        ));
    }
    if m.kasten.is_some() && m.laibung.iter().any(|l| *l < -1e-9) {
        return Err(format!(
            "{wer}: Die Laibung verengt die Öffnung außen. Kasten und Führungsschienen passen dort nicht."
        ));
    }
    Ok(())
}
