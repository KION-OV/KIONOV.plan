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
    /// STR-13, STR-15 · Stäbe und Stahlliste zum offenen Stand. `None` ohne
    /// Bewehrungsentwurf. Ist das Gesamtsystem nicht bestätigt oder gehört ein
    /// Bereich zu einem anderen Rechenstand, fehlen dessen Stäbe und ein
    /// Hinweis nennt den Grund.
    pub fn bewehrung(&self) -> Result<Option<bewehrung::Bewehrung>, String> {
        let (p, s) = (&self.app.plan, &self.app.stand);
        let Some(akte) = &s.bewehrung else {
            return Ok(None);
        };
        let lauf = s.system.stand(p);
        let mut b = akte.daten.bewehrung(&akte.plan(p)?, &lauf);
        let hinweis = |text: String| bewehrung::schnittstelle::Hinweis {
            bauteil: None,
            text,
        };
        if s.system.bestaetigt != lauf {
            b.staebe.clear();
            b.hinweise.push(hinweis(
                "Das Gesamtsystem ist für diesen Stand nicht bestätigt.".into(),
            ));
            return Ok(Some(b));
        }
        for bereich in bewehrung::Bereich::ALLE {
            if !akte.passt_zu(s, p, bereich) {
                b.staebe.retain(|t| t.bereich != bereich);
                b.hinweise.push(hinweis(format!(
                    "{} gehört zu einem anderen Rechenstand.",
                    bereich.titel()
                )));
            }
        }
        Ok(Some(b))
    }
    /// Seit dem letzten gesicherten Stand geändert.
    pub fn offen(&self) -> bool {
        self.app.offen()
    }
}
