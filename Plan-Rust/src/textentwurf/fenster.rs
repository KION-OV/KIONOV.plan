//! KI-08 · Bereich „Entwurf aus Text“. Links steht, was PLAN verstanden hat und
//! was es annimmt, rechts stehen die Varianten mit Bilanz und Übernahme.
use super::{
    bauen::{self, Fertig},
    bilanz::Bilanz,
    grundriss::{Entwurf, Wandart},
    Angaben, Bauweise, Dachform, Feld, Gelaende, Herkunft, Umfang, Verstaendnis, FACHAUFTRAG, FLAECHE, GESCHOSSE,
    R, WOHNUNGEN, ZIMMER,
};
use crate::app::{bold, txt, Plan, AQUA, EDGE, HAUPT, INK, PAPER, RED, SUB, WARNUNG, WHITE};
use crate::phasen::varianten;
use eframe::egui::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

const ID: &str = "textentwurf";
const BEISPIEL: &str = "Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau";

/// Entworfene Variante, wie sie im Projekt abgelegt ist.
#[derive(Clone)]
struct Abgelegt {
    entwurf: Entwurf,
    bilanz: Bilanz,
    nummer: u32,
    name: String,
    /// Gezeigtes Geschoss.
    geschoss: usize,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    text: String,
    /// Von der Person geändert, geht allem vor.
    person: Angaben,
    /// Vom KI-Agenten zum selben Text genannt.
    agent: Angaben,
    stand: Option<R<Verstaendnis>>,
    fertig: Vec<Abgelegt>,
    /// Vorgaben, aus denen `fertig` entstanden ist.
    gebaut: Option<Verstaendnis>,
    /// Variante, deren Teile gerade gewählt werden.
    teile: Option<usize>,
    umfang: Umfang,
    arbeit: Option<Receiver<R<Vec<Fertig>>>>,
    fehler: String,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.arbeit.is_some()
    }
    /// Zeigt, was ein Auftrag des KI-Agenten ergeben hat.
    pub(super) fn zeigen(&mut self, v: Verstaendnis, agent: Angaben, fertig: Vec<Fertig>, abgelegt: Vec<(u32, String)>) {
        self.text = v.beschreibung.clone();
        self.person = Angaben::default();
        self.agent = agent;
        self.stand = Some(Ok(v.clone()));
        self.annehmen(v, fertig, abgelegt);
    }
    fn annehmen(&mut self, v: Verstaendnis, fertig: Vec<Fertig>, abgelegt: Vec<(u32, String)>) {
        self.fertig = fertig
            .into_iter()
            .zip(abgelegt)
            .map(|(f, (nummer, name))| Abgelegt {
                geschoss: f.entwurf.eingang,
                entwurf: f.entwurf,
                bilanz: f.bilanz,
                nummer,
                name,
            })
            .collect();
        self.gebaut = Some(v);
        self.teile = None;
        self.umfang = Umfang::default();
        self.fehler.clear();
    }
    fn lesen(&mut self) {
        self.stand = if self.text.trim().is_empty() {
            None
        } else {
            Some(Verstaendnis::neu(&self.text, &self.person, &self.agent))
        };
    }
}

enum Tat {
    Schliessen,
    Entwerfen,
    Agent,
    Vergleichen,
    Ganz(usize),
    Teile(usize),
}

impl Plan {
    pub(crate) fn textentwurf_oeffnen(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.tech.pending() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        self.textentwurf.open = true;
    }

