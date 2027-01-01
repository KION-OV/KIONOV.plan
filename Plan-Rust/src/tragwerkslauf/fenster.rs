//! Fenster „Tragwerk · Probelauf“ mit Annahmen und Ergebnis.
use super::{falltitel, mit_revision, Annahmen, Bauteilwert, Ergebnis, Land, R};
use crate::app::{bold, txt, Plan, GUT, RED, SUB, WARNUNG};
use crate::ausbau::ansicht::komma;
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};

pub(super) const HINWEIS: &str = "Probelauf. Keine Bemessung und keine Freigabe.";
mod archiv;
mod bilanz;
pub(super) mod pruefwerte;
type Stand = [u8; 32];
struct Abbild {
    revision: [u64; 2],
    modell: Arc<super::Gebaeude>,
    stand: Stand,
    quellen: std::collections::BTreeMap<String, String>,
}
const ZEILE: f32 = 28.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Annahmen,
    Ergebnis,
    Bilanz,
    Pruefwerte,
    Archiv,
}
struct Lauf {
    post: Receiver<R<Ergebnis>>,
    stop: Arc<AtomicBool>,
    revision: Stand,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub offen: bool,
    cache: std::cell::RefCell<Option<Abbild>>,
    pub(crate) auswahl: String,
    winkel: f32,
    netz_zeigen: bool,
    ueberhoehung: f64,
    geometrie: Option<(crate::baukoerper::Body, crate::baukoerper::Body)>,
    pub(super) annahmen: Annahmen,
    pub(super) reiter: Reiter,
    pub(super) fall: usize,
    lauf: Option<Lauf>,
    ergebnis: Option<(Stand, Arc<Ergebnis>)>,
    archiv: Option<archiv::Ansicht>,
    pub(super) fehler: Option<String>,
}
enum Tat {
    Ablegen,
    Laden,
    Geometrie,
    Probe(bool),
    Sichern,
    Bemessung,
    Entfernen,
    Rechnen,
    Abbrechen,
    Zeigen(String),
    Gruendung(String),
}

impl Fenster {
    pub(super) fn laeuft(&self) -> bool {
        self.lauf.is_some()
    }
    /// Ergebnis zum heutigen Modell und zu den heutigen Annahmen.
    pub(super) fn gueltig(&self, revision: Stand) -> Option<&Arc<Ergebnis>> {
        self.ergebnis
            .as_ref()
            .filter(|(r, e)| *r == revision && e.annahmen == self.annahmen)
            .map(|(_, e)| e)
    }
    pub(super) fn gerechnet(&self) -> bool {
        self.ergebnis.is_some()
    }
    fn abholen(&mut self) {
        let Some(l) = &self.lauf else { return };
        let antwort = match l.post.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Die Rechnung ist abgebrochen.".into()),
        };
        let revision = l.revision;
        self.lauf = None;
        match antwort {
            Ok(e) => {
                self.fall = self.fall.min(e.faelle.len().saturating_sub(1));
                self.ergebnis = Some((revision, Arc::new(e)));
                self.reiter = Reiter::Ergebnis;
                self.fehler = None;
            }
            Err(e) => {
                if let Some(b) = self.cache.borrow().as_ref() {
                    if let Some(t) = b
                        .modell
                        .teile
                        .iter()
                        .filter(|t| e.contains(&t.token))
                        .max_by_key(|t| t.token.len())
                    {
                        self.auswahl = t.token.clone();
                    }
                }
                self.ergebnis = None;
                self.fehler = Some(e);
                self.reiter = Reiter::Bilanz;
            }
        }
    }
}

