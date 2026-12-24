//! Grenzwert zu einem gewählten Regelprofil.
//!
//! Regelprofile (EUR-03) verweisen auf ein Regelwerk und enthalten bewusst
//! keine Zahlen. Wer das Regelwerk vorliegen hat, trägt den Wert mit
//! Fundstelle und Stand ein. Er gilt nur, solange genau diese Fassung des
//! Profils gewählt und unverändert ist. Sonst bleibt der Vergleich offen.
use crate::app::{txt, SUB, WARNUNG};
use crate::detail::Book;
use crate::regelwerk::Regelwerk;
use eframe::egui::{ComboBox, Label, TextEdit, Ui};
use serde::{Deserialize, Serialize};

type R<T> = Result<T, String>;

/// Toleranz beim Vergleich in m, gegen Rundung in der Gleitkommarechnung.
pub(crate) const RUNDUNG: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grenzwert {
    /// In Metern.
    pub wert: f64,
    /// Wo der Wert steht, etwa Dokument und Abschnitt.
    pub fundstelle: String,
    /// Ausgabe, Revision oder Datum der Quelle.
    pub stand: String,
    pub profil: String,
    pub fassung: String,
    /// Prüfsumme des Profils beim Eintragen.
    pub inhalt: String,
}

/// Eingabe eines Grenzwerts, auch durch den Agenten. Fassung und Inhalt
/// kommen aus dem gewählten Profil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub wert: f64,
    pub fundstelle: String,
    pub stand: String,
    /// Kennung eines gewählten Regelprofils.
    pub profil: String,
}
impl Angabe {
    pub fn binden(&self, r: &Regelwerk) -> R<Grenzwert> {
        let p = r
            .auswahl_profile()
            .into_iter()
            .find(|p| p.kennung == self.profil)
            .ok_or_else(|| {
                format!(
                    "Regelprofil „{}“ ist im Projekt nicht gewählt.",
                    self.profil
                )
            })?;
        let g = Grenzwert {
            wert: self.wert,
            fundstelle: self.fundstelle.trim().into(),
            stand: self.stand.trim().into(),
            inhalt: p.inhalt()[..16].into(),
            profil: p.kennung,
            fassung: p.fassung,
        };
        g.pruefe()?;
        Ok(g)
    }
}

impl Grenzwert {
    /// Form der Eingabe. Die Grenze fängt Tippfehler ab und ist keine
    /// Anforderung.
    pub fn pruefe(&self) -> R<()> {
        if !self.wert.is_finite() || self.wert <= 0. || self.wert > 10_000. {
            return Err("Grenzwert in Metern größer als 0 und höchstens 10000 angeben.".into());
        }
        for (t, was) in [
            (&self.fundstelle, "Fundstelle"),
            (&self.stand, "Stand der Quelle"),
            (&self.profil, "Regelprofil"),
            (&self.fassung, "Fassung des Regelprofils"),
        ] {
            if t.trim().is_empty() {
                return Err(format!("{was} angeben."));
            }
            if t.chars().count() > 96 || t.chars().any(char::is_control) {
                return Err(format!("{was}: höchstens 96 Zeichen ohne Steuerzeichen."));
            }
        }
        Ok(())
    }
    /// Gilt der Wert noch? Sonst der Grund.
    pub fn gilt(&self, r: &Regelwerk) -> R<()> {
        let Some(p) = r.profil(&self.profil, &self.fassung) else {
            return Err(format!("{} fehlt im Projekt", self.profilname()));
        };
        if !r.gewaehlt(p) {
            return Err(format!("{} ist nicht gewählt", self.profilname()));
        }
        if !p.inhalt().starts_with(&self.inhalt) {
            return Err(format!(
                "{} wurde geändert, Grenzwert neu eintragen",
                self.profilname()
            ));
        }
        Ok(())
    }
    pub fn profilname(&self) -> String {
        format!("Regelprofil {} · {}", self.profil, self.fassung)
    }
    pub fn herkunft(&self) -> String {
        format!("{} · {}", self.fundstelle, self.stand)
    }
    pub fn anzeige(&self) -> String {
        // So viele Stellen, dass der eingetragene Wert ungekürzt dasteht.
        let genau = |n: &i32| {
            let v = self.wert * 10_f64.powi(*n);
            (v - v.round()).abs() < 1e-6
        };
        let stellen = (2..5).find(genau).unwrap_or(5) as usize;
        format!(
            "{} m · {} · {}",
            super::ansicht::zahl(self.wert, stellen),
            self.herkunft(),
            self.profilname()
        )
    }
}

