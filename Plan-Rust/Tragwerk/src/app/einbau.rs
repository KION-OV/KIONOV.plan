//! Einbau in KIONOV.plan. PLAN besitzt Projekt, Datei und Fenster. Dieser
//! Arbeitsplatz bekommt das Modell als [`Abbild`] und zeichnet die Fläche.
use super::App;
use crate::{plan::Plan, Abbild};
use eframe::egui::Context;
use std::sync::atomic::AtomicBool;

/// Geprüftes Modell ohne Oberfläche. Es entsteht im Hintergrund und wandert
/// danach in den Oberflächen-Thread.
pub struct Gelesen(Plan);

pub struct Arbeitsplatz {
    pub(super) app: App,
}
impl Arbeitsplatz {
    /// Modell lesen und prüfen. Braucht kein Fenster, `stop` bricht ab.
    pub fn lesen(bild: &Abbild, stop: &AtomicBool) -> Result<Gelesen, String> {
        Plan::lesen(bild, stop).map(Gelesen)
    }
    /// Fläche aufbauen. Gehört in den Oberflächen-Thread.
    pub fn aus(c: &Context, modell: Gelesen) -> Self {
        Self {
            app: App::eingebettet(c, modell.0),
        }
    }
    pub fn neu(c: &Context, bild: &Abbild, stop: &AtomicBool) -> Result<Self, String> {
        Ok(Self::aus(c, Self::lesen(bild, stop)?))
    }
    /// Neuer Modellstand. Fachbereich und Auswahl bleiben, eigene Eingaben
    /// nicht. Nur aufrufen, wenn [`Self::offen`] `false` meldet.
    pub fn neu_aufbauen(&mut self, c: &Context, modell: Gelesen) {
        self.app.neu_aufbauen(c, modell.0)
    }
    /// Zeichnet in den freien Bereich des Fensters. Der Stil von PLAN gilt
    /// danach unverändert weiter. `tasten` ist aus, solange in PLAN ein
    /// Dialog oder eine andere Eingabe vorne liegt.
    pub fn zeichnen(&mut self, c: &Context, tasten: bool) {
        let plan = c.style();
        c.set_style(crate::design::im_plan(&plan));
        self.app.tasten = tasten;
        self.app.zeichnen(c);
        c.set_style(plan);
    }
    /// Seit dem letzten gesicherten Stand geändert.
    pub fn offen(&self) -> bool {
        self.app.offen()
    }
    /// Bauteil mit der Kennung aus PLAN auswählen und zeigen.
    pub fn zeigen(&mut self, id: &str) -> Result<(), String> {
        self.app.bauteil_zeigen(id)
    }
    /// Kennung des ausgewählten Bauteils, wenn es im Plan vorkommt.
    pub fn planwahl(&self) -> Option<&str> {
        self.app.planwahl()
    }
    /// „Im Plan zeigen“ wurde seit der letzten Abfrage gewählt.
    pub fn plansprung(&mut self) -> Option<String> {
        self.app.plansprung()
    }
    /// Letzten Arbeitsschritt im Tragwerk zurücknehmen oder wiederholen.
    pub fn verlauf_schritt(&mut self, wiederholen: bool) {
        self.app.verlauf_schritt(wiederholen)
    }
}
