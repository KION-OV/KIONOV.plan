//! LAND-09 · Bäume der Umgebung aus LAND-03. Sie bleiben dort und werden im
//! Garten erst nach der Übernahme als Bestand geführt, mit Verweis auf ihre
//! Ebene. So zählt kein Baum doppelt.
use super::*;
use crate::grundstueck::umgebung::{Ebenenart, Form};

/// Liegt ein übernommener Baum weiter weg, hat sich die Umgebung geändert.
const GLEICHER_ORT: f64 = 0.05;
/// Bäume bis zu diesem Abstand vom Grundstück anbieten.
const NACHBAR: f64 = 10.;

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Umgebungsbaum {
    pub ebene: String,
    /// Nummer in der Ebene, gezählt ab 1.
    pub nummer: usize,
    pub objekt: String,
    pub ort: Pt,
    pub hoehe: Option<f64>,
}
impl Umgebungsbaum {
    pub fn ist(&self, b: &Baum) -> bool {
        b.umgebung
            .as_ref()
            .is_some_and(|h| h.ebene == self.ebene && h.objekt == self.objekt)
            && b.ort.dist(self.ort) <= GLEICHER_ORT
    }
}
/// Alle einzelnen Bäume der Umgebung in lokalen Metern.
pub(in super::super) fn baeume(site: &Site) -> Vec<Umgebungsbaum> {
    let Some((g, lage)) = site.grundstueck.as_deref().and_then(|g| Some((g, g.lage?))) else {
        return vec![];
    };
    let mut out = vec![];
    for e in g.ebenen.iter().filter(|e| e.art == Ebenenart::Baum) {
        for (i, o) in e.objekte.iter().enumerate() {
            let Some(p) = o.punkte.first().filter(|_| o.form == Form::Punkt) else {
                continue;
            };
            let h = o.hoehen;
            let ort = lage.lokal(*p);
            out.push(Umgebungsbaum {
                ebene: e.name.clone(),
                nummer: i + 1,
                objekt: o.name.clone(),
                ort: Pt::new(hang::mm(ort.x), hang::mm(ort.y)),
                hoehe: h
                    .oben
                    .zip(h.gelaende)
                    .map(|(a, b)| hang::mm(a - b))
                    .filter(|h| zwischen(*h, 0.2, 80.)),
            });
        }
    }
    out
}
impl Study {
    /// Bäume am Grundstück, die im Garten noch fehlen.
    pub(in super::super) fn umgebungsbaeume(&self) -> Vec<Umgebungsbaum> {
        let plot = self.surface.plot();
        let nah = |p: Pt| {
            terrain::inside(p, &plot)
                || konflikt::abstand(p, &bau::aus_kontur(&plot)) <= NACHBAR
        };
        let da = self.garten().map_or(&[][..], |g| g.baeume.as_slice());
        baeume(&self.site)
            .into_iter()
            .filter(|b| nah(b.ort) && !da.iter().any(|a| b.ist(a)))
            .collect()
    }
    /// Übernommene Bäume, zu denen am selben Ort kein Objekt mehr liegt.
    pub(super) fn verwaiste_baeume(&self) -> Vec<&Baum> {
        let da = baeume(&self.site);
        self.garten()
            .into_iter()
            .flat_map(|g| &g.baeume)
            .filter(|b| b.umgebung.is_some() && !da.iter().any(|a| a.ist(b)))
            .collect()
    }
}
