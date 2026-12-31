//! Gemeinsame Navigation und lokale Ansichten. Keine Änderungen an Projektdateien.
mod anordnung;
use super::*;
use crate::einstieg::Action;
pub(crate) use anordnung::{breite, griff, Dock, Fachstand};
use anordnung::{breiten, breiten_setzen, Modellort};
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
    dock: Dock,
    orte: [Option<super::monitor::Lage>; 4],
    fachbreiten: [Option<f32>; 4],
    ort: Option<Box<Modellort>>,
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
        self.rahmen.cae.fach = self.fachstand(c);
        self.rahmen.cae.wechsel = Some((index, self.sel));
        self.gehe_zu(c, ziel);
    }
    pub(crate) fn fachkopf(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let aktuell = self.fachindex();
        if let Some((ix, id)) = self.rahmen.cae.wechsel {
            if aktuell == ix && self.sel == id && ix != 1 {
                self.fachort_setzen(&c);
            }
            if self.workspace.wechsel.is_none() {
                self.rahmen.cae.wechsel = None;
            }
        }
        let dock = &self.rahmen.cae;
        for (f, frei) in [
            (
                super::monitor::Fenster::Tabelle,
                dock.separat && self.daten_sichtbar(&c) && !self.fachraum(),
            ),
            (
                super::monitor::Fenster::Detail,
                dock.detail_frei && dock.detail && !self.fachraum(),
            ),
            (
                super::monitor::Fenster::Raeume,
                self.analysis.open && self.analysis.liste_frei,
            ),
            (
                super::monitor::Fenster::Diagramme,
                self.stabmodell.open && self.stabmodell.separat,
            ),
        ] {
            if !frei {
                f.beenden(&c);
            }
        }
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
            ui.menu_button("Anordnung und Tastatur",|ui|{
                let d=&mut self.rahmen.cae.dock;
                ui.checkbox(&mut d.tabelle_oben,"Tabelle oben");
                ui.checkbox(&mut d.vergleich_links,"Vergleich links");
                ui.checkbox(&mut d.detail_links,"Öffnungsdetail links");
                ui.checkbox(&mut d.eigenschaften_links,"Planeigenschaften links");
                ui.checkbox(&mut d.diagramme_links,"Diagramme links vom System");
                let p=&mut self.section.panes;
                ui.checkbox(&mut p.getauscht,"Grundriss und zweite Ansicht tauschen");
                ui.checkbox(&mut p.gespiegelt,"Zusatzansichten links");
                ui.separator();
                for hilfe in ["Strg+Alt+1 bis 4    Fachbereich","Strg+Alt+T    Tabelle","Strg+Alt+D    Detail","Strg+Alt+Enter    Tabelle, Räume oder Diagramme auslagern","Strg+Alt+Umschalt+Enter    Detail auslagern","Strg+Enter    Aktives Zweitfenster andocken","Strg+Alt+Pos1    Alle Fenster zurückholen","Alt+←    Zur vorherigen Auswahl","Strg / Umschalt + Klick    Auswahl in der Tabelle ändern","Enter    Gruppenmaß oder Raumprofil prüfen","Esc    Gruppenmaß verwerfen","Strg+Z / Strg+Y    Rückgängig / Wiederholen"]{ui.label(txt(hilfe));}
            });
            if ui.button("Fenster zurückholen").on_hover_text("Strg+Alt+Pos1").clicked(){
                self.fenster_zurueck();ui.close_menu();
            }
            if ui.button("Anordnung merken").on_hover_text("Ansichten, Auswahl, Fenster und gemerkte Vergleichsmaße lokal sichern. Die letzte Sitzung bleibt separat erhalten.").clicked(){
                self.anordnung_merke(&c);sichern=true;ui.close_menu();
            }
            if ui.button("Anordnung wiederherstellen").clicked(){
                self.anordnen(&c,false);ui.close_menu();
            }
            if ui.button("Standardanordnung").on_hover_text("Die gemerkte Anordnung bleibt erhalten.").clicked(){
                self.anordnen(&c,true);ui.close_menu();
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
        self.fachfenster_schliessen();
    }
    pub(crate) fn anordnung_merke(&mut self, c: &Context) {
        self.workspace.anordnung = self.aufnehmen(c);
    }
    pub(crate) fn zuletzt_merken(&mut self, c: &Context) {
        if self.book.house.is_some()
            && !self.entry.open
            && !self.workspace.anordnung_laden
            && self.workspace.wechsel.is_none()
            && self.proposal.is_none()
            && self.drag.is_none()
            && self.anchor.is_none()
        {
            // Während Kamera- und Zeigerbewegungen höchstens zweimal pro Sekunde.
            // Das letzte ruhige Bild sowie das Schließereignis immer erfassen.
            let (zeit, bewegt) = c.input(|i| {
                (
                    i.time,
                    !i.viewport().close_requested()
                        && (i.pointer.any_down()
                            || i.pointer.delta() != Vec2::ZERO
                            || i.smooth_scroll_delta != Vec2::ZERO),
                )
            });
            let id = Id::new("Arbeitsplatz Zeit");
            if bewegt
                && c.data(|d| d.get_temp::<f64>(id))
                    .is_some_and(|t| zeit - t < 0.5)
            {
                return;
            }
            c.data_mut(|d| d.insert_temp(id, zeit));
            self.workspace.zuletzt = Some(self.aufnehmen(c));
        }
    }
    pub(crate) fn zuletzt_laden(&mut self, c: &Context) {
        let a = self
            .workspace
            .zuletzt
            .clone()
            .unwrap_or_else(|| self.workspace.anordnung.clone());
        self.einrichten(c, a, false, true);
    }
    fn aufnehmen(&self, c: &Context) -> Anordnung {
        let (teilung, drei) = self.section.panes.anordnung();
        Anordnung {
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
            dock: self.rahmen.cae.dock,
            orte: super::monitor::lesen(c),
            fachbreiten: breiten(c),
            ort: self
                .book
                .house
                .as_ref()
                .map(|_| Box::new(self.modellort(c))),
        }
    }
    pub(crate) fn anordnen(&mut self, c: &Context, standard: bool) {
        let a = if standard {
            Anordnung::default()
        } else {
            self.workspace.anordnung.clone()
        };
        self.einrichten(c, a, standard, false);
    }
    fn einrichten(&mut self, c: &Context, a: Anordnung, standard: bool, start: bool) {
        if self.section.panes.placing()
            || self.drag.is_some()
            || self.anchor.is_some()
            || self.proposal.is_some()
            || self.analysis.pending()
            || self.stabmodell.pending()
            || self.job.is_some()
            || self.group_active()
            || self.bau.inputs.is_some()
        {
            self.note("Bearbeitung vor dem Anordnen abschließen.", false);
            return;
        }
        self.fenster_zurueck();
        super::monitor::setzen(c, a.orte);
        breiten_setzen(c, a.fachbreiten);
        self.rahmen.cae.dock = a.dock;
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
            self.section.panes.teile_setzen(a.teilung);
            if let Some(ort) = a.ort.filter(|o| o.modell == self.modellbezug()) {
                self.ort_setzen(c, *ort, start);
                self.workspace.inspector = a.eigenschaften;
            } else if a.drei {
                self.drei_ansichten();
            } else if standard || self.section.panes.anordnung().1 {
                self.single_plan();
            }
            if standard {
                self.section.panes.gespiegelt = false;
                self.section.panes.getauscht = false;
                self.rahmen.cae.fach = Default::default();
                self.rahmen.cae.filter.clear();
                self.rahmen.cae.art = None;
                self.rahmen.cae.nur_liste = false;
            }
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

impl Plan {
    pub(crate) fn arbeitsraum_tasten(&mut self, c: &Context) -> bool {
        let m = Modifiers::COMMAND | Modifiers::ALT;
        if super::monitor::zurueck(c) || c.input_mut(|i| i.consume_key(m, Key::Home)) {
            self.fenster_zurueck();
            return true;
        }
        if self.entry.open
            || self.book.house.is_none()
            || self.close_confirm
            || self.masse.offen.is_some()
            || c.wants_keyboard_input()
            || c.memory(|m| m.top_modal_layer().is_some())
            || (crate::bereich::offen(c) && !self.fachraum())
        {
            return false;
        }
        for (ix, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
            .into_iter()
            .enumerate()
        {
            if c.input_mut(|i| i.consume_key(m, key)) {
                self.fach_wechsel(c, ix);
                return true;
            }
        }
        if !self.fachraum() && c.input_mut(|i| i.consume_key(m, Key::D)) {
            self.rahmen.cae.detail ^= true;
            return true;
        }
        if c.embed_viewports() {
            return false;
        }
        if !self.fachraum() && c.input_mut(|i| i.consume_key(m | Modifiers::SHIFT, Key::Enter)) {
            self.rahmen.cae.detail = true;
            self.rahmen.cae.detail_frei ^= true;
            return true;
        }
        if c.input_mut(|i| i.consume_key(m, Key::Enter)) {
            if self.stabmodell.open {
                self.stabmodell.separat ^= true;
            } else if self.analysis.open {
                self.analysis.liste_frei ^= true;
            } else if !self.fachraum() {
                self.rahmen.cae.daten = Some(true);
                self.rahmen.cae.separat ^= true;
            } else {
                return false;
            }
            return true;
        }
        false
    }
}
