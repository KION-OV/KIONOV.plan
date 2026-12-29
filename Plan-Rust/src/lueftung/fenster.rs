//! Fenster „Luftmengen“: Vorschau, Raumtabelle, Geschossbilanz, Befunde und
//! Rechenstand. Änderungen gehen als [`Auftrag`] in einen Entwurf. Erst
//! „Übernehmen“ schreibt ihn als einen zurücknehmbaren Schritt in den Plan.
use super::auftrag::{anwenden, Auftrag};
use super::bilanz::{Befundart, Bilanz, Ort, Zeile};
use super::eingabe::{raum_editor, Felder};
use super::grundlage::Modell;
use super::protokoll::rechenstand;
use super::*;
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, RED, SOFT, SUB, TEAL, WARNUNG, WHITE};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::platte::decke::werkzeug::innen;
use crate::rechnung::Rechenstand;
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was Fenster und Grundriss zeigen. Mit Entwurf ist das die Vorschau.
pub(super) struct Bild {
    pub modell: Modell,
    pub luft: Lueftung,
    pub bilanz: Bilanz,
    /// Übernommener Stand zum Vergleich. Nur mit Entwurf vorhanden.
    pub bisher: Option<Bilanz>,
    pub stand: Rechenstand,
    pub texte: Vec<String>,
}
/// Wovon das Bild abhängt.
struct Schluessel {
    revision: [u64; 2],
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
    pub(super) stand: Rechenstand,
    schluessel: Option<Schluessel>,
    pub(super) bild: Option<Arc<Bild>>,
    pub(super) fehler: Option<String>,
    /// Fenster „Kanäle und Formteile“ (LUE-04) mit eigenem Entwurf.
    pub(super) kanaele: super::kanaele::Kanalfenster,
}

pub(super) enum Tat {
    Vormerken(Auftrag),
    Uebernehmen,
    Verwerfen,
    Waehlen(String),
    Kanaele,
}

impl Fenster {
    /// Noch nicht übernommene Änderungen?
    pub(crate) fn pending(&self) -> bool {
        !self.entwurf.is_empty() || self.kanaele.pending()
    }

