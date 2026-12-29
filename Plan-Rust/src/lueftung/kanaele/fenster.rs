//! Fenster „Kanäle und Formteile“: Strang wählen, Teilstrecken und Auslässe
//! als Tabelle, Befunde und Eingabe. Änderungen gehen als [`Kanalauftrag`] in
//! einen Entwurf. Erst „Übernehmen“ schreibt ihn als einen zurücknehmbaren
//! Schritt in den Plan.
use super::auftrag::{anwenden, Kanalauftrag};
use super::auswertung::{Auswertung, Befund, Ort};
use super::eingabe::{auslass_editor, dichte_editor, strecken_editor, Felder};
use super::netz::Lage;
use super::*;
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, RED, SOFT, SUB, TEAL, WARNUNG, WHITE};
use crate::detail::Book;
use crate::kern::Doc;
use crate::rechnung::Rechenstand;
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was Fenster und Grundriss zeigen. Mit Entwurf ist das die Vorschau.
pub(super) struct Kanalbild {
    pub lage: Lage,
    pub luft: Lueftung,
    /// Fehlt, solange es keinen Zu- oder Abluftstrang gibt.
    pub werte: Option<Auswertung>,
    /// Übernommener Stand zum Vergleich. Nur mit Entwurf vorhanden.
    pub bisher: Option<Auswertung>,
    /// Alle Zu- und Abluftstränge für die Übersicht.
    pub alle: Vec<Auswertung>,
    pub stand: Rechenstand,
    /// LUE-08: Schall je Raum und zwischen Räumen über alle Stränge.
    pub schall: schall::Raumschall,
    pub raumstand: Rechenstand,
    pub texte: Vec<String>,
}
/// Wovon das Bild abhängt.
struct Schluessel {
    revision: [u64; 2],
    luft: Lueftung,
    entwurf: Vec<Kanalauftrag>,
    strang: String,
}

#[derive(Default)]
pub(crate) struct Kanalfenster {
    pub(super) offen: bool,
    pub(super) strang: String,
    pub(super) wahl: Option<Wahl>,
    pub(super) reiter: Reiter,
    pub(super) entwurf: Vec<Kanalauftrag>,
    pub(super) felder: Felder,
    /// Übernommener Rechenstand des gewählten Strangs. Er lebt nur im Fenster
    /// und entsteht aus den gespeicherten Eingaben jederzeit neu.
    stand: Rechenstand,
    schluessel: Option<Schluessel>,
    pub(super) bild: Option<Arc<Kanalbild>>,
    pub(super) fehler: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wahl {
    Strecke(u32),
    Auslass(u32),
}
/// Ansichten auf denselben Strang.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Kanaele,
    Verlust,
    Geraet,
    Abgleich,
    Schall,
}
pub(super) enum Tat {
    Reiter(Reiter),
    Vormerken(Kanalauftrag),
    Uebernehmen,
    Verwerfen,
    Waehlen(Wahl),
    Strang(String),
}

/// Der gewählte Strang ist schon gerechnet, die übrigen kommen hinzu.
fn alle_straenge(lage: &Lage, l: &Lueftung, w: Option<&Auswertung>) -> R<Vec<Auswertung>> {
    lage.netze
        .iter()
        .map(|n| match w.filter(|w| w.strang == n.kennung) {
            Some(w) => Ok(w.clone()),
            None => Auswertung::neu(lage, &n.kennung, l, &mut Rechenstand::default()),
        })
        .collect()
}

fn raumschall(
    lage: &Lage,
    l: &Lueftung,
    alle: &[Auswertung],
) -> R<(schall::Raumschall, Rechenstand)> {
    let mut stand = Rechenstand::default();
    let s = schall::raumschall(lage, &l.kanaele.schall, alle, &mut stand)?;
    Ok((s, stand))
}

