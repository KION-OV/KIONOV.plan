//! Lokale Bildarbeit. Es wird nur die freigegebene Datei bzw. der gerade
//! sichtbare Ausschnitt gelesen. Die Aufgabe besitzt keinen Modellzugriff.
use super::*;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

pub(super) enum Schritt {
    Laden(PathBuf),
    Zuschneiden,
    Vorschlag,
    Spur(Vec<XY>, bool),
    Teil(XY),
    Aufteilen(raumplan::Wunsch),
}
enum Ergebnis {
    Geteilt(u64, Sketch, Vec<Sketch>),
    Ecken(linien::strich::Vorschlag),
    Gelesen {
        bild: Option<Arc<Photo>>,
        original: bool,
        fein: Option<Arc<crate::papierplan::Grau>>,
        linien: R<linien::Lines>,
    },
}

pub(super) struct Arbeit {
    titel: &'static str,
    rueckgabe: Receiver<R<Ergebnis>>,
    stoppen: Arc<std::sync::atomic::AtomicBool>,
}
impl Drop for Arbeit {
    fn drop(&mut self) {
        self.stoppen
            .store(true, std::sync::atomic::Ordering::Release);
    }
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
        let detail = if self.fein {
            self.vollbild().cloned()
        } else {
            None
        };
        let ecken = self.pending.clone();
        let anteil = self.use_ratio.then_some(self.ratio);
        let stoppen = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ende = stoppen.clone();
        let titel = match &schritt {
            Schritt::Aufteilen(_) => "Raumflächen, Öffnungen und Verbindungen prüfen",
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
            Schritt::Spur(..) => "Linien an den gesetzten Ecken suchen",
        };
        std::thread::Builder::new()
            .name("PlanSkizze".into())
            .spawn(move || {
                let wert = (|| -> R<Ergebnis> {
                    let mut fein = None;
                    let (vorlage, original, ersetzen) = match schritt {
                        Schritt::Aufteilen(a) => {
                            let entwurf = a.rechnen(&ende)?;
                            return Ok(Ergebnis::Geteilt(a.epoch, a.basis, entwurf));
                        }
                        Schritt::Laden(p) => {
                            let (klein, gross) =
                                Photo::lesen(&quelle::read(&p, 20 * 1024 * 1024)?, true)?;
                            fein = gross;
                            (Arc::new(klein), true, true)
                        }
                        Schritt::Zuschneiden => (
                            Arc::new(Self::ausschnitt(
                                bild.as_deref(),
                                &ecken,
                                anteil,
                                detail.as_deref(),
                            )?),
                            false,
                            true,
                        ),
                        Schritt::Vorschlag => (bild.ok_or("Zuerst das Bild laden.")?, false, false),
                        Schritt::Teil(p) => {
                            let g = bild.ok_or("Zuerst das Bild laden.")?;
                            return Ok(Ergebnis::Gelesen {
                                bild: None,
                                original: false,
                                fein: None,
                                linien: linien::waehlen(&g.gray, p, raum),
                            });
                        }
                        Schritt::Spur(ring, blass) => {
                            let g = bild.ok_or("Zuerst das Bild laden.")?;
                            let spur = if blass {
                                linien::strich::blass(&g.gray, &ring)?
                            } else {
                                linien::strich::folgen(&g.gray, &ring)?
                            };
                            return Ok(Ergebnis::Ecken(spur));
                        }
                    };
                    let linien = linien::detect(&vorlage.gray, raum);
                    Ok(Ergebnis::Gelesen {
                        bild: ersetzen.then_some(vorlage),
                        original,
                        fein,
                        linien,
                    })
                })();
                if tx.send(wert).is_ok() {
                    anzeige.request_repaint();
                }
            })
            .map_err(|_| "Die Bearbeitung konnte nicht gestartet werden.")?;
        self.arbeit = Some(Arbeit {
            titel,
            rueckgabe: rx,
            stoppen,
        });
        Ok(())
    }

    pub(super) fn fortsetzen(&mut self, ui: &mut Ui, p: &Plan, plot: Option<&Plot>) -> R<()> {
        let Some(s) = self.arbeit.as_ref() else {
            return Ok(());
        };
        let fertig = match s.rueckgabe.try_recv() {
            Ok(wert) => wert,
            Err(TryRecvError::Disconnected) => {
                Err("Bearbeitung unterbrochen. Die Skizze bleibt erhalten.".into())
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
            Ergebnis::Geteilt(epoch, basis, entwurf) => {
                if p.revision.epoch() != epoch || self.state.0 != basis {
                    return Err(
                        "Modell oder Skizze geändert. Die Raumaufteilung erneut prüfen.".into(),
                    );
                }
                let auswahl = aufteilungen::Vergleich::neu(epoch, &self.teilung, entwurf, p, plot)?;
                self.state.0 = auswahl.erste();
                self.varianten = Some(auswahl);
                self.selected = None;
                self.reset_tool(Tool::Move);
            }
            Ergebnis::Ecken(v) => {
                self.spur = Some(v);
                self.hidden = false;
            }
            Ergebnis::Gelesen {
                bild,
                original,
                fein,
                linien,
            } => {
                if let Some(bild) = bild {
                    if original {
                        self.original = fein.map(|g| (Arc::downgrade(&bild), g));
                        self.fein = false;
                        self.state.2 = Some(bild.clone());
                    }
                    self.source(Some(bild), self.state.0.level);
                    // Ein lesbares Blatt mit mehreren Plänen braucht eine
                    // Auswahl. Die Originalvorlage bleibt unangetastet.
                    if linien.as_ref().is_err_and(|e| e == linien::MEHRERE_GRUNDRISSE) {
                        self.reset_tool(Tool::Crop);
                        self.mehrere_grundrisse = true;
                        ui.ctx().request_repaint();
                        return Ok(());
                    }
                }
                self.gefunden(linien?);
            }
        }
        ui.ctx().request_repaint();
        Ok(())
    }

    pub(super) fn vollbild(&self) -> Option<&Arc<crate::papierplan::Grau>> {
        let (klein, gross) = self.original.as_ref()?;
        if Arc::ptr_eq(&klein.upgrade()?, self.state.1.as_ref()?) {
            Some(gross)
        } else {
            None
        }
    }

    pub(super) fn entzerren(
        bild: Option<&Photo>,
        punkte: &[XY],
        verhaeltnis: Option<f64>,
    ) -> R<Photo> {
        Self::ausschnitt(bild, punkte, verhaeltnis, None)
    }
    pub(super) fn ausschnitt(
        bild: Option<&Photo>,
        punkte: &[XY],
        verhaeltnis: Option<f64>,
        original: Option<&crate::papierplan::Grau>,
    ) -> R<Photo> {
        use crate::papierplan::{Entzerrung, Format, Grau};
        let corners: [XY; 4] = punkte.try_into().map_err(|_| "Vier Ecken setzen.")?;
        let img = &bild.ok_or("Bild laden.")?.gray;
        let vorschau;
        let g = if let Some(g) = original {
            g
        } else {
            vorschau = Grau::aus(
                img.width() as usize,
                img.height() as usize,
                img.as_raw().clone(),
            )?;
            &vorschau
        };
        let sx = g.b as f64 / img.width() as f64;
        let sy = g.h as f64 / img.height() as f64;
        let ecken = corners.map(|[x, y]| point([x * sx, y * sy]));
        let fmt = verhaeltnis.map_or(Format::WieImBild, Format::Eigen);
        let e = Entzerrung::neu(ecken, fmt)?;
        let out = e.raster(g, e.feinster().max(1.))?;
        Photo::ausschnitt(out)
    }
}
