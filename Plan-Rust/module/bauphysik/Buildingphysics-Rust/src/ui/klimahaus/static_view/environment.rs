use super::*;
use kh::environment::{Declaration, Slot};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Products {
    focus: Option<String>,
    original: (String, [String; 6]),
    source: String,
    values: [String; 6],
    error: String,
    filter: String,
}
fn title(x: &Slot, l: Lang) -> String {
    if x.name.is_empty() {
        return x.label(l);
    }
    format!(
        "{} · {}",
        x.product,
        crate::ui::pages::split_layer(&x.name, l)
    )
}
impl Products {
    pub(super) fn pending(&self) -> bool {
        self.focus.is_some() && (self.original.0 != self.source || self.original.1 != self.values)
    }

    pub(super) fn select(&mut self, entry: &Slot, s: &Settings, run: &Run) {
        self.select_plan(entry, s, &run.plan);
    }
    fn select_plan(&mut self, entry: &Slot, s: &Settings, plan: &kh::Plan) {
        self.focus = Some(entry.key.clone());
        self.values = Default::default();
        self.source = s
            .environment
            .get(&entry.key)
            .map(|d| d.source.clone())
            .unwrap_or_default();
        for (i, key) in entry
            .labels()
            .into_iter()
            .chain(entry.moisture())
            .enumerate()
        {
            if let Some(n) = plan.fields.get(&key).and_then(Input::number) {
                self.values[i] = n.to_string().replace('.', ",");
            }
        }
        self.original = (self.source.clone(), self.values.clone());
        self.error.clear();
    }
    fn parse(&self, slot: &Slot, l: Lang) -> anyhow::Result<Declaration> {
        let mut vals = [0.; 6];
        let count = if slot.moisture().is_some() && !self.values[5].trim().is_empty() {
            6
        } else {
            5
        };
        for i in 0..count {
            vals[i] = self.values[i]
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| {
                    anyhow::anyhow!(
                        "{} · {}",
                        l.t("Eingabe prüfen", "Verificare il dato"),
                        labels(l)[i]
                    )
                })?;
        }
        let d = Declaration {
            source: self.source.trim().to_owned(),
            years: vals[0],
            gwp: vals[1],
            gwp_process: vals[2],
            ap: vals[3],
            penrt: vals[4],
            moisture: (count == 6).then_some(vals[5]),
        };
        d.validate()?;
        Ok(d)
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: Settings,
        run: &Run,
    ) -> Option<Settings> {
        self.page_plan(ui, r, l, s, &run.plan)
    }
    pub(super) fn page_plan(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        mut s: Settings,
        plan: &kh::Plan,
    ) -> Option<Settings> {
        let mut seen = BTreeSet::new();
        let unique = plan
            .products
            .iter()
            .filter(|x| seen.insert(&x.key))
            .collect::<Vec<_>>();
        let mut next = None;
        if let Some(entry) = unique
            .iter()
            .copied()
            .find(|x| Some(x.key.as_str()) == self.focus.as_deref())
        {
            panel(ui.painter(), r);
            let mut form = sub(ui, r.shrink(16.), "kh-env-edit");
            ScrollArea::vertical()
                .id_salt(("kh-env", &entry.key))
                .auto_shrink([false, false])
                .show(&mut form, |ui| {
                    if row(
                        ui,
                        "kh-eco-back",
                        "back",
                        if self.pending(){l.t("Entwurf verwerfen und zurück","Scarta modifiche e torna indietro")}else{l.t("Alle Produkte", "Tutti i prodotti")},
                    ) {
                        self.focus = None;
                    }
                    heading(ui, &title(entry,l));
                    text(ui, &entry.key);
                    let hits=plan.products.iter().filter(|v|v.key==entry.key).count();
                    if hits>1{
                        note(ui,&format!("{} {hits}. {}",l.t("Zuordnungen für dieses Produkt","Assegnazioni di questo prodotto"),
                            l.t("Übernehmen oder Entfernen ändert alle zugehörigen Tabellenzeilen.","Applicare o eliminare modifica tutte le righe associate.")),true);
                    }
                    let base = entry.part.unit();
                    text(
                        ui,
                        &format!(
                            "{} · 1 {base} · {}",
                            entry.part.title(l),
                            entry.labels().join("   ")
                        ),
                    );
                    ui.add_space(6.);
                    let copies = unique
                        .iter()
                        .filter(|x| {
                            x.key != entry.key
                                && x.part == entry.part
                                && s.environment.contains_key(&x.key)
                        })
                        .collect::<Vec<_>>();
                    if !copies.is_empty() {
                        ComboBox::from_id_salt("kh-eco-copy")
                            .selected_text(l.t(
                                "Werte aus anderem Produkt übernehmen",
                                "Copia valori da un altro prodotto",
                            ))
                            .width(ui.available_width() - 12.)
                            .show_ui(ui, |ui| {
                                for x in copies {
                                    if ui.selectable_label(false, title(x,l)).clicked() {
                                        let original=std::mem::take(&mut self.original);
                                        self.select_plan(x, &s, plan);
                                        self.original=original;
                                        self.focus = Some(entry.key.clone());
                                    }
                                }
                            });
                    }
                    heading(ui, l.t("Produkt und Quelle", "Prodotto e fonte"));
                    let w = ui.available_width() - 12.;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.source)
                            .desired_width(w)
                            .char_limit(256)
                            .hint_text(l.t(
                                "EPD, Produktdatenblatt oder Materialdatenbank",
                                "EPD, scheda o banca dati materiali",
                            )),
                    );
                    ui.add_space(9.);
                    let units = [
                        l.t("Jahre", "Anni").to_owned(),
                        format!("kg CO₂e/{base}"),
                        format!("kg CO₂e/{base}"),
                        format!("kg SO₂e/{base}"),
                        format!("MJ/{base}"),
                        "kg/kg".to_owned(),
                    ];
                    for (i, lab) in labels(l).iter().enumerate() {
                        if i == 5 && entry.moisture().is_none() {
                            break;
                        }
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                let w = (ui.available_width() - 267.).max(40.);
                                ui.add_sized(
                                    [w, 30.],
                                    egui::Label::new(
                                        egui::RichText::new(*lab).font(font(13.)).color(DIM),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(*lab);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.values[i])
                                        .char_limit(24)
                                        .desired_width(104.)
                                        .hint_text("–"),
                                );
                                text(ui, &units[i]);
                            })
                        });
                    }
                    ui.add_space(9.);
                    if !self.error.is_empty() {
                        note(ui, &self.error, true);
                    }
                    if action(
                        ui,
                        "kh-eco-apply",
                        l.t("Produktdaten übernehmen", "Applica dati prodotto"),
                        "Check",
                        true,
                    ) {
                        match self.parse(entry, l) {
                            Ok(d) => {
                                for slot in plan.products.iter().filter(|p| p.key == entry.key)
                                {
                                    slot.clear(&mut s);
                                }
                                s.environment.insert(entry.key.clone(), d);
                                next = Some(s.clone());
                                self.focus = None;
                            }
                            Err(e) => self.error = e.to_string(),
                        }
                    }
                    if (s.environment.contains_key(&entry.key) || entry.filled(&plan.fields))
                        && row(
                            ui,
                            "kh-eco-reset",
                            "History",
                            l.t("Zuordnung entfernen", "Elimina associazione"),
                        )
                    {
                        for slot in plan.products.iter().filter(|p| p.key == entry.key) {
                            slot.clear(&mut s);
                        }
                        next = Some(s.clone());
                        self.focus = None;
                    }
                });
        } else {
            let complete = unique.iter().filter(|v| v.filled(&plan.fields)).count();
            let with_source = unique
                .iter()
                .filter(|v| s.environment.contains_key(&v.key))
                .count();
            summary(
                ui,
                &mut r,
                &[
                    (l.t("Produkte", "Prodotti"), unique.len().to_string()),
                    (
                        l.t("Mit Kennwerten", "Con indicatori"),
                        complete.to_string(),
                    ),
                    (l.t("Mit Quelle", "Con fonte"), with_source.to_string()),
                ],
            );
            if unique.is_empty() {
                empty(
                    ui,
                    r,
                    "Layers",
                    l.t("Keine Modellprodukte", "Nessun prodotto nel modello"),
                    l.t(
                        "Bei manueller Hülle die Eingabefelder der Aufbauten verwenden.",
                        "Per l’involucro manuale usare i campi delle stratigrafie.",
                    ),
                );
                return None;
            }
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(boxat(r.left(), r.top(), r.width(), 32.)),
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .desired_width((r.width() - 16.).min(500.))
                            .hint_text(
                                l.t("Produkt oder Bauteil suchen", "Cerca prodotto o elemento"),
                            ),
                    );
                },
            );
            r.min.y += 39.;
            let query = self.filter.trim().to_lowercase();
            let items = unique
                .into_iter()
                .filter(|v| title(v, l).to_lowercase().contains(&query))
                .collect::<Vec<_>>();
            let rows = items
                .iter()
                .map(|x| {
                    let status = if !kh::environment::required(x, &plan.fields) {
                        l.t("Innen", "Interno")
                    } else if s.environment.contains_key(&x.key) {
                        l.t("Mit Quelle", "Con fonte")
                    } else if x.filled(&plan.fields) {
                        l.t("Feldwerte", "Campi")
                    } else {
                        l.t("Offen", "Da inserire")
                    };
                    vec![
                        x.product.clone(),
                        if x.name.is_empty() {
                            x.part.title(l).into()
                        } else {
                            crate::ui::pages::split_layer(&x.name, l).to_owned()
                        },
                        x.part.unit().into(),
                        status.into(),
                    ]
                })
                .collect::<Vec<_>>();
            if let Some(i) = table(
                ui,
                r,
                "kh-env-list",
                &[
                    (l.t("Aufbau", "Elemento"), 0.21),
                    (l.t("Produkt", "Prodotto"), 0.48),
                    (l.t("Basis", "Base"), 0.12),
                    (l.t("Status", "Stato"), 0.19),
                ],
                &rows,
                None,
            ) {
                self.select_plan(items[i], &s, plan);
            }
        }
        next
    }
}
fn labels(l: Lang) -> [&'static str; 6] {
    [
        l.t("Nutzungsdauer", "Vita utile"),
        "GWP",
        l.t("GWP der Prozesse", "GWP processo"),
        "AP",
        "PENRT",
        l.t("Wassergehalt k, optional", "Acqua k, facoltativo"),
    ]
}
