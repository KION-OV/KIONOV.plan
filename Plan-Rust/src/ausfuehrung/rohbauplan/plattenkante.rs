//! Betonkante einer Platte. Im Modell endet die Platte an den Wandachsen, der
//! Randbeton bis zur Außenseite des Wandkerns gehört dort zur Wand. Geschalt und
//! betoniert wird beides zusammen.
use crate::{
    ausbau::geometrie as flaechen,
    detail::Book,
    kern::{Doc, Pt},
    platte,
    schichten::{self, Lage},
};

/// Umriss der Platte `ix` samt Randbeton. Hinter dem letzten Geschoss steht
/// die Dachplatte. `None` ohne Gebäude oder ohne diese Platte.
pub(crate) fn umriss(doc: &Doc, book: &Book, ix: usize) -> Option<Vec<Pt>> {
    let h = book.house.as_ref()?;
    let (innen, rand) = match h.levels.get(ix) {
        Some(f) => (&f.plate.outline, schichten::randkoerper(h.doc(doc, ix), book, &f.plate, ix == 0)),
        None if ix == h.levels.len() => (&h.roof.outline, schichten::dachrandkoerper(h.doc(doc, ix - 1), book)),
        None => return None,
    };
    let mut ganz = flaechen::aus_kontur(innen);
    for s in rand.iter().filter(|s| s.lage == Lage::Randbeton) {
        ganz = flaechen::vereinigen(&ganz, &flaechen::aus_kontur(&s.polygon));
    }
    let ganz = crate::ausfuehrung::rohbau::ohne_spalt(ganz);
    let ringe = ganz.iter().filter_map(|t| t.first()).map(|r| r.iter().map(|p| Pt::new(p[0], p[1])).collect::<Vec<_>>());
    let groesster = ringe.max_by(|a, b| platte::flaeche(a).total_cmp(&platte::flaeche(b)));
    // Ein Rand ohne Verbindung zur Platte ändert ihren Umriss nicht.
    groesster.filter(|r| platte::flaeche(r) >= platte::flaeche(innen) - 1e-6).or_else(|| Some(innen.clone()))
}
