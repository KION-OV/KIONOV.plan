//! STR-13 · Vorhandene Entwürfe aus STRUCT, REBAR und TIMBER in das
//! PLAN-Projekt übernehmen. Zuerst entsteht nur eine Vorschau.
use super::{abgleich::*, *};
use crate::{
    module::{self, Akte, Archiv, Holz, BEWEHRUNG, WERK},
    system::{Körper, System},
};
use std::sync::Arc;

mod gesamtmodell;
pub use gesamtmodell::aus_gesamtmodell;

/// Ergebnis der Vorprüfung. Erst [`Import::uebernehmen`] gibt den Stand frei.
#[derive(Clone, Debug)]
pub struct Import {
    /// Tragwerk, Bewehrung oder Holzwerkplanung.
    pub art: &'static str,
    /// Revision, aus der der Entwurf stammt.
    pub revision: String,
    /// Fächer im bisherigen Tragwerksstand, die der Entwurf ersetzt.
    pub ersetzt: Vec<String>,
    pub abgleich: Abgleich,
    daten: Vec<u8>,
}
impl Import {
    pub fn uebernehmen(self) -> Vec<u8> {
        self.daten
    }
}

#[derive(Deserialize)]
struct Kopf {
    format: String,
    modul: String,
    quelle: Bezug,
}
/// Gemeinsame Hülle der Entwürfe aus REBAR und TIMBER.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Datei<T> {
    #[serde(rename = "format")]
    _format: String,
    #[serde(rename = "modul")]
    _modul: String,
    quelle: Bezug,
    entwurf: T,
}
fn fachdatei<T: serde::de::DeserializeOwned>(b: &[u8], art: &str) -> R<Datei<T>> {
    serde_json::from_slice(b).map_err(|e| format!("Der Entwurf „{art}“ ist nicht lesbar. {e}"))
}

/// Mehrschichtige Decken ohne Schlüssel hießen in KIONOV.struct
/// `lokal/<Projekt>/decke/…`. PLAN nennt sie seit STR-11 `decke/…`. Die
/// Kennung steht in vielen Fächern und auch in zusammengesetzten Schlüsseln.
/// Deshalb gilt die Umsetzung der ganzen Datei, aber nur für ihr Projekt.
pub(super) fn deckenkennungen(datei: &[u8], projekt: &str) -> R<Option<Vec<u8>>> {
    let text = std::str::from_utf8(datei).map_err(|e| e.to_string())?;
    let schreibweise = serde_json::to_string(projekt).map_err(|e| e.to_string())?;
    let alt = format!("lokal/{}/decke/", schreibweise.trim_matches('"'));
    Ok(text
        .contains(&alt)
        .then(|| text.replace(&alt, "decke/").into_bytes()))
}

/// Prüft einen Entwurf gegen das offene Modell. `vorhanden` ist der
/// Tragwerksstand im Projekt. Nichts wird gespeichert oder ersetzt.
pub fn importieren(
    datei: &[u8],
    bild: &Abbild,
    vorhanden: Option<&[u8]>,
    stop: &AtomicBool,
) -> Result<Import, String> {
    importieren_mit_modell(datei, bild, vorhanden, stop, || Ok(None))
}

