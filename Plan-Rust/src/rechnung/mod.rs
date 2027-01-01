//! RECH-01 · Einheitlicher Rechenstand.
//!
//! Ein Rechenmodell beschreibt jede Eingabe mit Herkunft, Einheit und Material
//! sowie jeden Rechenschritt mit Methode, Version und Regelversion. Der
//! Rechenstand führt dazu die Ergebnisse, ihre Zwischenwerte, Warnungen und
//! die Freigabe. Ändert sich eine Eingabe, werden nur die abhängigen
//! Ergebnisse veraltet. Jeder Lauf speichert seine vollständigen Eingaben,
//! deren Prüfsumme und die Programmversion. So lässt er sich später
//! unverändert wiederholen und mit einem anderen Lauf vergleichen.
//!
//! Das Modul rechnet nichts Fachliches. Die Fachverfahren liegen bei den
//! Verbrauchern, etwa in `analyse::rechenstand`. Der Hygrothermik-Solver ist
//! nicht angebunden.
#![cfg_attr(not(test), allow(dead_code))]
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ablage;
pub(crate) mod kompakt;
pub(crate) use ablage::Ablage;
mod stand;
#[cfg(test)]
mod tests;
pub(crate) use stand::{Rechenstand, Zustand};
// Schnittstelle für Prüfung, Vergleich und künftige Fachverbraucher.
#[allow(unused_imports)]
pub(crate) use stand::{reproduziere, vergleiche, Abweichung, Ergebnis, Lauf};

type R<T> = Result<T, String>;

/// Kennung des rechnenden Programms. Sie wird mit jedem Lauf gespeichert.
pub(crate) const PROGRAMMVERSION: &str = concat!("KIONOV.plan ", env!("CARGO_PKG_VERSION"));

/// Zulässige Einheiten. Jede Eingabe und jedes Ergebnis trägt genau eine davon.
/// Rechenverfahren fordern ihre Werte immer mit der erwarteten Einheit an.
pub(crate) const EINHEITEN: &[&str] = &[
    "1", "m", "mm", "m²", "m³", "W/(m·K)", "m²K/W", "W/(m²K)", "W/K", "°C", "K", "Kh", "h", "h/d",
    "d", "min", "°", "kWh", "kg/m³", "mm²/s", "%", "Pa",
    "kN", "kNm", "kN/m", "kN/m²", "kNm/m", "kN/m³", "rad", // Tragwerk
    // Elektro, Lüftung, Trinkwasser und Regenwasser
    "W", "VA", "V", "A", "m³/h", "1/h", "m/s", "l/h", "l/s", "l/(s·ha)", "Pa/m",
    "mm²", // ELT-05
    "Ω·mm²/m", "mΩ/m", "1/K", // ELT-06
    "mΩ", "A·√s/mm²", "A²s", "s", // ELT-07
    "mA", // ELT-08
    "W/(m³/s)", // LUE-06
    "Wh/(m³·K)", // HEI-01
    "W/m²", // HEI-02
    "l", "kJ/(kg·K)", // SAN-02
    "dB", "dB/m", "dB(A)", // LUE-08
];

pub(crate) fn pruefsumme(data: &impl Serialize) -> String {
    crate::referenzen::sha256(&serde_json::to_vec(data).expect("serialisierbare Rechendaten"))
}
fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

/// Woher eine Eingabe stammt: ein Bauteil, eine Eingabegruppe oder ein
/// vorgelagertes Ergebnis. `stand` ist die Revision des Objekts, etwa eine
/// Prüfsumme seiner Geometrie, eine Quellenversion oder eine Lauf-ID.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Herkunft {
    pub objekt: String,
    pub stand: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Material {
    pub kennung: String,
    pub version: String,
}