impl Plan {
    pub(super) fn tragbild(&self) -> R<(Arc<super::Gebaeude>, Stand)> {
        use sha2::{Digest, Sha256};
        let revision = [self.revision.epoch(), self.revision.current()];
        let mut cache = self.tragwerkslauf.cache.borrow_mut();
        if let Some(b) = cache.as_ref().filter(|b| b.revision == revision) {
            return Ok((b.modell.clone(), b.stand));
        }
        let modell = Arc::new(super::modell::lesen(
            &self.doc,
            &self.book,
            &Annahmen::default(),
            &AtomicBool::new(false),
        )?);
        let quellen = super::beleg::quellen(&modell, &self.book, &self.doc);
        let stand = Sha256::digest(serde_json::to_vec(&quellen).map_err(|e| e.to_string())?).into();
        *cache = Some(Abbild {
            revision,
            modell: modell.clone(),
            stand,
            quellen,
        });
        Ok((modell, stand))
    }
    pub(super) fn tragwerkslauf_revision(&self) -> Stand {
        self.tragbild().map_or([0; 32], |(_, s)| s)
    }
    pub(super) fn traglauf_ablegen(&mut self, mit_ergebnis: bool) -> R<()> {
        if self.proposal.is_some() {
            return Err("Bitte zuerst den Zeichnungsvorschlag abschließen.".into());
        }
        let mut a = self.tragwerkslauf.annahmen.clone();
        let mut b = self.book.clone();
        if mit_ergebnis {
            let mut e = self
                .tragwerkslauf
                .gueltig(self.tragwerkslauf_revision())
                .ok_or("Ergebnis veraltet. Neu rechnen.")?
                .as_ref()
                .clone();
            // Archiv und gewähltes Ergebnis gemeinsam übernehmen. Bei einem
            // Konflikt bleibt auch das bisherige Projektarchiv unverändert.
            e.protokoll.archivieren(&mut b, super::beleg::FACH)?;
            // Der äußere Eingabesatz liegt bereits im Projekt.
            e.annahmen = Default::default();
            a.ergebnis = Some(super::speicher::Gespeichert::neu(e)?);
        } else {
            a.ergebnis = None;
        }
        b.tragannahmen = Some(a);
        self.try_commit_all(self.doc.clone(), b, false)?;
        Ok(())
    }
    pub(super) fn traglauf_laden(&mut self) -> R<()> {
        let mut a = self
            .book
            .tragannahmen
            .clone()
            .ok_or("Keine gespeicherten Angaben.")?;
        let ergebnis = a.ergebnis.take();
        self.tragwerkslauf.ergebnis = None;
        self.tragwerkslauf.annahmen = a.clone();
        if let Some(gesichert) = ergebnis {
            let mut e = gesichert.aktiv();
            let (_, stand) = self.tragbild()?;
            let p = super::modell::lesen(&self.doc, &self.book, &a, &AtomicBool::new(false))?;
            e.pruefen(&p, &a, &super::beleg::quellen(&p, &self.book, &self.doc))?;
            if self.book.rechenarchiv.enthaelt(super::beleg::FACH) {
                let stand =
                    crate::rechnung::Rechenstand::aus_projekt(&self.book, super::beleg::FACH)?;
                if !stand
                    .archiv
                    .iter()
                    .any(|l| l.gleiche_rechnung(&e.protokoll))
                {
                    return Err("Tragwerksergebnis und Projektarchiv widersprechen sich. Bitte den Rechenstand prüfen.".into());
                }
            }
            if e.annahmen != a {
                Arc::make_mut(&mut e).annahmen = a;
            }
            self.tragwerkslauf.fall = 0;
            self.tragwerkslauf.ergebnis = Some((stand, e));
            self.tragwerkslauf.reiter = Reiter::Ergebnis;
        }
        Ok(())
    }
    fn traggeometrie(&mut self) -> R<()> {
        let (alt, neu) = self
            .tragwerkslauf
            .geometrie
            .as_ref()
            .ok_or("Entwurf fehlt.")?;
        let mut b = self.book.clone();
        let k = b
            .volumes
            .bodies
            .iter_mut()
            .find(|k| *k == alt)
            .ok_or("Baukörper geändert. Entwurf erneut öffnen.")?;
        *k = neu.clone();
        b.volumes.validate()?;
        b.volumes.validate_levels(&b)?;
        self.try_commit_all(self.doc.clone(), b, false)?;
        self.section.cache = None;
        self.view.renderer.invalidate();
        self.tragwerkslauf.geometrie = None;
        Ok(())
    }
    pub(crate) fn tragwerkslauf_oeffnen(&mut self) {
        if !self.tragwerkslauf.gerechnet()
            && !self.tragwerkslauf.laeuft()
            && self.tragwerkslauf.annahmen == Annahmen::default()
            && self.book.tragannahmen.is_some()
        {
            self.tragwerkslauf.fehler = self.traglauf_laden().err();
        }
        self.tragwerkslauf.offen = true;
    }
    /// Annahmen übernehmen und im Hintergrund rechnen.
    pub(crate) fn tragwerkslauf_starten(
        &mut self,
        auftrag: impl Into<super::Start>,
        c: Option<Context>,
    ) -> R<()> {
        let a = match auftrag.into() {
            super::Start::Manuell(a) => a,
            super::Start::Pruefmodell => super::modell::probe(self.tragbild()?.0.as_ref(), false),
        };
        let nummer = self.revision.current();
        let (p, revision) = self.tragbild()?;
        let luecken = a.offene_werte(super::fundament::unter_grundplatte(&p));
        if !luecken.is_empty() {
            return Err(format!("Es fehlen noch: {}.", luecken.join(", ")));
        }
        if let Some((id, grund)) = bilanz::offen(&p, &self.book, &a) {
            self.tragwerkslauf.auswahl = id;
            self.tragwerkslauf.reiter = Reiter::Bilanz;
            return Err(format!("Rechnung gesperrt · {grund}"));
        }
        let mut a = a;
        a.ergebnis = None;
        let (doc, book) = (self.doc.clone(), self.book.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, post) = channel();
        let halt = stop.clone();
        let eingabe = a.clone();
        std::thread::Builder::new()
            .name("tragwerkslauf".into())
            .spawn(move || {
                let _ = tx.send(mit_revision(&doc, &book, &eingabe, &halt, Some(nummer)));
                if let Some(c) = c {
                    c.request_repaint();
                }
            })
            .map_err(|e| format!("Die Rechnung startet nicht. {e}"))?;
        let f = &mut self.tragwerkslauf;
        f.annahmen = a;
        f.fehler = None;
        f.lauf = Some(Lauf {
            post,
            stop,
            revision,
        });
        Ok(())
    }
    /// Wartet auf das Ergebnis. Nur für Prüfungen ohne laufende Oberfläche.
    pub(crate) fn tragwerkslauf_abwarten(&mut self) -> R<()> {
        let bis = std::time::Instant::now()
            + std::time::Duration::from_secs(if self.tragwerkslauf.annahmen.folge.is_some() {
                3600
            } else {
                120
            });
        while self.tragwerkslauf.laeuft() {
            self.tragwerkslauf.abholen();
            if std::time::Instant::now() > bis {
                return Err("Die Rechnung dauert zu lange.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.tragwerkslauf.fehler.clone().map_or(Ok(()), Err)
    }

    pub(crate) fn tragwerkslauf_fenster(&mut self, c: &Context) {
        self.tragwerkslauf.abholen();
        if !self.tragwerkslauf.offen || crate::bereich::offen(c) {
            return;
        }
        let bild = self.tragbild();
        let revision = bild.as_ref().map_or([0; 32], |v| v.1);
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 560.);
        let titel = match self.tragwerkslauf.reiter {
            Reiter::Annahmen | Reiter::Bilanz | Reiter::Archiv => Default::default(),
            Reiter::Pruefwerte | Reiter::Ergebnis => self.tragwerkslauf_titel(),
        };
        let vorgaben = if self.tragwerkslauf.reiter == Reiter::Bilanz {
            crate::agent::tragwerk::vorgaben(&self.doc, &self.book)
        } else {
            Vec::new()
        };
        let mut offen = true;
        let mut tat = None;
        let f = &mut self.tragwerkslauf;
        Window::new("Tragwerk · Probelauf")
            .id(Id::new("tragwerkslauf"))
            .open(&mut offen)
            .default_pos(pos2(feld.right() - breite - 28., feld.top() + 8.))
            .default_width(breite)
            .max_width(breite)
            .constrain_to(feld)
            .resizable([true, false])
            .collapsible(false)
            .show(c, |ui| {
                ui.label(txt(HINWEIS).color(WARNUNG));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut f.reiter, Reiter::Annahmen, "Annahmen");
                    ui.selectable_value(&mut f.reiter, Reiter::Bilanz, "Bilanz und 3D");
                    ui.selectable_value(&mut f.reiter, Reiter::Ergebnis, "Ergebnis");
                    ui.selectable_value(
                        &mut f.reiter,
                        Reiter::Pruefwerte,
                        "Stabilität und Netzfolge",
                    );
                    ui.selectable_value(&mut f.reiter, Reiter::Archiv, "Laufarchiv");
                });
                ui.separator();
                let hoehe = (feld.height() - 190.).max(120.);
                match f.reiter {
                    Reiter::Archiv => {
                        let aktuell = f.gueltig(revision).cloned();
                        archiv::zeigen(
                            ui,
                            &mut f.archiv,
                            &self.book,
                            aktuell.as_ref().map(|e| e.protokoll.id.as_str()),
                            &f.auswahl,
                            hoehe,
                        );
                    }
                    Reiter::Bilanz => match &bild {
                        Ok((p, _)) => {
                            tat = bilanz::zeigen(ui, f, p, &self.book, revision, hoehe, &vorgaben)
                        }
                        Err(e) => {
                            ui.colored_label(RED, e);
                        }
                    },
                    Reiter::Annahmen => {
                        tat = annahmen(
                            ui,
                            f,
                            hoehe,
                            self.book.tragannahmen.as_ref(),
                            bild.as_ref()
                                .is_ok_and(|(p, _)| super::fundament::unter_grundplatte(p)),
                        )
                    }
                    Reiter::Ergebnis => {
                        let gespeichert = self
                            .book
                            .tragannahmen
                            .as_ref()
                            .and_then(|a| a.ergebnis.as_ref())
                            .map(|e| e.protokoll.id.as_str());
                        tat = ergebnis(ui, f, revision, &titel, hoehe, gespeichert);
                    }
                    Reiter::Pruefwerte => {
                        if let Some(id) = pruefwerte::zeigen(ui, f, revision, &titel, hoehe) {
                            f.reiter = Reiter::Bilanz;
                            tat = Some(Tat::Zeigen(id));
                        }
                    }
                }
            });
        if !offen || f.reiter != Reiter::Archiv {
            f.archiv = None;
        }
        self.tragwerkslauf.offen = offen;
        match tat {
            Some(Tat::Probe(alt)) => match bild {
                Ok((p, _)) => {
                    self.tragwerkslauf.annahmen = super::modell::probe(&p, alt);
                    self.tragwerkslauf.fehler = None;
                }
                Err(e) => self.tragwerkslauf.fehler = Some(e),
            },
            Some(Tat::Geometrie) => self.tragwerkslauf.fehler = self.traggeometrie().err(),
            Some(Tat::Laden) => self.tragwerkslauf.fehler = self.traglauf_laden().err(),
            Some(Tat::Sichern) => self.tragwerkslauf.fehler = self.traglauf_ablegen(true).err(),
            Some(Tat::Bemessung) => self.tragwerkslauf.fehler = self.tragwerk_lauf_zeigen().err(),
            Some(Tat::Ablegen) => self.tragwerkslauf.fehler = self.traglauf_ablegen(false).err(),
            Some(Tat::Entfernen) => {
                let mut b = self.book.clone();
                b.tragannahmen = None;
                self.tragwerkslauf.fehler = self.try_commit_all(self.doc.clone(), b, false).err();
            }
            Some(Tat::Rechnen) => {
                let a = self.tragwerkslauf.annahmen.clone();
                if let Err(e) = self.tragwerkslauf_starten(a, Some(c.clone())) {
                    self.tragwerkslauf.fehler = Some(e);
                }
            }
            Some(Tat::Abbrechen) => {
                self.tragwerkslauf.lauf = None;
                self.tragwerkslauf.fehler = Some("Die Rechnung ist abgebrochen.".into());
            }
            Some(Tat::Gruendung(key)) => {
                if let Err(e) = self.tragangabe_zeigen(&key) {
                    self.note(e, true);
                } else {
                    self.sel = self
                        .book
                        .volumes
                        .footings
                        .items
                        .iter()
                        .find(|q| format!("fundament/{}", q.id) == key)
                        .and_then(|q| q.tie.as_ref().map(|t| t.number));
                    self.open_footing("");
                    if self.footing.open {
                        self.tragwerkslauf.offen = false;
                    }
                }
            }
            Some(Tat::Zeigen(key)) => {
                let objekt = bild
                    .as_ref()
                    .ok()
                    .and_then(|(p, _)| p.index(&key).map(|i| p.teile[i].kennung().to_owned()))
                    .unwrap_or_else(|| key.clone());
                if let Err(e) = self.tragangabe_zeigen(&objekt) {
                    self.note(e, true);
                }
                self.tragwerkslauf.auswahl = key;
            }
            None => {}
        }
    }
    /// Lesbare Namen aller Bauteile mit Geschoss.
    pub(super) fn tragwerkslauf_titel(&self) -> std::collections::HashMap<String, String> {
        crate::tragangaben::bauteile(&self.doc, &self.book)
            .into_iter()
            .map(|t| {
                let name = format!("{} · {}", t.titel, self.book.level_name(t.ebene));
                (t.key, name)
            })
            .collect()
    }
}

