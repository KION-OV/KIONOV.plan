use crate::{
    klimahaus::static137::{self as kh, Input, OBJECT, Run, Settings, services},
    model::Lang,
    study::Study,
    ui::{
        pages::{empty, n, opt, summary, table},
        style::*,
    },
};
use egui::{ComboBox, Rect, ScrollArea, Ui};
use std::thread::JoinHandle;
include!("../../fach/job.rs");
mod annual;
mod review;
type State = Forms;
include!("../../fach/jahreswerte.rs");
mod rooms;
use crate::store;
use kh::{Template, issue};
use review::Attachment;
use std::path::PathBuf;
use std::sync::Arc;
mod pending {
    include!("../../fach/owners.rs");
}
mod atria;
mod cladding;
mod district;
mod dormers;
mod economics;
mod environment;
mod formulas;
mod guide;
mod inputs;
mod materials;
mod neighbours;
mod production;
mod products;
mod renewables;
mod shafts;
mod solar;
mod stock;
include!("../../fach/ordner.rs");
mod workbook {
    include!("../../fach/workbook.rs");
}
mod application;
// The standalone overview also compares detached spreadsheets. Hosts only
// provide current study results, never a third-party approval.
mod overview {
    use super::*;
    pub(super) struct Overview(pub Vec<(String, Option<kh::economics::Balance>)>);
    impl Overview {
        pub fn economic_cases(&self) -> Vec<(&str, Option<&kh::economics::Balance>, bool)> {
            self.0
                .iter()
                .map(|(n, b)| (n.as_str(), b.as_ref(), false))
                .collect()
        }
        pub fn problem(&self) -> &str {
            ""
        }
        pub fn working(&self) -> bool {
            false
        }
    }
}

