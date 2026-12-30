//! Gemeinsame Navigation für die Fachansichten. Nur Fenstermaße, keine
//! Projektinhalte oder physischen Bildschirmkoordinaten, werden gespeichert.
use super::*;
use crate::einstieg::Action;
use eframe::egui::containers::panel::PanelState;
use serde::{Deserialize, Serialize};

const NAMEN: [&str; 4] = ["Tragwerk", "Werkplanung", "Bauphysik", "Energie"];
const LEISTEN: [&str; 6] = [
    "Projektbaum",
    "detail",
    "Hausdaten",
    "Modellwerte",
    "Öffnungsdetail",
    "Vergleich",
];

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Anordnung {
    pub pins: Option<[bool; 4]>,
    baum: Option<bool>,
    daten: Option<bool>,
    eigenschaften: Option<bool>,
    detail: bool,
    masse: [Option<[f32; 2]>; 6],
    teilung: [f32; 3],
    drei: bool,
}
impl Plan {
    pub(crate) fn fachraum(&self) -> bool {
        self.stabmodell.open || self.analysis.open || self.gebaeudehuelle.fenster
    }
    fn fachindex(&self) -> usize {
        if self.stabmodell.open || self.tragwerk.open {
            0
        } else if self.gebaeudehuelle.fenster || self.analysis.ist_bauphysik() {
            2
        } else if self.analysis.open {
            3
        } else {
            1
        }
    }
    pub(crate) fn fach_wechsel(&mut self, c: &Context, index: usize) {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.anchor.is_some()
            || self.section.panes.placing()
        {
            self.note("Die laufende Bearbeitung zuerst abschließen.", false);
            return;
        }
        let ziel = match index {
            0 => Action::Stabmodell,
            1 => Action::Plan,
            2 => Action::Bauphysik,
            _ => Action::Analysis,
        };
        if index == self.fachindex() && self.fachraum() && !self.gebaeudehuelle.fenster {
            return;
        }
        self.gehe_zu(c, ziel);
    }
    pub(crate) fn fachkopf(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let aktuell = self.fachindex();
        let mut wechsel = None;
        let pins = self.workspace.anordnung.pins.unwrap_or([true; 4]);
        let mut sichern = false;
        if ui.available_width() > 834. {
            for (ix, name) in NAMEN.iter().enumerate() {
                if !pins[ix] && ix != aktuell {
                    continue;
                }
                let aktiv = ix == aktuell;
                let r = ui.selectable_label(
                    aktiv,
                    bold(*name, 13.).color(if aktiv { TEAL } else { INK }),
                );
                if aktiv {
                    ui.painter().hline(
                        r.rect.x_range(),
                        r.rect.bottom() + 4.,
                        Stroke::new(2f32, TEAL),
                    );
                }
                if r.clicked() {
                    wechsel = Some(ix);
                }
            }
        }
        let ganzer_titel = ui.available_width() > 435. || c.screen_rect().width() < 1090.;
        ui.menu_button(if ganzer_titel {"Bereiche"}else{"⋯"},|ui|{
            ui.label(bold("Fachbereich öffnen",13.));
            for (ix,name) in NAMEN.iter().enumerate(){
                if ui.selectable_label(aktuell==ix,*name).clicked(){wechsel=Some(ix);ui.close_menu();}
            }
            ui.separator();
            ui.label(bold("Im Kopf anheften",13.));
            for (name,pin) in NAMEN.iter().zip(self.workspace.anordnung.pins.get_or_insert([true;4]).iter_mut()){
                sichern|=ui.checkbox(pin,*name).changed();
            }
            ui.separator();
            let sichtbar=self.rahmen.cae.baum!=Some(false);
            if ui.button(if sichtbar{"Projektbaum ausblenden"}else{"Projektbaum zeigen"}).clicked(){
                self.rahmen.cae.baum=Some(!sichtbar);ui.close_menu();
            }
            if !self.fachraum() && ui.button("Tabelle ein-/ausblenden").clicked(){
                self.rahmen.cae.daten=Some(!self.daten_sichtbar(&c));ui.close_menu();
            }
            if !self.fachraum() && ui.button("Öffnungsdetail ein-/ausblenden").clicked(){
                self.rahmen.cae.detail^=true;ui.close_menu();
            }
            if ui.button("Fenster zurückholen").clicked(){
                self.fenster_zurueck();ui.close_menu();
            }
            if ui.button("Anordnung merken").on_hover_text("Leisten, Teilung, Tabelle und Detail lokal merken. Fenster öffnen immer angedockt.").clicked(){
                self.anordnung_merke(&c);sichern=true;ui.close_menu();
            }
            if ui.button("Anordnung wiederherstellen").clicked(){
                self.anordnen(&c,false);ui.close_menu();
            }
            if ui.button("Standardanordnung").clicked(){
                self.workspace.anordnung=Default::default();
                self.anordnen(&c,true);sichern=true;ui.close_menu();
            }
        }).response.on_hover_text("Fachbereiche, angeheftete Werkzeuge und Fensteranordnung");
        if sichern {
            match self.workspace.anordnung_sichern() {
                Ok(true) => self.note("Anordnung lokal gespeichert.", false),
                Ok(false) => self.note("Anordnung für diese Sitzung gemerkt.", false),
                Err(e) => self.note(
                    format!("Anordnung nur für diese Sitzung gemerkt. {e}"),
                    true,
                ),
            }
        }
        if let Some(ix) = wechsel {
            self.fach_wechsel(&c, ix);
        }
    }
    pub(crate) fn fenster_zurueck(&mut self) {
        self.rahmen.cae.separat = false;
        self.rahmen.cae.detail_frei = false;
        self.stabmodell.separat = false;
        self.analysis.liste_frei = false;
    }
    pub(crate) fn anordnung_merke(&mut self, c: &Context) {
        let (teilung, drei) = self.section.panes.anordnung();
        self.workspace.anordnung = Anordnung {
            pins: self.workspace.anordnung.pins,
            baum: self.rahmen.cae.baum,
            daten: self.rahmen.cae.daten,
            eigenschaften: self.workspace.inspector,
            detail: self.rahmen.cae.detail,
            masse: LEISTEN.map(|name| {
                PanelState::load(c, Id::new(name)).map(|p| [p.rect.width(), p.rect.height()])
            }),
            teilung,
            drei,
        };
    }
    pub(crate) fn anordnen(&mut self, c: &Context, standard: bool) {
        if self.section.panes.placing() || self.drag.is_some() || self.anchor.is_some() {
            self.note("Bearbeitung vor dem Anordnen abschließen.", false);
            return;
        }
        self.fenster_zurueck();
        let a = self.workspace.anordnung.clone();
        self.rahmen.cae.baum = a.baum;
        self.rahmen.cae.daten = a.daten;
        self.rahmen.cae.detail = a.detail;
        self.workspace.inspector = a.eigenschaften;
        self.rahmen.cae.rollen = false;
        for (name, masse) in LEISTEN.into_iter().zip(a.masse) {
            c.data_mut(|d| {
                let id = Id::new(name);
                d.remove::<PanelState>(id);
                if let Some([w, h]) = masse.filter(|s| s.iter().all(|n| n.is_finite() && *n > 0.)) {
                    d.insert_persisted(
                        id,
                        PanelState {
                            rect: Rect::from_min_size(Pos2::ZERO, vec2(w, h)),
                        },
                    );
                }
            });
        }
        if self.book.house.is_some() && self.proposal.is_none() {
            if a.drei {
                self.drei_ansichten();
            } else if standard || self.section.panes.anordnung().1 {
                self.single_plan();
            }
            self.section.panes.teile_setzen(a.teilung);
        }
        c.request_repaint();
    }
}

