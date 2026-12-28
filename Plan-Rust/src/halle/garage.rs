//! Tiefgarage am aktuellen Modell: Hindernisse zwischen den Stellplätzen und
//! lichte Höhe unter Decke und Unterzügen. Die Breitenprüfung selbst steht in
//! [`stellplatz`](crate::stellplatz).
use super::*;
use crate::kern::{Doc, Kind};
use crate::platte::decke::geometrie::treffer;
use crate::stellplatz::{engstelle, Engstelle, Feld, Hindernis};
use crate::teilgeschoss::schnittflaeche;

/// Kleinste gemeinsame Fläche in m², die als Überschneidung zählt.
pub(super) const EPS_FLAECHE: f64 = 1e-3;

pub(super) fn plan<'a>(doc: &'a Doc, book: &'a Book, ebene: usize) -> &'a Doc {
    book.house.as_ref().filter(|h| ebene < h.levels.len()).map_or(doc, |h| h.doc(doc, ebene))
}

/// Stützen und Wände des Geschosses. Rampen und Schächte stehen nur
/// Stellplätzen im Weg, eine Fahrgasse führt zur Rampe.
pub(super) struct Umfeld {
    pub fest: Vec<Hindernis>,
    pub erschliessung: Vec<Hindernis>,
}
impl Umfeld {
    pub fn aus(doc: &Doc, book: &Book, ebene: usize) -> Self {
        let stuetzen = book
            .tragwerk
            .stuetzen
            .values()
            .filter(|s| s.ebene == ebene)
            .map(|s| Hindernis { name: s.kennung(), kontur: s.kontur() });
        let waende = plan(doc, book, ebene).items.iter().filter(|i| i.kind == Kind::Wall).map(|w| {
            let l = w.a.dist(w.b).max(EPS);
            let n = Pt::new(-(w.b.y - w.a.y) / l, (w.b.x - w.a.x) / l) * (w.thick / 2.);
            Hindernis { name: "eine Wand".into(), kontur: vec![w.a + n, w.b + n, w.b - n, w.a - n] }
        });
        let erschliessung = crate::erschliessung::hindernisse(book, ebene)
            .into_iter()
            .map(|kontur| Hindernis { name: "eine Rampe oder ein Schacht".into(), kontur });
        Self { fest: stuetzen.chain(waende).collect(), erschliessung: erschliessung.collect() }
    }
    /// Engstelle eines Stellplatzes.
    pub fn platz(&self, f: &Feld) -> Option<Engstelle> {
        if self.erschliessung.is_empty() {
            return engstelle(f, &self.fest);
        }
        let alle: Vec<Hindernis> = self.fest.iter().chain(&self.erschliessung).cloned().collect();
        engstelle(f, &alle)
    }
    /// Engstelle einer Fahrgasse.
    pub fn gasse(&self, f: &Feld) -> Option<Engstelle> {
        engstelle(f, &self.fest)
    }
}

/// Freie Höhe über Stellplätzen und Fahrgassen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hoehe {
    pub licht: f64,
    /// Was die Höhe bestimmt, etwa „unter T-01“.
    pub ort: String,
}

/// Kleinste lichte Höhe der Garage: vom Fußboden bis zur Decke oder zum
/// tiefsten Unterzug, abzüglich der Höhe für Leitungen.
pub(crate) fn lichte_hoehe(book: &Book, a: &Garagenangabe) -> Hoehe {
    let h = Hoehen::aus(book);
    let boden = h.z(a.ebene);
    let felder: Vec<[Pt; 4]> =
        a.plaetze().iter().map(|p| p.feld.kontur()).chain(a.gassen.iter().map(|g| g.feld().kontur())).collect();
    let mut out = Hoehe { licht: h.decke_unten(a.ebene) - boden, ort: "unter der Decke".into() };
    let mut tiefer = |uk: f64, ort: String| {
        if uk - boden < out.licht - EPS {
            out = Hoehe { licht: uk - boden, ort };
        }
    };
    for d in book.decken.auf_ebene(a.ebene + 1) {
        if felder.iter().any(|k| treffer(d, k) > EPS_FLAECHE) {
            tiefer(d.unterkante, "unter der Decke".into());
        }
    }
    for t in book.tragwerk.traeger.values().filter(|t| t.ebene == a.ebene) {
        let k = t.kontur();
        if felder.iter().any(|f| schnittflaeche(f, &k) > EPS_FLAECHE) {
            tiefer(t.z(&h).0, format!("unter {}", t.kennung()));
        }
    }
    out.licht -= a.abhaengung;
    out
}