#[derive(Default)]
pub struct Forms {
    plans: crate::plans::Plans,
    rules: review::Drafts,
    application: application::Editor,
    costs: economics::View,
    workbook: workbook::View,
    stamp: String,
    initialized: bool,
    page: usize,
    navigation: Vec<(usize, Rect)>,
    notice: String,
    inputs: inputs::Editor,
    guide: guide::Guide,
    atria: atria::Editor,
    neighbours: neighbours::Editor,
    dormers: dormers::Editor,
    stock: stock::Editor,
    solar: solar::Editor,
    cladding: cladding::Editor,
    district: district::Editor,
    renewables: renewables::Editor,
    production: production::View,
    materials: materials::View,
    claims: products::Editor,
    products: environment::Products,
    inventory: Option<Result<Box<kh::Plan>, String>>,
    inventory_job: Option<(String, Job<Box<kh::Plan>>)>,
}
impl Forms {
    /// Open the original product and water editors, preserving pending edits.
    pub fn nature_section(&mut self, water: Option<usize>) {
        self.initialized = true;
        self.page = if let Some(form) = water.filter(|n| *n < 5) {
            self.guide.water_section(form);
            services::WATER
        } else {
            11
        };
    }
    /// Product factors are inputs. Rebuild the assignment plan after an edit
    /// without requiring an annual calculation for every individual product.
    fn inventory(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        s: &Study,
        t: Arc<Template>,
        settings: Settings,
    ) -> Option<Settings> {
        let l = s.lang;
        if let Some((stamp, job)) = self.inventory_job.take() {
            let mut slot = Some(job);
            match poll(ui, &mut slot) {
                Some(out) if self.stamp == stamp => self.inventory = Some(out),
                Some(_) => {}
                None => self.inventory_job = Some((stamp, slot.take().unwrap())),
            }
        }
        match &self.inventory {
            Some(Ok(plan)) => return self.products.page_plan(ui, r, l, settings, plan),
            Some(Err(message)) => {
                ui.put(r, egui::Label::new(message));
                return None;
            }
            None => {}
        }
        if self.inventory_job.is_none() {
            let p = s.project.clone();
            let i = s.selected;
            match work(move || kh::plan(&t, &p, &p.cases[i], &settings).map(Box::new)) {
                Ok(job) => self.inventory_job = Some((self.stamp.clone(), job)),
                Err(e) => self.inventory = Some(Err(e)),
            }
            ui.ctx().request_repaint();
        }
        ui.put(
            r,
            egui::Label::new(l.t(
                "Produktzuordnung wird geprüft …",
                "Verifica delle assegnazioni in corso …",
            )),
        );
        None
    }
    /// Current section and real hit areas for host keyboard navigation and window tests.
    pub fn navigation(&self) -> (usize, &[(usize, Rect)]) {
        (self.page, &self.navigation)
    }
    pub fn pending(&self, s: &Study) -> bool {
        self.products.pending()
            || self.plans.pending()
            || !self.application.pending(s).is_empty()
            || self.guide.working()
            || !self.guide.owners(s).is_empty()
            || !self.rules.pending(s).0.is_empty()
            || !self.inputs.pending(s).0.is_empty()
            || !self.atria.pending(s).is_empty()
            || !self.neighbours.pending(s).is_empty()
            || !self.neighbours.pending_stairs(s).is_empty()
            || !self.dormers.pending(s).is_empty()
            || !self.stock.pending(s).is_empty()
            || !self.solar.pending(s).is_empty()
            || !self.cladding.pending(s).is_empty()
            || !self.district.pending(s).is_empty()
            || !self.renewables.pending(s).is_empty()
            || !self.claims.pending(s).is_empty()
    }
    fn product_draft(&mut self, ui: &mut Ui, l: Lang, same: bool) {
        if !self.products.pending() {
            return;
        }
        ui.horizontal_wrapped(|ui|{
            if same {
                if ui.button(l.t("Zum offenen Produkt","Torna al prodotto in modifica")).clicked(){self.nature_section(None);}
            }else{
                ui.label(l.t("Offene Produktwerte gehören zum vorherigen Stand. Vorige Variante und Eingaben wiederherstellen oder den Produktentwurf verwerfen.","I dati del prodotto si riferiscono allo stato precedente. Ripristinare la variante e i dati precedenti o scartare la bozza del prodotto."));
            }
            if ui.button(l.t("Produktentwurf verwerfen","Scarta bozza prodotto")).clicked(){self.products=Default::default();}
        });
    }
    /// Drawings and site evidence depend on the open model and remain
    /// available while an optional local workbook is missing or loading.
    pub fn model_pages(&mut self, ui: &mut Ui, s: &Study) -> Option<Settings> {
        self.product_draft(ui, s.lang, false);
        let l = s.lang;
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_value(&mut self.page, 38, l.t("Fachpläne", "Tavole tecniche"))
                .clicked()
            {
                self.initialized = true;
            }
            if ui
                .selectable_value(
                    &mut self.page,
                    39,
                    l.t("Unterlagen und Fotos", "Documenti e foto"),
                )
                .clicked()
            {
                self.initialized = true;
            }
        });
        if !matches!(self.page, 38 | 39) {
            return None;
        }
        let width = ui.available_width().max(884.);
        let height = (ui.clip_rect().bottom() - ui.cursor().top() - 12.).clamp(390., 1200.);
        let pending = self.pending(s);
        ScrollArea::horizontal()
            .id_salt("kh-form")
            .show(ui, |ui| {
                let (_, r) = ui.allocate_space(egui::vec2(width, height));
                self.plans.show(ui, r, s, self.page, pending)
            })
            .inner
    }
    pub fn change_template(&mut self) {
        self.inputs.invalidate();
        if !self.products.pending() {
            self.stamp.clear();
        }
        self.inventory = None;
        self.workbook = Default::default();
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        s: &Study,
        t: Arc<Template>,
        run: Option<&Run>,
        stamp: &str,
        balance: impl Fn(usize) -> Option<kh::economics::Balance>,
    ) -> Option<Settings> {
        let l = s.lang;
        if self.stamp != stamp || self.page != 11 {
            self.product_draft(ui, l, self.stamp == stamp);
        }
        if self.stamp != stamp {
            // A declaration is bound to the exact product revision and input
            // stamp. Never apply or discard it on a variant/template change.
            if self.products.pending() {
                return None;
            }
            self.inputs.invalidate();
            self.guide.bind(s, stamp);
            self.products = Default::default();
            self.inventory = None;
            self.rules.current(s).synchronize(stamp);
            self.stamp = stamp.to_owned();
        }
        let owners = self.guide.owners(s);
        if !owners.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "{} · {owners}",
                    l.t("Offene Eingaben", "Modifiche in sospeso")
                ));
                if let Some(page) = self.guide.draft_page(s)
                    && ui.button(l.t("Zum Entwurf", "Vai alla bozza")).clicked()
                {
                    self.page = page;
                }
            });
        }
        let pages = [
            (38, "Fachpläne", "Tavole tecniche"),
            (39, "Unterlagen und Fotos", "Documenti e foto"),
            (0, "Jahresbilanz", "Bilancio annuale"),
            (1, "Gebäude und Lasten", "Edificio e carichi"),
            (2, "Nature und DLH", "Nature e DPP"),
            (3, "Wirtschaftlichkeit", "Analisi economica"),
            (4, "Monatswerte", "Valori mensili"),
            (8, "Rechenprotokoll", "Registro di calcolo"),
            (37, "Separate Nachrechnung", "Ricalcolo separato"),
            (35, "Antrag und Beilagen", "Domanda e allegati"),
            (36, "Gesamtkosten", "Costi globali"),
            (13, "Anlagen", "Impianti tecnici"),
            (14, "Kosten", "Costi"),
            (15, "Wasser", "Acqua"),
            (16, "Erdreich", "Terreno"),
            (17, "Raumklima", "Clima interno"),
            (18, "Eigenes Klima", "Clima personalizzato"),
            (20, "Hilfsenergie", "Energia ausiliaria"),
            (21, "Automation", "Automazione"),
            (5, "Standort und Nutzung", "Località e uso"),
            (7, "Maße und Bestand", "Misure e stato attuale"),
            (6, "Eingabezellen", "Celle di input"),
            (23, "Lufträume", "Doppi volumi"),
            (24, "Nachbarräume und Schächte", "Adiacenze e vani"),
            (25, "Gauben", "Abbaini"),
            (26, "Bestandsbauteile", "Elementi esistenti"),
            (32, "Hinterlüftung", "Ventilazione facciata"),
            (10, "Anforderungen und Nature", "Requisiti e Nature"),
            (11, "Umweltkennwerte", "Indicatori ambientali"),
            (33, "Materialmengen", "Quantità"),
            (34, "Produktnachweise", "Certificati prodotti"),
            (19, "Haustechnik", "Impianti"),
            (28, "Fernwärme", "Teleriscaldamento"),
            (29, "Erneuerbare", "Rinnovabili"),
            (30, "Solaranlagen", "Impianti solari"),
            (31, "Erzeugung und Licht", "Produzione e luce"),
            (22, "Mobilität", "Mobilità"),
        ];
        self.navigation.clear();
        if !self.initialized || !pages.iter().any(|q| q.0 == self.page) {
            self.initialized = true;
            self.page = 5;
        }
        let groups: &[(&str, &str, &[usize])] = &[
            ("Gebäude", "Edificio", &[5, 7, 23, 24, 25, 26, 32]),
            ("Klima und Nutzung", "Clima e uso", &[17, 18, 15, 16, 22]),
            (
                "Anlagentechnik",
                "Impianti",
                &[13, 19, 20, 21, 28, 29, 30, 31],
            ),
            (
                "Prüfung und Antrag",
                "Verifiche e domanda",
                &[10, 11, 33, 34, 35, 38, 39],
            ),
            ("Kosten", "Costi", &[14, 36, 3]),
            ("Ergebnisse", "Risultati", &[0, 1, 2, 4]),
            ("Rechenblatt", "Foglio", &[6, 8, 37]),
        ];
        ui.horizontal_wrapped(|ui| {
            for &(de, it, ids) in groups {
                let active = ids.contains(&self.page);
                let control = ui.selectable_label(active, l.t(de, it));
                if !active {
                    let rect = control.rect.intersect(ui.clip_rect());
                    self.navigation.extend(ids.iter().map(|&id| (id, rect)));
                }
                if control.clicked() && !active {
                    self.page = ids[0];
                    self.notice.clear();
                }
            }
        });
        let ids = groups.iter().find(|q| q.2.contains(&self.page))?.2;
        ui.horizontal_wrapped(|ui| {
            for &p in ids {
                let Some(&(_, de, it)) = pages.iter().find(|q| q.0 == p) else {
                    continue;
                };
                let control = ui.selectable_value(&mut self.page, p, l.t(de, it));
                self.navigation
                    .push((p, control.rect.intersect(ui.clip_rect())));
                if control.clicked() {
                    self.notice.clear();
                    if p == 24
                        && (!self.neighbours.pending(s).is_empty()
                            || !self.neighbours.pending_stairs(s).is_empty())
                    {
                        self.neighbours.resume(s);
                    }
                }
            }
        });
        if self.page == 37 {
            if ui
                .button(l.t("Zurück zur Dateiauswahl", "Torna alla scelta del file"))
                .clicked()
            {
                self.workbook.back();
            }
            ui.collapsing(l.t("Prüfstatus der Datei", "Controllo del file"), |ui| {
                self.workbook.panel(ui, l);
            });
        }
        let mut next = None;
        let settings = Settings::for_case(&s.project, s.case());
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        let width = ui.available_width().max(884.);
        let height = (ui.clip_rect().bottom() - ui.cursor().top() - 12.).clamp(390., 1200.);
        ScrollArea::horizontal().id_salt("kh-form").show(ui, |ui| {
            let (_, r) = ui.allocate_space(egui::vec2(width, height));
            let focus = match self.page {
                38 | 39 => {
                    let pending = self.pending(s);
                    next = self.plans.show(ui, r, s, self.page, pending);
                    None
                }
                page if services::guided(page) => {
                    next = self.guide.show(ui, r, l, t, run, page, s);
                    None
                }
                11 if run.is_none() => {
                    next = self.inventory(ui, r, s, t, settings.clone());
                    None
                }
                37 => {
                    self.workbook.page(ui, r, l, &t);
                    None
                }
                5..=7 => {
                    next = self
                        .inputs
                        .show(ui, r, l, t, run, settings.clone(), self.page, s);
                    None
                }
                23 => {
                    next = self.atria.page(ui, r, l, s);
                    None
                }
                24 => {
                    next = self.neighbours.page(ui, r, l, s, run);
                    None
                }
                25 => {
                    next = self.dormers.page(ui, r, l, s, run);
                    None
                }
                26 => {
                    next = self.stock.page(ui, r, l, s, run).and_then(|v| v.kh_static);
                    None
                }
                28 => {
                    let mut refresh = false;
                    next = self.district.page(ui, r, l, s, run, &mut refresh);
                    if refresh {
                        self.notice = l
                            .t(
                                "Netzdaten geändert. Neu berechnen.",
                                "Rete modificata. Ricalcolare.",
                            )
                            .into();
                    }
                    None
                }
                29 => {
                    next = self.renewables.page(ui, r, l, s, run);
                    None
                }
                30 => {
                    next = self.solar.page(ui, r, l, s, run);
                    None
                }
                31 => {
                    if let Some((sheet, key)) = self.production.page(ui, l, r, run, &s.case().name)
                    {
                        self.guide.plant_section(sheet, key, l);
                        self.page = services::PLANT;
                    }
                    None
                }
                32 => {
                    next = self.cladding.page(ui, r, l, s, run);
                    None
                }
                _ => {
                    let Some(run) = run else {
                        ui.put(
                            r,
                            egui::Label::new(l.t(
                                "Zuerst das aktuelle Rechenblatt berechnen.",
                                "Calcolare prima il foglio corrente.",
                            )),
                        );
                        return;
                    };
                    match self.page {
                        0..=4 | 8 => {
                            self.results(ui, r, s, &run.result);
                            None
                        }
                        35 => {
                            next = self.application.page(ui, r, l, s, run);
                            None
                        }
                        36 => {
                            if run.result.review.economics.is_none() {
                                ui.put(
                                    r,
                                    egui::Label::new(l.t(
                                        "Kosten ergänzen und neu berechnen.",
                                        "Completare i costi e ricalcolare.",
                                    )),
                                );
                            } else {
                                let cases = overview::Overview(
                                    s.project
                                        .cases
                                        .iter()
                                        .enumerate()
                                        .map(|(i, c)| {
                                            (
                                                c.name.clone(),
                                                if self.costs.comparing() {
                                                    balance(i)
                                                } else {
                                                    None
                                                },
                                            )
                                        })
                                        .collect(),
                                );
                                match self.costs.page(
                                    ui,
                                    l,
                                    r,
                                    s,
                                    run,
                                    &cases,
                                    self.guide.changed(),
                                ) {
                                    Some(economics::Action::Edit(form, row)) => {
                                        self.guide.cost_section(form, row);
                                        self.page = services::BUDGET;
                                    }
                                    Some(economics::Action::Apply(q)) => next = Some(q),
                                    Some(economics::Action::Overview) => {
                                        self.page = services::BUDGET
                                    }
                                    None => {}
                                }
                            }
                            None
                        }
                        11 => {
                            next = self.products.page(ui, r, l, settings.clone(), run);
                            None
                        }
                        33 => match self.materials.page(ui, r, l, run) {
                            Some(materials::Action::Input(key)) => Some(key),
                            Some(materials::Action::Proof(key)) => {
                                self.claims.product(s, &key);
                                self.page = 34;
                                None
                            }
                            Some(materials::Action::Products) => {
                                self.page = 11;
                                None
                            }
                            Some(materials::Action::Overview) => {
                                self.page = 10;
                                None
                            }
                            None => None,
                        },
                        34 => match self.claims.page(ui, r, l, s, run) {
                            Some(products::Action::Save(q)) => {
                                next = Some(q);
                                None
                            }
                            Some(products::Action::Amounts) => {
                                self.page = 33;
                                None
                            }
                            Some(products::Action::Concrete) => {
                                self.application.concrete(s);
                                self.page = 35;
                                None
                            }
                            Some(products::Action::Factors(key)) => Some(key),
                            None => None,
                        },
                        _ => {
                            let editor = self.rules.current(s);

                            next = editor.page(ui, r, l, s, run, &mut self.page, stamp);
                            None
                        }
                    }
                }
            };
            if let (Some(key), Some(run)) = (focus, run) {
                if !self.products.pending()
                    && let Some(slot) = run.plan.products.iter().find(|q| q.key == key)
                {
                    self.products.select(slot, &settings, run);
                    self.page = 11;
                }
            }
        });
        next
    }
}

