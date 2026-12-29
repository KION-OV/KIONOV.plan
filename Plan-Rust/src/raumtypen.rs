//! BIM-35 · Raum- und Geschosstypen. Wiederkehrende Räume wie Hotelzimmer,
//! Bad oder Wohnung und ganze Regelgeschosse stehen einmal als [`Typ`] im
//! Projekt. Ein [`Vorkommen`] setzt den Typ an eine Stelle, auch gedreht oder
//! gespiegelt.
//!
//! Wände, Öffnungen, Möbel, Innenausbau, Stützen, Träger, Treppen, Schächte
//! und Leitungen eines Vorkommens bleiben normale Bauteile des Projekts mit
//! ihrer dauerhaften Kennung. Grundriss, Schnitt, Ansicht, 3D, Mengen und IFC
//! lesen sie deshalb ohne Sonderweg. Das
//! Vorkommen merkt sich nur, welches Bauteil zu welchem Teil des Typs gehört
//! und welche Felder bewusst abweichen ([`Feld`]).
//!
//! Regeln:
//! - Eine Änderung am Typ geht an alle Vorkommen. Abweichende Felder behalten
//!   den Wert des Vorkommens.
//! - Ändert jemand ein Bauteil eines Vorkommens direkt, entsteht daraus eine
//!   Abweichung ([`abgleich`]). Sie bleibt, bis sie jemand zurücksetzt.
//! - Benachbarte Räume teilen sich Wände. Steht an der Stelle schon eine Wand,
//!   schließt das Vorkommen dort an. Dicke und Höhe bestimmt dann das Bauteil,
//!   dem die Wand gehört, und jede Wand zählt in den Mengen einmal.
//! - Änderungen laufen nur über [`Auftrag`], gleich für Hand und KI-Agent.
use crate::{
    anschlusskante::Freiraum,
    ausbau::Ort,
    detail::{Book, Spec},
    erschliessung::Schachtangabe,
    kern::{Doc, Item, Kind, Pt},
    moebel::Piece,
    netze::raumtyp::{Leitung, Netzpunkt},
    oeffnung::Ausstattung,
    platte::boden::Foot,
    stuetze::{Stuetze, Traeger},
    technik::Kreis,
    treppe::Stair,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod abgleich;
mod ansicht;
mod auftrag;
mod erfassen;
mod fachauftrag;
mod fenster;
pub(crate) mod kopie;
mod lage;
mod lesen;
mod mengen;
mod schreiben;
#[cfg(test)]
mod tests;
mod uebergabe;
mod aendern;
pub(crate) mod gruppen;
mod weitere;

pub(crate) use auftrag::{Auftrag, Quelle, Teilwerte};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Editor, Formular};
pub(crate) use lage::Lage;
pub(crate) use mengen::tabelle;
#[allow(unused_imports)] // Übergabe an die Einheiten aus BIM-34.
pub(crate) use uebergabe::{raumvorkommen, Raumvorkommen};

type R<T> = Result<T, String>;

/// Zahlenrauschen in Metern. Größere Unterschiede sind eine Abweichung.
const TOL: f64 = 1e-6;
/// Geschossbezug, solange die dauerhafte Kennung noch nicht vergeben ist.
const NEU: &str = "neu/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    Raum,
    Geschoss,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Raum => "Raumtyp",
            Self::Geschoss => "Geschosstyp",
        }
    }
}

/// Feld eines Bauteils, das im Vorkommen vom Typ abweichen darf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Feld {
    Lage,
    Breite,
    Hoehe,
    Bruestung,
    Dicke,
    Anschlag,
    Aufbau,
    Ausstattung,
    Freiraum,
    Sturz,
    Wandfuss,
    Bauteiltyp,
    Ausfuehrung,
    /// Raster einer Glastrennwand (BIM-39).
    Glasraster,
    /// Das Bauteil fehlt in diesem Vorkommen bewusst.
    Entfernt,
}
impl Feld {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Lage => "Lage",
            Self::Breite => "Breite",
            Self::Hoehe => "Höhe",
            Self::Bruestung => "Brüstung",
            Self::Dicke => "Dicke",
            Self::Anschlag => "Anschlag",
            Self::Aufbau => "Aufbau",
            Self::Ausstattung => "Ausstattung",
            Self::Freiraum => "Freiraum am Fenster",
            Self::Sturz => "Sturz",
            Self::Wandfuss => "Wandfuß",
            Self::Bauteiltyp => "Bauteiltyp",
            Self::Ausfuehrung => "Ausführung",
            Self::Glasraster => "Glasraster",
            Self::Entfernt => "entfernt",
        }
    }
}
type Felder = BTreeSet<Feld>;