impl Kanalfenster {
    pub(crate) fn pending(&self) -> bool {
        !self.entwurf.is_empty()
    }
    /// Auslass, dessen Weg der Grundriss hervorhebt. Ohne Auswahl ist das in
    /// „Druckverlust“, „Gerät“ und „Abgleich“ der ungünstigste.
    pub(super) fn wegziel(&self, w: &Auswertung) -> Option<u32> {
        match (self.wahl, self.reiter) {
            (Some(Wahl::Auslass(id)), _) => Some(id),
            (Some(Wahl::Strecke(_)), _) | (None, Reiter::Kanaele | Reiter::Schall) => None,
            (None, _) => w.netz.punkt,
        }
    }
    /// Bild nur bei geändertem Plan, Strang, Eingaben oder Entwurf neu rechnen.
    pub(super) fn aktualisiere(&mut self, doc: &Doc, book: &Book, revision: [u64; 2]) {
        let gleich = self.schluessel.as_ref().is_some_and(|s| {
            s.revision == revision
                && s.strang == self.strang
                && s.luft == book.lueftung
                && s.entwurf == self.entwurf
        });
        if gleich {
            return;
        }
        let lage = Lage::lesen(doc, book);
        if lage.netz(&self.strang).is_none() {
            self.strang = lage
                .netze
                .first()
                .map(|n| n.kennung.clone())
                .unwrap_or_default();
            self.wahl = None;
        }
        self.schluessel = Some(Schluessel {
            revision,
            luft: book.lueftung.clone(),
            entwurf: self.entwurf.clone(),
            strang: self.strang.clone(),
        });
        self.felder.neu_laden();
        match self.rechne(lage, &book.lueftung) {
            Ok(b) => self.bild = Some(Arc::new(b)),
            Err(e) => {
                self.bild = None;
                self.fehler = Some(e);
            }
        }
    }
    fn rechne(&mut self, lage: Lage, alt: &Lueftung) -> R<Kanalbild> {
        self.fehler = None;
        let bisher = if lage.netz(&self.strang).is_some() {
            Some(Auswertung::neu(&lage, &self.strang, alt, &mut self.stand)?)
        } else {
            None
        };
        if !self.entwurf.is_empty() {
            match anwenden(&self.entwurf, &lage, alt) {
                Ok((luft, texte)) => {
                    // Die Vorschau rechnet auf einer Kopie. Der übernommene
                    // Rechenstand bleibt unberührt.
                    let mut stand = self.stand.clone();
                    let werte = if bisher.is_some() {
                        Some(Auswertung::neu(&lage, &self.strang, &luft, &mut stand)?)
                    } else {
                        None
                    };
                    let alle = alle_straenge(&lage, &luft, werte.as_ref())?;
                    let (schall, raumstand) = raumschall(&lage, &luft, &alle)?;
                    return Ok(Kanalbild {
                        lage,
                        luft,
                        werte,
                        bisher,
                        alle,
                        stand,
                        schall,
                        raumstand,
                        texte,
                    });
                }
                Err(e) => {
                    self.fehler = Some(format!("Der Entwurf passt nicht mehr zum Plan. {e}"));
                }
            }
        }
        let alle = alle_straenge(&lage, alt, bisher.as_ref())?;
        let (schall, raumstand) = raumschall(&lage, alt, &alle)?;
        Ok(Kanalbild {
            lage,
            luft: alt.clone(),
            werte: bisher,
            bisher: None,
            alle,
            stand: self.stand.clone(),
            schall,
            raumstand,
            texte: vec![],
        })
    }
}

