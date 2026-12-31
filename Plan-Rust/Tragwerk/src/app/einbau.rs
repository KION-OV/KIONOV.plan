//! Einbau in KIONOV.plan. PLAN besitzt Projekt, Datei und Fenster. Dieser
//! Arbeitsplatz bekommt das Modell als [`Abbild`] und zeichnet die Fläche.
use super::App;
use crate::{plan::Plan, Abbild};
use eframe::egui::Context;
use std::sync::atomic::AtomicBool;

/// Geprüftes Modell ohne Oberfläche. Es entsteht im Hintergrund und wandert
/// danach in den Oberflächen-Thread.
#[derive(Clone)] // STR-13
pub struct Gelesen(pub(super) Plan);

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
    /// STR-13, STR-15 · Stäbe und Stahlliste zum offenen Stand. `None` ohne
    /// Bewehrungsentwurf. Ist das Gesamtsystem nicht bestätigt oder gehört ein
    /// Bereich zu einem anderen Rechenstand, fehlen dessen Stäbe und ein
    /// Hinweis nennt den Grund.
    pub fn bewehrung(&self) -> Result<Option<bewehrung::Bewehrung>, String> {
        super::sicherung::bewehrung(&self.app.plan, &self.app.stand)
    }
    /// STR-18 · Maße, die der Mensch im Tragwerk angenommen hat und die PLAN
    /// im Modell noch ändern muss. Keine Freigabe und keine Schreibrechte.
    pub fn aenderungsauftrag(&self) -> Option<serde_json::Value> {
        let s = &self.app.stand;
        let a = s.bemessung.as_ref()?.offener_auftrag(&s.system)?;
        serde_json::to_value(a).ok()
    }
    /// STR-18 · Derselbe Auftrag in der Form, die PLAN ausführt.
    pub fn modellauftrag(&self) -> Option<crate::Modellauftrag> {
        let s = &self.app.stand;
        let a = s.bemessung.as_ref()?.offener_auftrag(&s.system)?;
        Some(a.fuer_plan(&s.system))
    }
    /// STR-18 · Kennungen der Fundamente aus dem Auftrag, die im PLAN-Modell
    /// stehen. Gilt nur für die Anzeige und wird nicht gespeichert.
    pub fn fundamente_melden(&mut self, im_modell: std::collections::BTreeSet<String>) {
        self.app.platz.fundamente_melden(im_modell)
    }
    /// STR-18 · Öffnet den Nachweisplan und rechnet Gebäude und
    /// Bemessungslauf. Der Stand muss bestätigt sein und bleibt unverändert.
    /// Wartet auf das Ergebnis, deshalb nur für die Fensterprobe.
    pub fn bemessungslauf_zeigen(&mut self, frist: std::time::Duration) -> Result<(), String> {
        let app = &mut self.app;
        app.fach_oeffnen(39);
        app.raum.aus = true;
        app.platz.bemessen(&app.plan, &app.stand, frist)
    }
    /// STR-18 · Öffnet die Eingabe zur Horizontalkraft am Fundament mit ihrem
    /// Ergebnis. Der Stand bleibt unverändert. Nur für die Fensterprobe.
    pub fn fundamentanschluss_zeigen(&mut self) -> Result<(), String> {
        self.app.fundamentanschluss()
    }
    /// Seit dem letzten gesicherten Stand geändert.
    pub fn offen(&self) -> bool {
        self.app.offen()
    }
    /// Bauteil mit der Kennung aus PLAN auswählen und zeigen.
    pub fn zeigen(&mut self, id: &str) -> Result<(), String> {
        self.app.bauteil_zeigen(id)
    }
    /// Kurzbezeichnungen sind reine Anzeige. Sprünge laufen über den stabilen Schlüssel.
    pub fn planwaende(&mut self, namen: std::collections::BTreeMap<String, String>) {
        self.app.platz.vorlauf.waende = namen;
    }

    pub fn planbefund(&mut self) -> Option<(String, String, Vec<String>)> {
        self.app.platz.vorlauf.sprung.take()
    }

    pub fn wandbefund(&mut self, id: &str) -> Option<(String, String, Vec<String>)> {
        let s = &self.app.stand.system;
        let p = &self.app.plan;
        let v = &mut self.app.platz.vorlauf;
        v.aktualisieren(s, p, &s.stand(p));
        v.befund(id)
    }

    pub fn material_zeigen(&mut self, id: &str) -> Result<(), String> {
        self.zeigen(id)?;
        if !self.app.stand.system.teile.iter().any(|t| t.id == id) {
            return Err("Für dieses Bauteil fehlt die Zuordnung zum Tragsystem.".into());
        }
        self.app.details = true;
        self.app.platz.vorlauf.material_fokus = Some(id.to_owned());
        Ok(())
    }

    pub fn materialangabe(&self, id: &str) -> Option<String> {
        let t = self.app.stand.system.teile.iter().find(|t| t.id == id)?;
        let material = t.material.trim();
        if material.is_empty() {
            return Some("Material offen".to_owned());
        }
        let beleg = t.vorgaben.iter().find_map(|v| match &v.angabe {
            crate::vorgabe::Angabe::Material(m) if m.trim() == material => v.quelle.as_deref(),
            _ => None,
        });
        Some(format!("{material} · {}", beleg.unwrap_or("Quelle offen")))
    }

    /// Kennung des ausgewählten Bauteils, wenn es im Plan vorkommt.
    pub fn planwahl(&self) -> Option<&str> {
        self.app.planwahl()
    }
    /// „Im Plan zeigen“ wurde seit der letzten Abfrage gewählt.
    pub fn plansprung(&mut self) -> Option<String> {
        self.app.plansprung()
    }
    /// STR-17 · In PLAN übernommene Angaben. Sie stehen beim KI-Agenten zur
    /// Auswahl und ändern erst nach der Vorschau etwas.
    pub fn vorgaben(&mut self, liste: Vec<crate::Vorgabe>) {
        self.app.platz.vorgaben(liste)
    }
    /// STR-13 · „Freigaben und Import“ wurde seit der letzten Abfrage
    /// gewählt. Beides liegt im Projekt und gehört deshalb PLAN.
    pub fn projektsprung(&mut self) -> bool {
        std::mem::take(&mut self.app.projektsprung)
    }
    /// Letzten Arbeitsschritt im Tragwerk zurücknehmen oder wiederholen.
    pub fn verlauf_schritt(&mut self, wiederholen: bool) {
        self.app.verlauf_schritt(wiederholen)
    }
}
