//! STR-17 · Anschluss des Tragwerks an „KI und Konto“. Die Bibliothek
//! `tragwerk` reicht fertige Anfragen weiter. Ob und wohin sie gehen,
//! entscheidet PLAN: lokal an das eingebaute Sprachmodell, extern erst nach
//! Prüfung und Freigabe des vollständigen Textes durch eine Person.
use super::R;
use crate::{
    agent::fachauftraege::lauf::{lokal_fragen, Einstellung, Weg},
    app::{bold, Plan, EDGE, INK, WHITE},
    konto::massauftrag::{Packet, Review},
    lokal::Backend,
};
use eframe::egui::{self, Context, Stroke};
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};
use tragwerk::ki::{Anbieter, Format, Lage};

const ABBRUCH: &str = "Die Anfrage wurde abgebrochen.";
const BEENDET: &str =
    "In PLAN wurde ein anderes Projekt geöffnet. Die Anfrage ist beendet, übernommen wurde nichts.";
const GEAENDERT: &str = "Das Projekt hat sich seit der Anfrage geändert. Die Antwort gilt nicht mehr und wurde verworfen.";
/// Größter Textteil. Extern gilt die Grenze der Freigabe, lokal der Umfang,
/// den das eingebaute Sprachmodell aufnimmt.
const EXTERN_BYTES: usize = 5000;
const LOKAL_BYTES: usize = 24_000;
/// So lange gilt die Suche nach dem lokalen Sprachmodell.
const SUCHE: Duration = Duration::from_secs(5);

struct Frage {
    koerper: Value,
    aktiv: Arc<AtomicBool>,
    antwort: mpsc::Sender<R<Value>>,
}

/// Seite der Bibliothek. Sie hält keine Zugangsdaten.
struct Bruecke {
    lage: Mutex<Lage>,
    einrichten: AtomicBool,
    eingang: Mutex<mpsc::Sender<Frage>>,
}
impl Anbieter for Bruecke {
    fn lage(&self) -> Lage {
        self.lage
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    fn senden(&self, ctx: &Context, auftrag: Value, aktiv: &Arc<AtomicBool>) -> R<Value> {
        let (tx, rx) = mpsc::channel();
        self.eingang
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(Frage {
                koerper: auftrag,
                aktiv: aktiv.clone(),
                antwort: tx,
            })
            .map_err(|_| BEENDET)?;
        ctx.request_repaint();
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(BEENDET.into()),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if !aktiv.load(Ordering::Acquire) {
                        // PLAN schließt damit auch die offene Freigabe.
                        ctx.request_repaint();
                        return Err(ABBRUCH.into());
                    }
                }
            }
        }
    }
    fn einrichten(&self) {
        self.einrichten.store(true, Ordering::Release);
    }
}

type Lokal = R<(Arc<Backend>, Value)>;

