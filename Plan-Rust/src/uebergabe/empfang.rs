//! Prüft ein Übergabepaket auf einem anderen Rechner. Gebraucht wird nur der
//! Ordner. Gelesen werden ausschließlich Dateien, die Manifest.json mit einem
//! einfachen Namen nennt.
use super::paket::{Manifest, Rolle, ART, MANIFEST, MAX, SCHEMA};
use super::*;
use crate::referenzen::sha256;
use std::io::Read;
use std::path::{Path, PathBuf};

const DATEIEN: usize = 400;

/// Ergebnis der Prüfung. Ohne Fehler ist das Paket vollständig und unverändert.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub ordner: PathBuf,
    pub manifest: Manifest,
    /// SHA-256 von Manifest.json, zum Vergleich mit dem Absender.
    pub summe: String,
    pub fehler: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Befund {
    /// Projektkopie des Pakets, wenn alles stimmt.
    pub fn projekt(&self) -> Option<PathBuf> {
        let d = self.manifest.dateien.iter().find(|d| d.rolle == Rolle::Projekt)?;
        self.fehler.is_empty().then(|| self.ordner.join(&d.name))
    }
}

/// Liest eine gewöhnliche Datei. `None` heißt: Sie fehlt.
fn lesen(pfad: &Path, name: &str, max: usize) -> R<Option<Vec<u8>>> {
    let meta = match std::fs::symlink_metadata(pfad) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{name} lässt sich nicht lesen. {e}")),
    };
    if !meta.file_type().is_file() {
        return Err(format!("{name} ist keine gewöhnliche Datei."));
    }
    let mut v = Vec::new();
    let f = std::fs::File::open(pfad).and_then(|f| f.take(max as u64 + 1).read_to_end(&mut v));
    f.map_err(|e| format!("{name} lässt sich nicht lesen. {e}"))?;
    Ok(Some(v))
}
/// Nur ein Name, kein Pfad. Das gilt auf jedem Betriebssystem gleich.
fn name_ok(t: &str) -> bool {
    let zeichen = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    (1..=160).contains(&t.len()) && t.chars().all(zeichen) && !t.starts_with('.') && !t.ends_with('.')
}
fn manifest_pruefen(m: &Manifest) -> R<()> {
    let mut namen = BTreeSet::new();
    let gut = (1..=DATEIEN).contains(&m.dateien.len())
        && m.dateien.iter().all(|d| name_ok(&d.name) && d.bytes <= MAX && summe_ok(&d.sha256) && namen.insert(d.name.to_lowercase()))
        && !namen.contains(&MANIFEST.to_lowercase())
        && !m.blaetter.is_empty();
    if gut {
        Ok(())
    } else {
        Err("Manifest.json enthält unzulässige Einträge.".into())
    }
}

/// Prüft den Ordner gegen sein Verzeichnis. Ohne lesbares Verzeichnis gibt es
/// kein Ergebnis, nur eine Meldung.
pub(crate) fn pruefen(ordner: &Path) -> R<Befund> {
    let roh = lesen(&ordner.join(MANIFEST), MANIFEST, 4 * 1024 * 1024)?;
    let roh = roh.ok_or("In diesem Ordner liegt kein Übergabepaket. Manifest.json fehlt.")?;
    let wert: serde_json::Value =
        serde_json::from_slice(&roh).map_err(|_| "Manifest.json ist beschädigt. Das Paket bitte neu anfordern.")?;
    if wert["art"] != ART {
        return Err("Manifest.json gehört nicht zu einem Übergabepaket. Eine Ausgabe des Planbuchs öffnet das Planbuch.".into());
    }
    if wert["schema"] != SCHEMA {
        return Err("Das Paket stammt aus einer anderen Programmversion. Bitte PLAN aktualisieren.".into());
    }
    let m: Manifest = serde_json::from_slice(&roh).map_err(|e| format!("Manifest.json ist unvollständig. {e}"))?;
    manifest_pruefen(&m)?;
    let mut b = Befund { ordner: ordner.into(), summe: sha256(&roh), manifest: m, fehler: Vec::new(), hinweise: Vec::new() };
    let mut projekt = None;
    let mut planbuch = None;
    for d in &b.manifest.dateien {
        match lesen(&ordner.join(&d.name), &d.name, d.bytes) {
            Err(e) => b.fehler.push(e),
            Ok(None) => b.fehler.push(format!("{} fehlt ({}).", d.name, d.rolle.titel())),
            Ok(Some(v)) if v.len() != d.bytes || sha256(&v) != d.sha256 => {
                b.fehler.push(format!("{} wurde nach der Ausgabe verändert ({}).", d.name, d.rolle.titel()));
            }
            Ok(Some(v)) => match d.rolle {
                Rolle::Projekt => projekt = Some(v),
                Rolle::Planbuchausgabe => planbuch = Some(d.sha256.clone()),
                _ => {}
            },
        }
    }
    b.fehler.extend(zusammenhang(&b.manifest, projekt.as_deref(), planbuch.as_deref()));
    let bekannt = |t: &str| t.eq_ignore_ascii_case(MANIFEST) || b.manifest.dateien.iter().any(|d| d.name.eq_ignore_ascii_case(t));
    let mut fremd: Vec<String> = std::fs::read_dir(ordner)
        .map_err(|e| e.to_string())?
        .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
        .filter(|t| !bekannt(t))
        .collect();
    fremd.sort();
    if !fremd.is_empty() {
        b.hinweise.push(format!("Nicht im Verzeichnis und nicht geprüft: {}", fremd.join(", ")));
    }
    Ok(b)
}