/// Gültiger Wert oder der Grund, warum der Vergleich offen bleibt.
pub(crate) fn gueltig<'a>(g: Option<&'a Grenzwert>, r: &Regelwerk, was: &str) -> R<&'a Grenzwert> {
    let g = g.ok_or_else(|| format!("Grenzwert fehlt: {was}"))?;
    g.gilt(r).map_err(|e| format!("{was}: {e}"))?;
    Ok(g)
}

/// Ergebnis eines Vergleichs. Kein Nachweis, sondern Vorbemessung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Urteil {
    /// Angabe oder Grenzwert fehlt.
    Offen(String),
    Eingehalten,
    Abweichung(String),
}
impl Urteil {
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Offen(_) => "offen",
            Self::Eingehalten => "Grenzwert eingehalten",
            Self::Abweichung(_) => "Abweichung",
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Offen(t) | Self::Abweichung(t) => format!("{}: {t}", self.titel()),
            Self::Eingehalten => self.titel().into(),
        }
    }
    /// Abweichung vor offen vor eingehalten.
    pub fn rang(&self) -> u8 {
        match self {
            Self::Abweichung(_) => 2,
            Self::Offen(_) => 1,
            Self::Eingehalten => 0,
        }
    }
    pub fn farbe(&self) -> eframe::egui::Color32 {
        match self {
            Self::Abweichung(_) => crate::app::RED,
            Self::Offen(_) => WARNUNG,
            Self::Eingehalten => crate::app::INK,
        }
    }
}

/// Eingabefelder für einen Grenzwert.
#[derive(Clone, Debug, Default)]
pub(crate) struct Eingabe {
    pub wert: String,
    pub fundstelle: String,
    pub stand: String,
    pub profil: String,
}
impl Eingabe {
    pub fn angabe(&self) -> R<Angabe> {
        Ok(Angabe {
            wert: meter(&self.wert)?,
            fundstelle: self.fundstelle.trim().into(),
            stand: self.stand.trim().into(),
            profil: self.profil.clone(),
        })
    }
    /// Felder zeichnen. Ohne gewähltes Regelprofil nur der Hinweis dazu.
    pub fn zeigen(&mut self, ui: &mut Ui, book: &Book) -> bool {
        let profile = book.regelwerk.auswahl_profile();
        if profile.is_empty() {
            ui.label(
                txt("Kein Regelprofil gewählt. Zuerst unter „Regelprofile“ eines wählen.")
                    .color(WARNUNG),
            );
            return false;
        }
        if !profile.iter().any(|p| p.kennung == self.profil) {
            self.profil = profile[0].kennung.clone();
        }
        ComboBox::from_id_salt("grenzwert-profil")
            .width(300.)
            .selected_text(txt(self.profil.as_str()))
            .show_ui(ui, |ui| {
                for p in &profile {
                    let text = txt(p.schluessel());
                    ui.selectable_value(&mut self.profil, p.kennung.clone(), text);
                }
            });
        for (titel, feld, hinweis) in [
            ("Wert in m", &mut self.wert, "Zahl aus dem Regelwerk"),
            ("Fundstelle", &mut self.fundstelle, "Dokument und Abschnitt"),
            ("Stand", &mut self.stand, "Ausgabe oder Datum"),
        ] {
            feldzeile(ui, titel, feld, hinweis);
        }
        true
    }
}

pub(crate) fn feldzeile(ui: &mut Ui, titel: &str, feld: &mut String, hinweis: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([84., 20.], Label::new(txt(titel).color(SUB)));
        ui.add(
            TextEdit::singleline(feld)
                .hint_text(hinweis)
                .desired_width(220.),
        );
    });
}

pub(crate) fn meter(t: &str) -> R<f64> {
    t.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Maß in Metern als Zahl eingeben.".into())
}