/// Art der Eingabe. Randbedingungen und Annahmen bleiben so von Geometrie
/// und Kennwerten unterscheidbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    Geometrie,
    Kennwert,
    Randbedingung,
    Annahme,
    /// Ergebnis eines vorgelagerten Rechenschritts. Nur in Laufprotokollen.
    Zwischenergebnis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    pub art: Art,
    pub wert: f64,
    pub einheit: String,
    pub herkunft: Herkunft,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// Für Strahltests ist die damalige Fläche selbst erforderlich. Der
    /// skalare Wert gibt ihre Dreieckszahl an, die Koordinaten sind in m.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dreiecke_m: Vec<[[f64; 3]; 3]>,
}
impl Eingabe {
    pub fn neu(art: Art, wert: f64, einheit: &str, objekt: &str, stand: &str) -> Self {
        Self {
            art,
            wert,
            einheit: einheit.into(),
            herkunft: Herkunft {
                objekt: objekt.into(),
                stand: stand.into(),
            },
            material: None,
            dreiecke_m: Vec::new(),
        }
    }
    pub fn mit_material(mut self, kennung: &str, version: &str) -> Self {
        self.material = Some(Material {
            kennung: kennung.into(),
            version: version.into(),
        });
        self
    }
    fn pruefe(&self, key: &str) -> R<()> {
        if !self.dreiecke_m.is_empty()
            && (self.art != Art::Geometrie || self.einheit != "1"
                || self.wert != self.dreiecke_m.len() as f64
                || self.dreiecke_m.iter().flatten().flatten().any(|v| !v.is_finite()))
        {
            return Err(format!("{key} · Dreiecksgeometrie in m prüfen."));
        }
        if !self.wert.is_finite() {
            return Err(format!("{key} · Wert ist keine endliche Zahl."));
        }
        if !EINHEITEN.contains(&self.einheit.as_str()) {
            return Err(format!(
                "{key} · Einheit {} ist nicht zulässig.",
                self.einheit
            ));
        }
        if !text_ok(&self.herkunft.objekt, 192) || !text_ok(&self.herkunft.stand, 192) {
            return Err(format!("{key} · Herkunft mit Objekt und Stand angeben."));
        }
        if let Some(m) = &self.material {
            if !text_ok(&m.kennung, 96) || !text_ok(&m.version, 96) {
                return Err(format!("{key} · Material mit Kennung und Version angeben."));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Methode {
    pub name: String,
    pub version: u32,
}

/// Regelwerk und Stand, nach dem ein Schritt rechnet. Für Entwurfsrechnungen
/// ohne Normbezug steht hier die interne Methodenbeschreibung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Regelversion {
    pub regelwerk: String,
    pub stand: String,
}

/// Ein Rechenschritt liest Eingaben oder Ergebnisse anderer Schritte. Ein
/// Ergebnisbezug lautet `<schritt>.<ergebnis>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schritt {
    pub methode: Methode,
    pub regel: Regelversion,
    pub eingaben: Vec<String>,
    /// Name und Einheit jedes Ergebnisses.
    pub ergebnisse: Vec<(String, String)>,
}

/// AnalysisModel: das Fachmodell als Rechengrundlage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rechenmodell {
    /// Fachmodell mit Kennung und Planrevision.
    pub fachmodell: Option<Herkunft>,
    pub eingaben: BTreeMap<String, Eingabe>,
    pub schritte: BTreeMap<String, Schritt>,
}
impl Rechenmodell {
    pub fn eingabe(&mut self, key: impl Into<String>, e: Eingabe) {
        self.eingaben.insert(key.into(), e);
    }
    pub fn schritt(
        &mut self,
        key: &str,
        methode: (&str, u32),
        regel: (&str, &str),
        eingaben: Vec<String>,
        ergebnisse: &[(&str, &str)],
    ) {
        self.schritte.insert(
            key.into(),
            Schritt {
                methode: Methode {
                    name: methode.0.into(),
                    version: methode.1,
                },
                regel: Regelversion {
                    regelwerk: regel.0.into(),
                    stand: regel.1.into(),
                },
                eingaben,
                ergebnisse: ergebnisse
                    .iter()
                    .map(|(n, u)| (n.to_string(), u.to_string()))
                    .collect(),
            },
        );
    }
    /// Ergebnisbezug `<schritt>.<name>` mit seiner Einheit.
    fn ausgabe(&self, bezug: &str) -> Option<(&str, &str)> {
        let (s, n) = bezug.rsplit_once('.')?;
        let (key, step) = self.schritte.get_key_value(s)?;
        step.ergebnisse
            .iter()
            .find(|(name, _)| name == n)
            .map(|(_, u)| (key.as_str(), u.as_str()))
    }
    /// Schlüssel, Einheiten, Bezüge und Zyklenfreiheit prüfen. Liefert die
    /// Schritte in einer rechenbaren Reihenfolge.
    pub fn pruefe(&self) -> R<Vec<String>> {
        if let Some(f) = &self.fachmodell {
            if !text_ok(&f.objekt, 192) || !text_ok(&f.stand, 192) {
                return Err("Fachmodell mit Kennung und Revision angeben.".into());
            }
        }
        for (k, e) in &self.eingaben {
            if !text_ok(k, 192) || self.schritte.contains_key(k) {
                return Err(format!("Eingabeschlüssel {k} ist ungültig oder doppelt."));
            }
            if e.art == Art::Zwischenergebnis {
                return Err(format!("{k} · Zwischenergebnisse entstehen nur im Lauf."));
            }
            e.pruefe(k)?;
        }
        let mut vor: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (k, s) in &self.schritte {
            if !text_ok(k, 96) || k.contains('.') {
                return Err(format!("Schrittname {k} ist ungültig."));
            }
            if !text_ok(&s.methode.name, 96)
                || !text_ok(&s.regel.regelwerk, 192)
                || !text_ok(&s.regel.stand, 64)
            {
                return Err(format!("{k} · Methode und Regelversion angeben."));
            }
            let mut namen = BTreeSet::new();
            for (n, u) in &s.ergebnisse {
                if !text_ok(n, 64) || n.contains('.') || !namen.insert(n) {
                    return Err(format!("{k} · Ergebnisname {n} ist ungültig oder doppelt."));
                }
                if !EINHEITEN.contains(&u.as_str()) {
                    return Err(format!("{k}.{n} · Einheit {u} ist nicht zulässig."));
                }
            }
            if s.ergebnisse.is_empty() {
                return Err(format!("{k} · Schritt ohne Ergebnis."));
            }
            let mut eigene = BTreeSet::new();
            let entry = vor.entry(k.as_str()).or_default();
            for e in &s.eingaben {
                if !eigene.insert(e) {
                    return Err(format!("{k} · Eingabe {e} doppelt."));
                }
                if self.eingaben.contains_key(e) {
                    continue;
                }
                match self.ausgabe(e) {
                    Some((step, _)) if step != k => {
                        entry.insert(step);
                    }
                    _ => return Err(format!("{k} · Bezug {e} fehlt.")),
                }
            }
        }
        // Kahn-Verfahren. Bei gleichem Rang entscheidet der Name.
        let mut ordnung = Vec::new();
        let mut offen = vor.clone();
        while !offen.is_empty() {
            let bereit: Vec<_> = offen
                .iter()
                .filter(|(_, v)| v.is_empty())
                .map(|(k, _)| *k)
                .collect();
            if bereit.is_empty() {
                return Err("Rechenschritte hängen zyklisch voneinander ab.".into());
            }
            for k in bereit {
                offen.remove(k);
                for v in offen.values_mut() {
                    v.remove(k);
                }
                ordnung.push(k.to_string());
            }
        }
        Ok(ordnung)
    }
    /// Alle Schritte, die direkt oder über andere Schritte von `geaendert`
    /// abhängen. `geaendert` enthält Eingabe- oder Schrittschlüssel.
    pub fn abhaengige(&self, geaendert: &BTreeSet<String>) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = geaendert
            .iter()
            .filter(|k| self.schritte.contains_key(*k))
            .cloned()
            .collect();
        loop {
            let mut neu = false;
            for (k, s) in &self.schritte {
                if out.contains(k) {
                    continue;
                }
                let betroffen = s.eingaben.iter().any(|e| {
                    geaendert.contains(e)
                        || e.rsplit_once('.').is_some_and(|(step, _)| {
                            !self.eingaben.contains_key(e) && out.contains(step)
                        })
                });
                if betroffen {
                    out.insert(k.clone());
                    neu = true;
                }
            }
            if !neu {
                return out;
            }
        }
    }
}

