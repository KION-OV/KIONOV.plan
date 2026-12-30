//! Rolle Ausbau: Raumbuch und der Platz an besonderen Türen. Aufbauten von
//! Boden, Wand und Decke liest das Planbuch aus dem Ausführungsgrundriss.
use super::*;
use crate::offenliste::{schluessel, Rolle::Ausbau};

pub(super) static RAUMBUCH: Quelle = Quelle { name: "Raumbuch", liest_auch: &[], art: Art::Geschoss(raumbuch) };
fn raumbuch(k: &Kontext<'_>, ix: usize, out: &mut Vec<Angabe>) {
    let raeume = crate::raeume::im_projekt(k.plan(ix), k.book, ix);
    for s in crate::raumdaten::stamps(k.book, ix, &raeume) {
        let ziel = Ziel::Raum { ebene: ix, schluessel: s.key.clone() };
        let was = format!("Raum {}: Name festlegen.", s.info.number);
        out.push(Angabe::wenn(schluessel::raum(&s.key, "name"), Ausbau, ziel, was, s.info.name.trim().is_empty()));
    }
    let n = k.book.rooms.pending();
    if ix == 0 && n > 0 {
        let was = format!("{n} Einträge im Raumbuch gehören zu keinem Raum mehr. Zuordnung prüfen.");
        out.push(Angabe::wenn("raumbuch/zuordnung", Ausbau, Ziel::Projekt, was, true));
    }
}

pub(super) static TUEREN: Quelle = Quelle { name: "Platz an Schiebetüren und Toren", liest_auch: &[], art: Art::Projekt(tueren) };
fn tueren(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    for ix in 0..k.ebenen() {
        for o in k.oeffnungen(ix) {
            let Some(b) = crate::tuer::pruefung::pruefe(k.doc, k.book, o.id) else { continue };
            let eng = b.masse.iter().find(|m| m.fehlt().is_some());
            let text = b.offen.clone().or_else(|| eng.map(|m| format!("{} reicht nicht.", m.name)));
            let was = format!("Tür {:02}: {}", o.id, text.as_deref().unwrap_or("Der Platz reicht."));
            let key = format!("oeffnung/{}/raumbedarf", schluessel::bauteil(k.book, o.id));
            out.push(Angabe::wenn(key, Ausbau, bauteil(ix, o.id), was, text.is_some()));
        }
    }
}
