//! Mehrere Änderungen werden gegen denselben Ausgangsstand gesammelt.
//! Erst das vollständige Gebäude entscheidet über Kollisionen und Bindungen.
use super::{
    Address, BuildingModel, GeometryKernel, Item, Kind, ObjectRef, Opening, Pt, Result, Revision,
};
use std::collections::{BTreeMap, HashMap};

enum Change {
    Shift(f64),
    Opening(Opening),
    Wall {
        a: Pt,
        b: Pt,
        thickness: f64,
        height: f64,
    },
}
pub struct ModelTransaction {
    base: Revision,
    edits: BTreeMap<ObjectRef, Change>,
    failed: Option<String>,
}
impl ModelTransaction {
    fn reject(&mut self, reason: &str) -> Result<()> {
        self.failed = Some(reason.into());
        Err(reason.into())
    }
    fn insert(&mut self, key: &ObjectRef, what: Change) -> Result<()> {
        if let Some(reason) = &self.failed {
            return Err(reason.clone());
        }
        if self.edits.contains_key(key) {
            return self.reject("Das Bauteil ist in diesem Vorgang bereits geändert.");
        }
        self.edits.insert(key.clone(), what);
        Ok(())
    }
    /// Positiv von Wandanfang in Richtung Wandende, auch bei schrägen Achsen.
    pub fn shift(&mut self, key: &ObjectRef, meters: f64) -> Result<()> {
        if !meters.is_finite() || meters.abs() < 1e-8 {
            return self.reject("Gib einen gültigen Versatz in Metern an.");
        }
        self.insert(key, Change::Shift(meters))
    }
    pub fn opening(&mut self, key: &ObjectRef, parameters: Opening) -> Result<()> {
        self.insert(key, Change::Opening(parameters))
    }
    pub fn wall(
        &mut self,
        key: &ObjectRef,
        a: Pt,
        b: Pt,
        thickness: f64,
        height: f64,
    ) -> Result<()> {
        self.insert(
            key,
            Change::Wall {
                a,
                b,
                thickness,
                height,
            },
        )
    }
}
impl BuildingModel {
    pub fn begin(&self) -> ModelTransaction {
        ModelTransaction {
            base: self.revision.clone(),
            edits: BTreeMap::new(),
            failed: None,
        }
    }
    pub fn commit(&mut self, tx: ModelTransaction) -> Result<Revision> {
        if let Some(reason) = tx.failed {
            return Err(reason);
        }
        if self.revision != tx.base {
            return Err("Revisionskonflikt. Der Plan wurde inzwischen geändert. Bitte den Vorschlag erneut prüfen.".into());
        }
        if tx.edits.is_empty() {
            return Err("Es sind keine Änderungen vorgemerkt.".into());
        }
        let mut walls = HashMap::<u32, (Address, Item)>::new();
        let mut cuts = HashMap::<u32, (Address, Opening)>::new();
        for (key, change) in tx.edits {
            let at = self.locate(&key)?;
            let item = self.at(at);
            match change {
                Change::Wall {
                    a,
                    b,
                    thickness,
                    height,
                } => {
                    if item.kind != Kind::Wall {
                        return Err("Die neue Achse braucht einen Wandbezug.".into());
                    }
                    let w = Item {
                        a,
                        b,
                        thick: thickness,
                        height,
                        ..item.clone()
                    };
                    GeometryKernel::frame(&w)?;
                    walls.insert(item.id, (at, w));
                }
                Change::Opening(next) => {
                    if self.opening(&key)?.host != next.host {
                        return Err("Der Wandbezug der Öffnung wurde ausgetauscht.".into());
                    }
                    cuts.insert(item.id, (at, next));
                }
                Change::Shift(delta) => {
                    let mut p = self.opening(&key)?;
                    p.center += delta;
                    cuts.insert(item.id, (at, p));
                }
            }
        }
        // Eine geänderte Wand nimmt alle lokalen Stationen mit, selbst wenn
        // eine ihrer Öffnungen im gleichen Vorgang separat verändert wird.
        for id in walls.keys() {
            if let Some(children) = self.children.get(id) {
                for &a in children {
                    let i = self.at(a);
                    if !cuts.contains_key(&i.id) {
                        cuts.insert(i.id, (a, self.opening(&self.reference(i.id)?)?));
                    }
                }
            }
        }
        let mut changes = Vec::with_capacity(walls.len() + cuts.len());
        for (at, p) in cuts.into_values() {
            let mut item = self.at(at).clone();
            let wall = match walls.get(&item.host) {
                Some((_, wall)) => wall,
                None => self.item(&p.host)?,
            };
            p.write(wall, &mut item)?;
            changes.push((at, item));
        }
        changes.extend(walls.into_values());
        changes.sort_by_key(|(_, i)| i.id);
        let mut doc = self.doc.clone();
        let mut book = self.book.clone();
        for (p, i) in &changes {
            let d: &mut crate::kern::Doc = match book.house.as_mut() {
                Some(h) if p.floor != h.active => &mut h.levels[p.floor].plan,
                _ => &mut doc,
            };
            d.items[p.offset] = i.clone();
        }
        crate::bindungen::follow(&self.doc, &self.book, &mut doc, &mut book)?;
        crate::identitaet::reconcile(&self.doc, &self.book, &doc, &mut book);
        book.references.bind_ids(&book.identity);
        let mut network = std::mem::take(&mut book.network);
        network.update(&doc, &book)?;
        book.network = network;
        crate::raumdaten::reconcile(&self.doc, &self.book, &doc, &mut book);
        book.sync(&doc);
        crate::analyse::nachfuehren(&doc, &mut book); // RECH-01
        let mut next = Self::new(&doc, &book)?;
        for (a, want) in changes {
            let got = next.at(a);
            if got.id != want.id
                || got.a.dist(want.a) > 1e-8
                || got.b.dist(want.b) > 1e-8
                || got.height != want.height
                || got.thick != want.thick
                || got.sill != want.sill
            {
                return Err(format!(
                    "Eine Maßbindung widerspricht dem neuen Wert an Objekt {}.",
                    want.id
                ));
            }
        }
        if next.revision.digest == self.revision.digest {
            return Err("Die Parameter sind unverändert.".into());
        }
        next.revision.number = self
            .revision
            .number
            .checked_add(1)
            .ok_or("Keine weitere Modellrevision möglich.")?;
        *self = next;
        Ok(self.revision.clone())
    }
}
