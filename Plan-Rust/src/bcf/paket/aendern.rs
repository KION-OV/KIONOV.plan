//! Änderungen am Paket. Status, Kommentar und neues Thema laufen über
//! `Paket::anwenden`, gleich ob Oberfläche oder Agent sie auslöst.
use super::{anzeige, blickpunkte, Paket, Thema, Version, STATUS};
use crate::{
    bcf::{
        baum::{Dokument, Element},
        blick::Kamera,
        ifc_kennung,
    },
    referenzen::bcf_guid,
};
use std::{collections::BTreeMap, sync::Arc};

const MAX_TITEL: usize = 1024;
const MAX_TEXT: usize = 32 * 1024;
const MAX_WERT: usize = 256;

/// Reihenfolge der Elemente nach den Schemas von buildingSMART.
const MARKUP_21: &[&str] = &["Header", "Topic", "Comment", "Viewpoints"];
const TOPIC_21: &[&str] = &[
    "ReferenceLink",
    "Title",
    "Priority",
    "Index",
    "Labels",
    "CreationDate",
    "CreationAuthor",
    "ModifiedDate",
    "ModifiedAuthor",
    "DueDate",
    "AssignedTo",
    "Stage",
    "Description",
    "BimSnippet",
    "DocumentReference",
    "RelatedTopic",
];
const TOPIC_30: &[&str] = &[
    "ReferenceLinks",
    "Title",
    "Priority",
    "Index",
    "Labels",
    "CreationDate",
    "CreationAuthor",
    "ModifiedDate",
    "ModifiedAuthor",
    "DueDate",
    "AssignedTo",
    "Stage",
    "Description",
    "BimSnippet",
    "DocumentReferences",
    "RelatedTopics",
    "Comments",
    "Viewpoints",
];
/// Name und Zeitpunkt einer Änderung.
#[derive(Clone, Debug)]
pub(crate) struct Urheber {
    pub name: String,
    /// UTC im Format `2026-12-23T10:00:00Z`.
    pub zeit: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NeuesThema {
    pub titel: String,
    pub beschreibung: String,
    pub objekte: Vec<String>,
    pub kamera: Option<Kamera>,
    /// Dateiname des zugehörigen IFC-Modells ohne Ordner.
    pub modell: String,
    /// GlobalId des IFC-Projekts.
    pub projekt: String,
}
/// Alle Änderungen laufen hierüber, gleich ob Oberfläche oder Agent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Aenderung {
    Status {
        thema: String,
        status: String,
    },
    Kommentar {
        thema: String,
        text: String,
        blickpunkt: Option<String>,
    },
    Thema(NeuesThema),
}

