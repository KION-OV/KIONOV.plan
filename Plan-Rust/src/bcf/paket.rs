//! Aufbau eines BCF-Pakets in den Schemaversionen 2.1 und 3.0.
//!
//! | Inhalt | 2.1 | 3.0 |
//! |---|---|---|
//! | Kommentare | `Markup/Comment` | `Markup/Topic/Comments/Comment` |
//! | Blickpunkte | `Markup/Viewpoints` | `Markup/Topic/Viewpoints/ViewPoint` |
//! | Dateibezug | `Header/File`, `isExternal` | `Header/Files/File`, `IsExternal` |
//! | Kamera | ohne Seitenverhältnis | mit `AspectRatio` |
//! | Wertelisten | freie Werte | `extensions.xml` |
//!
//! Ein Paket behält seine Version. Eine Umwandlung findet nicht statt.
mod aendern;
use super::{
    baum::{Dokument, Element},
    blick::Kamera,
    ifc_kennung, uuid,
};
use crate::referenzen::austausch;
pub(crate) use aendern::{Aenderung, NeuesThema, Urheber};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const MAX_BLICKE: usize = 100;

/// Statuswerte für neue Pakete und solche ohne eigene Werteliste.
pub(crate) const STATUS: [&str; 3] = ["Open", "In Progress", "Closed"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Version {
    #[default]
    V21,
    V30,
}
impl Version {
    pub fn text(self) -> &'static str {
        match self {
            Self::V21 => "2.1",
            Self::V30 => "3.0",
        }
    }
    pub fn endung(self) -> &'static str {
        match self {
            Self::V21 => "bcfzip",
            Self::V30 => "bcf",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kommentar {
    pub autor: String,
    pub zeit: String,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Blickpunkt {
    pub guid: String,
    /// Voller Pfad des Vorschaubilds im Paket.
    pub bild: Option<String>,
    pub kamera: Option<Kamera>,
    /// Ausgewählte Bauteile, wie im Paket angegeben.
    pub objekte: Vec<String>,
    /// Weitere Bezüge aus Sichtbarkeit und Einfärbung.
    pub weitere: usize,
    pub hinweis: Option<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct Thema {
    ordner: String,
    markup: Dokument,
    geaendert: bool,
    blicke: Vec<Blickpunkt>,
}
#[derive(Clone, Debug)]
pub(crate) struct Paket {
    pub version: Version,
    pub hinweise: Vec<String>,
    dateien: BTreeMap<String, Arc<[u8]>>,
    themen: Vec<Arc<Thema>>,
    /// Statuswerte aus `extensions.xml`, bei 2.1 leer.
    status: Vec<String>,
}

fn dokument(dateien: &BTreeMap<String, Arc<[u8]>>, name: &str) -> Result<Dokument, String> {
    let roh = dateien
        .get(name)
        .ok_or_else(|| format!("{name} fehlt im BCF-Paket."))?;
    Dokument::lesen(roh).map_err(|e| format!("{name}. {e}"))
}

impl Thema {
    fn topic(&self) -> &Element {
        // Beim Lesen und Anlegen sichergestellt.
        self.markup
            .wurzel()
            .kind("Topic")
            .expect("Geprüftes Thema mit Topic")
    }
    pub fn guid(&self) -> &str {
        self.topic().attribut("Guid")
    }
    pub fn titel(&self) -> String {
        self.topic().feld("Title")
    }
    pub fn beschreibung(&self) -> String {
        self.topic().feld("Description")
    }
    pub fn status(&self) -> &str {
        self.topic().attribut("TopicStatus")
    }
    pub fn autor(&self) -> String {
        self.topic().feld("CreationAuthor")
    }
    pub fn zeit(&self) -> String {
        self.topic().feld("CreationDate")
    }
    pub fn blicke(&self) -> &[Blickpunkt] {
        &self.blicke
    }
    pub fn kommentare(&self, v: Version) -> Vec<Kommentar> {
        let quelle = match v {
            Version::V21 => Some(self.markup.wurzel()),
            Version::V30 => self.topic().kind("Comments"),
        };
        quelle
            .into_iter()
            .flat_map(Element::elemente)
            .filter(|e| e.name == "Comment")
            .map(|e| Kommentar {
                autor: e.feld("Author"),
                zeit: e.feld("Date"),
                text: e.feld("Comment"),
            })
            .collect()
    }
    /// IFC-Dateien, auf die sich das Thema laut Kopf bezieht.
    pub fn modelle(&self, v: Version) -> Vec<String> {
        let kopf = self.markup.wurzel().kind("Header");
        let quelle = match v {
            Version::V21 => kopf,
            Version::V30 => kopf.and_then(|h| h.kind("Files")),
        };
        quelle
            .into_iter()
            .flat_map(Element::elemente)
            .filter(|e| e.name == "File")
            .map(|e| e.feld("Filename"))
            .filter(|n| !n.is_empty())
            .collect()
    }
}
fn blickpunkte(
    version: Version,
    ordner: &str,
    markup: &Element,
    dateien: &BTreeMap<String, Arc<[u8]>>,
) -> Result<Vec<Blickpunkt>, String> {
    let (quelle, name) = match version {
        Version::V21 => (Some(markup), "Viewpoints"),
        Version::V30 => (
            markup.kind("Topic").and_then(|t| t.kind("Viewpoints")),
            "ViewPoint",
        ),
    };
    let mut gelesen = BTreeSet::new();
    let mut liste = Vec::new();
    for e in quelle
        .into_iter()
        .flat_map(Element::elemente)
        .filter(|e| e.name == name)
    {
        if liste.len() == MAX_BLICKE {
            return Err(format!("Mehr als {MAX_BLICKE} Blickpunkte in einem Thema."));
        }
        let mut b = Blickpunkt {
            guid: e.attribut("Guid").into(),
            ..Default::default()
        };
        // Nur Namen, die im Paket wirklich vorkommen. Ein Verweis nach außen
        // findet so nie eine Datei.
        let bild = format!("{ordner}/{}", e.feld("Snapshot"));
        b.bild = dateien.contains_key(&bild).then_some(bild);
        let datei = e.feld("Viewpoint");
        if datei.is_empty() {
            b.hinweis = Some("Nur ein Bild, ohne Blickpunkt.".into());
        } else if !gelesen.insert(datei.clone()) {
            b.hinweis = Some("Die Blickpunktdatei gehört bereits zu einem anderen Eintrag.".into());
        } else {
            match dokument(dateien, &format!("{ordner}/{datei}")) {
                Ok(d) => ansicht(d.wurzel(), &mut b),
                Err(e) => b.hinweis = Some(e),
            }
        }
        liste.push(b);
    }
    Ok(liste)
}
fn ansicht(info: &Element, b: &mut Blickpunkt) {
    match Kamera::lesen(info) {
        Ok(k) => b.kamera = k,
        Err(e) => b.hinweis = Some(e),
    }
    let mut alle = 0;
    info.besuchen(&mut |e: &Element| alle += usize::from(!e.attribut("IfcGuid").is_empty()));
    if let Some(auswahl) = info.kind("Components").and_then(|c| c.kind("Selection")) {
        for c in auswahl.elemente().filter(|e| e.name == "Component") {
            let id = c.attribut("IfcGuid");
            if !id.is_empty() {
                b.objekte.push(id.into());
            }
        }
    }
    b.weitere = alle - b.objekte.len();
    if b.hinweis.is_none() && b.objekte.iter().any(|id| !ifc_kennung(id)) {
        b.hinweis = Some("Ein Objektbezug ist keine gültige IFC-GlobalId.".into());
    }
}

impl Paket {
    /// Leeres Paket für eigene Themen.
    pub fn neu(version: Version) -> Self {
        let mut kopf = Element::neu("Version").mit("VersionId", version.text());
        if version == Version::V21 {
            kopf = kopf.mit_kind(Element::mit_text("DetailedVersion", "2.1"));
        }
        let mut dateien = BTreeMap::new();
        dateien.insert(
            "bcf.version".to_string(),
            Arc::from(Dokument::neu(kopf).schreiben()),
        );
        let mut status = Vec::new();
        if version == Version::V30 {
            let mut werte = Element::neu("TopicStatuses");
            for s in STATUS {
                werte = werte.mit_kind(Element::mit_text("TopicStatus", s));
                status.push(s.to_string());
            }
            let arten =
                Element::neu("TopicTypes").mit_kind(Element::mit_text("TopicType", "Issue"));
            let e = Element::neu("Extensions").mit_kind(arten).mit_kind(werte);
            dateien.insert(
                "extensions.xml".to_string(),
                Arc::from(Dokument::neu(e).schreiben()),
            );
        }
        Self {
            version,
            hinweise: Vec::new(),
            dateien,
            themen: Vec::new(),
            status,
        }
    }
    pub fn lesen(roh: &[u8]) -> Result<Self, String> {
        let dateien: BTreeMap<String, Arc<[u8]>> = austausch::unzip(roh)?
            .into_iter()
            .map(|(n, b)| (n, Arc::from(b)))
            .collect();
        let mut klein = BTreeSet::new();
        if !dateien.keys().all(|n| klein.insert(n.to_lowercase())) {
            return Err(
                "Zwei Dateinamen im Paket unterscheiden sich nur in der Schreibweise.".into(),
            );
        }
        let kopf = dokument(&dateien, "bcf.version")?;
        let version = match kopf.wurzel().attribut("VersionId").trim() {
            "2.1" if kopf.wurzel().name == "Version" => Version::V21,
            "3.0" if kopf.wurzel().name == "Version" => Version::V30,
            andere => {
                let kurz: String = andere.chars().take(16).collect();
                return Err(format!(
                    "BCF-Version „{kurz}“ wird nicht gelesen. Unterstützt sind 2.1 und 3.0."
                ));
            }
        };
        let mut hinweise = Vec::new();
        let mut status = Vec::new();
        if version == Version::V30 {
            match dokument(&dateien, "extensions.xml") {
                Ok(d) => {
                    if let Some(liste) = d.wurzel().kind("TopicStatuses") {
                        status = liste
                            .elemente()
                            .filter(|e| e.name == "TopicStatus")
                            .map(Element::text)
                            .filter(|s| !s.is_empty())
                            .take(100)
                            .collect();
                    }
                }
                Err(e) => hinweise.push(format!("Wertelisten nicht lesbar. {e}")),
            }
        }
        let mut themen = Vec::new();
        let mut kennungen = BTreeSet::new();
        for name in dateien.keys() {
            let Some(ordner) = name
                .strip_suffix("/markup.bcf")
                .filter(|o| !o.is_empty() && !o.contains('/'))
            else {
                continue;
            };
            let markup = dokument(&dateien, name)?;
            let wurzel = markup.wurzel();
            let guid = match wurzel.kind("Topic") {
                Some(t) if wurzel.name == "Markup" => t.attribut("Guid").to_string(),
                _ => return Err(format!("{name} enthält kein BCF-Thema.")),
            };
            if !uuid(&guid) || !kennungen.insert(guid.to_lowercase()) {
                return Err(format!(
                    "Die Kennung des Themas in {name} ist ungültig oder doppelt."
                ));
            }
            if !ordner.eq_ignore_ascii_case(&guid) {
                hinweise.push(format!(
                    "Ordner {ordner} trägt nicht die Kennung seines Themas."
                ));
            }
            let blicke = blickpunkte(version, ordner, wurzel, &dateien)?;
            themen.push(Arc::new(Thema {
                ordner: ordner.into(),
                markup,
                geaendert: false,
                blicke,
            }));
        }
        if themen.is_empty() {
            return Err("Das Paket enthält kein BCF-Thema.".into());
        }
        themen.sort_by_cached_key(|t| (t.zeit(), t.titel()));
        Ok(Self {
            version,
            hinweise,
            dateien,
            themen,
            status,
        })
    }
    pub fn themen(&self) -> &[Arc<Thema>] {
        &self.themen
    }
    pub fn datei(&self, name: &str) -> Option<&[u8]> {
        self.dateien.get(name).map(|b| &**b)
    }
    /// Auswahl für die Oberfläche. Ohne Werteliste gelten übliche Werte und
    /// alles, was im Paket bereits vorkommt.
    pub fn statuswerte(&self) -> Vec<String> {
        if !self.status.is_empty() {
            return self.status.clone();
        }
        let mut werte: Vec<String> = STATUS.iter().map(|s| s.to_string()).collect();
        for t in &self.themen {
            if !t.status().is_empty() && !werte.iter().any(|w| w == t.status()) {
                werte.push(t.status().into());
            }
        }
        werte
    }
    pub fn schreiben(&self) -> Result<Vec<u8>, String> {
        if self.themen.is_empty() {
            return Err("Zuerst ein Thema anlegen.".into());
        }
        let mut dateien = self.dateien.clone();
        for t in self.themen.iter().filter(|t| t.geaendert) {
            dateien.insert(
                format!("{}/markup.bcf", t.ordner),
                Arc::from(t.markup.schreiben()),
            );
        }
        austausch::zip(dateien.into_iter().map(|(n, b)| (n, b.to_vec())).collect())
    }
    /// Alle IFC-Kennungen je Thema, aus Kopf, Auswahl, Sichtbarkeit und Farbe.
    pub fn bezuege(&self) -> Result<BTreeMap<String, Vec<String>>, String> {
        let mut alle = BTreeMap::new();
        for t in &self.themen {
            let mut liste = Vec::new();
            let mut merken = |e: &Element| {
                for (n, w) in &e.attribute {
                    if matches!(
                        n.as_str(),
                        "IfcGuid" | "IfcProject" | "IfcSpatialStructureElement"
                    ) {
                        liste.push(w.clone());
                    }
                }
            };
            t.markup.wurzel().besuchen(&mut merken);
            let ordner = format!("{}/", t.ordner);
            for name in self
                .dateien
                .keys()
                .filter(|n| n.starts_with(&ordner) && n.ends_with(".bcfv"))
            {
                // Eine unlesbare Datei geht bytegleich zurück und wird beim
                // Dateivergleich geprüft.
                if let Ok(d) = dokument(&self.dateien, name) {
                    d.wurzel().besuchen(&mut merken);
                }
            }
            alle.insert(t.guid().to_lowercase(), liste);
        }
        Ok(alle)
    }
    /// Gegenprobe beim Speichern. Das geschriebene Paket wird neu gelesen und
    /// mit dem bearbeiteten Stand verglichen.
    pub fn gegenprobe(&self, roh: &[u8]) -> Result<(), String> {
        let neu = Self::lesen(roh)?;
        let fehler = |was: &str| Err(format!("Gegenprobe beim Speichern fehlgeschlagen. {was}"));
        if neu.version != self.version || neu.themen.len() != self.themen.len() {
            return fehler("Version oder Zahl der Themen weicht ab.");
        }
        if !neu.dateien.keys().eq(self.dateien.keys()) {
            return fehler("Die Dateiliste weicht ab.");
        }
        for t in &self.themen {
            let i = neu.stelle(t.guid())?;
            if neu.themen[i].markup != t.markup || neu.themen[i].blicke != t.blicke {
                return fehler("Ein Thema kommt nicht unverändert zurück.");
            }
        }
        let geaendert: BTreeSet<String> = self
            .themen
            .iter()
            .filter(|t| t.geaendert)
            .map(|t| format!("{}/markup.bcf", t.ordner))
            .collect();
        if self
            .dateien
            .iter()
            .any(|(n, b)| !geaendert.contains(n) && neu.dateien.get(n) != Some(b))
        {
            return fehler("Eine unbeteiligte Datei wurde verändert.");
        }
        if neu.bezuege()? != self.bezuege()? {
            return fehler("Elementbezüge fehlen.");
        }
        Ok(())
    }
}
/// Deutsche Bezeichnung der üblichen Statuswerte. Andere bleiben, wie sie sind.
pub(crate) fn anzeige(status: &str) -> &str {
    match status {
        "" => "ohne Status",
        "Open" => "Offen",
        "In Progress" => "In Arbeit",
        "Closed" => "Erledigt",
        s => s,
    }
}
