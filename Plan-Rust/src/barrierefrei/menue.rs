//! Bewegungsflächen anlegen und bearbeiten: Rechtsklickmenü an Tür, Möbel,
//! Raum und an der Fläche selbst.
use super::bedienung::Entwurf;
use super::geometrie::{dot, normale};
use super::{lage, Angaben, Auftrag, Bezug, Form, Quelle};
use crate::app::{bold, Plan, SUB};
use crate::kern::{Item, Pt};
use crate::kontext::punkt;
use crate::oeffnung::Wandseite;
use crate::platte::decke::werkzeug::innen;
use eframe::egui::Ui;

impl Plan {
    pub(super) fn bewegung_bearbeiten(&mut self, id: u32) {
        let Some(f) = self.book.barrierefrei.liste.get(&id) else {
            return;
        };
        let entwurf = Entwurf {
            flaeche: Some(id),
            ebene: f.ix(&self.book).unwrap_or(self.book.index()),
            angaben: f.angaben.clone(),
            vorschau: None,
        };
        self.bewegung_waehlen(id);
        self.barrierefrei.wege.zu_den_flaechen();
        self.barrierefrei.entwurf = Some(entwurf);
        self.barrierefrei.fenster = true;
    }
    /// Neue Fläche im Fenster vorbereiten. Das Maß ist leer oder das zuletzt
    /// eingegebene, nie ein Vorgabewert des Programms.
    pub(crate) fn bewegung_neu(&mut self, bezug: Bezug) {
        let (form, quelle) = self.barrierefrei.letzte.clone().unwrap_or((
            Form::Rechteck {
                breite: 0.,
                tiefe: 0.,
            },
            Quelle::default(),
        ));
        self.barrierefrei.gewaehlt = None;
        self.barrierefrei.wege.zu_den_flaechen();
        self.barrierefrei.entwurf = Some(Entwurf {
            flaeche: None,
            ebene: self.book.index(),
            angaben: Angaben {
                name: String::new(),
                form,
                bezug,
                drehung: 0.,
                quelle,
            },
            vorschau: None,
        });
        self.barrierefrei.fenster = true;
    }

    /// Eintrag im Rechtsklickmenü einer Tür. Die Seite folgt dem Klickpunkt.
    pub(crate) fn kontext_bewegung_tuer(&mut self, ui: &mut Ui, tuer: &Item, p: Pt) {
        if !punkt(ui, "Bewegungsfläche an der Tür …", "") {
            return;
        }
        let Some(wand) = crate::app::find(&self.doc, tuer.host) else {
            return;
        };
        let seite = if dot(p - wand.a, normale(wand.b - wand.a)) >= 0. {
            Wandseite::Plus
        } else {
            Wandseite::Minus
        };
        self.bewegung_neu(Bezug::Tuer {
            tuer: tuer.id,
            seite,
            quer: 0.,
            vor: 0.,
        });
    }
    /// Einträge im Rechtsklickmenü eines Raums, an einem Möbel auch für dieses.
    pub(crate) fn kontext_bewegung_raum(&mut self, ui: &mut Ui, p: Pt) {
        let ix = self.book.index();
        let objekt = self
            .book
            .volumes
            .furniture
            .iter()
            .filter(|m| m.ix(&self.book) == Some(ix) && innen(&m.stellflaeche(), p))
            .last()
            .map(|m| (m.id.clone(), m.name().to_string()));
        if let Some((objekt, name)) = objekt {
            if punkt(ui, &format!("Bewegungsfläche an {name} …"), "") {
                self.bewegung_neu(Bezug::Objekt {
                    objekt,
                    quer: 0.,
                    vor: 0.,
                });
            }
        }
        if punkt(ui, "Bewegungsfläche frei im Raum …", "") {
            self.bewegung_neu(Bezug::Frei { mitte: p });
        }
        // BAA-03: Stufenlos verbunden werden nur Geschosse eines Gebäudes.
        if super::umgebung::ebenen(&self.book) > 1
            && punkt(ui, "Rampe oder Aufzug hier anschließen …", "")
        {
            self.anlage_anschliessen(p);
        }
    }
    /// Rechtsklickmenü einer Bewegungsfläche.
    pub(crate) fn kontext_bewegung(&mut self, ui: &mut Ui, id: u32) {
        let Some(f) = self.book.barrierefrei.liste.get(&id).cloned() else {
            ui.close_menu();
            return;
        };
        ui.label(bold(f.titel(), 12.5).color(SUB));
        ui.separator();
        if punkt(ui, "Bewegungsfläche bearbeiten …", "") {
            self.bewegung_bearbeiten(id);
        }
        if !matches!(f.angaben.bezug, Bezug::Frei { .. })
            && punkt(ui, "Vom Bezug lösen", "")
        {
            self.bewegung_loesen(id);
        }
        if punkt(ui, "Bewegungsfläche entfernen", "Entf") {
            self.bewegung_auftrag(Auftrag::Entfernen { flaeche: id });
        }
    }
    /// Die Fläche bleibt liegen und folgt Tür oder Objekt nicht mehr.
    pub(super) fn bewegung_loesen(&mut self, id: u32) {
        let Some(f) = self.book.barrierefrei.liste.get(&id) else {
            return;
        };
        let mut angaben = f.angaben.clone();
        let mut mitte = f.zuletzt;
        if let Ok((_, k)) = lage::lage(&self.doc, &self.book, f) {
            mitte = k.mitte;
            angaben.drehung = k.winkel.rem_euclid(360.);
        }
        angaben.bezug = Bezug::Frei { mitte };
        self.bewegung_auftrag(Auftrag::Aendern {
            flaeche: id,
            angaben,
        });
    }
}
