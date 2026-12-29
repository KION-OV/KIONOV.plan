//! Fenster „Heizlast je Raum“: Vorschau, Projektwerte, Raumtabelle und die
//! Wärmeströme des gewählten Raums. Änderungen gehen als [`Auftrag`] in einen
//! Entwurf. Erst „Übernehmen“ schreibt ihn als einen zurücknehmbaren Schritt.
use super::auftrag::{anwenden, Auftrag};
use super::bilanz::{Bilanz, Raumzeile};
use super::eingabe::{deckungsfarbe, kreis_editor, projekt_editor, quelle_editor, raum_editor, Felder};
use super::protokoll::rechenstand;
use super::*;
use crate::analyse::raumhuelle::Raumhuelle;
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, RED, SOFT, SUB, TEAL, WARNUNG, WHITE};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::lueftung::Lueftung;
use crate::platte::decke::werkzeug::innen;
use crate::rechnung::Rechenstand;
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was Fenster und Grundriss zeigen. Mit Entwurf ist das die Vorschau.
pub(super) struct Bild {
    pub modell: Raumhuelle,
    pub heizung: Heizung,
    pub bilanz: Bilanz,
    /// Übernommener Stand zum Vergleich. Nur mit Entwurf vorhanden.
    pub bisher: Option<Bilanz>,
    pub stand: Rechenstand,
    pub texte: Vec<String>,
}
/// Wovon das Bild abhängt.
struct Schluessel {
    revision: [u64; 2],
    heizung: Heizung,
    luft: Lueftung,
    entwurf: Vec<Auftrag>,
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub offen: bool,
    pub(super) raum: Option<String>,
    pub(super) entwurf: Vec<Auftrag>,
    pub(super) felder: Felder,
    /// Übernommener Rechenstand. Er lebt nur im Fenster und entsteht aus den
    /// gespeicherten Eingaben jederzeit neu.
    stand: Rechenstand,
    schluessel: Option<Schluessel>,
    pub(super) bild: Option<Arc<Bild>>,
    pub(super) fehler: Option<String>,
}

pub(super) enum Tat {
    Vormerken(Auftrag),
    Uebernehmen,
    Verwerfen,
    Waehlen(String),
}

impl Fenster {
    /// Noch nicht übernommene Änderungen?
    pub(crate) fn pending(&self) -> bool {
        !self.entwurf.is_empty()
    }

    /// Bild nur bei geändertem Plan, Eingaben oder Entwurf neu rechnen.
    pub(super) fn aktualisiere(&mut self, doc: &Doc, book: &Book, revision: [u64; 2]) {
        let gleich = self.schluessel.as_ref().is_some_and(|s| {
            s.revision == revision
                && s.heizung == book.heizung
                && s.luft == book.lueftung
                && s.entwurf == self.entwurf
        });
        if gleich {
            return;
        }
        self.schluessel = Some(Schluessel {
            revision,
            heizung: book.heizung.clone(),
            luft: book.lueftung.clone(),
            entwurf: self.entwurf.clone(),
        });
        self.felder.neu_laden();
        // HEI-03: Verlegte Kreise zählen als Heizflächen ihres Raums.
        let kreise = crate::fussbodenheizung::Einsatz::neu(doc, book);
        match self.rechne(Raumhuelle::lesen(doc, book), &book.lueftung, &book.heizung, &kreise) {
            Ok(b) => self.bild = Some(Arc::new(b)),
            Err(e) => {
                self.bild = None;
                self.fehler = Some(e);
            }
        }
    }
    fn rechne(&mut self, modell: Raumhuelle, luft: &Lueftung, alt: &Heizung, kreise: &crate::fussbodenheizung::Einsatz) -> R<Bild> {
        self.fehler = None;
        let bisher = Bilanz::neu(&modell, luft, &kreise.einsetzen(alt, &modell), &mut self.stand)?;
        if !self.entwurf.is_empty() {
            match anwenden(&self.entwurf, &modell, alt) {
                Ok((heizung, texte)) => {
                    // Die Vorschau rechnet auf einer Kopie. Der übernommene
                    // Rechenstand bleibt unberührt.
                    let mut stand = self.stand.clone();
                    let bilanz = Bilanz::neu(&modell, luft, &kreise.einsetzen(&heizung, &modell), &mut stand)?;
                    return Ok(Bild {
                        modell,
                        heizung,
                        bilanz,
                        bisher: Some(bisher),
                        stand,
                        texte,
                    });
                }
                Err(e) => {
                    self.fehler = Some(format!("Der Entwurf passt nicht mehr zum Plan. {e}"));
                }
            }
        }
        Ok(Bild {
            modell,
            heizung: alt.clone(),
            bilanz: bisher,
            bisher: None,
            stand: self.stand.clone(),
            texte: vec![],
        })
    }
}

