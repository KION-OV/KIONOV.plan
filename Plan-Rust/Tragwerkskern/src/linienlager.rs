//! Gerichtete Linienlager an geraden Schalenrändern. Einheiten kN und m.
//! Federsteifigkeiten für Wege und Drehungen werden über die halben
//! angrenzenden Segmentlängen den echten FE-Knoten zugeordnet.
use crate::{
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    polygon::{dot, ringe},
    system::{minus, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};


#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linie {
    pub name: String,
    pub id: String,
    pub a: Punkt,
    pub b: Punkt,
    pub fix: [bool; 3],
    pub feder: [f64; 3],
    #[serde(default, skip_serializing_if = "Drehung::frei")]
    pub drehung: Drehung,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drehung {
    pub fix: [bool; 3],
    /// Steifigkeit pro Meter Lagerlänge, kNm/(rad·m).
    pub feder: [f64; 3],
}
const ACHSEN: [&str; 6] = ["X", "Y", "Z", "φx", "φy", "φz"];
impl Drehung {
    pub fn frei(&self) -> bool {
        self.fix == [false; 3] && self.feder == [0.; 3]
    }

}
#[derive(Clone, Debug, Serialize)]
struct Knoten {
    node: usize,
    station_m: f64,
    einfluss_m: f64,
    feder_kn_m: [f64; 3],
    drehfeder_knm_rad: [f64; 3],
}
#[derive(Serialize)]
struct Reihe {
    name: String,
    #[serde(rename = "memberId")]
    id: String,
    laenge_m: f64,
    knoten: Vec<Knoten>,
}
#[derive(Default)]
struct Anteil {
    fix: bool,
    k: f64,
    eigentuemer: Vec<usize>,
    federn: Vec<f64>,
}
struct Zuordnung {
    reihen: Vec<Reihe>,
    grad: BTreeMap<(usize, usize), Anteil>,
}
const EPS: f64 = 1e-7;
fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (1. + a.abs().max(b.abs()))
}
impl Linie {
    pub fn gehalten(&self, j: usize) -> bool {
        if j < 3 {
            self.fix[j]
        } else {
            self.drehung.fix[j - 3]
        }
    }
    pub fn steifigkeit(&self, j: usize) -> f64 {
        if j < 3 {
            self.feder[j]
        } else {
            self.drehung.feder[j - 3]
        }
    }
    pub fn belegt(&self, j: usize) -> bool {
        self.gehalten(j) || self.steifigkeit(j) > 0.
    }
    pub fn pruefen(&self, s: &System) -> R<()> {
        if self.name.trim().is_empty()
            || self.id.trim().is_empty()
            || self.beleg.trim().len() < 5
            || self
                .a
                .iter()
                .chain(self.b.iter())
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || norm(minus(self.b, self.a)) < 1e-5
        {
            return Err("Eindeutiger Name, Bauteil, zwei getrennte Punkte in m und Beleg für die Lagerung erforderlich.".into());
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Das Last abtragende Bauteil fehlt.")?;
        // „Für den KI-Agenten sperren“ betrifft die automatische Bearbeitung. Manuell
        // zugeordnete gerade Ränder bleiben Teil der regulären Netzprüfung.
        if !t.flaeche || t.rolle != Rolle::Tragend || t.bogen.is_some() {
            return Err(
                "Linienlager auf einen geraden Rand einer tragenden ebenen Schale legen.".into(),
            );
        }
        if !(0..6).any(|j| self.belegt(j))
            || (0..6).any(|j| {
                let k = self.steifigkeit(j);
                !k.is_finite() || k < 0. || k > 0. && self.gehalten(j)
            })
        {
            return Err("Mindestens einen Weg oder eine Drehung halten. Pro Richtung entweder fest oder positive Feder je m Lagerlänge.".into());
        }
        if !self.drehung.frei() && self.drehung.fix != [true; 3] {
            let ringe = ringe(t)?;
            let r = ringe
                .first()
                .filter(|v| v.len() >= 3)
                .ok_or("Schalenebene fehlt.")?;
            let v = minus(r[1], r[0]);
            let a = r
                .iter()
                .skip(2)
                .map(|p| crate::system::kreuz(v, minus(*p, r[0])))
                .max_by(|a, b| norm(*a).total_cmp(&norm(*b)))
                .ok_or("Schalenebene fehlt.")?;
            let l = norm(a);
            if l <= 1e-14 || !l.is_finite() {
                return Err("Entartete Schalenebene.".into());
            }
            for j in 0..3 {
                if self.belegt(3 + j) && a[j].abs() > 1e-10 * l {
                    return Err(format!("{} liegt nicht in der Schalenebene. Keine unbestimmte Bohrrotation halten. Tangentiale globale Achse wählen oder bei räumlich starrem Anschluss alle Drehungen fixieren.",ACHSEN[j+3]));
                }
            }
        }
        Ok(())
    }
    fn reihe(
        &self,
        m: &Netz,
        kanten: &BTreeMap<[usize; 2], usize>,
        belegt: &mut BTreeSet<([usize; 2], usize)>,
    ) -> R<Reihe> {
        let d = minus(self.b, self.a);
        let len = norm(d);
        let e = d.map(|u| u / len);
        let ort = |i| {
            let p = minus(m.punkte[i], self.a);
            let u = dot(p, e);
            (u >= -EPS && u <= len + EPS && norm(minus(p, e.map(|x| x * u))) <= EPS).then_some(u)
        };
        let mut seg = vec![];
        for (&[i, j], &n) in kanten {
            if n != 1 {
                continue;
            }
            if let (Some(u), Some(v)) = (ort(i), ort(j)) {
                for r in 0..6 {
                    if self.belegt(r) && !belegt.insert(([i, j], r)) {
                        return Err(format!(
                            "Überlappende Linienlager an Kante K{i} bis K{j} in {}.",
                            ACHSEN[r]
                        ));
                    }
                }
                seg.push(if u < v { (u, v, i, j) } else { (v, u, j, i) });
            }
        }
        seg.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut knoten = Vec::<Knoten>::new();
        let punkt = |id, x| Knoten {
            node: id,
            station_m: x,
            einfluss_m: 0.,
            feder_kn_m: [0.; 3],
            drehfeder_knm_rad: [0.; 3],
        };
        for (u, v, i, j) in seg {
            if knoten.is_empty() {
                knoten.push(punkt(i, u));
            }
            let k = knoten.last_mut().unwrap();
            if k.node != i || !gleich(k.station_m, u) || v <= u {
                return Err(
                    "Unterbrochener, überlappender oder unvollständiger Schalenrand.".into(),
                );
            }
            k.einfluss_m += (v - u) * 0.5;
            let mut k = punkt(j, v);
            k.einfluss_m = (v - u) * 0.5;
            knoten.push(k);
        }
        if knoten.len() < 2
            || knoten[0].station_m.abs() > EPS
            || (knoten.last().unwrap().station_m - len).abs() > EPS
            || !gleich(knoten.iter().map(|t| t.einfluss_m).sum(), len)
        {
            return Err("A bis B muss lückenlos auf einer geraden Außenkante oder Öffnungskante der zugeordneten Schale verlaufen.".into());
        }
        for k in &mut knoten {
            k.feder_kn_m = self.feder.map(|v| v * k.einfluss_m);
            k.drehfeder_knm_rad = self.drehung.feder.map(|v| v * k.einfluss_m);
            if k.feder_kn_m
                .iter()
                .chain(&k.drehfeder_knm_rad)
                .any(|x| !x.is_finite())
            {
                return Err("Abgeleitete Knotenfeder ist nicht endlich.".into());
            }
        }
        Ok(Reihe {
            name: self.name.clone(),
            id: self.id.clone(),
            laenge_m: len,
            knoten,
        })
    }
}
pub fn anker(s: &System, anker: &mut Vec<Punkt>) -> R<()> {
    if s.linienlager.len() > 3000 {
        return Err("Mehr als 3000 Linienlager im System.".into());
    }
    let mut namen = BTreeSet::new();
    for (i, l) in s.linienlager.iter().enumerate() {
        l.pruefen(s)
            .map_err(|e| format!("Linienlager {} · {e}", i + 1))?;
        if !namen.insert(l.name.trim()) {
            return Err(format!(
                "{} · Name des Linienlagers doppelt vergeben.",
                l.name
            ));
        }
        anker.extend([l.a, l.b]);
    }
    Ok(())
}
fn zuordnen(s: &System, m: &Netz) -> R<Zuordnung> {
    let mut map: BTreeMap<&str, BTreeMap<[usize; 2], usize>> = s
        .linienlager
        .iter()
        .map(|l| (l.id.as_str(), BTreeMap::new()))
        .collect();
    for (q, _, id) in &m.schalen {
        let Some(kanten) = map.get_mut(id.as_str()) else {
            continue;
        };
        if q.len() != 3 {
            return Err(format!(
                "{id} · Ebenes Dreiecksnetz für Linienlager erforderlich."
            ));
        }
        for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
            *kanten.entry([i.min(j), i.max(j)]).or_insert(0) += 1;
        }
    }
    let mut reihen = vec![];
    let mut grad = BTreeMap::<(usize, usize), Anteil>::new();
    let mut belegt = BTreeSet::new();
    for (index, l) in s.linienlager.iter().enumerate() {
        let r = l
            .reihe(m, &map[l.id.as_str()], &mut belegt)
            .map_err(|e| format!("{} · {e}", l.name))?;
        for k in &r.knoten {
            for j in 0..6 {
                if !l.belegt(j) {
                    continue;
                }
                let a = grad.entry((k.node, j)).or_default();
                if !a.eigentuemer.is_empty() && a.fix != l.gehalten(j) {
                    return Err(format!(
                        "{} · Feder und Fixierung treffen an K{} in {} zusammen.",
                        l.name, k.node, ACHSEN[j]
                    ));
                }
                // Ein Eckknoten hat nur eine Fixierung. Federbeiträge
                // benachbarter, nicht überlappender Längen sind additiv.
                a.fix = l.gehalten(j);
                let fed = l.steifigkeit(j) * k.einfluss_m;
                a.k += fed;
                if !a.k.is_finite() {
                    return Err("Summenfeder ist nicht endlich.".into());
                }
                a.eigentuemer.push(index);
                a.federn.push(fed);
            }
        }
        reihen.push(r);
    }
    Ok(Zuordnung { reihen, grad })
}
/// Tatsächlich gelagerte Netzkanten, unabhängig vom Verlauf am Nachbarrand.
/// Translationen und Rotationen bleiben getrennt. Eine rein rotatorische
/// Bindung liefert keine äußere Transversalkraft.
pub fn spuren(s: &System, m: &Netz) -> R<BTreeMap<[usize; 2], [bool; 6]>> {
    let mut aus = BTreeMap::<[usize; 2], [bool; 6]>::new();
    if s.linienlager.is_empty() {
        return Ok(aus);
    }
    for (r, l) in zuordnen(s, m)?.reihen.iter().zip(&s.linienlager) {
        for w in r.knoten.windows(2) {
            let mut k = [w[0].node, w[1].node];
            k.sort_unstable();
            let p = aus.entry(k).or_default();
            for (j, a) in p.iter_mut().enumerate() {
                *a |= l.belegt(j);
            }
        }
    }
    Ok(aus)
}

