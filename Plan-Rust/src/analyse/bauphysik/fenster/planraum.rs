//! Der Fachbereich kennt die Raum-ID. Indizes sind immer nur innerhalb der
//! aktuellen Variante gültig. Auswahl ändert weder Eingaben noch Rechenstände.
use super::*;

pub(in crate::analyse::bauphysik) fn breite_offen(d: &Daten, breite: Option<(u32, f64)>) -> bool {
    breite.is_some_and(|(id, b)| {
        d.studie
            .case()
            .model
            .opening(id)
            .is_none_or(|(_, o)| !b.is_finite() || (o.width() - b).abs() > 1e-8)
    })
}

impl Arbeitsplatz {
    pub(in crate::analyse) fn raum(&self, p: &Plan) -> Option<&str> {
        let d = self.daten.as_ref()?;
        if d.revision != p.revision.current() || d.stand.projekt != p.book.meta.uid {
            return None;
        }
        let s = &d.studie;
        Some(&s.case().model.zones.get(s.zone)?.id)
    }

    pub(in crate::analyse) fn oeffnung(&self) -> Option<u32> {
        let s = &self.daten.as_ref()?.studie;
        let id = s.opening?;
        s.case()
            .model
            .openings()
            .any(|(f, o)| f.from == s.zone && o.id == id)
            .then_some(id)
    }

    pub(in crate::analyse) fn am_plan(
        &mut self,
        raum: &str,
        wand: u32,
        id: u32,
        token: &str,
    ) -> R<()> {
        if let Some(grund) = self.sperre() {
            return Err(grund.into());
        }
        let d = self
            .daten
            .as_ref()
            .ok_or("Bitte das Fachmodell neu laden.")?;
        let m = &d.studie.case().model;
        if !m.openings().any(|(f, o)| {
            f.wall == wand && o.id == id && o.token == token && m.zones[f.from].id == raum
        }) {
            return Err("Diese Öffnung ist im Fachmodell nicht mehr zugeordnet.".into());
        }
        self.waehlen(raum)?;
        self.daten.as_mut().unwrap().studie.opening = Some(id);
        self.breite = None;
        self.seite = 0;
        Ok(())
    }

    pub(in crate::analyse) fn vorschau(&self) -> bool {
        self.entwurf.is_some()
    }

    fn sperre(&self) -> Option<&'static str> {
        if self.lauf.is_some() {
            Some("Vor dem Wechsel die laufende Berechnung abschließen oder abbrechen.")
        } else if self
            .daten
            .as_ref()
            .is_some_and(|d| breite_offen(d, self.breite))
        {
            Some("Die geänderte Fensterbreite zuerst prüfen oder zurücksetzen.")
        } else {
            None
        }
    }

    pub(in crate::analyse) fn waehlen(&mut self, id: &str) -> R<()> {
        let Some(d) = &self.daten else {
            self.vorwahl = Some(id.to_owned());
            return Ok(());
        };
        let s = &d.studie;
        let i = s
            .case()
            .model
            .zones
            .iter()
            .position(|z| z.id == id)
            .ok_or("Der gewählte Raum fehlt im Fachmodell. Bitte die Raumzuordnung prüfen.")?;
        if s.zone == i {
            return Ok(());
        }
        if let Some(grund) = self.sperre() {
            return Err(grund.into());
        }
        let s = &mut self.daten.as_mut().unwrap().studie;
        s.zone = i;
        s.opening = None;
        self.breite = None;
        self.schnitt = 0;
        self.zeit = 0;
        Ok(())
    }

    pub(super) fn raumkopf(&mut self, ui: &mut Ui) {
        let sperre = self.sperre();
        let d = self.daten.as_mut().unwrap();
        let s = &mut d.studie;
        let mut ziel = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(&s.project.name);
            ui.label(format!(
                "{} · Index {} · Eingabe {} · Datei {}",
                s.project.sheet,
                s.case().model.revision,
                d.revision,
                d.datei
                    .map_or("ungespeichert".to_owned(), |v| v.to_string())
            ));
            ui.add_enabled_ui(sperre.is_none(), |ui| {
                for i in 0..2 {
                    ui.selectable_value(&mut s.selected, i, &s.project.cases[i].name);
                }
                let m = &s.project.cases[s.selected].model;
                ComboBox::from_id_salt("bp_raum")
                    .selected_text(&m.zones[s.zone].name)
                    .show_ui(ui, |ui| {
                        for (i, z) in m.zones.iter().enumerate() {
                            if ui
                                .selectable_label(i == s.zone, &z.name)
                                .on_hover_text(&z.id)
                                .clicked()
                            {
                                ziel = Some(z.id.clone());
                            }
                        }
                    });
            })
            .response
            .on_disabled_hover_text(sperre.unwrap_or_default());
        });
        if let Some(id) = ziel {
            if let Err(grund) = self.waehlen(&id) {
                self.meldung = grund;
            }
        }
    }
}