    /// Bild nur bei geändertem Plan, Eingaben oder Entwurf neu rechnen.
    pub(super) fn aktualisiere(&mut self, doc: &Doc, book: &Book, revision: [u64; 2]) {
        let gleich = self.schluessel.as_ref().is_some_and(|s| {
            s.revision == revision && s.luft == book.lueftung && s.entwurf == self.entwurf
        });
        if gleich {
            return;
        }
        self.schluessel = Some(Schluessel {
            revision,
            luft: book.lueftung.clone(),
            entwurf: self.entwurf.clone(),
        });
        self.felder.neu_laden();
        match self.rechne(Modell::lesen(doc, book), &book.lueftung) {
            Ok(b) => self.bild = Some(Arc::new(b)),
            Err(e) => {
                self.bild = None;
                self.fehler = Some(e);
            }
        }
    }
    fn rechne(&mut self, modell: Modell, alt: &Lueftung) -> R<Bild> {
        self.fehler = None;
        let bisher = Bilanz::neu(&modell, alt, &mut self.stand)?;
        if !self.entwurf.is_empty() {
            match anwenden(&self.entwurf, &modell, alt) {
                Ok((luft, texte)) => {
                    // Die Vorschau rechnet auf einer Kopie. Der übernommene
                    // Rechenstand bleibt unberührt.
                    let mut stand = self.stand.clone();
                    let bilanz = Bilanz::neu(&modell, &luft, &mut stand)?;
                    return Ok(Bild {
                        modell,
                        luft,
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
            luft: alt.clone(),
            bilanz: bisher,
            bisher: None,
            stand: self.stand.clone(),
            texte: vec![],
        })
    }
}

impl Plan {
    fn luft_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Öffnet das Fenster, mit Punkt gleich beim Raum an dieser Stelle.
    pub(crate) fn luft_oeffnen(&mut self, punkt: Option<Pt>) {
        self.luft.offen = true;
        let stand = self.luft_revision();
        self.luft.aktualisiere(&self.doc, &self.book, stand);
        let ix = self.book.index();
        if let (Some(p), Some(bild)) = (punkt, &self.luft.bild) {
            let raum = bild
                .modell
                .raeume
                .iter()
                .filter(|r| r.ix == ix && innen(&r.kontur, p))
                .min_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
                .map(|r| r.key.clone());
            if raum.is_none() {
                self.note("An dieser Stelle liegt kein geschlossener Raum.", false);
            }
            self.luft.raum = raum;
        }
    }

    /// Eintrag im Rechtsklickmenü eines Raums.
    pub(crate) fn kontext_luft(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Luftmengen …", "") {
            self.luft_oeffnen(Some(punkt));
        }
    }

    /// Geprüfte Aufträge in den Entwurf legen. Der Plan bleibt unverändert.
    pub(super) fn luft_vormerken(&mut self, neu: Vec<Auftrag>) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let mut liste = self.luft.entwurf.clone();
        liste.extend(neu);
        let m = Modell::lesen(&self.doc, &self.book);
        anwenden(&liste, &m, &self.book.lueftung)?;
        self.luft.entwurf = liste;
        self.luft.offen = true;
        Ok(())
    }
    /// Entwurf als einen Schritt übernehmen. Scheitert das, bleibt er stehen.
    pub(super) fn luft_uebernehmen(&mut self) -> R<()> {
        let liste = self.luft.entwurf.clone();
        self.luft_ausfuehren(&liste)?;
        self.luft.entwurf.clear();
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn luft_fenster(&mut self, c: &Context) {
        self.kanal_fenster(c);
        if !self.luft.offen {
            return;
        }
        let revision = self.luft_revision();
        self.luft.aktualisiere(&self.doc, &self.book, revision);
        let ix = self.book.index();
        let ebene = self.book.level_name(ix);
        let mut taten = Vec::new();
        let mut offen = true;
        let f = &mut self.luft;
        let feld = crate::bereich::feld(c);
        let hoehe = (feld.height() - 76.).clamp(160., 620.);
        Window::new("Luftmengen")
            .id(Id::new("luftmengen"))
            .open(&mut offen)
            .default_width((feld.width() - 56.).clamp(300., 760.))
            .constrain_to(feld)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    inhalt(ui, f, ix, &ebene, &mut taten);
                });
            });
        self.luft.offen = offen;
        for t in taten {
            let ergebnis = match t {
                Tat::Vormerken(a) => self.luft_vormerken(vec![a]),
                Tat::Uebernehmen => self.luft_uebernehmen(),
                Tat::Verwerfen => {
                    self.luft.entwurf.clear();
                    Ok(())
                }
                Tat::Waehlen(key) => {
                    self.luft.raum = Some(key);
                    Ok(())
                }
                Tat::Kanaele => {
                    self.kanal_oeffnen();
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
    if !f.entwurf.is_empty() {
        let texte = f.bild.as_ref().map(|b| b.texte.clone()).unwrap_or_default();
        vorschau(ui, &texte, f.bild.is_some() && f.fehler.is_none(), taten);
    }
    let Some(b) = f.bild.clone() else {
        return;
    };
    ui.label(txt(
        "Alle Mengen in m³/h. Zu- und Abluft sind belegte Eingaben, auch eine Null. Überströmung folgt aus den Raumbilanzen oder ist ebenfalls belegt.",
    ));
    ui.add_space(6.);
    ui.label(bold(format!("Räume · {ebene}"), 13.5));
    let zeilen: Vec<&Zeile> = b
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
        tabelle(ui, "luft-raeume", &zeilen, &b, f.raum.as_deref(), taten);
    }
    // Räume ohne erkennbares Geschoss, etwa nach dem Löschen einer Ebene.
    let lose: Vec<&Zeile> = b.bilanz.raeume.iter().filter(|z| z.ix.is_none()).collect();
    if !lose.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Eingaben ohne Raum im Modell", 13.5));
        tabelle(ui, "luft-lose", &lose, &b, f.raum.as_deref(), taten);
    }
    if !b.bilanz.geschosse.is_empty() {
        ui.add_space(8.);
        ui.label(bold("Geschosse", 13.5));
        let zeilen: Vec<&Zeile> = b.bilanz.geschosse.iter().collect();
        tabelle(ui, "luft-geschosse", &zeilen, &b, None, taten);
    }
    befunde(ui, &b, taten);
    if let Some(key) = f.raum.clone() {
        if b.bilanz.raum(&key).is_some() {
            ui.add_space(8.);
            ui.separator();
            raum_editor(ui, &mut f.felder, &b, &key, taten);
            rechenstand(ui, &b, &key);
        } else {
            f.raum = None;
        }
    } else {
        ui.add_space(6.);
        ui.label(txt(
            "Einen Raum in der Tabelle wählen, um Luftmengen und Überströmwege einzugeben.",
        ));
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!b.luft.leer(), Button::new("Tabelle kopieren"))
            .on_hover_text(
                "Räume, Geschosse, Überströmwege und Befunde für eine Tabellenkalkulation",
            )
            .clicked()
        {
            let entwurf = if b.bisher.is_some() {
                "Vorschau, noch nicht übernommen\n"
            } else {
                ""
            };
            ui.ctx().copy_text(format!("{entwurf}{}", b.bilanz.text()));
        }
        if ui
            .button("Kanäle und Formteile …")
            .on_hover_text("Querschnitte, Einzelwiderstände und Druckverlust der Luftstränge")
            .clicked()
        {
            taten.push(Tat::Kanaele);
        }
        ui.label(txt(format!("Eingaberevision {}", b.luft.eingabe)));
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

fn tabelle(
    ui: &mut Ui,
    id: &str,
    zeilen: &[&Zeile],
    b: &Bild,
    gewaehlt: Option<&str>,
    taten: &mut Vec<Tat>,
) {
    Grid::new(id)
        .striped(true)
        .num_columns(7)
        .spacing([14., 5.])
        .show(ui, |ui| {
            for t in [
                "Bereich",
                "Zuluft",
                "Abluft",
                "Über ein",
                "Über aus",
                "Saldo",
                "Status",
            ] {
                ui.label(txt(t).strong());
            }
            ui.end_row();
            for z in zeilen {
                let alt = b.bisher.as_ref().and_then(|alt| match z.key.as_str() {
                    "" => z.ix.and_then(|ix| alt.geschoss(ix)),
                    key => alt.raum(key),
                });
                if z.key.is_empty() {
                    ui.label(&z.name);
                } else {
                    let r = ui.selectable_label(gewaehlt == Some(z.key.as_str()), &z.name);
                    let r = if z.quellen.is_empty() {
                        r
                    } else {
                        r.on_hover_text(z.quellen.join("\n"))
                    };
                    if r.clicked() {
                        taten.push(Tat::Waehlen(z.key.clone()));
                    }
                }
                let (m, v) = (z.mengen, alt.map(|a| a.mengen));
                zelle(ui, m.zu, v.map(|v| v.zu), zahl);
                zelle(ui, m.ab, v.map(|v| v.ab), zahl);
                zelle(ui, m.ein, v.map(|v| v.ein), zahl);
                zelle(ui, m.aus, v.map(|v| v.aus), zahl);
                zelle(ui, m.saldo, v.map(|v| v.saldo), saldo);
                let farbe = match m.saldo {
                    Some(s) if s.abs() > GENAU => RED,
                    Some(_) => GUT,
                    None if z.offen.is_some() => WARNUNG,
                    None => SUB,
                };
                let text = z.status();
                // Lange Begründungen stehen vollständig bei den Befunden.
                let kurz: String = if text.chars().count() > 34 {
                    text.chars().take(33).chain(['…']).collect()
                } else {
                    text.clone()
                };
                ui.label(txt(kurz).color(farbe)).on_hover_text(text);
                ui.end_row();
            }
        });
}
/// Ein offener Wert ist ein Strich. Änderungen des Entwurfs sind hervorgehoben.
fn zelle(ui: &mut Ui, v: Option<f64>, bisher: Option<Option<f64>>, form: fn(f64) -> String) {
    let text = |v: Option<f64>| v.map_or_else(|| "–".to_string(), form);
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

fn befunde(ui: &mut Ui, b: &Bild, taten: &mut Vec<Tat>) {
    if b.luft.leer() {
        return;
    }
    ui.add_space(8.);
    ui.label(bold("Befunde", 13.5));
    if b.bilanz.befunde.is_empty() {
        ui.label(txt("Alle erfassten Räume und Geschosse sind ausgeglichen.").color(GUT));
    }
    for x in &b.bilanz.befunde {
        let (art, farbe) = match x.art {
            Befundart::Offen => ("Offen", WARNUNG),
            Befundart::Unwucht => ("Unwucht", RED),
            Befundart::Hinweis => ("Hinweis", SUB),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(art, 12.).color(farbe));
            ui.label(txt(&x.text));
            let ziel = match &x.ort {
                Ort::Raum(k) => Some(k),
                Ort::Verbund(v) => v.first(),
                Ort::Weg(id) => b.luft.wege.get(id).map(|w| &w.von),
                Ort::Geschoss(_) => None,
            };
            if let Some(k) = ziel {
                if ui.link(RichText::new("Raum zeigen").size(12.)).clicked() {
                    taten.push(Tat::Waehlen(k.clone()));
                }
            }
        });
    }
}

/// Für die Fensterprobe.
impl Fenster {
    /// 1 Druckverlust, 2 Gerät, 3 Abgleich, 4 Schall.
    pub(crate) fn kanalansicht_zeigen(&mut self, n: usize) {
        self.kanaele.ansicht_zeigen(n);
    }
    #[cfg(test)]
    pub(crate) fn kanaele_offen(&self) -> bool {
        self.kanaele.ist_offen()
    }
}
