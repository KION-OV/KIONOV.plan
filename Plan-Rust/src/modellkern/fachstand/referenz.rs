//! KOD-03 · Referenzstand eines Fachmodells. Er verknüpft eine freigegebene
//! Revision mit dem Vermessungsbezug und dem Fingerabdruck ihrer lokalen Quelle.
//!
//! Die Einträge stehen als fortlaufende Kette neben den Freigaben. Ein neuer
//! Eintrag ersetzt den vorigen, ohne ihn zu löschen. Modell und Dateirevision
//! ändern sich dabei nicht. Die Tabelle entsteht erst mit dem ersten Eintrag.
use super::{
    ablage::{self, BESCHAEDIGT},
    ausrichtung::{ausrichten, Ausrichtung},
    connect, groesse_pruefen, read_checked, sql,
    teile::{hash, json, pruefwert, Stand},
    Fachmodell, Lage, Result, Zugriff,
};
use crate::vermessung::System;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
mod quelle;
pub(crate) use quelle::{ist_projekt, quelle_pruefen, Quelle, Quellzustand};
#[cfg(test)]
mod tests;

pub(in crate::modellkern) const SCHEMA: &str = "CREATE TABLE fachreferenzen (fach TEXT NOT NULL, folge INTEGER NOT NULL, parent TEXT NOT NULL, inhalt BLOB, pruefwert TEXT NOT NULL, PRIMARY KEY(fach,folge)) WITHOUT ROWID, STRICT";
const MAX_EINTRAG: usize = 4 * 1024 * 1024;
pub(crate) const OHNE_BEZUG: &str = "Dem Projekt fehlt der Vermessungsbezug. Unter Grundstück → Vermessung festlegen und mit der Architektur veröffentlichen.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Referenzstand {
    pub freigabe: u64,
    pub freigabestand: String,
    pub projektstand: u64,
    /// Prüfwert des Fachmodells in dieser Freigabe. Ohne externe Quelle ist
    /// das der Quellfingerabdruck.
    pub inhalt: String,
    /// Prüfwert des Vermessungsbezugs, der im Projekt galt.
    pub projektbezug: String,
    /// `None`, wenn das Fachmodell direkt in diesem Projekt geführt wird.
    pub quelle: Option<Quelle>,
}
impl Referenzstand {
    pub fn fingerabdruck(&self) -> &str {
        match &self.quelle {
            Some(q) => &q.datei.fingerabdruck,
            None => &self.inhalt,
        }
    }
}

/// Geordnet nach Dringlichkeit. Der schwerste Befund bestimmt die Anzeige.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Zustand {
    Aktuell,
    Ungeprueft,
    Veraltet,
    Blockiert,
}
#[derive(Clone, Debug)]
pub(crate) struct Bewertung {
    pub zustand: Zustand,
    pub gruende: Vec<String>,
    /// Nur vorhanden, wenn Nullpunkt und Kontrollpunkte zusammenpassen.
    pub ausrichtung: Option<Ausrichtung>,
}
/// Hält einen Referenzstand gegen den heutigen freigegebenen Stand. `quelle`
/// ist leer, solange die Dateien noch nicht verglichen wurden.
pub(crate) fn bewerten(
    r: &Referenzstand,
    lage: &Lage,
    bezug: Option<&System>,
    quelle: Option<&Quellzustand>,
) -> Bewertung {
    let mut b = Bewertung {
        zustand: Zustand::Aktuell,
        gruende: Vec::new(),
        ausrichtung: None,
    };
    let mut melden = |zustand: Zustand, grund: String| {
        b.zustand = b.zustand.max(zustand);
        b.gruende.push(grund);
    };
    if r.freigabestand != lage.freigabestand {
        melden(
            Zustand::Veraltet,
            format!(
                "Verknüpft ist Stand {}, freigegeben ist inzwischen Stand {}.",
                r.freigabe, lage.freigabe
            ),
        );
    }
    if r.projektbezug != bezugswert(bezug) {
        melden(
            Zustand::Veraltet,
            "Der Vermessungsbezug des Projekts wurde seit der Verknüpfung geändert.".into(),
        );
    }
    let Some(q) = &r.quelle else {
        return b;
    };
    match quelle {
        Some(Quellzustand::Gleich) => {}
        Some(Quellzustand::Abweichend(name)) => melden(
            Zustand::Veraltet,
            format!("„{name}“ wurde geändert. Der Fingerabdruck stimmt nicht mehr."),
        ),
        Some(Quellzustand::NichtLesbar(e)) => melden(Zustand::Ungeprueft, e.clone()),
        None => melden(
            Zustand::Ungeprueft,
            "Die Quelle wurde noch nicht verglichen.".into(),
        ),
    }
    let ergebnis = match bezug {
        Some(p) => ausrichten(&q.bezug, p, &q.toleranz),
        None => Err(vec![OHNE_BEZUG.into()]),
    };
    match ergebnis {
        Ok(a) => b.ausrichtung = Some(a),
        Err(gruende) => {
            for g in gruende {
                melden(Zustand::Blockiert, g);
            }
        }
    }
    b
}

