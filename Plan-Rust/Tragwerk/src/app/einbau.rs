//! Einbau in KIONOV.plan. PLAN besitzt Projekt, Datei und Fenster. Dieser
//! Arbeitsplatz bekommt das Modell als [`Abbild`] und zeichnet die Fläche.
use super::App;
use crate::{plan::Plan, Abbild};
use eframe::egui::Context;
use std::sync::atomic::AtomicBool;

pub struct Arbeitsplatz {
    pub(super) app: App, // STR-13: für sicherung.rs
}
impl Arbeitsplatz {
    pub fn neu(c: &Context, bild: &Abbild, stop: &AtomicBool) -> Result<Self, String> {
        let p = Plan::lesen(bild, stop)?;
        Ok(Self {
            app: App::neu(c, p, false, None),
        })
    }
    pub fn zeichnen(&mut self, c: &Context) {
        self.app.zeichnen(c);
    }
    /// Seit dem letzten gesicherten Stand geändert.
    pub fn offen(&self) -> bool {
        self.app.offen()
    }
}