impl Plan {
    fn heizlast_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Öffnet das Fenster, mit Punkt gleich beim Raum an dieser Stelle.
    pub(crate) fn heizlast_oeffnen(&mut self, punkt: Option<Pt>) {
        self.heizlast.offen = true;
        let stand = self.heizlast_revision();
        self.heizlast.aktualisiere(&self.doc, &self.book, stand);
        let ix = self.book.index();
        if let (Some(p), Some(bild)) = (punkt, &self.heizlast.bild) {
            let raum = bild
                .modell
                .zonen
                .iter()
                .filter(|z| z.ix == ix && innen(&z.kontur, p))
                .min_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
                .map(|z| z.key.clone());
            if raum.is_none() {
                self.note("An dieser Stelle liegt kein geschlossener Raum.", false);
            }
            self.heizlast.raum = raum;
        }
    }

    /// Eintrag im Rechtsklickmenü eines Raums.
    pub(crate) fn kontext_heizlast(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Heizlast …", "") {
            self.heizlast_oeffnen(Some(punkt));
        }
    }

    /// Geprüfte Aufträge in den Entwurf legen. Der Plan bleibt unverändert.
    pub(super) fn heizlast_vormerken(&mut self, neu: Vec<Auftrag>) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let mut liste = self.heizlast.entwurf.clone();
        liste.extend(neu);
        let m = Raumhuelle::lesen(&self.doc, &self.book);
        anwenden(&liste, &m, &self.book.heizung)?;
        self.heizlast.entwurf = liste;
        self.heizlast.offen = true;
        Ok(())
    }
    /// Entwurf als einen Schritt übernehmen. Scheitert das, bleibt er stehen.
    pub(super) fn heizlast_uebernehmen(&mut self) -> R<()> {
        let liste = self.heizlast.entwurf.clone();
        self.heizlast_ausfuehren(&liste)?;
        self.heizlast.entwurf.clear();
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn heizlast_fenster(&mut self, c: &Context) {
        if !self.heizlast.offen {
            return;
        }
        let revision = self.heizlast_revision();
        self.heizlast.aktualisiere(&self.doc, &self.book, revision);
        let ix = self.book.index();
        let ebene = self.book.level_name(ix);
        let mut taten = Vec::new();
        let mut offen = true;
        // Auch bei 720 Pixeln Breite bleibt das Fenster ganz im Bild. Breite
        // Tabellen scrollen dann in sich.
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 860.);
        let hoehe = (feld.height() - 76.).clamp(160., 640.);
        let f = &mut self.heizlast;
        Window::new("Heizlast je Raum")
            .id(Id::new("heizlast"))
            .open(&mut offen)
            .default_width(breite.min(780.))
            .max_width(breite)
            .constrain_to(feld)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    inhalt(ui, f, ix, &ebene, &mut taten);
                });
            });
        self.heizlast.offen = offen;
        for t in taten {
            let ergebnis = match t {
                Tat::Vormerken(a) => self.heizlast_vormerken(vec![a]),
                Tat::Uebernehmen => self.heizlast_uebernehmen(),
                Tat::Verwerfen => {
                    self.heizlast.entwurf.clear();
                    Ok(())
                }
                Tat::Waehlen(key) => {
                    self.heizlast.raum = Some(key);
                    Ok(())
                }
            };
            if let Err(e) = ergebnis {
                self.note(e, true);
            }
        }
    }
}

