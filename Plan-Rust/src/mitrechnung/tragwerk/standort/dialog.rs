//! Dialog „Schnee und Wind am Standort“. Er stellt nur einen [`Auftrag`]
//! zusammen, geändert wird das Projekt erst mit „Übernehmen“.
use super::{landname, lage, zahl, zonen, Auftrag, Eigen, Standortlasten, IT, R};
use crate::{app::*, detail_ui::button};
use eframe::egui::*;
use tragwerk::ueberschlag::standort::Zone;

const LAENDER: [&str; 4] = ["DE", "IT", "AT", "CH"];

/// Eingabe für Schnee oder Wind: Zone oder eigener Wert.
#[derive(Clone, Debug, Default, PartialEq)]
struct Teil {
    zone: String,
    eigen: bool,
    wert: String,
    quelle: String,
}
impl Teil {
    fn neu(zone: &str, eigen: Option<&Eigen>) -> Self {
        Self {
            zone: zone.into(),
            eigen: eigen.is_some(),
            wert: eigen.map(|e| zahl(e.wert, 2)).unwrap_or_default(),
            quelle: eigen.map(|e| e.quelle.clone()).unwrap_or_default(),
        }
    }
    /// Zone und eigener Wert, von denen höchstens eines gesetzt ist.
    fn lesen(&self, was: &str) -> R<(String, Option<Eigen>)> {
        if !self.eigen {
            return Ok((self.zone.clone(), None));
        }
        let leer = self.wert.trim().is_empty() && self.quelle.trim().is_empty();
        if leer {
            return Ok(Default::default());
        }
        let wert = self.wert.trim().replace(',', ".").parse().map_err(|_| format!("{was}: eine Zahl eingeben."))?;
        Ok((String::new(), Some(Eigen { wert, quelle: self.quelle.trim().into() })))
    }
}
#[derive(Clone, Debug, Default)]
pub(in crate::mitrechnung) struct Entwurf {
    land: String,
    schnee: Teil,
    wind: Teil,
    gelaende: String,
    fehler: String,
}
impl Entwurf {
    fn neu(w: &Standortlasten, land: &str) -> Self {
        Self {
            land: if w.land.is_empty() { land.into() } else { w.land.clone() },
            schnee: Teil::neu(&w.schneezone, w.schnee.as_ref()),
            wind: Teil::neu(&w.windzone, w.wind.as_ref()),
            gelaende: w.gelaende.clone(),
            fehler: String::new(),
        }
    }
    fn auftrag(&self) -> R<Auftrag> {
        let (schneezone, schnee) = self.schnee.lesen("Schnee")?;
        let (windzone, wind) = self.wind.lesen("Wind")?;
        Ok(Auftrag::Festlegen {
            land: self.land.clone(),
            schneezone,
            windzone,
            gelaende: self.gelaende.clone(),
            schnee,
            wind,
        })
    }
}

fn absatz(ui: &mut Ui, t: impl Into<String>) {
    ui.add(Label::new(txt(t)).wrap());
}
fn auswahl(ui: &mut Ui, id: &str, liste: &[Zone], land: &str, leer: &str, code: &mut String) {
    let name = |c: &str| zonen::finde(liste, land, c).map_or(leer, |z| z.name);
    ComboBox::from_id_salt(id).width(ui.available_width().min(360.)).selected_text(name(code)).show_ui(ui, |ui| {
        ui.selectable_value(code, String::new(), leer);
        for z in liste.iter().filter(|z| z.land == land) {
            ui.selectable_value(code, z.code.into(), z.name);
        }
    });
}
/// Zone oder eigener Wert. Ohne Zonen für das Land bleibt nur der Wert.
fn teil(ui: &mut Ui, id: &str, zonen: &[Zone], land: &str, t: &mut Teil) {
    if zonen.iter().any(|z| z.land == land) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut t.eigen, false, "Zone");
            ui.selectable_value(&mut t.eigen, true, "Eigener Wert");
        });
    } else {
        t.eigen = true;
    }
    if !t.eigen {
        auswahl(ui, id, zonen, land, "Noch nicht gewählt", &mut t.zone);
        return;
    }
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut t.wert).id_salt((id, "wert")).desired_width(70.));
        ui.label(txt("kN/m²"));
        let breite = ui.available_width();
        ui.add(
            TextEdit::singleline(&mut t.quelle)
                .id_salt((id, "quelle"))
                .hint_text("Quelle, etwa Auskunft der Gemeinde")
                .desired_width(breite),
        );
    });
}

