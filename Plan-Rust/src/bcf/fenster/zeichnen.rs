//! Zeichnet den Bereich. Links die Liste, rechts Thema oder Entwurf, unten
//! die Änderungsliste mit Rücknahme und Speichern.
use super::{png, Entwurf, Fenster, Umfeld, Zeigen};
use crate::{
    app::*,
    bcf::paket::{anzeige, Aenderung, NeuesThema, Paket, Version},
    bereich,
    detail_ui::button,
};
use eframe::egui::*;

impl Fenster {
    fn kopf(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(bereich::titel(ui.ctx(), "BCF-Aufgaben"));
            if let Some(p) = &self.paket {
                ui.label(txt(format!("BCF {}  ·  {}", p.version.text(), self.datei)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Zurück zum Plan").clicked() {
                    self.open = false;
                }
                let frei = !self.pending();
                if ui
                    .add_enabled(frei, Button::new("Paket öffnen …"))
                    .on_disabled_hover_text("Zuerst speichern oder verwerfen.")
                    .clicked()
                {
                    if let Some(pfad) = rfd::FileDialog::new()
                        .add_filter("BCF 2.1 und 3.0", &["bcf", "bcfzip"])
                        .pick_file()
                    {
                        self.fehler = self.oeffnen(&pfad).err().unwrap_or_default();
                    }
                }
                if ui
                    .add_enabled(self.neu.is_none(), Button::new("Neue Aufgabe"))
                    .clicked()
                {
                    self.neu = Some(Entwurf::default());
                }
            });
        });
    }
    fn liste(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.suche)
                .hint_text("Titel oder Status suchen")
                .desired_width(f32::INFINITY),
        );
        let Some(p) = &self.paket else {
            ui.label(txt("Noch kein Paket geöffnet."));
            return;
        };
        let nadel = self.suche.trim().to_lowercase();
        let mut wahl = None;
        let mut leer = true;
        for t in p.themen() {
            let titel = t.titel();
            let status = anzeige(t.status());
            if !nadel.is_empty()
                && !titel.to_lowercase().contains(&nadel)
                && !status.to_lowercase().contains(&nadel)
            {
                continue;
            }
            leer = false;
            let aktiv = t.guid() == self.thema;
            let knopf = Button::new(bold(format!("{status}  ·  {titel}"), 13.))
                .fill(if aktiv { SOFT } else { PAPER })
                .stroke(Stroke::new(1f32, if aktiv { TEAL } else { EDGE }))
                .corner_radius(9)
                .truncate();
            let a = ui.add_sized(vec2(ui.available_width(), 36.), knopf);
            if a.on_hover_text(&titel).clicked() {
                wahl = Some(t.guid().to_string());
            }
        }
        if leer {
            ui.label(txt("Kein Thema passt zur Suche."));
        }
        if let Some(guid) = wahl {
            self.waehlen(guid);
        }
    }
    fn entwurf(&mut self, ui: &mut Ui, u: &Umfeld) {
        let vorhanden = self.paket.as_ref().map(|p| p.version);
        let Some(n) = self.neu.as_mut() else { return };
        ui.label(bold("Neue Aufgabe", 18.));
        ui.horizontal(|ui| {
            ui.label(txt("Schema"));
            if let Some(v) = vorhanden {
                ui.label(format!("BCF {}, wie im offenen Paket", v.text()));
            } else {
                ui.selectable_value(&mut n.version, Version::V21, "BCF 2.1");
                ui.selectable_value(&mut n.version, Version::V30, "BCF 3.0");
            }
        });
        ui.add(
            TextEdit::singleline(&mut n.titel)
                .hint_text("Titel")
                .char_limit(180)
                .desired_width(f32::INFINITY),
        );
        ui.add(
            TextEdit::multiline(&mut n.beschreibung)
                .hint_text("Was ist zu klären?")
                .desired_rows(3)
                .char_limit(4096)
                .desired_width(f32::INFINITY),
        );
        match &u.auswahl {
            Some((guid, name)) if u.kamera.is_some() => {
                ui.label(format!("Bauteil  {name}"));
                ui.label(txt(format!(
                    "{guid}  ·  Blickrichtung der 3D-Ansicht, Ausschnitt um das Bauteil"
                )));
            }
            _ => {
                ui.label(
                    txt(
                        "Vorher im Plan eine Wand, Öffnung, Leuchte oder einen Luftauslass wählen.",
                    )
                    .color(WARNUNG),
                );
            }
        }
        let mut anlegen = false;
        let mut abbrechen = false;
        ui.horizontal(|ui| {
            let bereit = u.kamera.is_some()
                && !n.titel.trim().is_empty()
                && !n.beschreibung.trim().is_empty();
            anlegen = ui
                .add_enabled_ui(bereit, |ui| button(ui, 130., "Anlegen", true))
                .inner
                .clicked();
            abbrechen = button(ui, 110., "Abbrechen", false).clicked();
        });
        if abbrechen {
            self.neu = None;
            return;
        }
        if !anlegen {
            return;
        }
        let a = Aenderung::Thema(NeuesThema {
            titel: n.titel.clone(),
            beschreibung: n.beschreibung.clone(),
            objekte: u.auswahl.iter().map(|(g, _)| g.clone()).collect(),
            kamera: u.kamera,
            modell: u.modell.clone(),
            projekt: u.projekt.clone(),
        });
        let version = n.version;
        let frisch = self.paket.is_none();
        if frisch {
            self.paket = Some(Paket::neu(version));
            self.datei = format!("Aufgaben.{}", version.endung());
        }
        if self.aendern(&a, &u.wer) {
            self.neu = None;
            let guid = self
                .paket
                .as_ref()
                .and_then(|p| p.themen().last())
                .map_or_else(String::new, |t| t.guid().to_string());
            self.waehlen(guid);
        } else if frisch {
            self.paket = None;
            self.datei.clear();
        }
    }
    fn vorschau(&mut self, ui: &mut Ui, name: &str) {
        if self.bild.as_ref().is_none_or(|(n, _)| n != name) {
            let textur = self
                .paket
                .as_ref()
                .and_then(|p| p.datei(name))
                .and_then(png)
                .map(|b| {
                    ui.ctx()
                        .load_texture("BCF Vorschau", b, TextureOptions::LINEAR)
                });
            self.bild = Some((name.into(), textur));
        }
        match &self.bild {
            Some((_, Some(t))) => {
                ui.add(Image::new(t).max_size(vec2(340., 210.)));
            }
            _ => {
                ui.label(txt(
                    "Das Vorschaubild lässt sich hier nicht anzeigen. Es bleibt im Paket.",
                ));
            }
        }
    }
    fn details(&mut self, ui: &mut Ui, u: &Umfeld, zeigen: &mut Option<Zeigen>) {
        let Some(p) = &self.paket else {
            ui.label(bold("BCF-Paket öffnen oder eine Aufgabe anlegen", 18.));
            ui.label(txt(
                "Gelesen werden BCF 2.1 und 3.0. Die Datei bleibt auf diesem Rechner.",
            ));
            return;
        };
        let version = p.version;
        let werte = p.statuswerte();
        let Some(t) = p.themen().iter().find(|t| t.guid() == self.thema).cloned() else {
            ui.label(txt("Links ein Thema wählen."));
            return;
        };
        for h in &p.hinweise {
            ui.label(txt(h).color(WARNUNG));
        }
        ui.label(bold(t.titel(), 18.));
        ui.label(txt(format!("{}  ·  {}", t.autor(), t.zeit())))
            .on_hover_text(t.guid());
        for m in t.modelle(version) {
            ui.label(txt(format!("Modell  {m}")));
        }
        let text = t.beschreibung();
        if !text.is_empty() {
            ui.label(text);
        }
        let mut status = t.status().to_string();
        ui.horizontal(|ui| {
            ui.label(txt("Status"));
            ComboBox::from_id_salt("bcf_status")
                .width(180.)
                .selected_text(anzeige(&status).to_string())
                .show_ui(ui, |ui| {
                    for w in werte {
                        let name = anzeige(&w).to_string();
                        ui.selectable_value(&mut status, w, name);
                    }
                });
        });
        if status != t.status() {
            let a = Aenderung::Status {
                thema: t.guid().into(),
                status,
            };
            self.aendern(&a, &u.wer);
        }
        ui.separator();
        ui.label(bold("Blickpunkte und Bauteile", 14.));
        if t.blicke().is_empty() {
            ui.label(txt(
                "Das Thema enthält keinen Blickpunkt und keinen Bauteilbezug.",
            ));
        }
        for (nr, b) in t.blicke().iter().enumerate() {
            let orte = self.orte.as_ref();
            let ort = |id: &String| orte.and_then(|o| o.get(id));
            let erstes = b.objekte.iter().find_map(ort).cloned();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Blickpunkt {}", nr + 1))
                    .on_hover_text(&b.guid);
                if b.kamera.is_some() && ui.button("In 3D zeigen").clicked() {
                    *zeigen = Some(Zeigen {
                        kamera: b.kamera,
                        ort: erstes,
                    });
                }
            });
            if let Some(h) = &b.hinweis {
                ui.label(txt(h).color(WARNUNG));
            }
            for id in &b.objekte {
                if let Some(o) = ort(id) {
                    if ui
                        .link(&o.name)
                        .on_hover_text(format!("{id}\nIm Plan auswählen"))
                        .clicked()
                    {
                        *zeigen = Some(Zeigen {
                            kamera: None,
                            ort: Some(o.clone()),
                        });
                    }
                } else {
                    ui.label(txt(format!("{id}  ·  im offenen Projekt nicht zugeordnet")))
                        .on_hover_text("Die Kennung bleibt im Paket erhalten.");
                }
            }
            if b.weitere > 0 {
                ui.label(txt(format!(
                    "{} weitere Bezüge aus Sichtbarkeit und Einfärbung",
                    b.weitere
                )));
            }
        }
        if let Some(bild) = t.blicke().iter().find_map(|b| b.bild.clone()) {
            self.vorschau(ui, &bild);
        }
        ui.separator();
        ui.label(bold("Kommentare", 14.));
        for k in t.kommentare(version) {
            ui.label(txt(format!("{}  ·  {}", k.autor, k.zeit)));
            ui.label(k.text);
        }
        ui.add(
            TextEdit::multiline(&mut self.kommentar)
                .hint_text("Kommentar")
                .desired_rows(2)
                .char_limit(4096)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                !self.kommentar.trim().is_empty(),
                Button::new("Kommentar hinzufügen"),
            )
            .clicked()
        {
            let a = Aenderung::Kommentar {
                thema: t.guid().into(),
                text: self.kommentar.clone(),
                blickpunkt: t.blicke().first().map(|b| b.guid.clone()),
            };
            if self.aendern(&a, &u.wer) {
                self.kommentar.clear();
            }
        }
    }
    fn fuss(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let offen = self.pending();
            let breite = (ui.available_width() - 440.).max(120.);
            ui.allocate_ui_with_layout(vec2(breite, 38.), Layout::top_down(Align::Min), |ui| {
                if self.verwerfen {
                    ui.label(bold("Änderungen am Paket verwerfen?", 13.).color(RED));
                } else if !self.fehler.is_empty() {
                    ui.add(Label::new(bold(&self.fehler, 12.).color(RED)).truncate())
                        .on_hover_text(&self.fehler);
                } else if let Some((_, zeile)) = self.schritte.last() {
                    let liste = self
                        .schritte
                        .iter()
                        .map(|(_, z)| z.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.add(Label::new(bold(zeile, 12.)).truncate())
                        .on_hover_text(liste);
                    ui.label(txt(format!(
                        "{} Änderungen noch nicht gespeichert",
                        self.schritte.len()
                    )));
                } else {
                    ui.add(Label::new(txt(&self.meldung)).truncate());
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.verwerfen {
                    if button(ui, 120., "Verwerfen", true).clicked() {
                        *self = Self {
                            open: true,
                            ..Default::default()
                        };
                    }
                    if button(ui, 140., "Weiter bearbeiten", false).clicked() {
                        self.verwerfen = false;
                    }
                    return;
                }
                let bereit = !self.schritte.is_empty();
                if ui
                    .add_enabled_ui(bereit, |ui| button(ui, 150., "Speichern unter …", true))
                    .inner
                    .clicked()
                {
                    let endung = self.paket.as_ref().map_or("bcf", |p| p.version.endung());
                    if let Some(pfad) = rfd::FileDialog::new()
                        .add_filter("BCF", &[endung, "bcf", "bcfzip"])
                        .set_file_name(self.datei.as_str())
                        .save_file()
                    {
                        self.fehler = self.speichern(&pfad).err().unwrap_or_default();
                    }
                }
                if ui
                    .add_enabled_ui(bereit, |ui| button(ui, 130., "Zurücknehmen", false))
                    .inner
                    .clicked()
                {
                    self.zuruecknehmen();
                }
                if offen && button(ui, 110., "Verwerfen", false).clicked() {
                    self.verwerfen = true;
                }
            });
        });
    }
    pub(super) fn inhalt(&mut self, ui: &mut Ui, g: Vec2, u: &Umfeld, zeigen: &mut Option<Zeigen>) {
        ui.set_width(g.x);
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        self.kopf(ui);
        ui.separator();
        let hoehe = (g.y - 110.).max(200.);
        let (r, _) = ui.allocate_exact_size(vec2(g.x, hoehe), Sense::hover());
        let teil = r.left() + (g.x * 0.32).clamp(190., 320.);
        let links = Rect::from_min_max(r.min, pos2(teil, r.bottom()));
        let rechts = Rect::from_min_max(pos2(teil + 20., r.top()), r.max);
        let mut l = ui.new_child(UiBuilder::new().id_salt("bcf_liste").max_rect(links));
        ScrollArea::vertical()
            .id_salt("bcf_themen")
            .max_height(hoehe)
            .show(&mut l, |ui| self.liste(ui));
        let mut d = ui.new_child(UiBuilder::new().id_salt("bcf_thema").max_rect(rechts));
        ScrollArea::vertical()
            .id_salt("bcf_details")
            .max_height(hoehe)
            .show(&mut d, |ui| {
                if self.neu.is_some() {
                    self.entwurf(ui, u);
                } else {
                    self.details(ui, u, zeigen);
                }
            });
        ui.separator();
        self.fuss(ui);
    }
}
