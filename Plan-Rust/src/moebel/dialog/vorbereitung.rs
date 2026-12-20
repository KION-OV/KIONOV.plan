//! Genau eine unveröffentlichte Werkstattkopie pro Projekt. Der Rechenauftrag
//! erhält nur das Möbel. Ein späteres Ergebnis ändert den Plan nicht.
use super::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

type Ready = Result<(Box<werkstatt::Studio>, String), String>;
enum State {
    Running(Receiver<Ready>),
    Finished(Ready),
}
pub(super) struct Preparation {
    source: Piece,
    room: String,
    it: bool,
    state: State,
}

fn tr(it: bool, de: &'static str, ita: &'static str) -> &'static str {
    if it {
        ita
    } else {
        de
    }
}
fn stale(it: bool) -> String {
    tr(
        it,
        "Möbel geändert oder entfernt. Kopie verwerfen und neu vorbereiten.",
        "Mobile modificato o rimosso. Scarta la copia e preparala di nuovo.",
    )
    .into()
}
fn missing(it: bool) -> String {
    tr(it, "Keine vorbereitete Kopie.", "Nessuna copia preparata.").into()
}

fn calculate(f: &Piece, material: Option<&str>, fill: Option<&str>, edge: bool, it: bool) -> Ready {
    let mut studio = Box::new(werkstatt::Studio::from_asset(f, 0)?);
    let (count, filled) = studio.prepare_with_fill(material, edge, fill)?;
    let (sheets, over, free) = studio.cut_check()?;
    let mut report = if it {
        format!("{count} pezzi · {sheets} pannelli · {free} senza supporto · {over} fuori formato")
    } else {
        format!("{count} Teile · {sheets} Rohplatten · {free} ohne Träger · {over} zu groß")
    };
    if let Some(name) = material {
        report += tr(it, " · Korpus ", " · Scocca ");
        report += if name == "garnica" { "Garnica" } else { "WISA" };
    }
    if let Some(name) = fill {
        let brand = if name == "garnica" { "Garnica" } else { "WISA" };
        report += &format!(" · {brand} {filled} {}", tr(it, "ergänzt", "assegnati"));
    }
    if edge {
        report += tr(it, " · Sichtkanten 1 mm", " · Bordi a vista 1 mm");
    }
    Ok((studio, report))
}

impl Plan {
    pub(crate) fn has_preparation(&self) -> bool {
        self.furnishing.preparation.is_some()
    }
    pub(crate) fn preparing_cut(&self) -> bool {
        self.furnishing
            .preparation
            .as_ref()
            .is_some_and(|job| matches!(job.state, State::Running(_)))
    }

