//! Der zuletzt ausgegebene Stand ist die Vergleichsbasis. Frühere Pakete
//! werden nie aktualisiert. Der Prüfwert des Manifests bleibt im Projekt.
use super::fassung::{self, Fassung, Freigabe, Revision};
use super::ausfuehrungsblatt::{self, Status, Vermerk};
use super::vergleich::Bereich;
use super::vorpruefung::Punkt;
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
    /// Blätter mit neuem Index. Leer, wenn sich nur die Darstellung änderte.
    pub sheets: Vec<String>,
    /// PLN-11: Blätter und Modell dieser Ausgabe. Ältere Ausgaben stehen nur
    /// in ihrem Paketordner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fassung: Option<Fassung>,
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
impl Record {
    /// War das Blatt in der letzten Ausgabe?
    pub fn hat(&self, nr: &str) -> bool {
        self.pages.contains_key(nr)
    }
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
    /// PLN-11: Name der prüfenden Person.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    approved_by: String,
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
                && e.sheets.len() <= 2 * BLAETTER
                && e.sheets.iter().all(|t| valid_text(t, 32))
                && ausgabe::date_ok(&e.date)
        });
    if !valid || s.last.is_some() == s.log.is_empty() {
        return Err("Ungültiges Planbuchprotokoll.".into());
    }
    if let Some(b) = &s.last {
        if b.parts.len() > crate::gebaeude::MAX_ELEMENTS
            || b.pages.len() > BLAETTER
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
/// Hatte das Blatt bei der letzten Ausgabe mehr Ansichten?
pub(super) fn weniger(s: &Sheets, nr: &str, ansichten: usize) -> bool {
    s.last.as_ref().and_then(|r| r.pages.get(nr)).is_some_and(|p| p.views.len() > ansichten)
}
/// Index, den ein inhaltlich geändertes Blatt bei der nächsten Ausgabe trägt.
/// Ein schon von Hand geänderter Index gilt.
pub(super) fn kuenftig(s: &Sheets, p: &Sheet) -> String {
    match s.last.as_ref().and_then(|r| r.pages.get(&p.nr)) {
        Some(alt) if alt.index == p.index => next(&p.index, s.log.len() + 1),
        _ => p.index.clone(),
    }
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
                    // DET-02: Ein eigener Freiraum zählt zum Fenster.
                    hash: match b.freiraeume.zu(w.id) {
                        Some(f) => digest(&(w, b.walls.get(&w.id), b.windows.get(&w.id), f)),
                        None => digest(&(w, b.walls.get(&w.id), b.windows.get(&w.id))),
                    },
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
/// Was die nächste Ausgabe an einem Blatt ändert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Folge {
    /// Das Blatt wird zum ersten Mal ausgegeben.
    Erste,
    /// Das Modell oder der Inhalt hat sich geändert.
    Inhalt,
    /// Nur der Index ist von Hand geändert.
    Index,
    /// Nur Titel, Platz, Format, Datum oder Maßstab. Der Index bleibt.
    Darstellung,
    Gleich,
}
/// PLN-11: Vergleich eines Blatts mit der letzten Ausgabe.
#[derive(Clone, Debug)]
pub(super) struct Blattabgleich {
    pub nr: String,
    pub name: String,
    pub vorher: Option<String>,
    /// Index der nächsten Ausgabe.
    pub index: String,
    pub folge: Folge,
    /// Geänderte Ansichten in Worten.
    pub was: Vec<String>,
    /// Kurztext, falls keiner eingetragen ist.
    pub vorschlag: String,
    pub bereiche: Vec<Bereich>,
    /// Nur Prüfsummen, weil die letzte Ausgabe aus einer früheren Version stammt.
    pub grob: bool,
    /// PLN-18: Stand eines Ausführungsplans. Entwürfe haben keinen.
    pub status: Option<Status>,
    pub offen: Vec<Punkt>,
    planliste: bool,
    stempel: SheetState,
}
impl Blattabgleich {
    /// Bekommt das Blatt eine neue Zeile im Plankopf?
    pub fn neue_zeile(&self) -> bool {
        matches!(self.folge, Folge::Erste | Folge::Inhalt | Folge::Index)
    }
}
fn kurz(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= fassung::KURZTEXT {
        return t;
    }
    t.chars().take(fassung::KURZTEXT - 1).chain(['…']).collect()
}
/// Vergleicht alle Blätter mit der letzten Ausgabe. Ändert nichts.
pub(super) fn abgleichen(doc: &Doc, b: &Book, s: &Sheets) -> Result<Vec<Blattabgleich>, String> {
    s.validate()?;
    b.meta.validate()?;
    let mut m = b.meta.clone();
    m.lang = s.terms.unwrap_or(m.lang);
    let mut out = Vec::new();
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
        // PLN-18: Entwurfsblätter behalten ihre Prüfsumme.
        let hash = match &p.ausfuehrung {
            Some(a) => digest(&(hash, a.papier, &s.kopf)),
            None => hash,
        };
        let old = s.last.as_ref().and_then(|r| r.pages.get(&p.nr));
        let was = &l.abgleich.was;
        let folge = match old {
            None => Folge::Erste,
            Some(_) if !was.is_empty() => Folge::Inhalt,
            Some(q) if q.index != p.index => Folge::Index,
            Some(q) if q.hash != hash => Folge::Darstellung,
            Some(_) => Folge::Gleich,
        };
        let index = if folge == Folge::Inhalt { kuenftig(s, p) } else { p.index.clone() };
        let vorschlag = match folge {
            Folge::Erste => m.t("Erste Ausgabe", "Prima emissione", "First issue", "Première émission").to_owned(),
            Folge::Inhalt => kurz(&was.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(", ")),
            Folge::Index => m.t("Neu ausgegeben", "Nuova emissione", "Reissued", "Nouvelle émission").to_owned(),
            _ => String::new(),
        };
        out.push(Blattabgleich {
            nr: p.nr.clone(),
            name: p.name.clone(),
            vorher: old.map(|q| q.index.clone()),
            index: index.clone(),
            folge,
            was: was.iter().map(|(ansicht, t)| format!("{ansicht} · {t}")).collect(),
            vorschlag,
            bereiche: l.abgleich.bereiche,
            grob: l.abgleich.grob,
            status: l.status,
            offen: l.offen,
            planliste: planliste::auf(p),
            stempel: SheetState { hash, index, views },
        });
    }
    let entfallen = s.last.as_ref().is_some_and(|r| r.pages.keys().any(|nr| !out.iter().any(|a| a.nr == *nr)));
    let bewegt = entfallen || out.iter().any(Blattabgleich::neue_zeile);
    planliste_nachziehen(s, &mut out, bewegt);
    Ok(out)
}
/// PLN-12, KOD-07: Bauteile, die seit der letzten Ausgabe neu, geändert oder
/// entfernt sind, in denselben Worten wie im Änderungsbericht.
pub(super) fn seit_ausgabe(doc: &Doc, b: &Book, s: &Sheets) -> Vec<String> {
    let heute = Record { parts: parts(doc, b), ..Default::default() };
    s.last.as_ref().map_or_else(Vec::new, |last| delta(last, &heute, b))
}
/// PLN-12, KOD-07: Ausgegebene Blätter, die das Planbuch nicht mehr enthält.
pub(super) fn entfallen(s: &Sheets, blaetter: &[Blattabgleich]) -> Vec<String> {
    let da = |nr: &str| blaetter.iter().any(|a| a.nr == nr);
    s.last.iter().flat_map(|r| r.pages.keys()).filter(|nr| !da(nr)).cloned().collect()
}
/// PLN-18: Ändert sich ein anderes Blatt, bekommt auch die Planliste einen neuen
/// Index. Nur ihr letzter Stand nennt die gültigen Blätter.
fn planliste_nachziehen(s: &Sheets, blaetter: &mut [Blattabgleich], bewegt: bool) {
    for (a, p) in blaetter.iter_mut().zip(&s.pages) {
        if !bewegt || !a.planliste || a.neue_zeile() {
            continue;
        }
        a.folge = Folge::Inhalt;
        a.index = kuenftig(s, p);
        a.stempel.index = a.index.clone();
        a.was = vec!["Einträge der Planliste geändert".into()];
        a.vorschlag = "Einträge geändert".into();
    }
}
/// Bereitet eine Ausgabe vor. Geschrieben und eingetragen wird sie erst mit
/// [`Release::save`]. `freigabe` nennt die Person, die geprüft hat.
pub(super) fn prepare(doc: &Doc, b: &Book, s: &Sheets, freigabe: &Freigabe) -> Result<Release, String> {
    prepare_mit(doc, b, s, freigabe, &BTreeSet::new())
}
/// PLN-18: Wie [`prepare`]. Die Blätter in `frei` gibt dieselbe Person zur
/// Ausführung frei. Mit offenen Punkten geht das nicht.
pub(super) fn prepare_mit(doc: &Doc, b: &Book, s: &Sheets, freigabe: &Freigabe, frei: &BTreeSet<String>) -> Result<Release, String> {
    if s.log.len() >= 256 {
        return Err("Das Protokoll enthält bereits 256 Ausgaben.".into());
    }
    let mut blaetter = abgleichen(doc, b, s)?;
    for nr in frei {
        let a = blaetter.iter().find(|a| a.nr == *nr).ok_or_else(|| format!("Das Blatt {nr} fehlt im Planbuch."))?;
        if a.status.is_none() {
            return Err(format!("{nr} · Zur Ausführung lassen sich nur Ausführungspläne freigeben."));
        }
        if let Some(p) = a.offen.first() {
            return Err(format!("{nr} · Mit offenen Punkten ist keine Freigabe möglich. {}", p.befund.text));
        }
    }
    planliste_nachziehen(s, &mut blaetter, !frei.is_empty());
    let mut sprache = b.meta.clone();
    sprache.lang = s.terms.unwrap_or(sprache.lang);
    let mut sheets = s.clone();
    let number = s.log.len() + 1;
    let title = format!("Ausgabe {number:02} · {} · {}", b.meta.code, b.meta.date);
    let mut notes = vec![format!("Geprüft und freigegeben von {}", freigabe.person())];
    let mut affected = Vec::new();
    let mut bereiche = BTreeMap::new();
    let mut anders = false;
    let mut record = Record {
        parts: parts(doc, b),
        ..Default::default()
    };
    let mut anders_frei = Vec::new();
    let mut geprueft = Vec::new();
    for (p, a) in sheets.pages.iter_mut().zip(blaetter) {
        anders |= a.folge != Folge::Gleich;
        if a.neue_zeile() {
            p.index = a.index.clone();
            let text = std::mem::take(&mut p.aenderung);
            let text = if text.trim().is_empty() { a.vorschlag.clone() } else { text.trim().to_owned() };
            let prior = a.vorher.as_deref().unwrap_or("neu");
            notes.push(format!("{} · {} · {prior} → {} · {text}", p.nr, p.name, a.index));
            notes.extend(a.was.iter().map(|w| format!("{} · {w}", p.nr)));
            affected.push(p.nr.clone());
            fassung::eintragen(
                p,
                Revision {
                    index: a.index.clone(),
                    datum: b.meta.date.clone(),
                    text,
                    geprueft: freigabe.person().to_owned(),
                },
            );
        } else if a.folge == Folge::Darstellung {
            notes.push(format!("{} · {} · Nur die Darstellung ist geändert, Index {} bleibt", p.nr, p.name, a.index));
        }
        if a.grob && a.folge == Folge::Inhalt {
            notes.push(format!(
                "{} · Die letzte Ausgabe stammt aus einer früheren Programmversion. Markiert ist die ganze Ansicht.",
                p.nr
            ));
        }
        geprueft.push((a.stempel.views.clone(), a.offen.len()));
        if !a.bereiche.is_empty() {
            bereiche.insert(p.nr.clone(), a.bereiche);
        }
        record.pages.insert(p.nr.clone(), a.stempel);
    }
    // PLN-18: Eine Freigabe gilt nur für den Inhalt, den jemand geprüft hat.
    // Die Planliste nennt die neuen Indizes, deshalb erst nach allen Blättern.
    let liste = planliste::inhalt(&sheets);
    for (p, (mut ansichten, offen)) in sheets.pages.iter_mut().zip(geprueft) {
        if p.ausfuehrung.is_none() {
            continue;
        }
        if planliste::auf(p) {
            ansichten.push(liste.clone());
        }
        let inhalt = ausfuehrungsblatt::inhalt(&s.kopf, p, &sprache, &ansichten);
        let (nr, index) = (p.nr.clone(), p.index.clone());
        if let Some(x) = &mut p.ausfuehrung {
            if frei.contains(&nr) {
                anders = true;
                anders_frei.push(format!("{nr} · Index {index} · Zur Ausführung freigegeben"));
                if !affected.contains(&nr) {
                    affected.push(nr.clone());
                }
                x.freigabe = Some(Vermerk { person: freigabe.person().to_owned(), datum: b.meta.date.clone(), index, inhalt });
            } else if x.freigabe.as_ref().is_some_and(|v| v.inhalt != inhalt) {
                x.freigabe = None;
                anders_frei.push(format!("{nr} · Die frühere Freigabe gilt nicht mehr"));
            }
        }
        if offen > 0 {
            let punkte = if offen == 1 { "offener Punkt" } else { "offene Punkte" };
            anders_frei.push(format!("{nr} · Vorabzug, {offen} {punkte}"));
        }
    }
    if let Some(last) = &s.last {
        for nr in last.pages.keys().filter(|n| !record.hat(n)) {
            affected.push(nr.clone());
            notes.push(format!("{nr} · Blatt entfernt"));
        }
        notes.extend(delta(last, &record, b));
    }
    if affected.is_empty() && !anders {
        return Err("Kein Blatt hat sich seit der letzten Ausgabe geändert.".into());
    }
    if !bereiche.is_empty() {
        notes.push("Wolken zeigen geänderte Linien, Rahmen geänderte Angaben.".into());
    }
    notes.append(&mut anders_frei);
    notes.push(if frei.is_empty() {
        "Entwurf ohne Ausführungsfreigabe.".into()
    } else {
        "Zur Ausführung freigegeben sind nur die genannten Blätter.".into()
    });
    // Die Projektkopie braucht nur die letzte Fassung als Vergleich. Frühere
    // Ausgaben liegen in ihren eigenen Paketen.
    let mut frozen = b.clone();
    frozen.sheets = sheets.clone();
    let frueher = frozen.sheets.log.len().saturating_sub(1);
    for e in &mut frozen.sheets.log[..frueher] {
        e.fassung = None;
    }
    frozen.sheets.aufraeumen();
    let data = layout::pdf(doc, &frozen, &frozen.sheets)?;
    let snapshot = crate::detail::encode(doc, &frozen);
    if snapshot.len() > 64 * 1024 * 1024 {
        return Err("Der Projektstand überschreitet die Ladegrenze von 64 MiB.".into());
    }
    crate::detail::decode(snapshot.as_bytes())
        .map_err(|e| format!("Projektstand lässt sich nicht erneut öffnen. {e}"))?;
    let stand = stand::festhalten(&mut sheets, doc, b)?;
    let fassung = Fassung {
        person: freigabe.person().to_owned(),
        stand,
        blaetter: sheets.pages.clone(),
        secondary: s.secondary,
        terms: s.terms,
        dates: s.dates,
        numbers: s.numbers,
        kopf: s.kopf.clone(),
        bereiche,
        pdf: sha256(&data),
    };
    sheets.log.push(Entry {
        number,
        date: b.meta.date.clone(),
        manifest: String::new(),
        sheets: affected.clone(),
        fassung: Some(fassung),
    });
    for nr in fassung::platz_schaffen(&mut sheets) {
        notes.push(format!("Ausgabe {nr:02} wird aus Platzgründen nur noch aus ihrem Paketordner geöffnet."));
    }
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
        approved_by: freigabe.person().to_owned(),
        changed_sheets: affected,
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
    if let Some(e) = sheets.log.last_mut() {
        e.manifest = sha256(&raw);
    }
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
pub(super) fn checked_files(expected: &Entry, dir: &Path, keep: bool) -> Result<Files, String> {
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
    /// Ausgabe für Beispiele der Baustelle, `person` hat sie freigegeben.
    pub(crate) fn site_frozen(&self, d: &Doc, b: &Book, person: &str) -> Result<(Sheets, Files), String> {
        let release = prepare(d, b, self, &Freigabe::neu(person)?)?;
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
    fn pruefer() -> Freigabe {
        Freigabe::neu("Mara Beispiel").unwrap()
    }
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
            p.sheets.review = Some(prepare(&p.doc, &p.book, &p.sheets.draft, &pruefer()).unwrap());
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
        let old = prepare(&p.doc, &p.book, &p.book.sheets, &pruefer()).unwrap();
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
        let new = prepare(&p.doc, &p.book, &p.book.sheets, &pruefer()).unwrap();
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
