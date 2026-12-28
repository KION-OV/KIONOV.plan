//! Lokale Nummern dienen der Bearbeitung. Die Objektkennung lebt über
//! Löschen, erneutes Einfügen, Dateigrenzen und Verzweigungen der Historie hinweg.
//! Im Speicher halten wir nur die Abweichungen von den bisherigen IFC-Schlüsseln.
use crate::{
    app::{bold, txt, Plan},
    detail::Book,
    kern::{Doc, Kind},
};
use crate::treppe::Kennung;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
pub const FORMAT: u32 = 1;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry(BTreeMap<String, String>);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    slot: String,
    kind: String,
    token: String,
}
impl Entry {
    pub(crate) fn for_item(id: u32, kind: &str, token: &str) -> Self {
        Self {
            slot: format!("item/{id}"),
            kind: kind.into(),
            token: token.into(),
        }
    }
}
type Slots = BTreeMap<String, &'static str>;
fn slots(d: &Doc, b: &Book) -> Slots {
    let mut all = Slots::new();
    all.insert("storey/0".into(), "BUILDINGSTOREY");
    if let Some(h) = &b.house {
        all.insert("roof".into(), "ROOF");
        all.insert("roof-slab".into(), "SLAB");
        for (i, f) in h.levels.iter().enumerate() {
            all.insert(format!("storey/{i}"), "BUILDINGSTOREY");
            all.insert(format!("slab/{i}"), "SLAB");
            if f.plate.finish > 0. {
                all.insert(format!("floor/{i}"), "COVERING");
            }
        }
        for s in &h.stairs {
            all.insert(format!("stair/{}", s.kennung().schluessel()), "STAIR");
        }
    }
    for i in d.items.iter().chain(
        b.house
            .iter()
            .flat_map(|h| h.levels.iter().flat_map(|l| l.plan.items.iter())),
    ) {
        let kind = match i.kind {
            Kind::Wall => "WALL",
            Kind::Window => "WINDOW",
            Kind::Door => "DOOR",
            Kind::Light => "LIGHTFIXTURE",
            Kind::Air => "AIRTERMINAL",
            Kind::Dim => "DIM",
            Kind::Circle => "CIRCLE",
            Kind::Line => "LINE",
        };
        all.insert(format!("item/{}", i.id), kind);
    }
    all
}
/// Alte Dateien können den Platz selbst als Kennung verwenden. Nach einer
/// Umordnung ist z.B. "storey/0" weiterhin das ursprüngliche Geschoss, auch
/// wenn es nun an Position 1 steht. Nur kanonische, passende Rollen sind erlaubt.
/// Weitere Treppen tragen hinter dem Geschoss ihre Nummer, "stair/0/1" (BIM-27).
fn level_slot(slot: &str) -> Option<(&str, Kennung)> {
    let (role, name) = slot.split_once('/')?;
    if !matches!(role, "storey" | "stair" | "slab" | "floor") {
        return None;
    }
    let k = Kennung::lesen(name)?;
    (k.lower < crate::gebaeude::MAX_LEVELS && name == k.schluessel() && (k.nr == 0 || role == "stair"))
        .then_some((role, k))
}
fn historic_position(slot: &str, token: &str) -> bool {
    matches!((level_slot(slot),level_slot(token)), (Some((a,_)),Some((b,_))) if a==b)
}
impl Registry {
    pub(crate) fn reordered(
        &self,
        before: &Doc,
        old: &Book,
        d: &Doc,
        b: &Book,
        order: &[Option<usize>],
    ) -> Result<Self, String> {
        let prior = slots(before, old);
        let mut entries = Vec::new();
        for (slot, kind) in slots(d, b) {
            let original = match level_slot(&slot) {
                Some((role, at)) => order
                    .get(at.lower)
                    .copied()
                    .flatten()
                    .map(|lower| format!("{role}/{}", Kennung { lower, ..at }.schluessel())),
                None => Some(slot.clone()),
            };
            let token = original
                .filter(|pre| prior.get(pre) == Some(&kind))
                .map_or_else(fresh, |pre| self.key(&pre));
            entries.push(Entry {
                slot,
                kind: kind.into(),
                token,
            })
        }
        Self::read(entries, d, b)
    }
}
fn fresh() -> String {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    format!("k{time:016x}{:08x}{n:016x}", std::process::id())
}
pub fn reconcile(prev: &Doc, base: &Book, d: &Doc, b: &mut Book) {
    // Reine Geometrieänderungen behalten sämtliche Kennungen. Reihenfolge
    // oder Objektart geändert? Dann weiterhin den vollständigen Abgleich ausführen.
    let unchanged = |a: &Doc, b: &Doc| {
        a.items.len() == b.items.len()
            && a.items
                .iter()
                .zip(&b.items)
                .all(|(x, y)| x.id == y.id && x.kind == y.kind)
    };
    if unchanged(prev, d)
        && match (&base.house, &b.house) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.levels.len() == b.levels.len()
                    && a.stairs
                        .iter()
                        .map(|s| s.kennung())
                        .eq(b.stairs.iter().map(|s| s.kennung()))
                    && a.levels.iter().zip(&b.levels).all(|(x, y)| {
                        (x.plate.finish > 0.) == (y.plate.finish > 0.)
                            && unchanged(&x.plan, &y.plan)
                    })
            }
            _ => false,
        }
    {
        b.identity.clone_from(&base.identity);
        return;
    }
    let before = slots(prev, base);
    let mut reg = Registry::default();
    for (slot, kind) in slots(d, b) {
        if before.get(&slot) != Some(&kind) {
            reg.0.insert(slot, fresh());
        } else if let Some(token) = base.identity.0.get(&slot) {
            reg.0.insert(slot, token.clone());
        }
    }
    b.identity = reg;
}
pub fn legacy(bytes: &[u8]) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Header {
        #[serde(default, deserialize_with = "version")]
        format_version: Option<u32>,
        cad_ng: Option<ContextHeader>,
    }
    #[derive(Deserialize)]
    struct ContextHeader {
        meta: Option<MetaHeader>,
    }
    #[derive(Deserialize)]
    struct MetaHeader {
        uid: Option<String>,
    }
    fn version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
        u32::deserialize(d).map(Some).map_err(|_| {
            serde::de::Error::custom("Ungültige Dateiversion. Erwartet wird eine ganze Zahl.")
        })
    }
    let h: Header = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    match h.format_version {
        None => Ok(true),
        Some(FORMAT) => {
            h.cad_ng.and_then(|b|b.meta).and_then(|m|m.uid).ok_or("Die Projektkennung fehlt in der Projektdatei.")?;
            Ok(false)
        }
        Some(n) => Err(format!("Dateiversion {n} wird nicht unterstützt. Diese Ausgabe liest Projektformat {FORMAT} und ältere Projekte ohne Versionsnummer."))
    }
}
impl Registry {
    /// Der Renderer braucht nur die Referenzen der freien Körper auf Geschosse.
    pub(crate) fn for_levels(&self) -> Self {
        Self(
            self.0
                .range("storey/".to_owned()..)
                .take_while(|(k, _)| k.starts_with("storey/"))
                .chain(
                    self.0
                        .range("slab/".to_owned()..)
                        .take_while(|(k, _)| k.starts_with("slab/")),
                )
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        )
    }
    pub(crate) fn same_levels(&self, other: &Self, n: usize) -> bool {
        if self.0.is_empty() && other.0.is_empty() {
            return true;
        }
        (0..n).all(|ix| {
            let k = format!("storey/{ix}");
            let plate = format!("slab/{ix}");
            self.0.get(&k) == other.0.get(&k) && self.0.get(&plate) == other.0.get(&plate)
        })
    }
    pub fn entries(&self, d: &Doc, b: &Book) -> Vec<Entry> {
        slots(d, b)
            .into_iter()
            .map(|(slot, kind)| Entry {
                token: self.0.get(&slot).unwrap_or(&slot).clone(),
                slot,
                kind: kind.into(),
            })
            .collect()
    }
    pub fn read(entries: Vec<Entry>, d: &Doc, b: &Book) -> Result<Self, String> {
        let mut reg = Self::default();
        let mut expected = slots(d, b);
        let mut used = HashSet::new();
        for Entry { slot, kind, token } in entries {
            if expected.remove(&slot) != Some(kind.as_str()) {
                return Err(format!(
                    "Objektverweis {slot} ist doppelt, unbekannt oder vom falschen Typ."
                ));
            }
            let historic = historic_position(&slot, &token);
            if token != slot
                && !historic
                && (token.len() != 41
                    || !token.starts_with('k')
                    || !token[1..]
                        .bytes()
                        .all(|v| v.is_ascii_digit() || matches!(v, b'a'..=b'f')))
            {
                return Err(format!(
                    "Die Objektkennung für {slot} ist ungültig oder doppelt."
                ));
            }
            // Die üblichen impliziten item/<id> sind bereits durch das eindeutige
            // Slotregister geprüft. Historische und neue Kennungen separat abgleichen.
            if (historic || token != slot) && !used.insert(token.clone()) {
                return Err(format!(
                    "Die Objektkennung für {slot} ist ungültig oder doppelt."
                ));
            }
            if token != slot {
                reg.0.insert(slot, token);
            }
        }
        if let Some((slot, _)) = expected.first_key_value() {
            return Err(format!("Für {slot} fehlt die Objektkennung."));
        }
        Ok(reg)
    }
    pub fn subset(&self, ids: impl Iterator<Item = u32>) -> Self {
        Self(
            ids.filter_map(|id| {
                let k = format!("item/{id}");
                self.0.get(&k).map(|t| (k, t.clone()))
            })
            .collect(),
        )
    }
    // Der bisherige Schlüssel bleibt bytegenau erhalten, solange der Bestand lebt.
    pub fn part(&self, class: &str, no: impl ToString) -> String {
        let n = no.to_string();
        let slot = format!("{class}/{n}");
        match self.0.get(&slot) {
            Some(t) if historic_position(&slot, t) => t.split_once('/').unwrap().1.into(),
            Some(t) => t.clone(),
            None => n,
        }
    }
    pub(crate) fn slots(&self) -> &BTreeMap<String, String> {
        &self.0
    }
    pub(crate) fn journal_slots(&mut self) -> &mut BTreeMap<String, String> {
        &mut self.0
    }
    pub fn key(&self, raw: &str) -> String {
        if let Some(mapped) = self.0.get(raw) {
            return mapped.clone();
        }
        if let Some((role, n)) = raw.split_once('/') {
            let ref_kind = match role {
                "cut" => "item",
                "flight" => "stair",
                "rooms" => "storey",
                _ => return raw.into(),
            };
            return format!("{role}/{}", self.part(ref_kind, n));
        }
        raw.into()
    }
}
fn title(b: &Book, slot: &str, kind: &str) -> String {
    let n = slot.split_once('/').map_or("", |(_, x)| x);
    let k = Kennung::lesen(n).unwrap_or_default();
    let level = || b.level_name(k.lower);
    match kind {
        "BUILDINGSTOREY" => format!("Geschoss {}", level()),
        "SLAB" if slot == "roof-slab" => "Dachplatte".into(),
        "SLAB" => format!("Platte {}", level()),
        "ROOF" => "Dach".into(),
        "COVERING" => format!("Boden {}", level()),
        "STAIR" => format!("{} ab {}", k.wort(), level()),
        _ => format!(
            "{} {n}",
            match kind {
                "WALL" => "Wand",
                "WINDOW" => "Fenster",
                "DOOR" => "Tür",
                "LIGHTFIXTURE" => "Leuchte",
                "AIRTERMINAL" => "Luftauslass",
                "DIM" => "Maß",
                "CIRCLE" => "Kreis",
                _ => "Linie",
            }
        ),
    }
}
impl Plan {
    pub fn identity_dialog(&mut self, c: &Context) {
        let response=Modal::new(Id::new("identity_table")).show(c,|ui|{
            ui.set_width(730_f32.min(c.screen_rect().width()-60.));
            ui.horizontal(|ui|{
                ui.label(bold("Objektkennungen",21.));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button("Schließen").clicked(){self.identity_open=false}
                });
            });
            ui.label(txt(format!("Aktueller Modellstand  ·  {}  ·  Format {FORMAT}",self.book.meta.uid)));
            ui.label("Die lokale Nummer kann wieder vergeben werden. Die GlobalId bleibt bei Änderungen erhalten. Zum Kopieren anklicken.");
            ui.separator();
            let mut rows=self.book.identity.entries(&self.doc,&self.book);
            rows.sort_by_key(|e|(e.slot.starts_with("item/"),e.slot.split_once('/').and_then(|(_,n)|n.parse::<u32>().ok())));
            ScrollArea::vertical().max_height((c.screen_rect().height()-240.).clamp(170.,465.)).show(ui,|ui|{
                Grid::new("Objektliste").striped(true).min_col_width(143.).spacing(vec2(18.,5.)).show(ui,|ui|{
                    for label in ["Objekt","Lokaler Verweis","IFC GlobalId"]{ui.label(bold(label,13.));}
                    ui.end_row();
                    for entry in rows{
                        ui.label(title(&self.book,&entry.slot,&entry.kind));
                        ui.monospace(&entry.slot).on_hover_text(&entry.token);
                        if matches!(entry.kind.as_str(),"LINE"|"DIM"|"CIRCLE"){ui.label(txt("Nur Zeichnung"));}
                        else{
                            let id=crate::ifc::global_id(&self.book.meta.uid,&entry.kind,&entry.token);
                            if ui.link(RichText::new(&id).monospace()).on_hover_text("GlobalId kopieren").clicked(){c.copy_text(id)}
                        }
                        ui.end_row();
                    }
                });
            });
        });
        if response.should_close() {
            self.identity_open = false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        detail::{decode, encode, Basis, Draft},
        ifc, ifc_check,
    };
    use serde_json::Value;
    const OLD: &[u8] = include_bytes!("../Archiv/0.7/Test/Werkstatt.json");
    const IFC: &[u8] = include_bytes!("../Archiv/0.7/Test/Werkstatt.ifc");
    fn project() -> Plan {
        let mut p = Plan::new(&Context::default());
        let (doc, book) = decode(OLD).unwrap();
        p.load_project(doc, book, "Altbestand");
        p
    }
    fn ids(p: &Plan) -> BTreeMap<String, String> {
        let step = ifc_check::checked(&p.doc, &p.book, &p.book.meta).unwrap().0;
        p.book
            .identity
            .entries(&p.doc, &p.book)
            .into_iter()
            .map(|e| {
                let id = ifc::global_id(&p.book.meta.uid, &e.kind, &e.token);
                if !matches!(e.kind.as_str(), "LINE" | "CIRCLE" | "DIM") {
                    assert!(
                        step.contains(&format!("IFC{}('{id}'", e.kind)),
                        "{} fehlt in IFC",
                        e.slot
                    );
                }
                (e.slot, id)
            })
            .collect()
    }
    #[test]
    fn stapel_historische_kennungen_nur_eindeutig_kanonisch_und_in_richtiger_rolle() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        for bad in [
            "storey/1",
            "slab/0",
            "storey/01",
            "storey/-2",
            "storey/999999",
            "storey/1/1",
            "item/1",
            "",
        ] {
            let mut rows = Registry::default().entries(&p.doc, &p.book);
            rows.iter_mut()
                .find(|r| r.slot == "storey/0")
                .unwrap()
                .token = bad.into();
            assert!(
                Registry::read(rows, &p.doc, &p.book).is_err(),
                "Identität akzeptiert {bad}"
            );
        }
    }
    #[test]
    fn migration_keeps_three_old_projects_and_export() {
        for bytes in [
            OLD,
            include_bytes!("../Archiv/0.7/Test/Europa.json").as_slice(),
            include_bytes!("../Archiv/0.7/Test/Werkstatt-Ergebnis.json").as_slice(),
        ] {
            assert!(legacy(bytes).unwrap());
            let (d, b) = decode(bytes).unwrap();
            let data = encode(&d, &b);
            assert!(!legacy(data.as_bytes()).unwrap());
            let (doc, book) = decode(data.as_bytes()).unwrap();
            assert_eq!(encode(&doc, &book), data);
            assert_eq!((&doc, &book), (&d, &b));
        }
        let p = project();
        let original = ifc_check::read(IFC).unwrap();
        assert!(original.objects.len() > 30);
        assert_eq!(
            original.objects,
            ifc_check::checked(&p.doc, &p.book, &p.book.meta)
                .unwrap()
                .1
                .objects
        );
        ids(&p);
    }
    #[test]
    fn top_level_rebuilt_after_reload_never_inherits_a_retired_key() {
        let mut p = project();
        let original = ids(&p);
        p.remove_floor = true;
        p.confirm_floor_removal().unwrap();
        let retained = ids(&p);
        for (k, v) in &retained {
            assert_eq!(original.get(k), Some(v), "{k}");
        }
        assert!(retained.contains_key("roof-slab") && !retained.contains_key("stair/0"));
        let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        p.load_project(d, b, "Kopie");
        p.create_building(Some(true)).unwrap();
        let mut b = p.book.clone();
        b.house
            .as_mut()
            .unwrap()
            .stairs
            .push(crate::treppe::Stair::sample());
        p.commit_all(p.doc.clone(), b, false);
        let now = ids(&p);
        for (k, v) in &retained {
            assert_eq!(now.get(k), Some(v), "{k}");
        }
        for k in ["storey/1", "slab/1", "stair/0", "floor/1"] {
            assert_ne!(original[k], now[k]);
        }
        for (k, v) in &now {
            if !retained.contains_key(k) {
                assert!(!original.values().any(|old| old == v), "{k}");
            }
        }
        p.history(false);
        assert!(!ids(&p).contains_key("stair/0"));
        p.history(true);
        assert_eq!(ids(&p), now);
        assert!(p.switch_floor(0));
        assert_eq!(ids(&p), now);
        let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        p.load_project(d, b, "Kopie");
        assert_eq!(ids(&p), now);
    }
    #[test]
    fn stale_details_cannot_follow_reused_numbers_and_undo_restores_the_original() {
        let mut p = project();
        let original = p.doc.clone();
        let draft = Draft::new(&p.book, Basis::read(&p.doc, 21).unwrap());
        let mut next = original.clone();
        next.items.retain(|i| i.id != 21);
        p.commit(next);
        p.commit(original.clone());
        assert!(!draft.fresh(&p.doc, &p.book));
        let first = p.book.identity.key("item/21");
        p.history(false);
        p.history(false);
        assert!(draft.fresh(&p.doc, &p.book));
        p.history(true);
        p.commit(original);
        assert_ne!(p.book.identity.key("item/21"), first);
    }
    #[test]
    fn unknown_formats_and_invalid_tables_are_refused() {
        for v in ["99", "null", "1.5", "\"v2\""] {
            let raw = format!(r#"{{"format_version":{v},"future":{{}}}}"#);
            assert!(decode(raw.as_bytes()).unwrap_err().contains("Dateiversion"));
        }
        let p = project();
        let encoded = encode(&p.doc, &p.book);
        let invalid = |v: &Value| assert!(decode(v.to_string().as_bytes()).is_err());
        let data: Value = serde_json::from_str(&encoded).unwrap();
        for key in ["identities", "format_version", "cad_ng"] {
            let mut v = data.clone();
            v.as_object_mut().unwrap().remove(key);
            invalid(&v);
        }
        let mut bad = data.clone();
        bad["cad_ng"]["meta"].as_object_mut().unwrap().remove("uid");
        invalid(&bad);
        let mut bad = data.clone();
        bad["identities"][0]["kind"] = "WALL".into();
        invalid(&bad);
        let mut bad = data.clone();
        bad["identities"][0]["token"] = fresh().into();
        bad["identities"][1]["token"] = bad["identities"][0]["token"].clone();
        invalid(&bad);
        let mut bad = data.clone();
        bad["identities"].as_array_mut().unwrap().pop();
        invalid(&bad);
        let mut bad = data;
        bad["cad_ng"]["tech"]["nodes"][0]["id"] = 99999.into();
        invalid(&bad);
    }
}
