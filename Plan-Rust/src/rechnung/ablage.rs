//! RECH-01. Je Fach ein Stand und ein von der Rücknahme unabhängiges
//! Laufarchiv im Projektkopf. Nur die aktive Auswahl gehört ins Journal.
use super::*;
use crate::detail::Book;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;

const VERSION: u32 = 1;
const BLOCKARCHIV: u32 = 2;
const PACKEN_AB: usize = 256 * 1024;
// Zusätzlich zum Limit des Projektkopfs die Expansion aller Blöcke
// eines Facharchivs begrenzen, bevor der erste Lauf entpackt wird.
const MAX_ENTPACKT: usize = 512 * 1024 * 1024;
const FEHLER: &str = "Rechenstand unbekannt, unvollständig oder projektfremd. Daten bleiben erhalten. Freigabe und Überschreiben gesperrt.";

/// Auch unbekannte Fachversionen unverändert mitführen. Kopien des Buches
/// teilen die unveränderlichen Daten, insbesondere die historischen Läufe.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ablage(Arc<BTreeMap<String, Value>>);

impl Serialize for Ablage {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de> Deserialize<'de> for Ablage {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        BTreeMap::deserialize(d).map(|v| Self(Arc::new(v)))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fassung<T> {
    version: u32,
    daten: T,
    pruefwert: String,
}

impl Ablage {
    pub fn leer(&self) -> bool {
        self.0.is_empty()
    }
    pub fn enthaelt(&self, fach: &str) -> bool {
        self.0.contains_key(fach)
    }
    fn lesen<T: serde::de::DeserializeOwned + Serialize>(
        &self,
        projekt: &str,
        fach: &str,
    ) -> R<Option<T>> {
        let Some(v) = self.0.get(fach) else {
            return Ok(None);
        };
        if v.get("version").and_then(Value::as_u64) != Some(VERSION.into()) {
            return Err(FEHLER.into());
        }
        let f = Fassung::<T>::deserialize(v).map_err(|_| FEHLER)?;
        if f.pruefwert != pruefsumme(&(VERSION, projekt, fach, &f.daten)) {
            return Err(FEHLER.into());
        }
        Ok(Some(f.daten))
    }
    /// Version 2 bindet Reihenfolge, Projekt und Fach an den gespeicherten
    /// Inhalt. Die Laufkennungen gelten weiterhin für die Rohdaten.
    fn archiv_lesen(&self, projekt: &str, fach: &str) -> R<Vec<Lauf>> {
        let Some(v) = self.0.get(fach) else {
            return Ok(Vec::new());
        };
        if v.get("version").and_then(Value::as_u64) != Some(BLOCKARCHIV.into()) {
            return Ok(self.lesen(projekt, fach)?.unwrap_or_default());
        }
        let daten = v.get("daten").and_then(Value::as_array).ok_or(FEHLER)?;
        if v.as_object().is_none_or(|o| o.len() != 3)
            || v.get("pruefwert").and_then(Value::as_str)
                != Some(&blockpruefwert(projekt, fach, daten)?)
        {
            return Err(FEHLER.into());
        }
        budget(daten)?;
        daten.iter().map(lauf_lesen).collect()
    }

    /// Nur mit dem zuvor geprüften alten Archiv aufrufen. Ein neuer Lauf
    /// oder eine nachgetragene Freigabe erfordert nur einen neuen Block.
    fn archiv_sichern(&mut self, projekt: &str, fach: &str, alt: &[Lauf], neu: &[Lauf]) -> R<()> {
        let bisher = self
            .0
            .get(fach)
            .filter(|v| v["version"] == BLOCKARCHIV)
            .and_then(|v| v["daten"].as_array());
        if bisher.is_some() && alt == neu {
            return Ok(());
        }
        let mut daten = Vec::with_capacity(neu.len());
        for (i, lauf) in neu.iter().enumerate() {
            if let Some(bloecke) = bisher {
                if alt.get(i) == Some(lauf) {
                    daten.push(bloecke[i].clone());
                    continue;
                }
            }
            let roh = serde_json::to_vec(lauf).map_err(|e| e.to_string())?;
            if roh.len() >= PACKEN_AB {
                daten.push(lauf_packen(&roh, kompakt::MAX)?);
            } else {
                let mut wert: Value = serde_json::from_slice(&roh).map_err(|e| e.to_string())?;
                wert.sort_all_objects();
                daten.push(wert);
            }
        }
        let (version, pruefwert) = if daten
            .iter()
            .any(|v| v.is_string() || v.get("teile").is_some())
        {
            budget(&daten)?;
            (BLOCKARCHIV, blockpruefwert(projekt, fach, &daten)?)
        } else {
            // Der alte Prüfwert bezieht sich auf den typisierten Lauf.
            (VERSION, pruefsumme(&(VERSION, projekt, fach, neu)))
        };
        let mut v = serde_json::Map::new();
        v.insert("version".into(), version.into());
        v.insert("daten".into(), Value::Array(daten));
        v.insert("pruefwert".into(), Value::String(pruefwert));
        self.eintragen(fach, Value::Object(v));
        Ok(())
    }