/// Sturz einer Öffnung. `mm` leer nimmt sie aus der Vorgabe der Wand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sturz {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mm: Option<[u16; 2]>,
}

/// Zuordnung zu einem Bauteiltyp und die dort lokal gehaltenen Maße.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Typbezug {
    pub nummer: u32,
    pub lokal: u8,
}

/// Wand, Öffnung, Leuchte oder Linie in den Koordinaten des Typs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bauteil {
    /// `id` ist die Teilnummer, `host` die Teilnummer der Bezugswand.
    pub item: Item,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aufbau: Option<Spec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ausstattung: Option<Ausstattung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    freiraum: Option<Freiraum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wandfuss: Option<Foot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bauteiltyp: Option<Typbezug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sturz: Option<Sturz>,
    /// Öffnung in der Wand eines enthaltenen Raums: Teil des Geschosstyps
    /// und Teil des Raumtyps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wirt: Option<[u32; 2]>,
    /// Stromkreis oder Luftsystem einer Leuchte oder eines Luftauslasses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kreis: Option<Kreis>,
    /// BIM-47: Raster einer Glastrennwand anstelle des Schichtaufbaus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glaswand: Option<crate::glaswand::Glaswand>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ausbauteil {
    pub typ: crate::ausbau::Typ,
    pub ort: Ort,
    /// Teilnummern der bekleideten Wände. Leer bedeutet alle Raumwände.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    waende: Vec<u32>,
    /// BIM-41: Höhe, Feldmaß und Revisionsöffnungen wie am Bauteil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hoehe: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    feld: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    revision: Vec<crate::ausbau::Revision>,
    /// PLN-17: Verlegung des Fußbodens in Koordinaten des Typs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verlegung: Option<crate::ausbau::Verlegung>,
}
/// Raum in einem Geschosstyp. Er bleibt ein Vorkommen seines Raumtyps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumteil {
    pub typ: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    pub lage: Lage,
    /// Bewusste Abweichungen dieses Raums vom Raumtyp.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    eigen: BTreeMap<u32, Eigen>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Eigen {
    felder: Felder,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    teil: Option<Teil>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Teil {
    Bauteil(Box<Bauteil>),
    Moebel(Box<Piece>),
    Ausbau(Box<Ausbauteil>),
    Raum(Box<Raumteil>),
    Stuetze(Box<Stuetze>),
    /// `von` und `bis` nennen Teilnummern der Stützen.
    Traeger(Box<Traeger>),
    Treppe(Box<Stair>),
    /// Geschosse zählen ab dem Geschoss des Vorkommens.
    Schacht(Box<Schachtangabe>),
    Netzpunkt(Box<Netzpunkt>),
    Leitung(Leitung),
}
impl Teil {
    pub(crate) fn item(&self) -> Option<&Item> {
        match self {
            Self::Bauteil(b) => Some(&b.item),
            _ => None,
        }
    }
    fn wand(&self) -> bool {
        self.item().is_some_and(|i| i.kind == Kind::Wall)
    }
    fn oeffnung(&self) -> bool {
        self.item().is_some_and(|i| i.kind.is_opening())
    }
    /// Reihenfolge beim Einsetzen: jedes Teil findet seinen Bezug vor.
    fn rang(&self) -> u8 {
        match self {
            Self::Bauteil(_) if self.wand() => 0,
            Self::Raum(_) => 1,
            Self::Bauteil(_) => 2,
            Self::Moebel(_) | Self::Stuetze(_) => 3,
            Self::Ausbau(_) | Self::Traeger(_) | Self::Treppe(_) | Self::Schacht(_) => 4,
            Self::Netzpunkt(_) => 5,
            Self::Leitung(_) => 6,
        }
    }
    pub(crate) fn titel(&self, nr: u32) -> String {
        match self {
            Self::Bauteil(b) => format!("{} {nr}", crate::app::name(b.item.kind)),
            Self::Moebel(m) => format!("{} {nr}", m.name()),
            Self::Ausbau(a) => format!("{} {nr}", a.typ.art.label()),
            Self::Raum(r) if !r.name.is_empty() => r.name.clone(),
            Self::Raum(_) => format!("Raum {nr}"),
            Self::Stuetze(_) => format!("Stütze {nr}"),
            Self::Traeger(_) => format!("Träger {nr}"),
            Self::Treppe(_) => format!("Treppe {nr}"),
            Self::Schacht(a) => format!("{} {nr}", a.art()),
            Self::Netzpunkt(n) => n.titel(nr),
            Self::Leitung(_) => format!("Leitung {nr}"),
        }
    }
}

