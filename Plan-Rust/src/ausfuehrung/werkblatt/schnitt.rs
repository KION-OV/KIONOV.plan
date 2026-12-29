//! PLN-16 · Waagrechter und senkrechter Schnitt durch eine Wand an einer Öffnung.
//! Die Flächen stammen aus dem Wandmodell, das auch Mengen und IFC speist.
//!
//! Alle Lagen gelten in der Ansicht von außen: `u` läuft nach rechts ab der
//! Mitte der Öffnung, `t` nach außen ab der Wandachse, `z` nach oben ab OK
//! Fertigfußboden des Geschosses.
use super::blatt::feld;
use super::typen::{wand_zu, Einbauort};
use crate::ausbau::geometrie::{aus_kontur, ebenen_doc, schneiden, vereinigen, Flaeche};
use crate::ausfuehrung::rohbau::{aufbau, dot, schichtstoff};
use crate::ausfuehrung::schraffur::Baustoff;
use crate::detail::{Book, Spec};
use crate::kern::{Doc, Item, Pt};
use crate::oeffnung::{ansicht::rahmenlage, wandform, Ausstattung, Lage as Ort, Masse};
use crate::schichten::{einzelwand, Lage, Wand};
use std::collections::BTreeMap;

/// Geschnittene Flächen je Baustoff. Ohne Baustoff bleiben sie leer.
pub(super) type Schnitt = BTreeMap<Option<Baustoff>, Flaeche>;

