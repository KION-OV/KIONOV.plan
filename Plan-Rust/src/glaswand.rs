//! BIM-39 · Glastrennwände. Eine Wand des Plans erhält anstelle ihres
//! Schichtaufbaus ein Raster aus Pfosten, Riegeln und Glasfeldern. Länge,
//! Anschlüsse und Türen kommen weiter aus der Wand, daher folgt das Raster
//! jeder Änderung ohne eigenen Schritt.
//!
//! [`Raster`] ist die einzige Quelle für Grundriss, Schnitt, Ansicht, 3D,
//! Mengen und IFC. Alle Maße in Metern. Die Vorgaben sind Beispielwerte ohne
//! Hersteller- und Nachweisbezug.
use crate::detail::Book;
use crate::fassade::raster::{teilung, REST};
use crate::fassade::Ausrichtung;
use crate::kern::{Doc, Item, Kind};
use crate::tuer::{Angabe, Angabenart};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub(crate) mod ansicht;
mod auftrag;
pub(crate) mod dialog;
mod fachauftrag;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;

type R<T> = Result<T, String>;

/// Höhe der Schnittebene im Grundriss über OK FFB.
const SCHNITTHOEHE: f64 = 1.;

/// Raster einer Glastrennwand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glaswand {
    /// Achsmaß der Pfosten, bei gleichen Feldern das Höchstmaß.
    pub raster: f64,
    #[serde(default)]
    pub ausrichtung: Ausrichtung,
    /// Ansichtsbreite und Tiefe von Pfosten und Riegeln.
    pub profil: [f64; 2],
    /// Glasdicke.
    pub glas: f64,
    /// Achshöhen zusätzlicher Riegel über OK FFB.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub riegel: Vec<f64>,
    /// Wanddicke vor der Umwandlung. Sie kehrt beim Entfernen zurück.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorher: Option<f64>,
    /// Glasart, Schallschutz, Feuerschutz und weitere Angaben mit Quelle.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub angaben: BTreeMap<Angabenart, Angabe>,
}
impl Default for Glaswand {
    fn default() -> Self {
        Self {
            raster: 1.,
            ausrichtung: Ausrichtung::Gleich,
            profil: [0.05, 0.08],
            glas: 0.01,
            riegel: vec![],
            vorher: None,
            angaben: BTreeMap::new(),
        }
    }
}
impl Glaswand {
    pub(crate) fn pruefe(&self) -> R<()> {
        for (name, v, von, bis) in [
            ("Pfostenabstand", self.raster, 0.2, 6.),
            ("Profilbreite", self.profil[0], 0.01, 0.3),
            ("Profiltiefe", self.profil[1], 0.05, 0.5),
            ("Glasdicke", self.glas, 0.004, 0.1),
        ] {
            if !v.is_finite() || v < von - 1e-9 || v > bis + 1e-9 {
                return Err(format!("{name}: Das Maß liegt zwischen {:.0} und {:.0} mm.", von * 1000., bis * 1000.));
            }
        }
        if self.glas > self.profil[1] {
            return Err("Das Glas ist dicker als das Profil tief ist. Tieferes Profil oder dünneres Glas wählen.".into());
        }
        if self.raster < self.profil[0] + 0.1 {
            return Err("Zwischen den Pfosten bleibt kein Platz für Glas. Größeren Pfostenabstand wählen.".into());
        }
        if self.riegel.len() > 12 || self.riegel.iter().any(|z| !z.is_finite() || !(0.0..=20.).contains(z)) {
            return Err("Höchstens zwölf Zusatzriegel zwischen 0 und 20 m Höhe eintragen.".into());
        }
        if self.vorher.is_some_and(|v| !v.is_finite() || !(0.01..=2.).contains(&v)) {
            return Err("Die frühere Wanddicke ist ungültig.".into());
        }
        self.angaben.iter().try_for_each(|(art, a)| a.pruefe(art.titel()))
    }
    /// Raster einer gespiegelten Wand. Sie läuft in der Gegenrichtung, das
    /// Raster beginnt deshalb am anderen Ende.
    pub(crate) fn gespiegelt(&self) -> Self {
        let ausrichtung = match self.ausrichtung {
            Ausrichtung::Anfang => Ausrichtung::Ende,
            Ausrichtung::Ende => Ausrichtung::Anfang,
            beide => beide,
        };
        Self { ausrichtung, ..self.clone() }
    }
    /// Gleiches Raster mit gleichen Angaben. Die Dicke vor der Umwandlung
    /// zählt nicht.
    pub(crate) fn gleich(&self, o: &Self) -> bool {
        Self { vorher: o.vorher, ..self.clone() } == *o
    }
}