    /// Startet den Entwurf im Hintergrund. Das Projekt ändert sich erst, wenn
    /// beide Varianten fertig und geprüft sind.
    pub(super) fn textentwurf_starten(&mut self, c: &Context) -> R<()> {
        let v = self.textentwurf.stand.clone().ok_or("Zuerst das Gebäude beschreiben.")??;
        self.floor_change_ready()?;
        let (tx, rx) = channel();
        let c = c.clone();
        std::thread::Builder::new()
            .name("textentwurf".into())
            .stack_size(16 << 20)
            .spawn(move || {
                let _ = tx.send(bauen::varianten(&v));
                c.request_repaint();
            })
            .map_err(|e| format!("Der Entwurf lässt sich nicht starten: {e}"))?;
        self.textentwurf.arbeit = Some(rx);
        self.textentwurf.fehler.clear();
        Ok(())
    }
    fn textentwurf_takt(&mut self) -> R<()> {
        let Some(rx) = &self.textentwurf.arbeit else { return Ok(()) };
        let antwort = match rx.try_recv() {
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => {
                Err("Der Entwurf wurde unterbrochen. Am Projekt ist nichts geändert. Bitte noch einmal starten.".into())
            }
            Ok(v) => v,
        };
        self.textentwurf.arbeit = None;
        let fertig = antwort?;
        let abgelegt = self.textentwurf_ablegen(&fertig)?;
        let v = self.textentwurf.stand.clone().ok_or("Die Beschreibung fehlt.")??;
        self.textentwurf.annehmen(v, fertig, abgelegt);
        self.note("Zwei Varianten entworfen. Dein Entwurf ist unverändert.", false);
        Ok(())
    }
    fn textentwurf_ganz(&mut self, i: usize) -> R<()> {
        let v = self.textentwurf.fertig.get(i).ok_or("Die Variante fehlt.")?;
        let (nummer, name) = (v.nummer, v.name.clone());
        // Nach einem Schritt zurück kann die Nummer etwas anderes meinen.
        if !varianten::variante(&self.book, nummer).is_ok_and(|v| v.name == name) {
            return Err("Die Variante liegt nicht mehr im Projekt. Bitte neu entwerfen.".into());
        }
        self.variante_uebernehmen(nummer)?;
        self.textentwurf.open = false;
        self.run_entry_action(crate::einstieg::Action::Plan);
        self.note(format!("„{name}“ übernommen. Strg+Z nimmt es in einem Schritt zurück."), false);
        Ok(())
    }
    fn textentwurf_tat(&mut self, c: &Context, tat: Tat) -> R<()> {
        self.textentwurf.fehler.clear();
        match tat {
            Tat::Schliessen => self.textentwurf.open = false,
            Tat::Entwerfen => self.textentwurf_starten(c)?,
            Tat::Agent => {
                self.prompt = self.textentwurf.text.trim().into();
                self.fach_waehlen(Some(&FACHAUFTRAG));
                self.agent_oeffnen();
            }
            Tat::Vergleichen => {
                self.textentwurf.open = false;
                self.entscheidungen_oeffnen();
            }
            Tat::Ganz(i) => self.textentwurf_ganz(i)?,
            Tat::Teile(i) => {
                let e = self.textentwurf.fertig.get(i).ok_or("Die Variante fehlt.")?.entwurf.clone();
                let umfang = self.textentwurf.umfang.clone();
                let text = self.textentwurf_teile(&e, &umfang)?;
                self.textentwurf.open = false;
                self.textentwurf.teile = None;
                self.note(format!("{text}. Strg+Z nimmt es in einem Schritt zurück."), false);
            }
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn textentwurf_ui(&mut self, c: &Context) {
        if let Err(f) = self.textentwurf_takt() {
            self.textentwurf.fehler = f;
        }
        if !self.textentwurf.open {
            return;
        }
        let id = Id::new(ID);
        let flaeche = vec2(crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 110., 300.));
        let haus = (!bauen::leeres_projekt(self)).then(|| {
            let n = self.book.house.as_ref().map_or(1, |h| h.levels.len());
            (0..n).map(|i| self.book.level_name(i)).collect::<Vec<_>>()
        });
        let mut e = std::mem::take(&mut self.textentwurf);
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(flaeche.x);
            inhalt(ui, c, flaeche, haus.as_deref(), &mut e)
        });
        self.textentwurf = e;
        let tat = if antwort.should_close() { Some(Tat::Schliessen) } else { antwort.inner };
        if let Some(tat) = tat {
            if let Err(f) = self.textentwurf_tat(c, tat) {
                self.textentwurf.fehler = f;
            }
        }
    }
    /// Beschreibung eingeben, wie es das Textfeld tut.
    #[cfg(test)]
    pub(super) fn textentwurf_schreiben(&mut self, text: &str) {
        self.textentwurf.text = text.into();
        self.textentwurf.agent = Angaben::default();
        self.textentwurf.lesen();
    }
    #[cfg(test)]
    pub(super) fn textentwurf_warten(&mut self) -> Vec<(u32, String)> {
        for _ in 0..6000 {
            if !self.textentwurf.pending() {
                break;
            }
            if let Err(f) = self.textentwurf_takt() {
                self.textentwurf.fehler = f;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(self.textentwurf.fehler.is_empty(), "{}", self.textentwurf.fehler);
        self.textentwurf.fertig.iter().map(|f| (f.nummer, f.name.clone())).collect()
    }
    #[cfg(test)]
    pub(super) fn textentwurf_ganz_uebernehmen(&mut self, i: usize) -> R<()> {
        self.textentwurf_ganz(i)
    }
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
fn spalte(ui: &mut Ui, name: &str, groesse: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        ScrollArea::vertical().id_salt((ID, name)).max_height(groesse.y).auto_shrink([false, false]).show(ui, add);
    });
}