    fn setzen(&mut self, projekt: &str, fach: &str, daten: impl Serialize) -> R<()> {
        let f = Fassung {
            version: VERSION,
            pruefwert: pruefsumme(&(VERSION, projekt, fach, &daten)),
            daten,
        };
        let v = serde_json::to_value(f).map_err(|e| e.to_string())?;
        self.eintragen(fach, v);
        Ok(())
    }
    fn eintragen(&mut self, fach: &str, v: Value) {
        if self.0.get(fach) != Some(&v) {
            Arc::make_mut(&mut self.0).insert(fach.into(), v);
        }
    }
}

fn blockpruefwert(projekt: &str, fach: &str, daten: &[Value]) -> R<String> {
    let mut h = Sha256::new();
    serde_json::to_writer(&mut h, &(BLOCKARCHIV, projekt, fach, daten))
        .map_err(|e| e.to_string())?;
    Ok(format!("{:x}", h.finalize()))
}

// Große Läufe sind ein Block oder eine Folge von Blöcken über den
// JSON-Bytes. Der innere Prüfwert bindet alle Teile an genau einen Lauf.
fn lauf_packen(roh: &[u8], teilgroesse: usize) -> R<Value> {
    if roh.len() > MAX_ENTPACKT {
        return Err("Rechenlauf überschreitet das Archivbudget.".into());
    }
    if roh.len() <= teilgroesse {
        return kompakt::packen(roh).map(Value::String);
    }
    let teile = roh
        .chunks(teilgroesse)
        .map(|teil| kompakt::packen(teil).map(Value::String))
        .collect::<R<Vec<_>>>()?;
    let mut v = serde_json::Map::new();
    v.insert(
        "inhalt".into(),
        Value::String(format!("{:x}", Sha256::digest(roh))),
    );
    v.insert("teile".into(), Value::Array(teile));
    Ok(Value::Object(v))
}

fn budget(daten: &[Value]) -> R<()> {
    let mut rest = MAX_ENTPACKT;
    for wert in daten {
        let teile = match wert.get("teile") {
            Some(v) => v.as_array().ok_or(FEHLER)?.as_slice(),
            None if wert.is_string() => std::slice::from_ref(wert),
            None => continue,
        };
        for block in teile {
            let n = kompakt::rohgroesse(block.as_str().ok_or(FEHLER)?)?;
            if n == 0 {
                return Err(FEHLER.into());
            }
            rest = rest
                .checked_sub(n)
                .ok_or("Das Facharchiv umfasst mehr als 512 MiB gepackte Rohdaten.")?;
        }
    }
    Ok(())
}