/// Ein einzelner REBAR- oder TIMBER-Entwurf gehört zum vorhandenen
/// System. Für einen vollständigen externen STRUCT-Entwurf gelten dagegen
/// weiterhin dessen ursprüngliche Kennungen.
pub fn importieren_mit_modell(
    datei: &[u8],
    bild: &Abbild,
    vorhanden: Option<&[u8]>,
    stop: &AtomicBool,
    fachmodell: impl FnOnce() -> R<Option<Gelesen>>,
) -> Result<Import, String> {
    if datei.len() as u64 > entwurf::LIMIT {
        return Err("Der Fachentwurf ist größer als 192 MiB.".into());
    }
    let kopf: Kopf = serde_json::from_slice(datei)
        .map_err(|e| format!("Kein Entwurf aus STRUCT, REBAR oder TIMBER. {e}"))?;
    let art = module::herkunft(&kopf.format, &kopf.modul)?;
    let fach = if art.is_some() { fachmodell()? } else { None };
    let mut p = match fach {
        Some(g) => g.0,
        None => Plan::lesen(bild, stop)?,
    };
    if kopf.quelle.beispiel || kopf.quelle.projekt_id != p.bezug.projekt_id {
        return Err(
            "Der Entwurf gehört zu einem anderen Projekt. Es wurde nichts übernommen.".into(),
        );
    }
    let bisher = vorhanden.map(lesen).transpose()?;
    if let Some((alt, _)) = &bisher {
        zugehoerig(alt, &p)?;
    }
    abbruch(stop)?;
    let umgesetzt = deckenkennungen(datei, &kopf.quelle.projekt_id)?;
    let datei = umgesetzt.as_deref().unwrap_or(datei);
    let mut import = match art {
        None => tragwerk(datei, &p, bisher, umgesetzt.is_some()),
        Some(id) => {
            let (alt, basis) = match bisher {
                Some((alt, s)) => {
                    let (s, a) = fortschreiben(&alt, &s, &mut p)?;
                    if !a.modell_gleich {
                        return Err("Zuerst den vorhandenen Tragwerksstand mit dem Modell abgleichen und sichern.".into());
                    }
                    (alt, s)
                }
                None => (p.clone(), Stand::neu(&p)),
            };
            fachakte(datei, id, &alt, &p, basis)
        }
    }?;
    if umgesetzt.is_some() {
        import.abgleich.hinweise.push(
            "Decken tragen jetzt die Kennung aus PLAN. Die Zuordnungen sind umgesetzt.".into(),
        );
    }
    Ok(import)
}

