//! STR-14 / RECH-01. Aktives Ergebnis eines gespeicherten Gebäudelaufs.
//! Das vollständige Laufprotokoll bleibt unabhängig im gemeinsamen Archiv.
//! Im aktiven Ergebnis stehen Knotenwege und Schalenkräfte bereits feldweise.
//! Für große Läufe speichern wir diese Werte hier nur einmal. Die Zuordnung
//! wird aus denselben Koordinaten und Einheiten verlustfrei wiederhergestellt.
use super::{beleg, Ergebnis, R};
use crate::rechnung::kompakt;
use serde::{
    de::{self, value::MapAccessDeserializer, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize, Serializer,
};
use std::sync::Arc;

const VERSION: u8 = 1;
const KOMPAKT_AB: usize = 8192;
const FEHLER: &str = "Der gesicherte Gebäudelauf ist unvollständig oder widersprüchlich.";
// Die zusätzlich aufgebauten Schlüssel sind nicht Bestandteil des zlib-Blocks.
// Auch ihre Anzahl und ihre Länge zusammen begrenzen. Nie eine ungeprüfte
// Größenangabe aus dem Projekt für eine Vorabreservierung verwenden.
const MAX_TABELLE: usize = 512 * 1024 * 1024;
const MAX_WERTE: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct Gespeichert(Arc<Ablage>);
struct Ablage {
    lauf: Arc<Ergebnis>,
    block: Option<String>,
}

impl std::ops::Deref for Gespeichert {
    type Target = Ergebnis;
    fn deref(&self) -> &Ergebnis {
        &self.0.lauf
    }
}
impl PartialEq for Gespeichert {
    fn eq(&self, rhs: &Self) -> bool {
        Arc::ptr_eq(&self.0, &rhs.0) || self.0.lauf == rhs.0.lauf
    }
}
impl std::fmt::Debug for Gespeichert {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gespeichert")
            .field("id", &self.protokoll.id)
            .field("werte", &self.protokoll.werte.len())
            .finish()
    }
}

impl Gespeichert {
    fn aus(e: Ergebnis, block: Option<String>) -> Self {
        Self(Arc::new(Ablage {
            lauf: Arc::new(e),
            block,
        }))
    }

    /// Nur beim ausdrücklichen Ablegen komprimieren. Beim Kopieren, Speichern
    /// und Vergleichen desselben Buchs bleibt der fertige Block unverändert.
    pub(super) fn neu(mut e: Ergebnis) -> R<Self> {
        if e.protokoll.werte.len() < KOMPAKT_AB {
            return Ok(Self::aus(e, None));
        }
        let mut ausgelagert = Vec::new();
        let werte = &mut e.protokoll.werte;
        let mut budget = MAX_TABELLE;
        // Auch bei mehrfach vorkommenden Koordinaten oder eigenen Werten
        // muss das frühere Protokoll exakt erhalten bleiben. Dann den ganzen
        // Wertbestand im Block sichern.
        let mut vollstaendig = true;
        'fall: for f in &e.faelle {
            if f.wege_mm.len() != e.netz.punkte.len() {
                return Err(FEHLER.into());
            }
            for (key, v, u) in beleg::knotenwerte_v1(&e.netz, f).chain(beleg::schalenwerte_v1(f)) {
                if ausgelagert.len() == MAX_WERTE || !platz(&mut budget, &key) {
                    return Err("Die Wertetabelle des Gebäudelaufs ist zu groß.".into());
                }
                let Some(eintrag) = werte.remove_entry(&key) else {
                    vollstaendig = false;
                    break 'fall;
                };
                let (wert, einheit) = &eintrag.1;
                let gleich = wert.to_bits() == v.to_bits() && einheit == u;
                ausgelagert.push(eintrag);
                if !gleich {
                    vollstaendig = false;
                    break 'fall;
                }
            }
        }
        if !vollstaendig {
            e.protokoll.werte.extend(ausgelagert.drain(..));
        }
        let roh =
            serde_json::to_vec(&(VERSION, ausgelagert.len(), &e)).map_err(|e| e.to_string())?;
        let block = kompakt::packen(&roh)?;
        e.protokoll.werte.extend(ausgelagert);
        Ok(Self::aus(e, Some(block)))
    }

    pub(super) fn aktiv(&self) -> Arc<Ergebnis> {
        self.0.lauf.clone()
    }

    fn lesen(block: String) -> R<Self> {
        let roh = kompakt::entpacken(&block)?;
        let (version, mut rest, mut e): (u8, usize, Ergebnis) =
            serde_json::from_slice(&roh).map_err(|_| FEHLER)?;
        drop(roh);
        if version != VERSION || rest > MAX_WERTE {
            return Err(FEHLER.into());
        }
        if rest > 0 {
            let mut budget = MAX_TABELLE;
            for f in &e.faelle {
                if f.wege_mm.len() != e.netz.punkte.len() {
                    return Err(FEHLER.into());
                }
                for (key, v, u) in
                    beleg::knotenwerte_v1(&e.netz, f).chain(beleg::schalenwerte_v1(f))
                {
                    if rest == 0
                        || !platz(&mut budget, &key)
                        || e.protokoll.werte.insert(key, (v, u.into())).is_some()
                    {
                        return Err(FEHLER.into());
                    }
                    rest -= 1;
                }
            }
            if rest != 0 {
                return Err(FEHLER.into());
            }
        }
        // Der ursprüngliche Prüfwert umfasst jeden vollständigen Schlüssel,
        // jede Zahl und jede Einheit. Keine neu berechnete Kennung einsetzen.
        e.protokoll.pruefe()?;
        Ok(Self::aus(e, Some(block)))
    }
}

