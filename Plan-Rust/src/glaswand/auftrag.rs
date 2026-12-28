//! Gemeinsame Fachoperation für Glastrennwände. Fenster und KI-Agent senden
//! denselben Auftrag. Er wird vollständig geprüft und landet als ein Schritt
//! im Verlauf.
use super::{frei, Glaswaende, Glaswand, R};
use crate::detail::Book;
use crate::fassade::Ausrichtung;
use crate::kern::{Doc, Kind};
use crate::tuer::{Angabe, Angabenart};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Macht eine Wand zur Glastrennwand oder ändert ihr Raster. Nicht
    /// genannte Werte bleiben, bei einer neuen Glaswand gelten die Vorgaben.
    /// Die Wand wird so dick wie das Profil tief ist.
    Setzen {
        wand: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raster: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ausrichtung: Option<Ausrichtung>,
        /// Ansichtsbreite der Profile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breite: Option<f64>,
        /// Tiefe der Profile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tiefe: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        glas: Option<f64>,
        /// Achshöhen zusätzlicher Riegel, leer für keine.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        riegel: Option<Vec<f64>>,
    },
    /// Setzt oder entfernt (`null`) eine Angabe mit ihrer Quelle.
    Angabe { wand: u32, art: Angabenart, angabe: Option<Angabe> },
    /// Macht aus der Glastrennwand wieder eine Wand mit der früheren Dicke.
    Entfernen { wand: u32 },
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag für eine Glastrennwand unlesbar: {e}"))
    }
    /// Setzt alle Werte aus `g`.
    pub(crate) fn alles(wand: u32, g: &Glaswand) -> Self {
        Self::Setzen {
            wand,
            raster: Some(g.raster),
            ausrichtung: Some(g.ausrichtung),
            breite: Some(g.profil[0]),
            tiefe: Some(g.profil[1]),
            glas: Some(g.glas),
            riegel: Some(g.riegel.clone()),
        }
    }
    pub(crate) fn wand(&self) -> u32 {
        match self {
            Self::Setzen { wand, .. } | Self::Angabe { wand, .. } | Self::Entfernen { wand } => *wand,
        }
    }

    /// Reine Fachoperation ohne Seiteneffekt. `doc` ist das aktive Geschoss.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Doc, Glaswaende, String)> {
        let id = self.wand();
        let wand = doc
            .items
            .iter()
            .find(|w| w.id == id && w.kind == Kind::Wall)
            .ok_or_else(|| format!("Wand {id} gibt es im aktiven Geschoss nicht."))?;
        let mut neu = book.glaswaende.clone();
        let da = neu.0.remove(&id);
        let fehlt = || format!("Wand {id} ist keine Glastrennwand.");
        let (dicke, text) = match self {
            Self::Setzen { raster, ausrichtung, breite, tiefe, glas, riegel, .. } => {
                frei(book, id)?;
                let bestand = da.is_some();
                let mut g = da.unwrap_or_else(|| Glaswand { vorher: Some(wand.thick), ..Glaswand::default() });
                g.raster = raster.unwrap_or(g.raster);
                g.ausrichtung = ausrichtung.unwrap_or(g.ausrichtung);
                g.profil = [breite.unwrap_or(g.profil[0]), tiefe.unwrap_or(g.profil[1])];
                g.glas = glas.unwrap_or(g.glas);
                if let Some(r) = riegel {
                    g.riegel = r.clone();
                }
                g.pruefe()?;
                let tiefe = g.profil[1];
                neu.0.insert(id, g);
                let was = if bestand { "Raster geändert" } else { "ist jetzt eine Glastrennwand" };
                (tiefe, format!("Wand {id} · {was}"))
            }
            Self::Angabe { art, angabe, .. } => {
                let mut g = da.ok_or_else(fehlt)?;
                let text = match angabe {
                    Some(a) => {
                        g.angaben.insert(*art, a.clone());
                        format!("Glastrennwand {id} · {}: {}", art.titel(), a.wert)
                    }
                    None => {
                        g.angaben.remove(art);
                        format!("Glastrennwand {id} · {} offen", art.titel())
                    }
                };
                g.pruefe()?;
                neu.0.insert(id, g);
                (wand.thick, text)
            }
            Self::Entfernen { .. } => {
                let g = da.ok_or_else(fehlt)?;
                (g.vorher.unwrap_or(wand.thick), format!("Wand {id} · Glasraster entfernt"))
            }
        };
        let mut d = doc.clone();
        if (dicke - wand.thick).abs() > 1e-9 {
            if let Some(w) = d.items.iter_mut().find(|w| w.id == id) {
                w.thick = dicke;
            }
            crate::kern::validate(&d)?;
        }
        Ok((d, neu, text))
    }

    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (d, neu, text) = self.anwenden(&p.doc, &p.book)?;
        let d = if d == p.doc { d } else { p.checked_plan(d)? };
        let mut book = p.book.clone();
        book.glaswaende = neu;
        book.sync(&d);
        p.commit_floor_drawing(d, book, p.book.index(), None)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
