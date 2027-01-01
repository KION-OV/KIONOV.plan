//! STR-07: Begründete Angabe, dass eine Platte keinen Durchstanznachweis
//! braucht. Sie rechnet nichts, sondern hält Entscheidung und Beleg fest. Sie
//! gilt nur für die Fläche, den Umriss und den PLAN-Stand der Bestätigung.
use super::*;
use eframe::egui;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Angabe {
    pub grund: String,
    pub beleg: String,
    /// Prüfwert der Bestätigung. Leer, solange die Angabe Entwurf ist.
    pub stand: String,
}
fn belegt(s: &str) -> bool {
    (5..=2000).contains(&s.trim().len())
}
impl Feld {
    /// Ein Verzicht wegen reiner Linienlager gilt nur für die bestätigte
    /// Last- und Auflagersituation. Eine andere Matte ändert diese nicht.
    fn stanzbezug(&self, a: &Angabe) -> String {
        hash(&(
            "Ohne Durchstanzen/2",
            &self.id,
            &self.ringe_mm,
            self.herkunft
                .as_ref()
                .map(|h| (&h.id, &h.modell, &h.snapshot, &h.lauf, &h.stand)),
            &a.grund,
            &a.beleg,
        ))
    }
    /// `None` für Wände und bei angelegtem Nachweis, der immer Vorrang hat.
    /// Sonst die gültige Angabe oder der Grund, warum der Punkt offen ist.
    pub(super) fn ohne_durchstanzen(&self) -> Option<R<&Angabe>> {
        if self.eingabe.wand || self.durchstanzen.is_some() {
            return None;
        }
        Some(match &self.stanzverzicht {
            None => Err("Erfordernis und Nachweis für Durchstanzen prüfen.".into()),
            Some(a) if !belegt(&a.grund) || !belegt(&a.beleg) => {
                Err("Durchstanzen nicht erforderlich · Begründung und Beleg ergänzen.".into())
            }
            Some(a) if a.stand.is_empty() => {
                Err("Durchstanzen nicht erforderlich · Angabe bestätigen.".into())
            }
            Some(a) if a.stand != self.stanzbezug(a) => Err(
                "Durchstanzen nicht erforderlich · Fläche, Gebäudelauf oder Begründung haben sich geändert. Angabe neu bestätigen.".into(),
            ),
            Some(a) => Ok(a),
        })
    }
    pub(super) fn stanzverzicht_bestaetigen(&mut self) -> R<()> {
        let mut a = self.stanzverzicht.clone().ok_or("Begründung fehlt.")?;
        if !belegt(&a.grund) || !belegt(&a.beleg) {
            return Err("Begründung und Beleg mit mindestens fünf Zeichen angeben.".into());
        }
        a.stand = self.stanzbezug(&a);
        self.stanzverzicht = Some(a);
        Ok(())
    }
}
pub(super) fn zeigen(ui: &mut egui::Ui, f: &mut Feld) {
    if f.eingabe.wand || f.durchstanzen.is_some() {
        return;
    }
    ui.separator();
    ui.strong("Durchstanzen nicht erforderlich");
    if f.stanzverzicht.is_none() {
        ui.label("Nur wählen, wenn weder Stützen noch andere konzentrierte Lasten oder Auflager einen Nachweis verlangen.");
        if ui.button("Begründung angeben").clicked() {
            f.stanzverzicht = Some(Angabe::default());
        }
        return;
    }
    let Some(a) = f.stanzverzicht.as_mut() else {
        return;
    };
    for (name, wert) in [
        ("Begründung", &mut a.grund),
        ("Beleg, zum Beispiel Plan oder Bericht", &mut a.beleg),
    ] {
        let l = ui.label(name);
        ui.add(egui::TextEdit::singleline(wert).desired_width(f32::INFINITY))
            .labelled_by(l.id);
    }
    let vollstaendig = belegt(&a.grund) && belegt(&a.beleg);
    match f.ohne_durchstanzen() {
        Some(Ok(_)) => ui.label("Bestätigt für diese Fläche und diesen Gebäudelauf."),
        Some(Err(x)) => ui.label(x),
        None => return,
    };
    ui.horizontal_wrapped(|ui| {
        let offen = !matches!(f.ohne_durchstanzen(), Some(Ok(_)));
        if ui
            .add_enabled(
                offen && vollstaendig,
                egui::Button::new("Angabe bestätigen"),
            )
            .clicked()
        {
            // Unvollständige Angaben sperrt bereits die Schaltfläche.
            let _ = f.stanzverzicht_bestaetigen();
        }
        if ui.button("Begründung entfernen").clicked() {
            f.stanzverzicht = None;
        }
    });
}