fn platz(rest: &mut usize, key: &str) -> bool {
    let Some(n) = rest.checked_sub(key.len().saturating_add(32)) else {
        return false;
    };
    *rest = n;
    true
}

impl Serialize for Gespeichert {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match &self.0.block {
            Some(block) => s.serialize_str(block),
            None => self.0.lauf.as_ref().serialize(s),
        }
    }
}

struct GesicherterLauf;
impl<'de> Visitor<'de> for GesicherterLauf {
    type Value = Gespeichert;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Gebäudelauf oder gesicherter Rechenblock")
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Gespeichert, A::Error> {
        // Bestehende Projektdateien bleiben auch nach dem Öffnen lesbar.
        let e = Ergebnis::deserialize(MapAccessDeserializer::new(map))?;
        Ok(Gespeichert::aus(e, None))
    }
    fn visit_string<E: de::Error>(self, block: String) -> Result<Gespeichert, E> {
        Gespeichert::lesen(block).map_err(E::custom)
    }
    fn visit_str<E: de::Error>(self, block: &str) -> Result<Gespeichert, E> {
        self.visit_string(block.to_owned())
    }
}
impl<'de> Deserialize<'de> for Gespeichert {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(GesicherterLauf)
    }
}

/// Optionaler Langlauf an der lokalen, synthetischen Datei aus dem Stand
/// vor der Verdichtung. Fünf gekennzeichnete Kopien prüfen das Speicherformat
/// und die Reihenfolge. Es sind keine fünf weiteren statischen Berechnungen.
#[test]
#[ignore = "benötigt den synthetischen BIM-20-Prüfstand vor der Verdichtung"]
fn rech01_sechs_belege_im_wohnhaus() -> R<()> {
    use crate::{modellkern, rechnung::Rechenstand};
    let ziel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let bestand = ziel.join("RECH-01-BIM20-v1.kplan");
    let alt = std::fs::read(&bestand).map_err(|e| e.to_string())?;
    let (doc, mut buch, _) = modellkern::load(&bestand)?;
    let eingang = buch
        .tragannahmen
        .as_ref()
        .and_then(|a| a.ergebnis.clone())
        .ok_or("Das Beispiel enthält keinen aktiven Gebäudelauf.")?;
    assert!(eingang.0.block.is_none());
    assert_eq!(eingang.protokoll.werte.len(), 171_354);
    let stamm = Rechenstand::aus_projekt(&buch, beleg::FACH)?;
    assert_eq!(stamm.archiv.len(), 1);
    assert!(stamm.archiv[0] == eingang.protokoll);
    drop(stamm);
    let gepackt = Gespeichert::neu((*eingang).clone())?;
    assert!(gepackt.0.block.is_some());
    assert_eq!(eingang, gepackt);
    buch.tragannahmen.as_mut().unwrap().ergebnis = Some(gepackt);
    let mut ids = vec![eingang.protokoll.id.clone()];
    for i in 1..=5 {
        let mut kopie = eingang.protokoll.clone();
        kopie.warnungen.push(format!(
            "Synthetische Speicherprüfung {i} · identische Zahlen aus demselben Lauf."
        ));
        kopie.id = kopie.kennung();
        assert!(kopie.archivieren(&mut buch, beleg::FACH)?);
        ids.push(kopie.id);
    }
    let neu = ziel.join(format!(
        "RECH-01-BIM20-sechs-{}.kplan",
        crate::ausgabe::uid()
    ));
    modellkern::save(&neu, &doc, &buch, None)?;
    let (d, b, _) = modellkern::load(&neu)?;
    assert!(d == doc && b == buch);
    let geladen = b.tragannahmen.as_ref().unwrap().ergebnis.as_ref().unwrap();
    assert!(geladen.0.block.is_some());
    assert_eq!(geladen, &eingang);
    assert!(serde_json::to_vec(&**geladen).unwrap() == serde_json::to_vec(&*eingang).unwrap());
    assert!(b.tragwerksstand.freigaben().is_empty());
    let gelesen = Rechenstand::aus_projekt(&b, beleg::FACH)?;
    assert_eq!(gelesen.archiv.len(), ids.len());
    for (lauf, id) in gelesen.archiv.iter().zip(ids) {
        assert_eq!(lauf.id, id);
        assert!(lauf.freigabe.is_none());
        assert!(lauf.werte == eingang.protokoll.werte);
    }
    let n = std::fs::metadata(&neu).map_err(|e| e.to_string())?.len();
    eprintln!(
        "BIM-20 · vorher {} Byte bei einem Beleg, jetzt {n} Byte bei sechs Belegen · {}",
        alt.len(),
        neu.display()
    );
    assert!(n < alt.len() as u64);
    assert!(std::fs::read(&bestand).map_err(|e| e.to_string())? == alt);
    if std::env::var("PLAN_RECH01_BELEG").as_deref() != Ok("1") {
        std::fs::remove_file(neu).map_err(|e| e.to_string())?;
    }
    Ok(())
}
