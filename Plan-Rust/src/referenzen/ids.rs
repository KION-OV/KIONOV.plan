//! Einfaches IDS-Profil im Projekt und Reiter „IDS“ der IFC-Referenzen.
//!
//! Im Projekt stehen nur Pflichtwerte einer Klasse. Geprüft wird jede IDS mit
//! `crate::ids`. Was dort nicht unterstützt ist, erscheint in der Liste.
use super::{
    austausch::{escape as esc, parse, Node},
    *,
};
use crate::ids::Aktion;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Need {
    set: String,
    name: String,
    data_type: String,
    value: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rule {
    name: String,
    class: String,
    version: String,
    required: bool,
    needs: Vec<Need>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Trial {
    version: String,
    unit: usize,
    notes: String,
    values: [String; 10],
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Requirements {
    rules: Vec<Rule>,
    trials: [Trial; 2],
}
impl Requirements {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.rules.len() > 32 {
            return Err("Höchstens 32 IDS-Spezifikationen.".into());
        }
        for r in &self.rules {
            if r.name.trim().is_empty()
                || r.name.len() > 256
                || r.class.len() > 96
                || !r.class.starts_with("IFC")
                || !r
                    .class
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                || r.version.trim().is_empty()
                || r.version.len() > 128
                || r.version
                    .split_whitespace()
                    .any(|v| !matches!(v, "IFC2X3" | "IFC4" | "IFC4X3_ADD2"))
                || r.needs.is_empty()
                || r.needs.len() > 64
            {
                return Err("Ungültige IDS-Klasse, Version oder Anforderungsliste.".into());
            }
            for n in &r.needs {
                if n.set.trim().is_empty()
                    || n.name.trim().is_empty()
                    || n.set.len() + n.name.len() > 255
                    || n.data_type.len() > 128
                    || n.value.as_ref().is_some_and(|s| s.len() > 1024)
                {
                    return Err("Ungültige IDS-Eigenschaft.".into());
                }
            }
        }
        if self.trials.iter().any(|t| {
            t.version.len() > 256
                || t.unit > 1
                || t.notes.len() > 4096
                || t.values.iter().any(|s| s.len() > 64)
        }) {
            return Err("Ungültiges Prüfprotokoll.".into());
        }
        Ok(())
    }
}
fn profile(wall: bool) -> Vec<Rule> {
    let (name, class, set, fields) = if wall {
        (
            "Übergabe Wand",
            "IFCWALL",
            "Pset_WallCommon",
            vec![
                ("Reference", "IFCIDENTIFIER"),
                ("FireRating", "IFCLABEL"),
                ("IsExternal", "IFCBOOLEAN"),
                ("LoadBearing", "IFCBOOLEAN"),
                ("ThermalTransmittance", "IFCTHERMALTRANSMITTANCEMEASURE"),
            ],
        )
    } else {
        (
            "Fensterliste",
            "IFCWINDOW",
            "KIONOV",
            vec![
                ("Width", "IFCLENGTHMEASURE"),
                ("Height", "IFCLENGTHMEASURE"),
                ("SillHeight", "IFCLENGTHMEASURE"),
            ],
        )
    };
    vec![Rule {
        name: name.into(),
        class: class.into(),
        version: "IFC4".into(),
        required: true,
        needs: fields
            .into_iter()
            .map(|(key, ty)| Need {
                set: set.into(),
                name: key.into(),
                data_type: ty.into(),
                value: None,
            })
            .collect(),
    }]
}
fn simple(n: &Node) -> Result<String, String> {
    if n.children.len() != 1
        || n.children[0].name != "simpleValue"
        || !n.children[0].children.is_empty()
    {
        return Err("Nur einzelne IDS-simpleValue-Angaben unterstützt.".into());
    }
    Ok(n.children[0].value.trim().to_owned())
}
fn read(raw: &[u8]) -> Result<Vec<Rule>, String> {
    let root = parse(raw)?;
    if root.name != "ids"
        || root
            .children
            .iter()
            .filter(|n| n.name == "specifications")
            .count()
            != 1
    {
        return Err("Keine IDS-Spezifikationsliste.".into());
    }
    let mut list = vec![];
    for spec in &root.required("specifications")?.children {
        if spec.name != "specification" || spec.children.len() != 2 {
            return Err("IDS-Spezifikation außerhalb des unterstützten Profils.".into());
        }
        let a = spec.required("applicability")?;
        if a.children.len() != 1
            || a.required("entity")?.children.len() != 1
            || !matches!(a.attr("minOccurs").as_str(), "" | "0" | "1")
            || !matches!(a.attr("maxOccurs").as_str(), "" | "unbounded")
        {
            return Err(
                "Nur eine IFC-Klasse mit maximal unbegrenzter Anzahl je IDS-Regel unterstützt."
                    .into(),
            );
        }
        let class = simple(a.required("entity")?.required("name")?)?;
        let mut r = Rule {
            name: spec.attr("name"),
            class,
            version: spec.attr("ifcVersion"),
            required: a.attr("minOccurs") != "0",
            needs: vec![],
        };
        for p in &spec.required("requirements")?.children {
            if p.name != "property"
                || !matches!(p.attr("cardinality").as_str(), "" | "required")
                || p.children.len() != 2 + usize::from(p.first("value").is_some())
            {
                return Err(
                    "Nur verpflichtende Einzelwerte aus Eigenschaftssätzen unterstützt.".into(),
                );
            }
            r.needs.push(Need {
                set: simple(p.required("propertySet")?)?,
                name: simple(p.required("baseName")?)?,
                data_type: p.attr("dataType"),
                value: p.first("value").map(simple).transpose()?,
            });
        }
        list.push(r);
    }
    if list.is_empty() {
        return Err("Die IDS-Datei enthält keine Anforderungen.".into());
    }
    Requirements {
        rules: list.clone(),
        ..Default::default()
    }
    .validate()?;
    Ok(list)
}
fn write(rules: &[Rule]) -> String {
    let mut text = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><ids:ids xmlns:ids="http://standards.buildingsmart.org/IDS"><ids:info><ids:title>KIONOV CAD</ids:title></ids:info><ids:specifications>"#,
    );
    let value = |key: &str, v: &str| {
        format!(
            "<ids:{key}><ids:simpleValue>{}</ids:simpleValue></ids:{key}>",
            esc(v)
        )
    };
    for r in rules {
        text.push_str(&format!(r#"<ids:specification name="{}" ifcVersion="{}"><ids:applicability minOccurs="{}" maxOccurs="unbounded"><ids:entity>{}</ids:entity></ids:applicability><ids:requirements>"#,
            esc(&r.name),esc(&r.version),u8::from(r.required),value("name",&r.class)));
        for n in &r.needs {
            let ty = if n.data_type.is_empty() {
                String::new()
            } else {
                format!(r#" dataType="{}""#, esc(&n.data_type))
            };
            text.push_str(&format!(
                r#"<ids:property cardinality="required"{ty}>{}{}{}</ids:property>"#,
                value("propertySet", &n.set),
                value("baseName", &n.name),
                n.value
                    .as_ref()
                    .map_or_else(String::new, |v| value("value", v))
            ));
        }
        text.push_str("</ids:requirements></ids:specification>");
    }
    text.push_str("</ids:specifications></ids:ids>");
    text
}
const MEASURES: [(&str, f64); 10] = [
    ("Süd · Länge", 6000.),
    ("Süd · Stärke", 200.),
    ("Süd · Höhe", 2800.),
    ("West · Länge", 3600.),
    ("Platte · Tiefe", 4000.),
    ("Platte · Stärke", 180.),
    ("Fenster · Breite", 1600.),
    ("Fenster · Höhe", 1300.),
    ("Brüstung", 900.),
    ("Raum · Lichtmaß X", 5600.),
];

#[cfg(test)]
mod tests;
fn trial_ui(ui: &mut Ui, trial: &mut Trial, tol: f64) {
    ui.label(txt(
        "Prüfkörper 01-Raum-m.ifc aus Test/IFC-02. Werte aus der Gegenanwendung hier erfassen.",
    ));
    ui.add(
        TextEdit::singleline(&mut trial.version)
            .hint_text("Programmversion")
            .char_limit(64),
    );
    ui.horizontal(|ui| {
        ui.label(txt("Abgelesen in"));
        ui.selectable_value(&mut trial.unit, 0, "mm");
        ui.selectable_value(&mut trial.unit, 1, "m");
    });
    let mut count = 0;
    let mut errors = 0;
    for (i, (label, goal)) in MEASURES.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(vec2(124., 21.), Label::new(txt(*label)));
            ui.label(txt(format!("{goal:.0} mm")));
            ui.add(
                TextEdit::singleline(&mut trial.values[i])
                    .hint_text("offen")
                    .desired_width(57.)
                    .char_limit(16),
            );
            if let Ok(v) = trial.values[i].replace(',', ".").parse::<f64>() {
                if v.is_finite() && v > 0. {
                    count += 1;
                    let delta = v * if trial.unit == 0 { 1. } else { 1000. } - goal;
                    if delta.abs() > tol {
                        errors += 1
                    }
                    ui.label(txt(format!("{delta:+.1}")).color(if delta.abs() > tol {
                        RED
                    } else {
                        TEAL
                    }));
                }
            }
        });
    }
    ui.add(
        TextEdit::multiline(&mut trial.notes)
            .desired_rows(2)
            .hint_text("Importeinstellungen und lokaler Nachweis")
            .char_limit(1000),
    );
    let step = if count < 10 || trial.version.trim().is_empty() || trial.notes.trim().is_empty() {
        "Gegenprobe offen"
    } else {
        "Manuell erfasst"
    };
    ui.label(
        bold(format!("{step} · {count}/10 · {errors} Abweichungen"), 12.).color(
            if step.ends_with("offen") || errors > 0 {
                RED
            } else {
                TEAL
            },
        ),
    );
}
/// Datei wählen und höchstens so viel lesen, wie der IDS-Leser annimmt.
fn waehlen() -> Option<Result<(String, Vec<u8>), String>> {
    let path = rfd::FileDialog::new()
        .add_filter("IDS", &["ids"])
        .pick_file()?;
    if path.to_string_lossy().starts_with("\\\\") {
        return Some(Err("Eine lokale IDS-Datei wählen.".into()));
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut raw = vec![];
    let gelesen =
        std::fs::File::open(path).and_then(|f| f.take(2 * 1024 * 1024 + 1).read_to_end(&mut raw));
    Some(match gelesen {
        Ok(_) => Ok((name, raw)),
        Err(_) => Err("Die IDS-Datei konnte nicht gelesen werden.".into()),
    })
}
impl Editor {
    /// Lädt eine IDS in die Prüfung. Passt sie in das einfache Profil, wird sie
    /// zusätzlich als Vereinbarung für das Projekt vorgemerkt.
    fn ids_laden(&mut self, name: &str, raw: &[u8]) -> Result<(), String> {
        self.pruefung.laden(name, raw)?;
        self.error.clear();
        self.hint.clear();
        match read(raw) {
            Ok(rules) => self.settings.requirements.rules = rules,
            Err(_) => {
                self.hint = "Diese IDS gilt für die laufende Sitzung. Das Projekt speichert nur einfache Pflichtwerte je Klasse.".into();
            }
        }
        Ok(())
    }
    fn ids_vorlage(&mut self, name: &str, wall: bool) {
        if let Err(e) = self.ids_laden(name, write(&profile(wall)).as_bytes()) {
            self.error = e;
        }
    }
    fn ids_sichern(&mut self) {
        let rules = &self.settings.requirements.rules;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("IDS", &["ids"])
            .set_file_name("Anforderungen.ids")
            .save_file()
        else {
            return;
        };
        if path.to_string_lossy().starts_with("\\\\") {
            self.error = "Lokalen Zielordner wählen.".into();
        } else if let Err(e) = crate::dateien::publish(&path, write(rules).as_bytes(), |bytes| {
            if read(bytes)? != *rules {
                return Err("IDS-Rückprüfung fehlgeschlagen.".into());
            }
            Ok(())
        }) {
            self.error = e
        } else {
            self.hint = "IDS lokal gespeichert und zurückgelesen.".into();
            self.error.clear();
        }
    }
    pub(super) fn ids_ui(&mut self, ui: &mut Ui) {
        if !self.pruefung.geladen() && !self.settings.requirements.rules.is_empty() {
            let raw = write(&self.settings.requirements.rules);
            if let Err(e) = self.pruefung.laden("Im Projekt vereinbart", raw.as_bytes()) {
                self.error = e;
            }
        }
        ui.label(bold("Anforderungen nach IDS 1.0", 14.));
        ui.horizontal_wrapped(|ui| {
            if ui.button("IDS laden …").clicked() {
                match waehlen() {
                    None => {}
                    Some(Err(e)) => self.error = e,
                    Some(Ok((name, raw))) => {
                        if let Err(e) = self.ids_laden(&name, &raw) {
                            self.error = e;
                        }
                    }
                }
            }
            if ui.button("Wandübergabe").clicked() {
                self.ids_vorlage("Wandübergabe", true);
            }
            if ui.button("Fensterliste").clicked() {
                self.ids_vorlage("Fensterliste", false);
            }
            if ui
                .add_enabled(
                    !self.settings.requirements.rules.is_empty(),
                    Button::new("Profil sichern …"),
                )
                .on_hover_text("Speichert die im Projekt vereinbarten Pflichtwerte als IDS-Datei.")
                .clicked()
            {
                self.ids_sichern();
            }
        });
        // Nach dem Laden des eigenen Modells steht die Auswahl schon auf B. Zum
        // Prüfen gilt die Quelle, die tatsächlich geladen ist.
        let mut slot = self.slot;
        if self.models[slot].is_none() && self.models[1 - slot].is_some() {
            slot = 1 - slot;
        }
        ui.horizontal(|ui| {
            for (i, name) in ["Quelle A", "Quelle B"].into_iter().enumerate() {
                let geladen = self.models[i].is_some();
                if ui
                    .add_enabled(geladen, SelectableLabel::new(slot == i && geladen, name))
                    .on_disabled_hover_text("Diese Quelle ist nicht geladen.")
                    .clicked()
                {
                    self.slot = i;
                    slot = i;
                }
            }
            if let Some(m) = &self.models[slot] {
                ui.label(txt(format!("{} · Länge in {}", m.schema, m.unit)));
            }
        });
        let eigenes = slot == 0 && !self.demo && self.settings.sources[0].is_none();
        let quelle = self.models[slot]
            .as_ref()
            .map(|m| (m.fingerprint.as_str(), &m.fakten));
        match self.pruefung.ui(ui, quelle, eigenes) {
            Some(Aktion::Zeigen(guid)) => self.ids_zeigen(slot, guid),
            Some(Aktion::Grundriss(guid)) => self.sprung = Some(guid),
            None => {}
        }
        ui.separator();
        ui.label(bold("Fremdimport · manuelle Gegenprobe", 13.));
        for (i, name) in ["Revit", "Allplan"].into_iter().enumerate() {
            ui.collapsing(name, |ui| {
                trial_ui(
                    ui,
                    &mut self.settings.requirements.trials[i],
                    self.settings.tolerance_mm,
                )
            });
        }
    }
    fn ids_zeigen(&mut self, slot: usize, guid: String) {
        let sichtbar = self.models[slot]
            .as_ref()
            .and_then(|m| m.records.get(&guid))
            .is_some_and(|o| !o.tri.is_empty());
        if sichtbar {
            self.hint.clear();
            self.selection = guid;
            self.view = View {
                solo: true,
                layer: slot + 1,
                ..Default::default()
            };
        } else {
            self.hint = "Dieses Objekt hat in der IFC-Datei keine eigene Geometrie.".into();
        }
    }
}