/// Angaben, die ein Raum des Typs ins Raumbuch einträgt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumangabe {
    pub punkt: Pt,
    pub name: String,
    pub nutzung: String,
    pub bodenbelag: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Typ {
    pub name: String,
    pub art: Art,
    /// Lichte Geschosshöhe am Vorbild. Wände mit dieser Höhe reichen in jedem
    /// Geschoss bis zur Decke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lichte: Option<f64>,
    letztes_teil: u32,
    pub teile: BTreeMap<u32, Teil>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    raeume: Vec<Raumangabe>,
}
impl Typ {
    fn bauteil(&self, nr: u32) -> Option<&Bauteil> {
        match self.teile.get(&nr)? {
            Teil::Bauteil(b) => Some(b),
            _ => None,
        }
    }
    /// Bezugswand einer Öffnung in den Koordinaten des Typs.
    fn wirt(&self, b: &Bauteil) -> Option<&Item> {
        if b.wirt.is_some() {
            return None;
        }
        self.bauteil(b.item.host).map(|w| &w.item).filter(|w| w.kind == Kind::Wall)
    }
    /// Fenster des Typs mit ihrer Teilnummer.
    pub(crate) fn fenster(&self) -> impl Iterator<Item = (u32, &crate::kern::Item)> {
        self.teile.iter().filter_map(|(nr, t)| Some((*nr, t.item().filter(|i| i.kind == Kind::Window)?)))
    }
    /// Umgebendes Rechteck der Wandachsen in den Koordinaten des Typs.
    pub(crate) fn rahmen(&self) -> (Pt, Pt) {
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut p = |q: Pt| {
            lo = Pt::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Pt::new(hi.x.max(q.x), hi.y.max(q.y));
        };
        for t in self.teile.values() {
            if let Some(i) = t.item().filter(|i| i.kind != Kind::Dim) {
                p(i.a);
                p(i.b);
            }
        }
        if lo.x > hi.x {
            return (Pt::default(), Pt::default());
        }
        (lo, hi)
    }
    fn neue_nummer(&mut self) -> u32 {
        self.letztes_teil += 1;
        self.letztes_teil
    }
}

