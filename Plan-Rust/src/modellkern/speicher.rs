//! SQLite .kplan 2. Die Historie enthält verkettete Prüfwerte, keine Kopien
//! des gesamten Gebäudes. Änderungen an bestehenden Dateien haben genau eine
//! SQLite-Schreibtransaktion. Das Prüfprotokoll ist kein Herkunftsnachweis.
use super::{
    abbild::{Image, Row, MAX_BODY, MAX_OBJECTS, MAX_PROJECT, MAX_ROW},
    Book, BuildingModel, Doc, Report, Result, Revision,
};
use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

const APP: u32 = 0x4b50_4c4e;
const VERSION: u32 = 2;
/// KOD-02: Format 2 mit den zusätzlichen Tabellen der getrennten Fachmodelle.
pub(super) const FACHVERSION: u32 = 3;
const LIMIT: u64 = 512 * 1024 * 1024;
const MAX_REVISIONS: u64 = 1_000_000;
pub(super) const CONFLICT:&str="Revisionskonflikt. Die Projektdatei wurde inzwischen geändert. Bitte separat speichern oder den aktuellen Stand öffnen.";
const DAMAGED: &str =
    "Der Prüfwert der Projektdatei stimmt nicht. Bitte eine intakte Kopie öffnen.";
const SCHEMA:[&str;3]=[
    "CREATE TABLE project (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL) STRICT",
    "CREATE TABLE objects (token TEXT PRIMARY KEY, storey INTEGER NOT NULL, local_id INTEGER NOT NULL, kind TEXT NOT NULL, host TEXT, body BLOB NOT NULL) WITHOUT ROWID, STRICT",
    "CREATE TABLE revisions (number INTEGER PRIMARY KEY, parent TEXT NOT NULL, content TEXT NOT NULL, digest TEXT NOT NULL, objects INTEGER NOT NULL, written INTEGER NOT NULL, removed INTEGER NOT NULL) STRICT",
];
pub(super) fn sql(e: rusqlite::Error) -> String {
    format!("Die lokale Projektdatei konnte nicht verarbeitet werden. {e}")
}
fn regular(path: &Path, write: bool) -> Result<u64> {
    let m = fs::symlink_metadata(path).map_err(|e| format!("{} · {e}", path.display()))?;
    if m.is_symlink() || !m.is_file() || (write && m.permissions().readonly()) {
        return Err(
            "Die Datei ist schreibgeschützt oder kein reguläres Projekt. Bitte eine Kopie sichern."
                .into(),
        );
    }
    if m.len() > LIMIT {
        return Err("Die Projektdatei ist größer als 512 MiB.".into());
    }
    Ok(m.len())
}
pub(super) fn connect(path: &Path, write: bool) -> Result<Connection> {
    regular(path, write)?;
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let conn =
        Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(sql)?;
    conn.busy_timeout(Duration::from_secs(3)).map_err(sql)?;
    conn.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA cell_size_check=ON;",
    )
    .map_err(sql)?;
    if write {
        conn.execute_batch("PRAGMA synchronous=FULL;")
            .map_err(sql)?;
    } else {
        conn.execute_batch("PRAGMA query_only=ON;").map_err(sql)?;
    }
    Ok(conn)
}
fn setup(db: &Connection) -> Result<()> {
    db.pragma_update(None, "application_id", APP).map_err(sql)?;
    db.pragma_update(None, "user_version", VERSION)
        .map_err(sql)?;
    for ddl in SCHEMA {
        db.execute_batch(ddl).map_err(sql)?;
    }
    Ok(())
}
pub(super) fn formatversion(db: &Connection) -> Result<u32> {
    db.query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(sql)
}
fn schema_header(db: &Connection) -> Result<()> {
    let app: u32 = db
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .map_err(sql)?;
    if app != APP {
        return Err("Diese Datei ist kein KIONOV.plan-Projekt.".into());
    }
    let version = formatversion(db)?;
    if version != VERSION && version != FACHVERSION {
        return Err(format!(
            "Projektformat {version} wird nicht unterstützt. Erwartet wird .kplan {VERSION} oder {FACHVERSION}."
        ));
    }
    let mut stmt = db
        .prepare(
            "SELECT sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY rowid LIMIT 9",
        )
        .map_err(sql)?;
    let mut rows = stmt.query([]).map_err(sql)?;
    let zusatz: &[&str] = if version == FACHVERSION {
        &super::fachstand::SCHEMA
    } else {
        &[]
    };
    for ddl in SCHEMA.iter().chain(zusatz) {
        let row = rows
            .next()
            .map_err(sql)?
            .ok_or("Das Projektschema ist unvollständig.")?;
        if row.get::<_, String>(0).map_err(sql)? != *ddl {
            return Err("Das Schema der Projektdatei wurde verändert.".into());
        }
    }
    // KOD-03: Diese Tabelle entsteht erst mit dem ersten Referenzstand.
    let mut referenzen = version == FACHVERSION;
    while let Some(row) = rows.next().map_err(sql)? {
        if !referenzen
            || row.get::<_, String>(0).map_err(sql)? != super::fachstand::REFERENZSCHEMA
        {
            return Err("Das Projekt enthält unerwartete Tabellen oder Regeln.".into());
        }
        referenzen = false;
    }
    Ok(())
}
fn check_schema(db: &Connection) -> Result<()> {
    schema_header(db)?;
    let ok: String = db
        .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))
        .map_err(sql)?;
    if ok != "ok" {
        return Err("Die Datenbankstruktur ist beschädigt.".into());
    }
    Ok(())
}
fn digest(
    number: u64,
    parent: &str,
    content: &str,
    objects: usize,
    written: usize,
    removed: usize,
) -> String {
    let mut h = Sha256::new();
    h.update(b"KIONOV.plan/2/revision\0");
    h.update(number.to_le_bytes());
    h.update(parent.as_bytes());
    h.update(content.as_bytes());
    for n in [objects, written, removed] {
        h.update((n as u64).to_le_bytes());
    }
    format!("{:x}", h.finalize())
}
fn verify_chain(db: &Connection, objects: usize, content: &str) -> Result<Revision> {
    let mut q=db.prepare("SELECT number,parent,content,digest,objects,written,removed FROM revisions ORDER BY number").map_err(sql)?;
    let mut rows = q.query([]).map_err(sql)?;
    let mut last = Revision {
        number: 0,
        digest: String::new(),
    };
    let mut previous_count = 0usize;
    let mut last_content = String::new();
    while let Some(r) = rows.next().map_err(sql)? {
        let number: u64 = r.get(0).map_err(sql)?;
        let parent: String = r.get(1).map_err(sql)?;
        let current: String = r.get(2).map_err(sql)?;
        let saved: String = r.get(3).map_err(sql)?;
        let count: usize = r.get(4).map_err(sql)?;
        let written: usize = r.get(5).map_err(sql)?;
        let removed: usize = r.get(6).map_err(sql)?;
        if number > MAX_REVISIONS
            || number != last.number + 1
            || parent != last.digest
            || count > MAX_OBJECTS
            || written > count
            || removed > previous_count
            || previous_count - removed > count
            || count - (previous_count - removed) > written
            || current.len() != 64
            || saved != digest(number, &parent, &current, count, written, removed)
        {
            return Err("Die Revisionsfolge der Datei ist beschädigt.".into());
        }
        last = Revision {
            number,
            digest: saved,
        };
        last_content = current;
        previous_count = count;
    }
    if previous_count != objects || last_content != content {
        return Err(DAMAGED.into());
    }
    Ok(last)
}
pub(super) fn read_checked(db: &Connection) -> Result<(Image, Revision)> {
    read_with_cancel(db, &Flag::new(false))
}
fn read_with_cancel(db: &Connection, stop: &Flag) -> Result<(Image, Revision)> {
    cancelled(stop)?;
    check_schema(db)?;
    let project: Vec<u8> = db
        .query_row(
            "SELECT body FROM project WHERE id=1 AND length(body) BETWEEN 1 AND ?1",
            [MAX_PROJECT],
            |r| r.get(0),
        )
        .map_err(sql)?;
    let count: usize = db
        .query_row("SELECT count(*) FROM objects", [], |r| r.get(0))
        .map_err(sql)?;
    if count > MAX_OBJECTS {
        return Err("Zu viele Objekte in der Projektdatei.".into());
    }
    let mut query=db.prepare("SELECT token,storey,local_id,kind,host,body FROM objects WHERE length(body) BETWEEN 1 AND ?1 AND length(token) BETWEEN 1 AND 64 AND length(kind)<=32 AND (host IS NULL OR length(host) BETWEEN 1 AND 64)").map_err(sql)?;
    let mut rows = query.query([MAX_ROW]).map_err(sql)?;
    let mut image = Image {
        project,
        rows: Default::default(),
    };
    let mut bytes = image.project.len();
    while let Some(r) = rows.next().map_err(sql)? {
        if image.rows.len() % 1024 == 0 {
            cancelled(stop)?
        }
        let key: String = r.get(0).map_err(sql)?;
        let row = Row {
            floor: r.get(1).map_err(sql)?,
            local: r.get(2).map_err(sql)?,
            class: r.get(3).map_err(sql)?,
            host: r.get(4).map_err(sql)?,
            payload: r.get(5).map_err(sql)?,
        };
        bytes += row.payload.len();
        if bytes > MAX_BODY || image.rows.insert(key, row).is_some() {
            return Err("Die Objektablage ist zu groß oder nicht eindeutig.".into());
        }
    }
    if image.rows.len() != count {
        return Err("Eine Objektzeile ist unvollständig oder zu groß.".into());
    }
    let rev = verify_chain(db, count, &image.content())?;
    Ok((image, rev))
}
// Das Fenster behält genau einen geprüften SQLite-Stand. Bei einer Änderung
// über eine zweite Verbindung oder am Datenträger wird der Stand verworfen.
// Ein neuer Prozess beginnt immer mit der vollständigen Prüfung.
#[derive(PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: std::time::SystemTime,
    created: Option<std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64),
}
fn stamp(path: &Path) -> Option<Stamp> {
    let m = fs::symlink_metadata(path).ok()?;
    if m.is_symlink() || !m.is_file() {
        return None;
    }
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        (m.dev(), m.ino())
    };
    Some(Stamp {
        length: m.len(),
        modified: m.modified().ok()?,
        created: m.created().ok(),
        #[cfg(unix)]
        identity,
    })
}
fn generation(c: &Connection) -> Result<i64> {
    c.query_row("PRAGMA data_version", [], |r| r.get(0))
        .map_err(sql)
}
pub(crate) struct Session {
    path: PathBuf,
    observed: Connection,
    stamp: Stamp,
    sequence: i64,
    base: Revision,
    pub(super) image: Image,
    doc: Doc,
    book: Book,
    pub(crate) encoded: usize,
    pub(crate) rows_read: usize,
    pub(crate) reused: bool,
}
impl Session {
    pub(crate) fn revision_fuer_inhalt(&self, inhalt: &str) -> Option<&Revision> {
        (self.image.content() == inhalt).then_some(&self.base)
    }
    fn matches(&self, path: &Path, expected: &Revision, db: &Connection) -> bool {
        if self.path != path
            || self.base != *expected
            || stamp(path).as_ref() != Some(&self.stamp)
            || generation(&self.observed).ok() != Some(self.sequence)
        {
            return false;
        }
        let query = "SELECT number,digest FROM revisions ORDER BY number DESC LIMIT 1";
        let result = db.query_row(query, [], |r| {
            Ok(Revision {
                number: r.get(0)?,
                digest: r.get(1)?,
            })
        });
        result.as_ref().is_ok_and(|r| r == expected)
    }
}
pub(crate) type Loaded = (Doc, Book, Revision, Option<Session>);
type Flag = std::sync::atomic::AtomicBool;
fn cancelled(stop: &Flag) -> Result<()> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        Err("Öffnen abgebrochen.".into())
    } else {
        Ok(())
    }
}
/// Noch kein freigegebener Modellstand. Nur jüngste Revisionsangaben für
/// den Abgleich eines lokalen, von der Datei unabhängigen Anzeigepuffers.
pub(crate) fn announced(db: &Connection) -> Result<(Revision, usize)> {
    schema_header(db)?;
    let (number,parent,content,saved,objects,written,removed):(u64,String,String,String,usize,usize,usize)=db.query_row(
        "SELECT number,parent,content,digest,objects,written,removed FROM revisions ORDER BY number DESC LIMIT 1",[],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))
    ).map_err(sql)?;
    if number == 0
        || number > MAX_REVISIONS
        || parent.len() > 64
        || content.len() != 64
        || objects > MAX_OBJECTS
        || written > objects
        || removed > MAX_OBJECTS
        || saved != digest(number, &parent, &content, objects, written, removed)
    {
        return Err(DAMAGED.into());
    }
    Ok((
        Revision {
            number,
            digest: saved,
        },
        objects,
    ))
}
/// Beim allerersten Aufruf ohne fertige Ansicht: Decken des Hauses und
/// die Wand- und Öffnungsgeometrie oben und im aktiven Geschoss. Kein
/// Maß wird aus diesem Teilstand abgelesen. Fehler verwerfen die Vorschau.
pub(crate) fn initial_floors(db: &Connection, stop: &Flag) -> Option<(Doc, Book)> {
    #[derive(serde::Deserialize)]
    struct Root {
        book: Part,
    }
    #[derive(serde::Deserialize)]
    struct Part {
        house: Option<crate::gebaeude::House>,
    }
    #[derive(serde::Deserialize)]
    struct Object {
        item: crate::kern::Item,
    }
    let bytes: Vec<u8> = db
        .query_row(
            "SELECT body FROM project WHERE id=1 AND length(body) BETWEEN 1 AND ?1",
            [MAX_PROJECT],
            |r| r.get(0),
        )
        .ok()?;
    let mut h = serde_json::from_slice::<Root>(&bytes).ok()?.book.house?;
    if h.levels.is_empty()
        || h.active >= h.levels.len()
        || h.levels.len() > crate::gebaeude::MAX_LEVELS
        || h.levels.iter().any(|f| !f.plan.items.is_empty())
    {
        return None;
    }
    let mut doc = Doc::default();
    let mut q=db.prepare("SELECT storey,body FROM objects WHERE storey IN (?1,?2) AND kind IN ('WALL','WINDOW','DOOR') AND length(body) BETWEEN 1 AND ?3 LIMIT 40001").ok()?;
    let mut rows = q
        .query(params![h.active, h.levels.len() - 1, MAX_ROW])
        .ok()?;
    let mut total = 0;
    while let Some(row) = rows.next().ok()? {
        if total % 256 == 0 {
            cancelled(stop).ok()?
        }
        let ix: usize = row.get(0).ok()?;
        let target: &mut Doc = if ix == h.active {
            &mut doc
        } else {
            &mut h.levels.get_mut(ix)?.plan
        };
        if target.items.len() >= 20000 {
            return None;
        }
        let b = row.get_ref(1).ok()?.as_blob().ok()?;
        let item = serde_json::from_slice::<Object>(b).ok()?.item;
        if item.kind != crate::kern::Kind::Wall && !item.kind.is_opening() {
            return None;
        }
        target.items.push(item);
        total += 1;
    }
    cancelled(stop).ok()?;
    h.check(&doc).ok()?;
    Some((
        doc,
        Book {
            house: Some(h),
            ..Default::default()
        },
    ))
}
pub(crate) fn load_open(
    path: &Path,
    stop: &Flag,
    initial: impl FnOnce(&Connection, &Revision, usize),
) -> Result<Loaded> {
    cancelled(stop)?;
    let before = stamp(path);
    let mut db = connect(path, false)?;
    let tx = db.transaction().map_err(sql)?;
    let (first, count) = announced(&tx)?;
    initial(&tx, &first, count);
    cancelled(stop)?;
    let (image, revision) = read_with_cancel(&tx, stop)?;
    if revision != first {
        return Err(CONFLICT.into());
    }
    let seq = generation(&tx)?;
    tx.commit().map_err(sql)?;
    cancelled(stop)?;
    let (doc, book) = image.restore_interruptible(stop)?;
    cancelled(stop)?;
    if before.is_none() || stamp(path) != before || generation(&db)? != seq {
        return Err(CONFLICT.into());
    }
    let session = before.map(|m| Session {
        path: path.to_owned(),
        observed: db,
        stamp: m,
        sequence: seq,
        base: revision.clone(),
        doc: doc.clone(),
        book: book.clone(),
        encoded: 0,
        rows_read: image.rows.len(),
        reused: false,
        image,
    });
    Ok((doc, book, revision, session))
}
pub(crate) fn load_active(path: &Path) -> Result<(Doc, Book, Revision, Option<Session>)> {
    let before = stamp(path);
    let mut db = connect(path, false)?;
    let tx = db.transaction().map_err(sql)?;
    let (image, revision) = read_checked(&tx)?;
    let seq = generation(&tx)?;
    tx.commit().map_err(sql)?;
    let (doc, book) = image.restore()?;
    let session = before
        .filter(|m| stamp(path).as_ref() == Some(m) && generation(&db).ok() == Some(seq))
        .map(|m| Session {
            path: path.to_owned(),
            observed: db,
            stamp: m,
            sequence: seq,
            base: revision.clone(),
            doc: doc.clone(),
            book: book.clone(),
            encoded: 0,
            rows_read: image.rows.len(),
            reused: false,
            image,
        });
    Ok((doc, book, revision, session))
}
pub fn load(path: &Path) -> Result<(Doc, Book, Revision)> {
    let (doc, book, revision, _) = load_active(path)?;
    Ok((doc, book, revision))
}
fn check_writes(
    tx: &Connection,
    image: &Image,
    old: &Image,
    header: bool,
    revision: &Revision,
    content: &str,
    changed: &[&str],
    deleted: &[&str],
) -> Result<()> {
    if header {
        let project: Vec<u8> = tx
            .query_row("SELECT body FROM project WHERE id=1", [], |r| r.get(0))
            .map_err(sql)?;
        if project != image.project {
            return Err(DAMAGED.into());
        }
    }
    let mut query = tx
        .prepare_cached("SELECT storey,local_id,kind,host,body FROM objects WHERE token=?1")
        .map_err(sql)?;
    for token in changed {
        let r = query
            .query_row([*token], |r| {
                Ok(Row {
                    floor: r.get(0)?,
                    local: r.get(1)?,
                    class: r.get(2)?,
                    host: r.get(3)?,
                    payload: r.get(4)?,
                })
            })
            .map_err(sql)?;
        if image.rows.get(*token) != Some(&r) {
            return Err(DAMAGED.into());
        }
    }
    for token in deleted {
        if query.exists([*token]).map_err(sql)? {
            return Err(DAMAGED.into());
        }
    }
    if image.rows.len()
        != old.rows.len() - deleted.len()
            + changed
                .iter()
                .filter(|k| !old.rows.contains_key(**k))
                .count()
        || verify_chain(tx, image.rows.len(), content)? != *revision
    {
        return Err(DAMAGED.into());
    }
    Ok(())
}
pub(super) struct Write {
    pub(super) report: Report,
    generation: i64,
    read: usize,
    reused: bool,
}
pub(super) fn groesse_pruefen(db: &Connection) -> Result<()> {
    let size: u64 = db
        .query_row(
            "SELECT page_size*page_count FROM pragma_page_size(),pragma_page_count()",
            [],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if size > LIMIT {
        return Err("Das Projekt überschreitet 512 MiB. Bitte separat speichern.".into());
    }
    Ok(())
}
fn write(
    db: &mut Connection,
    path: &Path,
    image: &Image,
    expected: Option<&Revision>,
    cache: Option<&Session>,
    replacements: Option<&[String]>,
) -> Result<Write> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    if expected.is_some() {
        super::fachstand::einzelmodell(&tx)?;
    }
    let result = write_in(&tx, path, image, expected, cache, replacements)?;
    tx.commit().map_err(sql)?;
    Ok(result)
}
/// Schreibt innerhalb einer bereits geöffneten Transaktion. Der Aufrufer
/// besitzt das Schreibrecht und schließt die Transaktion selbst ab.
pub(super) fn write_in(
    tx: &Connection,
    path: &Path,
    image: &Image,
    expected: Option<&Revision>,
    cache: Option<&Session>,
    replacements: Option<&[String]>,
) -> Result<Write> {
    // Erst nach Erwerb der Schreibsperre entscheiden, ob der Stand verwendbar ist.
    let verified = cache.filter(|s| expected.is_some_and(|r| s.matches(path, r, tx)));
    let full;
    let (old, base) = if let Some(session) = verified {
        (&session.image, session.base.clone())
    } else if let Some(expected) = expected {
        let (source, revision) = read_checked(tx)?;
        if *expected != revision {
            return Err(CONFLICT.into());
        }
        full = source;
        (&full, revision)
    } else {
        setup(tx)?;
        full = Image {
            project: Vec::new(),
            rows: Default::default(),
        };
        (
            &full,
            Revision {
                number: 0,
                digest: String::new(),
            },
        )
    };
    let changed_header = old.project != image.project;
    if changed_header {
        tx.execute("INSERT INTO project(id,body) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET body=excluded.body",[&image.project]).map_err(sql)?;
    }
    let mut deleted = Vec::new();
    let mut changed = Vec::new();
    // Bei unveränderter Objektliste wurde bereits vor dem Schreiben gegen den
    // geprüften Stand verglichen. Eine Fremdänderung erzwingt den Vollvergleich.
    if let Some(keys) = replacements.filter(|_| verified.is_some()) {
        changed.extend(keys.iter().map(String::as_str));
    } else {
        let mut erase = tx
            .prepare("DELETE FROM objects WHERE token=?1")
            .map_err(sql)?;
        for key in old.rows.keys().filter(|k| !image.rows.contains_key(*k)) {
            if erase.execute([key]).map_err(sql)? != 1 {
                return Err(CONFLICT.into());
            }
            deleted.push(key.as_str());
        }
        changed.extend(
            image
                .rows
                .iter()
                .filter(|(k, r)| old.rows.get(*k) != Some(*r))
                .map(|(k, _)| k.as_str()),
        );
    }
    {
        let mut upsert=tx.prepare("INSERT INTO objects(token,storey,local_id,kind,host,body) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(token) DO UPDATE SET storey=excluded.storey,local_id=excluded.local_id,kind=excluded.kind,host=excluded.host,body=excluded.body").map_err(sql)?;
        for &key in &changed {
            let row = image.rows.get(key).ok_or(DAMAGED)?;
            if upsert
                .execute(params![
                    key,
                    row.floor,
                    row.local,
                    row.class,
                    row.host,
                    row.payload
                ])
                .map_err(sql)?
                != 1
            {
                return Err(CONFLICT.into());
            }
        }
    }
    let objects = image.rows.len();
    let written = changed.len();
    let removed = deleted.len();
    let seq = generation(tx)?;
    let update = changed_header || written > 0 || removed > 0;
    let revision = if !update {
        base
    } else {
        let number = base.number + 1;
        if number > MAX_REVISIONS {
            return Err("Bitte für weitere Revisionen eine neue Projektdatei anlegen.".into());
        }
        let content = image.content();
        let digest = digest(number, &base.digest, &content, objects, written, removed);
        tx.execute("INSERT INTO revisions(number,parent,content,digest,objects,written,removed) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![number,base.digest,content,digest,objects,written,removed]).map_err(sql)?;
        let revision = Revision { number, digest };
        #[cfg(test)]
        if crate::dateien::simulated("voll", path) {
            return Err("Testlauf · Speicherplatz erschöpft.".into());
        }
        if verified.is_some() {
            check_writes(
                tx,
                image,
                old,
                changed_header,
                &revision,
                &content,
                &changed,
                &deleted,
            )?;
        } else {
            let (_, actual) = read_checked(tx)?;
            if actual != revision {
                return Err(DAMAGED.into());
            }
        }
        groesse_pruefen(tx)?;
        revision
    };
    Ok(Write {
        report: Report {
            revision,
            objects,
            written,
            removed,
        },
        generation: seq,
        read: if verified.is_some() {
            written
        } else {
            old.rows.len() + if update { objects } else { 0 }
        },
        reused: verified.is_some(),
    })
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
use crate::neu::install_new;
/// Ohne Vergleichsrevision darf ausschließlich eine neue Datei entstehen.
pub fn save(path: &Path, doc: &Doc, book: &Book, expected: Option<&Revision>) -> Result<Report> {
    save_active(path, doc, book, expected, &mut None)
}
pub(crate) fn save_active(
    path: &Path,
    doc: &Doc,
    book: &Book,
    expected: Option<&Revision>,
    cache: &mut Option<Session>,
) -> Result<Report> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("kplan"))
    {
        return Err("Für ein Modell im Format 2 bitte die Endung .kplan verwenden.".into());
    }
    if expected.is_none() && path.try_exists().map_err(|e| e.to_string())? {
        return Err("Dieses Ziel existiert bereits. Bitte einen neuen Dateinamen wählen.".into());
    }
    let patch = match cache.as_ref() {
        Some(s) if s.path == path && Some(&s.base) == expected && s.book == *book => {
            s.image.geometry_edit(&s.doc, doc, book)?
        }
        _ => None,
    };
    // Für die zügige Aktualisierung verschieben wir das bereits gelesene Bild.
    // Bei einer abgebrochenen Transaktion wird diese Arbeitskopie verworfen.
    let mut previous = cache.take();
    let (keys, full) = if let (Some(edits), Some(s)) = (patch, previous.as_mut()) {
        let mut list = Vec::with_capacity(edits.len());
        for (k, v) in edits {
            *s.image.rows.get_mut(&k).ok_or(DAMAGED)? = v;
            list.push(k);
        }
        (Some(list), None)
    } else {
        let model = BuildingModel::index(doc.clone(), book.clone())?;
        let full = Image::from_model(&model)?;
        full.verify(&model)?;
        (None, Some(full))
    };
    let image = full
        .as_ref()
        .or_else(|| previous.as_ref().map(|s| &s.image))
        .ok_or(DAMAGED)?;
    let encoded = keys.as_ref().map_or_else(|| image.rows.len(), Vec::len);
    let (result, watch) = if expected.is_some() {
        let mut db = connect(path, true)?;
        let result = write(
            &mut db,
            path,
            image,
            expected,
            previous.as_ref(),
            keys.as_deref(),
        )?;
        let watch = stamp(path)
            .filter(|_| generation(&db).ok() == Some(result.generation))
            .map(|m| (db, m, result.generation));
        (result, watch)
    } else {
        let temp = path.with_file_name(format!(".kionov-{}.kplan", crate::ausgabe::uid()));
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(|e| format!("Das neue Projekt konnte nicht vorbereitet werden. {e}"))?;
        let stage = Stage(temp);
        let result = {
            let mut db = connect(&stage.0, true)?;
            write(&mut db, &stage.0, image, None, None, None)?
        };
        let before = stamp(&stage.0);
        install_new(&stage.0,path).map_err(|e|format!("Die neue Datei konnte nicht sicher angelegt werden. Wähle einen freien Namen in einem beschreibbaren lokalen Ordner. {e}"))?;
        let watch = connect(path, false).ok().and_then(|db| {
            let seq = generation(&db).ok()?;
            let mark = stamp(path)?;
            if before.as_ref() != Some(&mark) {
                return None;
            }
            Some((db, mark, seq))
        });
        (result, watch)
    };
    let image = full
        .or_else(|| previous.map(|s| s.image))
        .expect("Modellbild der abgeschlossenen Transaktion");
    *cache = watch.map(|(observed, stamp, sequence)| Session {
        observed,
        stamp,
        sequence,
        path: path.into(),
        base: result.report.revision.clone(),
        image,
        doc: doc.clone(),
        book: book.clone(),
        encoded,
        rows_read: result.read,
        reused: result.reused,
    });
    Ok(result.report)
}
pub(super) fn read_old(source: &Path) -> Result<((Doc, Book), bool)> {
    regular(source, false)?;
    let mut bytes = Vec::new();
    fs::File::open(source)
        .and_then(|f| f.take(MAX_BODY as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Die Quelldatei konnte nicht gelesen werden. {e}"))?;
    if bytes.len() > MAX_BODY {
        return Err("Die JSON-Quelldatei überschreitet 256 MiB.".into());
    }
    crate::detail::decode_project(&bytes)
}
pub fn migrate(source: &Path, target: &Path) -> Result<Report> {
    let ((doc, book), _) = read_old(source)?;
    save(target, &doc, &book, None)
}