fn bezugswert(bezug: Option<&System>) -> String {
    let bytes = bezug.and_then(|b| serde_json::to_vec(b).ok());
    pruefwert(bytes.as_deref())
}
/// Freigegebener Vermessungsbezug ohne das übrige Projekt.
pub(super) fn projektbezug(db: &Connection) -> Result<Option<System>> {
    #[derive(Deserialize)]
    struct Projekt {
        book: Buch,
    }
    #[derive(Deserialize)]
    struct Buch {
        #[serde(default)]
        coordinates: Option<System>,
    }
    let body: Vec<u8> = db
        .query_row("SELECT body FROM project WHERE id=1", [], |r| r.get(0))
        .map_err(sql)?;
    serde_json::from_slice::<Projekt>(&body)
        .map(|p| p.book.coordinates)
        .map_err(|e| format!("Unlesbarer Vermessungsbezug in der Projektdatei. {e}"))
}
struct Kette {
    folge: u64,
    wert: String,
    stand: Option<Referenzstand>,
}
fn eintragswert(fach: Fachmodell, folge: u64, parent: &str, inhalt: Option<&[u8]>) -> String {
    hash(
        "referenz",
        &[
            fach.kennung().as_bytes(),
            folge.to_le_bytes().as_slice(),
            parent.as_bytes(),
            pruefwert(inhalt).as_bytes(),
        ],
    )
}
fn vorhanden(db: &Connection) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='fachreferenzen')",
        [],
        |r| r.get(0),
    )
    .map_err(sql)
}
fn kette(db: &Connection, fach: Fachmodell) -> Result<Kette> {
    let mut k = Kette {
        folge: 0,
        wert: String::new(),
        stand: None,
    };
    if !vorhanden(db)? {
        return Ok(k);
    }
    let mut q = db
        .prepare(
            "SELECT folge,parent,inhalt,pruefwert FROM fachreferenzen WHERE fach=?1 ORDER BY folge",
        )
        .map_err(sql)?;
    let mut rows = q.query([fach.kennung()]).map_err(sql)?;
    let mut letzter: Option<Vec<u8>> = None;
    while let Some(r) = rows.next().map_err(sql)? {
        let folge: u64 = r.get(0).map_err(sql)?;
        let parent: String = r.get(1).map_err(sql)?;
        letzter = r.get(2).map_err(sql)?;
        let wert: String = r.get(3).map_err(sql)?;
        if folge != k.folge + 1
            || parent != k.wert
            || wert != eintragswert(fach, folge, &parent, letzter.as_deref())
        {
            return Err(BESCHAEDIGT.into());
        }
        k.folge = folge;
        k.wert = wert;
    }
    if let Some(b) = letzter {
        let r: Referenzstand = serde_json::from_slice(&b).map_err(|_| BESCHAEDIGT)?;
        let treffer: u64 = db
            .query_row(
                "SELECT count(*) FROM fachfreigaben WHERE fach=?1 AND nummer=?2 AND stand=?3 AND inhalt=?4 AND projektstand=?5",
                params![fach.kennung(), r.freigabe, r.freigabestand, r.inhalt, r.projektstand],
                |r| r.get(0),
            )
            .map_err(sql)?;
        if treffer != 1 {
            return Err(BESCHAEDIGT.into());
        }
        k.stand = Some(r);
    }
    Ok(k)
}
pub(super) fn referenz(db: &Connection, fach: Fachmodell) -> Result<Option<Referenzstand>> {
    Ok(kette(db, fach)?.stand)
}
fn anhaengen(db: &Connection, fach: Fachmodell, stand: Option<&Referenzstand>) -> Result<()> {
    if !vorhanden(db)? {
        db.execute_batch(SCHEMA).map_err(sql)?;
    }
    let k = kette(db, fach)?;
    let folge = k.folge + 1;
    let inhalt = stand.map(json).transpose()?;
    if inhalt.as_ref().is_some_and(|b| b.len() > MAX_EINTRAG) {
        return Err("Der Vermessungsbezug der Quelle ist zu umfangreich.".into());
    }
    let wert = eintragswert(fach, folge, &k.wert, inhalt.as_deref());
    db.execute(
        "INSERT INTO fachreferenzen(fach,folge,parent,inhalt,pruefwert) VALUES(?1,?2,?3,?4,?5)",
        params![fach.kennung(), folge, k.wert, inhalt, wert],
    )
    .map_err(sql)?;
    // Gelesen wird derselbe Weg wie beim Öffnen.
    if kette(db, fach)?.stand.as_ref() != stand {
        return Err("Der Referenzstand ließ sich nicht unverändert ablegen.".into());
    }
    groesse_pruefen(db)
}
impl Zugriff {
    /// Verknüpft die letzte Freigabe mit ihrer Quelle. Ohne `quelle` gilt das
    /// Fachmodell in diesem Projekt als Quelle. Passt die Ausrichtung nicht,
    /// entsteht kein Eintrag.
    pub fn referenz_setzen(&mut self, quelle: Option<Quelle>) -> Result<Referenzstand> {
        let fach = self.fach();
        if self.offen() {
            return Err(format!(
                "Nicht verknüpft. {} hat unveröffentlichte Änderungen. Ein Referenzstand gilt nur für einen freigegebenen Stand.",
                fach.titel()
            ));
        }
        let path = self.recht.projekt.clone();
        if let Some(q) = &quelle {
            match quelle_pruefen(&path, q) {
                Quellzustand::Gleich => {}
                Quellzustand::Abweichend(name) => {
                    return Err(format!(
                    "Nicht verknüpft. „{name}“ wurde seit der Prüfung geändert. Bitte neu prüfen."
                ))
                }
                Quellzustand::NichtLesbar(e) => return Err(format!("Nicht verknüpft. {e}")),
            }
        }
        let mut db = connect(&path, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        self.pruefen(&tx)?;
        let (bild, _) = read_checked(&tx)?;
        ablage::freigaben_pruefen(&tx, &Stand::aus(bild)?, &ablage::zuordnung(&tx)?)?;
        let bezug = projektbezug(&tx)?;
        if let Some(q) = &quelle {
            let p = bezug.as_ref().ok_or(OHNE_BEZUG)?;
            ausrichten(&q.bezug, p, &q.toleranz)
                .map_err(|g| format!("Nicht verknüpft. {}", g.join(" ")))?;
        }
        let f = ablage::letzte_freigabe(&tx, fach)?;
        let r = Referenzstand {
            freigabe: f.nummer,
            freigabestand: f.stand,
            projektstand: f.projektstand,
            inhalt: f.inhalt,
            projektbezug: bezugswert(bezug.as_ref()),
            quelle,
        };
        anhaengen(&tx, fach, Some(&r))?;
        tx.commit().map_err(sql)?;
        Ok(r)
    }
    /// Beendet die Verknüpfung. Die früheren Einträge bleiben nachweisbar.
    pub fn referenz_loesen(&mut self) -> Result<()> {
        let fach = self.fach();
        let mut db = connect(&self.recht.projekt, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        self.pruefen(&tx)?;
        if referenz(&tx, fach)?.is_none() {
            return Err("Für dieses Fachmodell ist kein Referenzstand verknüpft.".into());
        }
        anhaengen(&tx, fach, None)?;
        tx.commit().map_err(sql)
    }
}
