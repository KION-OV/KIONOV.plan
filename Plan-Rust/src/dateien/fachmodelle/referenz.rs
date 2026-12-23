//! KOD-03 · Referenzstände der eigenen Fachmodelle im Dialog „Fachmodelle“.
//! Jede Zeile zeigt, ob Fingerabdruck und Lagebezug noch zum freigegebenen
//! Stand passen.
use super::*;
use crate::modellkern::fachstand::referenz::{bewerten, Referenzstand, Zustand, OHNE_BEZUG};

/// So viele Gründe zeigt eine Zeile. Der Rest wird gezählt.
const GRUENDE: usize = 6;

fn standtext(r: &Referenzstand) -> String {
    let kurz: String = r.fingerabdruck.chars().take(12).collect();
    format!(
        "Stand {} · Fingerabdruck {kurz} · Lagebezug {}, {}",
        r.freigabe, r.bezug.crs, r.bezug.height
    )
}
impl Plan {
    /// `bestaetigt` übernimmt genau den Bezug, dessen Abweichungen zu sehen sind.
    pub(super) fn referenz_festhalten(&mut self, bestaetigt: bool) -> Res<()> {
        let bezug = match &self.files.fach.lage {
            Some(Ok(Some(u))) if bestaetigt => u.bezug.clone(),
            _ => None,
        };
        let r = self
            .files
            .fach
            .zugriff
            .as_mut()
            .ok_or("Für dieses Projekt wird kein Schreibrecht gehalten.")?
            .referenz_setzen(bezug.as_ref())?;
        self.note(
            format!("Referenzstand festgehalten. {}.", standtext(&r)),
            false,
        );
        Ok(())
    }
    /// Zustand des Referenzstands unter der Zeile eines Fachmodells.
    pub(super) fn referenz_ui(
        &self,
        ui: &mut Ui,
        u: &Uebersicht,
        l: &Lage,
        eigen: bool,
        wunsch: &mut Option<Wunsch>,
    ) {
        let mut zustand = None;
        match &l.referenz {
            None => {
                ui.label(txt("Kein Referenzstand festgehalten."));
            }
            Some(r) => {
                let b = bewerten(r, l, u.bezug.as_ref());
                let (titel, farbe) = match b.zustand {
                    Zustand::Aktuell => ("Referenzstand aktuell", TEAL),
                    Zustand::Veraltet => ("Referenzstand veraltet", WARNUNG),
                    Zustand::Blockiert => ("Referenzstand blockiert", RED),
                };
                ui.label(bold(titel, 13.).color(farbe));
                ui.label(txt(standtext(r)));
                for g in b.gruende.iter().take(GRUENDE) {
                    ui.label(txt(format!("• {g}")).color(farbe));
                }
                if b.gruende.len() > GRUENDE {
                    let rest = b.gruende.len() - GRUENDE;
                    ui.label(txt(format!("und {rest} weitere")).color(farbe));
                }
                zustand = Some(b.zustand);
            }
        }
        if !eigen || zustand == Some(Zustand::Aktuell) {
            return;
        }
        if l.offen || self.dirty() {
            ui.label(txt("Festhalten lässt sich nur ein veröffentlichter Stand."));
        } else if u.bezug.is_none() {
            // Bei einem blockierten Stand steht der Grund schon oben.
            if zustand.is_none() {
                ui.label(txt(OHNE_BEZUG));
            }
        } else if zustand == Some(Zustand::Blockiert) {
            if ui
                .button("Geänderten Lagebezug bestätigen")
                .on_hover_text("Erst bestätigen, wenn das Fachmodell im heutigen Bezug nachweislich richtig liegt. Das Modell wird dabei nicht verschoben.")
                .clicked()
            {
                *wunsch = Some(Wunsch::Referenz(true));
            }
        } else if ui
            .button("Referenzstand festhalten")
            .on_hover_text("Hält freigegebenen Stand, Fingerabdruck und Lagebezug fest.")
            .clicked()
        {
            *wunsch = Some(Wunsch::Referenz(false));
        }
    }
}
