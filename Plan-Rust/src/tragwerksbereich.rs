//! STR-12: Arbeitsbereich „Tragwerk“. Die Fläche kommt aus der Bibliothek
//! `tragwerk`, Fenster, Navigation, Projekt und Speichern bleiben bei PLAN.
//!
//! Das Modell wird im Hintergrund gelesen. Der eingelesene Stand gehört zu
//! einer Revision. Ändert sich der Plan danach, steht oben „Modell geändert“,
//! bis der neue Stand eingelesen ist.
//!
//! STR-13: Der Stand des Tragwerks liegt im Projekt. Beim Öffnen kommt er von
//! dort und wird mit dem Modell abgeglichen. Beim Speichern geht er als ein
//! Schritt in das Projekt.
use crate::app::{bold, txt, Plan, Tool, EDGE, PAPER, RED, WARNUNG, WHITE};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::kern::{Doc, Kind};
use crate::tragwerksstand::{ansicht::Ansicht, Fassung};
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};
use tragwerk::{Arbeitsplatz, Gelesen};

mod auftrag; // STR-18

type R<T> = Result<T, String>;

/// Modellstand, zu dem die Fläche gehört.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stand {
    revision: u64,
    digest: String,
    abweichung: Option<String>,
}
struct Eingang {
    stand: Stand,
    modell: Gelesen,
    /// STR-13: Tragwerksstand aus demselben Projektstand.
    fassung: Option<Fassung>,
    /// STR-17: Übernommene Angaben aus Vorschlägen des KI-Agenten.
    vorgaben: Vec<tragwerk::Vorgabe>,
    waende: std::collections::BTreeMap<String, String>,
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
    material: bool,
    /// STR-13: Prüfwert der Fassung im Projekt, zu der die Fläche gehört.
    fassung: Option<String>,
    /// STR-13: Prüfwert direkt nach einem Abgleich ohne eigene Eingaben.
    abgeglichen: Option<String>,
    /// STR-13: Freigaben und Import sind geöffnet.
    projektstand: bool,
    ansicht: Ansicht,
    /// STR-18: Dialog zum Änderungsauftrag.
    auftrag: auftrag::Fenster,
}
fn pruefwert(p: &Arbeitsplatz) -> Option<String> {
    let daten = p.stand().ok()?;
    Some(crate::referenzen::sha256(&daten))
}
fn im_projekt(book: &Book) -> Option<&str> {
    let stand = book.tragwerksstand.stand.as_ref();
    stand.map(Fassung::pruefwert)
}
impl Bereich {
    /// Eingaben im Tragwerk, die noch nicht im Projekt stehen.
    pub(crate) fn eingaben(&self) -> bool {
        self.platz.as_ref().is_some_and(|p| p.offen())
    }
    pub(crate) fn schritt(&mut self, wiederholen: bool) {
        if let Some(p) = &mut self.platz {
            p.verlauf_schritt(wiederholen)
        }
    }
    fn veraltet(&self, revision: u64) -> bool {
        self.stand.as_ref().is_some_and(|s| s.revision != revision || s.abweichung.is_some())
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
    /// STR-13: Hat eine Person seit dem letzten Abgleich etwas eingegeben?
    /// Ein bloßer Abgleich lässt sich jederzeit neu herstellen.
    fn eigene(&mut self) -> bool {
        let Some(p) = self.platz.as_ref().filter(|p| p.offen()) else {
            return false;
        };
        if self.abgeglichen.is_some() && pruefwert(p) == self.abgeglichen {
            return false;
        }
        self.abgeglichen = None;
        true
    }
    /// Neuen Modellstand übernehmen.
    ///
    /// STR-13: Eigene Eingaben werden auf das neue Modell fortgeführt. Sonst
    /// gilt der Stand aus dem Projekt. Damit passt nach einer Rücknahme in
    /// PLAN auch die frühere Bestätigung wieder.
    fn uebernehmen(&mut self, c: &Context, e: Eingang) {
        let stand = self.stand.as_ref();
        let gleich = stand.is_some_and(|s| s.digest == e.stand.digest);
        let passt = e.fassung.as_ref().map(Fassung::pruefwert) == self.fassung.as_deref();
        let eigene = self.eigene();
        let ergebnis = match &mut self.platz {
            // Der Plan ist nach einer Änderung wieder derselbe.
            Some(_) if gleich && (passt || eigene) => Ok(()),
            Some(p) if eigene => p.fortsetzen(e.modell).map(drop),
            _ => self.oeffnen(c, e.modell, e.fassung.as_ref()),
        };
        match ergebnis {
            Ok(()) => {
                self.stand = Some(e.stand);
                // STR-17
                if let Some(p) = &mut self.platz {
                    p.vorgaben(e.vorgaben);
                    p.planwaende(e.waende);
                }
            }
            Err(e) => self.meldung = Some((e, true)),
        }
    }
    /// STR-13: Fläche zum Stand im Projekt. Ist er nicht lesbar, bleibt der
    /// Bereich zu. So kann ihn auch kein neuer Stand überschreiben.
    fn oeffnen(&mut self, c: &Context, modell: Gelesen, f: Option<&Fassung>) -> R<()> {
        let mut platz = match self.platz.take() {
            Some(mut p) => {
                p.neu_aufbauen(c, modell.clone());
                p
            }
            None => Box::new(Arbeitsplatz::aus(c, modell.clone())),
        };
        (self.fassung, self.abgeglichen) = (None, None);
        if let Some(f) = f {
            let a = platz
                .laden(f.daten())
                .and_then(|()| platz.fortsetzen(modell));
            let a = a.map_err(|e| {
                format!("Der Tragwerksstand im Projekt lässt sich nicht öffnen. Er bleibt dort unverändert. {e}")
            })?;
            self.fassung = Some(f.pruefwert().to_owned());
            if !a.modell_gleich {
                self.abgeglichen = pruefwert(&platz);
            }
        }
        self.platz = Some(platz);
        Ok(())
    }
}

fn lesen(doc: &Doc, book: &Book, revision: u64, nummer: u64, stop: &AtomicBool) -> R<Eingang> {
    let m = crate::tragwerksstand::arbeitsmodell(doc, book, nummer, stop)?;
    if stop.load(Ordering::Relaxed) {
        return Err("Das Einlesen ist abgebrochen.".into());
    }
    Ok(Eingang {
        modell: m.modell,
        stand: Stand {
            revision,
            digest: m.digest,
            abweichung: m.abweichung,
        },
        fassung: book.tragwerksstand.stand.clone(),
        waende: crate::tragangaben::bauteile(doc, book).into_iter().filter_map(|t| {
            if let crate::tragangaben::Ziel::Wand(id) = t.ziel {
                Some((t.key, format!("W{id}")))
            } else {
                None
            }
        }).collect(),
        vorgaben: crate::agent::tragwerk::vorgaben(doc, book),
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
        self.tragwerk.ziel = None;
        self.tragwerk.material = false;
        self.tragwerk.open = true;
        true
    }

    pub(crate) fn tragwerk_lauf_zeigen(&mut self) -> R<()> {
        let v = self.tragwerk_lauf_vorschau()?;
        if !self.tragwerk_oeffnen() {
            return Err("Bitte zuerst den Grundrissauftrag abschließen.".into());
        }
        self.tragwerk.ansicht = Ansicht::mit_lauf(v);
        self.tragwerk.projektstand = true;
        self.tragwerkslauf.offen = false;
        Ok(())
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
    pub(crate) fn tragmaterial_zeigen(&mut self, key: &str) {
        if self.tragwerk_oeffnen() {
            self.tragwerk.ziel = Some(key.into());
            self.tragwerk.material = true;
        }
    }

    pub(crate) fn tragmaterial(&self, key: &str) -> Option<String> {
        let p = self.tragwerk.platz.as_ref()?;
        if self.tragwerk.veraltet(self.revision.current()) || self.tragwerk_anders() {
            return Some("Stand geändert · neu einlesen".into());
        }
        p.materialangabe(key)
    }

    pub(crate) fn tragbefund_zeigen(&mut self, (key, grund, keys): (String, String, Vec<String>)) -> R<()> {
        self.tragangabe_zeigen(&key)?;
        // Die Gruppe braucht das ganze Geschoss, auch wenn die Fokuswand am
        // äußersten Rand liegt. Der vorige Ausschnitt ist bereits vorgemerkt.
        self.fit = true;
        let stand = self.modellrevision();
        let cae = &mut self.rahmen.cae;
        cae.rollen = true;
        cae.daten = Some(true);
        cae.tragliste.befund(&self.book, stand, grund, keys);
        Ok(())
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
        } else {
            let am_objekt = self.rahmen.cae.rollen
                && self.sel.is_some_and(|id| crate::tragangaben::wand(&self.book, id) == key);
            let ort = (self.center, self.scale, self.fit);
            if let Err(e) = self.tragangabe_zeigen(key) {
                self.note(e, true);
            } else if am_objekt {
                (self.center, self.scale, self.fit) = ort;
            }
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
    /// STR-18: Modell lesen und die Fläche sofort aufbauen. Für die
    /// Fensterprobe, die danach einen vorbereiteten Entwurf braucht.
    pub(crate) fn tragwerk_bereitstellen(&mut self, c: &Context) -> R<&mut Arbeitsplatz> {
        self.tragwerk_einlesen(None);
        self.tragwerk_abwarten()?;
        let b = &mut self.tragwerk;
        if let Some(e) = b.eingang.take() {
            b.uebernehmen(c, e);
        }
        if let Some((e, true)) = &b.meldung {
            return Err(e.clone());
        }
        let platz = b.platz.as_deref_mut();
        platz.ok_or_else(|| "Das Tragwerk ist nicht geöffnet.".into())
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
        // STR-13: Rücknahme in PLAN oder ein Import haben den Stand ersetzt.
        let anders = self.tragwerk_anders();
        let b = &self.tragwerk;
        let frei = b.lauf.is_none() && !matches!(b.meldung, Some((_, true)));
        if anders && frei && !self.tragwerk.eigene() {
            self.tragwerk_einlesen(Some(c.clone()));
        }
        let veraltet = self.tragwerk.veraltet(self.revision.current());
        if self.tragwerk.platz.is_none() {
            self.tragwerk_warten(c);
            return;
        }
        if anders && self.tragwerk.lauf.is_none() {
            self.tragwerk_entscheiden(c); // STR-13
        }
        self.tragwerk_streifen(c, veraltet);
        self.tragwerk_auftrag_ui(c, veraltet); // STR-18
        let b = &mut self.tragwerk;
        let Some(platz) = &mut b.platz else { return };
        // Bei einem alten Stand wartet der Materialsprung auf das bewusste
        // Neueinlesen. Die vorhandenen Fachangaben bleiben dabei erhalten.
        let fehler = if b.material && (veraltet || anders || b.lauf.is_some()) {
            None
        } else {
            let material = std::mem::take(&mut b.material);
            b.ziel.take().and_then(|key| {
                if material {
                    platz.material_zeigen(&key).err()
                } else {
                    platz.zeigen(&key).err().map(|e| match veraltet {
                        true => "Im eingelesenen Stand fehlt dieses Bauteil. Wähle „Neu einlesen“.".to_owned(),
                        false => e,
                    })
                }
            })
        };
        platz.zeichnen(c, b.tasten);
        let sprung = platz.plansprung();
        let befund = platz.planbefund();
        b.projektstand |= platz.projektsprung(); // STR-13
        if let Some(e) = fehler {
            self.note(e, true);
        }
        if let Some(befund) = befund {
            if veraltet || anders {
                self.note("Modellstand geändert. Vor dem Befundsprung neu einlesen.", true);
            } else if let Err(e) = self.tragbefund_zeigen(befund) {
                self.note(e, true);
            }
        } else if let Some(key) = sprung {
            self.tragwerk_im_plan(&key);
        }
        self.tragwerk_projektstand(c); // STR-13
    }
    /// STR-13: Liegt im Projekt ein anderer Stand als in der Fläche?
    fn tragwerk_anders(&self) -> bool {
        let b = &self.tragwerk;
        b.platz.is_some() && im_projekt(&self.book) != b.fassung.as_deref()
    }
    /// STR-13: Nimmt die Eingaben im Tragwerk als einen Schritt in das
    /// Projekt auf. Ohne offene Eingaben ändert sich nichts.
    pub(crate) fn tragwerk_sichern(&mut self) -> R<()> {
        if !self.tragwerk.eingaben() {
            return Ok(());
        }
        if self.tragwerk_anders() {
            if !self.tragwerk.eigene() {
                return Ok(());
            }
            return Err("Im Projekt liegt ein anderer Stand des Tragwerks. Entscheide zuerst im Bereich „Tragwerk“, welcher gilt.".into());
        }
        let Some(platz) = &self.tragwerk.platz else {
            return Ok(());
        };
        let daten = platz.stand()?;
        let aktuell = !self.tragwerk.veraltet(self.revision.current());
        self.tragwerksstand_sichern(daten)?;
        let revision = self.revision.current();
        let fassung = im_projekt(&self.book).map(str::to_owned);
        let b = &mut self.tragwerk;
        (b.fassung, b.abgeglichen) = (fassung, None);
        if let Some(p) = &mut b.platz {
            p.gesichert();
        }
        // Der eigene Schritt ändert das Modell nicht.
        if let Some(s) = b.stand.as_mut().filter(|_| aktuell) {
            s.revision = revision;
        }
        Ok(())
    }
    /// STR-13: Eigene Eingaben und ein anderer Stand im Projekt. Die Person
    /// entscheidet, nichts verschwindet still.
    fn tragwerk_entscheiden(&mut self, c: &Context) {
        let (mut projekt, mut eigene) = (false, false);
        TopBottomPanel::top("tragwerk-projektstand")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(c, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold("Im Projekt liegt ein anderer Stand", 13.).color(WARNUNG));
                    eigene = ui
                        .button("Eigene Eingaben behalten")
                        .on_hover_text("Beim Speichern ersetzen sie den Stand im Projekt.")
                        .clicked();
                    projekt = ui
                        .button("Stand aus dem Projekt laden")
                        .on_hover_text("Verwirft die ungesicherten Eingaben im Tragwerk.")
                        .clicked();
                });
            });
        let fassung = im_projekt(&self.book).map(str::to_owned);
        let b = &mut self.tragwerk;
        if eigene {
            (b.fassung, b.abgeglichen) = (fassung, None);
        } else if projekt {
            (b.platz, b.stand, b.fassung, b.meldung) = (None, None, None, None);
            c.request_repaint();
        }
    }
    /// STR-13: Freigaben und Import über der Fläche.
    fn tragwerk_projektstand(&mut self, c: &Context) {
        if !self.tragwerk.projektstand {
            return;
        }
        let mut ansicht = std::mem::take(&mut self.tragwerk.ansicht);
        let offen = self.tragwerk.eingaben();
        let (mut sichern, mut zu) = (false, false);
        let platz = c.screen_rect().size() - vec2(72., 120.);
        let modal = Modal::new(Id::new("tragwerk-projekt"))
            .frame(Frame::window(&c.style()).inner_margin(22))
            .show(c, |ui| {
                ui.set_width(platz.x.min(600.));
                if offen {
                    ui.label("Im Tragwerk gibt es ungesicherte Eingaben. Freigeben lässt sich nur der Stand im Projekt.");
                    sichern = ui.button("Ins Projekt übernehmen").clicked();
                    ui.separator();
                }
                ScrollArea::vertical()
                    .id_salt("tragwerk-projekt-inhalt")
                    .max_height(platz.y.max(160.))
                    .show(ui, |ui| ansicht.zeigen(ui, self));
                ui.add_space(8.);
                zu = ui.button("Schließen").clicked();
            });
        if zu || modal.should_close() {
            self.tragwerk.projektstand = false;
            ansicht = Default::default();
        }
        self.tragwerk.ansicht = ansicht;
        if sichern {
            if let Err(e) = self.tragwerk_sichern() {
                self.note(e, true);
            }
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
                    } else if let Some(grund) = self.tragwerk.stand.as_ref()
                        .filter(|s| s.revision == self.revision.current())
                        .and_then(|s| s.abweichung.as_ref())
                    {
                        ui.label(txt(grund).color(WARNUNG));
                        if ui.button("Tragwerksstand prüfen …").clicked() {
                            self.tragwerk.projektstand = true;
                        }
                    } else if veraltet {
                        lesen = ui.button("Neu einlesen").clicked();
                        if self.tragwerk.material {
                            ui.label("Die Materialeingabe öffnet sich danach an der gewählten Wand.");
                            if ui.small_button("Sprung abbrechen").clicked() {
                                self.tragwerk.material = false;
                                self.tragwerk.ziel = None;
                            }
                        }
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