fn inhalt(ui: &mut Ui, c: &Context, flaeche: Vec2, haus: Option<&[String]>, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Entwurf aus Text"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if !e.fertig.is_empty() && ui.add(knopf("Varianten vergleichen", false)).clicked() {
                tat = Some(Tat::Vergleichen);
            }
        });
    });
    if !e.fehler.is_empty() {
        ui.label(txt(&e.fehler).size(13.).color(RED));
    }
    ui.add_space(8.);
    if flaeche.x >= 960. {
        let links = (flaeche.x * 0.36).clamp(380., 520.);
        ui.horizontal_top(|ui| {
            spalte(ui, "vorgaben", vec2(links, flaeche.y), |ui| tat = vorgaben(ui, e).or(tat.take()));
            ui.add_space(24.);
            spalte(ui, "varianten", vec2(flaeche.x - links - 40., flaeche.y), |ui| {
                tat = ergebnisse(ui, haus, e).or(tat.take());
            });
        });
    } else {
        spalte(ui, "alles", flaeche, |ui| {
            tat = vorgaben(ui, e).or(tat.take());
            ui.add_space(24.);
            tat = ergebnisse(ui, haus, e).or(tat.take());
        });
    }
    tat
}

// ---- Links: Beschreibung und Vorgaben ----

