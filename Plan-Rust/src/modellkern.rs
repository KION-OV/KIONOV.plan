//! KER-03. Die CAD-IDs gehören dem jeweiligen Plan. Externe Modellbezüge
//! bestehen aus Projektkennung und unveränderlichem Token aus dem IFC-Register.
//! Ein schreibender Zugriff geschieht über eine geprüfte Transaktion.
use crate::{
    detail::Book,
    kern::{self, Doc, Item, Kind, Pt},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

mod abbild;
pub(crate) mod fachansicht;
pub(crate) mod fachstand; // KOD-02
mod geometrie;
mod speicher;
mod transaktion;
mod versuch;
pub use geometrie::{GeometryKernel, Opening, PlateProfile, Wall};
pub(crate) use speicher::{initial_floors, load_active, load_open, save_active, Loaded, Session};
pub use speicher::{load, migrate, save};
pub use transaktion::ModelTransaction;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, String>;
#[cfg(test)]
pub(crate) fn aus_tragwerksabbild(a: &tragwerkskern::Abbild) -> Result<(Doc, Book)> {
    let zeile = |z: &tragwerkskern::Zeile| abbild::Row {
        floor: z.floor,
        local: z.local,
        class: z.class.clone(),
        host: z.host.clone(),
        payload: z.payload.clone(),
    };
    abbild::Image {
        project: a.project.clone(),
        rows: a.rows.iter().map(|(k, z)| (k.clone(), zeile(z))).collect(),
    }
    .restore()
}
/// STR-10 · Der offene Stand als Abbild für den Tragwerkskern. Es entsteht
/// keine Datei, und das Projekt bleibt unverändert.
pub(crate) fn tragwerksabbild(doc: &Doc, book: &Book) -> Result<tragwerkskern::Abbild> {
    let m = BuildingModel::index(doc.clone(), ohne_tragwerksstand(book))?; // STR-13
    let bild = abbild::Image::from_model(&m)?;
    let digest = bild.content();
    let rows = bild.rows.into_iter().map(|(token, r)| {
        let zeile = tragwerkskern::Zeile {
            floor: r.floor,
            local: r.local,
            class: r.class,
            host: r.host,
            payload: r.payload,
        };
        (token, zeile)
    });
    Ok(tragwerkskern::Abbild {
        project: bild.project,
        rows: rows.collect(),
        nummer: 0,
        digest,
    })
}
/// STR-13 · Der Tragwerksstand gehört nicht zum Modell, das er beschreibt.
/// Sonst änderte jedes Sichern den Prüfwert, an den er gebunden ist.
fn ohne_tragwerksstand(book: &Book) -> Book {
    let mut b = book.clone();
    b.tragwerksstand = Default::default();
    b
}
/// STR-13 · Der offene Stand für die Bibliothek `tragwerk`.
pub(crate) fn tragwerksmodell(doc: &Doc, book: &Book) -> Result<::tragwerk::Abbild> {
    let m = BuildingModel::index(doc.clone(), ohne_tragwerksstand(book))?;
    let bild = abbild::Image::from_model(&m)?;
    let digest = bild.content();
    let rows = bild.rows.into_iter().map(|(token, r)| {
        let zeile = ::tragwerk::Zeile {
            floor: r.floor,
            local: r.local,
            class: r.class,
            host: r.host,
            payload: r.payload,
        };
        (token, zeile)
    });
    Ok(::tragwerk::Abbild {
        project: bild.project,
        rows: rows.collect(),
        nummer: 0,
        digest,
    })
}
pub fn storage_probe(big: bool) -> Result<()> {
    versuch::storage(big)
}
pub fn probe() -> Result<()> {
    versuch::run()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub number: u64,
    pub digest: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub revision: Revision,
    pub objects: usize,
    pub written: usize,
    pub removed: usize,
}
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectRef {
    pub project: String,
    pub token: String,
}
#[derive(Clone, Copy, Debug)]
struct Address {
    floor: usize,
    offset: usize,
}

/// Ein einziger Geometriebestand mit direktem Zugriff über Projektbezüge.
/// Die Projektion auf die bisherigen Doc-/Book-Ansichten erhält Reihenfolge,
/// aktive Ebene, Typen, Maßbindungen, Prüfpunkte und lokale Zusatzinformationen.
pub struct BuildingModel {
    doc: Doc,
    book: Book,
    index: HashMap<String, Address>,
    children: HashMap<u32, Vec<Address>>,
    revision: Revision,
}
impl BuildingModel {
    pub fn new(doc: &Doc, book: &Book) -> Result<Self> {
        let mut m = Self::index(doc.clone(), book.clone())?;
        let image = abbild::Image::from_model(&m)?;
        image.verify(&m)?;
        m.revision.digest = image.content();
        Ok(m)
    }
    fn index(doc: Doc, book: Book) -> Result<Self> {
        book.meta.validate()?;
        book.structure.validate()?;
        book.survey.validate()?;
        book.media.validate()?;
        book.survey.validate_media(&book.media)?;
        book.scans.validate(&book.media)?;
        book.stock.validate(&book.media)?;
        book.images.validate(&book.media)?;
        book.cameras.validate()?;
        if let Some(g) = &book.coordinates {
            g.validate()?;
        }
        if let Some(h) = &book.house {
            h.check(&doc)?;
        } else {
            kern::validate(&doc)?;
        }
        book.volumes.footings.validate(&book)?;
        book.volumes.footings.verify(&doc, &book)?;
        let mut model = Self {
            doc,
            book,
            index: HashMap::new(),
            children: HashMap::new(),
            revision: Revision {
                number: 0,
                digest: String::new(),
            },
        };
        let mut index = HashMap::new();
        let mut children: HashMap<u32, Vec<Address>> = HashMap::new();
        for floor in 0..model.floors() {
            for (offset, item) in model.level(floor).items.iter().enumerate() {
                let address = Address { floor, offset };
                if index.insert(model.token(item.id), address).is_some() {
                    return Err("Eine Objektkennung ist im Gebäude doppelt belegt.".into());
                }
                if item.kind.is_opening() {
                    children.entry(item.host).or_default().push(address);
                }
            }
        }
        model.index = index;
        model.children = children;
        Ok(model)
    }
    fn floors(&self) -> usize {
        self.book.house.as_ref().map_or(1, |h| h.levels.len())
    }
    fn level(&self, n: usize) -> &Doc {
        self.book
            .house
            .as_ref()
            .map_or(&self.doc, |h| h.doc(&self.doc, n))
    }
    fn at(&self, p: Address) -> &Item {
        &self.level(p.floor).items[p.offset]
    }
    fn token(&self, id: u32) -> String {
        self.book.identity.key(&format!("item/{id}"))
    }
    fn locate(&self, key: &ObjectRef) -> Result<Address> {
        if self.book.meta.uid != key.project {
            return Err("Der Objektbezug stammt aus einem anderen Projekt.".into());
        }
        self.index.get(&key.token).copied().ok_or_else(|| {
            "Das Bauteil wurde entfernt oder ersetzt. Bitte erneut auswählen.".into()
        })
    }
    pub fn reference(&self, id: u32) -> Result<ObjectRef> {
        let r = ObjectRef {
            project: self.book.meta.uid.clone(),
            token: self.token(id),
        };
        self.locate(&r)?;
        Ok(r)
    }
    pub fn item(&self, key: &ObjectRef) -> Result<&Item> {
        Ok(self.at(self.locate(key)?))
    }
    pub fn opening(&self, key: &ObjectRef) -> Result<Opening> {
        let cut = self.item(key)?;
        if !cut.kind.is_opening() {
            return Err("Bitte eine Öffnung wählen.".into());
        }
        let host = self.reference(cut.host)?;
        GeometryKernel::opening(self.item(&host)?, cut, host)
    }
    pub fn wall(&self, key: &ObjectRef) -> Result<Wall> {
        let p = self.locate(key)?;
        let item = self.at(p);
        let z = self.book.house.as_ref().map_or(0., |h| h.z(p.floor));
        let mut cuts = Vec::new();
        if let Some(members) = self.children.get(&item.id) {
            for &a in members {
                cuts.push(GeometryKernel::opening(item, self.at(a), key.clone())?);
            }
        }
        GeometryKernel::wall(item, z, cuts)
    }
    pub fn plate(&self, floor: usize) -> Result<PlateProfile> {
        let h = self
            .book
            .house
            .as_ref()
            .ok_or("Im Modell fehlen Geschossplatten.")?;
        let f = h.levels.get(floor).ok_or("Dieses Geschoss fehlt.")?;
        let holes = h
            .stairs
            .iter()
            .filter(|s| s.lower + 1 == floor)
            .map(|s| s.hole())
            .collect();
        GeometryKernel::plate(&f.plate, h.z(floor) - f.plate.depth(), holes)
    }
    pub fn revision(&self) -> &Revision {
        &self.revision
    }
    pub fn into_parts(self) -> (Doc, Book) {
        (self.doc, self.book)
    }
}
