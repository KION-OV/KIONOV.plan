//! KOD-03 · Referenzstand eines eigenen Fachmodells. Er hält zu einer
//! freigegebenen Revision ihren Fingerabdruck und den Lagebezug fest, der im
//! Projekt galt. Fremde Modelle und ihr Einpassen gehören zu KIONOV.coordinate.
//!
//! Die Einträge stehen als fortlaufende Kette neben den Freigaben. Ein neuer
//! Eintrag ersetzt den vorigen, ohne ihn zu löschen. Modell und Dateirevision
//! ändern sich dabei nicht. Die Tabelle entsteht erst mit dem ersten Eintrag.
use super::{
    ablage::{self, BESCHAEDIGT},
    connect, groesse_pruefen,
    lagebezug::{abweichungen, verwendbar},
    read_checked, sql,
    teile::{hash, json, Stand},
    Fachmodell, Lage, Result, Zugriff,
};
use crate::vermessung::System;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
#[cfg(test)]
mod tests;

pub(in crate::modellkern) const SCHEMA: &str = "CREATE TABLE fachreferenzen (fach TEXT NOT NULL, folge INTEGER NOT NULL, parent TEXT NOT NULL, inhalt BLOB NOT NULL, pruefwert TEXT NOT NULL, PRIMARY KEY(fach,folge)) WITHOUT ROWID, STRICT";
pub(crate) const OHNE_BEZUG: &str = "Dem Projekt fehlt der Vermessungsbezug. Unter Grundstück → Vermessung festlegen und mit der Architektur veröffentlichen.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Referenzstand {
    pub freigabe: u64,
    pub freigabestand: String,
    pub projektstand: u64,
    /// Prüfwert des Fachmodells in dieser Freigabe.
    pub fingerabdruck: String,
    /// Vermessungsbezug des Projekts beim Festhalten.
    pub bezug: System,
}

