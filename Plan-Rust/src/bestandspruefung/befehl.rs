//! Fachoperationen der Bestandsprüfung, gleich für Hand und Agent.
//!
//! ```json
//! {"befehl":"pruefen","bauteile":[101]}
//! {"befehl":"kontrollmessung","bauteil":101,"merkmal":"wandstaerke",
//!  "mm":300,"unsicherheit_mm":2,"geraet":"laser","beleg":"Blatt 4"}
//! {"befehl":"kontrollmessung","kandidat":3,"merkmal":"tiefe",
//!  "mm":240,"unsicherheit_mm":2,"geraet":"bandmass","beleg":"Blatt 5"}
//! {"befehl":"messung_verwerfen","messung":1,"grund":"Putz mitgemessen"}
//! ```
//!
//! Ohne `marke` liefert ein Befehl nur die Vorschau. Übernommen wird er mit
//! der Marke genau dieser Vorschau. Das Modell bleibt dabei unverändert, neu
//! ist allein der Messbeleg. `messung_verwerfen` gilt für Messungen an
//! Scankandidaten, bei Wand, Fenster und Tür geht das im Quellenfenster.
use super::{
    bauteilscan::{lesen, vergleichswert, Zustand},
    kontrolle::{grund_gueltig, Kontrolle},
    *,
};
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
    /// Wand, Fenster oder Tür. Bleibt 0, wenn `kandidat` angegeben ist.
    #[serde(default)]
    pub bauteil: u32,
    /// Nummer des Scankandidaten, falls an diesem gemessen wurde.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kandidat: Option<u32>,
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

/// Nimmt eine Kontrollmessung an einem Scankandidaten aus der Wertung. Sie
/// bleibt mit dem Grund im Projekt stehen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ablehnung {
    pub messung: u32,
    pub grund: String,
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
    MessungVerwerfen(Ablehnung),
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

/// Geprüfte Messung samt dem Weg, auf dem sie ins Projekt kommt.
enum Entwurf {
    /// Belegverlauf von Wand, Fenster und Tür.
    Bauteil(Box<Messentwurf>),
    /// Projektstand mit der Messung am Scankandidaten.
    Kandidat(Box<Book>),
}
impl Entwurf {
    fn uebernehmen(self, p: &mut Plan) -> R<()> {
        match self {
            Self::Bauteil(m) => m.uebernehmen(p),
            Self::Kandidat(b) => {
                if p.proposal.is_some() || p.job.is_some() {
                    return Err("Die laufende Bearbeitung zuerst abschließen.".into());
                }
                p.install_ready(p.doc.clone(), *b, false);
                Ok(())
            }
        }
    }
}
/// Vergleicht zwei Projektstände. Beide Seiten werden mit demselben Umfang
/// geprüft. Sonst erschiene ein bisher nicht erfasstes Bauteil samt allen
/// Merkmalen als Änderung.
fn vergleich(p: &Plan, neu: &Book, umfang: &[u32], summe: &str) -> R<Vorschau> {
    let vorher = pruefen(&p.doc, &p.book, umfang)?;
    let nachher = pruefen(&p.doc, neu, umfang)?;
    Ok(Vorschau {
        marke: checksum(&(&vorher.stand, &nachher.stand, summe))?,
        aenderungen: vergleichen(&vorher, &nachher),
        luecken: nachher.luecken,
    })
}
fn belegtext(k: &Kontrollmessung) -> R<String> {
    let mut beleg = k.beleg.trim().to_owned();
    if beleg.is_empty() {
        return Err("Bitte angeben, wo die Messung festgehalten ist.".into());
    }
    if k.durch == Durch::Agent {
        beleg.push_str(" · vom Agenten eingetragen");
    }
    Ok(beleg)
}

fn entwurf(p: &Plan, k: &Kontrollmessung) -> R<(Entwurf, Vorschau)> {
    if let Some(kandidat) = k.kandidat {
        return am_kandidaten(p, k, kandidat);
    }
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
    let messung = Messentwurf::neu(
        p,
        &Messangabe {
            bauteil: k.bauteil,
            mass,
            bandmass: k.geraet == Geraet::Bandmass,
            mm: k.mm,
            sigma_mm: k.unsicherheit_mm,
            beleg: belegtext(k)?,
        },
    )?;
    let vorschau = vergleich(p, &messung.projekt(p), &[k.bauteil], messung.pruefsumme())?;
    Ok((Entwurf::Bauteil(Box::new(messung)), vorschau))
}