fn vorgaben(ui: &mut Ui, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let l = ui.label(bold("Beschreibung", 15.));
    let feld = TextEdit::multiline(&mut e.text)
        .hint_text(BEISPIEL)
        .desired_rows(4)
        .desired_width(ui.available_width() - 8.)
        .char_limit(2000);
    let frei = e.arbeit.is_none();
    if ui.add_enabled(frei, feld).labelled_by(l.id).changed() {
        // Angaben des Agenten gehören zum alten Wortlaut.
        e.agent = Angaben::default();
        e.lesen();
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        let bereit = matches!(e.stand, Some(Ok(_)));
        let text = if e.fertig.is_empty() { "Zwei Varianten entwerfen" } else { "Neu entwerfen" };
        if ui.add_enabled(bereit && frei, knopf(text, e.fertig.is_empty())).clicked() {
            tat = Some(Tat::Entwerfen);
        }
        let agent = ui
            .add_enabled(frei && !e.text.trim().is_empty(), knopf("Vom KI-Agenten lesen lassen", false))
            .on_hover_text("Öffnet den Auftrag im Agentenbereich. Gesendet wird erst nach deiner Freigabe.");
        if agent.clicked() {
            tat = Some(Tat::Agent);
        }
        if !frei {
            ui.spinner();
            ui.label(txt("Varianten werden gebaut und geprüft").size(13.));
        }
    });
    ui.add_space(12.);
    let v = match &e.stand {
        None => {
            ui.label(
                txt("PLAN liest die Beschreibung auf diesem Gerät und zeigt vor dem Entwurf, was es annimmt.").size(13.).color(SUB),
            );
            return tat;
        }
        Some(Err(f)) => {
            ui.label(txt(f).size(13.).color(RED));
            // Der Fehler kann aus einer geänderten Angabe stammen.
            if e.person != Angaben::default() && ui.add(knopf("Meine Änderungen zurücksetzen", false)).clicked() {
                e.person = Angaben::default();
                e.lesen();
            }
            return tat;
        }
        Some(Ok(v)) => v.clone(),
    };
    ui.label(bold("Verstanden und angenommen", 15.));
    let annahmen = v.annahmen().count();
    ui.label(
        txt(format!(
            "{}. Jede Angabe lässt sich ändern.",
            crate::text::anzahl(annahmen, "Angabe ist angenommen", "Angaben sind angenommen")
        ))
        .size(13.)
        .color(SUB),
    );
    ui.add_space(4.);
    let mut geaendert = false;
    ui.add_enabled_ui(frei, |ui| {
        for &f in Feld::ALLE {
            geaendert |= zeile(ui, f, &v, &mut e.person);
        }
    });
    if geaendert {
        e.lesen();
    }
    if !v.offen.is_empty() {
        ui.add_space(8.);
        ui.label(bold("Noch nicht berücksichtigt", 14.));
        for o in &v.offen {
            ui.label(txt(o).size(13.).color(WARNUNG));
        }
    }
    tat
}

