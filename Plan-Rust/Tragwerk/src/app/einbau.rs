//! Einbau in KIONOV.plan. PLAN besitzt Projekt, Datei und Fenster. Dieser
//! Arbeitsplatz bekommt das Modell als [`Abbild`] und zeichnet die Fläche.
use super::App;
use crate::{plan::Plan, Abbild};
use eframe::egui::Context;
use std::sync::atomic::AtomicBool;

pub struct Arbeitsplatz {
    app: App,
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
    /// STR-18 · Maße, die der Mensch im Tragwerk angenommen hat und die PLAN
    /// im Modell noch ändern muss. Keine Freigabe und keine Schreibrechte.
    pub fn aenderungsauftrag(&self) -> Option<serde_json::Value> {
        let s = &self.app.stand;
        let a = s.bemessung.as_ref()?.offener_auftrag(&s.system)?;
        serde_json::to_value(a).ok()
    }
    /// Seit dem letzten gesicherten Stand geändert.
    pub fn offen(&self) -> bool {
        self.app.offen()
    }
}