fn tragwerk(datei: &[u8], p: &Plan, bisher: Option<(Plan, Stand)>, umgesetzt: bool) -> R<Import> {
    let (quelle, vorher) = entwurf::inhalt(datei)?;
    if vorher.system.teile.is_empty() && !p.teile.is_empty() {
        return Err("Der Entwurf enthält kein räumliches Tragwerk.".into());
    }
    let revisionen = [quelle.revision.clone(), p.bezug.revision.clone()];
    // Mit neuen Kennungen ist es nicht mehr derselbe geprüfte Entwurf.
    let (stand, a) = if quelle == p.bezug && !umgesetzt {
        entwurf::pruefen(p, &vorher)?;
        let a = bericht(p, &vorher, p, &vorher, true, revisionen, vec![]);
        (vorher, a)
    } else {
        einpassen(&quelle, vorher, p, revisionen)?
    };
    let ersetzt = bisher
        .iter()
        .flat_map(|(_, s)| faecher::aktive(s, &faecher::eingaben(s)))
        .map(|e| format!("{} · {}", e.gruppe, e.name))
        .collect();
    Ok(Import {
        art: "Tragwerk",
        revision: quelle.revision,
        ersetzt,
        abgleich: a,
        daten: schreiben(p, &stand)?,
    })
}
/// Die Datei nennt nur Projekt und Revision, nicht das damalige Modell.
/// Verglichen wird deshalb jeder Körper mit dem, was das aktuelle Modell für
/// ihn vorgibt. Abweichungen bleiben stehen und werden als veraltet geführt.
fn einpassen(
    quelle: &Bezug,
    vorher: Stand,
    p: &Plan,
    revisionen: [String; 2],
) -> R<(Stand, Abgleich)> {
    let roh = System::quelle(p);
    let mut vorschlag = roh.clone();
    vorschlag.hoehen = vorher.system.hoehen.clone();
    for (k, v) in &roh.hoehen {
        vorschlag.hoehen.entry(k.clone()).or_insert(*v);
    }
    vorschlag.regeln(p);
    let geometrie = |a: &Körper, b: &Körper| {
        a.flaeche == b.flaeche
            && a.punkte == b.punkte
            && a.kontur == b.kontur
            && a.aussparungen == b.aussparungen
            && a.loecher == b.loecher
            && a.bogen == b.bogen
            && a.b == b.b
            && a.h == b.h
    };
    let mut stand = vorher.clone();
    let mut gleich = BTreeSet::new();
    let mut abweichend = Vec::new();
    let mut fremd = Vec::new();
    for k in &mut stand.system.teile {
        match p.index(&k.id) {
            Some(i) => {
                k.geschoss.clone_from(&roh.teile[i].geschoss);
                if geometrie(k, &roh.teile[i]) || geometrie(k, &vorschlag.teile[i]) {
                    gleich.insert(k.id.clone());
                } else {
                    abweichend.push(k.id.clone());
                    k.offen
                        .push_str(" Import · Geometrie weicht vom Modell in PLAN ab. Prüfen.");
                }
            }
            None => {
                fremd.push(k.id.clone());
                k.offen
                    .push_str(" Import · In PLAN nicht vorhanden. Zuordnen oder entfernen.");
            }
        }
    }
    let da: BTreeSet<String> = stand.system.teile.iter().map(|k| k.id.clone()).collect();
    let ergaenzt = roh.teile.into_iter().filter(|k| !da.contains(&k.id));
    stand.system.teile.extend(ergaenzt);
    for l in &roh.lasten {
        if !da.contains(&l.id) {
            stand.system.lasten.push(l.clone());
        }
    }
    for (k, v) in roh.hoehen {
        stand.system.hoehen.entry(k).or_insert(v);
    }
    stand.system.revision = p.bezug.revision.clone();
    stand.system.aenderungen.insert(
        0,
        format!(
            "Import aus „{}“ in „{}“. Lasten, Lager und Zuordnungen prüfen.",
            quelle.revision, p.bezug.revision
        ),
    );
    if let Some(r) = &mut stand.system.raumlasten {
        r.stand.clear();
    }
    zuruecksetzen(&mut stand, p);
    let mut hinweise = vec![
        "Rechenläufe und Bestätigungen gehen nicht mit über. Das Gesamtsystem neu bestätigen."
            .to_owned(),
    ];
    hinweise.extend(module::akten(&mut stand, &vorher.system, p, &gleich));
    entwurf::pruefen(p, &stand)?;
    let mut a = bericht(p, &vorher, p, &stand, false, revisionen, hinweise);
    // Der Bericht kennt das damalige Modell nicht. Die Lage steht hier fest.
    for b in &mut a.bauteile {
        if gleich.contains(&b.id) {
            (b.lage, b.grund) = (Lage::Unveraendert, String::new());
        } else if fremd.contains(&b.id) {
            b.lage = Lage::Fehlt;
            b.grund = "In PLAN nicht vorhanden. Bleibt als eigenes Bauteil erhalten.".into();
        } else if abweichend.contains(&b.id) {
            b.lage = Lage::Veraltet;
            b.grund = "Geometrie weicht vom Modell ab. Eingabe erhalten, bitte prüfen.".into();
        }
    }
    for f in &mut a.faecher {
        f.betroffen.retain(|id| !gleich.contains(id));
        if f.betroffen.iter().any(|id| fremd.contains(id)) {
            f.lage = Lage::Fehlt;
        } else if f.lage == Lage::Fehlt {
            f.lage = Lage::Veraltet;
        }
        if f.lage != Lage::Unveraendert {
            f.grund = "Eingaben übernommen. Nachweis im aktuellen Modell neu führen.".into();
        }
    }
    Ok((stand, a))
}

