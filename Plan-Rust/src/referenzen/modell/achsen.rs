//! BIM-33 · Achsraster (`IfcGrid`) einer IFC-Datei lesen. Die Enden der Achsen
//! stehen danach in Metern in den Koordinaten der Datei. Gebogene Achsen und
//! Angaben, die sich nicht auflösen lassen, sperren die Übernahme mit Grund.
use super::{id, many, num, text, Context, Pose, Token, V};
use crate::referenzen::{add, norm, sub};
use std::collections::BTreeMap;

/// Achse mit Bezeichnung und Enden.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::referenzen) struct Strecke {
    pub name: String,
    pub enden: [V; 2],
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::referenzen) struct Fremdraster {
    pub name: String,
    /// U- und V-Achsen in der Reihenfolge der Datei.
    pub scharen: Result<[Vec<Strecke>; 2], String>,
}

struct Raster {
    name: String,
    lage: Option<u32>,
    scharen: [Vec<u32>; 3],
}
enum Kurve {
    Zug(Vec<u32>),
    /// Punkte aus einer Punktliste, `true` mit Bögen.
    Liste(u32, bool),
    /// Punkt und Vektor.
    Gerade(u32, u32),
    /// Kurve mit Anfang und Ende als Punkt oder Parameter.
    Teil(u32, [(Option<u32>, Option<f64>); 2]),
}

/// Sammelt beim Lesen der Datei, was zu Achsen gehört.
#[derive(Default)]
pub(super) struct Sammler {
    raster: Vec<Raster>,
    achsen: BTreeMap<u32, (String, u32)>,
    kurven: BTreeMap<u32, Kurve>,
    listen: BTreeMap<u32, Vec<V>>,
    vektoren: BTreeMap<u32, (u32, f64)>,
}
impl Sammler {
    pub(super) fn nimm(&mut self, class: &str, step: u32, t: &[Token]) {
        match class {
            "IFCGRID" => self.raster.push(Raster {
                name: text(t.get(2)),
                lage: id(t.get(5)),
                scharen: [7, 8, 9].map(|i| many(t.get(i))),
            }),
            "IFCGRIDAXIS" => {
                if let Some(k) = id(t.get(1)) {
                    self.achsen.insert(step, (text(t.first()), k));
                }
            }
            "IFCPOLYLINE" => {
                self.kurven.insert(step, Kurve::Zug(many(t.first())));
            }
            "IFCINDEXEDPOLYCURVE" => {
                if let Some(k) = id(t.first()) {
                    let bogen = |x: &Token| matches!(x, Token::TypedValue(n, _) if n.eq_ignore_ascii_case(b"IFCARCINDEX"));
                    let boegen = matches!(t.get(1), Some(Token::List(v)) if v.iter().any(bogen));
                    self.kurven.insert(step, Kurve::Liste(k, boegen));
                }
            }
            "IFCCARTESIANPOINTLIST2D" | "IFCCARTESIANPOINTLIST3D" => {
                if let Some(Token::List(v)) = t.first() {
                    self.listen.insert(step, v.iter().filter_map(|p| super::xyz(Some(p))).collect());
                }
            }
            "IFCLINE" => {
                if let (Some(p), Some(v)) = (id(t.first()), id(t.get(1))) {
                    self.kurven.insert(step, Kurve::Gerade(p, v));
                }
            }
            "IFCVECTOR" => {
                if let (Some(d), Some(l)) = (id(t.first()), t.get(1).and_then(num)) {
                    self.vektoren.insert(step, (d, l));
                }
            }
            "IFCTRIMMEDCURVE" => {
                let ende = |x: Option<&Token>| {
                    let Some(Token::List(v)) = x else { return (None, None) };
                    let wert = |x: &Token| match x {
                        Token::TypedValue(_, w) => w.first().and_then(num),
                        x => num(x),
                    };
                    (v.iter().find_map(|x| id(Some(x))), v.iter().find_map(wert))
                };
                if let Some(k) = id(t.first()) {
                    self.kurven.insert(step, Kurve::Teil(k, [ende(t.get(1)), ende(t.get(2))]));
                }
            }
            _ => {}
        }
    }

