//! BIM-41 · Fußbodenaufbau, Bekleidung, Decke und Sockelleiste als
//! IfcCovering. Jede Schicht ist ein eigener Körper aus derselben Geometrie
//! wie Grundriss, Schnitt und 3D.
use super::*;
use crate::ausbau::ansicht::koerper;
use crate::ausbau::geometrie::{self, abziehen, aus_kontur, inhalt, schneiden, Flaeche, Koerper};
use crate::ausbau::Art;
use crate::baukoerper::Face;

fn netz(teile: &[Koerper], z: f64) -> Vec<Face> {
    let mut out = Vec::new();
    for k in teile {
        koerper(&mut |points, color| out.push(Face { points, color }), k, [0; 3], -z);
    }
    out
}

/// Raumbezogene Fußböden der Ebene. Hier entfällt die Fußbodenzone der
/// Geschossplatte.
pub(super) fn raumboeden(d: &Doc, book: &Book, i: usize) -> Flaeche {
    if book.ausbau.auf_ebene(i).all(|a| a.art() != Art::Boden) {
        return vec![];
    }
    let lagen = geometrie::ebene(d, book, i);
    lagen.into_iter().filter_map(|(_, l)| l.ok()).filter(|l| l.art == Art::Boden).flat_map(|l| l.umriss).collect()
}

impl File {
    /// Rest der Fußbodenzone neben den raumbezogenen Fußböden mit der Fläche,
    /// die ihr fehlt. `None`, wenn nichts übrig bleibt.
    pub(super) fn restboden(&mut self, outline: &[Pt], loecher: &[(Pt, Pt)], raeume: &Flaeche, h: f64, rgb: u32) -> (Option<Id>, f64) {
        let mut ganz = aus_kontur(outline);
        for (a, b) in loecher {
            ganz = abziehen(&ganz, &aus_kontur(&[*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y)]));
        }
        let weg = inhalt(&schneiden(&ganz, raeume));
        let flaeche = abziehen(&ganz, raeume);
        if inhalt(&flaeche) < 1e-6 {
            return (None, weg);
        }
        let faces = netz(&[Koerper { flaeche, unten: 0., oben: h }], 0.);
        (Some(self.triangulated(&faces, rgb)), weg)
    }

    pub(super) fn innenausbau(&mut self, level: Location, d: &Doc, book: &Book, i: usize, z: f64, contained: &mut Vec<Id>) {
        if book.ausbau.auf_ebene(i).next().is_none() {
            return;
        }
        for (nr, l) in geometrie::ebene(d, book, i) {
            let (Ok(l), Some(a)) = (l, book.ausbau.get(nr)) else { continue };
            let koerper: Vec<Id> = l
                .teile
                .iter()
                .filter(|t| !t.stoff.hohl())
                .filter_map(|t| {
                    let faces = netz(&l.scheiben(t), z);
                    let [r, g, b] = t.stoff.rgb();
                    (!faces.is_empty()).then(|| self.faceset(&faces, (r as u32) << 16 | (g as u32) << 8 | b as u32))
                })
                .collect();
            if koerper.is_empty() {
                continue;
            }
            let shape = self.tessellation(&koerper);
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("ausbau/{nr}");
            let rolle = match l.art {
                Art::Boden => "FLOORING",
                Art::Wand => "CLADDING",
                Art::Decke => "CEILING",
                Art::Sockel => "SKIRTINGBOARD",
            };
            let tag = a.name();
            let id = self.root("COVERING", &key, &a.typ.name, &format!("{},#{at},#{shape},{},.{rolle}.", label(&a.typ.id), label(&tag)));
            let hoch = l.teile.iter().map(|t| t.oben).fold(f64::MIN, f64::max) - l.teile.iter().map(|t| t.unten).fold(f64::MAX, f64::min);
            let mut werte = vec![("LayerStructure", identifier(&a.typ.aufbau()))];
            if l.art.an_wand() {
                let ansicht = l.teile.last().map_or(0., |t| t.ansicht);
                werte.extend([("Length", length(l.laenge)), ("Height", length(hoch)), ("NetArea", area(ansicht))]);
                werte.push(("Thickness", length(a.typ.dicke())));
            } else {
                werte.extend([("TotalThickness", length(hoch)), ("NetArea", area(l.teile.first().map_or(0., |t| inhalt(&t.flaeche))))]);
            }
            if let Some(f) = &l.felder {
                werte.extend([
                    ("PanelLength", length(f.mass[0])),
                    ("PanelWidth", length(f.mass[1])),
                    ("PanelCount", format!("IFCINTEGER({})", f.ganz)),
                    ("EdgePanelCount", format!("IFCINTEGER({})", f.rand)),
                ]);
            }
            if !l.luken.is_empty() {
                werte.push(("AccessPanelCount", format!("IFCINTEGER({})", l.luken.len())));
            }
            self.properties(id, &key, &tag, &werte);
            contained.push(id);
        }
    }
}
