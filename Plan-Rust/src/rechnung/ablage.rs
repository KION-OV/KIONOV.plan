//! RECH-01. Je Fach ein Stand und ein von der Rücknahme unabhängiges
//! Laufarchiv im Projektkopf. Nur die aktive Auswahl gehört ins Journal.
use super::*;
use crate::detail::Book;
use serde_json::Value;
use std::sync::Arc;

const VERSION: u32 = 1;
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
        let f = Fassung::<T>::deserialize(v).map_err(|_| FEHLER)?;
        if f.version != VERSION || f.pruefwert != pruefsumme(&(VERSION, projekt, fach, &f.daten)) {
            return Err(FEHLER.into());
        }
        Ok(Some(f.daten))
    }
    fn setzen(&mut self, projekt: &str, fach: &str, daten: impl Serialize) -> R<()> {
        let f = Fassung {
            version: VERSION,
            pruefwert: pruefsumme(&(VERSION, projekt, fach, &daten)),
            daten,
        };
        let v = serde_json::to_value(f).map_err(|e| e.to_string())?;
        if self.0.get(fach) != Some(&v) {
            Arc::make_mut(&mut self.0).insert(fach.into(), v);
        }
        Ok(())
    }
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
        let archiv: Vec<Lauf> = b.rechenarchiv.lesen(projekt, fach)?.unwrap_or_default();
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
        let index: BTreeMap<_, _> = self.archiv.iter().map(|l| (&l.id, l)).collect();
        for mut l in alt.archiv {
            let neu = index.get(&l.id).ok_or(FEHLER)?;
            if l.freigabe.is_none() {
                l.freigabe = neu.freigabe.clone();
            }
            if &l != *neu {
                return Err(FEHLER.into());
            }
        }
        let mut probe = b.clone();
        self.auswahl_sichern(&mut probe, fach)?;
        probe.rechenarchiv.setzen(&b.meta.uid, fach, &self.archiv)?;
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
        stand.archiv.push(self.clone());
        b.rechenarchiv.setzen(&b.meta.uid, fach, &stand.archiv)?;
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
