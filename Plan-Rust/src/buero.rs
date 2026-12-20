//! Büroprofile übertragen nur wiederverwendbare Voreinstellungen.
//! Die Projektziele sind dieselben wie im Prüflauf und im Ausgabepaket.
//! Quellenangaben sind redaktionelle Notizen, ohne Zugriff auf ihre Ziele.
use crate::{
    app::{bold, txt, Plan, INK, PAPER, RED, TEAL, WHITE},
    ausgabe::{date_ok, Change, Meta, LANG, SCALES, SIZES},
    detail::Book,
    kern::{Doc, Kind},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::io::Read;
mod befehl;
pub(crate) use befehl::digit as spoken_number;
mod dialog;
mod hilfe;
mod regeln;
mod steuerung;
pub use steuerung::Voice;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Office {
    country: String,
    region: String,
    unit: usize,
    references: [regeln::Source; 2],
}
const UNITS: [&str; 3] = ["mm", "cm", "m"];
const FACTORS: [f64; 3] = [1., 10., 1000.];
fn check(t: &str, n: usize) -> Result<(), String> {
    if t.chars().count() > n || t.chars().any(|c| c.is_control()) {
        Err(format!(
            "Text auf {n} Zeichen ohne Zeilenumbruch begrenzen."
        ))
    } else {
        Ok(())
    }
}
impl Office {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        check(&self.country, 40)?;
        check(&self.region, 64)?;
        if self.unit >= UNITS.len() {
            return Err("Unbekannte Anzeigeeinheit.".into());
        }
        for r in &self.references {
            r.validate()?;
        }
        Ok(())
    }
    pub(crate) fn edit_length(&self, ui: &mut Ui, mm: &mut u32) {
        // Umrechnung nur nach einer wirklichen Bearbeitung. Einheitenwechsel
        // und Öffnen des Dialogs hinterlassen den ganzzahligen Wert unberührt.
        let u = self.unit.min(2);
        let f = FACTORS[u];
        let mut v = *mm as f64 / f;
        let response = ui.add(
            DragValue::new(&mut v)
                .range(0.0..=5000.0 / f)
                .speed(1.0 / f)
                .max_decimals([0, 1, 3][u])
                .suffix(format!(" {}", UNITS[u])),
        );
        if response.changed() && v.is_finite() {
            *mm = (v * f).round().clamp(0., 5000.) as u32;
        }
    }
    fn length(&self, mm: f64) -> String {
        let u = self.unit.min(2);
        let mut s = format!("{:.4}", mm / FACTORS[u]);
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        format!("{} {}", s.replace('.', ","), UNITS[u])
    }
}
// Eine Vorlage enthält weder Projektidentität noch Zeichnungen, Datumsangaben,
// Prüfunterlagen oder Freigaben. Ziele aus einer Datei müssen separat gewählt werden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    schema: u32,
    country: String,
    region: String,
    unit: usize,
    lang: usize,
    author: String,
    scale: u32,
    format: usize,
    door_mm: u32,
    sill_mm: u32,
}
impl Template {
    fn from(d: &Draft) -> Self {
        let m = &d.meta;
        Self {
            schema: 1,
            country: d.office.country.clone(),
            region: d.office.region.clone(),
            unit: d.office.unit,
            lang: m.lang,
            author: m.author.clone(),
            scale: m.scale,
            format: m.format,
            door_mm: m.door_mm,
            sill_mm: m.sill_mm,
        }
    }
    fn read(data: &[u8]) -> Result<Self, String> {
        if data.len() > 8192 {
            return Err("Vorlage größer als 8 KiB.".into());
        }
        let t: Self =
            serde_json::from_slice(data).map_err(|e| format!("Keine Bürovorlage. {e}"))?;
        if t.schema != 1 {
            return Err("Unbekannte Vorlagenversion.".into());
        }
        let mut scratch = Draft::default();
        scratch.transfer(&t, true);
        scratch.validate()?;
        Ok(t)
    }
}
#[derive(Clone, Default, PartialEq)]
struct Draft {
    meta: Meta,
    office: Office,
}
impl Draft {
    fn capture(b: &Book) -> Self {
        Self {
            meta: b.meta.clone(),
            office: b.office.clone(),
        }
    }
    fn validate(&self) -> Result<(), String> {
        self.meta.validate()?;
        self.office.validate()
    }
    fn regional(&mut self, italian: bool) {
        self.office.country = "IT".into();
        self.office.region = "Südtirol / Alto Adige".into();
        self.meta.lang = usize::from(italian);
        self.office.unit = if italian { 1 } else { 0 };
        self.meta.scale = 50;
        self.meta.format = 1;
    }
    fn transfer(&mut self, t: &Template, goals: bool) {
        self.office.country = t.country.clone();
        self.office.region = t.region.clone();
        self.office.unit = t.unit;
        self.meta.lang = t.lang;
        self.meta.author = t.author.clone();
        self.meta.format = t.format;
        self.meta.scale = t.scale;
        if goals {
            self.meta.door_mm = t.door_mm;
            self.meta.sill_mm = t.sill_mm;
        }
    }
    fn differences(&self, after: &Self, it: bool) -> Vec<String> {
        let mut out = vec![];
        let a = &self.meta;
        let b = &after.meta;
        let o = &self.office;
        let n = &after.office;
        let empty = |s: &str| {
            if s.trim().is_empty() {
                "–".to_string()
            } else {
                s.to_owned()
            }
        };
        for (de, ita, x, y) in [
            ("Land", "Paese", empty(&o.country), empty(&n.country)),
            ("Region", "Territorio", empty(&o.region), empty(&n.region)),
            (
                "Einheit",
                "Unità",
                UNITS[o.unit].to_owned(),
                UNITS[n.unit].to_owned(),
            ),
            (
                "Sprache",
                "Lingua",
                LANG[a.lang].to_owned(),
                LANG[b.lang].to_owned(),
            ),
            ("Bearbeitung", "Autore", empty(&a.author), empty(&b.author)),
            ("Plan", "Tavola", empty(&a.code), empty(&b.code)),
            ("Index", "Indice", empty(&a.revision), empty(&b.revision)),
            (
                "Format",
                "Formato",
                SIZES[a.format].to_owned(),
                SIZES[b.format].to_owned(),
            ),
            (
                "Maßstab",
                "Scala",
                format!("1:{}", a.scale),
                format!("1:{}", b.scale),
            ),
            (
                "Türöffnung",
                "Foro porta",
                o.length(a.door_mm as f64),
                o.length(b.door_mm as f64),
            ),
            (
                "Brüstung",
                "Davanzale",
                o.length(a.sill_mm as f64),
                o.length(b.sill_mm as f64),
            ),
        ] {
            if x != y {
                out.push(format!("{}   {x} → {y}", if it { ita } else { de }));
            }
        }
        for i in 0..2 {
            for ((de, ita, x), (_, _, y)) in o.references[i]
                .fields()
                .into_iter()
                .zip(n.references[i].fields())
            {
                if x != y {
                    out.push(format!(
                        "{} · {}   {} → {}",
                        regeln::title(i, it),
                        if it { ita } else { de },
                        empty(x),
                        empty(y)
                    ));
                }
            }
        }
        out
    }
}
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    start: Draft,
    draft: Draft,
    imported: Option<Template>,
    it: bool,
    source: Option<usize>,
    confirm: bool,
    msg: String,
    discard: bool,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open && self.draft != self.start
    }
    fn apply(&self, p: &mut Plan) -> Result<(), String> {
        if !self.confirm || !self.pending() {
            return Err("Änderungen zuerst prüfen.".into());
        }
        if self.start != Draft::capture(&p.book) {
            return Err("Der Planstand hat sich geändert. Vorlage neu öffnen.".into());
        }
        self.draft.validate()?;
        let mut b = p.book.clone();
        b.office = self.draft.office.clone();
        if b.meta != self.draft.meta {
            b.releases.push(Change {
                prior: b.meta.clone(),
                suggested: None,
                result: self.draft.meta.clone(),
                request: "Bürovorlage · Modello di studio".into(),
            });
            if b.releases.len() > 100 {
                b.releases.remove(0);
            }
            b.meta = self.draft.meta.clone();
        }
        p.try_commit_all(p.doc.clone(), b, false)?;
        p.out.last_folder.clear();
        Ok(())
    }
}
impl Plan {
    pub fn open_office(&mut self) {
        if self.office.open {
            return;
        }
        let start = Draft::capture(&self.book);
        self.office = Editor {
            open: true,
            it: start.meta.lang == 1,
            draft: start.clone(),
            start,
            ..Default::default()
        };
    }
    pub fn sample_office(&mut self) {
        self.sample_workshop();
        self.open_office();
        self.office.draft.regional(true);
        self.office.draft.meta.author = "Studio Hof".into();
    }
}
