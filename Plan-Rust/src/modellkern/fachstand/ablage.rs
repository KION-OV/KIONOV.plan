//! Zusätzliche Tabellen in der .kplan-Datei. Die Haupttabellen enthalten immer
//! nur freigegebene Stände. Arbeitsstände liegen als Abweichung davon daneben.
use super::super::{abbild::MAX_BODY, speicher::sql, Result};
use super::teile::{entwurf_pruefwert, hash, Art, Eintrag, Entwurf, Stand, Zuordnung};
use crate::fachmodelle::Fachmodell;
use rusqlite::{params, Connection};

pub(in crate::modellkern) const SCHEMA: [&str; 4] = [
    "CREATE TABLE fachmodelle (fach TEXT PRIMARY KEY, nummer INTEGER NOT NULL, parent TEXT NOT NULL, inhalt TEXT NOT NULL, stand TEXT NOT NULL, freigabe INTEGER NOT NULL, entwurf TEXT NOT NULL, vergabe INTEGER NOT NULL, inhaber TEXT NOT NULL) WITHOUT ROWID, STRICT",
    "CREATE TABLE fachfreigaben (fach TEXT NOT NULL, nummer INTEGER NOT NULL, parent TEXT NOT NULL, inhalt TEXT NOT NULL, projektstand INTEGER NOT NULL, stand TEXT NOT NULL, PRIMARY KEY(fach,nummer)) WITHOUT ROWID, STRICT",
    "CREATE TABLE fachentwuerfe (fach TEXT NOT NULL, art TEXT NOT NULL, schluessel TEXT NOT NULL, basis TEXT NOT NULL, wert BLOB, PRIMARY KEY(fach,art,schluessel)) WITHOUT ROWID, STRICT",
    "CREATE TABLE fachzuordnung (feld TEXT PRIMARY KEY, fach TEXT NOT NULL) WITHOUT ROWID, STRICT",
];
pub(super) const BESCHAEDIGT: &str =
    "Die Stände der Fachmodelle in der Projektdatei sind beschädigt. Bitte eine intakte Kopie öffnen.";
const HOECHSTENS: u64 = 1_000_000;

