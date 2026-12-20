//! Lokale Wandaufbauten. Weder Projektpfade noch Wand- oder Geschosskennungen
//! gelangen in die Vorlage. Jede angewendete Version reist im Projekt mit.
use super::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
type R<T> = Result<T, String>;
#[cfg(test)]
mod tests;
const LIMIT: u64 = 128 * 1024;
const FORMAT: &str = "KIONOV.plan/Wandaufbau/1";

pub(super) struct Shelf {
    rows: Vec<Stand>,
    search: String,
    skipped: usize,
}
impl Shelf {
    fn scan(dir: &Path) -> R<Self> {
        let mut rows = Vec::new();
        let mut skipped = 0;
        let mut bytes = 0u64;
        for file in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = file.map_err(|e| e.to_string())?.path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kwand"))
            {
                continue;
            }
            bytes += fs::symlink_metadata(&path).map_or(0, |m| m.len().min(LIMIT));
            if rows.len() + skipped >= 512 || bytes > 8 * 1024 * 1024 {
                return Err(
                    "Für mehr als 512 Wanddateien oder 8 MiB einen Unterordner wählen.".into(),
                );
            }
            match Stand::read(&path) {
                Ok(s) => rows.push(s),
                Err(_) => skipped += 1,
            }
        }
        rows.sort_by(|a, b| {
            a.series
                .cmp(&b.series)
                .then_with(|| b.number().cmp(&a.number()))
        });
        Ok(Self {
            rows,
            search: String::new(),
            skipped,
        })
    }
    fn matches(&self) -> impl Iterator<Item = &Stand> {
        self.rows.iter().filter(|s| {
            let spec = s.assembly.spec();
            let mut keys = format!(
                "{} {} {} {} mm",
                s.name,
                spec.core_name(),
                spec.core,
                spec.total()
            );
            if let Some(e) = spec.library_entry() {
                for m in &e.materials {
                    keys.push(' ');
                    keys.push_str(&m.name)
                }
            }
            let keys = keys.to_lowercase();
            self.search
                .to_lowercase()
                .split_whitespace()
                .all(|w| keys.contains(w))
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stand {
    schema: String,
    series: String,
    name: String,
    assembly: Assembly,
    ancestors: Vec<String>,
    digest: String,
}
impl Stand {
    fn number(&self) -> usize {
        self.ancestors.len() + 1
    }
    fn hash(&self) -> R<String> {
        let data = serde_json::to_vec(&(
            &self.schema,
            &self.series,
            &self.name,
            &self.assembly,
            &self.ancestors,
        ))
        .map_err(|e| e.to_string())?;
        Ok(format!("{:x}", Sha256::digest(data)))
    }
    pub(super) fn check(&self) -> R<()> {
        let hex = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        if self.schema != FORMAT
            || !hex(&self.series)
            || self.name.trim() != self.name
            || self.name.is_empty()
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
            || self.ancestors.len() >= 512
            || self.ancestors.iter().any(|h| !hex(h))
            || self.hash()? != self.digest
        {
            return Err("Ungültige Wandvorlage oder abweichende Prüfsumme.".into());
        }
        self.assembly.validate()
    }
    fn path(&self, dir: &Path) -> PathBuf {
        dir.join(format!(
            "Wand-{}-V{:03}.kwand",
            &self.series[..16],
            self.number()
        ))
    }
    fn read(path: &Path) -> R<Self> {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err("Eine reguläre Wanddatei bis 128 KiB wählen.".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 != meta.len() {
            return Err("Wanddatei hat sich geändert.".into());
        }
        let s: Self = serde_json::from_slice(&bytes).map_err(|_| "Wanddatei nicht lesbar.")?;
        s.check()?;
        Ok(s)
    }
    fn save(&self, dir: &Path) -> R<PathBuf> {
        self.check()?;
        let path = self.path(dir);
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Vorlage zu groß.".into());
        }
        let tmp = dir.join(format!(".{}.tmp", crate::ausgabe::uid()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let result = (|| -> R<()> {
            f.write_all(&bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            drop(f);
            if Self::read(&tmp)? != *self {
                return Err("Prüfung der gespeicherten Wand fehlgeschlagen.".into());
            }
            fs::hard_link(&tmp, &path).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "Diese Version existiert bereits. Neuesten Bürostand öffnen.".to_string()
                } else {
                    format!("Bürostand konnte nicht angelegt werden. {e}")
                }
            })?;
            Ok(())
        })();
        let _ = fs::remove_file(&tmp);
        result?;
        Ok(path)
    }
}
impl Definition {
    fn matches_office(&self, s: &Stand) -> bool {
        self.name == s.name && self.assembly.as_ref() == Some(&s.assembly)
    }
    pub(super) fn office_title(&self) -> String {
        match self.office.as_deref() {
            Some(s) => format!(
                "{} · V{}{}",
                self.name,
                s.number(),
                if self.matches_office(s) {
                    ""
                } else {
                    " · Projektvariante"
                }
            ),
            None => self.name.clone(),
        }
    }
    fn new_release(&self, fork: bool) -> R<Stand> {
        self.validate()?;
        let prev = self.office.as_deref().filter(|_| !fork);
        let (series, ancestors) = if let Some(s) = prev {
            if self.matches_office(s) {
                return Err("Aufbau und Name sind bereits gespeichert.".into());
            }
            let mut list = s.ancestors.clone();
            list.push(s.digest.clone());
            (s.series.clone(), list)
        } else {
            (
                format!("{:x}", Sha256::digest(crate::ausgabe::uid().as_bytes())),
                vec![],
            )
        };
        let mut s = Stand {
            schema: FORMAT.into(),
            series,
            ancestors,
            name: self.name.clone(),
            assembly: self
                .assembly
                .clone()
                .ok_or("Zuerst einen gemeinsamen Aufbau wählen.")?,
            digest: String::new(),
        };
        s.digest = s.hash()?;
        s.check()?;
        Ok(s)
    }
}
impl Edit {
    fn publish(&mut self, dir: &Path, fork: bool) -> R<PathBuf> {
        if self.material_draft.is_some() {
            return Err("Zuerst den Baustoff übernehmen oder verwerfen.".into());
        }
        let s = self.def.new_release(fork)?;
        if let Some(old) = self.def.office.as_deref().filter(|_| !fork) {
            if Stand::read(&old.path(dir)).as_ref() != Ok(old) {
                return Err("Im gewählten Ordner fehlt der identische Vorgänger.".into());
            }
        }
        let path = s.save(dir)?;
        self.def.office = Some(Box::new(s));
        Ok(path)
    }
    fn import(&mut self, s: Stand) -> R<()> {
        if self.material_draft.is_some() {
            return Err("Zuerst den Baustoff übernehmen oder verwerfen.".into());
        }
        s.check()?;
        if let Some(old) = self.def.office.as_deref() {
            if old.series != s.series
                || s.number() <= old.number()
                || !s.ancestors.starts_with(&old.ancestors)
                || s.ancestors.get(old.number() - 1) != Some(&old.digest)
            {
                return Err("Nur neuere Versionen derselben Reihe laden. Für eine andere Reihe einen neuen Typ anlegen.".into());
            }
            if !self.def.matches_office(old) {
                return Err("Der Projektaufbau weicht ab. Als eigene Reihe sichern oder zuerst den Bürostand wiederherstellen.".into());
            }
        }
        if self.def.assembly.is_none() {
            self.bind_assembly(&self.base_spec());
        }
        self.def.name = s.name.clone();
        self.def.mm[0] = s.assembly.mm();
        self.def.assembly = Some(s.assembly.clone());
        self.def.office = Some(Box::new(s));
        self.office_saved = None;
        Ok(())
    }
    pub(super) fn office_ui(&mut self, ui: &mut Ui) {
        let linked = self.def.office.is_some();
        if linked {
            ui.label(bold(self.def.office_title(), 13.).color(TEAL));
        }
        ui.horizontal_wrapped(|ui|{
            if ui.button(if linked{"Version laden …"}else{"Bürotyp öffnen …"}).clicked(){
                if let Some(path)=rfd::FileDialog::new().add_filter("Wandaufbau",&["kwand"]).pick_file(){
                    self.error=Stand::read(&path).and_then(|s|self.import(s)).err().unwrap_or_default();
                }
            }
            if ui.button("Büroordner …").on_hover_text("Lokale Wandaufbauten nach Name, Material und Dicke durchsuchen").clicked(){
                if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                    match Shelf::scan(&dir){
                        Ok(s)=>{self.shelf=Some(s);self.error.clear();}
                        Err(e)=>{self.shelf=None;self.error=e}
                    }
                }
            }
            if self.def.assembly.is_some(){
                let save=ui.button(if linked{"Neue Version …"}else{"Als Bürotyp sichern …"}).on_hover_text("Schichten, zugehörige Materialdaten und Fensterlage in einem lokalen Ordner sichern. Höhe und Tragabsicht bleiben im Projekt.").clicked();
                let fork=linked&&ui.button("Eigene Reihe …").clicked();
                if save||fork {
                    if let Some(dir)=rfd::FileDialog::new().set_title("Ordner für den Wandaufbau").pick_folder(){
                        match self.publish(&dir,fork){
                            Ok(path)=>{self.error.clear(); self.office_saved=Some(path);}
                            Err(e)=>self.error=e
                        }
                    }
                }
            }
        });
        if let Some(shelf) = &mut self.shelf {
            let mut chosen = None;
            let mut close = false;
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut shelf.search)
                        .desired_width((ui.available_width() - 42.).max(60.))
                        .hint_text("Name, Baustoff oder mm"),
                );
                close = ui
                    .button("×")
                    .on_hover_text("Büroordner schließen")
                    .clicked();
            });
            if shelf.skipped > 0 {
                ui.label(txt(format!("{} Dateien nicht lesbar", shelf.skipped)).color(RED));
            }
            let mut found = false;
            ScrollArea::vertical()
                .id_salt("buero-suche")
                .max_height(136.)
                .show(ui, |ui| {
                    for s in shelf.matches() {
                        found = true;
                        let label =
                            format!("{} · V{} · {} mm", s.name, s.number(), fmt(s.assembly.mm()));
                        if ui
                            .selectable_label(false, label)
                            .on_hover_text(format!(
                                "{} · {} mm Kern · {}",
                                s.assembly.spec().core_name(),
                                s.assembly.spec().core,
                                &s.series[..16]
                            ))
                            .clicked()
                        {
                            chosen = Some(s.clone());
                        }
                    }
                });
            if !found {
                ui.label(txt("Keine passenden Wandaufbauten."));
            }
            if let Some(s) = chosen {
                self.error = self.import(s).err().unwrap_or_default();
                close = self.error.is_empty();
            }
            if close {
                self.shelf = None;
            }
        }
        if let Some(path) = &self.office_saved {
            ui.label(txt("Bürodatei gesichert").color(TEAL))
                .on_hover_text(path.display().to_string());
        }
        if let Some(s) = self.def.office.as_deref() {
            let spec = s.assembly.spec();
            ui.label(
                txt(format!(
                    "V{} · {} mm · {}",
                    s.number(),
                    fmt(s.assembly.mm()),
                    spec.core_name()
                ))
                .size(12.)
                .color(SUB),
            )
            .on_hover_text(format!("{}\nSHA-256 {}", s.name, s.digest));
            if !self.def.matches_office(s) && ui.button("Bürostand wiederherstellen").clicked() {
                self.def.name = s.name.clone();
                self.def.mm[0] = s.assembly.mm();
                self.def.assembly = Some(s.assembly.clone());
            }
        }
    }
}
impl TypeBook {
    pub(crate) fn sample_stack(&mut self) {
        if self
            .definitions
            .values()
            .any(|d| d.kind == Kind::Wall && d.name.eq_ignore_ascii_case("Ziegel 25"))
        {
            return;
        }
        let next = self
            .last
            .or_else(|| self.definitions.keys().next_back().copied())
            .unwrap_or_default()
            + 1;
        let mut s = Spec::default();
        s.core = 250.;
        s.set_partition(true);
        s.interior = Some(Box::new(super::stoffe::Interior::example()));
        self.definitions.insert(
            next,
            Definition {
                kind: Kind::Wall,
                name: "Ziegel 25".into(),
                mm: [280., 2800., 0.],
                assembly: Some(Assembly::from_spec(&s)),
                family: None,
                office: None,
            },
        );
        self.last = Some(next);
    }
    pub(crate) fn project_stacks(&self, search: &str) -> Vec<(u32, String, Spec)> {
        self.definitions
            .iter()
            .filter_map(|(&id, def)| {
                let spec = def.assembly.as_ref()?.spec();
                let title = def.office_title();
                let mut keys = format!(
                    "{title} {} {} {} mm",
                    spec.core_name(),
                    spec.core,
                    spec.total()
                );
                if let Some(e) = spec.library_entry() {
                    for m in &e.materials {
                        keys.push(' ');
                        keys.push_str(&m.name)
                    }
                }
                if spec.interior.is_some(){keys.push_str(&format!(" {}",spec.interior_label()));}
                let keys = keys.to_lowercase();
                search
                    .to_lowercase()
                    .split_whitespace()
                    .all(|word| keys.contains(word))
                    .then_some((id, title, spec))
            })
            .collect()
    }
    pub(crate) fn copy_stack(&self, name: &str, spec: &mut Spec) -> R<String> {
        let def = self
            .definitions
            .values()
            .find(|d| d.kind == Kind::Wall && d.name.to_lowercase() == name.to_lowercase())
            .ok_or("Wandtyp im Projekt nicht gefunden. / Tipo di parete non trovato.")?;
        let a = def
            .assembly
            .as_ref()
            .ok_or("Wandtyp ohne Schichten. / Parete senza strati.")?;
        a.validate()?;
        a.write(spec);
        Ok(def.office_title())
    }
}
impl Plan {
    pub(crate) fn open_wall_types(&mut self, source: Option<u32>) {
        if self.proposal.is_some() {
            self.note("Bitte zuerst den Zeichenvorschlag abschließen.", true);
            return;
        }
        let focus = self
            .sel
            .filter(|id| find(&self.doc, *id).is_some_and(|i| i.kind == Kind::Wall));
        let id = source
            .or_else(|| focus.and_then(|id| self.book.types.links.get(&id).map(|l| l.source)));
        let mut edit = Edit::start(&self.doc, &self.book, Kind::Wall, id, focus);
        if id.is_none() {
            for r in &mut edit.rows {
                r.selected = Some(r.item.id) == focus;
            }
        }
        self.types.dialog(Some(edit));
    }
}
