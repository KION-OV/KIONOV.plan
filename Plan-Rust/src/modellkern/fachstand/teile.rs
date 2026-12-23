//! Zerlegt das geprüfte Modellbild in einzeln zuordenbare Teile. Ein
//! Arbeitsstand ist die Menge der Teile, die vom freigegebenen Stand abweichen.
use super::super::{
    abbild::{Image, Row},
    Book, Doc, Result,
};
use crate::fachmodelle::{self, Fachmodell};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Einträge des Projektkopfs außerhalb von `Book`: Zeichenreihenfolge und
/// Kennungen. Das Zeichen kommt in keinem Feldnamen vor.
const KOPF: char = '#';
const GESCHOSSE: &str = "house";

pub(super) fn json(v: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| format!("Fachdaten konnten nicht geschrieben werden. {e}"))
}
fn lies<T: DeserializeOwned>(b: &[u8]) -> Result<T> {
    serde_json::from_slice(b).map_err(|e| format!("Unlesbare Fachdaten in der Projektdatei. {e}"))
}
pub(super) fn hash(marke: &str, teile: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    h.update(b"KIONOV.plan/3/");
    h.update(marke.as_bytes());
    h.update([0u8]);
    for t in teile {
        h.update((t.len() as u64).to_le_bytes());
        h.update(t);
    }
    format!("{:x}", h.finalize())
}
/// Unterscheidet auch einen fehlenden von einem leeren Wert.
pub(super) fn pruefwert(wert: Option<&[u8]>) -> String {
    match wert {
        Some(w) => hash("wert", &[w]),
        None => hash("fehlt", &[]),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Art {
    Feld,
    Objekt,
}
impl Art {
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Feld => "feld",
            Self::Objekt => "objekt",
        }
    }
    pub fn aus_kennung(text: &str) -> Option<Self> {
        [Self::Feld, Self::Objekt]
            .into_iter()
            .find(|a| a.kennung() == text)
    }
}
pub(super) type Schluessel = (Art, String);
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Eintrag {
    /// Prüfwert des freigegebenen Werts, auf dem die Änderung beruht.
    pub basis: String,
    /// `None` entfernt den Teil.
    pub wert: Option<Vec<u8>>,
}
pub(super) type Entwurf = BTreeMap<Schluessel, Eintrag>;

pub(super) fn entwurf_pruefwert(e: &Entwurf) -> String {
    let mut h = Sha256::new();
    h.update(b"KIONOV.plan/3/entwurf\0");
    for ((art, name), wert) in e {
        for teil in [
            art.kennung(),
            name.as_str(),
            wert.basis.as_str(),
            pruefwert(wert.wert.as_deref()).as_str(),
        ] {
            h.update((teil.len() as u64).to_le_bytes());
            h.update(teil.as_bytes());
        }
    }
    format!("{:x}", h.finalize())
}
/// Lesbarer Name für Meldungen.
pub(super) fn titel(k: &Schluessel) -> String {
    match (k.0, k.1.as_str()) {
        (Art::Objekt, t) => format!("Bauteil {t}"),
        (Art::Feld, "network") => "Leitungsnetz".into(),
        (Art::Feld, "tragwerk") => "Stützen und Träger".into(),
        (Art::Feld, "agent") => "Gespräch mit dem Agenten".into(),
        (Art::Feld, "detailauftraege") => "Detailaufträge".into(),
        (Art::Feld, GESCHOSSE) => "Geschosse".into(),
        (Art::Feld, "#levels") => "Zeichenreihenfolge".into(),
        (Art::Feld, "#other") => "Kennungen".into(),
        (Art::Feld, name) => name.into(),
    }
}