impl Plan {
    fn kanal_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    pub(crate) fn kanal_oeffnen(&mut self) {
        self.luft.kanaele.offen = true;
    }
    /// Geprüfte Aufträge in den Entwurf legen. Der Plan bleibt unverändert.
    pub(super) fn kanal_vormerken(&mut self, neu: Vec<Kanalauftrag>) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let mut liste = self.luft.kanaele.entwurf.clone();
        liste.extend(neu);
        let lage = Lage::lesen(&self.doc, &self.book);
        anwenden(&liste, &lage, &self.book.lueftung)?;
        self.luft.kanaele.entwurf = liste;
        self.luft.kanaele.offen = true;
        Ok(())
    }
    /// Entwurf als einen Schritt übernehmen. Scheitert das, bleibt er stehen.
    pub(super) fn kanal_uebernehmen(&mut self) -> R<()> {
        let liste = self.luft.kanaele.entwurf.clone();
        self.kanal_ausfuehren(&liste)?;
        self.luft.kanaele.entwurf.clear();
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn kanal_fenster(&mut self, c: &Context) {
        if !self.luft.kanaele.offen {
            return;
        }
        let revision = self.kanal_revision();
        let f = &mut self.luft.kanaele;
        f.aktualisiere(&self.doc, &self.book, revision);
        let mut taten = Vec::new();
        let mut offen = true;
        // Innerhalb der Arbeitsfläche, ohne Kopf- und Statuszeile zu verdecken.
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 800.);
        let hoehe = (feld.height() - 76.).clamp(160., 620.);
        Window::new("Kanäle und Formteile")
            .id(Id::new("luftkanaele"))
            .open(&mut offen)
            .default_width(breite)
            .max_width(breite.max(feld.width() - 56.))
            .constrain_to(feld)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    inhalt(ui, f, &mut taten);
                });
            });
        f.offen = offen;
        for t in taten {
            let ergebnis = match t {
                Tat::Vormerken(a) => self.kanal_vormerken(vec![a]),
                Tat::Uebernehmen => self.kanal_uebernehmen(),
                Tat::Verwerfen => {
                    self.luft.kanaele.entwurf.clear();
                    Ok(())
                }
                Tat::Waehlen(w) => {
                    self.luft.kanaele.wahl = Some(w);
                    Ok(())
                }
                Tat::Reiter(r) => {
                    self.luft.kanaele.reiter = r;
                    Ok(())
                }
                Tat::Strang(s) => {
                    self.luft.kanaele.strang = s;
                    self.luft.kanaele.wahl = None;
                    Ok(())
                }
            };
            if let Err(e) = ergebnis {
                self.note(e, true);
            }
        }
    }
}

fn inhalt(ui: &mut Ui, f: &mut Kanalfenster, taten: &mut Vec<Tat>) {
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
    if f.pending() {
        let texte = f.bild.as_ref().map(|b| b.texte.clone()).unwrap_or_default();
        vorschau(ui, &texte, f.bild.is_some() && f.fehler.is_none(), taten);
    }
    let Some(b) = f.bild.clone() else {
        return;
    };
    let Some(w) = &b.werte else {
        ui.label(txt(
            "Es gibt noch keinen Zu- oder Abluftstrang. Zuerst unter „Leitungsnetze“ Zentrale, Abzweige und Auslässe zeichnen.",
        ));
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Strang", 13.));
        for n in &b.lage.netze {
            if ui
                .selectable_label(n.kennung == f.strang, &n.name)
                .clicked()
            {
                taten.push(Tat::Strang(n.kennung.clone()));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Ansicht", 13.));
        for (r, t) in [
            (Reiter::Kanaele, "Teilstrecken und Angaben"),
            (Reiter::Verlust, "Druckverlust"),
            (Reiter::Geraet, "Gerät"),
            (Reiter::Abgleich, "Abgleich"),
            (Reiter::Schall, "Schall"),
        ] {
            if ui.selectable_label(f.reiter == r, t).clicked() {
                taten.push(Tat::Reiter(r));
            }
        }
    });
    ui.label(txt(
        "Länge und Verlauf kommen aus dem Leitungsnetz, die Luftmengen aus den Raumwerten. Innenmaße, Reibung, Beiwerte und Luftdichte sind Eingaben mit Quelle. Ohne Quelle bleibt das Ergebnis ungeklärt.",
    ));
    dichte_editor(ui, &mut f.felder, &b, &f.strang, taten);
    ui.add_space(6.);
    match f.reiter {
        Reiter::Kanaele => kanaele(ui, f, &b, w, taten),
        Reiter::Verlust => super::verlustbild::ansicht(ui, f, &b, w, taten),
        Reiter::Geraet => super::geraetbild::ansicht(ui, f, &b, w, taten),
        Reiter::Abgleich => super::abgleichbild::ansicht(ui, f, &b, w, taten),
        Reiter::Schall => schall::ansicht(ui, f, &b, w, taten),
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Tabelle kopieren")
            .on_hover_text("Teilstrecken, Auslässe und Befunde für eine Tabellenkalkulation")
            .clicked()
        {
            let entwurf = if b.bisher.is_some() {
                "Vorschau, noch nicht übernommen\n"
            } else {
                ""
            };
            ui.ctx()
                .copy_text(format!("{entwurf}{}{}", w.text(), b.schall.text()));
        }
        ui.label(txt(format!("Eingaberevision {}", b.luft.eingabe)));
    });
    ui.label(txt(HINWEIS));
}