/// Auswahl aus festen Werten. Wahr, wenn sich etwas ändert.
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, f: Feld, jetzt: T, werte: &[(T, String)], ziel: &mut Option<T>) -> bool {
    let text = werte.iter().find(|w| w.0 == jetzt).map_or("", |w| w.1.as_str());
    let mut neu = jetzt;
    ComboBox::from_id_salt((ID, f)).selected_text(txt(text).size(13.)).width(170.).show_ui(ui, |ui| {
        for (w, t) in werte {
            ui.selectable_value(&mut neu, *w, txt(t).size(13.));
        }
    });
    if neu != jetzt {
        *ziel = Some(neu);
    }
    neu != jetzt
}
fn ganz(ui: &mut Ui, jetzt: usize, von: usize, bis: usize, ziel: &mut Option<usize>) -> bool {
    let mut n = jetzt;
    let neu = ui.add_sized([72., 28.], DragValue::new(&mut n).range(von..=bis).speed(0.1)).changed() && n != jetzt;
    if neu {
        *ziel = Some(n);
    }
    neu
}
fn zeile(ui: &mut Ui, f: Feld, v: &Verstaendnis, p: &mut Angaben) -> bool {
    let w = &v.werte;
    let herkunft = v.herkunft.get(&f);
    let mut neu = false;
    let ja_nein = [(true, "ja".to_owned()), (false, "nein".to_owned())];
    ui.push_id((ID, "zeile", f), |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(36.);
            ui.allocate_ui_with_layout(vec2(170., 24.), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(170.);
                ui.add(Label::new(txt(f.titel()).size(13.)).truncate());
            });
            neu = match f {
                Feld::Wohnungen => ganz(ui, w.wohnungen, *WOHNUNGEN.start(), *WOHNUNGEN.end(), &mut p.wohnungen),
                Feld::Barrierefrei => ganz(ui, w.barrierefrei, 0, w.wohnungen, &mut p.barrierefrei),
                Feld::Zimmer => ganz(ui, w.zimmer, *ZIMMER.start(), *ZIMMER.end(), &mut p.zimmer),
                Feld::Wohnflaeche => {
                    let mut m2 = w.wohnflaeche;
                    let feld = DragValue::new(&mut m2).range(FLAECHE).speed(0.5).fixed_decimals(0).suffix(" m²");
                    let anders = ui.add_sized([72., 28.], feld).changed() && m2 != w.wohnflaeche;
                    if anders {
                        p.wohnflaeche = Some(m2.round());
                    }
                    anders
                }
                Feld::Geschosse => {
                    let mut wahl = w.geschosse.unwrap_or(0);
                    ComboBox::from_id_salt((ID, f)).selected_text(txt(v.wert(f)).size(13.)).width(170.).show_ui(ui, |ui| {
                        for n in GESCHOSSE.filter(|n| *n <= w.wohnungen) {
                            ui.selectable_value(&mut wahl, n, txt(n.to_string()).size(13.));
                        }
                    });
                    let anders = wahl != w.geschosse.unwrap_or(0);
                    if anders {
                        p.geschosse = Some(wahl);
                    }
                    anders
                }
                Feld::Gelaende => {
                    let werte: Vec<_> = Gelaende::ALLE.iter().map(|g| (*g, g.titel().to_owned())).collect();
                    auswahl(ui, f, w.gelaende, &werte, &mut p.gelaende)
                }
                Feld::Bauweise => {
                    let werte: Vec<_> = Bauweise::ALLE.iter().map(|g| (*g, g.titel().to_owned())).collect();
                    auswahl(ui, f, w.bauweise, &werte, &mut p.bauweise)
                }
                Feld::Dach => {
                    let mut wahl = w.dach;
                    ComboBox::from_id_salt((ID, f)).selected_text(txt(v.wert(f)).size(13.)).width(170.).show_ui(ui, |ui| {
                        for d in Dachform::ALLE {
                            ui.selectable_value(&mut wahl, Some(*d), txt(d.titel()).size(13.));
                        }
                    });
                    let anders = wahl != w.dach;
                    if anders {
                        p.dach = wahl;
                    }
                    anders
                }
                Feld::Keller => auswahl(ui, f, w.keller, &ja_nein, &mut p.keller),
                Feld::Aufzug => auswahl(ui, f, w.aufzug, &ja_nein, &mut p.aufzug),
                Feld::Balkone => auswahl(ui, f, w.balkone, &ja_nein, &mut p.balkone),
            };
            if herkunft == Some(&Herkunft::Geaendert)
                && ui.link(txt("Zurücksetzen").size(13.)).on_hover_text("Wieder aus dem Text lesen oder annehmen").clicked()
            {
                zuruecksetzen(p, f);
                neu = true;
            }
        });
        if let Some(h) = herkunft {
            ui.label(txt(h.text()).size(12.).color(if h.angenommen() { WARNUNG } else { SUB }));
        }
        ui.add_space(4.);
    });
    neu
}
fn zuruecksetzen(p: &mut Angaben, f: Feld) {
    match f {
        Feld::Wohnungen => p.wohnungen = None,
        Feld::Barrierefrei => p.barrierefrei = None,
        Feld::Zimmer => p.zimmer = None,
        Feld::Wohnflaeche => p.wohnflaeche = None,
        Feld::Geschosse => p.geschosse = None,
        Feld::Gelaende => p.gelaende = None,
        Feld::Bauweise => p.bauweise = None,
        Feld::Dach => p.dach = None,
        Feld::Keller => p.keller = None,
        Feld::Aufzug => p.aufzug = None,
        Feld::Balkone => p.balkone = None,
    }
}

// ---- Rechts: Varianten ----

