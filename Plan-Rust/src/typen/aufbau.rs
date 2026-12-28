//! Wandtyp und Instanz bleiben mit derselben Bauteilkennung verknüpft.
//! Die unterste Ausnahme schützt den ganzen Aufbau einschließlich der
//! zugehörigen Dicke. Bodenaufbau und individuelle Fenster bleiben getrennt.
use super::*;
use crate::detail::{material::System, Spec};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Assembly {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) catalogue: Option<Box<crate::library::Entry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) interior: Option<Box<super::stoffe::Interior>>,
    material: System,
    wood: bool,
    outside: f32,
    insulation: f32,
    core: f32,
    inside: f32,
    recess: f32,
    gap: f32,
    overlap: f32,
}
impl Assembly {
    pub(super) fn from_spec(s: &Spec) -> Self {
        Self {
            catalogue: s.library_entry().cloned().map(Box::new),
            interior: s.interior.clone(),
            material: s.material(),
            wood: s.wood,
            outside: s.outside,
            inside: s.inside,
            core: s.core,
            insulation: s.insulation,
            recess: s.recess,
            gap: s.gap,
            overlap: s.overlap,
        }
    }
    pub(super) fn write(&self, s: &mut Spec) {
        s.catalogue = self.catalogue.clone();
        s.interior = self.interior.clone();
        s.assign_material(self.material);
        s.wood = self.wood;
        s.outside = self.outside;
        s.insulation = self.insulation;
        s.core = self.core;
        s.inside = self.inside;
        s.recess = self.recess;
        s.gap = self.gap;
        s.overlap = self.overlap;
    }
    pub(super) fn spec(&self) -> Spec {
        let mut s = Spec::default();
        self.write(&mut s);
        s
    }
    pub(super) fn mm(&self) -> f64 {
        self.spec().total() as f64
    }
    pub(super) fn validate(&self) -> Result<(), String> {
        let s = self.spec();
        s.range()?;
        if self.catalogue.is_some() && s.library_entry().is_none() {
            return Err("Materialdaten passen nicht zum Wandaufbau.".into());
        }
        if s.recess + s.frame + 10. > s.total() {
            return Err("Der Fensterrahmen des Typs reicht über die innere Bezugsebene. Einrückung verringern.".into());
        }
        Ok(())
    }
}
impl TypeBook {
    fn effective(&self, id: u32) -> Option<(&Link, &Definition, &Assembly)> {
        let link = self.links.get(&id)?;
        let def = self.definitions.get(&link.source)?;
        Some((link, def, def.assembly.as_ref()?))
    }
    pub(crate) fn typed_wall(&self, id: u32) -> Option<(u32, &str, bool)> {
        let (link, def, _) = self.effective(id)?;
        Some((link.source, &def.name, link.local & 1 != 0))
    }
    pub(crate) fn sync_assemblies(&mut self, walls: &BTreeMap<u32, Spec>) {
        for (&id, link) in &mut self.links {
            if link.local & 1 != 0 {
                continue;
            }
            let Some(a) = self
                .definitions
                .get(&link.source)
                .and_then(|d| d.assembly.as_ref())
            else {
                continue;
            };
            if walls.get(&id).map(Assembly::from_spec).as_ref() != Some(a) {
                link.local |= 1
            }
        }
    }
    pub(crate) fn validate_assemblies(&self, walls: &BTreeMap<u32, Spec>) -> Result<(), String> {
        for (&id, link) in &self.links {
            if link.local & 1 != 0 {
                continue;
            }
            if let Some((_, def, a)) = self.effective(id) {
                if walls.get(&id).map(Assembly::from_spec).as_ref() != Some(a) {
                    return Err(format!(
                        "Wand W-{id:02} weicht ohne lokale Ausnahme vom Aufbau „{}“ ab.",
                        def.name
                    ));
                }
            }
        }
        Ok(())
    }
}
impl Edit {
    pub(super) fn bind_assembly(&mut self, values: &Spec) {
        let a = Assembly::from_spec(values);
        for row in &mut self.rows {
            if row.local & 1 != 0 {
                row.own[0] = mm(&row.item)[0]
            } else if let Some(original) = self.base.1.walls.get(&row.item.id) {
                if Assembly::from_spec(original) != a {
                    row.local |= 1;
                    row.own[0] = mm(&row.item)[0]
                }
            }
        }
        self.def.mm[0] = a.mm();
        self.def.assembly = Some(a);
    }
    pub(super) fn base_spec(&self) -> Spec {
        let preferred = self
            .rows
            .iter()
            .find(|r| Some(r.item.id) == self.focus)
            .or_else(|| self.rows.iter().find(|r| r.selected));
        let stored = preferred.and_then(|r| self.base.1.walls.get(&r.item.id));
        stored
            .cloned()
            .unwrap_or_else(|| Spec::for_wall(self.def.mm[0] as f32))
    }
}

