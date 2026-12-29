//! Gemeinsamer Planstand für Papier, Modell und Listen. Exportiert immer nur
//! übernommene Geometrie, nie noch ausstehende Zeichen- oder KI-Vorschläge.
use crate::{detail::Book, ifc_check, kern::Doc, mengen, planblatt, prueflauf};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
pub const LANG: [&str; 4] = ["DE", "IT", "EN", "FR"];
pub const SIZES: [&str; 3] = ["A3", "A2", "A1"];
pub const SCALES: [u32; 4] = [20, 50, 100, 200];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Meta {
    pub project: String,
    pub code: String,
    pub author: String,
    pub revision: String,
    pub uid: String,
    pub date: String,
    pub lang: usize,
    pub format: usize,
    pub scale: u32,
    pub door_mm: u32,
    pub sill_mm: u32,
}
impl Default for Meta {
    fn default() -> Self {
        Self {
            project: "Haus am Hof".into(),
            code: "A-101".into(),
            author: "KIONOV".into(),
            revision: "A".into(),
            uid: "KIONOV-MUSTER-HOF".into(),
            date: "2026-12-12".into(),
            lang: 0,
            format: 0,
            scale: 50,
            door_mm: 950,
            sill_mm: 800,
        }
    }
}
/// Kennung aus Uhrzeit und Prozess. Die Uhr steht zwischen zwei Aufrufen
/// manchmal still, deshalb ist die Zeit hier immer größer als die vorige.
pub fn uid() -> String {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::{SystemTime, UNIX_EPOCH};
    static ZULETZT: AtomicU64 = AtomicU64::new(0);
    let jetzt = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let mut vorher = ZULETZT.load(Relaxed);
    let neu = loop {
        let neu = jetzt.max(vorher + 1);
        match ZULETZT.compare_exchange_weak(vorher, neu, Relaxed, Relaxed) {
            Ok(_) => break neu,
            Err(stand) => vorher = stand,
        }
    };
    format!("K-{neu:x}-{:x}", std::process::id())
}
pub(crate) fn calendar() -> String {
    // Windows-Systemdatum am Rechner, ohne Netzwerk.
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(out: *mut [u16; 8]);
        }
        let mut v = [0u16; 8];
        unsafe { GetLocalTime(&mut v) };
        format!("{:04}-{:02}-{:02}", v[0], v[1], v[3])
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}
pub fn date_ok(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() || &s[4..5] != "-" || &s[7..8] != "-" {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        s[..4].parse::<u32>(),
        s[5..7].parse::<usize>(),
        s[8..].parse::<u32>(),
    ) else {
        return false;
    };
    y >= 1000
        && m > 0
        && m < 13
        && d > 0
        && d <= [
            0,
            31,
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][m]
}
impl Meta {
    pub fn t(
        &self,
        de: &'static str,
        it: &'static str,
        en: &'static str,
        fr: &'static str,
    ) -> &'static str {
        [de, it, en, fr][self.lang.min(3)]
    }
    pub fn project(title: &str) -> Self {
        Self {
            uid: uid(),
            project: title.chars().filter(|c| !c.is_control()).take(54).collect(),
            date: calendar(),
            door_mm: 0,
            sill_mm: 0,
            author: "–".into(),
            ..Self::default()
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.lang >= 4 || self.format >= 3 || !SCALES.contains(&self.scale) {
            return Err("Ausgabesprache, Blattformat oder Maßstab ungültig.".into());
        }
        if self.door_mm > 5000 || self.sill_mm > 5000 {
            return Err("Projektziele auf 0 bis 5000 mm begrenzen.".into());
        }
        for (n, v, limit) in [
            ("Projekt", &self.project, 54),
            ("Kürzel", &self.author, 24),
            ("Plannummer", &self.code, 18),
            ("Index", &self.revision, 7),
            ("Projekt-ID", &self.uid, 96),
        ] {
            if v.trim().is_empty() || v.chars().any(|c| c.is_control()) || v.chars().count() > limit
            {
                return Err(format!("{n} hat keinen gültigen Eintrag."));
            }
        }
        if !date_ok(&self.date) {
            return Err("Ein gültiges Datum als JJJJ-MM-TT eingeben.".into());
        }
        Ok(())
    }
    pub fn changes(&self, b: &Self) -> Vec<String> {
        let mut d = Vec::new();
        for (title, v, u) in [
            ("Projekt", self.project.clone(), b.project.clone()),
            ("Plan", self.code.clone(), b.code.clone()),
            ("Bearbeitung", self.author.clone(), b.author.clone()),
            ("Datum", self.date.clone(), b.date.clone()),
            ("Index", self.revision.clone(), b.revision.clone()),
            ("Sprache", LANG[self.lang].into(), LANG[b.lang].into()),
            ("Blatt", SIZES[self.format].into(), SIZES[b.format].into()),
            (
                "Maßstab",
                format!("1:{}", self.scale),
                format!("1:{}", b.scale),
            ),
            (
                "Türöffnung",
                format!("{} mm", self.door_mm),
                format!("{} mm", b.door_mm),
            ),
            (
                "Brüstung",
                format!("{} mm", self.sill_mm),
                format!("{} mm", b.sill_mm),
            ),
        ] {
            if v != u {
                d.push(format!("{title}   {v} → {u}"))
            }
        }
        if self.uid != b.uid {
            d.push("Neues Projekt mit eigenen IFC-Kennungen".into())
        }
        d
    }
    pub fn stem(&self) -> String {
        let safe = |s: &str| {
            s.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect::<String>()
        };
        format!(
            "Plan-{}-{}-{}",
            safe(&self.code),
            safe(&self.revision),
            LANG[self.lang]
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Change {
    pub prior: Meta,
    pub suggested: Option<Meta>,
    pub result: Meta,
    pub request: String,
}
pub type Files = Vec<(String, Vec<u8>)>;
pub fn package(d: &Doc, b: &Book) -> Result<Files, String> {
    let m = &b.meta;
    m.validate()?;
    let key = m.stem();
    let pdf = planblatt::pdf_all(d, b, m)?;
    let (ifc, inventory) = ifc_check::checked(d, b, m)?;
    let mut files = vec![
        (format!("{key}.pdf"), pdf),
        (format!("{key}.ifc"), ifc.into_bytes()),
    ];
    let tabs = crate::hausgruppe::mengen::tabellen(d, b, m, &Default::default()); // BIM-40
    for (name, t) in ["Rooms", "Quantities", "Openings"].iter().zip(tabs.iter()) {
        files.push((format!("{key}-{name}.csv"), mengen::csv(t, m).into_bytes()));
    }
    files.extend(crate::hausgruppe::mengen::dateien(d, b, m)?); // BIM-40
    if !b.volumes.footings.is_empty() {
        files.push((
            format!("{key}-Foundations.csv"),
            b.volumes.footings.schedule(b, m)?,
        ));
        files.push((
            format!("{key}-Foundations.pdf"),
            b.volumes.footings.pdf(b, m)?,
        ));
    }
    let issues = prueflauf::issues(d, b, m);
    let note = prueflauf::report(&issues, m);
    files.extend(b.network.delivery(d, b)?);
    files.extend(crate::elektro::verzeichnis(d, b)?); // ELT-06
    files.extend(crate::elektro::stromlauf_dateien(d, b)?); // ELT-09
    if let Some(g) = &b.coordinates {
        files.extend(g.report()?);
    }
    if let Some(rows) = b.structure.csv(d, b) {
        files.push(("Projektstruktur.csv".into(), rows));
    }
    files.push((format!("{key}-Pruefung.txt"), note.into_bytes()));
    let manifest = serde_json::json!({"project":m,"sheets":b.house.as_ref().map_or(1,|h|h.levels.len()),"schema":inventory.schema,"entities":inventory.n,"counts":inventory.kinds,"issues":issues.len(),"status":"DRAFT","files":files.iter().map(|(n,v)|serde_json::json!({"name":n,"bytes":v.len()})).collect::<Vec<_>>()});
    files.push((
        "Manifest.json".into(),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    ));
    Ok(files)
}
pub fn save_folder(parent: &Path, key: &str, files: Files) -> Result<PathBuf, String> {
    // Erst ein vollständig geschriebenes Paket erhält den gewählten Namen.
    fn local(name: &str) -> bool {
        let mut parts = Path::new(name).components();
        matches!(parts.next(), Some(std::path::Component::Normal(_))) && parts.next().is_none()
    }
    let mut names = std::collections::BTreeSet::new();
    if !local(key)
        || files.is_empty()
        || files
            .iter()
            .any(|(f, _)| !local(f) || !names.insert(f.to_lowercase()))
    {
        return Err("Ungültige Dateinamen im Ausgabepaket.".into());
    }
    let stage = parent.join(format!(".kionov-{}.unvollstaendig", uid()));
    std::fs::create_dir(&stage).map_err(|e| e.to_string())?;
    for (name, bytes) in &files {
        crate::dateien::publish(&stage.join(name), bytes, |_| Ok(()))?;
        #[cfg(test)]
        if crate::dateien::simulated("paket", parent) {
            std::process::exit(86)
        }
    }
    for i in 0..1000 {
        let folder = parent.join(if i == 0 {
            key.to_owned()
        } else {
            format!("{key}-{i:02}")
        });
        if folder.try_exists().map_err(|e| e.to_string())? {
            continue;
        }
        match std::fs::rename(&stage, &folder) {
            Ok(()) => return Ok(folder),
            Err(_) if folder.exists() => continue,
            Err(e) => {
                return Err(format!(
                    "Paket noch nicht veröffentlicht. {} · {e}",
                    stage.display()
                ))
            }
        }
    }
    Err("Bitte einen anderen Ausgabeordner wählen.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kennungen_sind_auch_gleichzeitig_eindeutig() {
        let faeden: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| (0..5000).map(|_| uid()).collect::<Vec<_>>()))
            .collect();
        let alle: Vec<String> = faeden.into_iter().flat_map(|f| f.join().unwrap()).collect();
        let verschieden: std::collections::BTreeSet<_> = alle.iter().collect();
        assert_eq!((alle.len(), verschieden.len()), (40_000, 40_000));
    }
    #[test]
    fn dates_and_names() {
        assert!(!date_ok("2026-02-29"));
        assert!(date_ok("2028-02-29"));
        assert!(!date_ok("2026-09-31"));
        assert!(!date_ok("2026-12-00"));
        let mut m = Meta::project("Haus");
        m.code = "../Gebäude".into();
        assert!(!m.stem().contains('/'));
        assert_ne!(m.uid, uid());
    }
}