/// Geordnet nach Dringlichkeit. Der schwerste Befund bestimmt die Anzeige.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Zustand {
    Aktuell,
    Veraltet,
    Blockiert,
}
#[derive(Clone, Debug)]
pub(crate) struct Bewertung {
    pub zustand: Zustand,
    pub gruende: Vec<String>,
}
/// Hält einen Referenzstand gegen den heutigen freigegebenen Stand.
pub(crate) fn bewerten(r: &Referenzstand, lage: &Lage, bezug: Option<&System>) -> Bewertung {
    let mut b = Bewertung {
        zustand: Zustand::Aktuell,
        gruende: Vec::new(),
    };
    let mut melden = |zustand: Zustand, grund: String| {
        b.zustand = b.zustand.max(zustand);
        b.gruende.push(grund);
    };
    if r.fingerabdruck != lage.fingerabdruck {
        melden(
            Zustand::Veraltet,
            format!(
                "Der Fingerabdruck stimmt nicht mehr. Festgehalten ist Stand {}, freigegeben ist Stand {}.",
                r.freigabe, lage.freigabe
            ),
        );
    } else if r.freigabestand != lage.freigabestand {
        melden(
            Zustand::Veraltet,
            format!(
                "Festgehalten ist Stand {}, freigegeben ist Stand {} mit gleichem Inhalt.",
                r.freigabe, lage.freigabe
            ),
        );
    }
    let Some(heute) = bezug else {
        melden(Zustand::Blockiert, OHNE_BEZUG.into());
        return b;
    };
    let gruende = abweichungen(&r.bezug, heute);
    if gruende.is_empty() && r.bezug != *heute {
        melden(
            Zustand::Veraltet,
            "Angaben zur Vermessung wurden geändert. Die Lage ist gleich geblieben.".into(),
        );
    }
    for g in gruende {
        melden(Zustand::Blockiert, g);
    }
    b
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
fn eintragswert(fach: Fachmodell, folge: u64, parent: &str, inhalt: &[u8]) -> String {
    hash(
        "referenz",
        &[
            fach.kennung().as_bytes(),
            folge.to_le_bytes().as_slice(),
            parent.as_bytes(),
            inhalt,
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
        let inhalt: Vec<u8> = r.get(2).map_err(sql)?;
        let wert: String = r.get(3).map_err(sql)?;
        if folge != k.folge + 1
            || parent != k.wert
            || wert != eintragswert(fach, folge, &parent, &inhalt)
        {
            return Err(BESCHAEDIGT.into());
        }
        k.folge = folge;
        k.wert = wert;
        letzter = Some(inhalt);
    }
    if let Some(b) = letzter {
        let r: Referenzstand = serde_json::from_slice(&b).map_err(|_| BESCHAEDIGT)?;
        let treffer: u64 = db
            .query_row(
                "SELECT count(*) FROM fachfreigaben WHERE fach=?1 AND nummer=?2 AND stand=?3 AND inhalt=?4 AND projektstand=?5",
                params![fach.kennung(), r.freigabe, r.freigabestand, r.fingerabdruck, r.projektstand],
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
fn anhaengen(db: &Connection, fach: Fachmodell, k: &Kette, stand: &Referenzstand) -> Result<()> {
    if !vorhanden(db)? {
        db.execute_batch(SCHEMA).map_err(sql)?;
    }
    let folge = k.folge + 1;
    let inhalt = json(stand)?;
    let wert = eintragswert(fach, folge, &k.wert, &inhalt);
    db.execute(
        "INSERT INTO fachreferenzen(fach,folge,parent,inhalt,pruefwert) VALUES(?1,?2,?3,?4,?5)",
        params![fach.kennung(), folge, k.wert, inhalt, wert],
    )
    .map_err(sql)?;
    // Gelesen wird derselbe Weg wie beim Öffnen.
    if kette(db, fach)?.stand.as_ref() != Some(stand) {
        return Err("Der Referenzstand ließ sich nicht unverändert ablegen.".into());
    }
    groesse_pruefen(db)
}
impl Zugriff {
    /// Hält die letzte Freigabe mit Fingerabdruck und Lagebezug fest. Passt der
    /// heutige Bezug nicht zum vorigen Referenzstand, bleibt das gesperrt, bis
    /// genau der angezeigte Bezug in `bestaetigt` übergeben wird.
    pub fn referenz_setzen(&mut self, bestaetigt: Option<&System>) -> Result<Referenzstand> {
        let fach = self.fach();
        if self.offen() {
            return Err(format!(
                "Nicht festgehalten. {} hat unveröffentlichte Änderungen. Ein Referenzstand gilt nur für einen freigegebenen Stand.",
                fach.titel()
            ));
        }
        let mut db = connect(&self.recht.projekt, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        self.pruefen(&tx)?;
        let (bild, _) = read_checked(&tx)?;
        ablage::freigaben_pruefen(&tx, &Stand::aus(bild)?, &ablage::zuordnung(&tx)?)?;
        let bezug = projektbezug(&tx)?.ok_or(OHNE_BEZUG)?;
        verwendbar(&bezug)?;
        let k = kette(&tx, fach)?;
        if let Some(alt) = &k.stand {
            let gruende = abweichungen(&alt.bezug, &bezug);
            if !gruende.is_empty() && bestaetigt != Some(&bezug) {
                return Err(format!(
                    "Nicht festgehalten. Der Lagebezug weicht ab. {}",
                    gruende.join(" ")
                ));
            }
        }
        let f = ablage::letzte_freigabe(&tx, fach)?;
        let r = Referenzstand {
            freigabe: f.nummer,
            freigabestand: f.stand,
            projektstand: f.projektstand,
            fingerabdruck: f.inhalt,
            bezug,
        };
        anhaengen(&tx, fach, &k, &r)?;
        tx.commit().map_err(sql)?;
        Ok(r)
    }
}
