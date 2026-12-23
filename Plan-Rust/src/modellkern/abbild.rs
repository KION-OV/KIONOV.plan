//! Format 2. Die Geschossreihenfolge steht getrennt von den Objektzeilen.
//! Darum führt das Entfernen der ersten Linie zu keiner Neunummerierung.
//! Die ursprünglichen Endpunkte erhalten auch bei schrägen Achsen alle Bits.
use super::geometrie::Frame;
use super::{Book, BuildingModel, Doc, GeometryKernel, Item, Kind, Opening, Result};
use crate::{detail, identitaet};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

pub(super) const MAX_OBJECTS: usize = crate::gebaeude::MAX_ELEMENTS;
pub(super) const MAX_PROJECT: usize = 128 * 1024 * 1024;
pub(super) const MAX_ROW: usize = 4096;
pub(super) const MAX_BODY: usize = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub floor: u32,
    pub local: u32,
    pub class: String,
    pub host: Option<String>,
    pub payload: Vec<u8>,
}
pub(super) struct Image {
    pub project: Vec<u8>,
    pub rows: BTreeMap<String, Row>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    book: Book,
    levels: Vec<Vec<u32>>,
    other: Vec<identitaet::Entry>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    item: Item,
    parameters: Parameters,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Parameters {
    Wall(Frame),
    Opening(Opening),
    Drawing,
}
fn class(k: Kind) -> &'static str {
    match k {
        Kind::Wall => "WALL",
        Kind::Window => "WINDOW",
        Kind::Door => "DOOR",
        Kind::Dim => "DIM",
        Kind::Line => "LINE",
        Kind::Circle => "CIRCLE",
        Kind::Air => "AIRTERMINAL",
        Kind::Light => "LIGHTFIXTURE",
    }
}
fn encode(v: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(v)
        .map_err(|e| format!("Projektparameter konnten nicht geschrieben werden. {e}"))
}
fn decode<'a, T: Deserialize<'a>>(data: &'a [u8]) -> Result<T> {
    serde_json::from_slice(data)
        .map_err(|e| format!("Ungültige Parameter in der Projektdatei. {e}"))
}
fn feed(h: &mut Sha256, b: &[u8]) {
    h.update((b.len() as u64).to_le_bytes());
    h.update(b);
}
impl Row {
    fn build(item: &Item, floor: u32, opening: impl FnOnce() -> Result<Opening>) -> Result<Self> {
        let mut host = None;
        let parameters = match item.kind {
            Kind::Wall => Parameters::Wall(GeometryKernel::frame(item)?),
            Kind::Window | Kind::Door => {
                let p = opening()?;
                host = Some(p.host.token.clone());
                Parameters::Opening(p)
            }
            _ => Parameters::Drawing,
        };
        let payload = encode(&Object {
            item: item.clone(),
            parameters,
        })?;
        if payload.len() > MAX_ROW {
            return Err("Die Objektparameter sind zu groß.".into());
        }
        Ok(Self {
            floor,
            local: item.id,
            class: class(item.kind).into(),
            host,
            payload,
        })
    }
}
/// Die Objektliste, ihre Typen, Zuordnung und Reihenfolge sowie der Projektkopf
/// bleiben unangetastet. Nur auf der aktiven Ebene können Koordinaten abweichen.
/// Bei Änderung der Achse werden sämtliche lokalen Öffnungsmaße neu berechnet.
impl Image {
    pub(super) fn geometry_edit(
        &self,
        before: &Doc,
        doc: &Doc,
        book: &Book,
    ) -> Result<Option<Vec<(String, Row)>>> {
        if before.items.len() != doc.items.len() {
            return Ok(None);
        }
        let mut touched = std::collections::HashSet::new();
        for (old, new) in before.items.iter().zip(&doc.items) {
            if old.id != new.id || old.kind != new.kind || old.host != new.host {
                return Ok(None);
            }
            if old != new {
                touched.insert(new.id);
            }
        }
        if touched.is_empty() {
            return Ok(Some(Vec::new()));
        }
        detail::validate_geometry_edit(doc, book)?;
        let level = book.house.as_ref().map_or(0, |h| h.active) as u32;
        let mut edits = Vec::new();
        let walls: HashMap<_, _> = doc
            .items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .map(|i| (i.id, i))
            .collect();
        let token = |id: u32| book.identity.key(&format!("item/{id}"));
        for item in &doc.items {
            if !touched.contains(&item.id)
                && !(item.kind.is_opening() && touched.contains(&item.host))
            {
                continue;
            }
            let key = token(item.id);
            let previous = self
                .rows
                .get(&key)
                .ok_or("Das Ausgangsobjekt ist nicht mehr vorhanden.")?;
            if previous.floor != level
                || previous.local != item.id
                || previous.class != class(item.kind)
            {
                return Ok(None);
            }
            let next = Row::build(item, level, || {
                let host = walls.get(&item.host).ok_or("Die Bezugswand fehlt.")?;
                let id = super::ObjectRef {
                    project: book.meta.uid.clone(),
                    token: token(item.host),
                };
                GeometryKernel::opening(host, item, id)
            })?;
            if previous == &next {
                continue;
            }
            let parsed: Object = decode(&next.payload)?;
            if parsed.item != *item
                || encode(&parsed)? != next.payload
                || previous.host != next.host
            {
                return Err(
                    "Die Zeilenprüfung für das geänderte Bauteil ist fehlgeschlagen.".into(),
                );
            }
            edits.push((key, next));
        }
        let current: usize = self.rows.values().map(|r| r.payload.len()).sum();
        let total = edits
            .iter()
            .fold(current + self.project.len(), |size, (k, v)| {
                size - self.rows[k].payload.len() + v.payload.len()
            });
        if total > MAX_BODY {
            return Err("Die Projektdaten überschreiten das Formatlimit.".into());
        }
        Ok(Some(edits))
    }
    pub fn from_model(m: &BuildingModel) -> Result<Self> {
        let mut book = m.book.clone();
        if let Some(h) = &mut book.house {
            for f in &mut h.levels {
                f.plan = Default::default();
            }
        }
        let other = book.identity.entries(&Doc::default(), &book);
        let mut rows = BTreeMap::new();
        let mut levels = vec![];
        let mut size = 0usize;
        for n in 0..m.floors() {
            let d = m.level(n);
            let mut ids = Vec::with_capacity(d.items.len());
            for item in &d.items {
                let key = m.token(item.id);
                let row = Row::build(item, n as u32, || m.opening(&m.reference(item.id)?))?;
                size += row.payload.len();
                if size > MAX_BODY {
                    return Err("Die Objektparameter sind zu groß.".into());
                }
                rows.insert(key, row);
                ids.push(item.id);
            }
            levels.push(ids);
        }
        // Auch Fachmodule mit HashMap liefern unabhängig von der Einfügereihenfolge
        // denselben Prüfwert. Das Format des JSON-Austauschs bleibt unberührt.
        let mut canonical: serde_json::Value = decode(&encode(&Header {
            book,
            levels,
            other,
        })?)?;
        canonical.sort_all_objects();
        let project = encode(&canonical)?;
        if project.len() > MAX_PROJECT || size + project.len() > MAX_BODY {
            return Err("Die Projektdaten überschreiten das Formatlimit.".into());
        }
        Ok(Self { project, rows })
    }
    pub fn content(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"KIONOV.plan/2/content\0");
        feed(&mut h, &self.project);
        h.update((self.rows.len() as u64).to_le_bytes());
        for (key, row) in &self.rows {
            feed(&mut h, key.as_bytes());
            h.update(row.floor.to_le_bytes());
            h.update(row.local.to_le_bytes());
            feed(&mut h, row.class.as_bytes());
            feed(&mut h, row.host.as_deref().unwrap_or("").as_bytes());
            feed(&mut h, &row.payload);
        }
        format!("{:x}", h.finalize())
    }
    pub fn verify(&self, m: &BuildingModel) -> Result<()> {
        let (doc, book) = self.restore()?;
        if doc != m.doc || book != m.book {
            return Err("Die Rückprüfung hat eine Abweichung im Modell gefunden. Der vorherige Stand bleibt erhalten.".into());
        }
        Ok(())
    }
    pub fn restore(&self) -> Result<(Doc, Book)> {
        self.restore_interruptible(&std::sync::atomic::AtomicBool::new(false))
    }
    pub(super) fn restore_interruptible(
        &self,
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<(Doc, Book)> {
        let Header {
            mut book,
            levels,
            mut other,
        } = decode(&self.project)?;
        let n = book.house.as_ref().map_or(1, |h| h.levels.len());
        if n == 0
            || n > crate::gebaeude::MAX_LEVELS
            || levels.len() != n
            || levels.iter().any(|ids| ids.len() > 20_000)
            || levels.iter().map(Vec::len).sum::<usize>() != self.rows.len()
            || book.house.as_ref().is_some_and(|h| {
                h.active >= n || h.levels.iter().any(|level| !level.plan.items.is_empty())
            })
        {
            return Err("Die Geschossstruktur der Projektdatei ist beschädigt.".into());
        }
        let mut objects = HashMap::with_capacity(self.rows.len());
        let mut basis = HashMap::new();
        let mut params = Vec::new();
        for (token, row) in &self.rows {
            if objects.len() % 1024 == 0 && stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let Object { item, parameters } = decode(&row.payload)?;
            if item.id != row.local || row.class != class(item.kind) || row.floor as usize >= n {
                return Err("Objektkennung, Typ oder Geschoss ist widersprüchlich.".into());
            }
            match (&parameters, item.kind) {
                (Parameters::Wall(frame), Kind::Wall) if row.host.is_none() => {
                    let f = GeometryKernel::frame(&item)?;
                    if f.origin != frame.origin
                        || f.tangent.dist(frame.tangent) > 1e-12
                        || f.normal.dist(frame.normal) > 1e-12
                        || (f.length - frame.length).abs() > 1e-8
                    {
                        return Err("Die gespeicherte Wandachse ist widersprüchlich.".into());
                    }
                    basis.insert(item.id, (token, f));
                }
                (Parameters::Opening(p), Kind::Door | Kind::Window)
                    if Some(&p.host.token) == row.host.as_ref()
                        && p.host.project == book.meta.uid =>
                {
                    params.push((item.id, p.clone()));
                }
                (
                    Parameters::Drawing,
                    Kind::Line | Kind::Circle | Kind::Dim | Kind::Light | Kind::Air,
                ) if row.host.is_none() => {}
                _ => return Err("Die Bauteilparameter passen nicht zum Objekttyp.".into()),
            };
            other.push(identitaet::Entry::for_item(item.id, &row.class, token));
            if objects
                .insert(item.id, (row.floor as usize, item))
                .is_some()
            {
                return Err("Doppelte Kennung in den Objektzeilen.".into());
            }
        }
        for (id, p) in params {
            let item = &objects[&id].1;
            let (token, f) = basis
                .get(&item.host)
                .ok_or("Die Bezugswand einer Öffnung fehlt.")?;
            let a = f.to_local(item.a).x;
            let b = f.to_local(item.b).x;
            if **token != p.host.token
                || (p.center - (a + b) * 0.5).abs() > 1e-8
                || (p.width - (a - b).abs()).abs() > 1e-8
                || p.reversed != (a > b)
                || p.back_swing != item.back_swing
                || p.height != item.height
                || p.sill != item.sill
            {
                return Err(format!(
                    "Die lokalen Maße der Öffnung {id} stimmen nicht mit der Wand überein."
                ));
            }
        }
        let mut doc = Doc::default();
        for (ix, ids) in levels.into_iter().enumerate() {
            let target: &mut Doc = match book.house.as_mut() {
                Some(h) if ix != h.active => &mut h.levels[ix].plan,
                _ => &mut doc,
            };
            target.items.reserve(ids.len());
            for id in ids {
                let (floor, i) = objects
                    .remove(&id)
                    .ok_or("Die Zeichenreihenfolge verweist auf ein fehlendes Objekt.")?;
                if floor != ix {
                    return Err("Ein Objekt steht im falschen Geschoss.".into());
                }
                target.items.push(i);
            }
        }
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Öffnen abgebrochen.".into());
        }
        detail::from_registered(doc, book, other)
    }
}
