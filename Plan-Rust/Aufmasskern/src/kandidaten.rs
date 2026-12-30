//! Bauteile, Dachflächen und sichtbare Anlagen aus Messpunkten
//! (AUF-15). Alle Längen in Metern, Z zeigt nach oben. Ein Kandidat beschreibt
//! nur, was die Punkte tragen: Jedes Maß nennt Unsicherheit und Herkunft, jeder
//! Abschnitt ohne Punkte bleibt eine Annahme. Baustoff, Medium und Tragwirkung
//! sind aus der Geometrie nicht bekannt.
use crate::{
    flaechen::Face,
    wolke::{valid, Point, Xyz},
    Result,
};
use nalgebra::Vector3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod ausgleich;
pub mod beispiel;
mod flaechenbau;
mod leitung;
mod raum;
mod stuetze;
#[cfg(test)]
mod tests;
mod unterzug;

use raum::{raeume, Ebene, Raum};
type V = Vector3<f64>;
const MAX_PUNKTE: usize = 131_072;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Klasse {
    Stuetze,
    Unterzug,
    Leitung,
    Treppe,
    Dach,
    Front,
    Heizkoerper,
    Sanitaer,
}
impl Klasse {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stuetze => "Stütze",
            Self::Unterzug => "Unterzug",
            Self::Leitung => "Leitung",
            Self::Treppe => "Treppe mit Podest",
            Self::Dach => "Dach mit First und Traufen",
            Self::Front => "Front · Nutzung offen",
            Self::Heizkoerper => "Heizkörper",
            Self::Sanitaer => "Sanitärobjekt",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Herkunft {
    /// Von Messpunkten auf beiden Seiten oder entlang des Abschnitts gestützt.
    Gemessen,
    /// Aus dem Ende einer Nachbarfläche oder der Wandfläche geschlossen.
    Abgeleitet,
    /// Keine Messpunkte. Verdeckt oder unterbrochen.
    Angenommen,
}
impl Herkunft {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gemessen => "gemessen",
            Self::Abgeleitet => "abgeleitet",
            Self::Angenommen => "angenommen",
        }
    }
}
/// Länge mit Unsicherheit. Die Spanne stammt aus der zweifachen Streuung der
/// Punkte und dem Punktabstand an verdeckten Kanten. Systematische Fehler von
/// Gerät, Einpassung und Oberfläche sind darin nicht enthalten.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mass {
    pub wert: f64,
    pub unsicherheit: f64,
    pub herkunft: Herkunft,
}
impl Mass {
    fn gueltig(&self, max: f64) -> bool {
        (0.005..=max).contains(&self.wert)
            && (1e-6..=1.).contains(&self.unsicherheit)
            && self.herkunft != Herkunft::Angenommen
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "form", deny_unknown_fields)]
pub enum Querschnitt {
    /// Bei der Stütze liegt `breite` entlang [`Kandidat::richtung`]. Beim
    /// Unterzug ist `breite` waagrecht quer zur Achse und `tiefe` die Höhe
    /// unter der Deckenfläche. Bei Treppen Laufbreite und Auftritt, bei
    /// Dächern Firstlänge und Höhe über der ersten Traufe, bei einer Front
    /// Breite und Höhe. Für diese Klassen ist die Tiefe kein Bauteilaufbau.
    Rechteck {
        breite: Mass,
        tiefe: Mass,
    },
    Rund {
        durchmesser: Mass,
    },
}
/// Teil der Achse. Nur Abschnitte mit Messpunkten sind gemessen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Abschnitt {
    pub von: Xyz,
    pub bis: Xyz,
    pub herkunft: Herkunft,
    pub punkte: usize,
}
impl Abschnitt {
    pub fn laenge(&self) -> f64 {
        (V::from(self.bis) - V::from(self.von)).norm()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kandidat {
    pub klasse: Klasse,
    /// Weitere Klassen, die zur selben Geometrie passen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternativen: Vec<Klasse>,
    pub querschnitt: Querschnitt,
    /// Stütze: Richtung der Breite im Grundriss. Sonst Richtung der Achse.
    pub richtung: Xyz,
    /// Lückenlose Folge entlang der Achse, verdeckte Teile eingeschlossen.
    pub abschnitte: Vec<Abschnitt>,
    /// Gemessene Höhe von Boden und Deckenfläche am Bauteil.
    pub boden: Option<f64>,
    pub decke: Option<f64>,
    /// Streuung der stützenden Punkte um den Querschnitt.
    pub rms: f64,
    /// Quellnummern der stützenden Messpunkte, aufsteigend.
    pub punkte: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hinweise: Vec<String>,
}
impl Kandidat {
    pub fn anfang(&self) -> Xyz {
        self.abschnitte.first().map_or([0.; 3], |a| a.von)
    }
    pub fn ende(&self) -> Xyz {
        self.abschnitte.last().map_or([0.; 3], |a| a.bis)
    }
    pub fn laenge(&self) -> f64 {
        self.abschnitte.iter().map(Abschnitt::laenge).sum()
    }
    /// Summe der Abschnitte ohne Messpunkte.
    pub fn angenommen(&self) -> f64 {
        self.abschnitte
            .iter()
            .filter(|a| a.herkunft == Herkunft::Angenommen)
            .map(Abschnitt::laenge)
            .sum()
    }
    /// Prüft den inneren Zusammenhang. Ein Abschnitt ohne Punkte darf nie als
    /// gemessen gelten, auch nicht nach einer Bestätigung.
    pub fn pruefe(&self) -> Result<()> {
        let fehler = || -> Result<()> { Err("Der Messkandidat ist widersprüchlich.".into()) };
        let masse = match &self.querschnitt {
            Querschnitt::Rechteck { breite, tiefe } => {
                let max = if self.klasse == Klasse::Dach {
                    200.
                } else {
                    5.
                };
                breite.gueltig(max) && tiefe.gueltig(max)
            }
            Querschnitt::Rund { durchmesser } => durchmesser.gueltig(5.),
        };
        let hoehe = |h: Option<f64>| h.is_none_or(|z| valid([0., 0., z]));
        if !masse
            || !valid(self.richtung)
            || (V::from(self.richtung).norm() - 1.).abs() > 1e-6
            || !(0.0..=0.25).contains(&self.rms)
            || !hoehe(self.boden)
            || !hoehe(self.decke)
            || self.alternativen.contains(&self.klasse)
            || self.alternativen.len() > 3
            || self.hinweise.len() > 12
            || self.hinweise.iter().any(|h| h.len() > 400)
        {
            return fehler();
        }
        if self.punkte.is_empty()
            || self.punkte.len() > MAX_PUNKTE
            || self.punkte[0] == 0
            || self.punkte.windows(2).any(|w| w[0] >= w[1])
        {
            return fehler();
        }
        if self.abschnitte.is_empty() || self.abschnitte.len() > 400 {
            return fehler();
        }
        for a in &self.abschnitte {
            let leer = a.punkte == 0;
            if !valid(a.von)
                || !valid(a.bis)
                || a.laenge() < 1e-4
                || leer != (a.herkunft == Herkunft::Angenommen)
            {
                return fehler();
            }
        }
        if self
            .abschnitte
            .windows(2)
            .any(|w| (V::from(w[0].bis) - V::from(w[1].von)).norm() > 1e-6)
            || self.abschnitte.iter().all(|a| a.punkte == 0)
            || self
                .abschnitte
                .iter()
                .try_fold(0usize, |n, a| n.checked_add(a.punkte))
                .is_none_or(|n| n > self.punkte.len())
        {
            return fehler();
        }
        flaechenbau::pruefe(self)
    }
}
/// Auffällige Stelle, die zu keiner der Klassen verlässlich passt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offen {
    pub ort: Xyz,
    pub grund: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Befund {
    pub kandidaten: Vec<Kandidat>,
    pub offen: Vec<Offen>,
}

struct Suche<'a> {
    p: Vec<V>,
    rows: Vec<u64>,
    ursprung: V,
    ebenen: Vec<Ebene>,
    /// Gehört zu einer kleineren ebenen Fläche, etwa einer Schrankfront.
    eben: Vec<bool>,
    /// Punkte abseits der Raumflächen, die noch kein Kandidat belegt.
    frei: Vec<usize>,
    t: f64,
    befund: Befund,
    check: &'a mut dyn FnMut() -> Result<()>,
}
impl Suche<'_> {
    fn welt(&self, p: V) -> Xyz {
        (p + self.ursprung).into()
    }
    fn offen(&mut self, ort: V, grund: &str) {
        if self.befund.offen.len() < 200 {
            self.befund.offen.push(Offen {
                ort: self.welt(ort),
                grund: grund.into(),
            });
        }
    }
    fn entnehmen(&mut self, ids: &[usize]) {
        let weg = ids.iter().copied().collect::<BTreeSet<_>>();
        self.frei.retain(|i| !weg.contains(i));
    }
    fn nummern(&self, ids: &[usize]) -> Vec<u64> {
        let mut r = ids.iter().map(|&i| self.rows[i]).collect::<Vec<_>>();
        r.sort_unstable();
        r.dedup();
        r
    }
    /// Lage einer Raumwand entlang `e` ab `c`, wenn sie nahe `soll` liegt.
    fn wand(&self, c: V, e: V, soll: f64) -> Option<f64> {
        self.ebenen
            .iter()
            .filter(|w| w.gross && w.stehend && w.n.dot(&e).abs() > 0.9986)
            .filter(|w| w.nahe(&(c + e * soll), 3. * self.t + 0.04))
            .map(|w| w.n.dot(&(w.o - c)) / w.n.dot(&e))
            .min_by(|a, b| (a - soll).abs().total_cmp(&(b - soll).abs()))
    }
}
/// Zusammenhängende Zellen einschließlich der Diagonalen.
fn gruppen(mut zellen: BTreeSet<[i64; 2]>) -> Vec<Vec<[i64; 2]>> {
    let mut out = Vec::new();
    while let Some(start) = zellen.pop_first() {
        let mut offen = vec![start];
        let mut gruppe = Vec::new();
        while let Some([x, y]) = offen.pop() {
            gruppe.push([x, y]);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let q = [x + dx, y + dy];
                    if zellen.remove(&q) {
                        offen.push(q);
                    }
                }
            }
        }
        gruppe.sort_unstable();
        out.push(gruppe);
    }
    out
}
/// Sichtbares Stück entlang einer Achse.
#[derive(Clone, Copy, Debug)]
struct Lauf {
    zellen: [i64; 2],
    von: f64,
    bis: f64,
    n: usize,
}
/// Sichtbare Stücke aus den Stationen der stützenden Punkte. Fehlen mehr als
/// zwei Rasterfelder, beginnt ein neues Stück.
fn laeufe(stationen: &[f64], feld: f64) -> Vec<Lauf> {
    let mut raster = BTreeMap::<i64, (usize, f64, f64)>::new();
    for &s in stationen {
        let e = raster.entry((s / feld).floor() as i64).or_insert((0, s, s));
        e.0 += 1;
        e.1 = e.1.min(s);
        e.2 = e.2.max(s);
    }
    let mut out = Vec::<Lauf>::new();
    for (k, (n, a, b)) in raster {
        if n < 2 {
            continue;
        }
        if let Some(l) = out.last_mut().filter(|l| k - l.zellen[1] <= 3) {
            l.zellen[1] = k;
            l.bis = b;
            l.n += n;
        } else {
            out.push(Lauf {
                zellen: [k, k],
                von: a,
                bis: b,
                n,
            });
        }
    }
    // Zwei Punkte auf gleicher Höhe ergeben noch kein sichtbares Stück.
    out.retain(|l| l.bis - l.von >= 0.02);
    out
}
/// Gemessene Stücke und die Lücken dazwischen als lückenlose Folge.
fn abschnitte(laeufe: &[Lauf], ort: impl Fn(f64) -> Xyz) -> Vec<Abschnitt> {
    let mut out = Vec::new();
    for (i, l) in laeufe.iter().enumerate() {
        if i > 0 {
            out.push(Abschnitt {
                von: ort(laeufe[i - 1].bis),
                bis: ort(l.von),
                herkunft: Herkunft::Angenommen,
                punkte: 0,
            });
        }
        out.push(Abschnitt {
            von: ort(l.von),
            bis: ort(l.bis),
            herkunft: Herkunft::Gemessen,
            punkte: l.n,
        });
    }
    out
}
fn verdeckt(abschnitte: &[Abschnitt]) -> Option<String> {
    let m = abschnitte
        .iter()
        .filter(|a| a.herkunft == Herkunft::Angenommen)
        .map(Abschnitt::laenge)
        .sum::<f64>();
    (m > 0.).then(|| {
        format!("{m:.2} m verdeckt oder unterbrochen. Der Verlauf dort ist angenommen.")
            .replacen('.', ",", 1)
    })
}

