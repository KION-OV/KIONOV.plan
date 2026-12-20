//! UX-05 · Geschosse und Werkzeugmodi über die Tastatur.
//!
//! - Bild auf / Bild ab wechselt ins Geschoss darüber bzw. darunter.
//! - Umschalt+Bild auf legt ein Geschoss darüber als Kopie des obersten an
//!   und bleibt in der aktuellen Ansicht. Ohne Gebäude legt es zuerst das
//!   Gebäude aus den Außenwänden an.
//! - Die Werkzeugtaste noch einmal (N bei der Decke, C bei der Stütze)
//!   schaltet zum nächsten Modus der Infoleiste.
//!
//! Alle drei Geschossbefehle stehen auch in der Befehlssuche (Strg+K).
use crate::app::Plan;
use crate::gebaeude::name;
use eframe::egui::{Context, Key, Modifiers};

impl Plan {
    /// Wechselt um `schritt` Geschosse. Gibt `true` zurück, wenn gewechselt wurde.
    pub(crate) fn geschoss_wechseln(&mut self, schritt: isize) -> bool {
        let Some(h) = self.book.house.as_ref() else {
            self.note("Noch kein Gebäude. Umschalt+Bild auf legt das Gebäude und ein Geschoss darüber an.", false);
            return false;
        };
        let (jetzt, zahl) = (h.active as isize, h.levels.len() as isize);
        let ziel = jetzt + schritt;
        if !(0..zahl).contains(&ziel) {
            let rand = if schritt > 0 {
                "Das ist das oberste Geschoss. Umschalt+Bild auf legt eins darüber an."
            } else {
                "Das ist das unterste Geschoss."
            };
            self.note(rand, false);
            return false;
        }
        if !self.switch_floor(ziel as usize) {
            return false;
        }
        self.note(format!("{} · Bild auf und Bild ab wechseln das Geschoss.", name(ziel as usize)), false);
        true
    }

    /// Legt ein Geschoss über dem obersten an (Kopie mit Typen) und bleibt
    /// in der Ansicht, aus der der Befehl kam.
    pub(crate) fn geschoss_darueber(&mut self) -> bool {
        let ansicht = self.perspective;
        let ohne_haus = self.book.house.is_none();
        if let Err(e) = self.create_building(Some(true)) {
            self.note(e, true);
            return false;
        }
        // `create_building` springt in die 3D-Hausansicht. Aus dem Grundriss
        // bleibt der Grundriss stehen.
        self.perspective = ansicht;
        self.fit = true;
        let h = self.book.house.as_ref().expect("Gebäude");
        let neu = name(h.levels.len() - 1);
        let text = if ohne_haus {
            format!("Gebäude angelegt, {neu} darüber. Bild ab führt ins EG.")
        } else {
            format!("{neu} angelegt. Bild ab führt ins Geschoss darunter.")
        };
        self.note(text, false);
        true
    }

    /// Tasten für Geschosse. Gibt `true` zurück, wenn eine Taste verbraucht wurde.
    pub(crate) fn geschoss_tasten(&mut self, c: &Context) -> bool {
        if c.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::PageUp)) {
            self.geschoss_darueber();
            return true;
        }
        if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp)) {
            self.geschoss_wechseln(1);
            return true;
        }
        if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageDown)) {
            self.geschoss_wechseln(-1);
            return true;
        }
        false
    }

    /// N bei aktiver Decke: nächster Modus (Rechteck, Polygon, Raum, Wände).
    /// In einer Deckenöffnung nur Rechteck und Polygon.
    pub(crate) fn decke_modus_weiter(&mut self) {
        use crate::platte::decke::werkzeug::{Modus, Ziel};
        let oeffnung = matches!(self.decke.ziel, Ziel::Oeffnung(_));
        let alle: Vec<Modus> = Modus::ALLE
            .into_iter()
            .filter(|m| !(oeffnung && matches!(m, Modus::Raum | Modus::Waende)))
            .collect();
        let jetzt = alle.iter().position(|m| *m == self.decke.modus).unwrap_or(0);
        self.decke.modus = alle[(jetzt + 1) % alle.len()];
        self.decke.abbrechen();
        self.note(
            format!("Decke · {} · {} · N wechselt", self.decke.modus.titel(), self.decke.modus.hinweis()),
            false,
        );
    }

    /// C bei aktiver Stütze: nächster Modus (Stütze, Raster, Träger).
    pub(crate) fn stuetze_modus_weiter(&mut self) {
        use crate::stuetze::werkzeug::Modus;
        let jetzt = Modus::ALLE.iter().position(|m| *m == self.stuetze.modus).unwrap_or(0);
        self.stuetze.modus = Modus::ALLE[(jetzt + 1) % Modus::ALLE.len()];
        self.stuetze.abbrechen();
        self.note(
            format!("{} · {} · C wechselt", self.stuetze.modus.titel(), self.stuetze.modus.hinweis()),
            false,
        );
    }
}
