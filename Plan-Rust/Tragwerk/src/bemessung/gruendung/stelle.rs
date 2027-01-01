//! Lager eines Bauteils am Fuß: Stütze auf Einzelfundament oder Wand auf
//! Streifen. Jeder Lagerknoten gehört zu genau einem Bauteil, damit die Summe
//! der Fundamentlasten gleich der Summe der Auflagerkräfte bleibt.
use super::*;
use crate::{
    fem::{norm, Netz, Punkt},
    system::{kreuz, minus, System},
};
use std::collections::{BTreeMap, BTreeSet};

/// Lagetoleranz in m.
pub(super) const NAH: f64 = 1e-6;

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Stuetze,
    Wand,
}
pub(super) struct Stelle {
    pub knoten: BTreeMap<usize, Punkt>,
    /// Mitte des Fußes in der Bauteilachse auf Höhe des Lagers.
    pub mitte: Punkt,
    /// Drehwinkel der Fundamentachse x in Grad.
    pub winkel: f64,
    /// Fußfläche in den Fundamentachsen x und y in m.
    pub fuss: [f64; 2],
    pub streifen: bool,
    /// Lagerknoten am Fuß, die bereits zu einem anderen Bauteil gehören.
    pub vergeben: usize,
    /// Gründe, warum der Nachweis an diesem Fuß unvollständig bleibt.
    pub offen: Vec<String>,
}
pub(super) fn gleich(a: Punkt, b: Punkt) -> bool {
    norm(minus(a, b)) < NAH
}
fn form(t: &Körper) -> Option<Form> {
    if t.rolle != Rolle::Tragend || t.bettung.is_some() {
        return None;
    }
    let p = t.eckpunkte();
    let a = *p.first()?;
    if !t.flaeche {
        let d = minus(*p.last()?, a);
        return (d[2].abs() > d[0].hypot(d[1])).then_some(Form::Stuetze);
    }
    let v = minus(*p.get(1)?, a);
    let n = p
        .iter()
        .skip(2)
        .map(|q| kreuz(v, minus(*q, a)))
        .max_by(|a, b| norm(*a).total_cmp(&norm(*b)))?;
    (norm(n) > 0. && n[2].abs() <= NAH * norm(n)).then_some(Form::Wand)
}
fn unten(t: &Körper) -> f64 {
    t.eckpunkte()
        .iter()
        .map(|p| p[2])
        .fold(f64::INFINITY, f64::min)
}
fn senkrecht(m: &Netz, i: usize) -> bool {
    m.fix.get(&i).is_some_and(|f| f[2]) || m.federn.get(&i).is_some_and(|f| f[2] > 0.)
}
/// Lagerknoten mit senkrechter Halterung, die nicht zu einer Bettung gehören.
pub(super) fn lagerknoten(s: &System, m: &Netz) -> BTreeSet<usize> {
    ohne_bettung(s, m)
        .into_iter()
        .filter(|i| senkrecht(m, *i))
        .collect()
}
pub(super) fn ohne_bettung(s: &System, m: &Netz) -> BTreeSet<usize> {
    let gebettet: BTreeSet<&str> = s
        .teile
        .iter()
        .filter(|t| t.bettung.is_some())
        .map(|t| t.id.as_str())
        .collect();
    let mut k: BTreeSet<usize> = m.lager.iter().copied().collect();
    for (ids, _, id) in &m.schalen {
        if gebettet.contains(id.as_str()) {
            for i in ids {
                k.remove(i);
            }
        }
    }
    k
}
/// Lagerknoten am Fuß je Bauteil. Ein Knoten kann an mehreren Bauteilen liegen.
fn fussknoten<'a>(s: &'a System, m: &'a Netz) -> Vec<(&'a str, BTreeSet<usize>)> {
    let lager = lagerknoten(s, m);
    let staebe = m
        .staebe
        .iter()
        .flat_map(|(i, j, _, _, id)| [(id, *i), (id, *j)]);
    let schalen = m
        .schalen
        .iter()
        .flat_map(|(ids, _, id)| ids.iter().map(move |i| (id, *i)));
    let mut je = BTreeMap::<&str, BTreeSet<usize>>::new();
    for (id, i) in staebe.chain(schalen) {
        if lager.contains(&i) {
            je.entry(id).or_default().insert(i);
        }
    }
    s.teile
        .iter()
        .filter(|t| form(t).is_some())
        .filter_map(|t| {
            let z = unten(t);
            let mut k = je.remove(t.id.as_str())?;
            k.retain(|i| (m.punkte[*i][2] - z).abs() < NAH);
            Some((t.id.as_str(), k))
        })
        .collect()
}
impl Stelle {
    pub fn trifft(&self, knoten: &BTreeMap<usize, Punkt>) -> bool {
        knoten
            .values()
            .any(|p| self.knoten.values().any(|q| gleich(*p, *q)))
    }
    pub fn finden(a: &Auftrag, t: &Körper) -> Option<Self> {
        let art = form(t)?;
        let m = a.netz;
        // Eindeutige Eigentümerschaft auch bei anderer Reihenfolge im Modell.
        let mut gemeinsam = vec![];
        let mut belegt = BTreeSet::<usize>::new();
        let mut am_fuss = BTreeSet::new();
        let alle = fussknoten(&a.stand.system, m);
        if let Some((_, k)) = alle.iter().find(|(id, _)| *id == t.id) {
            am_fuss = k.clone();
        }
        for (id, k) in alle {
            if id == t.id {
                continue;
            }
            if id < t.id.as_str() {
                belegt.extend(&k);
            }
            if art == Form::Wand {
                let Some(nachbar) = a
                    .stand
                    .system
                    .teile
                    .iter()
                    .find(|n| n.id == id && form(n) == Some(Form::Wand))
                else {
                    continue;
                };
                for &i in am_fuss.intersection(&k) {
                    let am_ende =
                        |w: &Körper| w.eckpunkte().iter().any(|&p| gleich(p, m.punkte[i]));
                    let typ = match (am_ende(t), am_ende(nachbar)) {
                        (true, true) => "Eck- oder Endstoß",
                        (false, false) => "Kreuzung",
                        _ => "T-Stoß",
                    };
                    let traeger = id.min(t.id.as_str());
                    gemeinsam.push(format!("{typ} mit {id} bei K{i} · Reaktion nur bei {traeger}. Gemeinsame Druckfläche, Längsbiegung und Anschlussbewehrung nachweisen."));
                }
            }
        }
        let knoten: BTreeMap<usize, Punkt> = am_fuss
            .difference(&belegt)
            .map(|&i| (i, m.punkte[i]))
            .collect();
        if knoten.is_empty() && gemeinsam.is_empty() {
            return None;
        }
        let vergeben = am_fuss.len() - knoten.len();
        let ecken = t.eckpunkte();
        let mut offen = gemeinsam;
        if art == Form::Stuetze {
            let achsen = t.stabachsen(minus(*ecken.last()?, ecken[0]));
            if t.stahlprofil.is_some() || t.kaltprofil.is_some() {
                offen.push(
                    "Stahlstütze · Maße der Fußplatte als Lasteinleitungsfläche fehlen.".into(),
                );
            }
            return Some(Self {
                knoten,
                mitte: *ecken.iter().min_by(|a, b| a[2].total_cmp(&b[2]))?,
                // Querschnittshöhe h entlang der lokalen Achse z, Breite b entlang y.
                winkel: drehung(achsen[2]),
                fuss: [t.h, t.b],
                streifen: false,
                vergeben,
                offen,
            });
        }
        let z = unten(t);
        let rand: Vec<Punkt> = ecken
            .iter()
            .copied()
            .filter(|p| (p[2] - z).abs() < NAH)
            .collect();
        let von = *rand.first()?;
        let bis = *rand
            .iter()
            .max_by(|a, b| norm(minus(**a, von)).total_cmp(&norm(minus(**b, von))))?;
        let d = minus(bis, von);
        let laenge = norm(d);
        if laenge < NAH {
            return None;
        }
        if t.bogen.is_some() || rand.len() != 2 {
            offen.push(
                "Wandfuß · Nur ein gerader, durchgehender unterer Rand ist als Streifen prüfbar."
                    .into(),
            );
        }
        if !t.loecher.is_empty() || !t.aussparungen.is_empty() || ecken.len() != 4 {
            offen.push(
                "Wand mit Öffnung oder Versprung · Biegung des Streifens in Längsrichtung gesondert nachweisen."
                    .into(),
            );
        }
        let station = |i: &usize| {
            let v = minus(m.punkte[*i], von);
            (0..3).map(|j| v[j] * d[j]).sum::<f64>() / laenge
        };
        let (anfang, ende) = am_fuss
            .iter()
            .map(station)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(u, o), x| {
                (u.min(x), o.max(x))
            });
        if anfang > NAH || ende < laenge - NAH {
            offen.push("Wandfuß · Das Lager deckt nicht die ganze Wandlänge ab.".into());
        }
        let dicke = m.schalen.iter().find(|(_, _, id)| *id == t.id)?.1;
        Some(Self {
            knoten,
            mitte: std::array::from_fn(|i| (von[i] + bis[i]) / 2.),
            winkel: drehung(d),
            fuss: [laenge, dicke],
            streifen: true,
            vergeben,
            offen,
        })
    }
}
/// Winkel in Grad über −90 bis 90. Das Rechteck ist punktsymmetrisch.
fn drehung(d: Punkt) -> f64 {
    let w = d[1].atan2(d[0]).to_degrees();
    if w > 90. {
        w - 180.
    } else if w <= -90. {
        w + 180.
    } else {
        w
    }
}
