//! Der zuletzt ausgegebene Stand ist die Vergleichsbasis. Frühere Pakete
//! werden nie aktualisiert. Der Prüfwert des Manifests bleibt im Projekt.
use super::*;
use crate::{
    ausgabe::{self, Files},
    referenzen::sha256,
};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

const MANIFEST: &str = "Manifest.json";
const NAMES: [&str; 4] = [
    "Planbuch.pdf",
    "Projekt.kionov.json",
    "Aenderungen.txt",
    "Inter-Lizenz.txt",
];
const MAX: usize = 96 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub number: usize,
    pub date: String,
    pub manifest: String,
    pub sheets: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    code: String,
    hash: String,
    center: [f64; 2],
    floor: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetState {
    hash: String,
    index: String,
    views: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    parts: BTreeMap<String, Part>,
    pages: BTreeMap<String, SheetState>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    bytes: usize,
    sha256: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    project: String,
    issued: usize,
    date: String,
    author: String,
    changed_sheets: Vec<String>,
    files: Vec<File>,
}
pub(super) struct Release {
    pub title: String,
    pub notes: Vec<String>,
    pub sheets: Sheets,
    files: Files,
    source: String,
}
pub(super) fn digest(t: &impl Serialize) -> String {
    sha256(&serde_json::to_vec(t).unwrap_or_default())
}
pub(super) fn hex(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|c| c.is_ascii_hexdigit())
}
pub(super) fn validate(s: &Sheets) -> Result<(), String> {
    let valid = s.log.len() <= 256
        && s.log.iter().enumerate().all(|(i, e)| {
            e.number == i + 1
                && hex(&e.manifest)
                && e.sheets.len() <= 96
                && e.sheets.iter().all(|t| valid_text(t, 32))
                && ausgabe::date_ok(&e.date)
        });
    if !valid || s.last.is_some() == s.log.is_empty() {
        return Err("Ungültiges Planbuchprotokoll.".into());
    }
    if let Some(b) = &s.last {
        if b.parts.len() > crate::gebaeude::MAX_ELEMENTS
            || b.pages.len() > 48
            || b.pages.iter().any(|(id, p)| {
                !valid_text(id, 16)
                    || !hex(&p.hash)
                    || !valid_text(&p.index, 12)
                    || p.views.len() > 24
                    || p.views.iter().any(|h| !hex(h))
            })
            || b.parts.iter().any(|(id, v)| {
                !valid_text(id, 140)
                    || !valid_text(&v.code, 36)
                    || !hex(&v.hash)
                    || v.floor >= crate::gebaeude::MAX_LEVELS
                    || !v
                        .center
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 100_001.)
            })
        {
            return Err("Ausgabestand ist unvollständig oder ungültig.".into());
        }
    }
    Ok(())
}
pub(super) fn changed(s: &Sheets, nr: &str, i: usize, hash: &str) -> bool {
    s.last.as_ref().is_some_and(|r| {
        r.pages
            .get(nr)
            .and_then(|p| p.views.get(i))
            .is_none_or(|h| h != hash)
    })
}
pub(super) fn cloud(d: &mut Drawing, r: Rect) {
    let mut pts = Vec::new();
    for (a, b) in [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ] {
        let side = b - a;
        let n = (side.length() / 5.).ceil().clamp(1., 500.) as usize;
        let out = vec2(side.y, -side.x).normalized();
        for j in 0..n {
            for k in 0..8 {
                let u = k as f32 / 8.;
                pts.push(
                    a + side * ((j as f32 + u) / n as f32)
                        + out * (1.15 * (std::f32::consts::PI * u).sin()),
                );
            }
        }
    }
    pts.push(r.left_top());
    d.path(pts, 0xb54231, 0.24);
}
fn next(t: &str, n: usize) -> String {
    let bytes = t.as_bytes();
    if bytes.len() == 1 && (b'A'..b'Z').contains(&bytes[0]) {
        return char::from(bytes[0] + 1).to_string();
    }
    if let Ok(k) = t.parse::<u32>() {
        if k < u32::MAX {
            return format!("{:0w$}", k + 1, w = t.len());
        }
    }
    format!("R{n:02}")
}
fn parts(doc: &Doc, b: &Book) -> BTreeMap<String, Part> {
    let mut parts = BTreeMap::new();
    for i in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let d = b.house.as_ref().map_or(doc, |h| h.doc(doc, i));
        for w in &d.items {
            let name = match w.kind {
                Kind::Wall => "Wand",
                Kind::Window => "Fenster",
                Kind::Door => "Tür",
                Kind::Line => "Linie",
                Kind::Circle => "Kreis",
                Kind::Dim => "Maß",
                Kind::Light => "Licht",
                Kind::Air => "Luft",
            };
            let pos = (w.a + w.b) * 0.5;
            parts.insert(
                b.identity.part("item", w.id),
                Part {
                    code: format!("{name} {:02}", w.id),
                    hash: digest(&(w, b.walls.get(&w.id), b.windows.get(&w.id))),
                    center: [pos.x, pos.y],
                    floor: i,
                },
            );
        }
    }
    parts
}
fn delta(old: &Record, now: &Record, b: &Book) -> Vec<String> {
    let mut lines = Vec::new();
    for (id, new) in &now.parts {
        match old.parts.get(id) {
            Some(before) if before != new => {
                let [x, y] = before.center;
                let [u, v] = new.center;
                if (x - u).abs() + (y - v).abs() > 1e-6 {
                    lines.push(format!(
                        "{} · {} · Mitte ({x:.3} / {y:.3}) → ({u:.3} / {v:.3}) m",
                        new.code,
                        b.level_name(new.floor)
                    ));
                } else {
                    lines.push(format!(
                        "{} · {} · Maße oder Parameter geändert",
                        new.code,
                        b.level_name(new.floor)
                    ));
                }
            }
            None => lines.push(format!("{} · neu", new.code)),
            _ => {}
        }
    }
    for (id, prior) in &old.parts {
        if !now.parts.contains_key(id) {
            lines.push(format!("{} · entfernt", prior.code));
        }
    }
    lines
}
pub(super) fn prepare(doc: &Doc, b: &Book, s: &Sheets) -> Result<Release, String> {
    s.validate()?;
    b.meta.validate()?;
    if s.log.len() >= 256 {
        return Err("Das Protokoll enthält bereits 256 Ausgaben.".into());
    }
    let mut sheets = s.clone();
    let number = s.log.len() + 1;
    let title = format!("Ausgabe {number:02} · {} · {}", b.meta.code, b.meta.date);
    let mut notes = Vec::new();
    let mut affected = Vec::new();
    let mut record = Record {
        parts: parts(doc, b),
        ..Default::default()
    };
    for (i, p) in s.pages.iter().enumerate() {
        let l = layout::compose(doc, b, s, i)?;
        if let Some(e) = l.errors.first() {
            return Err(format!("{} · {e}", p.nr));
        }
        // PLN-05: Eine Ausgabe zeigt nie einen überholten Modellstand.
        if !l.veraltet.is_empty() {
            return Err(format!("{} · Das Blatt ist veraltet. Bitte vor der Ausgabe nachführen.", p.nr));
        }
        let views: Vec<_> = l.windows.iter().map(|w| w.stamp.clone()).collect();
        let hash = digest(&(
            &views,
            &p.name,
            p.format,
            &b.meta.project,
            &b.meta.author,
            &b.meta.date,
            &b.meta.code,
            b.meta.lang,
            s.terms,
            s.secondary,
            s.numbers,
            s.dates,
        ));
        let old = s.last.as_ref().and_then(|r| r.pages.get(&p.nr));
        let mut index = p.index.clone();
        if let Some(old) = old {
            if old.hash != hash && old.index == index {
                index = next(&index, number);
            }
        }
        if old.is_none_or(|q| q.hash != hash || q.index != index) {
            affected.push(p.nr.clone());
            let prior = old.map_or("neu".into(), |q| q.index.clone());
            notes.push(format!("{} · {} · {prior} → {index}", p.nr, p.name));
        }
        sheets.pages[i].index = index.clone();
        record
            .pages
            .insert(p.nr.clone(), SheetState { hash, index, views });
    }
    if let Some(last) = &s.last {
        for nr in last.pages.keys().filter(|n| !record.pages.contains_key(*n)) {
            affected.push(nr.clone());
            notes.push(format!("{nr} · Blatt entfernt"));
        }
        notes.extend(delta(last, &record, b));
    }
    if affected.is_empty() {
        return Err("Kein Blatt hat sich seit der letzten Ausgabe geändert.".into());
    }
    notes.push("Wolken kennzeichnen geänderte Ansichten. Entwurf ohne Ausführungsfreigabe.".into());
    let mut frozen = b.clone();
    frozen.sheets = sheets.clone();
    let data = layout::pdf(doc, &frozen, &sheets)?;
    let snapshot = crate::detail::encode(doc, &frozen);
    if snapshot.len() > 64 * 1024 * 1024 {
        return Err("Der Projektstand überschreitet die Ladegrenze von 64 MiB.".into());
    }
    crate::detail::decode(snapshot.as_bytes())
        .map_err(|e| format!("Projektstand lässt sich nicht erneut öffnen. {e}"))?;
    let report = format!("{title}\n{}\n\n{}\n", b.meta.author, notes.join("\n"));
    let mut files = vec![
        (NAMES[0].to_owned(), data),
        (NAMES[1].to_owned(), snapshot.into_bytes()),
        (NAMES[2].to_owned(), report.into_bytes()),
        (
            NAMES[3].to_owned(),
            include_bytes!("../../assets/Inter-Lizenz.txt").to_vec(),
        ),
    ];
    if files.iter().any(|(_, v)| v.len() > MAX) {
        return Err("Ausgabedatei über 96 MiB.".into());
    }
    let manifest = Manifest {
        schema: 1,
        project: b.meta.uid.clone(),
        issued: number,
        date: b.meta.date.clone(),
        author: b.meta.author.clone(),
        changed_sheets: affected.clone(),
        files: files
            .iter()
            .map(|(name, data)| File {
                name: name.clone(),
                bytes: data.len(),
                sha256: sha256(data),
            })
            .collect(),
    };
    let raw = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    sheets.log.push(Entry {
        number,
        date: b.meta.date.clone(),
        manifest: sha256(&raw),
        sheets: affected,
    });
    sheets.last = Some(record);
    sheets.validate()?;
    files.push((MANIFEST.into(), raw));
    Ok(Release {
        title,
        notes,
        sheets,
        files,
        source: digest(&(doc, b, s)),
    })
}
fn verify(
    expected: &Entry,
    mut read: impl FnMut(&str, usize) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let raw = read(MANIFEST, 128 * 1024)?;
    if sha256(&raw) != expected.manifest {
        return Err("Manifest fehlt, wurde verändert oder gehört zu einer anderen Ausgabe.".into());
    }
    let m: Manifest = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if m.schema != 1 || m.issued != expected.number || m.files.len() != NAMES.len() {
        return Err("Unvollständiges Manifest.".into());
    }
    for (file, name) in m.files.iter().zip(NAMES) {
        if file.name != name || file.bytes > MAX {
            return Err("Unzulässiger Dateieintrag im Manifest.".into());
        }
        // Nur feste lokale Dateinamen lesen. Keine Pfade aus Projektdaten übernehmen.
        let bytes = read(name, file.bytes)?;
        if bytes.len() != file.bytes || sha256(&bytes) != file.sha256 {
            return Err(format!(
                "{name} stimmt nicht mit dem freigegebenen Stand überein."
            ));
        }
    }
    Ok(())
}
pub(super) fn check_dir(expected: &Entry, dir: &Path) -> Result<(), String> {
    checked_files(expected, dir, false).map(|_| ())
}
fn checked_files(expected: &Entry, dir: &Path, keep: bool) -> Result<Files, String> {
    let mut files = vec![];
    verify(expected, |name, limit| {
        let p = dir.join(name);
        let meta = std::fs::symlink_metadata(&p)
            .map_err(|_| format!("{name} fehlt oder ist nicht lesbar."))?;
        if !meta.file_type().is_file() || meta.len() > limit as u64 {
            return Err(format!("{name} hat einen unerwarteten Typ oder Umfang."));
        }
        let mut v = vec![];
        std::fs::File::open(&p)
            .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut v))
            .map_err(|e| e.to_string())?;
        if keep {
            files.push((name.to_owned(), v.clone()));
        }
        Ok(v)
    })?;
    Ok(files)
}
// Die Baustelle erhält genau die geprüften Bytes der Ausgabe. Zwischen dem
// Prüfen und der Übergabe wird keine Datei erneut vom Datenträger gelesen.
impl Sheets {
    pub(crate) fn site_verify(&self, files: &Files) -> Result<(), String> {
        let entry = self.log.last().ok_or("Das Ausgaberegister ist leer.")?;
        verify(entry, |name, max| {
            files
                .iter()
                .find(|f| f.0 == name && f.1.len() <= max)
                .map(|f| f.1.clone())
                .ok_or_else(|| format!("{name} fehlt oder ist zu groß."))
        })
    }
    pub(crate) fn site_export(&self, dir: &Path) -> Result<Files, String> {
        checked_files(
            self.log
                .last()
                .ok_or("Bitte zuerst im Planbuch eine Ausgabe sichern.")?,
            dir,
            true,
        )
    }
    pub(crate) fn site_last(&self) -> Option<(usize, &str, &str)> {
        self.log
            .last()
            .map(|e| (e.number, e.date.as_str(), e.manifest.as_str()))
    }
    pub(crate) fn site_pages(&self) -> Vec<(String, String, String)> {
        self.pages
            .iter()
            .map(|p| (p.nr.clone(), p.name.clone(), p.index.clone()))
            .collect()
    }
    pub(crate) fn site_page_for(&self, ix: usize, id: u32) -> Option<String> {
        self.pages
            .iter()
            .find(|p| {
                p.views
                    .iter()
                    .any(|v| matches!(v.source,Source::Plan(n) if n==ix))
            })
            .or_else(|| {
                self.pages.iter().find(|p| {
                    p.views
                        .iter()
                        .any(|v| matches!(v.source,Source::Detail(n,_) if n==id))
                })
            })
            .map(|p| p.nr.clone())
    }
    pub(crate) fn site_stamp(&self) -> String {
        digest(&(
            &self.pages,
            self.secondary,
            self.terms,
            self.dates,
            self.numbers,
        ))
    }
    pub(crate) fn site_frozen(&self, d: &Doc, b: &Book) -> Result<(Sheets, Files), String> {
        let release = prepare(d, b, self)?;
        Ok((release.sheets, release.files))
    }
}
impl Release {
    pub fn save(self, p: &mut Plan, draft: &Sheets, folder: &Path) -> Result<String, String> {
        p.require_evidence()?;
        if self.source != digest(&(&p.doc, &p.book, draft)) {
            return Err("Modell seit der Vorschau geändert. Erneut prüfen.".into());
        }
        let entry = self.sheets.log.last().ok_or("Ausgabestand fehlt.")?;
        let key = format!("{}-Ausgabe-{:02}", p.book.meta.stem(), entry.number);
        let path = ausgabe::save_folder(folder, &key, self.files)?;
        check_dir(entry, &path)?;
        let mut b = p.book.clone();
        b.sheets = self.sheets;
        p.try_commit_all(p.doc.clone(), b, false).map_err(|e| {
            format!(
                "Paket in {} gespeichert. Protokoll im Projekt noch offen. {e}",
                path.display()
            )
        })?;
        Ok(format!("Gespeichert und geprüft · {}", path.display()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planbuchfreigabe_prueft_erneut_und_haelt_den_genehmigten_stand_fest() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_sheets();
        let dir = std::env::temp_dir().join(format!("pruefmappe-{}", ausgabe::uid()));
        std::fs::create_dir(&dir).unwrap();
        let project = dir.join("Modell.kplan");
        p.book.media = crate::aufnahme::dialog::probe::photo_sample(&project).unwrap();
        let study = &p.book.media.entries()[0];
        let f = &study.data.captures[0];
        let media = crate::aufnahme::depot::path(&project, &study.hashes[&f.id]).unwrap();
        p.save_to(&project, "kplan").unwrap();
        let run = |p: &mut Plan| {
            p.sheets.review = Some(prepare(&p.doc, &p.book, &p.sheets.draft).unwrap());
            let action = crate::aufnahme::dialog::ReleaseAction::Sheets(dir.clone());
            assert!(p.checked_release(&c, action).unwrap().is_none());
            let start = std::time::Instant::now();
            while p.recordings.open {
                let _ = c.run(Default::default(), |c| p.recordings_ui(c));
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        let original = std::fs::read(&media).unwrap();
        std::fs::write(&media, b"defekt").unwrap();
        run(&mut p);
        assert!(p.book.sheets.log.is_empty());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        assert!(p.sheets.review.is_none());
        std::fs::write(&media, original).unwrap();
        run(&mut p);
        assert_eq!(p.book.sheets.log.len(), 1, "{}", p.sheets.message);
        assert_eq!(p.sheets.draft, p.book.sheets);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        drop(p);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn verschobene_tuer_hat_wolke_und_altdateien_bleiben_unveraendert() {
        let mut p = Plan::new(&Context::default());
        p.sample_sheets();
        let old = prepare(&p.doc, &p.book, &p.book.sheets).unwrap();
        let original = old.files.clone();
        let (doc, book) = crate::detail::decode(&original[1].1).unwrap();
        assert_eq!(super::super::pdf(&doc, &book).unwrap(), original[0].1);
        p.book.sheets = old.sheets.clone();
        let expect = &p.book.sheets.log[0];
        let check = |files: &Files| {
            verify(expect, |name, _| {
                files
                    .iter()
                    .find(|f| f.0 == name)
                    .map(|p| p.1.clone())
                    .ok_or_else(|| format!("{name} fehlt."))
            })
        };
        check(&old.files).unwrap();
        assert!(check(&old.files[1..].to_vec())
            .unwrap_err()
            .contains("Planbuch.pdf"));
        let mut bad = old.files.clone();
        bad[0].1[1] ^= 1;
        assert!(check(&bad).is_err());
        let door = p.doc.items.iter_mut().find(|i| i.id == 13).unwrap();
        door.a.x += 0.1;
        door.b.x += 0.1;
        let new = prepare(&p.doc, &p.book, &p.book.sheets).unwrap();
        assert!(new
            .notes
            .iter()
            .any(|n| n.contains("Tür 13") && n.contains("Mitte")));
        assert_eq!(new.sheets.pages[0].index, "B");
        let preview = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
        assert!(preview
            .page
            .d
            .marks
            .iter()
            .any(|m| matches!(m, Mark::Path(_, 0xb54231, _))));
        assert_ne!(new.files[0].1, old.files[0].1);
        assert_eq!(old.files, original);
        check(&old.files).unwrap();
    }
}