pub fn einsetzen(s: &System, m: &mut Netz) -> R<()> {
    if s.linienlager.is_empty() {
        return Ok(());
    }
    let z = zuordnen(s, m)?;
    for &(i, j) in z.grad.keys() {
        if m.fix.get(&i).is_some_and(|x| x[j])
            || m.federn.get(&i).is_some_and(|x| x[j] != 0.)
            || m.kontakt.contains_key(&(i, j))
        {
            return Err(format!(
                "K{i} · Punkt- und Linienlager belegen beide die Richtung {}.",
                ACHSEN[j]
            ));
        }
    }
    for ((i, j), a) in z.grad {
        m.lager.insert(i);
        m.fix.entry(i).or_default()[j] = a.fix;
        m.federn.entry(i).or_default()[j] = a.k;
    }
    Ok(())
}

/// (Knoten, Freiheitsgrad, beteiligte Linien, Anteil an der Reaktion).
/// Nur additive Federn haben ein eindeutiges Teilungsverhältnis.
/// Eine mehrfach fixierte Ecke bleibt gemeinsam ausgewiesen.
pub fn reaktionsanteile(s: &System, m: &Netz) -> R<Vec<(usize, usize, Vec<usize>, f64)>> {
    let mut aus = Vec::new();
    if s.linienlager.is_empty() {
        return Ok(aus);
    }
    for ((i, j), a) in zuordnen(s, m)?.grad {
        if m.fix.get(&i).is_none_or(|x| x[j] != a.fix)
            || m.federn.get(&i).is_none_or(|x| !gleich(x[j], a.k))
        {
            return Err(format!(
                "Linienlager an K{i} stimmt mit der Rechengeometrie nicht überein."
            ));
        }
        if a.fix {
            aus.push((i, j, a.eigentuemer, 1.));
        } else {
            for (linie, steifigkeit) in a.eigentuemer.into_iter().zip(a.federn) {
                aus.push((i, j, vec![linie], steifigkeit / a.k));
            }
        }
    }
    Ok(aus)
}
