//! IFC-03/04. Das Projekt hält nur Zuordnung, Lage und Prüfeinstellungen.
//! Kein Projektpfad wird beim Laden geöffnet. Die Netze bleiben im Dialog.
use crate::{app::*, detail::Book, kern::Doc};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
mod achsen; // BIM-33
mod fachbauteile; // IFC-10
mod ansicht;
pub(crate) mod austausch;
mod bcf;
pub(crate) use bcf::{guid as bcf_guid, utc as bcf_utc};
mod dialog;
mod fingerabdruck;
mod ids;
pub(crate) fn sha256(bytes: &[u8]) -> String {
    fingerabdruck::sha256(bytes)
}
mod modell;
pub(crate) mod staende; // KOD-04
#[cfg(test)]
mod tests;
mod uebernahme;
mod vergleich;
use modell::Model;
use std::{
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use vergleich::*;
type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn norm(p: V) -> f64 {
    p[0].hypot(p[1]).hypot(p[2])
}
fn rotate(p: V, angle: f64) -> V {
    let (s, c) = angle.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Alignment {
    origin: V,
    north_deg: f64,
    local: [V; 3],
    project: [V; 3],
    #[serde(default)]
    registered: bool,
}
impl Default for Alignment {
    fn default() -> Self {
        let points = [[0., 0., 0.], [10., 0., 0.], [0., 10., 0.]];
        Self {
            origin: [0.; 3],
            north_deg: 0.,
            local: points,
            project: points,
            registered: false,
        }
    }
}
impl Alignment {
    fn map(&self, p: V) -> V {
        add(self.origin, rotate(p, self.north_deg))
    }
    fn residual(&self, i: usize) -> f64 {
        norm(sub(self.map(self.local[i]), self.project[i]))
    }
    fn register(&mut self) -> Result<(), String> {
        let a = sub(self.local[1], self.local[0]);
        let b = sub(self.project[1], self.project[0]);
        if a[0].hypot(a[1]).min(b[0].hypot(b[1])) < 0.01 {
            return Err(
                "Die zwei Bezugspunkte müssen in der Ebene mindestens 1 cm auseinanderliegen."
                    .into(),
            );
        }
        // Starre 2D-Drehung und XYZ-Versatz. Weder Maßstab noch Prüfpunkt
        // werden in die Anpassung einbezogen.
        let angle = (b[1].atan2(b[0]) - a[1].atan2(a[0])).to_degrees();
        let next = Self {
            origin: sub(self.project[0], rotate(self.local[0], angle)),
            north_deg: angle,
            registered: true,
            ..self.clone()
        };
        next.validate()?;
        *self = next;
        Ok(())
    }
    fn validate(&self) -> Result<(), String> {
        if self.north_deg.abs() <= 360.
            && self
                .local
                .iter()
                .chain(&self.project)
                .chain([&self.origin])
                .flatten()
                .all(|v| v.abs() < 1e9)
        {
            Ok(())
        } else {
            Err("Ungültige Koordinaten oder Nordrichtung.".into())
        }
    }
}
/// Längeneinheiten, die `ifc_check` aus einer IFC-Datei liest. Die Geometrie ist
/// danach immer in Metern, gespeichert wird nur die Bezeichnung der Quelle.
const EINHEITEN: [&str; 9] = ["m", "mm", "cm", "dm", "km", "ft", "in", "yd", "US-ft"];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    path: String,
    fingerprint: String,
    unit: String,
    alignment: Alignment,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct References {
    sources: [Option<Source>; 2],
    tolerance_mm: f64,
    properties: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<Imported>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    issues: Vec<bcf::Issue>,
    #[serde(default, skip_serializing_if = "ids::Requirements::empty")]
    requirements: ids::Requirements,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Imported {
    wall: String,
    level: String,
    slot: usize,
    fingerprint: String,
    keep: bool,
    members: Vec<Assignment>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Assignment {
    guid: String,
    opening: Option<String>,
    initial: crate::kern::Item,
    token: String,
}
impl Default for References {
    fn default() -> Self {
        Self {
            sources: [None, None],
            links: Vec::new(),
            issues: Vec::new(),
            requirements: ids::Requirements::default(),
            tolerance_mm: 1.,
            properties: [
                "KIONOV.Height",
                "KIONOV.Thickness",
                "KIONOV.Width",
                "Pset_WallCommon.FireRating",
                "Pset_WallCommon.LoadBearing",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        }
    }
}
impl References {
    pub fn bind_ids(&mut self, registry: &crate::identitaet::Registry) {
        for g in &mut self.links {
            for entry in &mut g.members {
                if entry.token.is_empty() {
                    entry.token = registry.part("item", entry.initial.id);
                }
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        bcf::check(&self.issues)?;
        self.requirements.validate()?;
        let mut guids = std::collections::BTreeSet::new();
        let mut ids = std::collections::BTreeSet::new();
        for link in &self.links {
            let Some(first) = link.members.first() else {
                return Err("Leere IFC-Zuordnung.".into());
            };
            if link.wall != first.guid
                || link.slot > 1
                || first.initial.kind != crate::kern::Kind::Wall
                || link.level.len() > 200
                || link.fingerprint.len() != 64
                || !link.fingerprint.bytes().all(|v| v.is_ascii_hexdigit())
            {
                return Err("Ungültige IFC-Wandzuordnung.".into());
            }
            for m in &link.members {
                if m.guid.len() != 22
                    || !guids.insert(&m.guid)
                    || !ids.insert(m.initial.id)
                    || m.token.len() > 64
                    || m.guid != link.wall
                        && (!m.initial.kind.is_opening()
                            || m.initial.host != first.initial.id
                            || m.opening.as_ref().is_none_or(|v| v.len() != 22))
                {
                    return Err("Fehlerhafte oder doppelte IFC-Zuordnung.".into());
                }
            }
            crate::kern::validate(&Doc {
                items: link.members.iter().map(|m| m.initial.clone()).collect(),
            })?;
        }
        if !(0.01..=500.).contains(&self.tolerance_mm) {
            return Err("IFC-Toleranz zwischen 0,01 und 500 mm wählen.".into());
        }
        if self.properties.len() > 32
            || self
                .properties
                .iter()
                .any(|v| v.is_empty() || v.len() > 256 || v.chars().any(char::is_control))
        {
            return Err("Ungültige IFC-Eigenschaftsliste.".into());
        }
        for src in self.sources.iter().flatten() {
            if src.path.is_empty()
                || src.path.len() > 4096
                || src.path.chars().any(char::is_control)
                || src.fingerprint.len() != 64
                || !src.fingerprint.bytes().all(|c| c.is_ascii_hexdigit())
                || !EINHEITEN.contains(&src.unit.as_str())
            {
                return Err("Ungültiger IFC-Dateiverweis.".into());
            }
            src.alignment.validate()?;
        }
        Ok(())
    }
    fn alignment(&self, i: usize) -> Alignment {
        self.sources[i]
            .as_ref()
            .map_or_else(Default::default, |s| s.alignment.clone())
    }
}

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    base: Option<(Doc, Book)>,
    settings: References,
    error: String,
    models: [Option<Model>; 2],
    rows: Vec<Row>,
    job: Option<Job>,
    demo: bool,
    hint: String,
    selection: String,
    tab: usize,
    slot: usize,
    search: String,
    view: View,
    image: Option<ImageCache>,
    discard: bool,
    transfer: Option<uebernahme::Choice>,
    /// Vorgemerktes Achsraster als Quelle und Nummer (BIM-33).
    achsraster: Option<(usize, usize)>,
    /// Auswahl unter „Bauteile“ (IFC-10).
    fachwahl: fachbauteile::Auswahl,
    /// Zuletzt geöffnete Dateien, auch nach dem Schließen.
    fachquellen: [Option<Arc<crate::ifc_fach::Quelle>>; 2],
    issue: bcf::Form,
    pruefung: crate::ids::Pruefung,
    /// GlobalId des Bauteils, das im Grundriss gezeigt werden soll.
    sprung: Option<String>,
}
struct Job {
    slot: usize,
    path: Option<String>,
    rx: mpsc::Receiver<Result<Model, String>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[derive(Clone, PartialEq)]
struct View {
    yaw: f64,
    pitch: f64,
    zoom: f64,
    pan: Vec2,
    flat: bool,
    layer: usize,
    filter: u8,
    solo: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: -0.65,
            pitch: 0.68,
            zoom: 1.,
            pan: Vec2::ZERO,
            flat: false,
            layer: 0,
            filter: 0,
            solo: false,
        }
    }
}
struct ImageCache {
    view: View,
    selected: String,
    size: [usize; 2],
    texture: TextureHandle,
    pixels: Vec<u32>,
    ids: Vec<String>,
}
fn load_path(file: &str, stop: &AtomicBool) -> Result<Model, String> {
    let path = Path::new(file);
    if !path.is_absolute()
        || file.starts_with("\\\\")
        || file.starts_with("//")
        || !file.to_lowercase().ends_with(".ifc")
    {
        return Err("Eine lokale IFC-Datei auswählen.".into());
    }
    let file = std::fs::File::open(path)
        .map_err(|_| "Quelle nicht erreichbar. Eigenes Modell bleibt verfügbar.")?;
    let mut bytes = Vec::new();
    file.take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Datei konnte nicht vollständig gelesen werden.")?;
    modell::read(bytes, stop)
}
fn sample_bytes() -> [Vec<u8>; 2] {
    let a = include_bytes!("../Test/IFC-02/01-Raum-m.ifc").to_vec();
    let b = include_str!("../Test/IFC-02/03-Raum-mm-gedreht.ifc")
        .replace("3000.,3900.,0.", "3000.,3820.,0.")
        .replace(
            "#43=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,200.,3600.)",
            "#43=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,310.,3600.)",
        )
        .replace("5900.,2000.,0.", "3950.,2000.,0.")
        .replace("0000000000000000000057", "0000000000000000000157")
        .replace("Ostwand", "Trennwand")
        .replace("#42,#46,$,.NOTDEFINED.", "#42,#46,$,.SOLIDWALL.")
        .replace(
            "#47=IFCWALL",
            concat!(
                "#201=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('R60'),$);\n",
                "#202=IFCPROPERTYSET('0000000000000000000202',$,'Pset_WallCommon',$,(#201));\n",
                "#203=IFCRELDEFINESBYPROPERTIES('0000000000000000000203',$,$,$,(#47),#202);\n",
                "#47=IFCWALL"
            ),
        );
    [a, b.into_bytes()]
}
fn sample_alignment() -> Alignment {
    Alignment {
        local: [[10., 20., 0.], [14.8, 23.6, 0.], [7.6, 23.2, 0.]],
        project: [[0., 0., 0.], [6., 0., 0.], [0.003, 4.004, 0.]],
        ..Default::default()
    }
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && !self.demo
            && (self.transfer.is_some()
                || self.achsraster.is_some()
                || self.fachwahl.auftrag().is_some()
                || self.issue.pending()
                || self
                    .base
                    .as_ref()
                    .is_some_and(|(_, b)| b.references != self.settings))
    }
    fn refresh(&mut self) {
        self.transfer = None;
        self.achsraster = None;
        self.fachwahl.leeren();
        self.image = None;
        self.rows = match &self.models {
            [Some(a), Some(b)] => compare(a, b, &self.settings),
            _ => vec![],
        };
        if !self
            .models
            .iter()
            .flatten()
            .any(|m| m.records.contains_key(&self.selection))
        {
            self.selection = self
                .rows
                .first()
                .map_or_else(String::new, |r| r.guid.clone());
            self.view.solo = false;
        }
    }
    fn run(
        &mut self,
        slot: usize,
        path: Option<String>,
        task: impl FnOnce(&AtomicBool) -> Result<Model, String> + Send + 'static,
    ) {
        self.error.clear();
        self.hint.clear();
        let stop = Arc::new(AtomicBool::new(false));
        let worker = stop.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(&worker)))
                .unwrap_or_else(|_| Err("Auswertung der Referenz abgebrochen.".into()));
            let _ = tx.send(result);
        });
        self.job = Some(Job {
            slot,
            path,
            rx,
            stop,
        });
    }
    fn own(&mut self) {
        let Some((d, b)) = self.base.clone() else {
            return;
        };
        self.run(0, None, move |stop| {
            modell::read(crate::ifc::write(&d, &b, &b.meta)?.into_bytes(), stop)
        });
    }
    fn load(&mut self, slot: usize, path: String) {
        self.run(slot, Some(path.clone()), move |stop| load_path(&path, stop));
    }
    fn poll(&mut self, c: &Context) {
        let Some(job) = self.job.as_ref() else { return };
        let reply = match job.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(100));
                return;
            }
            _ => Err("IFC-Auswertung unterbrochen.".into()),
        };
        let job = self.job.take().unwrap();
        let i = job.slot;
        match reply {
            Err(why) => {
                self.error = why;
            }
            Ok(model) => {
                let old = self.settings.sources[i].as_ref();
                let new = job.path.as_ref().map(|path| {
                    let mut alignment = Alignment::default();
                    if let Some(old) =
                        old.filter(|s| &s.path == path || s.fingerprint == model.fingerprint)
                    {
                        alignment = old.alignment.clone();
                        if old.fingerprint != model.fingerprint {
                            self.hint =
                                "Dateistand geändert. Lage und Prüfpunkt erneut kontrollieren."
                                    .into();
                        }
                    }
                    Source {
                        path: path.clone(),
                        unit: model.unit.clone(),
                        fingerprint: model.fingerprint.clone(),
                        alignment,
                    }
                });
                self.settings.sources[i] = new;
                self.models[i] = Some(model);
                self.view = View::default();
                self.slot = if i == 0 && self.settings.sources[0].is_none() {
                    1
                } else {
                    i
                };
                self.refresh();
                if self.models.iter().all(Option::is_some) {
                    self.tab = 1;
                }
            }
        }
    }
    fn sample(&mut self) -> Result<(), String> {
        let [a, b] = sample_bytes();
        let stop = AtomicBool::new(false);
        let models = [modell::read(a, &stop)?, modell::read(b, &stop)?];
        let mut settings = References::default();
        for (ix, m) in models.iter().enumerate() {
            let mut alignment = if ix == 0 {
                Alignment::default()
            } else {
                sample_alignment()
            };
            alignment.register()?;
            settings.sources[ix] = Some(Source {
                path: if ix == 0 { "Raum A.ifc" } else { "Raum B.ifc" }.to_owned(),
                unit: m.unit.clone(),
                fingerprint: m.fingerprint.clone(),
                alignment,
            });
        }
        self.job = None;
        self.models = models.map(Some);
        self.demo = true;
        self.settings = settings;
        self.view = View::default();
        self.slot = 1;
        self.tab = 1;
        self.error.clear();
        self.hint.clear();
        self.selection = "0000000000000000000037".into();
        self.refresh();
        Ok(())
    }
}
impl Plan {
    pub fn open_references(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.group.previewing() {
            self.note("Zuerst die laufende Bearbeitung abschließen.", true);
            return;
        }
        *self.references = Editor {
            open: true,
            base: Some((self.doc.clone(), self.book.clone())),
            settings: self.book.references.clone(),
            tab: std::mem::take(&mut self.references.tab),
            pruefung: std::mem::take(&mut self.references.pruefung),
            fachquellen: std::mem::take(&mut self.references.fachquellen),
            ..Default::default()
        };
        if self.book.references.sources[0].is_none() && !self.doc.items.is_empty() {
            self.references.own();
        }
    }
    pub fn sample_references(&mut self) {
        self.open_references();
        if self.references.open {
            if let Err(e) = self.references.sample() {
                self.references.error = e;
            }
        }
    }
    fn finish_references(&mut self, e: &Editor) -> Result<(), String> {
        if !e
            .base
            .as_ref()
            .is_some_and(|(d, b)| d == &self.doc && b == &self.book)
        {
            return Err("Das Modell wurde geändert. Die Referenzen neu öffnen.".into());
        }
        e.settings.validate()?;
        let mut b = self.book.clone();
        b.references = e.settings.clone();
        if let Some(a) = e.fachwahl.auftrag().filter(|_| !e.demo) {
            // IFC-10: Bauteile und Verweis in einem Schritt.
            if e.transfer.is_some() || e.achsraster.is_some() {
                return Err("Bauteile, Wand und Achsraster nacheinander übernehmen.".into());
            }
            let f = e.fachanwenden(&a, &self.doc, &b)?;
            self.try_commit_all(f.doc, f.book, false)?;
            self.fit = true;
            self.note(format!("{}. Strg+Z nimmt es zurück.", f.text), false);
            return Ok(());
        }
        if let Some(a) = e.achsauftrag()?.filter(|_| !e.demo) {
            // BIM-33: Raster und Verweis in einem Schritt.
            if e.transfer.is_some() {
                return Err("Achsraster und Wand nacheinander übernehmen.".into());
            }
            let x = a.anwenden(&self.doc, &b)?;
            self.try_commit_all(x.doc, x.book, false)?;
            self.fit = true;
            self.note(format!("{}. Strg+Z nimmt es zurück.", x.text), false);
            return Ok(());
        }
        if let Some(choice) = &e.transfer {
            if e.demo || choice.guid != e.selection || choice.slot != e.slot {
                return Err("Wand erneut auswählen und prüfen.".into());
            }
            let v = e.proposed(choice)?;
            b.references.links = v.links;
            b.references.validate()?;
            b.sync(&v.d);
            self.try_commit_all(v.d, b, true)?;
            self.tool(Tool::Select);
            self.select(Some(v.id));
            self.fit = true;
            self.out.local = None;
            self.out.last_folder.clear();
            self.note(
                if choice.keep {
                    "Lokale Ausnahme im Projekt vermerkt."
                } else {
                    "IFC-Wand mit ihren Öffnungen übernommen. Strg+Z nimmt die Gruppe zurück."
                },
                false,
            );
            return Ok(());
        }
        self.try_commit_all(self.doc.clone(), b, false)?;
        self.note("Referenzlagen im Projekt übernommen.", false);
        Ok(())
    }
    /// Schließt den Dialog. Die IDS mit Filter und Auswahl bleibt für die
    /// Rückkehr aus dem Grundriss erhalten, die geladenen Modelle nicht.
    fn close_references(&mut self, e: Box<Editor>) {
        *self.references = Editor {
            tab: if e.tab == 5 { 5 } else { 0 },
            fachquellen: e.fachquellen_behalten(),
            pruefung: e.pruefung,
            ..Default::default()
        };
    }
    pub fn references_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.references);
        let mut close = false;
        let mut save = false;
        e.poll(c);
        let size = crate::bereich::innen(c, eframe::egui::Id::new("ifc_referenzen"), vec2(676., 370.));
        let was_discard = e.discard;
        let response = crate::bereich::show(c, eframe::egui::Id::new("ifc_referenzen"), |ui| e.body(ui, size, &mut close, &mut save));
        if save {
            match self.finish_references(&e) {
                Ok(()) => return self.close_references(e),
                Err(why) => e.error = why,
            }
        }
        if let Some(guid) = e.sprung.take() {
            if e.pending() {
                e.error = "Vor dem Sprung in den Grundriss die Änderungen an den Referenzen übernehmen oder verwerfen.".into();
            } else {
                match self.zeige_ifc_bauteil(&guid) {
                    Ok(()) => return self.close_references(e),
                    Err(why) => e.error = why,
                }
            }
        }
        if close && was_discard {
            return self.close_references(e);
        }
        if close || response.should_close() {
            if !e.pending() {
                return self.close_references(e);
            }
            e.discard = true;
        }
        self.references = e;
    }
}
