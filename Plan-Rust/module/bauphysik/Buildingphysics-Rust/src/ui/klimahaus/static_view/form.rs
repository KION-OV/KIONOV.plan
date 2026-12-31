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
mod review;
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
    rules: review::Drafts,
    application: application::Editor,
    costs: economics::View,
    workbook: workbook::View,
    stamp: String,
    page: usize,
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
}
impl Forms {
    pub fn pending(&self, s: &Study) -> bool {
        !self.application.pending(s).is_empty()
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
    pub fn change_template(&mut self) {
        self.inputs.invalidate();
        self.stamp.clear();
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
        if self.stamp != stamp {
            self.inputs.invalidate();
            self.guide.bind(s, stamp);
            self.products = Default::default();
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
        if !pages.iter().any(|q| q.0 == self.page) {
            self.page = 5;
        }
        ui.horizontal_wrapped(|ui| {
            for (p, de, it) in pages {
                if ui
                    .selectable_value(&mut self.page, p, l.t(de, it))
                    .clicked()
                {
                    self.notice.clear();
                }
            }
        });
        let mut next = None;
        let settings = Settings::for_case(&s.project, s.case());
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        let width = ui.available_width().max(930.);
        let height = (ui.ctx().screen_rect().height() - 390.).clamp(510., 900.);
        ScrollArea::horizontal().id_salt("kh-form").show(ui, |ui| {
            let (_, r) = ui.allocate_space(egui::vec2(width, height));
            let focus = match self.page {
                page if services::guided(page) => {
                    next = self.guide.show(ui, r, l, t, run, page, s);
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
                if let Some(slot) = run.plan.products.iter().find(|q| q.key == key) {
                    self.products.select(slot, &settings, run);
                    self.page = 11;
                }
            }
        });
        next
    }
}