fn kanaele(ui: &mut Ui, f: &mut Kanalfenster, b: &Kanalbild, w: &Auswertung, taten: &mut Vec<Tat>) {
    ui.label(bold("Teilstrecken", 13.5));
    strecken(ui, w, b.bisher.as_ref(), f.wahl, taten);
    ui.add_space(6.);
    ui.label(bold("Auslässe", 13.5));
    auslaesse(ui, w, b.bisher.as_ref(), f.wahl, taten);
    befunde(
        ui,
        &w.befunde,
        "Alle Angaben dieses Strangs sind vorhanden und belegt.",
        taten,
    );
    match f.wahl {
        Some(Wahl::Strecke(id)) => {
            ui.separator();
            strecken_editor(ui, &mut f.felder, b, id, taten);
        }
        Some(Wahl::Auslass(id)) => {
            ui.separator();
            auslass_editor(ui, &mut f.felder, b, id, taten);
        }
        None => {
            ui.add_space(6.);
            ui.label(txt(
                "Eine Teilstrecke oder einen Auslass wählen, um Angaben einzugeben.",
            ));
        }
    }
}

fn vorschau(ui: &mut Ui, texte: &[String], moeglich: bool, taten: &mut Vec<Tat>) {
    Frame::new()
        .fill(SOFT)
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(6)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.label(bold("Vorschau · noch nicht übernommen", 13.));
            for t in texte {
                ui.label(txt(format!("• {t}")));
            }
            ui.horizontal(|ui| {
                let b = Button::new(RichText::new("Übernehmen").color(WHITE)).fill(HAUPT);
                if ui.add_enabled(moeglich, b).clicked() {
                    taten.push(Tat::Uebernehmen);
                }
                if ui.button("Verwerfen").clicked() {
                    taten.push(Tat::Verwerfen);
                }
            });
        });
    ui.add_space(6.);
}

/// Ein offener Wert ist ein Strich. Änderungen des Entwurfs sind hervorgehoben.
pub(super) fn zelle(ui: &mut Ui, v: Option<f64>, bisher: Option<Option<f64>>, stellen: usize) {
    let text = |v: Option<f64>| v.map_or_else(|| "–".to_string(), |v| fest(v, stellen));
    match bisher {
        Some(alt) if text(alt) != text(v) => {
            ui.label(bold(text(v), 12.5).color(TEAL))
                .on_hover_text(format!("bisher {}", text(alt)));
        }
        _ => {
            ui.label(text(v));
        }
    }
}
pub(super) fn status(ui: &mut Ui, offen: Option<&str>) {
    let Some(t) = offen else {
        ui.label(txt("gerechnet").color(GUT));
        return;
    };
    // Lange Begründungen stehen vollständig bei den Befunden.
    let kurz: String = if t.chars().count() > 38 {
        t.chars().take(37).chain(['…']).collect()
    } else {
        t.into()
    };
    ui.label(txt(kurz).color(WARNUNG)).on_hover_text(t);
}

fn strecken(
    ui: &mut Ui,
    w: &Auswertung,
    bisher: Option<&Auswertung>,
    wahl: Option<Wahl>,
    taten: &mut Vec<Tat>,
) {
    if w.strecken.is_empty() {
        ui.label(txt("Dieser Strang hat noch keine Strecke."));
        return;
    }
    ScrollArea::horizontal()
        .id_salt("kanal-strecken-rolle")
        .show(ui, |ui| {
            Grid::new("kanal-strecken")
                .striped(true)
                .num_columns(10)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Strecke",
                        "Innen",
                        "Frei m²",
                        "Länge m",
                        "Luft m³/h",
                        "v m/s",
                        "Reibung Pa",
                        "Einzel Pa",
                        "Verlust Pa",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for z in &w.strecken {
                        let alt = bisher.and_then(|b| b.strecke(z.id));
                        let an = wahl == Some(Wahl::Strecke(z.id));
                        let mut hinweis = format!("{} nach {}", z.namen[0], z.namen[1]);
                        for q in &z.quellen {
                            hinweis += &format!("\n{q}");
                        }
                        let titel = format!("{} · {} → {}", z.id, z.enden[0], z.enden[1]);
                        if ui
                            .selectable_label(an, titel)
                            .on_hover_text(hinweis)
                            .clicked()
                        {
                            taten.push(Tat::Waehlen(Wahl::Strecke(z.id)));
                        }
                        ui.label(z.form.as_deref().unwrap_or("–"));
                        zelle(ui, z.frei, alt.map(|a| a.frei), 4);
                        zelle(ui, Some(z.laenge), None, 2);
                        zelle(ui, z.menge, alt.map(|a| a.menge), 1);
                        zelle(ui, z.v, alt.map(|a| a.v), 2);
                        zelle(ui, z.reibung, alt.map(|a| a.reibung), 2);
                        zelle(ui, z.einzel, alt.map(|a| a.einzel), 2);
                        zelle(ui, z.gesamt, alt.map(|a| a.gesamt), 2);
                        status(ui, z.offen.as_deref());
                        ui.end_row();
                    }
                });
        });
}