fn zahl(ui: &mut Ui, name: &str, einheit: &str, v: &mut f64, schritt: f64) {
    ui.label(txt(name));
    let leer = *v == 0.;
    ui.add(
        DragValue::new(v)
            .speed(schritt)
            .range(0.0..=1e4)
            .max_decimals(3)
            .custom_formatter(move |v, _| {
                if leer && v == 0. {
                    "fehlt".into()
                } else {
                    let s = format!("{v:.3}");
                    s.trim_end_matches('0')
                        .trim_end_matches('.')
                        .replace('.', ",")
                }
            })
            .custom_parser(|s| s.trim().replace(',', ".").parse().ok()),
    );
    ui.label(txt(einheit).color(SUB));
    ui.end_row();
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(txt(name));
    let breite = ui.available_width().clamp(120., 300.);
    ui.add(TextEdit::singleline(v).desired_width(breite));
    ui.end_row();
}

fn annahmen(
    ui: &mut Ui,
    f: &mut Fenster,
    hoehe: f32,
    gespeichert: Option<&Annahmen>,
    streifen: bool,
) -> Option<Tat> {
    let mut tat = None;
    let luecken = f.annahmen.offene_werte(streifen);
    let laeuft = f.laeuft();
    ScrollArea::vertical()
        .id_salt("tragwerkslauf.annahmen")
        .max_height((hoehe - 90.).max(100.))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 14.);
            ui.label(txt(
                "PLAN liefert Geometrie und belegte Tragangaben. Diese Werte trägt eine Person ein.",
            ));
            if ui
                .add_enabled(!laeuft,Button::new("Prüfannahmen einsetzen"))
                .on_hover_text("Synthetische Werte aus dem Softwarevergleich mit KIONOV.struct")
                .clicked()
            {
                tat=Some(Tat::Probe(false));
            }
            if ui.add_enabled(!laeuft,Button::new("Historischer STRUCT-Vergleich")).on_hover_text("Schließt freie Baukörper ausdrücklich ohne Last und Steifigkeit aus.").clicked(){
                tat=Some(Tat::Probe(true));
            }
            ui.add_enabled_ui(!laeuft, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let anders = gespeichert != Some(&f.annahmen);
                    if ui.add_enabled(anders && luecken.is_empty() && f.annahmen.luecken().is_empty(), Button::new("Im Projekt ablegen")).clicked() {
                        tat = Some(Tat::Ablegen);
                    }
                    if gespeichert.is_some() {
                        if ui.add_enabled(anders, Button::new("Aus Projekt laden")).clicked() {
                            tat=Some(Tat::Laden);
                        }
                        if ui.button("Ablage entfernen").clicked() {
                            tat = Some(Tat::Entfernen);
                        }
                    }
                });
                ui.small("Hier nur Eingaben ablegen. Unter Ergebnis lässt sich der gesamte Lauf speichern.");
            });
            let a = &mut f.annahmen;
            ui.add_enabled_ui(!laeuft, |ui| {
                ui.label(bold("Herkunft", 13.));
                Grid::new("tl.herkunft").num_columns(2).show(ui, |ui| {
                    text(ui, "Quelle", &mut a.quelle);
                    text(ui, "Geprüft von", &mut a.pruefer);
                });
                ui.label(bold("Tragende Wände und Platten", 13.));
                Grid::new("tl.material").num_columns(3).show(ui, |ui| {
                    text(ui, "Material", &mut a.material);
                    zahl(ui, "E-Modul", "GPa", &mut a.e_modul, 0.5);
                    zahl(ui, "Querdehnzahl", "", &mut a.querdehnzahl, 0.01);
                    zahl(ui, "Wichte", "kN/m³", &mut a.wichte, 0.1);
                });
                ui.label(bold("Nicht tragende Wände", 13.));
                Grid::new("tl.trennwand").num_columns(3).show(ui, |ui| {
                    zahl(ui, "Ungeklärt und dünner als", "m", &mut a.trennwand_unter, 0.01);
                    zahl(ui, "Wichte", "kN/m³", &mut a.trennwand_wichte, 0.1);
                });
                ui.label(bold("Lasten", 13.));
                Grid::new("tl.lasten").num_columns(3).show(ui, |ui| {
                    zahl(ui, "Bodenaufbau", "kN/m²", &mut a.aufbau, 0.1);
                    zahl(ui, "Nutzlast", "kN/m²", &mut a.nutzlast, 0.1);
                    zahl(ui, "Auflast der Dachplatte", "kN/m²", &mut a.dach, 0.1);
                    zahl(ui, "Treppe, ständig", "kN/m²", &mut a.treppe_g, 0.1);
                    zahl(ui, "Treppe, Nutzung", "kN/m²", &mut a.treppe_q, 0.1);
                    zahl(ui, "Fenster und Türen", "kN/m²", &mut a.oeffnung, 0.1);
                });
                // BIM-23
                ui.checkbox(&mut a.dach_mit_gruen, "Dachauflast enthält die Begrünung schon")
                    .on_hover_text("Sonst kommt die wassergesättigte Eigenlast des Gründachs auf der Dachplatte dazu.");
                ui.label(bold("Boden, Kombinationen und Netz", 13.));
                Grid::new("tl.boden").num_columns(3).show(ui, |ui| {
                    if streifen {
                        ui.label(txt("Streifenfundamente"));
                        ui.label("Bettung je Streifen unter Bilanz und 3D. Keine zusätzliche Bettung der Grundplatte.");
                        ui.end_row();
                    } else { zahl(ui, "Bettung", "MN/m³", &mut a.bettung, 0.5); }
                    ui.label(txt("Land"));
                    ui.horizontal(|ui| {
                        for (l, name) in [(Land::De, "Deutschland"), (Land::At, "Österreich")] {
                            if ui.selectable_label(a.land == l, name).clicked() && a.land != l {
                                a.land = l;
                                a.region.clear();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(txt("Bundesland"));
                    let gewaehlt = if a.region.is_empty() { "fehlt" } else { &a.region };
                    ComboBox::from_id_salt("tl.region")
                        .selected_text(gewaehlt.to_owned())
                        .show_ui(ui, |ui| {
                            for r in tragwerk::regionen(a.land.code()) {
                                ui.selectable_value(&mut a.region, (*r).into(), *r);
                            }
                        });
                    ui.end_row();
                    ui.label(txt("Netzteilung"));
                    ui.add(DragValue::new(&mut a.teilung).range(1..=4).speed(0.05));
                    ui.end_row();
                });
                let mut aktiv=a.zielweite.is_some();
                if ui.checkbox(&mut aktiv,"Ausgangsnetz mit Zielweite aufbauen").on_hover_text("Unterteilt lange Ränder und gemeinsame Anschlüsse vor der Netzteilung. Die Zielweite ist kein Grenzwert für einzelne Kanten.").changed() {
                    a.zielweite=aktiv.then_some(3.);
                    if !aktiv {a.achsraster=false;}
                }
                if let Some(h)=&mut a.zielweite {
                    ui.horizontal(|ui|{
                        ui.label("Zielweite in m");
                        ui.add(DragValue::new(h).range(0.001..=500.).speed(0.05));
                    });
                    ui.checkbox(&mut a.achsraster,"Innenreihen entlang der ersten Konturkante ausrichten").on_hover_text("Alternative zu versetzten Reihen. Freie Diagonalen gleicher Rechtecke zeigen in dieselbe Richtung. Öffnungen, Anschlüsse und Randpunkte bleiben maßgebend. Gilt für alle Netzstufen.");

                }
                ui.checkbox(&mut a.kontrollnetz, "Zweites Netz mit halber Kantenlänge rechnen");
                ui.checkbox(&mut a.integriert,"Bettung über Platten und Streifen integrieren").on_hover_text("Integriert die linearen Setzungen über Dreiecke und entlang der Streifen. Ohne Haken gelten die Knotenfedern aus den Einflussflächen. Beide Verfahren setzen Zugrückhaltung voraus.");
                ui.checkbox(&mut a.innenrotation,"Dreiecksschalen mit inneren Rotationen").on_hover_text("Alternativer Elementansatz für isotrope Schalen. Gesamte Netzfolge damit neu rechnen.");
                pruefwerte::netz(ui, a);
                if let Some(fall) = &a.knickfall {
                    ui.label(format!("Elastische Stabilität · {}", falltitel(fall)));
                    if ui.button("Bezugsfall entfernen").clicked() {
                        a.knickfall=None;
                        a.imperfektion=None;
                    } else {
                        pruefwerte::imperfektion(ui,a);
                    }
                } else {
                    ui.small("Den Bezugsfall für die Stabilität nach dem ersten Lauf im Ergebnis wählen.");
                }
            });
        });
    ui.separator();
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    } else if !luecken.is_empty() {
        ui.label(txt(format!("Es fehlen noch: {}.", luecken.join(", "))).color(SUB));
    }
    ui.horizontal_wrapped(|ui| {
        if laeuft {
            ui.spinner();
            ui.label(txt("Rechnung läuft"));
            if ui.button("Abbrechen").clicked() {
                tat = Some(Tat::Abbrechen);
            }
        } else if ui
            .add_enabled(
                luecken.is_empty(),
                Button::new("Annahmen bestätigen und rechnen"),
            )
            .clicked()
        {
            tat = Some(Tat::Rechnen);
        }
    });
    tat
}