/// Eine Öffnung mit ihrer Wand.
pub(super) struct Stelle<'a> {
    pub book: &'a Book,
    pub ix: usize,
    pub o: &'a Item,
    pub w: &'a Item,
    pub a: Option<&'a Ausstattung>,
    pub m: Option<Masse>,
    pub ort: Ort,
    /// Mitte des Rahmens ab Wandachse.
    pub rahmen: f64,
    spec: Option<&'a Spec>,
    wand: Option<Wand>,
}
impl<'a> Stelle<'a> {
    pub fn lesen(doc: &'a Doc, book: &'a Book, e: &Einbauort) -> Result<Self, String> {
        let d = ebenen_doc(doc, book, e.ix).ok_or("Ein Geschoss fehlt.")?;
        let o = d.items.iter().find(|i| i.id == e.id).ok_or("Eine Öffnung fehlt.")?;
        let w = wand_zu(d, o).ok_or("Eine Wand fehlt.")?;
        let a = book.oeffnungen.zu(o.id);
        let seite = a.map_or_else(|| crate::oeffnung::aussenseite(d, w, (o.a + o.b) * 0.5), |a| a.aussen);
        let nachbarn: Vec<&Item> = d.items.iter().filter(|i| i.kind.is_opening() && i.host == w.id).collect();
        Ok(Self {
            book,
            ix: e.ix,
            o,
            w,
            a,
            m: a.map(|a| wandform::masse_an(book, o, w, a)),
            ort: wandform::lage(book, o, w, seite),
            rahmen: a.map_or(0., |a| rahmenlage(book, o, w, a)),
            spec: aufbau(book, w),
            wand: einzelwand(d, book, w, &nachbarn),
        })
    }
    /// Lage eines Punkts als `[u, t]`.
    pub fn lage(&self, p: Pt) -> [f64; 2] {
        let v = p - self.ort.mitte;
        [-dot(v, self.ort.rechts), dot(v, self.ort.aussen)]
    }
    pub fn punkt(&self, u: f64, t: f64) -> Pt {
        self.ort.punkt(-u, t)
    }
    pub fn halb(&self) -> f64 {
        self.w.thick * 0.5
    }
    fn stoff(&self, l: Lage) -> Option<Baustoff> {
        let name = || {
            let lagen = &self.wand.as_ref()?.lagen;
            Baustoff::aus_name(lagen.iter().find(|x| x.0 == l)?.1)
        };
        match l {
            Lage::Aussen | Lage::Innen | Lage::Randputz => Some(Baustoff::Putz),
            Lage::Daemmung => self.spec.and_then(|s| schichtstoff(s, 1)),
            Lage::Kern | Lage::Sturz | Lage::Randfuss => self.spec.and_then(|s| schichtstoff(s, 2)),
            Lage::Randbeton => Some(Baustoff::Stahlbeton),
            Lage::Randholz => Some(Baustoff::HolzLaengs),
            Lage::Randdaemmung => name().or(Some(Baustoff::DaemmungWeich)),
            Lage::Glas => Some(Baustoff::Glas),
            Lage::Profil => Some(Baustoff::Stahl),
            Lage::Massiv => None,
        }
    }
    /// Wand im Grundriss in der Höhe `z`, zwischen `u[0]` und `u[1]`.
    pub fn waagrecht(&self, z: f64, u: [f64; 2]) -> Schnitt {
        let mut out = Schnitt::new();
        let grenze = feld([u[0], -9.], [u[1], 9.]);
        for t in self.wand.iter().flat_map(|w| &w.teile).filter(|t| t.unten < z && z < t.oben) {
            let ring = t.polygon.map(|p| self.lage(p)).map(|[u, t]| Pt::new(u, t));
            let f = schneiden(&aus_kontur(&ring), &grenze);
            dazu(&mut out, self.stoff(t.lage), &f);
        }
        out
    }
    /// Wand im senkrechten Schnitt an der Stelle `u`, als `[t, z]`. Der Kern
    /// steht auf der Rohdecke, wie im Gebäudeschnitt.
    pub fn senkrecht(&self, u: f64, z: [f64; 2]) -> Schnitt {
        let mut out = Schnitt::new();
        let zone = self.book.house.as_ref().and_then(|h| h.levels.get(self.ix)).map_or(0., |f| f.plate.finish);
        for t in self.wand.iter().flat_map(|w| &w.teile) {
            let Some([innen, aussen]) = quer(&t.polygon.map(|p| self.lage(p)), u) else { continue };
            let fuss = t.lage == Lage::Kern && t.unten.abs() < 1e-6;
            let unten = if fuss { -zone } else { t.unten };
            let f = feld([innen, unten.max(z[0])], [aussen, t.oben.min(z[1])]);
            if unten.max(z[0]) < t.oben.min(z[1]) {
                dazu(&mut out, self.stoff(t.lage), &f);
            }
        }
        out
    }
    /// Grenzen der Schichten quer zur Wand an der Stelle `u`, von innen nach außen.
    pub fn schichtgrenzen(&self, z: f64, u: f64) -> Vec<f64> {
        let mut out = vec![-self.halb(), self.halb()];
        for t in self.wand.iter().flat_map(|w| &w.teile).filter(|t| t.unten < z && z < t.oben && !t.laibung) {
            out.extend(quer(&t.polygon.map(|p| self.lage(p)), u).into_iter().flatten());
        }
        out
    }
}

pub(super) fn dazu(s: &mut Schnitt, stoff: Option<Baustoff>, f: &Flaeche) {
    if f.is_empty() {
        return;
    }
    let alt = s.remove(&stoff).unwrap_or_default();
    s.insert(stoff, vereinigen(&alt, f));
}
/// Ausdehnung eines Vierecks quer an der Stelle `u`.
fn quer(p: &[[f64; 2]; 4], u: f64) -> Option<[f64; 2]> {
    let mut out: Option<[f64; 2]> = None;
    for i in 0..4 {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        if (a[0] - u) * (b[0] - u) > 0. || (a[0] - b[0]).abs() < 1e-9 {
            continue;
        }
        let t = a[1] + (b[1] - a[1]) * (u - a[0]) / (b[0] - a[0]);
        out = Some(out.map_or([t, t], |[lo, hi]| [lo.min(t), hi.max(t)]));
    }
    out.filter(|[lo, hi]| hi - lo > 1e-6)
}
