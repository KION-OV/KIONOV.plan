//! STR-12: Die Fachfläche im Fenster von KIONOV.plan. Kopfzeile, Projekt,
//! Speichern, Statuszeile und KI-Konto kommen aus PLAN. Hier bleiben die
//! Fachbereiche, die Suche im Tragwerk und der Sprung zurück in den Plan.
use super::*;
use crate::nachweise::{gruppe, BEREICHE};

/// Ab dieser Breite stehen alle Fachbereiche nebeneinander.
const REITER: f32 = 1180.;

impl App {
    /// Aufbau ohne eigenen Stil und ohne persönliche Einstellungen. Beides
    /// gehört PLAN.
    pub(super) fn eingebettet(c: &Context, p: Plan) -> Self {
        let mut app = Self::aufbauen(c, p, agenten::Einrichtung::laden(None));
        app.eingebettet = true;
        app.menu = Menu::Aus;
        app
    }
    /// Neuer Modellstand ohne eigene Eingaben. Fachbereich und Auswahl bleiben.
    pub(super) fn neu_aufbauen(&mut self, c: &Context, p: Plan) {
        let (seite, fach, wahl) = (self.seite, self.platz.seite(), self.wahl.take());
        *self = Self::eingebettet(c, p);
        if seite == Seite::Arbeit {
            self.fach_oeffnen(fach);
        } else {
            self.weg(seite);
        }
        if let Some(id) = wahl.filter(|id| self.plan.index(id).is_some()) {
            self.plan.aktiv = self.auswahl_von(&id);
            self.wahl = Some(id);
        }
    }
    fn auswahl_von(&self, id: &str) -> usize {
        self.plan
            .index(id)
            .map_or(self.plan.aktiv, |i| self.plan.teile[i].geschoss)
    }
    /// Bauteil aus dem Plan zeigen. Die Kennung ist in beiden Bereichen gleich.
    pub(super) fn bauteil_zeigen(&mut self, id: &str) -> Result<(), String> {
        if self.raum.entwurf.aktiv() {
            return Err("3D-Eingabe zuerst übernehmen oder mit Esc abbrechen.".into());
        }
        let im_system = self.stand.system.teile.iter().any(|t| t.id == id);
        if !im_system && self.plan.index(id).is_none() {
            return Err("Dieses Bauteil ist im Tragwerk noch nicht enthalten.".into());
        }
        self.rahmen.agent = false;
        self.rahmen.zu = false;
        self.rahmen.vorschau = false;
        self.plan.aktiv = self.auswahl_von(id);
        self.wahl = Some(id.to_owned());
        self.hinweis = None;
        if im_system && self.mit_raum() {
            self.raum.finden(id, &self.stand.system, true);
        } else {
            self.weg(Seite::Modell);
            self.rahmen.system = false;
            self.ansicht.liste = false;
            self.einpassen();
        }
        Ok(())
    }
    /// Kennung der Auswahl, wenn es das Bauteil auch im Plan gibt.
    pub(super) fn planwahl(&self) -> Option<&str> {
        self.auswahl().map(|t| t.token.as_str())
    }
    pub(super) fn plansprung(&mut self) -> Option<String> {
        self.plansprung.take()
    }
    pub(super) fn verlauf_schritt(&mut self, wiederholen: bool) {
        self.rueck(wiederholen)
    }
    /// STR-13: Freigaben und der Import von Entwürfen liegen im Projekt.
    pub(super) fn projektzugang(&mut self, ui: &mut Ui) {
        if self.eingebettet && ui.selectable_label(false, "Freigaben und Import").clicked() {
            self.projektsprung = true;
            ui.close_menu();
        }
    }
    /// Seiten, die zum Projekt gehören und zu keinem Fachbereich.
    fn projektseiten(&mut self, ui: &mut Ui) {
        self.projektzugang(ui); // STR-13
        for (titel, z) in [
            ("Projektstand", Seite::Projekt),
            ("PLAN-Modell", Seite::Modell),
            ("Verlauf", Seite::Verlauf),
            ("Hilfe", Seite::Hilfe),
        ] {
            if ui.selectable_label(z == self.seite, titel).clicked() {
                self.weg(z);
                ui.close_menu();
            }
        }
    }
    pub(super) fn planleiste(&mut self, c: &Context) {
        let breit = self.flaeche.width() >= REITER;
        let hoch = self.flaeche.height();
        TopBottomPanel::top("tragwerk-kopf")
            .exact_height(46.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let aktiv = if self.seite == Seite::Arbeit {
                        gruppe(self.platz.seite())
                    } else {
                        self.seite.kurz()
                    };
                    if breit {
                        for &(name, id, _, _) in BEREICHE {
                            if ui.selectable_label(aktiv == name, name).clicked() {
                                self.zone(id)
                            }
                        }
                        let projekt = if self.seite == Seite::Arbeit {
                            "Projekt"
                        } else {
                            aktiv
                        };
                        ui.menu_button(format!("{projekt}  ⌄"), |ui| self.projektseiten(ui));
                    } else {
                        ui.menu_button(bold(format!("{aktiv}  ⌄"), 13.), |ui| {
                            ui.set_min_width(210.);
                            ui.spacing_mut().item_spacing.y = 3.;
                            ScrollArea::vertical()
                                .id_salt("Bereichswahl")
                                .max_height((hoch - 110.).max(200.))
                                .show(ui, |ui| self.kompaktmenue(ui));
                        })
                        .response
                        .on_hover_text("Fachbereich wechseln");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ziel = self.planwahl().map(str::to_owned);
                        if ui
                            .add_enabled(ziel.is_some(), Button::new("Im Plan zeigen"))
                            .on_hover_text("Bauteil im Grundriss auswählen")
                            .on_disabled_hover_text(if self.wahl.is_some() {
                                "Dieses Bauteil gibt es nur im Tragwerk."
                            } else {
                                "Zuerst ein Bauteil auswählen."
                            })
                            .clicked()
                        {
                            self.plansprung = ziel;
                        }
                        if ui
                            .button("Suchen")
                            .on_hover_text("Bauteil, Ansicht oder Fachgebiet im Tragwerk · Strg+F")
                            .clicked()
                        {
                            self.suchstart(c)
                        }
                        if self.offen() {
                            ui.add(Label::new(txt("Nicht gesichert").color(WARNUNG)).truncate())
                                .on_hover_text(
                                    "Mit Strg+S kommen die Eingaben in die Projektdatei.", // STR-13
                                );
                        }
                    });
                });
            });
    }
    pub(super) fn planhilfe(&mut self, ui: &mut Ui) {
        ui.label(title("Tragwerk in KIONOV.plan", 20.));
        ui.label(KURZ);
        band(ui, "Bedienung");
        for a in [
            "Das Modell kommt aus dem offenen Projekt. Nach Änderungen im Plan erscheint oben „Modell geändert“. Mit „Neu einlesen“ übernimmst du den aktuellen Stand.",
            "„Im Plan zeigen“ wählt das Bauteil im Grundriss. „Im Tragwerk zeigen“ führt vom Bauteil im Plan hierher.",
            "Strg+F sucht im Tragwerk, Strg+K in ganz KIONOV.plan. Strg+Z nimmt einen Arbeitsschritt im Tragwerk zurück, Strg+Y wiederholt ihn. Strg+S speichert das Projekt samt Tragwerk.",
            "D öffnet 3D. Ziehen dreht, Mausrad zoomt, Umschalt+Ziehen verschiebt. G Grundriss, O Objekte, Z Einpassen. Bild auf und ab wechseln das sichtbare Geschoss. S und F legen Stab oder Fläche an. B Bauteile, L Lager, Q Lasten, N Netz, E Ergebnis. Strg+J öffnet den KI-Agenten im Tragwerk.",
        ] {
            ui.label(a);
        }
        band(ui, "Rechenbereich");
        ui.label(GRENZE);
        ui.label("Der KI-Agent bereitet Eingaben vor. Gerechnet wird mit festen, geprüften Verfahren. Fachliche Freigaben bleiben getrennt.");
        // STR-17
        ui.label("Anbieter und Modell wählst du unter „KI und Konto“. Vor einer Anfrage an einen externen Dienst zeigt PLAN den vollständigen Text. Ohne KI gehen alle Eingaben von Hand.");
        if ui.button("Zurück").clicked() {
            self.weg(self.letzte)
        }
    }
}
#[cfg(test)]
mod tests;
