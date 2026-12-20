//! Begrenztes IDS-1.0-Profil. Nicht unterstützte Facetten brechen den Import
//! ab, damit keine Anforderung unbemerkt als erfüllt gilt.
use super::{
    austausch::{escape as esc, parse, Node},
    modell::Value,
    *,
};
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
struct Gap {
    guid: String,
    reason: String,
}
fn matches_value(v: &Value, target: &str) -> bool {
    match v {
        Value::Text(s) => {
            s == target
                || s == "T" && target.eq_ignore_ascii_case("true")
                || s == "F" && target.eq_ignore_ascii_case("false")
        }
        Value::Number(x) | Value::Length(x) => target
            .parse::<f64>()
            .is_ok_and(|wanted| (*x - wanted).abs() < 1e-8),
    }
}
fn inspect(model: &Model, rules: &[Rule]) -> (usize, Vec<Gap>) {
    let mut gaps = vec![];
    let mut tests = 0;
    for r in rules {
        if !r
            .version
            .split_whitespace()
            .any(|v| v.eq_ignore_ascii_case(&model.schema))
        {
            gaps.push(Gap {
                guid: String::new(),
                reason: format!(
                    "{} · erwartet {}, geladen {}",
                    r.name, r.version, model.schema
                ),
            });
            continue;
        }
        let mut found = false;
        for (id, o) in model.records.iter().filter(|(_, o)| o.class == r.class) {
            found = true;
            for n in &r.needs {
                tests += 1;
                let key = format!("{}.{}", n.set, n.name);
                let why = match o.attrs.get(&key) {
                    None => Some("fehlt oder ist nicht lesbar".into()),
                    Some(Value::Text(s)) if s.trim().is_empty() => Some("ist leer".into()),
                    Some(_)
                        if !n.data_type.is_empty() && o.types.get(&key) != Some(&n.data_type) =>
                    {
                        Some(format!("erwartet {}", n.data_type))
                    }
                    Some(v) if n.value.as_ref().is_some_and(|goal| !matches_value(v, goal)) => {
                        Some(format!(
                            "{} statt {}",
                            v.label(),
                            n.value.as_deref().unwrap_or_default()
                        ))
                    }
                    _ => None,
                };
                if let Some(reason) = why {
                    gaps.push(Gap {
                        guid: id.clone(),
                        reason: format!("{key} · {reason}"),
                    });
                }
                if gaps.len() >= 5000 {
                    return (tests, gaps);
                }
            }
        }
        if !found && r.required {
            gaps.push(Gap {
                guid: String::new(),
                reason: format!("Klasse {} fehlt.", r.class),
            })
        }
    }
    (tests, gaps)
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
mod tests {
    use super::*;
    #[test]
    fn genau_fuenf_fehlende_einzelwerte_mit_guid_und_ids_rueckweg() {
        let bytes = include_bytes!("../../Test/IFC-02/04-Achsen-verschachtelt.ifc");
        let model = modell::read(bytes.to_vec(), &AtomicBool::new(false)).unwrap();
        let rules = profile(true);
        let roundtrip = read(write(&rules).as_bytes()).unwrap();
        assert_eq!(roundtrip, rules);
        let (tests, gaps) = inspect(&model, &roundtrip);
        assert_eq!(tests, 5);
        assert_eq!(gaps.len(), 5);
        assert!(gaps.iter().all(|g| g.guid == format!("{:022}", 27)));
        assert!(gaps.iter().any(|g| g.reason.contains("FireRating")));
        if std::env::var_os("KIONOV_IFC_BELEGE").is_some() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Koordination");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("Wandprofil.ids"), write(&rules)).unwrap();
        }
    }
    #[test]
    fn fensterprofil_lokale_datei_sprachwechsel_datentyp_und_sollwert() {
        let d = crate::beispiel::haus();
        let mut b = Book::default();
        b.meta.lang = 3;
        let raw = crate::ifc::write(&d, &b, &b.meta).unwrap();
        let m = modell::read(raw.into_bytes(), &AtomicBool::new(false)).unwrap();
        let mut rules = profile(false);
        let (count, errors) = inspect(&m, &rules);
        assert!(count >= 3);
        assert!(
            errors.is_empty(),
            "{:?}",
            errors.iter().map(|g| &g.reason).collect::<Vec<_>>()
        );
        rules[0].needs[0].value = Some("999".into());
        assert!(!inspect(&m, &rules).1.is_empty());
        rules[0].needs[0].value = None;
        rules[0].needs[0].data_type = "IFCBOOLEAN".into();
        assert!(!inspect(&m, &rules).1.is_empty());
    }
    #[test]
    fn nicht_unterstuetzte_facetten_werden_nicht_still_ignoriert() {
        let xml = write(&profile(true));
        assert!(read(
            xml.replace("cardinality=\"required\"", "cardinality=\"optional\"")
                .as_bytes()
        )
        .is_err());
        assert!(read(xml.replace("ids:property ", "ids:material ").as_bytes()).is_err());
        assert!(read(xml.replace("ids:simpleValue", "ids:restriction").as_bytes()).is_err());
        let mut req = Requirements::default();
        req.trials[0].version = "Synthetische Eingabe".into();
        req.trials[0].values[0] = "6000".into();
        assert_eq!(req.trials[1], Trial::default());
        assert_eq!(MEASURES.len(), 10);
    }
}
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
impl Editor {
    pub(super) fn ids_ui(&mut self, ui: &mut Ui) {
        ui.label(bold("IDS 1.0 · Teilumfang", 14.));
        ui.label(txt("Eine Klasse je Regel, Pflichtwerte aus IfcPropertySingleValue, Datentyp und einfacher Sollwert. Längen in Metern."));
        let req = &mut self.settings.requirements;
        ui.horizontal(|ui| {
            if ui.button("Wandübergabe").clicked() {
                req.rules = profile(true)
            }
            if ui.button("Fensterliste").clicked() {
                req.rules = profile(false)
            }
        });
        ui.horizontal(|ui| {
            if ui.button("IDS laden …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("IDS", &["ids"])
                    .pick_file()
                {
                    let load = || -> Result<Vec<Rule>, String> {
                        if path.to_string_lossy().starts_with("\\\\") {
                            return Err("Eine lokale IDS-Datei wählen.".into());
                        }
                        let mut raw = vec![];
                        std::fs::File::open(path)
                            .map_err(|e| e.to_string())?
                            .take(2 * 1024 * 1024 + 1)
                            .read_to_end(&mut raw)
                            .map_err(|e| e.to_string())?;
                        read(&raw)
                    };
                    match load() {
                        Ok(r) => {
                            self.error.clear();
                            req.rules = r;
                        }
                        Err(e) => self.error = e,
                    }
                }
            }
            if ui
                .add_enabled(!req.rules.is_empty(), Button::new("IDS sichern …"))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("IDS", &["ids"])
                    .set_file_name("Anforderungen.ids")
                    .save_file()
                {
                    if path.to_string_lossy().starts_with("\\\\") {
                        self.error = "Lokalen Zielordner wählen.".into();
                    } else if let Err(e) =
                        crate::dateien::publish(&path, write(&req.rules).as_bytes(), |bytes| {
                            if read(bytes)? != req.rules {
                                return Err("IDS-Rückprüfung fehlgeschlagen.".into());
                            }
                            Ok(())
                        })
                    {
                        self.error = e
                    } else {
                        self.hint = "IDS lokal gespeichert und zurückgelesen.".into();
                        self.error.clear();
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.slot, 0, "Quelle A");
            ui.selectable_value(&mut self.slot, 1, "Quelle B");
        });
        if let Some(m) = &self.models[self.slot] {
            ui.label(txt(format!("{}   ·   Länge in {}", m.schema, m.unit)));
            if !req.rules.is_empty() {
                let (n, gaps) = inspect(m, &req.rules);
                ui.label(
                    bold(format!("{n} Prüfungen · {} Hinweise", gaps.len()), 13.)
                        .color(if gaps.is_empty() { TEAL } else { RED }),
                );
                if gaps.len() >= 5000 {
                    ui.label(txt("Teilprüfung. Nach 5000 Hinweisen angehalten.").color(RED));
                }
                ScrollArea::vertical()
                    .id_salt("ids_fehler")
                    .max_height(148.)
                    .show_rows(ui, 38., gaps.len(), |ui, range| {
                        for gap in &gaps[range] {
                            let name = m
                                .records
                                .get(&gap.guid)
                                .map_or("Projekt", |o| o.name.as_str());
                            let label = format!("{name}    {}", gap.reason);
                            if ui
                                .add_sized(
                                    vec2(ui.available_width() - 5., 38.),
                                    Button::new(txt(label)).truncate(),
                                )
                                .on_hover_text(format!("{}   {}", gap.guid, gap.reason))
                                .clicked()
                                && !gap.guid.is_empty()
                            {
                                self.selection = gap.guid.clone();
                                self.view = View {
                                    solo: true,
                                    layer: self.slot + 1,
                                    ..Default::default()
                                };
                            }
                        }
                    });
            }
        } else {
            ui.label(txt("Zum Prüfen eine Quelle laden."));
        }
        ui.separator();
        ui.label(bold("Fremdimport · manuelle Gegenprobe", 13.));
        for (i, name) in ["Revit", "Allplan"].into_iter().enumerate() {
            ui.collapsing(name, |ui| {
                trial_ui(ui, &mut req.trials[i], self.settings.tolerance_mm)
            });
        }
    }
}