fn am_kandidaten(p: &Plan, k: &Kontrollmessung, kandidat: u32) -> R<(Entwurf, Vorschau)> {
    if k.bauteil != 0 {
        return Err("Bitte entweder ein Bauteil oder einen Scankandidaten angeben.".into());
    }
    let eintrag = p
        .book
        .kandidaten
        .eintraege
        .get(&kandidat)
        .ok_or_else(|| format!("Scankandidat K-{kandidat:02} gibt es nicht."))?;
    let gelesen = lesen(eintrag);
    if gelesen.zustand == Zustand::Verworfen {
        return Err(format!(
            "{} ist verworfen. Zuerst im Scan wieder öffnen.",
            gelesen.titel()
        ));
    }
    let messung = Kontrolle {
        id: p.book.kontrollen.naechste(),
        kandidat,
        scan: gelesen.scan.clone(),
        merkmal: k.merkmal,
        mm: k.mm,
        unsicherheit_mm: k.unsicherheit_mm,
        geraet: k.geraet,
        beleg: belegtext(k)?,
        vergleich_mm: vergleichswert(&p.book, &gelesen, k.merkmal)?,
        verworfen: None,
    };
    messung.pruefe()?;
    let summe = checksum(&messung)?;
    let mut neu = p.book.clone();
    neu.kontrollen.eintraege.push(messung);
    neu.kontrollen.pruefe()?;
    let vorschau = vergleich(p, &neu, &[], &summe)?;
    Ok((Entwurf::Kandidat(Box::new(neu)), vorschau))
}

fn ablehnen(p: &Plan, a: &Ablehnung) -> R<(Entwurf, Vorschau)> {
    let grund = a.grund.trim();
    if !grund_gueltig(grund) {
        return Err("Bitte kurz angeben, warum die Messung nicht gilt.".into());
    }
    let mut neu = p.book.clone();
    let messung = neu
        .kontrollen
        .eintraege
        .iter_mut()
        .find(|k| k.id == a.messung)
        .ok_or_else(|| format!("Kontrollmessung {} gibt es nicht.", a.messung))?;
    if messung.verworfen.is_some() {
        return Err(format!(
            "Kontrollmessung {} ist schon verworfen.",
            a.messung
        ));
    }
    messung.verworfen = Some(grund.to_owned());
    let summe = checksum(&*messung)?;
    let vorschau = vergleich(p, &neu, &[], &summe)?;
    Ok((Entwurf::Kandidat(Box::new(neu)), vorschau))
}
fn marke_pruefen(marke: Option<&str>, v: &Vorschau) -> R<()> {
    if marke != Some(v.marke.as_str()) {
        return Err(
            "Projekt oder Messung haben sich seit der Vorschau geändert. Bitte erneut prüfen."
                .into(),
        );
    }
    Ok(())
}

impl Plan {
    /// Vorschau ohne jede Änderung am Projekt.
    pub(crate) fn kontrollmessung_vorschau(&self, k: &Kontrollmessung) -> R<Vorschau> {
        entwurf(self, k).map(|v| v.1)
    }
    /// Übernimmt die Messung in einem Schritt. Rücknahme mit Strg+Z.
    pub(crate) fn kontrollmessung_uebernehmen(&mut self, k: &Kontrollmessung) -> R<Vorschau> {
        let (messung, vorschau) = entwurf(self, k)?;
        marke_pruefen(k.marke.as_deref(), &vorschau)?;
        messung.uebernehmen(self)?;
        Ok(vorschau)
    }
    /// Vorschau, was sich ohne diese Kontrollmessung ändert.
    pub(crate) fn messung_verwerfen_vorschau(&self, a: &Ablehnung) -> R<Vorschau> {
        ablehnen(self, a).map(|v| v.1)
    }
    pub(crate) fn messung_verwerfen(&mut self, a: &Ablehnung) -> R<Vorschau> {
        let (entwurf, vorschau) = ablehnen(self, a)?;
        marke_pruefen(a.marke.as_deref(), &vorschau)?;
        entwurf.uebernehmen(self)?;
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
            Befehl::MessungVerwerfen(a) if a.marke.is_none() => {
                json(&self.messung_verwerfen_vorschau(&a)?)
            }
            Befehl::MessungVerwerfen(a) => json(&self.messung_verwerfen(&a)?),
        }
    }
}