/// Glastrennwände des Projekts, Schlüssel ist die dauerhafte Nummer der Wand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Glaswaende(pub BTreeMap<u32, Glaswand>);
impl Glaswaende {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn zu(&self, wand: u32) -> Option<&Glaswand> {
        self.0.get(&wand)
    }
    /// Gelöschte Wände nehmen ihr Raster mit.
    pub(crate) fn abgleichen(&mut self, arten: &HashMap<u32, Kind>) {
        self.0.retain(|id, _| arten.get(id) == Some(&Kind::Wall));
    }
    /// Eine kopierte Wand bekommt dasselbe Raster (BIM-47).
    pub(crate) fn kopieren(&mut self, von: u32, nach: u32) {
        if let Some(g) = self.zu(von).cloned() {
            self.0.insert(nach, g);
        }
    }
    /// Nur diese Wand, für ein Detail.
    pub(crate) fn auszug(&self, wand: u32) -> Self {
        Self(self.zu(wand).map(|g| (wand, g.clone())).into_iter().collect())
    }
    pub(crate) fn pruefe(&self, doc: &Doc, book: &Book) -> R<()> {
        for (id, g) in &self.0 {
            let wer = |e: String| format!("Glastrennwand {id}: {e}");
            g.pruefe().map_err(wer)?;
            let d = book.plan(doc, *id);
            if !d.items.iter().any(|w| w.id == *id && w.kind == Kind::Wall) {
                return Err(wer("Die Wand fehlt.".into()));
            }
            frei(book, *id).map_err(wer)?;
        }
        Ok(())
    }
}

/// Ob die Wand ein Raster statt eines Schichtaufbaus tragen kann.
fn frei(book: &Book, wand: u32) -> R<()> {
    if book.walls.contains_key(&wand) || book.types.typed_wall(wand).is_some() {
        return Err("Die Wand hat einen Schichtaufbau oder Wandtyp. Beides zusammen geht nicht. Zuerst Aufbau oder Glasraster entfernen.".into());
    }
    if book.volumes.forms.0.contains_key(&wand) {
        return Err("Die Wand ist gebogen, geneigt oder hat einen schrägen Kopf. Das Raster braucht eine gerade, senkrechte Wand.".into());
    }
    if book.feet.get(&wand) == Some(&crate::platte::boden::Foot::Tragabsicht) {
        return Err("Die Wand ist als tragend geplant. Eine Glastrennwand trägt nicht. Zuerst die Tragabsicht entfernen.".into());
    }
    if book.fassaden.liste.values().any(|f| f.wand == wand) {
        return Err("An der Wand hängt eine Fassade. Zuerst die Fassade entfernen.".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Teilart {
    Pfosten,
    Riegel,
    Glas,
}

/// Rechteck in der Wandebene: `x` ab Wandanfang auf der Achse, `z` über OK FFB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Teil {
    pub x: [f64; 2],
    pub z: [f64; 2],
    pub art: Teilart,
}
impl Teil {
    fn flaeche(&self) -> f64 {
        (self.x[1] - self.x[0]) * (self.z[1] - self.z[0])
    }
}

/// Ausgewertetes Raster mit den aktuellen Anschlüssen und Türen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raster {
    /// Lichte Strecke zwischen den Anschlüssen auf der Wandachse.
    pub x: [f64; 2],
    pub hoehe: f64,
    pub tiefe: f64,
    pub teile: Vec<Teil>,
}

/// Mengen einer Glastrennwand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Mengen {
    pub felder: usize,
    pub glas: f64,
    pub pfosten: f64,
    pub riegel: f64,
    pub profil: f64,
}