impl Edit {
    pub(super) fn assembly_ui(&mut self, ui: &mut Ui) {
        ui.add_space(3.);
        let mut enabled = self.def.assembly.is_some();
        if self.detail.is_none()&&ui.checkbox(&mut enabled,"Gemeinsamer Wandaufbau").on_hover_text("Schichten, Dämmstoff und Standardlage der Fenster mit dem Typ ändern. Bestehende abweichende Details bleiben lokal.").changed(){
            if enabled{self.bind_assembly(&self.base_spec())}else{self.def.assembly=None;self.def.office=None;self.material_draft=None;self.office_saved=None}
        }
        if self.detail.is_none() {
            self.office_ui(ui);
        }
        let Some(a) = self.def.assembly.as_mut() else {
            return;
        };
        ui.label(txt("Tragschicht").size(12.).color(SUB));
        if !a.spec().partition() {
            ComboBox::from_id_salt("aufbau-material")
                .selected_text(a.material.name())
                .width(ui.available_width() - 5.)
                .show_ui(ui, |ui| {
                    for m in System::ALL {
                        ui.selectable_value(&mut a.material, m, m.name());
                    }
                });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut a.wood, false, "Mineralwolle");
                ui.selectable_value(&mut a.wood, true, "Holzfaser");
            });
        } else {
            let mut kern = a.material;
            ComboBox::from_id_salt("aufbau-material-innen")
                .selected_text(kern.name())
                .width(ui.available_width() - 5.)
                .show_ui(ui, |ui| {
                    for m in System::INNEN {
                        ui.selectable_value(&mut kern, m, m.name());
                    }
                });
            if kern != a.material {
                let mut s = a.spec();
                s.kern_wechseln(kern);
                *a = Assembly::from_spec(&s);
            }
            ui.label(txt("Ohne Dämmung"));
        }
        use crate::library::Library;
        let key = Id::new("kionov.library");
        if ui.button("Bibliothek öffnen …").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("KIONOV.library", &["json"])
                .pick_file()
            {
                match Library::load(&path) {
                    Ok(entries) => {
                        ui.data_mut(|d| d.insert_temp(key, entries));
                        self.error.clear()
                    }
                    Err(e) => self.error = e,
                }
            }
        }
        let entries = ui
            .data(|d| d.get_temp::<Vec<crate::library::Entry>>(key))
            .unwrap_or_else(Library::examples);
        ComboBox::from_id_salt("library-wall")
            .selected_text(
                a.catalogue
                    .as_ref()
                    .map(|e| e.title())
                    .unwrap_or("Aufbau wählen".into()),
            )
            .show_ui(ui, |ui| {
                let id = ui.id().with("material-filter");
                let mut query = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
                if ui
                    .add(TextEdit::singleline(&mut query).hint_text("Aufbau oder Baustoff"))
                    .changed()
                {
                    ui.data_mut(|d| d.insert_temp(id, query.clone()));
                }
                for e in entries
                    .into_iter()
                    .filter(|e| crate::moebel::matches_wall(e, &query))
                {
                    if ui
                        .selectable_label(false, format!("{} · {}", e.title(), e.wall.name))
                        .on_hover_text(&e.wall.source)
                        .clicked()
                    {
                        [a.outside, a.insulation, a.core, a.inside] = e.wall.mm;
                        a.wood = e.materials[1].role == "WOOD_FIBRE";
                        a.material = System::ALL
                            .into_iter()
                            .find(|m| m.code() == e.materials[2].role)
                            .unwrap();
                        a.catalogue = Some(Box::new(e));
                        a.interior = None;
                    }
                }
            });
        if let Some(e) = &a.catalogue {
            ui.label(txt(&e.wall.source).size(12.).color(SUB));
            if let Some(r) = e.wall.r_db {
                ui.label(txt(format!("R bei 500 Hz · {} dB", r[3])).size(12.));
            }
            ui.label(
                txt("Schichtänderungen lösen die Zuordnung.")
                    .size(12.)
                    .color(SUB),
            );
        }
        if self.detail.is_none() {
            super::baustoff::show(ui, &mut self.material_draft, a, &mut self.error);
        }

        let mut partition = a.spec().partition();
        if ui
            .checkbox(&mut partition, "Innenwand · beidseitig verputzt")
            .changed()
        {
            let mut s = a.spec();
            s.set_partition(partition);
            *a = Assembly::from_spec(&s);
        }
        ui.horizontal(|ui| {
            ui.label(
                txt(if partition { "Seite A" } else { "Außen" })
                    .size(12.)
                    .color(SUB),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    txt(if partition { "Seite B" } else { "Innen" })
                        .size(12.)
                        .color(SUB),
                );
            });
        });
        crate::detail_ui::layers(ui, &a.spec());
        ui.label(bold(format!("Gesamtdicke   {} mm", fmt(a.mm())), 14.).color(TEAL));
        if a.material.envelope() {
            ui.label(
                txt("Das Systemvolumen enthält auch Zwischenräume. Materialanteile sind offen.")
                    .size(12.)
                    .color(SUB),
            );
        }
        ui.add_space(3.);
        fn input(ui: &mut Ui, n: usize, value: &mut f32) {
            let (_, name, lo, hi) = crate::detail::FIELDS[n];
            ui.label(txt(name).size(13.));
            ui.add_sized(
                vec2(76., 25.),
                DragValue::new(value)
                    .speed(1.)
                    .range(lo..=hi)
                    .max_decimals(2)
                    .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok())
                    .custom_formatter(|n, _| fmt(n)),
            );
            ui.end_row();
        }
        if partition {
            super::stoffe::interior_ui(ui,&mut a.interior,a.material);
        }
        Grid::new("Wandlagen")
            .num_columns(2)
            .spacing(vec2(9., 5.))
            .show(ui, |ui| {
                if partition {
                    input(ui, 2, &mut a.core);
                    ui.label(txt("Putz je Seite"));
                    ui.add(
                        DragValue::new(&mut a.inside)
                            .range(5.0..=35.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    a.outside = a.inside;
                } else {
                    input(ui, 0, &mut a.outside);
                    input(ui, 1, &mut a.insulation);
                    input(ui, 2, &mut a.core);
                    input(ui, 3, &mut a.inside);
                }
            });
        ui.add_space(6.);
        ui.label(bold("Fensteranschluss in mm", 13.));
        Grid::new("anschluss-mehrere")
            .num_columns(2)
            .spacing(vec2(9., 5.))
            .show(ui, |ui| {
                input(ui, 5, &mut a.recess);
                input(ui, 6, &mut a.gap);
                if !partition {
                    input(ui, 7, &mut a.overlap);
                }
            });
        ui.label(
            txt("Gespeicherte Einzellösungen am Fenster bleiben erhalten.")
                .color(SUB)
                .size(12.),
        );
        if a.spec().library_entry().is_none() {
            a.catalogue = None;
        }
        self.def.mm[0] = a.mm();
    }
}
