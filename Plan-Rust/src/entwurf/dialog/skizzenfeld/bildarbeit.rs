//! Lokale Bildarbeit. Es wird nur die freigegebene Datei bzw. der gerade
//! sichtbare Ausschnitt gelesen. Die Aufgabe besitzt keinen Modellzugriff.
use super::*;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

pub(super) enum Schritt {
    Laden(PathBuf),
    Zuschneiden,
    Vorschlag,
    Spur(Vec<XY>),
    Teil(XY),
}
enum Ergebnis {
    Ecken(linien::strich::Vorschlag),
    Gelesen {
        bild: Option<Arc<Photo>>,
        original: bool,
        linien: R<linien::Lines>,
    },
}

pub(super) struct Arbeit {
    titel: &'static str,
    rueckgabe: Receiver<R<Ergebnis>>,
}

impl Pad {
    pub(super) fn starten(&mut self, ui: &Ui, schritt: Schritt) -> R<()> {
        if self.arbeit.is_some() {
            return Err("Die Skizze wird bereits gelesen.".into());
        }
        let (tx, rx) = channel();
        let anzeige = ui.ctx().clone();
        let bild = self.state.1.clone();
        let raum = self.state.0.room;
        let ecken = self.pending.clone();
        let anteil = self.use_ratio.then_some(self.ratio);
        let titel = match &schritt {
            Schritt::Laden(_) => "Bild lesen und Wände suchen",
            Schritt::Zuschneiden => "Zeichnung entzerren und Wände suchen",
            Schritt::Vorschlag => "Wände und Öffnungen suchen",
            Schritt::Teil(_) => {
                if raum {
                    "Raumgrenze suchen"
                } else {
                    "Zusammenhängende Räume suchen"
                }
            }
            Schritt::Spur(_) => "Linien an den gesetzten Ecken suchen",
        };
        std::thread::Builder::new()
            .name("PlanSkizze".into())
            .spawn(move || {
                let wert = (|| -> R<Ergebnis> {
                    let (vorlage, original, ersetzen) = match schritt {
                        Schritt::Laden(p) => (
                            Arc::new(Photo::load(&quelle::read(&p, 20 * 1024 * 1024)?)?),
                            true,
                            true,
                        ),
                        Schritt::Zuschneiden => (
                            Arc::new(Self::entzerren(bild.as_deref(), &ecken, anteil)?),
                            false,
                            true,
                        ),
                        Schritt::Vorschlag => (bild.ok_or("Zuerst das Bild laden.")?, false, false),
                        Schritt::Teil(p) => {
                            let g = bild.ok_or("Zuerst das Bild laden.")?;
                            return Ok(Ergebnis::Gelesen {
                                bild: None,
                                original: false,
                                linien: linien::waehlen(&g.gray, p, raum),
                            });
                        }
                        Schritt::Spur(ring) => {
                            let g = bild.ok_or("Zuerst das Bild laden.")?;
                            return Ok(Ergebnis::Ecken(linien::strich::folgen(&g.gray, &ring)?));
                        }
                    };
                    let linien = linien::detect(&vorlage.gray, raum);
                    Ok(Ergebnis::Gelesen {
                        bild: ersetzen.then_some(vorlage),
                        original,
                        linien,
                    })
                })();
                if tx.send(wert).is_ok() {
                    anzeige.request_repaint();
                }
            })
            .map_err(|_| "Die Bildanalyse konnte nicht gestartet werden.")?;
        self.arbeit = Some(Arbeit {
            titel,
            rueckgabe: rx,
        });
        Ok(())
    }

    pub(super) fn fortsetzen(&mut self, ui: &mut Ui) -> R<()> {
        let Some(s) = self.arbeit.as_ref() else {
            return Ok(());
        };
        let fertig = match s.rueckgabe.try_recv() {
            Ok(wert) => wert,
            Err(TryRecvError::Disconnected) => {
                Err("Bildanalyse unterbrochen. Die Skizze bleibt erhalten.".into())
            }
            Err(TryRecvError::Empty) => {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(s.titel);
                });
                if ui.button("Abbrechen").clicked() {
                    self.arbeit = None;
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(150));
                return Ok(());
            }
        };
        self.arbeit = None;
        match fertig? {
            Ergebnis::Ecken(v) => {
                self.spur = Some(v);
                self.hidden = false;
            }
            Ergebnis::Gelesen {
                bild,
                original,
                linien,
            } => {
                if let Some(bild) = bild {
                    if original {
                        self.state.2 = Some(bild.clone());
                    }
                    self.source(Some(bild), self.state.0.level);
                }
                self.gefunden(linien?);
            }
        }
        ui.ctx().request_repaint();
        Ok(())
    }

    pub(super) fn entzerren(
        bild: Option<&Photo>,
        punkte: &[XY],
        verhaeltnis: Option<f64>,
    ) -> R<Photo> {
        use crate::papierplan::{Entzerrung, Format, Grau};
        let corners: [XY; 4] = punkte.try_into().map_err(|_| "Vier Ecken setzen.")?;
        let img = &bild.ok_or("Bild laden.")?.gray;
        let g = Grau::aus(
            img.width() as usize,
            img.height() as usize,
            img.as_raw().clone(),
        )?;
        let fmt = verhaeltnis.map_or(Format::WieImBild, Format::Eigen);
        let e = Entzerrung::neu(corners.map(point), fmt)?;
        let out = e.raster(&g, 1.)?;
        Photo::load(&out.png()?)
    }
}