pub(crate) fn baumstil(ui: &mut Ui) {
    let v = ui.visuals_mut();
    let hell = Color32::from_rgb(220, 232, 242);
    v.override_text_color = Some(hell);
    v.extreme_bg_color = Color32::from_rgb(31, 49, 71);
    v.selection.bg_fill = Color32::from_rgb(18, 75, 94);
    v.selection.stroke = Stroke::new(1f32, AQUA);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1f32, Color32::from_rgb(47, 65, 84));
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.fg_stroke = Stroke::new(1f32, hell);
        w.bg_stroke = Stroke::NONE;
        w.weak_bg_fill = Color32::from_rgb(36, 55, 76);
        w.bg_fill = w.weak_bg_fill;
    }
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(33, 76, 97);
    v.widgets.noninteractive.fg_stroke.color = hell;
    ui.spacing_mut().indent = 13.;
}

/// Einheitliche Leiste für eine andockbare Fläche.
pub(crate) fn leiste(ui: &mut Ui, titel: &str, zusatz: &str, inhalt: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PAPER)
        .inner_margin(Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(titel, 13.).color(INK));
                if ui.available_width() > 350. && !zusatz.is_empty() {
                    ui.label(txt(zusatz));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), inhalt);
            });
        });
}

pub(crate) fn zweites_fenster(titel: String, groesse: [f32; 2]) -> ViewportBuilder {
    let b = ViewportBuilder::default()
        .with_title(titel)
        .with_inner_size(groesse)
        .with_min_inner_size([430., 260.]);
    if std::env::args_os().any(|a| a == "--cae-probe") {
        b.with_active(false)
            .with_position([-7200., 0.])
            .with_taskbar(false)
    } else {
        b
    }
}

impl Plan {
    pub(super) fn projektbaum_fach(&mut self, ui: &mut Ui) {
        let vorher = ui.style().clone();
        baumstil(ui);
        ui.horizontal(|ui| {
            if !self.fachraum() {
                ui.selectable_value(&mut self.rahmen.cae.funktionen, false, "Modell");
                ui.selectable_value(&mut self.rahmen.cae.funktionen, true, "Funktionen");
            } else {
                ui.label(bold("Projekt", 14.).color(WHITE));
                let c = ui.ctx().clone();
                if ui.small_button("Zur Werkplanung").clicked() {
                    self.fach_wechsel(&c, 1);
                }
            }
        });
        ui.add(Label::new(bold(&self.title, 13.).color(WHITE)).truncate())
            .on_hover_text(&self.title);
        ui.separator();
        if self.fachraum() {
            ScrollArea::vertical()
                .id_salt("Fachbaum")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let revision = self.modellrevision();
                    if self.stabmodell.open {
                        self.stabmodell.baum(ui, &self.book, revision);
                    } else if self.analysis.open {
                        self.analysis.baum(ui);
                    } else {
                        self.gebaeudehuelle.baum(ui, revision);
                    }
                });
        } else if self.rahmen.cae.funktionen {
            ui.set_style(vorher);
            Frame::new().fill(WHITE).inner_margin(5).show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("Funktionen")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.projektbrowser(ui));
            });
        } else {
            self.objektbaum(ui);
        }
    }
}
