//! Bereich „BCF-Aufgaben“. Links die Themen des Pakets, rechts das gewählte
//! Thema mit Status, Bauteilen, Blickpunkten und Kommentaren. Änderungen
//! stehen als Liste bereit, bis das Paket gespeichert wird, und lassen sich
//! einzeln zurücknehmen. Projekt und Modell bleiben unverändert.
mod fachauftrag; // KI-10
#[cfg(test)]
mod tests;
mod zeichnen;
use super::{
    bezug::{kennung, zuordnen, Ort},
    blick::Kamera,
    paket::{Aenderung, Paket, Urheber, Version},
};
use crate::{app::*, bereich, detail::Book, kern::Doc, referenzen::bcf_utc};
use eframe::egui::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

pub(crate) use fachauftrag::FACHAUFTRAG;

const MAX_DATEI: u64 = 32 * 1024 * 1024;
const MAX_SCHRITTE: usize = 50;

#[derive(Default)]
pub(crate) struct Fenster {
    pub open: bool,
    paket: Option<Paket>,
    datei: String,
    /// Stand vor jeder Änderung und deren Beschreibung.
    schritte: Vec<(Paket, String)>,
    thema: String,
    suche: String,
    kommentar: String,
    neu: Option<Entwurf>,
    /// Bauteile des gewählten Themas im offenen Projekt.
    orte: Option<BTreeMap<String, Ort>>,
    bild: Option<(String, Option<TextureHandle>)>,
    fehler: String,
    meldung: String,
    verwerfen: bool,
}
#[derive(Default)]
struct Entwurf {
    version: Version,
    titel: String,
    beschreibung: String,
}
/// Was der Bereich vom Projekt braucht.
struct Umfeld {
    wer: String,
    projekt: String,
    modell: String,
    auswahl: Option<(String, String)>,
    kamera: Option<Kamera>,
}
/// Wirkung auf die 3D-Ansicht. Läuft erst nach dem Zeichnen des Bereichs.
struct Zeigen {
    kamera: Option<Kamera>,
    ort: Option<Ort>,
}

fn lokal(pfad: &Path) -> Result<(), String> {
    let s = pfad.to_string_lossy();
    if s.starts_with("\\\\") || s.starts_with("//") {
        return Err("Eine Datei auf diesem Rechner wählen.".into());
    }
    Ok(())
}
fn png(roh: &[u8]) -> Option<ColorImage> {
    let seite = |i: usize| Some(u32::from_be_bytes(roh.get(i..i + 4)?.try_into().ok()?));
    if !roh.starts_with(b"\x89PNG\r\n\x1a\n") || seite(16)? > 2048 || seite(20)? > 2048 {
        return None;
    }
    let bild = eframe::icon_data::from_png_bytes(roh).ok()?;
    Some(ColorImage::from_rgba_unmultiplied(
        [bild.width as usize, bild.height as usize],
        &bild.rgba,
    ))
}

