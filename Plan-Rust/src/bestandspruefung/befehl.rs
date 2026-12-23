//! Fachoperationen der Bestandsprüfung, gleich für Hand und Agent.
//!
//! ```json
//! {"befehl":"pruefen","bauteile":[101]}
//! {"befehl":"kontrollmessung","bauteil":101,"merkmal":"wandstaerke",
//!  "mm":300,"unsicherheit_mm":2,"geraet":"laser","beleg":"Blatt 4"}
//! ```
//!
//! Eine Kontrollmessung ohne `marke` liefert nur die Vorschau. Übernommen
//! wird sie mit der Marke genau dieser Vorschau. Das Modell bleibt dabei
//! unverändert, neu ist allein der Messbeleg.
use super::*;
use crate::{
    aufmass::belege::auskunft::{Messangabe, Messentwurf},
    detailauftrag::Durch,
    folgen::checksum,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Geraet {
    #[default]
    Laser,
    Bandmass,
}
impl Geraet {
    pub const ALLE: [Self; 2] = [Self::Laser, Self::Bandmass];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Laser => "Laserdistanz",
            Self::Bandmass => "Bandmaß",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kontrollmessung {
    pub bauteil: u32,
    pub merkmal: Merkmal,
    pub mm: f64,
    /// Messunsicherheit in Millimetern, größer als null.
    pub unsicherheit_mm: f64,
    pub geraet: Geraet,
    /// Wo die Messung festgehalten ist, zum Beispiel Blatt oder Foto.
    pub beleg: String,
    #[serde(default)]
    pub durch: Durch,
    /// Marke der geprüften Vorschau. Ohne sie wird nichts übernommen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marke: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "befehl", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Befehl {
    /// Nur lesen: Lücken und Vorschläge zum aktuellen Projektstand.
    Pruefen {
        #[serde(default)]
        bauteile: Vec<u32>,
    },
    Kontrollmessung(Kontrollmessung),
}
impl Befehl {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Bestandsprüfung nicht lesbar: {e}"))
    }
}

/// Was sich durch die Kontrollmessung ändert.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Vorschau {
    pub marke: String,
    pub aenderungen: Vec<Aenderung>,
    /// Offene Lücken nach der Übernahme, in der neuen Reihenfolge.
    pub luecken: Vec<Luecke>,
}
impl Vorschau {
    pub fn text(&self) -> String {
        self.aenderungen
            .iter()
            .map(Aenderung::text)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn json<T: Serialize>(v: &T) -> R<String> {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

fn entwurf(p: &Plan, k: &Kontrollmessung) -> R<(Messentwurf, Vorschau)> {
    let item = find(&p.doc, k.bauteil).ok_or("Das Bauteil liegt nicht im aktiven Geschoss.")?;
    match k.merkmal {
        Merkmal::Laibungstiefe => {
            return Err(format!(
                "Die Laibungstiefe folgt der Wandstärke. Bitte die Wandstärke von Wand #{} messen.",
                item.host
            ))
        }
        Merkmal::Einordnung => {
            return Err(
                "Diese Lücke lässt sich nicht messen. Bitte als Fenster oder Tür eintragen.".into(),
            )
        }
        m if !Merkmal::an(item.kind).contains(&m) => {
            return Err(format!("{} gibt es an {} nicht.", m.name(), bauteil(item)))
        }
        _ => {}
    }
    let mass = k
        .merkmal
        .mass()
        .ok_or("Dieses Merkmal lässt sich nicht messen.")?;
    let mut beleg = k.beleg.trim().to_owned();
    if beleg.is_empty() {
        return Err("Bitte angeben, wo die Messung festgehalten ist.".into());
    }
    if k.durch == Durch::Agent {
        beleg.push_str(" · vom Agenten eingetragen");
    }
    let messung = Messentwurf::neu(
        p,
        &Messangabe {
            bauteil: k.bauteil,
            mass,
            bandmass: k.geraet == Geraet::Bandmass,
            mm: k.mm,
            sigma_mm: k.unsicherheit_mm,
            beleg,
        },
    )?;
    // Beide Seiten mit demselben Umfang prüfen. Sonst erschiene ein bisher
    // nicht erfasstes Bauteil samt allen Merkmalen als Änderung.
    let umfang = [k.bauteil];
    let vorher = pruefen(&p.doc, &p.book, &umfang)?;
    let nachher = pruefen(&p.doc, &messung.projekt(p), &umfang)?;
    let aenderungen = vergleichen(&vorher, &nachher);
    let marke = checksum(&(&vorher.stand, &nachher.stand, messung.pruefsumme()))?;
    let vorschau = Vorschau {
        marke,
        aenderungen,
        luecken: nachher.luecken,
    };
    Ok((messung, vorschau))
}

impl Plan {
    /// Vorschau ohne jede Änderung am Projekt.
    pub(crate) fn kontrollmessung_vorschau(&self, k: &Kontrollmessung) -> R<Vorschau> {
        entwurf(self, k).map(|v| v.1)
    }
    /// Übernimmt die Messung in einem Schritt. Rücknahme mit Strg+Z.
    pub(crate) fn kontrollmessung_uebernehmen(&mut self, k: &Kontrollmessung) -> R<Vorschau> {
        let (messung, vorschau) = entwurf(self, k)?;
        if k.marke.as_deref() != Some(vorschau.marke.as_str()) {
            return Err(
                "Projekt oder Messung haben sich seit der Vorschau geändert. Bitte erneut prüfen."
                    .into(),
            );
        }
        messung.uebernehmen(self)?;
        Ok(vorschau)
    }
    /// Eingang für den Agenten: dieselben Operationen als JSON.
    pub(crate) fn bestandspruefung_json(&mut self, text: &str) -> R<String> {
        match Befehl::aus_json(text)? {
            Befehl::Pruefen { bauteile } => json(&pruefen(&self.doc, &self.book, &bauteile)?),
            Befehl::Kontrollmessung(k) if k.marke.is_none() => {
                json(&self.kontrollmessung_vorschau(&k)?)
            }
            Befehl::Kontrollmessung(k) => json(&self.kontrollmessung_uebernehmen(&k)?),
        }
    }
}
