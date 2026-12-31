//! Die optionale Einrichtung läuft erst am geprüften Entwurf. Die
//! Übernahme gilt für die sichtbare Fassung mit oder ohne Ergänzungen.
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
};
struct Lauf {
    stop: Arc<AtomicBool>,
    ergebnis: Receiver<R<(Book, Vec<String>)>>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
#[derive(Default)]
pub(super) struct Ausstattung {
    lauf: Option<Lauf>,
    alternative: Option<Box<Book>>,
    text: Vec<String>,
    zahl: usize,
    mit: bool,
    pub(super) neu: bool,
}
impl Ausstattung {
    pub(super) fn laeuft(&self) -> bool {
        self.lauf.is_some()
    }

    pub(super) fn weiter(&mut self, ui: &mut Ui, entwurf: &mut Proposal) -> R<bool> {
        let Some(lauf) = self.lauf.as_ref() else {
            return Ok(false);
        };
        let ergebnis = match lauf.ergebnis.try_recv() {
            Ok(wert) => wert,
            Err(TryRecvError::Disconnected) => Err("Einrichtungsplanung unterbrochen.".into()),
            Err(TryRecvError::Empty) => {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label("Stellflächen und Wege prüfen");
                });
                if ui.button("Einrichtung abbrechen").clicked() {
                    self.lauf = None;
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(150));
                return Ok(true);
            }
        };
        self.lauf = None;
        let (buch, text) = ergebnis?;
        self.einsetzen(entwurf, buch, text)?;
        Ok(false)
    }

    pub(super) fn einsetzen(
        &mut self,
        entwurf: &mut Proposal,
        buch: Book,
        text: Vec<String>,
    ) -> R<()> {
        if !buch
            .volumes
            .furniture
            .starts_with(&entwurf.book.volumes.furniture)
        {
            return Err("Die bestehende Einrichtung hat sich geändert. Erneut prüfen.".into());
        }
        self.text = text;
        self.zahl = buch.volumes.furniture.len() - entwurf.book.volumes.furniture.len();
        if self.zahl > 0 {
            self.alternative = Some(Box::new(std::mem::replace(&mut entwurf.book, buch)));
            self.mit = true;
            self.neu = true;
        }
        Ok(())
    }

    pub(super) fn umschalten(&mut self, entwurf: &mut Proposal) {
        if let Some(alt) = self.alternative.as_mut() {
            std::mem::swap(&mut entwurf.book, alt.as_mut());
            self.mit = !self.mit;
            self.neu = true;
        }
    }

    pub(super) fn starten(
        &mut self,
        ui: &Ui,
        entwurf: &Proposal,
        s: &Sketch,
        ix: usize,
        wahl: &moebelauswahl::Auswahl,
    ) -> R<()> {
        if self.lauf.is_some() {
            return Err("Die Einrichtung läuft bereits.".into());
        }
        let punkte = wahl.auftrag(s)?;
        let d = entwurf.doc.clone();
        let b = entwurf.book.clone();
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let abbruch = stop.clone();
        let ctx = ui.ctx().clone();
        std::thread::Builder::new()
            .name("PlanSkizzeEinrichtung".into())
            .stack_size(12 * 1024 * 1024)
            .spawn(move || {
                let ergebnis = Plan::skizze_einrichten(&d, &b, ix, &punkte, &abbruch);
                if tx.send(ergebnis).is_ok() {
                    ctx.request_repaint();
                }
            })
            .map_err(|_| "Einrichtungsplanung konnte nicht starten.")?;
        self.lauf = Some(Lauf { stop, ergebnis: rx });

        Ok(())
    }

    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        entwurf: &mut Proposal,
        s: &Sketch,
        ix: usize,
        wahl: &moebelauswahl::Auswahl,
    ) -> R<bool> {
        if s.labels.is_empty() {
            ui.small("Für die Einrichtung zuerst mit „Raum“ die Nutzung im Grundriss benennen.");
            return Ok(false);
        }
        ui.separator();
        if self.text.is_empty() {
            if ui.button(if wahl.aktiv(){"Gewählte Einrichtung prüfen"}else{"Benannte Räume einrichten"}).on_hover_text("Ergänzt Möbel nur bei den Namen aus dieser Skizze. Vorhandene Möbel bleiben stehen.").clicked(){
                self.starten(ui,entwurf,s,ix,if wahl.aktiv(){wahl}else{&moebelauswahl::Auswahl::Alle})?;
                return Ok(true);
            }
            return Ok(false);
        }
        if self.zahl == 0 {
            ui.label("Keine Ergänzungen. Nutzung und freie Stellflächen prüfen.");
        } else {
            let vorher = self.mit;
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(
                    &mut self.mit,
                    true,
                    format!("Mit {} neuen Möbeln", self.zahl),
                );
                ui.selectable_value(&mut self.mit, false, "Ohne Ergänzung");
            });
            if self.mit != vorher {
                self.mit = vorher;
                self.umschalten(entwurf);
            }
        }
        ui.small("Möbel nach Raumnutzung. Wege mit 60 cm als Entwurfsannahme, Anschlüsse separat prüfen.");
        ui.collapsing("Einrichtung je Raum", |ui| {
            for z in &self.text {
                ui.label(z);
            }
        });
        Ok(false)
    }
}
