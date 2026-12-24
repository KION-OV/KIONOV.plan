//! STR-12: Arbeitsbereich „Tragwerk“. Die Fläche kommt aus der Bibliothek
//! `tragwerk`, Fenster, Navigation, Projekt und Speichern bleiben bei PLAN.
//!
//! Das Modell wird im Hintergrund gelesen. Der eingelesene Stand gehört zu
//! einer Revision. Ändert sich der Plan danach, steht oben „Modell geändert“,
//! bis der neue Stand eingelesen ist.
use crate::app::{bold, txt, Plan, Tool, EDGE, PAPER, RED, WARNUNG, WHITE};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::kern::{Doc, Kind};
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};
use tragwerk::{Arbeitsplatz, Gelesen};

type R<T> = Result<T, String>;

/// Modellstand, zu dem die Fläche gehört.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stand {
    revision: u64,
    digest: String,
}
struct Eingang {
    stand: Stand,
    modell: Gelesen,
}
struct Lauf {
    post: Receiver<R<Eingang>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Bereich {
    pub open: bool,
    /// Gilt für ein Bild: In PLAN liegt nichts über der Fläche.
    pub(crate) tasten: bool,
    platz: Option<Box<Arbeitsplatz>>,
    stand: Option<Stand>,
    lauf: Option<Lauf>,
    /// Fertig gelesen, wartet auf den Aufbau im Oberflächen-Thread.
    eingang: Option<Eingang>,
    meldung: Option<(String, bool)>,
    /// Bauteil, das nach dem Einlesen gezeigt wird.
    ziel: Option<String>,
}
impl Bereich {
    /// Eingaben im Tragwerk, die in keiner Projektdatei stehen.
    pub(crate) fn eingaben(&self) -> bool {
        self.platz.as_ref().is_some_and(|p| p.offen())
    }
    pub(crate) fn schritt(&mut self, wiederholen: bool) {
        if let Some(p) = &mut self.platz {
            p.verlauf_schritt(wiederholen)
        }
    }
    fn veraltet(&self, revision: u64) -> bool {
        self.stand.as_ref().is_some_and(|s| s.revision != revision)
    }
    fn abholen(&mut self) {
        let Some(l) = &self.lauf else { return };
        let antwort = match l.post.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Das Einlesen ist abgebrochen.".into()),
        };
        self.lauf = None;
        match antwort {
            Ok(e) => {
                self.meldung = None;
                self.eingang = Some(e);
            }
            Err(e) => self.meldung = Some((e, true)),
        }
    }
    /// Neuen Modellstand übernehmen.
    ///
    /// STR-13: Hier schließt `Arbeitsplatz::abgleichen(&Abbild, &AtomicBool)`
    /// an. Bis dahin bleiben eigene Eingaben mit ihrem bisherigen Modell
    /// stehen, es geht nichts verloren. Gespeicherte Eingaben eines Projekts
    /// kommen an derselben Stelle über `Arbeitsplatz::laden(&[u8])` dazu, der
    /// Stand für die Projektdatei über `Arbeitsplatz::stand()`.
    fn uebernehmen(&mut self, c: &Context, e: Eingang) {
        match &mut self.platz {
            None => self.platz = Some(Box::new(Arbeitsplatz::aus(c, e.modell))),
            // Der Plan ist nach einer Änderung wieder derselbe.
            Some(_)
                if self
                    .stand
                    .as_ref()
                    .is_some_and(|s| s.digest == e.stand.digest) => {}
            Some(p) if p.offen() => {
                self.meldung = Some((
                    "Deine Eingaben im Tragwerk bleiben erhalten. Auf das geänderte Modell lassen sie sich noch nicht übertragen. Du arbeitest mit dem bisherigen Stand weiter oder nimmst die Eingaben zuerst zurück.".into(),
                    false,
                ));
                return;
            }
            Some(p) => p.neu_aufbauen(c, e.modell),
        }
        self.stand = Some(e.stand);
    }
}