pub(super) enum Eigner {
    Fach(Fachmodell),
    Begleitend,
}
/// Ausnahmen von der festen Zuordnung. Beim Einrichten bleiben vorhandene
/// Fachdaten so lange bei der Architektur, bis sie übergeben werden.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Zuordnung(pub BTreeMap<String, Fachmodell>);
impl Zuordnung {
    pub fn feld(&self, name: &str) -> Eigner {
        if name.starts_with(KOPF) {
            return Eigner::Fach(Fachmodell::Architektur);
        }
        if fachmodelle::begleitend(name) {
            return Eigner::Begleitend;
        }
        Eigner::Fach(
            self.0
                .get(name)
                .copied()
                .unwrap_or_else(|| fachmodelle::fuer_feld(name)),
        )
    }
    pub fn eigner(&self, k: &Schluessel) -> Eigner {
        match k.0 {
            // Alle Zeichnungsobjekte teilen sich eine Nummernfolge.
            Art::Objekt => Eigner::Fach(Fachmodell::Architektur),
            Art::Feld => self.feld(&k.1),
        }
    }
}

pub(super) struct Stand {
    pub felder: BTreeMap<String, Vec<u8>>,
    pub zeilen: BTreeMap<String, Row>,
}
fn zeile(r: &Row) -> Result<Vec<u8>> {
    let inhalt = std::str::from_utf8(&r.payload).map_err(|e| e.to_string())?;
    json(&(r.floor, r.local, &r.class, &r.host, inhalt))
}
fn aus_zeile(b: &[u8]) -> Result<Row> {
    let (floor, local, class, host, inhalt): (u32, u32, String, Option<String>, String) = lies(b)?;
    Ok(Row {
        floor,
        local,
        class,
        host,
        payload: inhalt.into_bytes(),
    })
}
fn geschosse(b: &[u8]) -> Result<Map<String, Value>> {
    lies(b)
}
/// Das gewählte Geschoss ist eine Ansicht und keine fachliche Änderung.
pub(super) fn nur_ansicht(a: Option<&[u8]>, b: Option<&[u8]>) -> Result<bool> {
    let (Some(a), Some(b)) = (a, b) else {
        return Ok(false);
    };
    let (mut a, mut b) = (geschosse(a)?, geschosse(b)?);
    a.remove("active");
    b.remove("active");
    Ok(a == b)
}
impl Stand {
    pub fn aus(bild: Image) -> Result<Self> {
        let wurzel: Map<String, Value> = lies(&bild.project)?;
        let mut felder = BTreeMap::new();
        for (name, wert) in wurzel {
            if name == "book" {
                let Value::Object(buch) = wert else {
                    return Err("Der Projektkopf ist beschädigt.".into());
                };
                for (feld, w) in buch {
                    felder.insert(feld, json(&w)?);
                }
            } else {
                felder.insert(format!("{KOPF}{name}"), json(&wert)?);
            }
        }
        Ok(Self {
            felder,
            zeilen: bild.rows,
        })
    }
    pub fn bild(self) -> Result<Image> {
        let mut buch = Map::new();
        let mut wurzel = Map::new();
        for (name, w) in &self.felder {
            let wert: Value = lies(w)?;
            match name.strip_prefix(KOPF) {
                Some(kopf) => wurzel.insert(kopf.into(), wert),
                None => buch.insert(name.clone(), wert),
            };
        }
        wurzel.insert("book".into(), Value::Object(buch));
        let mut alles = Value::Object(wurzel);
        alles.sort_all_objects();
        Ok(Image {
            project: json(&alles)?,
            rows: self.zeilen,
        })
    }
    pub fn wert(&self, k: &Schluessel) -> Result<Option<Vec<u8>>> {
        match k.0 {
            Art::Feld => Ok(self.felder.get(&k.1).cloned()),
            Art::Objekt => self.zeilen.get(&k.1).map(zeile).transpose(),
        }
    }
    /// Alle Teile, die in `neu` anders sind, mit ihrem neuen Wert.
    pub fn unterschiede(&self, neu: &Self) -> Result<BTreeMap<Schluessel, Option<Vec<u8>>>> {
        let mut out = BTreeMap::new();
        for (k, w) in &neu.felder {
            if self.felder.get(k) != Some(w) {
                out.insert((Art::Feld, k.clone()), Some(w.clone()));
            }
        }
        for k in self.felder.keys().filter(|k| !neu.felder.contains_key(*k)) {
            out.insert((Art::Feld, k.clone()), None);
        }
        for (k, r) in &neu.zeilen {
            if self.zeilen.get(k) != Some(r) {
                out.insert((Art::Objekt, k.clone()), Some(zeile(r)?));
            }
        }
        for k in self.zeilen.keys().filter(|k| !neu.zeilen.contains_key(*k)) {
            out.insert((Art::Objekt, k.clone()), None);
        }
        Ok(out)
    }
    pub fn mit(&self, entwurf: &Entwurf) -> Result<Self> {
        let mut out = Self {
            felder: self.felder.clone(),
            zeilen: self.zeilen.clone(),
        };
        for ((art, name), e) in entwurf {
            match (art, &e.wert) {
                (Art::Feld, Some(w)) => {
                    out.felder.insert(name.clone(), w.clone());
                }
                (Art::Feld, None) => {
                    out.felder.remove(name);
                }
                (Art::Objekt, Some(w)) => {
                    out.zeilen.insert(name.clone(), aus_zeile(w)?);
                }
                (Art::Objekt, None) => {
                    out.zeilen.remove(name);
                }
            }
        }
        Ok(out)
    }
    /// Vollständige fachliche Prüfung wie beim Öffnen einer Projektdatei.
    pub fn modell(self) -> Result<(Doc, Book)> {
        self.bild()?.restore()
    }
    /// Prüfwert über alles, was zu diesem Fachmodell gehört.
    pub fn abschnitt(&self, z: &Zuordnung, fach: Fachmodell) -> Result<String> {
        let mut h = Sha256::new();
        h.update(b"KIONOV.plan/3/abschnitt\0");
        let mut feed = |b: &[u8]| {
            h.update((b.len() as u64).to_le_bytes());
            h.update(b);
        };
        feed(fach.kennung().as_bytes());
        for (name, w) in &self.felder {
            if matches!(z.feld(name), Eigner::Fach(f) if f == fach) {
                feed(name.as_bytes());
                feed(w);
            }
        }
        if fach == Fachmodell::Architektur {
            for (token, r) in &self.zeilen {
                feed(token.as_bytes());
                feed(&zeile(r)?);
            }
        }
        Ok(format!("{:x}", h.finalize()))
    }
    pub fn ansicht_angleichen(&mut self, basis: &Self) -> Result<()> {
        let (Some(alt), Some(neu)) = (basis.felder.get(GESCHOSSE), self.felder.get_mut(GESCHOSSE))
        else {
            return Ok(());
        };
        if alt != neu && nur_ansicht(Some(alt.as_slice()), Some(neu.as_slice()))? {
            neu.clone_from(alt);
        } else if alt != neu {
            let mut h = geschosse(neu)?;
            if let Some(aktiv) = geschosse(alt)?.remove("active") {
                h.insert("active".into(), aktiv);
            }
            let mut h = Value::Object(h);
            h.sort_all_objects();
            *neu = json(&h)?;
        }
        Ok(())
    }
}
/// Belegte Felder, die ein anderes Fachmodell als die Architektur führen würde.
pub(super) fn altbestand(stand: &Stand) -> Result<Zuordnung> {
    let leer: Map<String, Value> = lies(&json(&Book::default())?)?;
    let mut out = Zuordnung::default();
    for (name, w) in &stand.felder {
        if name.starts_with(KOPF)
            || fachmodelle::begleitend(name)
            || fachmodelle::fuer_feld(name) == Fachmodell::Architektur
        {
            continue;
        }
        let wert: Value = lies(w)?;
        if leer.get(name) != Some(&wert) {
            out.0.insert(name.clone(), Fachmodell::Architektur);
        }
    }
    Ok(out)
}