fn ergebnisse(ui: &mut Ui, haus: Option<&[String]>, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    if e.fertig.is_empty() {
        ui.label(bold("Varianten", 15.));
        ui.label(txt("Hier erscheinen zwei Varianten mit Grundriss und Flächen. Dein Entwurf ändert sich erst, wenn du eine übernimmst.").size(13.).color(SUB));
        return None;
    }
    if !matches!((&e.stand, &e.gebaut), (Some(Ok(a)), Some(b)) if a == b) {
        ui.label(txt("Die Vorgaben haben sich geändert. Die Varianten zeigen noch den vorigen Stand.").size(13.).color(WARNUNG));
    }
    ui.label(
        txt("Kosten, Statik, Energie und Raumluft beider Varianten stehen unter „Varianten vergleichen“.").size(13.).color(SUB),
    );
    ui.add_space(8.);
    let Editor { fertig, teile, umfang, arbeit, .. } = e;
    let frei = arbeit.is_none();
    let breite = ui.available_width();
    let nebeneinander = breite >= 640.;
    let je = if nebeneinander { (breite - 24.) / fertig.len() as f32 } else { breite };
    let mut karten = |ui: &mut Ui| {
        for (i, a) in fertig.iter_mut().enumerate() {
            ui.allocate_ui_with_layout(vec2(je, 0.), Layout::top_down(Align::Min), |ui| {
                ui.set_width(je - 12.);
                ui.push_id((ID, "karte", i), |ui| {
                    if let Some(t) = karte(ui, haus, i, a, teile, umfang, frei) {
                        tat = Some(t);
                    }
                });
            });
            ui.add_space(16.);
        }
    };
    if nebeneinander {
        ui.horizontal_top(|ui| karten(ui));
    } else {
        karten(ui);
    }
    tat
}

fn karte(
    ui: &mut Ui,
    haus: Option<&[String]>,
    i: usize,
    a: &mut Abgelegt,
    teile: &mut Option<usize>,
    umfang: &mut Umfang,
    frei: bool,
) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(&a.name, 16.));
    ui.label(txt(a.entwurf.typ.beschreibung()).size(13.).color(SUB));
    ui.label(txt(a.entwurf.kurz()).size(13.));
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        for g in 0..a.entwurf.anzahl_geschosse() {
            ui.selectable_value(&mut a.geschoss, g, txt(a.entwurf.geschossname(g)).size(13.));
        }
    });
    grundrissbild(ui, &a.entwurf, a.geschoss);
    let gruppe = |ui: &mut Ui, titel: &str, zeilen: Vec<(&'static str, String)>| {
        ui.add_space(8.);
        ui.label(bold(titel, 14.));
        for (t, w) in zeilen {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(t).size(13.).color(SUB));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(Label::new(txt(w).size(13.)).wrap());
                });
            });
        }
    };
    gruppe(ui, "Flächen", a.bilanz.flaechen());
    gruppe(ui, "Abweichung vom Raumprogramm", a.bilanz.programm());
    gruppe(ui, "Tageslicht", a.bilanz.tageslicht());
    ui.label(txt("Entwurfsregel: Fenster mit mindestens einem Achtel der Bodenfläche. Das ist kein Nachweis.").size(12.).color(SUB));
    for h in &a.entwurf.hinweise {
        ui.label(txt(h).size(13.).color(WARNUNG));
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(frei, knopf("Ganz übernehmen", *teile != Some(i))).clicked() {
            tat = Some(Tat::Ganz(i));
        }
        if ui.add_enabled(frei, knopf("In Teilen …", false)).clicked() {
            *teile = if *teile == Some(i) { None } else { Some(i) };
            *umfang = Umfang { dach: haus.is_none(), ..Default::default() };
        }
    });
    if *teile == Some(i) {
        ui.add_space(4.);
        if let Some(ebenen) = haus {
            ui.label(txt("Im vorhandenen Haus ersetzt PLAN Innenwände, Öffnungen und Räume. Die Außenwände bleiben.").size(13.));
            for (ix, name) in ebenen.iter().enumerate().take(a.entwurf.anzahl_geschosse()) {
                let mut an = umfang.geschosse.contains(&ix);
                if ui.checkbox(&mut an, txt(name).size(13.)).changed() {
                    umfang.geschosse.retain(|g| *g != ix);
                    if an {
                        umfang.geschosse.push(ix);
                        umfang.geschosse.sort_unstable();
                    }
                }
            }
            ui.checkbox(&mut umfang.dach, txt("Dach").size(13.));
        } else {
            ui.label(txt("Geschosse, Außenwände, Fenster und tragende Wände kommen immer.").size(13.));
            for (an, name) in [
                (&mut umfang.ausbau, "Leichte Wände, Innentüren und Räume"),
                (&mut umfang.erschliessung, "Treppen und Aufzug"),
                (&mut umfang.freiflaechen, "Balkone und Terrassen"),
                (&mut umfang.dach, "Dach"),
                (&mut umfang.gruendung, "Gründung"),
                (&mut umfang.gelaende, "Angenommenes Gelände"),
            ] {
                ui.checkbox(an, txt(name).size(13.));
            }
        }
        let genug = haus.is_none() || umfang.dach || !umfang.geschosse.is_empty();
        if ui.add_enabled(frei && genug, knopf("Auswahl übernehmen", true)).clicked() {
            tat = Some(Tat::Teile(i));
        }
    }
    tat
}

