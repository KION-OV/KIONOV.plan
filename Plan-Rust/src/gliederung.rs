//! Projektgliederung im gemeinsamen Lage- und Höhenbezug.
//! Bauteile werden über ihre dauerhafte Kennung zugeordnet. Ein später
//! wiederverwendeter lokaler Zahlenwert erbt dadurch keine alte Zuordnung.
use crate::{
    app::{find, name, Plan},
    detail::Book,
    kern::Doc,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod dialog;
pub(crate) use dialog::Editor;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Parcel,
    Building,
    Wing,
    Zone,
}
impl Kind {
    fn next(self) -> Option<Self> {
        match self {
            Self::Parcel => Some(Self::Building),
            Self::Building => Some(Self::Wing),
            Self::Wing => Some(Self::Zone),
            Self::Zone => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Parcel => "Grundstück",
            Self::Building => "Gebäude",
            Self::Wing => "Gebäudeteil",
            Self::Zone => "Zone",
        }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    kind: Kind,
    parent: Option<String>,
    title: String,
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Structure {
    nodes: BTreeMap<String, Node>,
    // Schlüssel sind Typ und persistente Kennung, nicht Name oder Ebenennummer.
    assignments: BTreeMap<String, String>,
}
#[derive(Clone, Default)]
struct Targets(BTreeMap<String, String>);
fn level_key(b: &Book, ix: usize) -> String {
    format!("level/{}", b.identity.part("storey", ix))
}
fn item_key(b: &Book, id: u32) -> String {
    format!("element/{}", b.identity.part("item", id))
}
impl Targets {
    fn new(d: &Doc, b: &Book, focus: Option<u32>) -> Self {
        let mut out = Self::default();
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let z = b.house.as_ref().map_or(0., |h| h.z(ix));
            out.0.insert(
                level_key(b, ix),
                format!("{} · {}", b.level_name(ix), crate::gebaeude::elevation(z)),
            );
        }
        for (ix, key, stamp) in b.rooms.named_rooms() {
            out.0
                .insert(key.to_owned(), format!("{} · {stamp}", b.level_name(ix)));
        }
        for v in &b.volumes.footings.items {
            out.0.insert(format!("body/{}", v.id), v.label.clone());
        }
        for v in &b.volumes.bodies {
            out.0.insert(format!("body/{}", v.id), v.label.clone());
        }
        if let Some(i) = focus.and_then(|id| find(d, id)) {
            out.0.insert(
                item_key(b, i.id),
                format!("{} #{} · {}", name(i.kind), i.id, b.level_name(b.index())),
            );
        }
        if b.structure
            .assignments
            .keys()
            .any(|k| k.starts_with("element/"))
        {
            for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                let doc = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
                for i in &doc.items {
                    let k = item_key(b, i.id);
                    if b.structure.assignments.contains_key(&k) {
                        out.0.insert(
                            k,
                            format!("{} #{} · {}", name(i.kind), i.id, b.level_name(ix)),
                        );
                    }
                }
            }
        }
        out
    }
}
impl Structure {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.assignments.is_empty()
    }
    fn title_valid(s: &str) -> bool {
        !s.is_empty()
            && s.trim() == s
            && s.chars().count() <= 48
            && !s.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.nodes.len() > 4096 || self.assignments.len() > 1_100_000 {
            return Err("Die Gliederung überschreitet die Projektgröße.".into());
        }
        let mut used = BTreeSet::new();
        for (id, v) in &self.nodes {
            if id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                || !Self::title_valid(&v.title)
            {
                return Err("Kennung und Name prüfen. Bis zu 48 Zeichen sind möglich.".into());
            }
            if !used.insert((&v.parent, v.title.to_lowercase())) {
                return Err(format!("„{}“ gibt es in diesem Bereich bereits.", v.title));
            }
            let valid = match v.parent.as_deref() {
                None => v.kind == Kind::Parcel,
                Some(parent) => self.nodes.get(parent).and_then(|n| n.kind.next()) == Some(v.kind),
            };
            if !valid {
                return Err(format!("Übergeordneten Bereich für „{}“ prüfen.", v.title));
            }
        }
        for (key, id) in &self.assignments {
            if !self.nodes.get(id).is_some_and(|n| n.kind != Kind::Parcel)
                || !["level/", "element/", "body/", "room/"]
                    .iter()
                    .any(|s| key.starts_with(s))
                || key.len() > 32768
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_/~".contains(&c))
            {
                return Err("Ungültige Zuordnung in der Projektstruktur.".into());
            }
        }
        Ok(())
    }
    fn add(&mut self, parent: Option<&str>, title: &str) -> Result<String, String> {
        let kind = match parent {
            None => Kind::Parcel,
            Some(p) => self
                .nodes
                .get(p)
                .and_then(|n| n.kind.next())
                .ok_or("Hier kann kein Unterbereich ergänzt werden.")?,
        };
        let mut id = crate::ausgabe::uid();
        while self.nodes.contains_key(&id) {
            id.push('x');
        }
        self.nodes.insert(
            id.clone(),
            Node {
                kind,
                parent: parent.map(str::to_owned),
                title: title.trim().into(),
            },
        );
        if let Err(e) = self.validate() {
            self.nodes.remove(&id);
            return Err(e);
        }
        Ok(id)
    }
    fn path(&self, id: &str) -> String {
        let mut parts = Vec::new();
        let mut current = Some(id);
        for _ in 0..4 {
            let Some(v) = current.and_then(|id| self.nodes.get(id)) else {
                break;
            };
            parts.push(v.title.as_str());
            current = v.parent.as_deref();
        }
        parts.reverse();
        parts.join(" / ")
    }
    fn rows(&self) -> Vec<(String, String)> {
        let mut rows: Vec<_> = self
            .nodes
            .keys()
            .map(|id| (self.path(id), id.clone()))
            .collect();
        rows.sort();
        rows
    }
    fn link(&mut self, key: &str, id: &str) -> Result<(), String> {
        if !self.nodes.get(id).is_some_and(|n| n.kind != Kind::Parcel) {
            return Err("Gebäude, Gebäudeteil oder Zone auswählen.".into());
        }
        self.assignments.insert(key.into(), id.into());
        Ok(())
    }
    fn remove(&mut self, id: &str) -> Result<(), String> {
        if self.nodes.values().any(|n| n.parent.as_deref() == Some(id))
            || self.assignments.values().any(|v| v == id)
        {
            return Err("Erst die untergeordneten Bereiche und Zuordnungen lösen.".into());
        }
        self.nodes
            .remove(id)
            .ok_or("Der Bereich ist nicht mehr vorhanden.")?;
        Ok(())
    }
    pub(crate) fn residence(b: &Book) -> Result<Self, String> {
        let mut a = Self::default();
        let site = a.add(None, "Parzelle 01")?;
        let house = a.add(Some(&site), "Wohnhaus")?;
        let old = a.add(Some(&house), "Haupthaus")?;
        let new = a.add(Some(&house), "Anbau")?;
        let wet = a.add(Some(&old), "Sanitär")?;
        let living = a.add(Some(&old), "Wohnen")?;
        let aids = a.add(Some(&old), "Keller")?;
        let sun = a.add(Some(&new), "Wintergarten")?;
        for ix in 0..3 {
            a.link(&level_key(b, ix), &old)?;
        }
        for (ix, key, stamp) in b.rooms.named_rooms() {
            let dest = if ix == 0 {
                &aids
            } else if stamp.contains("Wintergarten") {
                &sun
            } else if stamp.contains("Bad") {
                &wet
            } else {
                &living
            };
            a.link(key, dest)?;
        }
        for id in 121..=129 {
            a.link(&item_key(b, id), &new)?;
        }
        for (ix, v) in b.volumes.bodies.iter().enumerate() {
            a.link(&format!("body/{}", v.id), if ix == 2 { &old } else { &new })?;
        }
        a.validate()?;
        Ok(a)
    }
    pub(crate) fn csv(&self, d: &Doc, b: &Book) -> Option<Vec<u8>> {
        if self.is_empty() {
            return None;
        }
        use crate::kosten::quote;
        let targets = Targets::new(d, b, None);
        let mut text = String::from("\u{feff}Bereich;Art;Pfad;Objekt;Bezeichnung;Zuordnung\r\n");
        for (path, id) in self.rows() {
            let n = &self.nodes[&id];
            let prefix = format!("{};{};{}", quote(&id), n.kind.label(), quote(&path));
            let mut any = false;
            for (key, _) in self.assignments.iter().filter(|(_, v)| **v == id) {
                any = true;
                let label = targets.0.get(key);
                let state = if label.is_some() {
                    "direkt"
                } else {
                    "Bezug prüfen"
                };
                text.push_str(&format!(
                    "{prefix};{};{};{state}\r\n",
                    quote(key),
                    quote(label.map_or("", String::as_str))
                ));
            }
            if !any {
                text.push_str(&format!("{prefix};;;\r\n"));
            }
        }
        Some(text.into_bytes())
    }
}
impl Book {
    // Auswahlgrenze für die Änderungsprüfung. Ein Raum kann eine Zone
    // überlagern. Wandanschlüsse bleiben am gemeinsamen Gebäudeteil.
    pub(crate) fn scope_of(&self, ix: usize, id: u32) -> Option<(String, String)> {
        let s = &self.structure;
        if s.is_empty() {
            return None;
        }
        let mut key = s
            .assignments
            .get(&item_key(self, id))
            .or_else(|| s.assignments.get(&level_key(self, ix)))?;
        let n = s.nodes.get(key)?;
        if n.kind == Kind::Zone {
            key = n.parent.as_ref()?
        }
        Some((key.clone(), s.path(key)))
    }
    pub(crate) fn split_impact_example(&mut self, ids: &[u32]) -> Result<(), String> {
        let a = self.structure.add(None, "Nebengrundstück")?;
        let other = self.structure.add(Some(&a), "Gartenhaus")?;
        for id in ids {
            let title = item_key(self, *id);
            self.structure.link(&title, &other)?;
        }
        Ok(())
    }
    pub(crate) fn object_path(&self, d: &Doc, id: u32) -> Option<String> {
        let s = &self.structure;
        if s.is_empty() {
            return None;
        }
        let item = find(self.plan(d, id), id)?;
        let at = s
            .assignments
            .get(&item_key(self, id))
            .or_else(|| s.assignments.get(&item_key(self, item.host)))
            .or_else(|| s.assignments.get(&level_key(self, self.level(id))))?;
        Some(s.path(at))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verzweigte_grundstuecke_eindeutige_namen_und_unabhaengige_schluessel() {
        let mut s = Structure::default();
        let site = s.add(None, "West").unwrap();
        let a = s.add(Some(&site), "Haus 1").unwrap();
        let b = s.add(Some(&site), "Haus 2").unwrap();
        let left = s.add(Some(&a), "Süd").unwrap();
        let right = s.add(Some(&b), "Süd").unwrap();
        assert_ne!(left, right);
        assert!(s.add(Some(&a), "süd").is_err());
        let zone = s.add(Some(&left), "Kalt").unwrap();
        assert!(s.add(Some(&zone), "Unterzone").is_err());
        s.link("level/0", &zone).unwrap();
        assert!(s.remove(&zone).is_err());
        assert!(s.remove(&left).is_err());
        assert!(s.link("level/1", &site).is_err());
        s.nodes.get_mut(&site).unwrap().parent = Some(zone);
        assert!(s.validate().is_err());
    }
    #[test]
    fn stockwerk_raum_anbau_und_geloeschte_bezuege() {
        let (d, b) = crate::wohnhaus::project().unwrap();
        assert!(b.object_path(&d, 21).unwrap().ends_with("Haupthaus"));
        assert!(b.object_path(&d, 124).unwrap().ends_with("Anbau"));
        let csv = String::from_utf8(b.structure.csv(&d, &b).unwrap()).unwrap();
        assert!(csv.contains("Wintergarten") && !csv.contains("Bezug prüfen"));
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.show_residence(d, b);
        let k = item_key(&p.book, 125);
        assert!(p.execute(&[crate::kern::Op::Delete { id: 125 }]));
        assert!(!Targets::new(&p.doc, &p.book, None).0.contains_key(&k));
        let text = String::from_utf8(p.book.structure.csv(&p.doc, &p.book).unwrap()).unwrap();
        assert!(text.contains("Bezug prüfen"));
        p.history(false);
        assert_eq!(item_key(&p.book, 125), k);
        assert!(p.book.object_path(&p.doc, 125).is_some());
    }
}