impl Fenster {
    /// Ungespeicherte Änderungen am Paket oder angefangene Texte.
    pub(crate) fn pending(&self) -> bool {
        !self.schritte.is_empty()
            || !self.kommentar.trim().is_empty()
            || self
                .neu
                .as_ref()
                .is_some_and(|n| !n.titel.trim().is_empty() || !n.beschreibung.trim().is_empty())
    }
    fn waehlen(&mut self, guid: String) {
        self.thema = guid;
        self.orte = None;
        self.bild = None;
    }
    fn erstes(&mut self) {
        let guid = self
            .paket
            .as_ref()
            .and_then(|p| p.themen().first())
            .map_or_else(String::new, |t| t.guid().to_string());
        self.waehlen(guid);
    }
    pub(super) fn laden(&mut self, name: String, roh: &[u8]) -> Result<(), String> {
        let paket = Paket::lesen(roh)?;
        *self = Self {
            open: self.open,
            meldung: format!(
                "BCF {} mit {} Themen gelesen.",
                paket.version.text(),
                paket.themen().len()
            ),
            paket: Some(paket),
            datei: name,
            ..Default::default()
        };
        self.erstes();
        Ok(())
    }
    fn oeffnen(&mut self, pfad: &Path) -> Result<(), String> {
        lokal(pfad)?;
        let mut roh = Vec::new();
        std::fs::File::open(pfad)
            .and_then(|f| f.take(MAX_DATEI + 1).read_to_end(&mut roh))
            .map_err(|e| format!("Die Datei lässt sich nicht lesen. {e}"))?;
        let name = pfad
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.laden(name, &roh)
    }
    fn speichern(&mut self, pfad: &Path) -> Result<(), String> {
        lokal(pfad)?;
        let paket = self.paket.as_ref().ok_or("Kein Paket geöffnet.")?;
        let roh = paket.schreiben()?;
        crate::dateien::publish(pfad, &roh, |b| paket.gegenprobe(b))?;
        self.schritte.clear();
        self.datei = pfad
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.meldung = "Gespeichert und zur Kontrolle neu gelesen.".into();
        Ok(())
    }
    pub(super) fn aendern(&mut self, a: &Aenderung, wer: &str) -> bool {
        let Some(paket) = self.paket.as_mut() else {
            return false;
        };
        let vorher = paket.clone();
        let wer = Urheber {
            name: wer.into(),
            zeit: bcf_utc(),
        };
        self.meldung.clear();
        match paket.anwenden(a, &wer) {
            Ok(zeile) => {
                self.schritte.push((vorher, zeile));
                if self.schritte.len() > MAX_SCHRITTE {
                    self.schritte.remove(0);
                }
                self.fehler.clear();
                true
            }
            Err(e) => {
                self.fehler = e;
                false
            }
        }
    }
    pub(super) fn zuruecknehmen(&mut self) {
        let Some((vorher, zeile)) = self.schritte.pop() else {
            return;
        };
        let fort = !vorher.themen().iter().any(|t| t.guid() == self.thema);
        self.paket = (!vorher.themen().is_empty()).then_some(vorher);
        if fort {
            self.erstes();
        }
        self.meldung = format!("Zurückgenommen. {zeile}");
    }
    fn orte_bestimmen(&mut self, d: &Doc, b: &Book) {
        if self.orte.is_some() {
            return;
        }
        let gesucht: BTreeSet<String> = self
            .paket
            .iter()
            .flat_map(|p| p.themen())
            .filter(|t| t.guid() == self.thema)
            .flat_map(|t| t.blicke())
            .flat_map(|v| v.objekte.iter().cloned())
            .collect();
        self.orte = Some(zuordnen(d, b, &gesucht));
    }
}

impl Plan {
    pub(crate) fn open_bcf(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.group.previewing() {
            self.note("Zuerst die laufende Bearbeitung abschließen.", true);
            return;
        }
        self.bcf.open = true;
        // Das Modell kann sich seit dem letzten Besuch geändert haben.
        self.bcf.orte = None;
    }
    fn bcf_umfeld(&self) -> Umfeld {
        let autor = self.book.meta.author.trim();
        Umfeld {
            wer: if autor.is_empty() {
                "KIONOV.plan".into()
            } else {
                autor.into()
            },
            projekt: kennung(&self.book, "PROJECT", "project"),
            modell: format!("{}.ifc", self.book.meta.stem()),
            auswahl: self.bcf_auswahl(),
            kamera: self.bcf_kamera(),
        }
    }
    pub(crate) fn bcf_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.bcf);
        e.orte_bestimmen(&self.doc, &self.book);
        let umfeld = self.bcf_umfeld();
        let id = Id::new("bcf_aufgaben");
        let g = bereich::innen(c, id, vec2(640., 360.));
        let mut zeigen = None;
        let antwort = bereich::show(c, id, |ui| e.inhalt(ui, g, &umfeld, &mut zeigen));
        // Das Paket bleibt beim Verlassen geöffnet, nichts geht verloren.
        if antwort.should_close() {
            e.open = false;
        }
        if let Some(z) = zeigen {
            match self.bcf_zeigen(&z) {
                Ok(text) => {
                    e.open = false;
                    self.note(text, false);
                }
                Err(why) => e.fehler = why,
            }
        }
        self.bcf = e;
    }
    fn bcf_zeigen(&mut self, z: &Zeigen) -> Result<String, String> {
        if let Some(o) = &z.ort {
            self.bcf_waehlen(o)?;
        } else {
            self.tool(Tool::Select);
        }
        let Some(k) = &z.kamera else {
            self.fit = true;
            return Ok("Bauteil im Plan ausgewählt.".into());
        };
        let fokus = z.ort.as_ref().and_then(|o| o.mitte);
        let hinweise = self.bcf_blick(k, fokus);
        Ok(if hinweise.is_empty() {
            "Blickpunkt in 3D eingestellt.".into()
        } else {
            format!("Blickpunkt genähert. {}", hinweise.join(" "))
        })
    }
}