/// Bewehrung oder Werkplanung in den vorhandenen Stand aufnehmen. Ein
/// bisheriger Entwurf desselben Fachs bleibt im Archiv.
fn fachakte(datei: &[u8], id: usize, alt: &Plan, p: &Plan, basis: Stand) -> R<Import> {
    let mut stand = basis.clone();
    let mut hinweise = Vec::new();
    let mut ersetzt = Vec::new();
    let mut ids = BTreeSet::new();
    let leer = |quelle: &Bezug| -> R<()> {
        if quelle.beispiel {
            return Err("Ein Beispiel gehört nicht in das Projekt.".into());
        }
        Ok(())
    };
    let (art, quelle) = if id == BEWEHRUNG {
        let d: Datei<bewehrung::Stand> = fachdatei(datei, "Bewehrung")?;
        leer(&d.quelle)?;
        if let Some(b) = stand.bewehrung.take() {
            ersetzt.push("Bewehrung · bisheriger Entwurf kommt ins Archiv".to_owned());
            stand.facharchiv.push(Archiv::Bewehrung(b));
        }
        ids.extend(d.entwurf.bauteile().into_iter().map(|b| b.0));
        stand.bewehrung = Some(Arc::new(akte(&d.quelle, d.entwurf)));
        ("Bewehrung", d.quelle)
    } else {
        let d: Datei<holzwerk::Stand> = fachdatei(datei, "Holzwerkplanung")?;
        leer(&d.quelle)?;
        if let Some(h) = stand.holzwerk.take() {
            ersetzt.push("Holzwerkplanung · bisheriger Entwurf kommt ins Archiv".to_owned());
            stand.facharchiv.push(Archiv::Holzwerk(h));
        }
        for t in d.entwurf.werk.projekt.gruppen.iter().flat_map(|g| &g.teile) {
            ids.extend(t.plan_id.clone());
            ids.extend(t.tragwerk.as_ref().map(|q| q.id.clone()));
        }
        let h: Holz = akte(&d.quelle, d.entwurf);
        stand.holzwerk = Some(Arc::new(h));
        ("Holzwerkplanung", d.quelle)
    };
    // Passt der Entwurf unverändert zum Modell, wird er aktiv. Sonst liegt er
    // im Archiv, wo der vorhandene Abgleich der Fächer ihn aufnimmt.
    hinweise.extend(module::akten(
        &mut stand,
        &basis.system,
        p,
        &BTreeSet::new(),
    ));
    entwurf::pruefen(p, &stand)?;
    let aktiv = if id == WERK {
        stand.holzwerk.is_some()
    } else {
        stand.bewehrung.is_some()
    };
    let revisionen = [quelle.revision.clone(), p.bezug.revision.clone()];
    let mut a = bericht(alt, &basis, p, &stand, true, revisionen, hinweise);
    a.bauteile = ids
        .iter()
        .map(|id| {
            let da = p.index(id).is_some() || stand.system.teile.iter().any(|t| t.id == *id);
            Bauteillage {
                id: id.clone(),
                titel: p
                    .index(id)
                    .map_or_else(|| id.clone(), |i| p.teile[i].label()),
                lage: if da { Lage::Veraltet } else { Lage::Fehlt },
                faecher: vec![art.into()],
                grund: if da {
                    "Zuordnung vorhanden. Entwurf am aktuellen Modell prüfen."
                } else {
                    "In PLAN nicht vorhanden. Eingabe bleibt erhalten."
                }
                .into(),
            }
        })
        .collect();
    a.faecher = vec![Fachlage {
        gruppe: crate::nachweise::gruppe(id).into(),
        name: art.into(),
        lage: if a.anzahl(Lage::Fehlt) > 0 {
            Lage::Fehlt
        } else {
            Lage::Veraltet
        },
        betroffen: ids.into_iter().collect(),
        grund: if aktiv {
            "Als Entwurf übernommen. Es gibt noch keine gültige Zuordnung zum Rechenlauf."
        } else {
            "Im Facharchiv abgelegt. Im Fach den Abgleich vorbereiten."
        }
        .into(),
    }];
    Ok(Import {
        art,
        revision: quelle.revision,
        ersetzt,
        abgleich: a,
        daten: schreiben(p, &stand)?,
    })
}
fn akte<T>(quelle: &Bezug, daten: T) -> Akte<T> {
    Akte {
        quelle: quelle.clone(),
        eigen: None,
        achsen: Vec::new(),
        abgleich: Default::default(),
        daten,
    }
}
