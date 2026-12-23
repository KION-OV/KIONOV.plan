//! BAU-01. Lokales Übergaberegister. Die freigegebene Quelldatei bleibt
//! unverändert. Jede Rückmeldung nennt die konkrete Ausgabe und Blattfassung.
use crate::{
    app::{bold, txt, Plan, INK, PAPER, RED, SUB, TEAL},
    ausgabe::{self, Files},
    detail::Book,
    detail_ui::button,
    kern::Doc,
    referenzen::sha256,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
mod dialog;
mod fachmodule;
mod paket;
mod planauftrag;
mod scanimport;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tragtest; // STR-01

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    deliveries: Vec<Index>,
    replies: Vec<Reply>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    nr: String,
    name: String,
    index: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    key: String,
    title: String,
    note: String,
    page: Option<String>,
    objects: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema: u32,
    project: String,
    label: String,
    code: String,
    number: usize,
    date: String,
    manifest: String,
    model: String,
    pdf: String,
    bcf: Option<String>,
    pages: Vec<Page>,
    points: Vec<Point>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Category {
    Bautagebuch,
    Protokoll,
    Mangel,
}
impl Category {
    fn title(self) -> &'static str {
        match self {
            Self::Bautagebuch => "Bautagebuch",
            Self::Protokoll => "Protokoll",
            Self::Mangel => "Mangel",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    schema: u32,
    id: String,
    project: String,
    number: usize,
    manifest: String,
    pdf: String,
    package: String,
    page: String,
    index: String,
    point: Option<String>,
    object: Option<String>,
    category: Category,
    date: String,
    author: String,
    place: String,
    title: String,
    text: String,
    owner: String,
    due: String,
}
struct Prepared {
    index: Index,
    files: Files,
}
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    module: fachmodule::Panel,
    prepared: Option<Prepared>,
    incoming: Option<Reply>,
    tab: usize,
    selected: usize,
    point: usize,
    historical: bool,
    message: String,
    error: String,
    confirm_close: bool,
    /// STR-01 · Nach dem Sprung zum Bauteil beim nächsten Öffnen fortsetzen.
    weiter: bool,
}
impl Editor {
    /// Reiter „Fachmodule“ mit gewähltem Modul, für die Fensterprobe.
    pub(crate) fn fachmodul_zeigen(&mut self, app: &str) {
        self.tab = 3;
        if let Some(i) = planauftrag::APPS.iter().position(|a| a.0 == app) {
            self.module.app = i;
        }
    }
    pub fn pending(&self) -> bool {
        self.open && self.incoming.is_some()
    }
}
fn line(v: &str, n: usize) -> bool {
    !v.trim().is_empty() && v.chars().count() <= n && !v.chars().any(|c| c.is_control())
}
fn paragraph(v: &str, n: usize) -> bool {
    v.chars().count() <= n
        && !v
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}
fn hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn digest(data: &impl Serialize) -> String {
    sha256(&serde_json::to_vec(data).expect("serialisierbare Projektdaten"))
}
fn model(d: &Doc, b: &Book) -> String {
    // Tagesberichte und das Ausgaberegister verändern den Planstand nicht.
    let mut plans = vec![];
    if let Some(h) = &b.house {
        for (i, f) in h.levels.iter().enumerate() {
            plans.push((h.doc(d, i), Some((&f.plate, f.clear))))
        }
    } else {
        plans.push((d, None))
    }
    digest(&(
        &b.meta,
        b.sheets.site_stamp(),
        plans,
        b.house.as_ref().map(|h| (&h.roof, &h.stairs)),
        &b.section,
        &b.walls,
        &b.windows,
        &b.volumes,
        &b.rooms,
        &b.site,
        &b.network,
        &b.types,
        b.identity.entries(d, b),
    ))
}
impl Index {
    fn validate(&self) -> Result<(), String> {
        if self.schema != 1
            || !line(&self.project, 140)
            || !line(&self.label, 128)
            || !line(&self.code, 80)
            || !(1..=256).contains(&self.number)
            || !ausgabe::date_ok(&self.date)
            || ![&self.manifest, &self.model, &self.pdf]
                .into_iter()
                .all(|s| hash(s))
            || self.bcf.as_deref().is_some_and(|s| !hash(s))
            || self.pages.is_empty()
            || self.pages.len() > 48
            || self.points.len() > 4096
        {
            return Err("Übergabe unvollständig. Projekt und Ausgabe prüfen.".into());
        }
        let mut pages = BTreeSet::new();
        for p in &self.pages {
            if !line(&p.nr, 16)
                || !line(&p.name, 64)
                || !line(&p.index, 12)
                || !pages.insert(p.nr.as_str())
            {
                return Err("Blatt ohne eindeutige Nummer, Name oder Index.".into());
            }
        }
        let mut ids = BTreeSet::new();
        for p in &self.points {
            if !line(&p.key, 180)
                || !ids.insert(&p.key)
                || !line(&p.title, 1024)
                || !paragraph(&p.note, 32768)
                || p.objects.len() > 256
                || p.objects.iter().any(|s| !line(s, 160))
                || p.page.as_deref().is_some_and(|v| !pages.contains(v))
            {
                return Err("Prüfpunkt oder Blattzuordnung ist ungültig.".into());
            }
        }
        Ok(())
    }
    fn stale(&self, d: &Doc, b: &Book) -> Option<&'static str> {
        if b.meta.uid != self.project {
            return Some("Anderes Projekt");
        }
        if b.sheets
            .site_last()
            .is_none_or(|(n, _, sha)| n != self.number || sha != self.manifest)
        {
            return Some("Veraltete Ausgabe");
        }
        if self.model != model(d, b) {
            return Some("Planung seit Ausgabe geändert");
        }
        None
    }
    fn check(&self, r: &Reply) -> Result<(), String> {
        if r.schema != 1
            || r.project != self.project
            || r.number != self.number
            || r.manifest != self.manifest
            || r.pdf != self.pdf
            || r.package != digest(self)
        {
            return Err("Rückmeldung gehört nicht zu dieser Projektfassung.".into());
        }
        if !self
            .pages
            .iter()
            .any(|p| p.nr == r.page && p.index == r.index)
        {
            return Err("Blattnummer oder Index stimmt nicht mit der Ausgabe überein.".into());
        }
        if let Some(id) = &r.point {
            let p = self
                .points
                .iter()
                .find(|p| p.key == *id)
                .ok_or("Unbekannter Prüfpunkt.")?;
            if p.page.as_ref().is_some_and(|page| page != &r.page)
                || match &r.object {
                    Some(s) => !p.objects.contains(s),
                    None => !p.objects.is_empty(),
                }
            {
                return Err("Prüfpunkt, Bauteil und Blatt passen nicht zusammen.".into());
            }
        } else if r.object.is_some() {
            return Err("Bauteil ohne zugehörigen Prüfpunkt.".into());
        }
        if !(12..=100).contains(&r.id.len())
            || !r.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || !ausgabe::date_ok(&r.date)
            || !r.due.is_empty() && (!ausgabe::date_ok(&r.due) || r.due < r.date)
            || !line(&r.author, 100)
            || !line(&r.place, 160)
            || !line(&r.title, 160)
            || !paragraph(&r.text, 4000)
            || r.text.trim().is_empty()
            || !r.owner.is_empty() && !line(&r.owner, 100)
        {
            return Err("Kennung, Datum, Ort und Pflichtfelder der Rückmeldung prüfen.".into());
        }
        Ok(())
    }
}
impl Field {
    pub fn is_empty(&self) -> bool {
        self.deliveries.is_empty() && self.replies.is_empty()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.deliveries.len() > 256 || self.replies.len() > 4096 {
            return Err("Zu viele Übergaben oder Rückmeldungen.".into());
        }
        let mut ids = BTreeSet::new();
        for i in &self.deliveries {
            i.validate()?;
            if !ids.insert(i.manifest.as_str()) {
                return Err("Doppelte Übergabe.".into());
            }
        }
        let mut keys = BTreeSet::new();
        for r in &self.replies {
            self.source(r)?.check(r)?;
            if !keys.insert(&r.id) {
                return Err("Doppelte Rückmeldungskennung.".into());
            }
        }
        Ok(())
    }
    fn source(&self, r: &Reply) -> Result<&Index, String> {
        self.deliveries.iter().find(|i|i.manifest==r.manifest).ok_or_else(||"Die zugehörige Übergabe fehlt im Projekt. Gesichertes Projekt mit Ausgaberegister öffnen.".into())
    }
    fn register(&mut self, idx: &Index) -> Result<(), String> {
        if let Some(old) = self.deliveries.iter().find(|i| i.manifest == idx.manifest) {
            if old != idx {
                return Err("Eine andere Fassung dieser Ausgabe wurde bereits übergeben.".into());
            }
            return Ok(());
        }
        idx.validate()?;
        if self.deliveries.len() >= 256 {
            return Err("Übergaberegister voll.".into());
        }
        self.deliveries.push(idx.clone());
        Ok(())
    }
    fn review(&self, r: &Reply, project: &str) -> Result<&Index, String> {
        if r.project != project {
            return Err("Die Rückmeldung gehört zu einem anderen Projekt.".into());
        }
        let idx = self.source(r)?;
        idx.check(r)?;
        if let Some(old) = self.replies.iter().find(|v| v.id == r.id) {
            return Err(if r == old {
                "Diese Rückmeldung ist bereits erfasst."
            } else {
                "Kennung bereits mit anderem Inhalt erfasst. Kein Eintrag überschrieben."
            }
            .into());
        }
        Ok(idx)
    }
}
impl Plan {
    pub fn open_field(&mut self) {
        if self.field.open {
            return;
        }
        // STR-01
        if std::mem::take(&mut self.field.weiter) {
            self.field.open = true;
            return;
        }
        self.field = Editor {
            open: true,
            ..Default::default()
        };
    }
    fn accept_field(&mut self, r: &Reply, historical: bool) -> Result<(), String> {
        let idx = self.book.field.review(r, &self.book.meta.uid)?;
        if idx.stale(&self.doc, &self.book).is_some() && !historical {
            return Err(
                "Zeichnung veraltet. Historische Zuordnung ausdrücklich bestätigen.".into(),
            );
        }
        let mut b = self.book.clone();
        b.field.replies.push(r.clone());
        b.field.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