/// STR-14: Der Probelauf und die Fachfläche haben je ein eigenes `Abbild`.
/// Bis beide zusammengelegt sind, übersetzt nur diese Stelle.
fn abbild(b: tragwerkskern::Abbild, nummer: u64) -> tragwerk::Abbild {
    let zeile = |z: tragwerkskern::Zeile| tragwerk::Zeile {
        floor: z.floor,
        local: z.local,
        class: z.class,
        host: z.host,
        payload: z.payload,
    };
    tragwerk::Abbild {
        project: b.project,
        rows: b.rows.into_iter().map(|(k, z)| (k, zeile(z))).collect(),
        nummer,
        digest: b.digest,
    }
}
fn lesen(doc: &Doc, book: &Book, revision: u64, nummer: u64, stop: &AtomicBool) -> R<Eingang> {
    let bild = crate::modellkern::tragwerksabbild(doc, book)?;
    if stop.load(Ordering::Relaxed) {
        return Err("Das Einlesen ist abgebrochen.".into());
    }
    let bild = abbild(bild, nummer);
    Ok(Eingang {
        modell: Arbeitsplatz::lesen(&bild, stop)?,
        stand: Stand {
            revision,
            digest: bild.digest,
        },
    })
}

impl Plan {
    pub(crate) fn tragwerk_oeffnen(&mut self) -> bool {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst den Grundrissauftrag abschließen.", false);
            return false;
        }
        self.tool(Tool::Select);
        self.ng.agenda = false;
        self.tragwerk.open = true;
        true
    }
    /// Kennung des gewählten Bauteils, in PLAN und im Tragwerk dieselbe.
    fn tragwerk_auswahl(&self) -> Option<String> {
        use crate::tragangaben::{decke, stab};
        if let Some(id) = self.sel {
            return Some(self.book.identity.key(&format!("item/{id}")));
        }
        let teil = self.stuetze.gewaehlt.map(stab);
        teil.or_else(|| self.decke.gewaehlt.map(decke))
    }
    /// „Im Tragwerk zeigen“ für die Auswahl im Grundriss.
    pub(crate) fn tragwerk_zeigen(&mut self) {
        let Some(key) = self.tragwerk_auswahl() else {
            self.note("Zuerst ein Bauteil im Grundriss wählen.", false);
            return;
        };
        if self.tragwerk_oeffnen() {
            self.tragwerk.ziel = Some(key);
        }
    }
    /// „Im Plan zeigen“ für die Auswahl im Tragwerk.
    fn tragwerk_im_plan(&mut self, key: &str) {
        let haus = self.book.house.as_ref();
        let ebenen = haus.map_or(1, |h| h.levels.len());
        // Türen, Fenster und Ausstattung. Tragende Bauteile haben ihren
        // eigenen Sprung mit den Tragangaben.
        let ziel = (0..ebenen).find_map(|ix| {
            let doc = haus.map_or(&self.doc, |h| h.doc(&self.doc, ix));
            let teil = doc.items.iter().find(|i| {
                i.kind != Kind::Wall && self.book.identity.key(&format!("item/{}", i.id)) == key
            });
            teil.map(|i| (ix, i.id))
        });
        if let Some((ix, id)) = ziel {
            self.run_entry_action(Action::Focus(ix, id));
        } else if let Err(e) = self.tragangabe_zeigen(key) {
            self.note(e, true);
        }
    }
    /// Modell im Hintergrund lesen. Ein laufendes Einlesen wird ersetzt.
    pub(crate) fn tragwerk_einlesen(&mut self, c: Option<Context>) {
        let revision = self.revision.current();
        let nummer = self.files.revision().map_or(0, |r| r.number);
        let (doc, book) = (self.doc.clone(), self.book.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, post) = channel();
        let halt = stop.clone();
        let start = std::thread::Builder::new()
            .name("tragwerksbereich".into())
            .spawn(move || {
                let _ = tx.send(lesen(&doc, &book, revision, nummer, &halt));
                if let Some(c) = c {
                    c.request_repaint();
                }
            });
        let b = &mut self.tragwerk;
        b.eingang = None;
        b.meldung = None;
        b.lauf = None;
        match start {
            Ok(_) => b.lauf = Some(Lauf { post, stop }),
            Err(e) => b.meldung = Some((format!("Das Einlesen startet nicht. {e}"), true)),
        }
    }
    /// Wartet auf das Modell. Nur für Prüfungen ohne laufende Oberfläche. Die
    /// Fläche entsteht im nächsten Bild.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn tragwerk_abwarten(&mut self) -> R<()> {
        let bis = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while self.tragwerk.lauf.is_some() {
            self.tragwerk.abholen();
            if std::time::Instant::now() > bis {
                return Err("Das Einlesen dauert zu lange.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        match &self.tragwerk.meldung {
            Some((e, true)) => Err(e.clone()),
            _ => Ok(()),
        }
    }
    /// Kürzel, die auch über dem Tragwerk zu PLAN gehören. Alle übrigen Tasten
    /// nimmt danach die Fachfläche.
    pub(crate) fn tragwerk_tasten(&mut self, c: &Context) {
        if c.memory(|m| m.top_modal_layer().is_some()) {
            return;
        }
        let strg = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        // Umschalt zuerst. `consume_key` lässt zusätzliche Umschalttasten zu.
        if c.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)) {
            self.save_as("kplan");
        } else if strg(Key::S) {
            self.save("kplan");
        } else if strg(Key::K) {
            self.open_commands();
        } else if strg(Key::N) {
            self.request_empty();
        } else if strg(Key::O) {
            self.open();
        } else if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.help_open = true;
        } else {
            self.tragwerk.tasten = true;
        }
    }
    pub(crate) fn tragwerk_ui(&mut self, c: &Context) {
        self.tragwerk.abholen();
        if let Some(e) = self.tragwerk.eingang.take() {
            self.tragwerk.uebernehmen(c, e);
        }
        let b = &self.tragwerk;
        if b.platz.is_none() && b.lauf.is_none() && b.meldung.is_none() {
            self.tragwerk_einlesen(Some(c.clone()));
        }
        let veraltet = self.tragwerk.veraltet(self.revision.current());
        if self.tragwerk.platz.is_none() {
            self.tragwerk_warten(c);
            return;
        }
        self.tragwerk_streifen(c, veraltet);
        let b = &mut self.tragwerk;
        let Some(platz) = &mut b.platz else { return };
        let fehler =
            b.ziel
                .take()
                .and_then(|key| platz.zeigen(&key).err())
                .map(|e| match veraltet {
                    true => "Im eingelesenen Stand fehlt dieses Bauteil. Wähle „Neu einlesen“."
                        .to_owned(),
                    false => e,
                });
        platz.zeichnen(c, b.tasten);
        let sprung = platz.plansprung();
        if let Some(e) = fehler {
            self.note(e, true);
        }
        if let Some(key) = sprung {
            self.tragwerk_im_plan(&key);
        }
    }
    /// Fläche vor dem ersten Modell.
    fn tragwerk_warten(&mut self, c: &Context) {
        let mut lesen = false;
        CentralPanel::default()
            .frame(Frame::new().fill(PAPER).inner_margin(28.))
            .show(c, |ui| {
                ui.label(crate::bereich::titel(c, "Tragwerk"));
                ui.add_space(8.);
                if self.tragwerk.lauf.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Das Modell wird eingelesen …");
                    });
                    ui.add_space(6.);
                    if ui.button("Abbrechen").clicked() {
                        self.tragwerk.lauf = None;
                        self.tragwerk.meldung =
                            Some(("Das Einlesen ist abgebrochen.".into(), false));
                    }
                    return;
                }
                if let Some((text, fehler)) = &self.tragwerk.meldung {
                    let text = RichText::new(text);
                    ui.label(if *fehler { text.color(RED) } else { text });
                    ui.add_space(6.);
                }
                lesen = ui.button("Modell einlesen").clicked();
            });
        if lesen {
            self.tragwerk_einlesen(Some(c.clone()));
        }
    }
    /// Hinweis über der Fläche, wenn Plan und Tragwerk auseinanderliegen.
    fn tragwerk_streifen(&mut self, c: &Context, veraltet: bool) {
        let laeuft = self.tragwerk.lauf.is_some();
        if !veraltet && !laeuft && self.tragwerk.meldung.is_none() {
            return;
        }
        let (mut lesen, mut stop, mut zu) = (false, false, false);
        TopBottomPanel::top("tragwerk-stand")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(c, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if veraltet {
                        ui.label(bold("Modell geändert", 13.).color(WARNUNG));
                    }
                    if laeuft {
                        ui.spinner();
                        ui.label(txt("Das Modell wird eingelesen …"));
                        stop = ui.button("Abbrechen").clicked();
                    } else if veraltet {
                        lesen = ui.button("Neu einlesen").clicked();
                        ui.label(txt(
                            "Werte und Nachweise gehören zum bisherigen Stand und gelten nicht mehr.",
                        ));
                    }
                });
                if let Some((text, fehler)) = &self.tragwerk.meldung {
                    ui.horizontal_wrapped(|ui| {
                        zu = ui.small_button("×").on_hover_text("Hinweis schließen").clicked();
                        let text = txt(text);
                        ui.label(if *fehler { text.color(RED) } else { text });
                    });
                }
            });
        if lesen {
            self.tragwerk_einlesen(Some(c.clone()));
        } else if stop {
            self.tragwerk.lauf = None;
        } else if zu {
            self.tragwerk.meldung = None;
        }
    }
}
#[cfg(test)]
mod tests;