    pub(super) fn raster(&self, c: &Context, scale: f64) -> Vec<Fremdraster> {
        self.raster
            .iter()
            .map(|r| Fremdraster {
                name: if r.name.trim().is_empty() { "Achsraster".into() } else { r.name.trim().to_owned() },
                scharen: self.scharen(r, c, scale),
            })
            .collect()
    }

    fn scharen(&self, r: &Raster, c: &Context, scale: f64) -> Result<[Vec<Strecke>; 2], String> {
        let ort = match r.lage {
            None => Pose::default(),
            Some(k) => c.pose(k, scale, 0).ok_or("Die Lage des Achsrasters lässt sich nicht auflösen.")?,
        };
        if !r.scharen[2].is_empty() {
            return Err("Das Achsraster hat Achsen in drei Richtungen. Möglich sind zwei, die im rechten Winkel stehen.".into());
        }
        let schar = |v: &[u32]| -> Result<Vec<Strecke>, String> {
            if v.is_empty() {
                return Err("Das Achsraster hat nicht in beiden Richtungen Achsen.".into());
            }
            v.iter()
                .map(|k| {
                    let (name, kurve) = self.achsen.get(k).ok_or("Eine Achse des Rasters fehlt in der Datei.")?;
                    let enden = self.enden(*kurve, c, 0).map_err(|e| format!("Achse {name}: {e}"))?;
                    let enden = enden.map(|p| add(ort.origin, ort.vector(p.map(|x| x * scale))));
                    Ok(Strecke { name: name.trim().to_owned(), enden })
                })
                .collect()
        };
        Ok([schar(&r.scharen[0])?, schar(&r.scharen[1])?])
    }

    /// Enden einer geraden Kurve in Einheiten der Datei.
    fn enden(&self, k: u32, c: &Context, tiefe: u8) -> Result<[V; 2], String> {
        let krumm = || "Gebogene oder geknickte Achsen lassen sich nicht übernehmen.".to_owned();
        let fehlt = || "Die Achslinie lässt sich nicht auflösen.".to_owned();
        let gerade = |v: &[V]| {
            let [a, .., b] = v else { return Err(fehlt()) };
            let l = norm(sub(*b, *a));
            if l < 1e-9 {
                return Err(fehlt());
            }
            // Jeder Zwischenpunkt liegt auf der Strecke.
            let auf = |p: &V| norm(sub(*p, *a)) + norm(sub(*b, *p)) - l <= l * 1e-9;
            if v.iter().all(auf) { Ok([*a, *b]) } else { Err(krumm()) }
        };
        match self.kurven.get(&k).ok_or_else(krumm)? {
            Kurve::Zug(v) => {
                let p: Option<Vec<V>> = v.iter().map(|p| c.points.get(p).copied()).collect();
                gerade(&p.ok_or_else(fehlt)?)
            }
            Kurve::Liste(_, true) => Err(krumm()),
            Kurve::Liste(l, _) => gerade(self.listen.get(l).ok_or_else(fehlt)?),
            Kurve::Gerade(p, v) => {
                let a = *c.points.get(p).ok_or_else(fehlt)?;
                Ok([a, add(a, self.vektor(*v, c).ok_or_else(fehlt)?)])
            }
            Kurve::Teil(basis, trimmung) => {
                if tiefe > 4 {
                    return Err(fehlt());
                }
                let [a, b] = self.enden(*basis, c, tiefe + 1)?;
                // Der Parameter einer Geraden zählt in Längen ihres Vektors.
                let ende = |(p, w): &(Option<u32>, Option<f64>)| {
                    let punkt = p.and_then(|p| c.points.get(&p).copied());
                    let wert = || w.map(|w| add(a, sub(b, a).map(|x| x * w)));
                    punkt.or_else(wert).ok_or_else(fehlt)
                };
                gerade(&[ende(&trimmung[0])?, ende(&trimmung[1])?])
            }
        }
    }
    fn vektor(&self, k: u32, c: &Context) -> Option<V> {
        let (d, l) = self.vektoren.get(&k)?;
        let u = super::unit(*c.dirs.get(d)?)?;
        Some(u.map(|x| x * l))
    }
}