fn auslaesse(
    ui: &mut Ui,
    w: &Auswertung,
    bisher: Option<&Auswertung>,
    wahl: Option<Wahl>,
    taten: &mut Vec<Tat>,
) {
    if w.auslaesse.is_empty() {
        ui.label(txt("Dieser Strang hat noch keinen Auslass."));
        return;
    }
    ScrollArea::horizontal()
        .id_salt("kanal-auslass-rolle")
        .show(ui, |ui| {
            Grid::new("kanal-auslaesse")
                .striped(true)
                .num_columns(5)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Auslass",
                        "Raum",
                        "Luft m³/h",
                        "Verlust ab Gerät Pa",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for z in &w.auslaesse {
                        let alt = bisher.and_then(|b| b.auslass(z.id));
                        let an = wahl == Some(Wahl::Auslass(z.id));
                        let quelle = z.quelle.as_deref().unwrap_or("Luftmenge aus dem Raum");
                        if ui
                            .selectable_label(an, format!("{} · {}", z.id, z.name))
                            .on_hover_text(quelle)
                            .clicked()
                        {
                            taten.push(Tat::Waehlen(Wahl::Auslass(z.id)));
                        }
                        ui.label(z.raum.as_deref().unwrap_or("kein Raum"));
                        zelle(ui, z.menge, alt.map(|a| a.menge), 1);
                        zelle(ui, z.verlust, alt.map(|a| a.verlust), 2);
                        status(ui, z.offen.as_deref());
                        ui.end_row();
                    }
                });
        });
}

pub(super) fn befunde(ui: &mut Ui, liste: &[Befund], ohne: &str, taten: &mut Vec<Tat>) {
    ui.add_space(8.);
    ui.label(bold("Befunde", 13.5));
    if liste.is_empty() {
        ui.label(txt(ohne).color(GUT));
    }
    for b in liste {
        let (art, farbe) = if b.offen {
            ("Offen", WARNUNG)
        } else {
            ("Hinweis", SUB)
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(art, 12.).color(farbe));
            ui.label(txt(&b.text));
            let (wort, ziel) = match b.ort {
                Ort::Strang => return,
                Ort::Strecke(id) => ("Strecke zeigen", Wahl::Strecke(id)),
                Ort::Punkt(id) => ("Auslass zeigen", Wahl::Auslass(id)),
            };
            if ui.link(RichText::new(wort).size(12.)).clicked() {
                // Angaben zur Strecke stehen nur in dieser Ansicht.
                if matches!(ziel, Wahl::Strecke(_)) {
                    taten.push(Tat::Reiter(Reiter::Kanaele));
                }
                taten.push(Tat::Waehlen(ziel));
            }
        });
    }
}

/// Für die Fensterprobe.
impl Kanalfenster {
    pub(in crate::lueftung) fn ansicht_zeigen(&mut self, n: usize) {
        self.reiter = [
            Reiter::Kanaele,
            Reiter::Verlust,
            Reiter::Geraet,
            Reiter::Abgleich,
            Reiter::Schall,
        ][n];
    }
    #[cfg(test)]
    pub(in crate::lueftung) fn ist_offen(&self) -> bool {
        self.offen
    }
}
