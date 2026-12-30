//! Eingaben und kompakter Auszug für den Probelauf in PLAN.
use super::{Punkt, Rechnung, Stabilitaet, System, R};
pub use crate::bauwerkslauf::schnitte::Grenzen;
use crate::netzpruefung::kontrolle::folge;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Netzauftrag {
    pub grenzen: Grenzen,
    pub begruendung: String,
    pub paare: usize,
    pub elementgrenze: usize,
    pub anteil_prozent: f64,
    pub bereiche: usize,
}
impl Default for Netzauftrag {
    fn default() -> Self {
        let q = folge::Auftrag::default();
        Self {
            grenzen: Grenzen::default(),
            begruendung: String::new(),
            paare: q.schritte,
            elementgrenze: q.max_elemente,
            anteil_prozent: q.anteil_prozent,
            bereiche: q.bereiche,
        }
    }
}
impl Netzauftrag {
    pub fn anwenden(&self, s: &mut System) -> R<()> {
        if s.schnitte.is_some() || s.netzfolge.is_some() {
            return Err("Bestehenden Schnitt- oder Netzauftrag im Fachmodell prüfen.".into());
        }
        let auftrag = folge::Auftrag {
            schritte: self.paare,
            max_elemente: self.elementgrenze,
            anteil_prozent: self.anteil_prozent,
            bereiche: self.bereiche,
            begruendung: self.begruendung.clone(),
            ..Default::default()
        };
        self.grenzen.pruefen()?;
        s.schnitte = Some(crate::bauwerkslauf::schnitte::Plan {
            grenzen: Some(self.grenzen.clone()),
            ..Default::default()
        });
        if let Err(e) = auftrag.pruefen(s) {
            s.schnitte = None;
            return Err(e);
        }
        s.netzfolge = Some(auftrag);
        Ok(())
    }
    pub fn pruefen(&self, teilung: usize) -> R<()> {
        let mut s = System::default();
        s.teilung = teilung;
        super::kontrollnetz(&mut s)?;
        self.anwenden(&mut s)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Netzstufe {
    pub stand: String,
    pub grund: String,
    pub knoten: usize,
    pub elemente: usize,
    pub pruefungen: usize,
    pub ueberschritten: usize,
    pub feldpruefungen: usize,
    pub feldueberschreitungen: usize,
    pub unentschieden: usize,
    pub offene: Vec<String>,
    pub in_folge: usize,
    pub spitzen: Vec<Spitze>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spitze {
    pub teil: String,
    pub fall: String,
    pub groesse: &'static str,
    pub einheit: &'static str,
    pub vorher: f64,
    pub nachher: f64,
    pub grenze: f64,
    pub ort_m: Punkt,
    pub hinweis: Option<&'static str>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Konvergenz {
    pub stufen: Vec<Netzstufe>,
    pub erreicht: bool,
    pub ende: String,
    pub faelle: Vec<String>,
}
impl Rechnung {
    pub fn konvergenz(&self) -> Option<Konvergenz> {
        Some(
            self.ergebnis
                .vergleich
                .as_ref()?
                .adaptive
                .as_ref()?
                .planbericht(),
        )
    }
}

/// Abweichung in der ersten positiven, auf maximale Translation eins normierten
/// Eigenform. Vorzeichen beziehen sich auf die Orientierung des FEM-Laufs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Imperfektion {
    pub start_mm: [f64; 2],
    pub lastfaktor: f64,
    pub quelle: String,
}
impl Default for Imperfektion {
    fn default() -> Self {
        Self {
            start_mm: [0.; 2],
            lastfaktor: 1.,
            quelle: String::new(),
        }
    }
}
impl Imperfektion {
    pub fn pruefen(&self) -> R<()> {
        if self.quelle.trim().is_empty()
            || self.start_mm[0] == self.start_mm[1]
            || !self.start_mm.iter().all(|v| v.is_finite())
            || !self.lastfaktor.is_finite()
            || self.lastfaktor < 0.
        {
            return Err("Zwei unterschiedliche Anfangsauslenkungen, nichtnegativen Lastfaktor und Quelle angeben.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vergleich {
    pub anteil: f64,
    pub vergroesserung: f64,
    pub zusatz_mm: [f64; 2],
    pub gesamt_mm: [f64; 2],
    pub versatz_mm: [Punkt; 2],
}
impl Stabilitaet {
    /// Projektion auf K φ = α G φ für proportionales Lastbild.
    /// (α − λ) Δe = λ e₀. Kein Ersatz für geometrisch nichtlineare Traglastanalyse.
    pub fn vergleichen(&self, i: &Imperfektion) -> R<Vergleich> {
        i.pruefen()?;
        if !self.faktor.is_finite() || i.lastfaktor >= self.faktor {
            return Err("Lastniveau erreicht oder überschreitet die erste Verzweigung. Keine elastische Vergrößerung ausgeben.".into());
        }
        let anteil = i.lastfaktor / self.faktor;
        let vergroesserung = self.faktor / (self.faktor - i.lastfaktor);
        let gesamt_mm = i.start_mm.map(|e| e * vergroesserung);
        let zusatz_mm = i
            .start_mm
            .map(|e| e * (i.lastfaktor / (self.faktor - i.lastfaktor)));
        if !vergroesserung.is_finite() || !gesamt_mm.iter().chain(&zusatz_mm).all(|x| x.is_finite())
        {
            return Err("Zu nahe am Verzweigungspunkt. Lastniveau prüfen.".into());
        }
        let versatz_mm = gesamt_mm.map(|a| self.richtung.map(|d| a * d));
        Ok(Vergleich {
            anteil,
            vergroesserung,
            zusatz_mm,
            gesamt_mm,
            versatz_mm,
        })
    }
}