fn lauf_lesen(wert: &Value) -> R<Lauf> {
    let roh = if let Some(block) = wert.as_str() {
        kompakt::entpacken(block)?
    } else if let Some(teile) = wert.get("teile") {
        let teile = teile.as_array().ok_or(FEHLER)?;
        let hash = wert.get("inhalt").and_then(Value::as_str).ok_or(FEHLER)?;
        if wert.as_object().is_none_or(|o| o.len() != 2) || teile.len() < 2 {
            return Err(FEHLER.into());
        }
        let mut roh = Vec::new();
        for teil in teile {
            let bytes = kompakt::entpacken(teil.as_str().ok_or(FEHLER)?)?;
            if bytes.is_empty() || bytes.len() > MAX_ENTPACKT - roh.len() {
                return Err(FEHLER.into());
            }
            roh.extend_from_slice(&bytes);
        }
        if format!("{:x}", Sha256::digest(&roh)) != hash {
            return Err(FEHLER.into());
        }
        roh
    } else {
        return Lauf::deserialize(wert).map_err(|_| FEHLER.into());
    };
    serde_json::from_slice(&roh).map_err(|_| FEHLER.into())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Auswahl {
    modell: Rechenmodell,
    ergebnisse: BTreeMap<String, (Zustand, Option<String>)>,
}

impl Rechenstand {
    /// Vor der Benutzung immer mit dem aktuellen Fachmodell abgleichen.
    /// Nach Rücknahme der ersten Berechnung kann nur das Archiv vorliegen.
    pub(crate) fn aus_projekt(b: &Book, fach: &str) -> R<Self> {
        let projekt = &b.meta.uid;
        let archiv = b.rechenarchiv.archiv_lesen(projekt, fach)?;
        let mut index = BTreeMap::new();
        for l in &archiv {
            if index.insert(&l.id, l).is_some()
                || l.fachmodell
                    .as_ref()
                    .is_none_or(|h| h.objekt != *projekt || !text_ok(&h.stand, 192))
                || l.freigabe.as_ref().is_some_and(|f| {
                    !text_ok(&f.person, 96)
                        || !crate::ausgabe::date_ok(&f.datum)
                        || !text_ok(&f.vermerk, 240)
                })
            {
                return Err(FEHLER.into());
            }
        }
        let mut stand = Self::default();
        if let Some(a) = b.rechenstaende.lesen::<Auswahl>(projekt, fach)? {
            if a.modell
                .fachmodell
                .as_ref()
                .is_none_or(|h| h.objekt != *projekt)
                || !a.modell.schritte.keys().eq(a.ergebnisse.keys())
            {
                return Err(FEHLER.into());
            }
            stand.modell = a.modell;
            for (k, (zustand, id)) in a.ergebnisse {
                let lauf = id
                    .map(|id| index.get(&id).map(|l| (*l).clone()).ok_or(FEHLER))
                    .transpose()?;
                stand.ergebnisse.insert(k, Ergebnis { zustand, lauf });
            }
        }
        stand.archiv = archiv;
        stand.pruefe().map_err(|_| FEHLER)?;
        Ok(stand)
    }

    /// Nur die Auswahl ändern, wenn die Zeichnung einen Lauf entwertet.
    pub(crate) fn auswahl_sichern(&self, b: &mut Book, fach: &str) -> R<()> {
        let auswahl = Auswahl {
            modell: self.modell.clone(),
            ergebnisse: self
                .ergebnisse
                .iter()
                .map(|(k, e)| {
                    (
                        k.clone(),
                        (e.zustand.clone(), e.lauf.as_ref().map(|l| l.id.clone())),
                    )
                })
                .collect(),
        };
        b.rechenstaende.setzen(&b.meta.uid, fach, auswahl)
    }

    /// Die vorhandene Projekttransaktion übernimmt beide Teile zusammen.
    /// Die Rückprüfung bindet auch die vollständige Abhängigkeitskette.
    pub(crate) fn ins_projekt(&self, b: &mut Book, fach: &str) -> R<()> {
        let alt = Self::aus_projekt(b, fach)?;
        // Kein bereits protokollierter Lauf darf verschwinden oder eine
        // andere Freigabe erhalten, auch nach einem verzweigten Verlauf.
        for (i, l) in alt.archiv.iter().enumerate() {
            let neu = self.archiv.get(i).ok_or(FEHLER)?;
            if !l.gleiche_rechnung(neu)
                || l.fachmodell != neu.fachmodell
                || (l.freigabe.is_some() && l.freigabe != neu.freigabe)
            {
                return Err(FEHLER.into());
            }
        }
        let mut probe = b.clone();
        // Ein übergebener Fachlauf kann ausschließlich als Beleg vorliegen.
        // Bei der Verdichtung in diesem Fall keine leere Auswahl anlegen.
        if b.rechenstaende.enthaelt(fach) || self.modell != Rechenmodell::default() {
            self.auswahl_sichern(&mut probe, fach)?;
        }
        probe
            .rechenarchiv
            .archiv_sichern(&b.meta.uid, fach, &alt.archiv, &self.archiv)?;
        drop(alt);
        if Self::aus_projekt(&probe, fach)? != *self {
            return Err(FEHLER.into());
        }
        b.rechenstaende = probe.rechenstaende;
        b.rechenarchiv = probe.rechenarchiv;
        Ok(())
    }
}

impl Lauf {
    /// Einen fertigen Fachlauf ohne neue Rechnung oder Freigabe protokollieren.
    /// Bei einer Bauteiländerung entscheidet der Verbraucher über die Geltung.
    /// Der Archivzugang allein erzeugt daher kein aktives Ergebnis.
    pub(crate) fn archivieren(&self, b: &mut Book, fach: &str) -> R<bool> {
        self.pruefe()?;
        if !text_ok(fach, 96)
            || self.freigabe.is_some()
            || self.eingaben.is_empty()
            || self.werte.is_empty()
            || !text_ok(&self.schritt, 96)
            || !text_ok(&self.methode.name, 96)
            || !text_ok(&self.regel.regelwerk, 192)
            || !text_ok(&self.regel.stand, 64)
            || !text_ok(&self.programmversion, 192)
            || self
                .fachmodell
                .as_ref()
                .is_none_or(|h| h.objekt != b.meta.uid || !text_ok(&h.stand, 192))
        {
            return Err(
                "Nur belegte Fachläufe dieses Projekts ohne mitgelieferte Freigabe übernehmen."
                    .into(),
            );
        }
        let mut stand = Rechenstand::aus_projekt(b, fach)?;
        if let Some(alt) = stand.archiv.iter().find(|l| l.id == self.id) {
            if alt.gleiche_rechnung(self) {
                return Ok(false);
            }
            return Err("Die Laufkennung ist bereits mit einem anderen Beleg verknüpft.".into());
        }
        let n = stand.archiv.len();
        stand.archiv.push(self.clone());
        b.rechenarchiv
            .archiv_sichern(&b.meta.uid, fach, &stand.archiv[..n], &stand.archiv)?;
        Ok(true)
    }
}

impl crate::app::Plan {
    /// Wie bei STR-13 ist ein Protokolleintrag kein Bearbeitungsschritt.
    pub(crate) fn fachlauf_archivieren(&mut self, fach: &str, lauf: &Lauf) -> R<bool> {
        if self.proposal.is_some() {
            return Err("Bitte zuerst den Zeichnungsvorschlag abschließen.".into());
        }
        let neu = lauf.archivieren(&mut self.book, fach)?;
        if neu {
            self.status_dirty.set(None);
        }
        Ok(neu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archivbudget_vor_dem_entpacken() {
        // Nur die Längenfelder prüfen, keine großen Testdaten anlegen.
        let kopf = |n: usize| format!("KPLAN-Z1:{n}:{}:", "0".repeat(64));
        let teile = serde_json::json!({"teile": [kopf(kompakt::MAX), kopf(kompakt::MAX)]});
        assert!(budget(std::slice::from_ref(&teile)).is_ok());
        assert!(budget(&[teile, Value::String(kopf(1))]).is_err());
    }

    #[test]
    fn blockarchiv_mit_freigabe_und_geordneter_teilung() {
        let mut b = Book::default();
        let mut m = Rechenmodell {
            fachmodell: Some(Herkunft {
                objekt: b.meta.uid.clone(),
                stand: "Probe A".into(),
            }),
            ..Default::default()
        };
        m.eingabe(
            "mass",
            Eingabe::neu(Art::Geometrie, 2.1, "m", "item/1", "A"),
        );
        m.schritt(
            "probe",
            ("Messwert", 1),
            ("Softwareprobe", "1"),
            vec!["mass".into()],
            &[("mass", "m")],
        );
        let mut s = Rechenstand::default();
        s.uebernehme(m).unwrap();
        s.rechne(&[Verfahren {
            name: "Messwert",
            version: 1,
            rechne: |w| {
                let mut a = Ausgabe::default();
                a.wert("mass", w.get("mass", "m")?)
                    .warnung("Probe".repeat(PACKEN_AB / 5));
                Ok(a)
            },
        }])
        .unwrap();
        s.ins_projekt(&mut b, "probe").unwrap();
        let zuvor = b.clone();
        let id = s.archiv[0].id.clone();
        s.freigeben(
            "probe",
            &Akteur::Person {
                name: "Prüfperson (fiktiv)".into(),
            },
            "2027-01-01",
            "Nur Softwareprobe",
        )
        .unwrap();
        s.ins_projekt(&mut b, "probe").unwrap();
        let bytes = serde_json::to_vec(&b.rechenarchiv).unwrap();
        assert!(bytes.len() < PACKEN_AB);
        b.rechenarchiv = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(s, Rechenstand::aus_projekt(&b, "probe").unwrap());
        assert_eq!(id, s.archiv[0].id);
        assert!(Rechenstand::aus_projekt(&zuvor, "probe").unwrap().archiv[0]
            .freigabe
            .is_none());

        // Gleicher Weg wie beim großen Gebäudelauf, nur mit kleinen Teilen.
        let roh = serde_json::to_vec(&s.archiv[0]).unwrap();
        let mut paket = lauf_packen(&roh, 64 * 1024).unwrap();
        assert_eq!(lauf_lesen(&paket).unwrap(), s.archiv[0]);
        paket["teile"].as_array_mut().unwrap().swap(0, 1);
        assert!(lauf_lesen(&paket).is_err());
        paket["teile"].as_array_mut().unwrap().swap(0, 1);
        paket["teile"].as_array_mut().unwrap().pop();
        assert!(lauf_lesen(&paket).is_err());
    }
}
