//! Vergleich zweier Modellstände. Verglichen wird das ganze Projekt bis auf
//! ausdrücklich genannte Teile, die keine Menge ändern. Neue Projektdaten
//! zählen damit von selbst als Änderung.
use crate::{
    detail::{Book, Spec},
    gebaeude::House,
    identitaet::Registry,
    kern::Doc,
    oeffnung::Oeffnungen,
};
use std::collections::BTreeMap;

pub(super) struct Abdruck {
    rest: Book,
    doc: Doc,
    haus: Option<House>,
    kennungen: Registry,
    waende: BTreeMap<u32, Spec>,
    fenster: BTreeMap<u32, Spec>,
    oeffnungen: Oeffnungen,
}
impl Abdruck {
    pub fn neu(doc: &Doc, book: &Book) -> Self {
        let mut rest = book.clone();
        // Preise und die Stufen Bestand, Rückbau, Neubau rechnen danach.
        rest.costs = Default::default();
        rest.phases = Default::default();
        rest.renovation = None;
        // Achsen und Nutzungseinheiten sind Bezug und Auswertung, keine Bauteile.
        rest.achsen = Default::default();
        rest.einheiten = Default::default();
        rest.zonen = Default::default(); // ENE-01, KUE-01
        rest.waermebruecken = Default::default(); // ENE-03
        // Aufnahmen, Protokolle und Ausgaben enthalten keine Bauteilmengen.
        rest.media = Default::default();
        rest.images = Default::default();
        rest.stock = Default::default();
        rest.kandidaten = Default::default();
        rest.survey = Default::default();
        rest.sources = Default::default();
        rest.inspections = Default::default();
        rest.results = Default::default();
        rest.references = Default::default();
        rest.sheets = Default::default();
        rest.field = Default::default();
        rest.agent = Default::default();
        rest.durchbruchsanfragen = Default::default(); // KOD-06
        rest.uebergaben = Default::default(); // PLN-12, KOD-07
        rest.blender = Default::default();
        rest.history = Vec::new();
        rest.releases = Vec::new();
        Self {
            doc: doc.clone(),
            haus: rest.house.take(),
            kennungen: std::mem::take(&mut rest.identity),
            waende: std::mem::take(&mut rest.walls),
            fenster: std::mem::take(&mut rest.windows),
            oeffnungen: std::mem::take(&mut rest.oeffnungen),
            rest,
        }
    }
    pub fn vergleich<'a>(&'a self, neu: &'a Self) -> Vergleich<'a> {
        Vergleich { alt: self, neu, rest: self.rest == neu.rest && self.huelle(neu) }
    }
    fn plan(&self, ix: usize) -> &Doc {
        self.haus.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix))
    }
    /// Geschosshöhen, Treppen und Dachplatte, die mehrere Geschosse betreffen.
    fn huelle(&self, neu: &Self) -> bool {
        match (&self.haus, &neu.haus) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.levels.len() == b.levels.len()
                    && a.datum == b.datum
                    && a.stairs == b.stairs
                    && a.roof == b.roof
                    && a.levels.iter().zip(&b.levels).all(|(x, y)| {
                        x.clear == y.clear && x.plate.depth() == y.plate.depth()
                    })
            }
            _ => false,
        }
    }
}

pub(super) struct Vergleich<'a> {
    alt: &'a Abdruck,
    neu: &'a Abdruck,
    rest: bool,
}
impl Vergleich<'_> {
    pub fn geschoss(&self, ix: usize) -> bool {
        let (a, b) = (self.alt, self.neu);
        let platten = match (&a.haus, &b.haus) {
            (Some(x), Some(y)) => {
                let nah = ix.saturating_sub(1)..=ix + 1;
                nah.into_iter().all(|i| x.levels.get(i).map(|l| &l.plate) == y.levels.get(i).map(|l| &l.plate))
            }
            _ => true,
        };
        let kennung = |s: &str| a.kennungen.key(s) == b.kennungen.key(s);
        self.rest
            && platten
            && a.plan(ix) == b.plan(ix)
            && ["storey", "slab", "floor"].iter().all(|r| kennung(&format!("{r}/{ix}")))
            && b.plan(ix).items.iter().all(|i| {
                a.waende.get(&i.id) == b.waende.get(&i.id)
                    && a.fenster.get(&i.id) == b.fenster.get(&i.id)
                    && a.oeffnungen.zu(i.id) == b.oeffnungen.zu(i.id)
                    && kennung(&format!("item/{}", i.id))
            })
    }
    pub fn projekt(&self) -> bool {
        let (a, b) = (self.alt, self.neu);
        let platten = match (&a.haus, &b.haus) {
            (Some(x), Some(y)) => x.levels.iter().zip(&y.levels).all(|(l, m)| l.plate == m.plate),
            _ => true,
        };
        let ohne_plan = |r: &Registry| {
            r.slots().iter().filter(|(k, _)| !k.starts_with("item/")).map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
        };
        self.rest && platten && ohne_plan(&a.kennungen) == ohne_plan(&b.kennungen)
    }
    pub fn alles(&self) -> bool {
        let (a, b) = (self.alt, self.neu);
        self.rest
            && a.doc == b.doc
            && a.haus == b.haus
            && a.kennungen == b.kennungen
            && a.waende == b.waende
            && a.fenster == b.fenster
            && a.oeffnungen == b.oeffnungen
    }
}
