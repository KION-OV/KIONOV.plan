//! Kontrollmessungen an Scankandidaten.
//!
//! Der Belegverlauf aus AUF-12 kennt nur Wände, Öffnungen und Strecken.
//! Stützen, Unterzüge und Leitungen aus dem Scan stehen dort nicht. Ihre
//! Kontrollmessungen liegen deshalb hier. Der Messbefund des Scans und das
//! Bauteil im Modell bleiben davon unberührt.
use super::{befehl::Geraet, *};

const HOECHSTENS: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kontrolle {
    pub id: u32,
    /// Nummer des Scankandidaten.
    pub kandidat: u32,
    /// Prüfsumme des Scans, aus dem der Kandidat stammt.
    pub scan: String,
    pub merkmal: Merkmal,
    pub mm: f64,
    pub unsicherheit_mm: f64,
    pub geraet: Geraet,
    pub beleg: String,
    /// Wert aus Modell oder Scan zum Zeitpunkt der Messung. Hat er sich
    /// seither geändert, ist die Messung keine unabhängige Kontrolle mehr.
    pub vergleich_mm: f64,
    /// Grund, falls die Messung nicht mehr gilt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verworfen: Option<String>,
}
impl Kontrolle {
    pub fn text(&self) -> String {
        format!(
            "Kontrollmessung {} · {} · {} · {}",
            self.id,
            self.geraet.titel(),
            self.beleg,
            self.messwert()
        )
    }
    pub fn messwert(&self) -> String {
        format!("{} ± {} mm", zahl(self.mm), zahl(self.unsicherheit_mm))
    }
    /// Beide Angaben passen innerhalb ihrer Unsicherheiten zusammen.
    pub fn passt(&self, mm: f64, unsicherheit_mm: f64) -> bool {
        (self.mm - mm).abs() <= self.unsicherheit_mm + unsicherheit_mm + abgleich::REST
    }
    pub fn pruefe(&self) -> R<()> {
        let zwischen = |v: f64, max: f64| v.is_finite() && v > 0. && v <= max;
        if !zwischen(self.mm, 1e6) || !zwischen(self.vergleich_mm, 1e6) {
            return Err("Der Messwert muss größer als null sein.".into());
        }
        if !zwischen(self.unsicherheit_mm, 1e4) {
            return Err("Bitte eine Messunsicherheit größer als null angeben.".into());
        }
        if self.beleg.trim().is_empty() || self.beleg.len() > 1000 {
            return Err("Bitte kurz angeben, wo die Messung festgehalten ist.".into());
        }
        if self.verworfen.as_deref().is_some_and(|g| !grund_gueltig(g)) {
            return Err("Bitte kurz angeben, warum die Messung nicht gilt.".into());
        }
        if !matches!(
            self.merkmal,
            Merkmal::Breite | Merkmal::Tiefe | Merkmal::Hoehe | Merkmal::Durchmesser
        ) {
            return Err(format!(
                "{} lässt sich an einem Scankandidaten nicht messen.",
                self.merkmal.name()
            ));
        }
        Ok(())
    }
}
pub(super) fn grund_gueltig(g: &str) -> bool {
    !g.trim().is_empty() && g.len() <= 400
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Kontrollen {
    /// Aufsteigend nach Nummer, die neueste zuletzt.
    pub eintraege: Vec<Kontrolle>,
}
impl Kontrollen {
    pub fn is_empty(&self) -> bool {
        self.eintraege.is_empty()
    }
    pub fn naechste(&self) -> u32 {
        self.eintraege.last().map_or(1, |k| k.id + 1)
    }
    /// Gültige Messungen eines Merkmals, die neueste zuerst.
    pub fn gueltig(&self, kandidat: u32, scan: &str, merkmal: Merkmal) -> Vec<&Kontrolle> {
        self.eintraege
            .iter()
            .rev()
            .filter(|k| {
                k.kandidat == kandidat
                    && k.scan == scan
                    && k.merkmal == merkmal
                    && k.verworfen.is_none()
            })
            .collect()
    }
    /// Beim Öffnen und Speichern. Eine Messung ohne Kandidaten ist zulässig,
    /// sie bleibt als Beleg stehen und wirkt sich nicht aus.
    pub fn pruefe(&self) -> R<()> {
        if self.eintraege.len() > HOECHSTENS {
            return Err("Zu viele Kontrollmessungen an Scankandidaten.".into());
        }
        let mut vorher = 0;
        for k in &self.eintraege {
            if k.id <= vorher {
                return Err(format!("Kontrollmessung {}: Die Nummer ist doppelt.", k.id));
            }
            vorher = k.id;
            k.pruefe()
                .map_err(|e| format!("Kontrollmessung {}: {e}", k.id))?;
        }
        Ok(())
    }
}