fn inhalt(ui: &mut Ui, f: &mut Fenster, ix: usize, ebene: &str, taten: &mut Vec<Tat>) {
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
    ui.label(txt(
        "Wärmeströme in W, aus dem Raum hinaus positiv. Ohne belegte Eingaben bleibt ein Raum ungeklärt.",
    ));
    ui.add_space(6.);
    ui.label(bold(format!("Räume · {ebene}"), 13.5));
    let zeilen: Vec<&Raumzeile> = b
        .bilanz
        .raeume
        .iter()
        .filter(|z| z.ix == Some(ix))
        .collect();
    if zeilen.is_empty() {
        ui.label(txt(
            "Auf dieser Ebene gibt es keinen geschlossenen Raum. Zuerst die Wände schließen.",
        ));
    } else {
        tabelle(ui, "heizlast-raeume", &zeilen, &b, f.raum.as_deref(), taten);
    }
    let lose: Vec<&Raumzeile> = b.bilanz.raeume.iter().filter(|z| !z.da).collect();
    if !lose.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Eingaben ohne Raum im Modell", 13.5));
        tabelle(ui, "heizlast-lose", &lose, &b, f.raum.as_deref(), taten);
    }
    verwaist(ui, &b, taten);
    ui.add_space(8.);
    ui.separator();
    f.felder.laden(f.raum.as_deref(), &b.heizung);
    quelle_editor(ui, &mut f.felder);
    projekt_editor(ui, &mut f.felder, &b, taten);
    kreis_editor(ui, &mut f.felder, &b, taten);
    match f.raum.clone() {
        Some(key) if b.bilanz.raum(&key).is_some() => {
            ui.add_space(6.);
            ui.separator();
            raum_editor(ui, &mut f.felder, &b, &key, taten);
            rechenstand(ui, &b, &key);
        }
        Some(_) => f.raum = None,
        None => {
            ui.add_space(6.);
            ui.label(txt(
                "Einen Raum in der Tabelle wählen. Dann erscheinen seine Wärmeströme und Eingaben.",
            ));
        }
    }
    if let Some(e) = &f.felder.fehler {
        ui.label(txt(e).color(RED));
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!b.heizung.leer(), Button::new("Tabelle kopieren"))
            .on_hover_text("Räume, Bauteile, Luft und Quellen für eine Tabellenkalkulation")
            .clicked()
        {
            let entwurf = if b.bisher.is_some() {
                "Vorschau, noch nicht übernommen\n"
            } else {
                ""
            };
            ui.ctx().copy_text(format!("{entwurf}{}", b.bilanz.text()));
        }
        ui.label(txt(format!("Eingaberevision {}", b.heizung.eingabe)));
    });
    ui.label(txt(HINWEIS));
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

fn verwaist(ui: &mut Ui, b: &Bild, taten: &mut Vec<Tat>) {
    if b.bilanz.verwaist.is_empty() {
        return;
    }
    ui.add_space(6.);
    ui.label(bold("Eingaben ohne Bauteil im Modell", 13.5));
    for (key, name) in &b.bilanz.verwaist {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(name).color(WARNUNG));
            if ui.button("Eingabe entfernen").clicked() {
                let bauteil = key.clone();
                taten.push(Tat::Vormerken(Auftrag::BauteilLeeren { bauteil }));
            }
        });
    }
}

/// Lange Begründungen stehen vollständig beim gewählten Raum.
fn gekuerzt(t: &str, max: usize) -> String {
    if t.chars().count() > max {
        t.chars().take(max - 1).chain(['…']).collect()
    } else {
        t.into()
    }
}

fn tabelle(
    ui: &mut Ui,
    id: &str,
    zeilen: &[&Raumzeile],
    b: &Bild,
    gewaehlt: Option<&str>,
    taten: &mut Vec<Tat>,
) {
    ScrollArea::horizontal()
        .id_salt((id, "scroll"))
        .show(ui, |ui| {
            Grid::new(id)
                .striped(true)
                .num_columns(7)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Raum",
                        "°C",
                        "Hülle W",
                        "Luft W",
                        "Summe W",
                        "Heizfläche W",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for z in zeilen {
                        let alt = b.bisher.as_ref().and_then(|alt| alt.raum(&z.key));
                        if ui
                            .selectable_label(gewaehlt == Some(z.key.as_str()), &z.name)
                            .clicked()
                        {
                            taten.push(Tat::Waehlen(z.key.clone()));
                        }
                        zelle(ui, z.temperatur, alt.map(|a| a.temperatur));
                        zelle(ui, z.huelle, alt.map(|a| a.huelle));
                        zelle(ui, z.luft, alt.map(|a| a.luft));
                        zelle(ui, z.summe, alt.map(|a| a.summe));
                        let leistung = |z: &Raumzeile| z.deckung.as_ref().and_then(|d| d.leistung);
                        zelle(ui, leistung(z), alt.map(leistung));
                        let farbe = match z.summe {
                            Some(_) => z.deckung.as_ref().map_or(GUT, deckungsfarbe),
                            None if z.erfasst && !z.unbeheizt => WARNUNG,
                            None => SUB,
                        };
                        let text = z.status();
                        ui.label(txt(gekuerzt(&text, 48)).color(farbe))
                            .on_hover_text(text);
                        ui.end_row();
                    }
                });
        });
}
/// Ein offener Wert ist ein Strich. Änderungen des Entwurfs sind hervorgehoben.
fn zelle(ui: &mut Ui, v: Option<f64>, bisher: Option<Option<f64>>) {
    let text = |v: Option<f64>| v.map_or_else(|| "–".to_string(), watt);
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