impl Raster {
    /// `cuts` sind die Öffnungen als Bereich auf der Achse und ihre Höhen.
    pub fn neu(g: &Glaswand, x: [f64; 2], hoehe: f64, dicke: f64, cuts: &[([f64; 2], [f64; 2])]) -> Self {
        let mut r = Self { x, hoehe, tiefe: g.profil[1].min(dicke), teile: vec![] };
        let mut ab = x[0];
        for (c, z) in cuts {
            let c = [c[0].max(ab), c[1].min(x[1])];
            if c[1] - c[0] <= REST {
                continue;
            }
            r.abschnitt(g, [ab, c[0]]);
            r.feld(g, c, [0., z[0]]);
            r.feld(g, c, [z[1], hoehe]);
            ab = c[1];
        }
        r.abschnitt(g, [ab, x[1]]);
        r
    }
    fn lege(&mut self, x: [f64; 2], z: [f64; 2], art: Teilart) {
        if x[1] - x[0] > 1e-9 && z[1] - z[0] > 1e-9 {
            self.teile.push(Teil { x, z, art });
        }
    }
    /// Volle Wandhöhe zwischen zwei Anschlüssen mit Randpfosten an beiden Seiten.
    fn abschnitt(&mut self, g: &Glaswand, x: [f64; 2]) {
        let (l, p, h) = (x[1] - x[0], g.profil[0], self.hoehe);
        if l <= 2. * p + REST {
            // Kein Platz für Glas, das Profil füllt den Rest.
            return self.lege(x, [0., h], Teilart::Pfosten);
        }
        let (felder, _) = teilung(l - 2. * p, p, g.raster, g.ausrichtung);
        let mut ab = x[0];
        for f in &felder {
            let f = [x[0] + p + f[0], x[0] + p + f[1]];
            self.lege([ab, f[0]], [0., h], Teilart::Pfosten);
            self.feld(g, f, [0., h]);
            ab = f[1];
        }
        self.lege([ab, x[1]], [0., h], Teilart::Pfosten);
    }
    /// Ein Feld mit Riegel unten und oben, dazwischen Zusatzriegel und Glas.
    fn feld(&mut self, g: &Glaswand, x: [f64; 2], z: [f64; 2]) {
        let p = g.profil[0];
        if z[1] - z[0] <= 2. * p + REST {
            return self.lege(x, z, Teilart::Riegel);
        }
        let mut hoehen: Vec<f64> = g.riegel.clone();
        hoehen.sort_by(f64::total_cmp);
        let mut ab = z[0] + p;
        self.lege(x, [z[0], ab], Teilart::Riegel);
        for h in hoehen {
            let r = [h - p / 2., h + p / 2.];
            if r[0] < ab + REST || r[1] > z[1] - p - REST {
                continue;
            }
            self.lege(x, [ab, r[0]], Teilart::Glas);
            self.lege(x, r, Teilart::Riegel);
            ab = r[1];
        }
        self.lege(x, [ab, z[1] - p], Teilart::Glas);
        self.lege(x, [z[1] - p, z[1]], Teilart::Riegel);
    }
    /// Teile in der Schnittebene des Grundrisses.
    pub fn im_plan(&self, t: &Teil) -> bool {
        let z = SCHNITTHOEHE.min(self.hoehe / 2.);
        t.z[0] <= z && t.z[1] > z
    }
    pub fn mengen(&self) -> Mengen {
        let mut m = Mengen::default();
        for t in &self.teile {
            match t.art {
                Teilart::Glas => {
                    m.felder += 1;
                    m.glas += t.flaeche();
                }
                Teilart::Pfosten => m.pfosten += t.z[1] - t.z[0],
                Teilart::Riegel => m.riegel += t.x[1] - t.x[0],
            }
            if t.art != Teilart::Glas {
                m.profil += t.flaeche();
            }
        }
        m
    }
}

/// Raster einer Wand im Zusammenhang mit ihren Nachbarn und Öffnungen.
pub(crate) fn raster(plan: &Doc, book: &Book, wand: &Item) -> Option<Raster> {
    book.glaswaende.zu(wand.id)?;
    let cuts: Vec<&Item> = plan.items.iter().filter(|o| o.kind.is_opening() && o.host == wand.id).collect();
    crate::schichten::einzelwand(plan, book, wand, &cuts)?.glas
}