    pub(in crate::moebel) fn prepare_cabinet(
        &mut self,
        source: &Piece,
        room: &str,
        material: Option<String>,
        fill: Option<String>,
        edge: bool,
        it: bool,
    ) -> Result<String, String> {
        if self.has_preparation() {
            return Err(tr(
                it,
                "Vorbereitete Kopie zuerst öffnen oder verwerfen.",
                "Apri o scarta prima la copia preparata.",
            )
            .into());
        }
        if !self.book.volumes.furniture.contains(source) {
            return Err(stale(it));
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let piece = source.clone();
        std::thread::Builder::new()
            .name("Zuschnitt".into())
            .spawn(move || {
                let _ = tx.send(calculate(
                    &piece,
                    material.as_deref(),
                    fill.as_deref(),
                    edge,
                    it,
                ));
            })
            .map_err(|_| {
                tr(
                    it,
                    "Zuschnitt konnte nicht starten.",
                    "Impossibile avviare il calcolo del taglio.",
                )
            })?;
        self.furnishing.preparation = Some(Box::new(Preparation {
            source: source.clone(),
            room: room.into(),
            it,
            state: State::Running(rx),
        }));
        Ok(format!(
            "{room} · {} · {}",
            source.name(),
            tr(
                it,
                "Werkstattkopie und Zuschnitt in Arbeit",
                "Copia e piano di taglio in preparazione"
            )
        ))
    }
    pub(crate) fn poll_preparation(&mut self, c: &Context) -> Option<String> {
        let job = self.furnishing.preparation.as_mut()?;
        let State::Running(rx) = &job.state else {
            return None;
        };
        let it = job.it;
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => {
                Err(tr(it, "Zuschnitt abgebrochen.", "Calcolo interrotto.").into())
            }
            Err(TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(32));
                return None;
            }
        };
        let report = if !self.book.volumes.furniture.contains(&job.source) {
            stale(it)
        } else {
            match &result {
                Ok((_, s)) => format!(
                    "{} · {s}",
                    tr(it, "Zuschnitt berechnet", "Taglio calcolato")
                ),
                Err(e) => e.clone(),
            }
        };
        job.state = State::Finished(result);
        c.request_repaint();
        Some(format!("{} · {} · {report}", job.room, job.source.name()))
    }

    pub(in crate::moebel) fn open_preparation(
        &mut self,
        id: Option<&str>,
        it: bool,
    ) -> Result<String, String> {
        let job = self
            .furnishing
            .preparation
            .as_ref()
            .ok_or_else(|| missing(it))?;
        if id.is_some_and(|id| id != job.source.id) {
            return Err(tr(
                it,
                "Die Kopie gehört zu einem anderen Möbel.",
                "La copia riguarda un altro mobile.",
            )
            .into());
        }
        if !self.book.volumes.furniture.contains(&job.source) {
            return Err(stale(it));
        }
        match &job.state {
            State::Running(_) => {
                return Err(tr(it, "Zuschnitt läuft noch.", "Calcolo in corso.").into())
            }
            State::Finished(Err(e)) => return Err(e.clone()),
            State::Finished(Ok(_)) => (),
        }
        if !self.furnishing.open {
            self.open_furniture()
        } else {
            return Err(tr(
                it,
                "Zuerst die aktuelle Möbelbearbeitung abschließen.",
                "Termina prima la modifica in corso.",
            )
            .into());
        }
        if !self.furnishing.open {
            return Err(tr(
                it,
                "Werkstatt gerade nicht verfügbar.",
                "Falegnameria non disponibile.",
            )
            .into());
        }
        let job = self.furnishing.preparation.take().unwrap();
        let State::Finished(Ok((mut view, report))) = job.state else {
            unreachable!()
        };
        view.show_prepared_cut(self.revision.epoch());
        self.furnishing.panel.workshop = Some(view);
        self.furnishing.panel.workshop_from_model = true;
        Ok(format!(
            "{} · {} · {report}",
            job.source.name(),
            tr(it, "Werkstattkopie geöffnet", "Copia aperta")
        ))
    }

    pub(in crate::moebel) fn drop_preparation(&mut self, it: bool) -> Result<String, String> {
        let job = self
            .furnishing
            .preparation
            .take()
            .ok_or_else(|| missing(it))?;
        Ok(format!(
            "{} · {}",
            job.source.name(),
            tr(
                it,
                "Vorbereitete Kopie verworfen",
                "Copia preparata scartata"
            )
        ))
    }

    pub(crate) fn preparation_displays(&self, line: &str) -> bool {
        if self.furnishing.open {
            return false;
        }
        self.furnishing.preparation.as_ref().is_some_and(
            |job| matches!(&job.state, State::Finished(Ok((_,report))) if line.ends_with(report)),
        )
    }
    pub(crate) fn preparation_row(&mut self, ui: &mut Ui) {
        let Some(job) = self.furnishing.preparation.as_ref() else {
            return;
        };
        let it = job.it;
        let mut open = false;
        let mut discard = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} · {}", job.room, job.source.name()));
            if !self.book.volumes.furniture.contains(&job.source) {
                ui.colored_label(RED, stale(it));
            } else {
                match &job.state {
                    State::Running(_) => {
                        ui.spinner();
                        ui.label(tr(it, "Zuschnitt läuft", "Calcolo in corso"));
                    }
                    State::Finished(Err(e)) => {
                        ui.colored_label(RED, e);
                    }
                    State::Finished(Ok((_, report))) => {
                        open = ui
                            .button(
                                bold(tr(it, "Zuschnitt öffnen", "Apri taglio"), 13.).color(TEAL),
                            )
                            .clicked();
                        ui.small(report);
                    }
                }
            }
            discard = ui
                .small_button(tr(it, "Kopie verwerfen", "Scarta copia"))
                .clicked();
        });
        if open || discard {
            let result = if discard {
                self.drop_preparation(it)
            } else {
                self.open_preparation(None, it)
            };
            match result {
                Ok(msg) => self.note(msg, false),
                Err(err) => self.note(err, true),
            }
            ui.ctx().request_repaint();
        }
    }
}