/// Gehören Blätter, Kosten und Projektkopie zum selben Stand?
fn zusammenhang(m: &Manifest, projekt: Option<&[u8]>, planbuch: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let zahl = |r: Rolle| m.dateien.iter().filter(|d| d.rolle == r).count();
    for r in [Rolle::Projekt, Rolle::Kosten, Rolle::Planbuchausgabe] {
        if zahl(r) != 1 {
            out.push(format!("Im Verzeichnis fehlt eine eindeutige Datei: {}.", r.titel()));
        }
    }
    if zahl(Rolle::Mengen) == 0 {
        out.push("Im Verzeichnis fehlen die Mengen.".into());
    }
    let mut belegt = BTreeSet::new();
    for b in &m.blaetter {
        let da = m.dateien.iter().any(|d| d.rolle == Rolle::Blatt && d.name == b.datei);
        if !da || !belegt.insert(&b.datei) {
            out.push(format!("Zum Blatt {} fehlt im Verzeichnis die eigene Datei.", b.nr));
        }
    }
    if zahl(Rolle::Blatt) != m.blaetter.len() {
        out.push("Zahl der Blätter und der Dateien stimmt nicht überein.".into());
    }
    if planbuch.is_some_and(|s| s != m.ausgabe.manifest) {
        out.push("Die Blätter gehören zu einer anderen Ausgabe des Planbuchs.".into());
    }
    let Some(bytes) = projekt else { return out };
    let book = match crate::detail::decode(bytes) {
        Ok((_, b)) => b,
        Err(e) => {
            out.push(format!("Die Projektkopie lässt sich nicht öffnen. {e}"));
            return out;
        }
    };
    if book.meta.uid != m.projekt.uid {
        out.push("Die Projektkopie gehört zu einem anderen Projekt.".into());
    }
    match book.sheets.letzte_ausgabe() {
        Err(e) => out.push(format!("In der Projektkopie fehlt die Ausgabe des Planbuchs. {e}")),
        Ok(a) => {
            if (a.nummer, &a.manifest) != (m.ausgabe.nummer, &m.ausgabe.manifest) {
                out.push(format!("Die Projektkopie enthält Ausgabe {:02}, das Paket nennt Ausgabe {:02}.", a.nummer, m.ausgabe.nummer));
            }
            for b in &m.blaetter {
                match a.blaetter.iter().find(|x| x.nr == b.nr) {
                    None => out.push(format!("Das Blatt {} fehlt in der Projektkopie.", b.nr)),
                    Some(x) if x.index != b.index => {
                        out.push(format!("{} · Im Paket Index {}, in der Projektkopie Index {}.", b.nr, b.index, x.index));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    let entfallen = book.uebergaben.pakete.get(&m.zweck).map(entfall::angaben).unwrap_or_default();
    if entfallen != m.entfallen {
        out.push("Die entfallenen Fächer passen nicht zur Projektkopie.".into());
    }
    let k = book.costs.leistungen.stand(&m.kosten.stand);
    let gleich = k.is_some_and(|s| s.datum == m.kosten.datum && s.kosten.as_ref().is_some_and(|k| k.netto == m.kosten.netto_cent));
    if !gleich {
        out.push(format!("Der Kostenstand „{}“ passt nicht zur Projektkopie.", m.kosten.stand));
    }
    out
}
