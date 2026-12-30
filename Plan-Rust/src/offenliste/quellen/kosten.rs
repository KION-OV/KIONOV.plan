//! Rolle Kosten: ein Eintrag je Bauteiltyp ohne vollständigen Preis.
use super::*;
use crate::mitrechnung::{kosten, mengenliste::Speicher};
use crate::offenliste::{schluessel, Rolle};

pub(super) static KOSTEN: Quelle = Quelle { name: "Preise der Bauteile", liest_auch: &["costs", "richtpreise"], art: Art::Kosten };

/// `None`, wenn der Lauf abgebrochen wurde.
pub(in crate::offenliste) fn rechnen(k: &Kontext<'_>, speicher: &mut Speicher) -> Option<Vec<Angabe>> {
    let katalog = kosten::katalog::fuer(k.book);
    let g = kosten::gebaeude(speicher, k.doc, k.book, katalog.as_deref(), k.abbruch)?;
    let typen = g.typen().into_iter().map(|t| {
        let alle = || t.bauteile.iter().map(|i| &g.bauteile[*i]);
        let erstes = alle().find(|b| t.offen == 0 || !b.vollstaendig());
        let ziel = erstes.and_then(|b| b.ort()).map_or(Ziel::Projekt, |(ix, id)| bauteil(ix, id));
        let grund = erstes.and_then(|b| b.grund()).unwrap_or("Der Preis fehlt.");
        let was = format!("{}: {} von {} Bauteilen ohne Preis. {grund}", t.titel, t.offen, t.bauteile.len());
        let zuerst: Vec<String> = alle().filter_map(|b| b.ort()).map(|(_, id)| schluessel::wandaufbau(k.book, id)).collect();
        Angabe::wenn(format!("kosten/{}", t.typ), Rolle::Kosten, ziel, was, t.offen > 0).braucht(zuerst)
    });
    Some(typen.collect())
}
