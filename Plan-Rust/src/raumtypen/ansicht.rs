//! Zeichnet Vorkommen und ihre bewussten Abweichungen in den Grundriss. Die
//! Markierung gibt es nur am Bildschirm, nicht in Plänen und Ausgaben.
use super::*;
use crate::app::{sem, Plan, TEAL, WARNUNG, WHITE};
use eframe::egui::*;

/// Kleinstes Vorkommen an dieser Stelle. Räume liegen vor dem Geschoss.
pub(super) fn treffer(b: &Book, ix: usize, p: Pt) -> Option<u32> {
    let token = b.identity.part("storey", ix);
    let rt = &b.raumtypen;
    let an = rt.vorkommen.iter().filter(|(_, v)| v.geschoss == token).filter_map(|(id, v)| {
        let typ = rt.typen.get(&v.typ)?;
        let (lo, hi) = typ.rahmen();
        let q = v.lage.zurueck(p);
        let darin = q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y;
        darin.then_some((*id, typ.art, (hi.x - lo.x) * (hi.y - lo.y)))
    });
    an.min_by(|a, b| (a.1 == Art::Geschoss).cmp(&(b.1 == Art::Geschoss)).then(a.2.total_cmp(&b.2))).map(|a| a.0)
}

pub(super) fn umriss(typ: &Typ, lage: &Lage) -> [Pt; 4] {
    let (lo, hi) = typ.rahmen();
    [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(|p| lage.punkt(p))
}

/// Markiert abweichende Teile. `alle` zeigt auch die Rahmen der Vorkommen.
pub(super) fn malen(p: &Painter, doc: &Doc, b: &Book, ix: usize, scale: f32, alle: bool, wahl: Option<u32>, map: impl Fn(Pt) -> Pos2) {
    let rt = &b.raumtypen;
    let token = b.identity.part("storey", ix);
    for (id, v) in rt.vorkommen.iter().filter(|(_, v)| v.geschoss == token) {
        let Some(typ) = rt.typen.get(&v.typ) else { continue };
        let gewaehlt = wahl == Some(*id);
        if alle && (gewaehlt || typ.art == Art::Raum) {
            let mut ring: Vec<Pos2> = umriss(typ, &v.lage).into_iter().map(&map).collect();
            if gewaehlt {
                p.add(Shape::convex_polygon(ring.clone(), TEAL.gamma_multiply(0.12), Stroke::NONE));
            }
            ring.push(ring[0]);
            let strich = Stroke::new(if gewaehlt { 2.5_f32 } else { 1.2 }, if v.abweichend() { WARNUNG } else { TEAL });
            p.extend(Shape::dashed_line(&ring, strich, 8., 4.));
            if scale > 14. {
                let oben = ring.iter().fold(ring[0], |a, q| pos2(a.x.min(q.x), a.y.min(q.y)));
                let text = if v.lage.gespiegelt { format!("{} · gespiegelt", v.name) } else { v.name.clone() };
                p.text(oben + vec2(6., 6.), Align2::LEFT_TOP, text, sem(11.), strich.color);
            }
        }
        for (nr, bindung) in v.teile.iter().filter(|(_, b)| !b.eigen.is_empty()) {
            let da = match &bindung.ziel {
                Ziel::Bauteil(id) => finde(doc, *id).map(mitte),
                Ziel::Moebel(id) => b.volumes.furniture.iter().find(|m| m.id == *id).map(|m| m.mitte()),
                Ziel::Fehlt | Ziel::Ausbau(_) | Ziel::Raum(_) => None,
                z => super::lesen::Blick { d: doc, b }
                    .weiteres(ix, &v.lage, z, |z| v.nummer(z))
                    .and_then(|t| super::weitere::ort(&t))
                    .map(|p| v.lage.punkt(p)),
            };
            let soll = || match typ.teile.get(nr)? {
                Teil::Bauteil(b) => Some(v.lage.punkt(mitte(&b.item))),
                Teil::Moebel(m) => Some(v.lage.punkt(m.mitte())),
                Teil::Raum(r) => Some(v.lage.punkt(r.lage.ursprung)),
                t => super::weitere::ort(t).map(|p| v.lage.punkt(p)),
            };
            let Some(ort) = da.or_else(soll).map(&map) else { continue };
            p.circle_filled(ort, 7., WHITE);
            p.circle_stroke(ort, 7., Stroke::new(2_f32, WARNUNG));
            p.text(ort, Align2::CENTER_CENTER, "≠", sem(11.), WARNUNG);
            if scale > 30. {
                let felder: Vec<_> = bindung.eigen.iter().map(|f| f.titel()).collect();
                p.text(ort + vec2(11., 0.), Align2::LEFT_CENTER, felder.join(", "), sem(10.), WARNUNG);
            }
        }
    }
}

impl Plan {
    /// Bewusste Abweichungen im Grundriss des aktiven Geschosses.
    pub(crate) fn raumtypen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.raumtypen.is_empty() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        malen(p, &self.doc, &self.book, self.book.index(), scale, false, None, map);
    }
}