/// Sucht Kandidaten in den Punkten. `faces` sind die Messflächen derselben
/// Punktmenge aus [`crate::flaechen::detect`]. `toleranz` ist der zulässige
/// Abstand eines Punkts vom Querschnitt.
pub fn suche(
    points: &[Point],
    faces: &[Face],
    toleranz: f64,
    mut check: impl FnMut() -> Result<()>,
) -> Result<Befund> {
    if !(0.001..=0.02).contains(&toleranz) {
        return Err("Für die Bauteilsuche einen Suchabstand von 1 bis 20 mm wählen.".into());
    }
    if points.is_empty() || points.len() > MAX_PUNKTE || faces.len() > 24 {
        return Err("Zu viele oder keine Messpunkte für die Bauteilsuche.".into());
    }
    check()?;
    let mut index = HashMap::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        if p.row == 0 || !valid(p.xyz) || index.insert(p.row, i).is_some() {
            return Err("Unklare oder doppelte Quellnummer.".into());
        }
    }
    let ursprung = V::from(points[0].xyz.map(f64::floor));
    let p = points
        .iter()
        .map(|q| V::from(q.xyz) - ursprung)
        .collect::<Vec<_>>();
    let mut eben = vec![false; p.len()];
    let mut ebenen = Vec::new();
    for f in faces {
        f.validate()?;
        let ids = f
            .rows
            .iter()
            .map(|row| index.get(row).copied())
            .collect::<Option<Vec<_>>>()
            .ok_or("Messpunkt der Fläche fehlt im Ausgangsscan.")?;
        let e = Ebene::neu(f, ursprung, &ids.iter().map(|&i| p[i]).collect::<Vec<_>>());
        // Schmale Streifen können auf einem Rohr liegen und bleiben im Spiel.
        if !e.gross && e.schmal >= 0.15 {
            for i in ids {
                eben[i] = true;
            }
        }
        ebenen.push(e);
    }
    let frei = (0..p.len())
        .filter(|&i| {
            !ebenen
                .iter()
                .any(|e| e.gross && e.nahe(&p[i], 3. * toleranz))
        })
        .collect();
    let mut s = Suche {
        rows: points.iter().map(|q| q.row).collect(),
        p,
        ursprung,
        ebenen,
        eben,
        frei,
        t: toleranz,
        befund: Befund::default(),
        check: &mut check,
    };
    let raeume = raeume(&s.ebenen);
    if raeume.is_empty() {
        s.offen(
            V::zeros(),
            "Boden und Decke sind nicht gemeinsam erfasst. Stützen und Unterzüge bleiben offen.",
        );
    }
    for r in &raeume {
        stuetze::suche(&mut s, r)?;
        unterzug::suche(&mut s, r)?;
    }
    leitung::suche(&mut s)?;
    flaechenbau::suche(&mut s, faces, &index)?;
    for k in &s.befund.kandidaten {
        k.pruefe()?;
    }
    Ok(s.befund)
}