/// Werte eines Schritts mit Einheitenprüfung beim Lesen.
pub(crate) struct Werte<'a>(pub(crate) &'a BTreeMap<String, Eingabe>);
impl Werte<'_> {
    pub fn get(&self, key: &str, einheit: &str) -> R<f64> {
        let e = self
            .0
            .get(key)
            .ok_or_else(|| format!("Eingabe {key} fehlt."))?;
        if e.einheit != einheit {
            return Err(format!(
                "{key} in {einheit} erwartet, {} erhalten.",
                e.einheit
            ));
        }
        Ok(e.wert)
    }
    pub fn optional(&self, key: &str, einheit: &str) -> R<Option<f64>> {
        if self.0.contains_key(key) {
            self.get(key, einheit).map(Some)
        } else {
            Ok(None)
        }
    }
    /// Schlüssel in fester Reihenfolge. Rechenverfahren summieren in dieser
    /// Reihenfolge, damit eine Wiederholung bitgleich ausfällt.
    pub fn schluessel(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// Rohergebnis eines Verfahrens. Werte ohne Einheit, die Einheit legt der Schritt fest.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ausgabe {
    pub werte: BTreeMap<String, f64>,
    pub zwischenwerte: BTreeMap<String, (f64, String)>,
    pub warnungen: Vec<String>,
}
impl Ausgabe {
    pub fn wert(&mut self, name: &str, v: f64) -> &mut Self {
        self.werte.insert(name.into(), v);
        self
    }
    pub fn zwischenwert(&mut self, name: &str, v: f64, einheit: &str) -> &mut Self {
        self.zwischenwerte.insert(name.into(), (v, einheit.into()));
        self
    }
    pub fn warnung(&mut self, text: impl Into<String>) -> &mut Self {
        self.warnungen.push(text.into());
        self
    }
}

pub(crate) type Rechnung = fn(&Werte) -> R<Ausgabe>;

/// Registrierte Verfahrensversion. Für reproduzierbare Altläufe bleiben
/// frühere Versionen registriert, solange ihre Läufe gelten sollen.
#[derive(Clone, Copy)]
pub(crate) struct Verfahren {
    pub name: &'static str,
    pub version: u32,
    pub rechne: Rechnung,
}
pub(crate) fn finde<'a>(liste: &'a [Verfahren], m: &Methode) -> R<&'a Verfahren> {
    liste
        .iter()
        .find(|v| v.name == m.name && v.version == m.version)
        .ok_or_else(|| {
            format!(
                "Verfahren {} in Version {} ist nicht verfügbar.",
                m.name, m.version
            )
        })
}

/// Wer handelt. Eine Freigabe kann nur eine Person erteilen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Akteur {
    Person { name: String },
    Agent { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freigabe {
    pub person: String,
    pub datum: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vermerk: String,
}