/// Worauf ein Teil des Typs im Projekt zeigt.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ziel {
    Bauteil(u32),
    Moebel(String),
    Ausbau(u32),
    /// Nummer des Raumvorkommens in einem Geschosstyp.
    Raum(u32),
    Stuetze(u32),
    Traeger(u32),
    /// Nummer der Treppe ab dem Geschoss des Vorkommens.
    Treppe(u32),
    Schacht(u32),
    Netzpunkt(u32),
    Leitung(u32),
    Fehlt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bindung {
    pub ziel: Ziel,
    /// Das Bauteil gehört nicht zu diesem Vorkommen. Es stand schon da oder
    /// gehört zum Nachbarraum.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anschluss: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub eigen: Felder,
}
impl Bindung {
    fn entfernt() -> Self {
        Self { ziel: Ziel::Fehlt, anschluss: false, eigen: [Feld::Entfernt].into() }
    }
    /// Hier nicht möglich, etwa eine Treppe ohne Geschoss darüber. Das ist keine
    /// Abweichung. Die nächste Änderung am Typ versucht es wieder.
    fn offen() -> Self {
        Self { ziel: Ziel::Fehlt, anschluss: false, eigen: Felder::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vorkommen {
    pub typ: u32,
    pub name: String,
    /// Dauerhafte Kennung des Geschosses.
    pub geschoss: String,
    pub lage: Lage,
    pub teile: BTreeMap<u32, Bindung>,
}
impl Vorkommen {
    /// Teilnummer, die in diesem Vorkommen auf das Ziel zeigt.
    fn nummer(&self, ziel: &Ziel) -> Option<u32> {
        self.teile.iter().find(|(_, b)| b.ziel == *ziel).map(|(nr, _)| *nr)
    }
    /// Bauteil, das dieses Vorkommen selbst mitbringt.
    fn eigenes(&self, id: u32) -> Option<u32> {
        self.teile
            .iter()
            .find(|(_, b)| !b.anschluss && b.ziel == Ziel::Bauteil(id))
            .map(|(nr, _)| *nr)
    }
    pub(crate) fn abweichend(&self) -> bool {
        self.teile.values().any(|b| !b.eigen.is_empty())
    }
}

/// Alle Typen und Vorkommen des Projekts. Nummern werden nicht neu vergeben.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Raumtypen {
    letzter_typ: u32,
    letztes_vorkommen: u32,
    pub(crate) typen: BTreeMap<u32, Typ>,
    pub(crate) vorkommen: BTreeMap<u32, Vorkommen>,
}
impl Raumtypen {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    fn typ(&self, nr: u32) -> R<&Typ> {
        self.typen.get(&nr).ok_or_else(|| format!("Den Typ {nr} gibt es nicht."))
    }
    fn stelle(&self, nr: u32) -> R<&Vorkommen> {
        self.vorkommen.get(&nr).ok_or_else(|| format!("Das Vorkommen {nr} gibt es nicht."))
    }
    /// Vorkommen eines Typs in der Reihenfolge ihrer Nummern.
    pub(crate) fn von(&self, typ: u32) -> impl Iterator<Item = (u32, &Vorkommen)> {
        self.vorkommen.iter().filter(move |(_, v)| v.typ == typ).map(|(k, v)| (*k, v))
    }
    /// Vorkommen, das ein Bauteil mitbringt, und die Teilnummer.
    pub(crate) fn besitzer(&self, id: u32) -> Option<(u32, u32)> {
        self.vorkommen.iter().find_map(|(k, v)| Some((*k, v.eigenes(id)?)))
    }
    /// Geschossvorkommen, zu dem ein Raumvorkommen gehört.
    fn eltern(&self, raum: u32) -> Option<u32> {
        let gehoert = |v: &&Vorkommen| v.teile.values().any(|b| b.ziel == Ziel::Raum(raum));
        self.vorkommen.iter().find(|(_, v)| gehoert(v)).map(|(k, _)| *k)
    }
    /// Bewusste Abweichungen in Worten, je Teil eine Zeile.
    pub(crate) fn abweichungen(&self, vorkommen: u32) -> Vec<(u32, String)> {
        let Some(v) = self.vorkommen.get(&vorkommen) else { return Vec::new() };
        let typ = self.typen.get(&v.typ);
        let teile = v.teile.iter().filter(|(_, b)| !b.eigen.is_empty());
        teile
            .map(|(nr, b)| {
                let titel = typ.and_then(|t| t.teile.get(nr)).map_or_else(|| format!("Teil {nr}"), |t| t.titel(*nr));
                let felder: Vec<_> = b.eigen.iter().map(|f| f.titel()).collect();
                (*nr, format!("{titel}: {}", felder.join(", ")))
            })
            .collect()
    }
    fn neues_vorkommen(&mut self) -> u32 {
        self.letztes_vorkommen += 1;
        self.letztes_vorkommen
    }
    fn neuer_typ(&mut self) -> u32 {
        self.letzter_typ += 1;
        self.letzter_typ
    }

    /// Prüfung beim Laden. Fehlende Bauteile sind kein Fehler, sie werden bei
    /// der nächsten Änderung als Abweichung geführt.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        let zu_gross = |k: Option<&u32>, n: u32| k.is_some_and(|k| *k > n);
        if zu_gross(self.typen.keys().next_back(), self.letzter_typ)
            || zu_gross(self.vorkommen.keys().next_back(), self.letztes_vorkommen)
        {
            return Err("Die Nummern der Raumtypen passen nicht zusammen.".into());
        }
        let mut namen = BTreeSet::new();
        for (k, t) in &self.typen {
            pruefe_name(&t.name)?;
            if !namen.insert(t.name.to_lowercase()) {
                return Err(format!("Den Typ „{}“ gibt es zweimal.", t.name));
            }
            if zu_gross(t.teile.keys().next_back(), t.letztes_teil) || t.teile.contains_key(&0) {
                return Err(format!("Im Typ „{}“ sind Teilnummern ungültig.", t.name));
            }
            for (nr, teil) in &t.teile {
                if let Some(i) = teil.item() {
                    if i.id != *nr || i.kind.is_opening() && i.host != 0 && !t.teile.get(&i.host).is_some_and(Teil::wand) {
                        return Err(format!("Im Typ „{}“ fehlt der Bezug von Teil {nr}.", t.name));
                    }
                }
                if !weitere::bezug_ok(teil, &t.teile) {
                    return Err(format!("Im Typ „{}“ fehlt der Bezug von Teil {nr}.", t.name));
                }
                if let Teil::Raum(r) = teil {
                    let raum = self.typen.get(&r.typ).is_some_and(|u| u.art == Art::Raum);
                    if t.art != Art::Geschoss || r.typ == *k || !raum {
                        return Err(format!("Im Typ „{}“ fehlt der Raumtyp von Teil {nr}.", t.name));
                    }
                }
            }
        }
        for (k, v) in &self.vorkommen {
            v.lage.pruefe()?;
            let t = self.typ(v.typ)?;
            if v.teile.keys().any(|nr| !t.teile.contains_key(nr)) {
                return Err(format!("Vorkommen {k} enthält Teile, die der Typ „{}“ nicht kennt.", t.name));
            }
        }
        Ok(())
    }
}
fn pruefe_name(name: &str) -> R<()> {
    let n = name.chars().count();
    if n == 0 || n > 40 || name.trim() != name || name.chars().any(char::is_control) {
        return Err("Für den Typ einen Namen mit 1 bis 40 Zeichen wählen.".into());
    }
    Ok(())
}

/// Zahl der Geschosse, ohne Gebäude eines.
fn ebenen(b: &Book) -> usize {
    b.house.as_ref().map_or(1, |h| h.levels.len())
}
/// Lage des Geschosses mit dieser Kennung.
fn ebene(b: &Book, kennung: &str) -> Option<usize> {
    if let Some(ix) = kennung.strip_prefix(NEU) {
        return ix.parse().ok().filter(|ix| *ix < ebenen(b));
    }
    (0..ebenen(b)).find(|ix| b.identity.part("storey", ix) == kennung)
}
fn plan<'a>(d: &'a Doc, b: &'a Book, ix: usize) -> &'a Doc {
    b.house.as_ref().map_or(d, |h| h.doc(d, ix))
}
fn lichte(b: &Book, ix: usize) -> Option<f64> {
    b.house.as_ref().and_then(|h| h.levels.get(ix)).map(|l| l.clear)
}
fn finde(d: &Doc, id: u32) -> Option<&Item> {
    d.items.iter().find(|i| i.id == id)
}
fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn richtung(i: &Item) -> Pt {
    (i.b - i.a) * (1. / i.a.dist(i.b).max(1e-12))
}
fn mitte(i: &Item) -> Pt {
    (i.a + i.b) * 0.5
}
fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
fn liste(teile: &[String], hoechstens: usize) -> String {
    let mut text = teile.iter().take(hoechstens).cloned().collect::<Vec<_>>().join(", ");
    if teile.len() > hoechstens {
        text += &format!(" und {} weitere", teile.len() - hoechstens);
    }
    text
}