/// Hält die lokale Anfrage an, sobald sie niemand mehr braucht.
struct Halt(Arc<AtomicBool>);
impl Drop for Halt {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}
enum Art {
    Lokal(mpsc::Receiver<Lokal>, #[allow(dead_code)] Halt),
    Freigabe(Box<Review>),
}
struct Laufend {
    frage: Frage,
    /// Projekt und Stand, zu denen die Anfrage gehört. Bleibt auf dem Rechner.
    bindung: String,
    art: Art,
}

#[derive(Default)]
pub(super) struct Zugang {
    bruecke: Option<(Arc<Bruecke>, mpsc::Receiver<Frage>)>,
    laufend: Option<Laufend>,
    modell_da: Option<(Instant, bool)>,
}
impl Zugang {
    /// Der Text wartet auf die Entscheidung einer Person.
    fn wartet(&self) -> bool {
        matches!(&self.laufend, Some(Laufend { art: Art::Freigabe(r), .. }) if r.open() && !r.running())
    }
}

/// Was die Bibliothek über „KI und Konto“ erfährt.
fn lage(e: Einstellung, extern_: R<String>, modell_da: bool, wartet: bool) -> Lage {
    let weg = e.weg(|| modell_da);
    let (format, modell, titel, sperre) = match weg {
        Ok(Weg::Lokal) => (
            Format::Lokal,
            "kionov-lokal".to_owned(),
            "Lokales Sprachmodell".to_owned(),
            None,
        ),
        Ok(Weg::Freigabe) => match extern_ {
            Ok(m) => (Format::Freigabe, m.clone(), format!("ChatGPT · {m}"), None),
            Err(e) => (
                Format::Freigabe,
                "chatgpt".to_owned(),
                "ChatGPT".to_owned(),
                Some(e),
            ),
        },
        Err(grund) => (
            Format::Lokal,
            "ohne".to_owned(),
            if e.ohne_ki {
                "Ohne KI"
            } else {
                "Nicht verfügbar"
            }
            .to_owned(),
            Some(grund),
        ),
    };
    Lage {
        titel,
        modell,
        text_bytes: match format {
            Format::Lokal => LOKAL_BYTES,
            Format::Freigabe => EXTERN_BYTES,
        },
        format,
        sperre,
        wartet,
    }
}

/// Jeder Textteil muss in die Grenze passen. Gekürzt wird nichts.
fn umfang(koerper: &Value, max: usize) -> R<()> {
    let teile = koerper["messages"]
        .as_array()
        .ok_or("Ungültiger Nachrichtenaufbau.")?;
    if teile
        .iter()
        .any(|t| t["content"].as_str().is_none_or(|t| t.len() > max))
    {
        return Err("Der nötige Ausschnitt ist zu groß. Bitte weniger Bauteile auswählen. Es wurde nichts gesendet.".into());
    }
    Ok(())
}

impl Plan {
    /// Läuft in jedem Bild, auch wenn das Tragwerk das Fenster füllt.
    pub(crate) fn tragwerksagent_ui(&mut self, c: &Context) {
        let einstellung = Einstellung::aus(&self.konto);
        let extern_ = self.konto.externes_modell();
        let z = &mut self.tragwerksagent.zugang;
        if z.modell_da.is_none_or(|(t, _)| t.elapsed() > SUCHE) {
            z.modell_da = Some((Instant::now(), crate::lokal::available()));
        }
        let modell_da = z.modell_da.is_some_and(|(_, da)| da);
        let jetzt = lage(einstellung, extern_, modell_da, z.wartet());
        let (bruecke, _) = z.bruecke.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let b = Bruecke {
                lage: Mutex::new(jetzt.clone()),
                einrichten: AtomicBool::new(false),
                eingang: Mutex::new(tx),
            };
            (Arc::new(b), rx)
        });
        *bruecke.lage.lock().unwrap_or_else(PoisonError::into_inner) = jetzt;
        tragwerk::ki::anbieten(c, bruecke.clone());
        if bruecke.einrichten.swap(false, Ordering::AcqRel) {
            self.konto.show();
        }
        self.tragwerksagent_annehmen(c);
        self.tragwerksagent_abholen(c);
        self.tragwerksagent_freigabe(c);
    }

    fn tragwerksagent_bindung(&self) -> String {
        format!(
            "Tragwerk/{}/{}",
            self.book.meta.uid,
            self.revision.current()
        )
    }

    /// Nimmt die nächste Anfrage an. Es läuft höchstens eine.
    fn tragwerksagent_annehmen(&mut self, c: &Context) {
        while self.tragwerksagent.zugang.laufend.is_none() {
            let z = &self.tragwerksagent.zugang;
            let Some(f) = z.bruecke.as_ref().and_then(|(_, rx)| rx.try_recv().ok()) else {
                return;
            };
            if !f.aktiv.load(Ordering::Acquire) {
                continue;
            }
            let bindung = self.tragwerksagent_bindung();
            match self.tragwerksagent_beginnen(&f.koerper, &bindung, c) {
                Ok(art) => {
                    self.tragwerksagent.zugang.laufend = Some(Laufend {
                        frage: f,
                        bindung,
                        art,
                    })
                }
                Err(e) => {
                    let _ = f.antwort.send(Err(e));
                }
            }
        }
    }

    /// Es gelten die aktuellen Vorgaben, nicht die beim Vorbereiten.
    fn tragwerksagent_beginnen(&self, koerper: &Value, bindung: &str, c: &Context) -> R<Art> {
        match Einstellung::aus(&self.konto).weg(crate::lokal::available)? {
            Weg::Lokal => {
                umfang(koerper, LOKAL_BYTES)?;
                let halt = Halt(Arc::new(AtomicBool::new(false)));
                let (tx, rx) = mpsc::channel();
                let (stopp, ctx, server) = (halt.0.clone(), c.clone(), self.server.clone());
                let mut koerper = koerper.clone();
                std::thread::Builder::new()
                    .name("Plan · Tragwerk lokal".into())
                    .spawn(move || {
                        let r = lokal_fragen(server, &stopp, |modell| {
                            koerper["model"] = modell.into();
                            koerper
                        });
                        let _ = tx.send(r);
                        ctx.request_repaint();
                    })
                    .map_err(|e| e.to_string())?;
                Ok(Art::Lokal(rx, halt))
            }
            Weg::Freigabe => {
                umfang(koerper, EXTERN_BYTES)?;
                let mut r = Box::<Review>::default();
                r.stage(
                    &self.konto,
                    Packet::from_numbers(koerper, bindung.to_owned())?,
                )?;
                Ok(Art::Freigabe(r))
            }
        }
    }

    /// Holt eine fertige Antwort ab. Sie gilt nur für den Stand der Anfrage.
    fn tragwerksagent_abholen(&mut self, c: &Context) {
        let bindung = self.tragwerksagent_bindung();
        let Some(l) = &mut self.tragwerksagent.zugang.laufend else {
            return;
        };
        let ergebnis = if !l.frage.aktiv.load(Ordering::Acquire) {
            Some(Err(ABBRUCH.to_owned()))
        } else {
            match &mut l.art {
                Art::Lokal(rx, _) => match rx.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        Some(Err("Der lokale Auftrag wurde unterbrochen.".into()))
                    }
                    Ok(r) => Some(r.and_then(|(server, v)| {
                        self.server = Some(server);
                        if l.bindung == bindung {
                            Ok(v)
                        } else {
                            Err(GEAENDERT.into())
                        }
                    })),
                },
                Art::Freigabe(r) => {
                    let paket = Packet::from_numbers(&l.frage.koerper, bindung);
                    r.poll(&self.konto, paket, c).map(|r| r.map(|(_, v)| v))
                }
            }
        };
        if let Some(r) = ergebnis {
            self.tragwerksagent_beenden(r);
        }
    }

    fn tragwerksagent_beenden(&mut self, r: R<Value>) {
        if let Some(l) = self.tragwerksagent.zugang.laufend.take() {
            let _ = l.frage.antwort.send(r);
        }
    }

    /// Zeigt vor dem Senden den vollständigen Text. Danach arbeitet die
    /// Person weiter, den Stand der Anfrage zeigt das Tragwerk.
    fn tragwerksagent_freigabe(&mut self, c: &Context) {
        if !self.tragwerksagent.zugang.wartet() {
            return;
        }
        let bindung = self.tragwerksagent_bindung();
        let Some(Laufend {
            frage,
            art: Art::Freigabe(r),
            ..
        }) = &mut self.tragwerksagent.zugang.laufend
        else {
            return;
        };
        let paket = Packet::from_numbers(&frage.koerper, bindung);
        let flaeche = c.screen_rect().size();
        let breite = (flaeche.x - 60.).clamp(260., 620.);
        let hoehe = (flaeche.y - 190.).clamp(160., 560.);
        let modal = egui::Modal::new(egui::Id::new("tragwerk-freigabe"))
            .frame(
                egui::Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .corner_radius(9)
                    .inner_margin(16),
            )
            .show(c, |ui| {
                ui.set_width(breite);
                ui.label(bold("Anfrage aus dem Tragwerk", 16.).color(INK));
                let gezeigt = egui::ScrollArea::vertical()
                    .id_salt("tragwerk-freigabe-text")
                    .max_height(hoehe)
                    .show(ui, |ui| r.show(ui, &self.konto, paket))
                    .inner;
                ui.add_space(6.);
                let abbruch = crate::detail_ui::button(ui, 172., "Nicht senden", false).clicked();
                (gezeigt, abbruch)
            });
        let schliessen = modal.should_close();
        let (gezeigt, abbruch) = modal.inner;
        if let Err(e) = gezeigt {
            self.tragwerksagent_beenden(Err(e));
        } else if (abbruch || schliessen) && self.tragwerksagent.zugang.wartet() {
            self.tragwerksagent_beenden(Err(
                "Die Anfrage wurde nicht freigegeben. Es wurde nichts gesendet.".into(),
            ));
        }
    }
}

#[cfg(test)]
mod pruefung;