impl Forms {
    fn results(&mut self, ui: &mut Ui, mut r: Rect, s: &Study, a: &kh::ResultSet) {
        let l = s.lang;
        let page = self.page;
        if monthly_or_log(ui, r, page, l, a) {
            return;
        }
        if page == 0 {
            summary(
                ui,
                &mut r,
                &[
                    (
                        l.t("Heizwärme", "Riscaldamento"),
                        opt(l, a.num("heat"), 1, "kWh/a"),
                    ),
                    (
                        l.t("Sensible Kühlung", "Raffrescamento"),
                        opt(l, a.num("cool"), 1, "kWh/a"),
                    ),
                    (
                        l.t("Rechenklasse", "Classe di calcolo"),
                        rating_summary(l, a),
                    ),
                ],
            );
        }
        let rows = kh::Metric::for_page(page)
            .map(|m| {
                vec![
                    m.label(l).to_owned(),
                    a.errors
                        .get(m.id)
                        .cloned()
                        .unwrap_or_else(|| display(l, a, m.id)),
                    m.unit.to_owned(),
                    m.addr(),
                ]
            })
            .collect::<Vec<_>>();
        let draw = |ui: &mut Ui, r: Rect| {
            table(
                ui,
                r,
                &format!("kh-137-{page}"),
                &[
                    (l.t("Kennwert", "Indicatore"), 0.33),
                    ("KIONOV", 0.23),
                    (l.t("Einheit", "Unità"), 0.14),
                    (l.t("Quelle", "Origine"), 0.30),
                ],
                &rows,
                None,
            );
        };
        if page == 0 {
            annual::page(ui, r, self, s, a, l, rows.len(), draw);
        } else {
            draw(ui, r);
        }
    }
}