impl Plan {
    pub(crate) fn standortlasten_oeffnen(&mut self) {
        let land = super::land_aus(&self.book.regelwerk.bezug.gebiet.land).unwrap_or_default();
        self.mitrechnung.standort = Some(Entwurf::neu(&self.book.standortlasten, land));
    }
    /// Einmal je Bild. Ohne geöffneten Entwurf passiert nichts.
    pub(in crate::mitrechnung) fn standortlasten_dialog(&mut self, c: &Context) {
        let Some(mut e) = self.mitrechnung.standort.take() else { return };
        let hoehe = lage(&self.doc, &self.book).hoehe;
        let (mut auftrag, mut zu) = (None, false);
        let gewaehlt = !self.book.standortlasten.is_empty();
        let flaeche = c.screen_rect().size();
        let modal = Modal::new(Id::new("standortlasten"))
            .frame(Frame::new().fill(WHITE).stroke(Stroke::new(1f32, EDGE)).corner_radius(9).inner_margin(16))
            .show(c, |ui| {
                ui.set_width((flaeche.x - 60.).clamp(260., 460.));
                ui.label(bold("Schnee und Wind am Standort", 16.).color(INK));
                ScrollArea::vertical().max_height((flaeche.y - 170.).max(140.)).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.;
                    absatz(ui, "Damit rechnen Dach und Tragwerk beim Zeichnen mit. Die Angaben gelten für das ganze Projekt.");
                    absatz(ui, match hoehe {
                        Some((h, woher)) => format!("Meereshöhe: {} m {woher}", zahl(h, 0)),
                        None => "Meereshöhe fehlt. Sie kommt aus der Vermessung oder dem Gelände.".into(),
                    });
                    ui.add_space(4.);
                    ui.label(bold("Land", 13.));
                    ui.horizontal_wrapped(|ui| {
                        for l in LAENDER {
                            if ui.selectable_label(e.land == l, landname(l)).clicked() && e.land != l {
                                // Zonen gelten nur in ihrem Land.
                                e.land = l.into();
                                (e.schnee.zone, e.wind.zone, e.gelaende) = Default::default();
                            }
                        }
                    });
                    if e.land.is_empty() {
                        return;
                    }
                    ui.add_space(4.);
                    ui.label(bold("Schnee", 13.));
                    absatz(ui, "In höheren Schneezonen liegt im Winter mehr Schnee auf dem Dach. Welche Zone gilt, weiß die Gemeinde oder das Bauamt.");
                    teil(ui, "schnee", &zonen::SCHNEEZONEN, &e.land, &mut e.schnee);
                    if e.schnee.eigen {
                        absatz(ui, "Gemeint ist die Last am Boden, nicht auf dem Dach.");
                    }
                    ui.add_space(4.);
                    ui.label(bold("Wind", 13.));
                    absatz(ui, "Wind drückt auf das Dach und kann es anheben. In höheren Windzonen und am Meer ist er stärker.");
                    teil(ui, "wind", &zonen::WINDZONEN, &e.land, &mut e.wind);
                    if e.wind.eigen {
                        absatz(ui, "Gemeint ist der Druck einer Böe auf Dachhöhe.");
                    }
                    if e.land == IT && !e.wind.eigen {
                        ui.label(bold("Umgebung des Hauses", 13.));
                        auswahl(ui, "umgebung", &zonen::GELAENDE, IT, "Angenommen als offenes Feld", &mut e.gelaende);
                        absatz(ui, "Im Zweifel die offenere Umgebung wählen.");
                    }
                    if e.land == IT {
                        absatz(ui, "Steht die Provinz unter „Regelprofile“ als Region im Projekt, ergibt sich die Schneezone aus dem Gesetz.");
                    }
                });
                if !e.fehler.is_empty() {
                    ui.add(Label::new(txt(&e.fehler).color(RED)).wrap());
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if button(ui, 120., "Übernehmen", true).clicked() {
                        auftrag = Some(e.auftrag());
                    }
                    zu = button(ui, 104., "Abbrechen", false).clicked();
                    if gewaehlt && button(ui, 120., "Wahl löschen", false).clicked() {
                        auftrag = Some(Ok(Auftrag::Loeschen));
                    }
                });
            });
        if zu || modal.should_close() {
            return;
        }
        if let Some(a) = auftrag {
            match a.and_then(|a| self.standortlasten_aendern(&a)) {
                Ok(t) => {
                    self.note(t, false);
                    return;
                }
                Err(f) => e.fehler = f,
            }
        }
        self.mitrechnung.standort = Some(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entwurf_wird_zum_auftrag() {
        let wahl = Standortlasten {
            land: "IT".into(),
            schneezone: "I-A".into(),
            gelaende: "C".into(),
            wind: Some(Eigen { wert: 0.8, quelle: "Messung".into() }),
            ..Default::default()
        };
        let mut e = Entwurf::neu(&wahl, "DE");
        assert_eq!(e.auftrag().unwrap().wahl(None).unwrap(), wahl);
        e.wind.wert = "viel".into();
        assert!(e.auftrag().is_err());
        // Ein leeres Wertfeld heißt „keine Angabe“ und nie null.
        (e.wind.wert, e.wind.quelle) = Default::default();
        assert!(e.auftrag().unwrap().wahl(None).unwrap().wind.is_none());
    }
}
