//! SURVEY liefert den Anfang der gemessenen Wandfläche. Die CAD-Achse
//! liegt eine halbe Wandstärke in der positiven lokalen Y-Richtung.
use super::{Book, Plan};
use crate::kern::{self, Doc, Item, Kind, Pt};
use crate::modellkern::{BuildingModel, ObjectRef};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

type Res<T> = Result<T, String>;

#[derive(Deserialize)]
struct Wall {
    id: String,
    kind: String,
    level: String,
    #[serde(rename = "levelReference")]
    level_ref: Option<LevelRef>,
    target: String,
    geom: [f64; 7],
    checked: bool,
    accepted: bool,
    witness: String,
    holes: Vec<Hole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LevelRef {
    storey: Option<String>,
    slab: Option<String>,
    covering: Option<String>,
    finished_floor_m: Option<f64>,
    clear_m: Option<f64>,
}

impl LevelRef {
    fn check(&self, b: &Book, base: f64) -> Res<()> {
        let ix = b.index();
        let floor = b.house.as_ref().map(|h| &h.levels[ix]);
        let key = |kind: &str| b.identity.key(&format!("{kind}/{ix}"));
        if self.storey.as_ref().is_some_and(|id| *id != key("storey"))
            || self
                .slab
                .as_ref()
                .is_some_and(|id| floor.is_none() || *id != key("slab"))
            || self.covering.as_ref().is_some_and(|id| {
                !floor.is_some_and(|f| f.plate.finish > 0.) || *id != key("floor")
            })
            || self
                .finished_floor_m
                .is_some_and(|z| (z - base).abs() > 0.001)
            || self
                .clear_m
                .is_some_and(|v| !floor.is_some_and(|f| (f.clear - v).abs() <= 0.001))
        {
            return Err("Geschossbezug aus SURVEY passt nicht zum PLAN-Stand. Zuordnung, Platte und Höhen prüfen.".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Hole {
    #[serde(default)]
    target: String,
    id: String,
    host: String,
    kind: String,
    confirmed: bool,
    rect: [f64; 4],
}

fn select(book: &mut Book, doc: &mut Doc, name: &str) -> Res<f64> {
    if let Some(h) = book.house.as_mut() {
        let mut matches = (0..h.levels.len()).filter(|&i| h.name(i) == name);
        let ix = matches.next().ok_or("Das Zielgeschoss fehlt in PLAN.")?;
        if matches.next().is_some() {
            return Err("Geschossbezeichnung ist mehrdeutig.".into());
        }
        h.switch(doc, ix);
        Ok(h.z(ix))
    } else if name == "EG" {
        Ok(0.)
    } else {
        Err("Zielgeschoss zuerst in PLAN anlegen.".into())
    }
}

fn next_id(d: &Doc, b: &Book) -> u32 {
    let mut last = d.items.iter().map(|x| x.id).max().unwrap_or(0);
    if let Some(h) = &b.house {
        for floor in &h.levels {
            for i in &floor.plan.items {
                last = last.max(i.id)
            }
        }
    }
    last
}

// Nur explizit gemessene Objekte haben eine SURVEY-Kennung. Mitgeführte
// Nachbaröffnungen braucht PLAN ausschließlich für die interne Rücknahme.
type Changes = Vec<(String, Option<Item>, Item, Option<String>)>;
pub(super) mod beleg;

#[derive(serde::Serialize, Deserialize)]
#[serde(untagged)]
enum Receipt {
    // Bereits abgelegte Belege von BAU-01 bleiben lesbar.
    New(String, String, Item),
    Updated {
        level: String,
        token: String,
        before: Item,
        after: Item,
    },
}

fn kind(h: &Hole) -> Res<Kind> {
    match h.kind.as_str() {
        "Fenster" => Ok(Kind::Window),
        "Tür" if h.rect[1] == 0. => Ok(Kind::Door),
        _ => Err("Öffnung als Fenster oder bodenbündige Tür bestimmen.".into()),
    }
}

fn insert(d: &mut Doc, b: &mut Book, payload: &Value, focus: &[Value]) -> Res<Changes> {
    if payload["unit"] != "m"
        || payload["frame"] != "PLAN XYZ Z-up"
        || payload["fixtureOnly"] != false
        || payload["project"] != b.meta.uid
    {
        return Err("Projekt- oder Maßbezug des Scanauftrags fehlt.".into());
    }
    let candidates = payload["items"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 10_000)
        .ok_or("Zwischen 1 und 10 000 bestätigte Bauteile wählen.")?;
    // Nur ursprüngliche Objekte dürfen Ziele des Imports sein.
    let original = BuildingModel::new(d, b)?;
    let project = b.meta.uid.clone();
    let reference = |token: &str| ObjectRef {
        project: project.clone(),
        token: token.to_owned(),
    };
    let mut last = next_id(d, b);
    let mut fresh = || -> Res<u32> {
        last = last.checked_add(1).ok_or("Keine freie Objektnummer.")?;
        Ok(last)
    };
    let mut seen = BTreeSet::new();
    let mut targets = BTreeSet::new();
    let mut changes = Vec::new();
    for candidate in candidates {
        let w: Wall = serde_json::from_value(candidate.clone())
            .map_err(|_| "Wandmaße, Dicke und Öffnungen in SURVEY vervollständigen.")?;
        if w.kind != "Wand"
            || !w.checked
            || !w.accepted
            || w.witness.trim().is_empty()
            || w.id.trim().is_empty()
            || !seen.insert(w.id.clone())
        {
            return Err(
                "Nur geprüfte Wände mit eindeutiger Kennung auswählen. Decken getrennt prüfen."
                    .into(),
            );
        }
        let [x, y, z, angle, width, height, t] = w.geom;
        let base = select(b, d, &w.level)?;
        if let Some(level) = &w.level_ref {
            level.check(b, base)?;
        }
        let storey = w.level_ref.as_ref().and_then(|r| r.storey.as_deref());
        if !focus.is_empty()
            && !focus
                .iter()
                .filter_map(Value::as_str)
                .any(|id| (!w.target.is_empty() && id == w.target) || Some(id) == storey)
        {
            return Err(
                "Die Wand liegt außerhalb des Auftrags. Wand oder Geschoss in SURVEY zuordnen."
                    .into(),
            );
        }
        if (z - base).abs() > 0.001 || width <= 0. || height <= 0. || t <= 0. {
            return Err(format!(
                "Höhenbezug oder Maße von {} passen nicht zum Geschoss.",
                w.id
            ));
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        let a = Pt::new(x - sin * t / 2., y + cos * t / 2.);
        let axis = Pt::new(cos, sin);
        let end = a + axis * width;
        let old = if w.target.is_empty() {
            None
        } else {
            let original_wall = original.item(&reference(&w.target))?;
            if !targets.insert(w.target.clone())
                || original_wall.kind != Kind::Wall
                || !d.items.iter().any(|i| i == original_wall)
            {
                return Err("Wandziel doppelt oder im gewählten Geschoss nicht verfügbar.".into());
            }
            let v = original_wall.b - original_wall.a;
            if v.x * cos + v.y * sin <= 0. && d.items.iter().any(|i| i.host == original_wall.id) {
                return Err(
                    "Die Achsrichtung der Bestandswand mit Öffnungen in SURVEY abgleichen.".into(),
                );
            }
            Some(original_wall.clone())
        };
        let id = match &old {
            Some(i) => i.id,
            None => fresh()?,
        };
        if d.items.iter().any(|i| {
            i.id != id
                && i.kind == Kind::Wall
                && ((i.a.dist(a) < 0.001 && i.b.dist(end) < 0.001)
                    || (i.b.dist(a) < 0.001 && i.a.dist(end) < 0.001))
        }) {
            return Err(format!("Wand {} ist bereits vorhanden.", w.id));
        }
        let wall = Item {
            id,
            kind: Kind::Wall,
            a,
            b: end,
            height,
            thick: t,
            ..old.clone().unwrap_or_default()
        };
        if let Some(slot) = d.items.iter_mut().find(|i| i.id == id) {
            *slot = wall.clone()
        } else {
            d.items.push(wall.clone())
        }
        let mut assigned = std::collections::BTreeMap::new();
        for h in &w.holes {
            let [left, sill, span, rise] = h.rect;
            if !h.confirmed
                || h.host != w.id
                || h.id.trim().is_empty()
                || !seen.insert(h.id.clone())
                || left < 0.
                || span <= 0.
                || left + span > width + 1e-8
                || sill < 0.
                || rise <= 0.
                || sill + rise > height + 1e-8
            {
                return Err("Öffnungsbezug oder Abmessungen prüfen.".into());
            }
            if !h.target.is_empty() {
                let current = original.item(&reference(&h.target))?;
                if !targets.insert(h.target.clone())
                    || current.host != id
                    || current.kind != kind(h)?
                {
                    return Err("Öffnungsziel doppelt, falscher Typ oder falsche Wand.".into());
                }
                assigned.insert(current.id, h);
            }
        }
        // Unvermessene Öffnungen behalten Station, Anschlag und Öffnungsrichtung.
        // Der Beleg enthält auch sie, damit spätere Änderungen die Rücknahme sperren.
        changes.push((w.level.clone(), old, wall.clone(), Some(w.id.clone())));
        for cut in d
            .items
            .iter_mut()
            .filter(|i| i.host == id && i.kind.is_opening())
        {
            let before = cut.clone();
            let mut params = original.opening(&original.reference(cut.id)?)?;
            let messung = assigned.remove(&cut.id);
            if let Some(h) = messung {
                let [left, sill, span, rise] = h.rect;
                params.center = left + span / 2.;
                params.sill = sill;
                params.width = span;
                params.height = rise;
            }
            params.write(&wall, cut)?;
            changes.push((
                w.level.clone(),
                Some(before),
                cut.clone(),
                messung.map(|h| h.id.clone()),
            ));
        }
        if !assigned.is_empty() {
            return Err("Eine zugeordnete Öffnung fehlt im Zielgeschoss.".into());
        }
        for h in w.holes.iter().filter(|h| h.target.is_empty()) {
            let [left, sill, span, rise] = h.rect;
            let mut cut = kern::opening(d, id, a + axis * (left + span / 2.), kind(h)?, span)?;
            cut.id = fresh()?;
            cut.height = rise;
            cut.sill = sill;
            d.items.push(cut.clone());
            changes.push((w.level.clone(), None, cut, Some(h.id.clone())));
        }
    }
    if changes
        .iter()
        .all(|(_, old, new, _)| old.as_ref() == Some(new))
    {
        return Err("Alle Messwerte stimmen mit den bestehenden Bauteilen überein.".into());
    }
    Ok(changes)
}

// Bemaßungen dürfen durch einen Scan keine unbeteiligte Wand verschieben.
fn check_changes(p: &Plan, d: &mut Doc, b: &mut Book) -> Res<()> {
    kern::validate(d)?;
    let original = d.clone();
    let levels = b.house.clone();
    crate::bindungen::follow(&p.doc, &p.book, d, b)?;
    if original != *d || levels != b.house {
        return Err("Die Maßbindungen würden weitere Geometrie ändern. Bitte vor der Übernahme in PLAN klären.".into());
    }
    crate::identitaet::reconcile(&p.doc, &p.book, d, b);
    b.sync(d);
    Ok(())
}

/// Der vorbereitete Modellschritt wird erst nach dem erfolgreichen
/// Journalabschluss in die Zeichnung eingesetzt.
pub(super) struct Import {
    pub doc: Doc,
    pub book: Book,
    pub receipt: String,
    pub links: String,
}

pub(super) fn prepare(p: &Plan, value: &Value) -> Res<Import> {
    let mut d = p.doc.clone();
    let mut b = p.book.clone();
    let active = b.house.as_ref().map(|h| h.active);
    let focus = value["request"]["focus"]
        .as_array()
        .ok_or("Auftragsfokus fehlt.")?;
    let changes = insert(&mut d, &mut b, &value["result"]["payload"], focus)?;
    if let (Some(h), Some(ix)) = (b.house.as_mut(), active) {
        h.switch(&mut d, ix)
    }
    check_changes(p, &mut d, &mut b)?;
    let b = p.prepare_followed(&d, b)?;
    let model = BuildingModel::new(&d, &b)?;
    let mut receipt = Vec::new();
    let mut links = Vec::new();
    for (level, old, item, source) in changes {
        let key = model.reference(item.id)?;
        if model.item(&key)? != &item {
            return Err("Die Geometrie hat sich beim Zuordnen geändert.".into());
        }
        if let Some(id) = source {
            links.push((id, key.token.clone()));
        }
        receipt.push(match old {
            Some(before) => Receipt::Updated {
                level,
                token: key.token,
                before,
                after: item,
            },
            None => Receipt::New(level, key.token, item),
        });
    }
    let encoded = serde_json::to_string(&receipt).map_err(|e| e.to_string())?;
    let links = beleg::zuordnen(&d, &b, value, &encoded, links)?;
    Ok(Import {
        doc: d,
        book: b,
        receipt: encoded,
        links,
    })
}

pub(super) fn restore(p: &Plan, text: &str) -> Res<(Doc, Book)> {
    let items: Vec<Receipt> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut d = p.doc.clone();
    let mut b = p.book.clone();
    let active = b.house.as_ref().map(|h| h.active);
    let model = BuildingModel::new(&d, &b)?;
    let mut restored = BTreeSet::new();
    for entry in items.into_iter().rev() {
        let (level, token, item, prior) = match entry {
            Receipt::New(l, t, i) => (l, t, i, None),
            Receipt::Updated {
                level,
                token,
                before,
                after,
            } => (level, token, after, Some(before)),
        };
        select(&mut b, &mut d, &level)?;
        if model.reference(item.id)?.token != token
            || d.items
                .iter()
                .any(|i| i.host == item.id && !restored.contains(&i.id))
        {
            return Err("Geänderter Bezug oder zusätzliche Öffnung. Rücknahme angehalten.".into());
        }
        let at = d
            .items
            .iter()
            .position(|i| *i == item)
            .ok_or("Ein importiertes Bauteil wurde verändert. Änderungen zuerst prüfen.")?;
        if let Some(old) = prior {
            if old.id != item.id || old.host != item.host || old.kind != item.kind {
                return Err("Ungültiger Importbeleg.".into());
            }
            restored.insert(old.id);
            d.items[at] = old;
        } else {
            d.items.remove(at);
        }
    }
    if let (Some(h), Some(ix)) = (b.house.as_mut(), active) {
        h.switch(&mut d, ix)
    }
    check_changes(p, &mut d, &mut b)?;
    BuildingModel::new(&d, &b)?;
    let b = p.prepare_followed(&d, b)?;
    Ok((d, b))
}

#[cfg(test)]
fn apply(p: &mut Plan, value: &Value) -> Res<String> {
    let import = prepare(p, value)?;
    p.install_ready(import.doc, import.book, false);
    Ok(import.receipt)
}

#[cfg(test)]
fn undo(p: &mut Plan, text: &str) -> Res<()> {
    let (d, b) = restore(p, text)?;
    p.install_ready(d, b, false);
    Ok(())
}

#[test]
fn geschossbezug_muss_zum_auftrag_und_zu_den_hoehen_passen() {
    let (mut d, mut b) = crate::wohnhaus::project().unwrap();
    let base = select(&mut b, &mut d, "EG").unwrap();
    let ix = b.index();
    let h = b.house.as_ref().unwrap();
    let r: LevelRef = serde_json::from_value(serde_json::json!({
        "storey":b.identity.key(&format!("storey/{ix}")),
        "slab":b.identity.key(&format!("slab/{ix}")),
        "covering":b.identity.key(&format!("floor/{ix}")),
        "finishedFloorM":base,
        "clearM":h.levels[ix].clear
    }))
    .unwrap();
    r.check(&b, base).unwrap();
    let mut bad = r;
    bad.finished_floor_m = Some(base + 0.002);
    assert!(bad.check(&b, base).is_err());
    bad.finished_floor_m = Some(base);
    bad.slab = Some("falsche-platte".into());
    assert!(bad.check(&b, base).is_err());
}

#[test]
fn nachaufnahme_erhaelt_oeffnungen_und_nacharbeit() {
    let mut p = Plan::new(&eframe::egui::Context::default());
    let mut doc = Doc {
        items: vec![Item {
            id: 1,
            kind: Kind::Wall,
            a: Pt::new(0., 0.),
            b: Pt::new(8., 0.),
            height: 3.,
            thick: 0.2,
            ..Default::default()
        }],
    };
    for (id, x) in [(2, 2.), (3, 6.)] {
        let mut win = kern::opening(&doc, 1, Pt::new(x, 0.), Kind::Window, 1.).unwrap();
        win.id = id;
        doc.items.push(win);
    }
    p.replace(doc.clone(), "Nachaufnahme");
    let model = BuildingModel::new(&p.doc, &p.book).unwrap();
    let wall = model.reference(1).unwrap().token;
    let win = model.reference(2).unwrap().token;
    let packet = serde_json::json!({"request":{"focus":[wall]},"result":{"payload":{
        "unit":"m","frame":"PLAN XYZ Z-up","fixtureOnly":false,"project":p.book.meta.uid,
        "items":[{"kind":"Wand","id":"W","level":"EG","target":wall,"geom":[0.,0.9,0.,0.,8.,3.,0.2],
        "accepted":true,"checked":true,"witness":"Kontrollmaß",
        "holes":[{"kind":"Fenster","id":"F","host":"W","target":win,"rect":[1.,0.9,1.,1.],"confirmed":true}]}]
    }}});
    let mut invalid = packet.clone();
    invalid["result"]["payload"]["items"][0]["holes"][0]["target"] = Value::String(wall);
    assert!(apply(&mut p, &invalid).is_err());
    assert_eq!(p.doc, doc);
    let mut scoped = packet.clone();
    let storey = p.book.identity.key("storey/0");
    scoped["request"]["focus"] = serde_json::json!([storey]);
    assert!(apply(&mut p, &scoped).is_err());
    scoped["result"]["payload"]["items"][0]["levelReference"] =
        serde_json::json!({"storey":"falsch","finishedFloorM":0.});
    assert!(apply(&mut p, &scoped).is_err());
    assert_eq!(p.doc, doc);
    scoped["result"]["payload"]["items"][0]["levelReference"]["storey"] = Value::String(storey);
    super::fachmodule::pruefablauf(&p, &scoped).unwrap();
    let receipt = apply(&mut p, &scoped).unwrap();
    assert_eq!(p.doc.items[1].a, Pt::new(1., 1.));
    assert_eq!(p.doc.items[2].a, Pt::new(5.5, 1.));
    let extra = Item {
        id: 4,
        kind: Kind::Line,
        a: Pt::new(4., 4.),
        b: Pt::new(5., 4.),
        ..Default::default()
    };
    p.doc.items.push(extra.clone());
    doc.items.push(extra);
    undo(&mut p, &receipt).unwrap();
    assert_eq!(p.doc, doc);
    // Frühere Rückgaben mit Wandfokus funktionieren weiterhin ohne Geschossbeleg.
    apply(&mut p, &packet).unwrap();
}