fn standwert(fach: Fachmodell, nummer: u64, parent: &str, inhalt: &str) -> String {
    hash(
        "kopf",
        &[
            fach.kennung().as_bytes(),
            nummer.to_le_bytes().as_slice(),
            parent.as_bytes(),
            inhalt.as_bytes(),
        ],
    )
}
/// Revisionskopf eines Fachmodells.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kopf {
    pub nummer: u64,
    pub parent: String,
    /// Prüfwert des Inhalts, der diese Nummer erzeugt hat.
    pub inhalt: String,
    pub stand: String,
    /// Nummer der letzten Veröffentlichung.
    pub freigabe: u64,
    /// Prüfwert des Arbeitsstands, der jetzt in der Datei liegt.
    pub entwurf: String,
    pub vergabe: u64,
    pub inhaber: String,
}
impl Kopf {
    pub fn erster(fach: Fachmodell, inhalt: String) -> Self {
        Self {
            nummer: 1,
            parent: String::new(),
            stand: standwert(fach, 1, "", &inhalt),
            inhalt,
            freigabe: 1,
            entwurf: entwurf_pruefwert(&Entwurf::new()),
            vergabe: 0,
            inhaber: String::new(),
        }
    }
    pub fn naechster(&self, fach: Fachmodell, inhalt: String) -> Result<Self> {
        let nummer = self.nummer + 1;
        if nummer > HOECHSTENS {
            return Err("Keine weitere Revision für dieses Fachmodell möglich.".into());
        }
        Ok(Self {
            nummer,
            parent: self.stand.clone(),
            stand: standwert(fach, nummer, &self.stand, &inhalt),
            inhalt,
            ..self.clone()
        })
    }
    pub fn offen(&self) -> bool {
        self.entwurf != entwurf_pruefwert(&Entwurf::new())
    }
}
pub(super) fn kopf(db: &Connection, fach: Fachmodell) -> Result<Kopf> {
    let k = db
        .query_row(
            "SELECT nummer,parent,inhalt,stand,freigabe,entwurf,vergabe,inhaber FROM fachmodelle WHERE fach=?1",
            [fach.kennung()],
            |r| {
                Ok(Kopf {
                    nummer: r.get(0)?,
                    parent: r.get(1)?,
                    inhalt: r.get(2)?,
                    stand: r.get(3)?,
                    freigabe: r.get(4)?,
                    entwurf: r.get(5)?,
                    vergabe: r.get(6)?,
                    inhaber: r.get(7)?,
                })
            },
        )
        .map_err(sql)?;
    if k.nummer == 0
        || k.nummer > HOECHSTENS
        || k.freigabe > k.nummer
        || k.stand != standwert(fach, k.nummer, &k.parent, &k.inhalt)
    {
        return Err(BESCHAEDIGT.into());
    }
    Ok(k)
}
pub(super) fn kopf_schreiben(db: &Connection, fach: Fachmodell, k: &Kopf) -> Result<()> {
    db.execute(
        "INSERT INTO fachmodelle(fach,nummer,parent,inhalt,stand,freigabe,entwurf,vergabe,inhaber) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(fach) DO UPDATE SET nummer=excluded.nummer,parent=excluded.parent,inhalt=excluded.inhalt,stand=excluded.stand,freigabe=excluded.freigabe,entwurf=excluded.entwurf,vergabe=excluded.vergabe,inhaber=excluded.inhaber",
        params![
            fach.kennung(),
            k.nummer,
            k.parent,
            k.inhalt,
            k.stand,
            k.freigabe,
            k.entwurf,
            k.vergabe,
            k.inhaber
        ],
    )
    .map_err(sql)?;
    Ok(())
}
fn entwurf(db: &Connection, fach: Fachmodell) -> Result<Entwurf> {
    let bytes: u64 = db
        .query_row(
            "SELECT coalesce(sum(length(wert)),0) FROM fachentwuerfe WHERE fach=?1",
            [fach.kennung()],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if bytes > MAX_BODY as u64 {
        return Err("Der Arbeitsstand des Fachmodells ist zu groß.".into());
    }
    let mut q = db
        .prepare("SELECT art,schluessel,basis,wert FROM fachentwuerfe WHERE fach=?1")
        .map_err(sql)?;
    let mut rows = q.query([fach.kennung()]).map_err(sql)?;
    let mut out = Entwurf::new();
    while let Some(r) = rows.next().map_err(sql)? {
        let art: String = r.get(0).map_err(sql)?;
        let name: String = r.get(1).map_err(sql)?;
        let eintrag = Eintrag {
            basis: r.get(2).map_err(sql)?,
            wert: r.get(3).map_err(sql)?,
        };
        out.insert((Art::aus_kennung(&art).ok_or(BESCHAEDIGT)?, name), eintrag);
    }
    Ok(out)
}
/// Arbeitsstand lesen und gegen den Prüfwert im Revisionskopf halten.
pub(super) fn entwurf_geprueft(db: &Connection, fach: Fachmodell, k: &Kopf) -> Result<Entwurf> {
    let e = entwurf(db, fach)?;
    if entwurf_pruefwert(&e) != k.entwurf {
        return Err(BESCHAEDIGT.into());
    }
    Ok(e)
}
pub(super) fn entwurf_schreiben(db: &Connection, fach: Fachmodell, e: &Entwurf) -> Result<()> {
    db.execute("DELETE FROM fachentwuerfe WHERE fach=?1", [fach.kennung()])
        .map_err(sql)?;
    let mut q = db
        .prepare("INSERT INTO fachentwuerfe(fach,art,schluessel,basis,wert) VALUES(?1,?2,?3,?4,?5)")
        .map_err(sql)?;
    for ((art, name), v) in e {
        q.execute(params![
            fach.kennung(),
            art.kennung(),
            name,
            v.basis,
            v.wert
        ])
        .map_err(sql)?;
    }
    Ok(())
}
fn freigabewert(
    fach: Fachmodell,
    nummer: u64,
    parent: &str,
    inhalt: &str,
    projektstand: u64,
) -> String {
    hash(
        "freigabe",
        &[
            fach.kennung().as_bytes(),
            nummer.to_le_bytes().as_slice(),
            parent.as_bytes(),
            inhalt.as_bytes(),
            projektstand.to_le_bytes().as_slice(),
        ],
    )
}
/// Unveränderlicher Nachweis einer Veröffentlichung.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Freigabe {
    pub nummer: u64,
    pub inhalt: String,
    pub projektstand: u64,
    pub stand: String,
}
/// Prüft die Freigabekette und liefert die letzte Veröffentlichung.
pub(super) fn letzte_freigabe(db: &Connection, fach: Fachmodell) -> Result<Freigabe> {
    let mut q = db
        .prepare("SELECT nummer,parent,inhalt,projektstand,stand FROM fachfreigaben WHERE fach=?1 ORDER BY nummer")
        .map_err(sql)?;
    let mut rows = q.query([fach.kennung()]).map_err(sql)?;
    let mut letzte: Option<Freigabe> = None;
    while let Some(r) = rows.next().map_err(sql)? {
        let parent: String = r.get(1).map_err(sql)?;
        let f = Freigabe {
            nummer: r.get(0).map_err(sql)?,
            inhalt: r.get(2).map_err(sql)?,
            projektstand: r.get(3).map_err(sql)?,
            stand: r.get(4).map_err(sql)?,
        };
        let vorher = letzte.as_ref().map_or("", |v| v.stand.as_str());
        if parent != vorher
            || letzte
                .as_ref()
                .is_some_and(|v| v.projektstand > f.projektstand)
            || f.stand != freigabewert(fach, f.nummer, &parent, &f.inhalt, f.projektstand)
        {
            return Err(BESCHAEDIGT.into());
        }
        letzte = Some(f);
    }
    letzte.ok_or_else(|| BESCHAEDIGT.into())
}
pub(super) fn freigabe_anlegen(
    db: &Connection,
    fach: Fachmodell,
    nummer: u64,
    inhalt: &str,
    projektstand: u64,
) -> Result<()> {
    let parent = if nummer == 1 {
        String::new()
    } else {
        letzte_freigabe(db, fach)?.stand
    };
    let stand = freigabewert(fach, nummer, &parent, inhalt, projektstand);
    db.execute(
        "INSERT INTO fachfreigaben(fach,nummer,parent,inhalt,projektstand,stand) VALUES(?1,?2,?3,?4,?5,?6)",
        params![fach.kennung(), nummer, parent, inhalt, projektstand, stand],
    )
    .map_err(sql)?;
    Ok(())
}
/// Die Haupttabellen müssen genau die zuletzt freigegebenen Stände enthalten.
pub(super) fn freigaben_pruefen(db: &Connection, stand: &Stand, z: &Zuordnung) -> Result<()> {
    for fach in Fachmodell::ALLE {
        let f = letzte_freigabe(db, fach)?;
        if f.inhalt != stand.abschnitt(z, fach)? || f.nummer != kopf(db, fach)?.freigabe {
            return Err(BESCHAEDIGT.into());
        }
    }
    Ok(())
}
pub(super) fn zuordnung(db: &Connection) -> Result<Zuordnung> {
    let mut q = db
        .prepare("SELECT feld,fach FROM fachzuordnung")
        .map_err(sql)?;
    let mut rows = q.query([]).map_err(sql)?;
    let mut out = Zuordnung::default();
    while let Some(r) = rows.next().map_err(sql)? {
        let feld: String = r.get(0).map_err(sql)?;
        let fach: String = r.get(1).map_err(sql)?;
        out.0
            .insert(feld, Fachmodell::aus_kennung(&fach).ok_or(BESCHAEDIGT)?);
    }
    Ok(out)
}