fn sauber(s: &str, max: usize, was: &str) -> Result<String, String> {
    let s = s.replace("\r\n", "\n");
    let s = s.trim();
    if s.is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if s.len() > max {
        return Err(format!("{was} ist zu lang."));
    }
    if s.chars().any(|c| {
        c.is_control() && !matches!(c, '\n' | '\t') || matches!(c, '\u{fffe}' | '\u{ffff}')
    }) {
        return Err(format!("{was} enthält unzulässige Steuerzeichen."));
    }
    Ok(s.into())
}
impl Version {
    fn topic(self) -> &'static [&'static str] {
        match self {
            Self::V21 => TOPIC_21,
            Self::V30 => TOPIC_30,
        }
    }
}
impl Thema {
    fn topic_mut(&mut self) -> &mut Element {
        self.markup
            .wurzel_mut()
            .kind_mut("Topic")
            .expect("Geprüftes Thema mit Topic")
    }
}
impl Paket {
    pub(super) fn stelle(&self, guid: &str) -> Result<usize, String> {
        self.themen
            .iter()
            .position(|t| t.guid().eq_ignore_ascii_case(guid))
            .ok_or_else(|| "Das Thema ist im Paket nicht enthalten.".into())
    }
    /// Wendet eine Änderung an und liefert die Zeile für die Änderungsliste.
    /// Bei einem Fehler bleibt das Paket unverändert.
    pub fn anwenden(&mut self, a: &Aenderung, wer: &Urheber) -> Result<String, String> {
        let name = sauber(&wer.name, MAX_WERT, "Der Name für die Änderung")?;
        match a {
            Aenderung::Status { thema, status } => {
                let status = sauber(status, MAX_WERT, "Der Status")?;
                if !self.status.is_empty() && !self.status.contains(&status) {
                    return Err("Dieser Status steht nicht in der Werteliste des Pakets.".into());
                }
                let i = self.stelle(thema)?;
                let folge = self.version.topic();
                let t = Arc::make_mut(&mut self.themen[i]);
                let alt = t.status().to_string();
                if alt == status {
                    return Err("Das Thema hat diesen Status bereits.".into());
                }
                let topic = t.topic_mut();
                topic.setze_attribut("TopicStatus", &status);
                topic.setze_feld("ModifiedDate", &wer.zeit, folge);
                topic.setze_feld("ModifiedAuthor", &name, folge);
                t.geaendert = true;
                Ok(format!(
                    "{} · {} → {}",
                    t.titel(),
                    anzeige(&alt),
                    anzeige(&status)
                ))
            }
            Aenderung::Kommentar {
                thema,
                text,
                blickpunkt,
            } => {
                let text = sauber(text, MAX_TEXT, "Der Kommentar")?;
                let i = self.stelle(thema)?;
                if let Some(b) = blickpunkt {
                    if !self.themen[i].blicke.iter().any(|q| &q.guid == b) {
                        return Err("Der Blickpunkt gehört nicht zu diesem Thema.".into());
                    }
                }
                let mut e = Element::neu("Comment")
                    .mit("Guid", &bcf_guid())
                    .mit_kind(Element::mit_text("Date", &wer.zeit))
                    .mit_kind(Element::mit_text("Author", &name))
                    .mit_kind(Element::mit_text("Comment", &text));
                if let Some(b) = blickpunkt {
                    e = e.mit_kind(Element::neu("Viewpoint").mit("Guid", b));
                }
                let version = self.version;
                let t = Arc::make_mut(&mut self.themen[i]);
                match version {
                    Version::V21 => t.markup.wurzel_mut().einsetzen(e, MARKUP_21),
                    Version::V30 => {
                        let topic = t.topic_mut();
                        if topic.kind("Comments").is_none() {
                            topic.einsetzen(Element::neu("Comments"), TOPIC_30);
                        }
                        if let Some(liste) = topic.kind_mut("Comments") {
                            liste.einsetzen(e, &["Comment"]);
                        }
                    }
                }
                t.geaendert = true;
                Ok(format!("{} · neuer Kommentar", t.titel()))
            }
            Aenderung::Thema(neu) => self.anlegen(neu, &name, &wer.zeit),
        }
    }
    fn anlegen(&mut self, neu: &NeuesThema, name: &str, zeit: &str) -> Result<String, String> {
        let titel = sauber(&neu.titel, MAX_TITEL, "Der Titel")?;
        let text = sauber(&neu.beschreibung, MAX_TEXT, "Die Beschreibung")?;
        if neu.objekte.iter().any(|o| !ifc_kennung(o)) || !ifc_kennung(&neu.projekt) {
            return Err("Der Modellbezug ist keine gültige IFC-GlobalId.".into());
        }
        if !self.status.is_empty() && !self.status.iter().any(|s| s == STATUS[0]) {
            return Err("Die Werteliste des Pakets kennt den Status „Open“ nicht.".into());
        }
        let v30 = self.version == Version::V30;
        let guid = bcf_guid();
        let datei = Element::neu("File")
            .mit("IfcProject", &neu.projekt)
            .mit(if v30 { "IsExternal" } else { "isExternal" }, "true")
            .mit_kind(Element::mit_text(
                "Filename",
                &sauber(&neu.modell, MAX_WERT, "Der Name des IFC-Modells")?,
            ));
        let kopf = if v30 {
            Element::neu("Header").mit_kind(Element::neu("Files").mit_kind(datei))
        } else {
            Element::neu("Header").mit_kind(datei)
        };
        let mut topic = Element::neu("Topic")
            .mit("Guid", &guid)
            .mit("TopicType", "Issue")
            .mit("TopicStatus", STATUS[0])
            .mit_kind(Element::mit_text("Title", &titel))
            .mit_kind(Element::mit_text("CreationDate", zeit))
            .mit_kind(Element::mit_text("CreationAuthor", name))
            .mit_kind(Element::mit_text("Description", &text));
        let mut dateien = BTreeMap::new();
        let mut verweis = None;
        if let Some(k) = &neu.kamera {
            let blick = bcf_guid();
            let mut auswahl = Element::neu("Selection");
            for o in &neu.objekte {
                auswahl = auswahl.mit_kind(Element::neu("Component").mit("IfcGuid", o));
            }
            let mut teile = Element::neu("Components");
            if !neu.objekte.is_empty() {
                teile = teile.mit_kind(auswahl);
            }
            teile = teile.mit_kind(Element::neu("Visibility").mit("DefaultVisibility", "true"));
            let info = Element::neu("VisualizationInfo")
                .mit("Guid", &blick)
                .mit_kind(teile)
                .mit_kind(k.schreiben(v30));
            dateien.insert(
                format!("{guid}/viewpoint.bcfv"),
                Arc::<[u8]>::from(Dokument::neu(info).schreiben()),
            );
            verweis = Some(
                Element::neu(if v30 { "ViewPoint" } else { "Viewpoints" })
                    .mit("Guid", &blick)
                    .mit_kind(Element::mit_text("Viewpoint", "viewpoint.bcfv")),
            );
        } else if !neu.objekte.is_empty() {
            // BCF führt Bauteile nur im Blickpunkt.
            return Err("Für den Bauteilbezug fehlt der Blickpunkt.".into());
        }
        let mut markup = Element::neu("Markup").mit_kind(kopf);
        if v30 {
            if let Some(v) = verweis {
                topic = topic.mit_kind(Element::neu("Viewpoints").mit_kind(v));
            }
            markup = markup.mit_kind(topic);
        } else {
            markup = markup.mit_kind(topic);
            if let Some(v) = verweis {
                markup = markup.mit_kind(v);
            }
        }
        let markup = Dokument::neu(markup);
        dateien.insert(
            format!("{guid}/markup.bcf"),
            Arc::<[u8]>::from(markup.schreiben()),
        );
        let blicke = blickpunkte(self.version, &guid, markup.wurzel(), &dateien)?;
        self.dateien.append(&mut dateien);
        self.themen.push(Arc::new(Thema {
            ordner: guid,
            markup,
            geaendert: false,
            blicke,
        }));
        Ok(format!("{titel} · neu angelegt"))
    }
}