/// Grundriss eines Geschosses mit Raumnamen, Norden oben.
fn grundrissbild(ui: &mut Ui, e: &Entwurf, ix: usize) {
    let Some(g) = e.geschosse.get(ix) else { return };
    let breite = ui.available_width();
    let mass = (breite as f64 - 16.) / (e.breite + 0.4);
    let mass = mass.min(260. / (e.tiefe + 0.4));
    let (r, _) = ui.allocate_exact_size(vec2(breite, ((e.tiefe + 0.4) * mass) as f32 + 16.), Sense::hover());
    let maler = ui.painter_at(r);
    maler.rect(r, 9., WHITE, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let links = r.center().x - ((e.breite * 0.5) * mass) as f32;
    let oben = r.top() + 8. + (0.2 * mass) as f32;
    let p = |q: crate::kern::Pt| pos2(links + (q.x * mass) as f32, oben + (q.y * mass) as f32);
    for ((a, b), art) in &g.waende {
        let dicke = match art {
            Wandart::Aussen => 0.40,
            Wandart::Kern | Wandart::Trenn => 0.24,
            Wandart::Tragend => 0.16,
            Wandart::Leicht => 0.10,
        };
        maler.line_segment([p(*a), p(*b)], Stroke::new(((dicke * mass) as f32).max(1.), INK));
    }
    for l in &g.loecher {
        let (a, b) = l.achse;
        let weite = l.mass.map_or(
            match l.bauart {
                "fenster_2" => 1.51,
                "fenster_3" | "hebeschiebe" => 2.51,
                _ => 1.01,
            },
            |m| m.0,
        );
        let lang = a.dist(b).max(1e-6);
        let halb = (b + a * -1.) * (weite * 0.5 / lang);
        let farbe = if l.bauart.starts_with("tuer") { WHITE } else { AQUA };
        maler.line_segment([p(l.ort + halb * -1.), p(l.ort + halb)], Stroke::new(((0.2 * mass) as f32).max(2.), farbe));
    }
    if mass > 14. {
        for q in &g.raeume {
            let name = q.name.split(',').next().unwrap_or_default();
            let bild = maler.layout_no_wrap(name.into(), FontId::proportional(10.), SUB);
            // Zwischen den nächsten Wänden links und rechts. Was nicht passt, entfällt.
            let (mut links, mut rechts) = (0., e.breite);
            for ((a, b), _) in &g.waende {
                let quer = (a.x - b.x).abs() < 1e-6 && q.punkt.y > a.y.min(b.y) && q.punkt.y < a.y.max(b.y);
                if quer && a.x < q.punkt.x {
                    links = a.x.max(links);
                } else if quer {
                    rechts = a.x.min(rechts);
                }
            }
            if ((rechts - links - 0.3) * mass) as f32 >= bild.size().x {
                let mitte = p(crate::kern::Pt::new((links + rechts) / 2., q.punkt.y));
                maler.galley(mitte - bild.size() * 0.5, bild, SUB);
            }
        }
    }
    ui.label(
        txt(format!("Norden oben. {}", if g.unten { "Dieses Geschoss liegt im Gelände." } else { "" }).trim_end().to_owned())
            .size(12.)
            .color(SUB),
    );
}