fn ergebnis(
    ui: &mut Ui,
    f: &mut Fenster,
    revision: Stand,
    titel: &std::collections::HashMap<String, String>,
    hoehe: f32,
    gespeichert: Option<&str>,
) -> Option<Tat> {
    let mut tat = None;
    let Some(e) = f.gueltig(revision).cloned() else {
        if f.laeuft() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt("Rechnung läuft"));
            });
        } else if f.gerechnet() {
            let grund = f
                .ergebnis
                .as_ref()
                .and_then(|(_, e)| {
                    if let Some(id) = e
                        .annahmen
                        .flaechen
                        .keys()
                        .chain(f.annahmen.flaechen.keys())
                        .find(|k| e.annahmen.flaechen.get(*k) != f.annahmen.flaechen.get(*k))
                    {
                        return Some(format!("Veraltet. {id} · Flächenansatz geändert."));
                    }
                    if let Some(id) = e
                        .annahmen
                        .staebe
                        .keys()
                        .chain(f.annahmen.staebe.keys())
                        .find(|k| e.annahmen.staebe.get(*k) != f.annahmen.staebe.get(*k))
                    {
                        return Some(format!("Veraltet. {id} · Stabansatz geändert."));
                    }
                    let cache = f.cache.borrow();
                    let q = &cache.as_ref()?.quellen;
                    e.protokoll
                        .eingaben
                        .iter()
                        .find(|(k, v)| {
                            !k.contains('#')
                                && k.as_str() != "tragwerk/annahmen"
                                && q.get(*k) != Some(&v.herkunft.stand)
                        })
                        .map(|(id, _)| {
                            format!("Veraltet. {id} · Modellangaben geändert oder entfernt.")
                        })
                        .or_else(|| {
                            q.keys()
                                .find(|id| !e.protokoll.eingaben.contains_key(*id))
                                .map(|id| format!("Veraltet. {id} · Bauteil hinzugefügt."))
                        })
                })
                .unwrap_or_else(|| {
                    "Veraltet. Modell oder Annahmen haben sich seit der Rechnung geändert.".into()
                });
            ui.label(txt(grund).color(WARNUNG));
            if ui.button("Neu rechnen").clicked() {
                tat = Some(Tat::Rechnen);
            }
        } else {
            ui.label(txt("Noch kein Ergebnis. Zuerst die Annahmen eintragen."));
        }
        if let Some(e) = &f.fehler {
            ui.label(txt(e).color(RED));
        }
        return tat;
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button("Lauf im Projekt speichern").clicked() {
            tat = Some(Tat::Sichern)
        }
        if ui
            .add_enabled(
                gespeichert == Some(e.protokoll.id.as_str()),
                Button::new("Für Bemessung vorbereiten …"),
            )
            .on_disabled_hover_text("Zuerst diesen Lauf im Projekt speichern.")
            .on_hover_text("Im Tragwerk die Systemeingaben prüfen. Der Lauf ist keine Freigabe.")
            .clicked()
        {
            tat = Some(Tat::Bemessung)
        }
    });
    if let Some(fehler) = &f.fehler {
        ui.colored_label(RED, fehler);
    }
    let fall = &e.faelle[f.fall.min(e.faelle.len() - 1)];
    ComboBox::from_id_salt("tl.fall")
        .selected_text(falltitel(&fall.name))
        .width(ui.available_width().min(340.))
        .show_ui(ui, |ui| {
            for (i, x) in e.faelle.iter().enumerate() {
                ui.selectable_value(&mut f.fall, i, falltitel(&x.name));
            }
        });
    let ausgeglichen = fall.resultierende[0]
        .iter()
        .zip(fall.resultierende[1])
        .all(|(last, lager)| (last + lager).abs() < 1e-5);
    ui.label(
        txt(format!(
            "Lasten {} kN · Auflager {} kN · {}",
            komma(-fall.last, 1),
            komma(fall.reaktion, 1),
            if ausgeglichen {
                "im Gleichgewicht"
            } else {
                "nicht im Gleichgewicht"
            }
        ))
        .color(if ausgeglichen { GUT } else { RED }),
    );
    ui.separator();
    ui.label(
        txt(format!(
            "Lineare Rechnung mit {} Knoten und {} Elementen. Momente in Elementmitte.",
            e.knoten, e.elemente
        ))
        .color(SUB),
    );
    for (n, t) in [
        (
            e.ungeklaert.len(),
            "Wände ohne belegte Tragangabe, Zuordnung nur nach Dicke",
        ),
        (e.ecklager.len(), "freie Wandenden mit angenommenem Lager"),
    ] {
        if n > 0 {
            ui.label(txt(format!("{n} {t}")).color(WARNUNG));
        }
    }
    for t in &e.begruenung {
        ui.label(txt(format!("Zusätzlich zur Dachauflast · {t}")).color(SUB));
    }
    if !e.nicht_enthalten.is_empty() {
        let namen = e.nicht_enthalten.join(", ");
        ui.label(txt(format!("Nicht enthalten · {namen}")).color(WARNUNG));
    }
    if fall.arbeit.is_some() {
        ui.collapsing("Verformungsenergie und Arbeitsbilanz",|ui| {
    if let Some(w) = &fall.arbeit {
        ui.small(format!("Energie im diskreten Modell · Stäbe {:.6}, Schalen {:.6}, Lager {:.6} kNm · Arbeitsrest {:.2e} kNm",0.5*w.staebe,0.5*w.schalen,0.5*w.federn,w.rest()));
    }
    if let Some(v) = fall.arbeit.as_ref().and_then(|w| w.anteile.get(&f.auswahl)) {
        ui.small(format!(
            "Gewählte Schale · Energie der Membran {:.6}, Biegung {:.6}, Querschub {:.6} kNm",
            0.5 * v[0],
            0.5 * v[1],
            0.5 * v[2]
        ));
    }
        });
    }
    for (id, b) in &fall.boden {
        ui.small(format!(
            "{id} · {:.3} m² · {:.4} kN · Druck {:.3} bis {:.3} kPa · Rest {:.2e} kN",
            b.flaeche_m2, b.kraft_kn, b.druck_kpa[0], b.druck_kpa[1], b.rest_kn
        ));
        if b.zug_kn > 0. {
            ui.colored_label(
                WARNUNG,
                format!(
                    "{:.3} kN Zug im linearen Ansatz. Kontakt und Zugrückhaltung klären.",
                    b.zug_kn
                ),
            );
        }
    }
    if let Some(k) = &e.konvergenz {
        ui.colored_label(
            if k.erreicht { GUT } else { WARNUNG },
            if k.erreicht {
                "Netzfolge · geprüfte Feld- und Schnittziele erreicht. Stabilität separat prüfen."
            } else {
                "Netzfolge · Konvergenz offen"
            },
        );
    }
    if !e.konvergenz.as_ref().is_some_and(|k| k.erreicht) {
        ui.colored_label(WARNUNG,"Werte des Ausgangsnetzes. Lokale Kräfte, Wege und Spitzen sind nicht als netzunabhängig belegt.");
    }
    if let Some(v) = &fall.vergleich {
        ui.collapsing(format!("Kontrollnetz · {} Knoten · {} Schalen", v.knoten, v.schalen), |ui| {
            ScrollArea::vertical().id_salt("tl.kontrolle").max_height(155.).show(ui, |ui| {
                ui.label(format!("{} gemeinsame Knoten · Rest {:.2e} / {:.2e}", v.gemeinsam, v.rest[0], v.rest[1]));
                ui.small(format!("Lauf {} · Kontrolle {}", e.stand, v.stand));
                ui.label(txt("Spitzenwerte können sich verlagern. Ort und Netzabhängigkeit prüfen. Zwei Netze belegen keine Konvergenz.").color(WARNUNG));
                for z in &v.werte {
                    let zeile = format!("{} · {:.4} → {:.4} {} · Δ Betrag {:+.4} {}",
                        z.name, z.grob, z.fein, z.einheit, z.fein.abs() - z.grob.abs(), z.einheit);
                    ui.label(zeile).on_hover_text(format!(
                        "Ausgangsnetz · {} bei {:.3?} m\nKontrollnetz · {} bei {:.3?} m",
                        z.teil_grob, z.ort_grob, z.teil_fein, z.ort_fein));
                    if let Some(delta) = z.differenz_am_selben_ort {
                        ui.small(format!("Größte örtliche Änderung {delta:.4} {}", z.einheit));
                    }
                }
            });
        });
    }
    if let Some(r) = &fall.stabilitaet {
        match r {
            Ok(s) => {
                ui.label(format!(
                    "Elastisch · αcr {:.4} · Rest {:.2e}",
                    s.faktor, s.rest
                ))
                .on_hover_text(format!(
                    "{}\n{}\n{}",
                    s.verfahren,
                    s.grenzen,
                    s.hinweise.join("\n")
                ));
                ui.small("αcr gilt für das ideale System. Keine Traglast.");
                if let Some(v) = &fall.imperfektion {
                    match v {
                        Ok(w) => {
                            ui.label(format!(
                                "Mit Imperfektion · A {:.4} mm · B {:.4} mm",
                                w.gesamt_mm[0], w.gesamt_mm[1]
                            ));
                        }
                        Err(t) => {
                            ui.colored_label(WARNUNG, t);
                        }
                    }
                }
            }
            Err(grund) => {
                ui.label(txt(format!("Stabilität offen · {grund}")).color(WARNUNG));
            }
        }
    } else if ui.button("Lastfall für Stabilität wählen").clicked() {
        f.annahmen.knickfall = Some(fall.name.clone());
        f.reiter = Reiter::Annahmen;
        return None;
    }
    ui.collapsing("Stabkräfte, Anschlüsse und Auflager", |ui| {
        ScrollArea::vertical()
            .id_salt("tl.kraefte")
            .max_height(155.)
            .show(ui, |ui| {
                ui.small("Stab lokal · N, Qy, Qz in kN · T, My, Mz in kNm");
                if e.annahmen.staebe.values().any(|v|v.sohle.is_some()){
                    ui.small("Am Streifen sind das diskrete Elementendkräfte einschließlich der anteiligen Knotenreaktion. Bei integrierter Bettung zeigt die Netzfolge zusätzlich den Freischnitt mit verteilter Pressung.");
                }
                for (id, paare) in &fall.staebe {
                    if ui.link(titel.get(id).unwrap_or(id)).clicked() {
                        tat = Some(Tat::Zeigen(id.clone()))
                    }
                    for paar in paare {
                        for v in paar {
                            ui.label(format!("{:.3?} m · {:.3?}", v.ort, v.wert));
                        }
                    }
                }
                ui.small("Versatzarme · Kräfte und Momente am Ende und am Bezug in kN und kNm");
                for (id, ziel, a, b, x, y) in &fall.verbindungen {
                    ui.label(format!(
                        "{id} bei {a:.3?} m · {x:.3?} → {ziel} bei {b:.3?} m · {y:.3?}"
                    ));
                }
                ui.small("Globale Summen um den Ursprung · Fx, Fy, Fz in kN · Mx, My, Mz in kNm");
                ui.label(format!(
                    "Lasten {:.6?} · Auflager {:.6?}",
                    fall.resultierende[0], fall.resultierende[1]
                ));
                ui.small("Auflager global · Fx, Fy, Fz in kN · Mx, My, Mz in kNm");
                for (ort, wert) in &fall.auflager {
                    ui.label(format!("{ort:.3?} m · {wert:.3?}"));
                }
            });
    });
    let mut zeilen: Vec<(&String, &Bauteilwert)> = fall.werte.iter().collect();
    zeilen.sort_by(|a, b| {
        (*b.0 == f.auswahl)
            .cmp(&(*a.0 == f.auswahl))
            .then_with(|| b.1.weg_mm.total_cmp(&a.1.weg_mm))
    });
    let breite = ui.available_width() - 14.;
    let spalten = [breite - 200., 100., 100.];
    let zeile = |ui: &mut Ui, t: [RichText; 3], klick: bool| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            let mut an = false;
            for (i, (t, b)) in t.into_iter().zip(spalten).enumerate() {
                let lage = if i == 0 {
                    Layout::left_to_right(Align::Center)
                } else {
                    Layout::right_to_left(Align::Center)
                };
                ui.allocate_ui_with_layout(vec2(b, ZEILE), lage, |ui| {
                    ui.set_min_size(vec2(b, ZEILE));
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                    if i == 0 && klick {
                        an = ui.link(t).on_hover_text("Im Plan zeigen").clicked();
                    } else {
                        ui.label(t);
                    }
                });
            }
            an
        })
        .inner
    };
    zeile(
        ui,
        ["Bauteil", "Weg, mm", "Moment, kNm/m"].map(|t| txt(t).color(SUB)),
        false,
    );
    ScrollArea::vertical()
        .id_salt("tragwerkslauf.werte")
        .max_height((hoehe - 210.).max(ZEILE * 3.))
        .auto_shrink([false, true])
        .show_rows(ui, ZEILE, zeilen.len(), |ui, sichtbar| {
            for (key, w) in &zeilen[sichtbar] {
                let name = e
                    .bilanz
                    .get(*key)
                    .map(|b| b.titel.clone())
                    .or_else(|| titel.get(*key).cloned())
                    .unwrap_or_else(|| (*key).clone());
                let moment = if fall.staebe.contains_key(*key) {
                    "Stab".into()
                } else {
                    komma(w.moment_knm_m, 1)
                };
                let mut t = [name, komma(w.weg_mm, 2), moment].map(txt);
                if **key == f.auswahl {
                    t = t.map(|x| x.strong().color(crate::app::TEAL));
                }
                if zeile(ui, t, true) {
                    tat = Some(Tat::Zeigen((*key).clone()));
                }
            }
        });
    tat
}
