//! KI-10 · Gemeinsames Verzeichnis der Fachaufträge für den Agenten.
//!
//! Jedes Fachmodul trägt Namen, Beschreibung, Schema und Ausführung selbst ein,
//! jeweils in seiner Datei `fachauftrag.rs`. Hier steht nur, was für alle gilt:
//! die Form der Antwort, ihre Prüfung, der Modellstand und die Anfrage an das
//! Sprachmodell. Gerechnet und geändert wird ausschließlich in den Modulen,
//! über dieselben Fachoperationen wie von Hand.
//!
//! Eine Antwort des Agenten sieht so aus:
//!
//! ```json
//! {"fachauftrag":"scan_kandidaten",
//!  "anlass":"Die Stütze ist im Scan vollständig gemessen.",
//!  "unsicherheiten":["Der Baustoff ist angenommen."],
//!  "auftrag":{"vorgang":"bestaetigen","kandidat":1,"typ":"S-STB30"}}
//! ```
//!
//! Fehlt eine Angabe, fragt der Agent mit `{"fachauftrag":"…","frage":"…"}` nach.
//! Was ein spezialisiertes Modul leistet, bietet PLAN nicht an. Der Agent nennt
//! es mit `{"fachauftrag":"…","fachmodul":"tragwerk"}`, siehe [`grenze`].
use crate::{app::Plan, rahmen::agent::Zeile};
use serde::Deserialize;
use serde_json::{json, Value};

mod anfrage;
pub(crate) mod grenze;
pub(crate) mod lauf;
#[cfg(test)]
pub(crate) mod probe;
#[cfg(test)]
mod tests;

pub(crate) use anfrage::{antworttext, bauteile, liste, rund, variante, Anfrage, LISTE_BYTES};

pub(crate) type R<T> = Result<T, String>;

/// Größte Antwort in Bytes, wie bei der externen Freigabe.
const ANTWORT_BYTES: usize = 8192;
const ANLASS_ZEICHEN: usize = 400;
const UNSICHER_ZEICHEN: usize = 240;
const UNSICHER_ANZAHL: usize = 8;

/// Wie sich ein übernommener Auftrag zurücknehmen lässt.
#[derive(Clone, Copy)]
pub(crate) enum Ruecknahme {
    /// Ein Schritt im Änderungsverlauf, Strg+Z.
    Verlauf,
    /// Das Modul führt eigene Schritte außerhalb des Projekts.
    Eigen(fn(&mut Plan) -> R<()>),
}

/// Eintrag eines Fachmoduls.
pub(crate) struct Fachauftrag {
    /// Technischer Name in der Antwort, etwa `trinkwasser`.
    pub name: &'static str,
    /// Bezeichnung in der Oberfläche.
    pub titel: &'static str,
    /// Was der Auftrag leistet, für Menschen.
    pub beschreibung: &'static str,
    /// Felder, Einheiten und Regeln für das Sprachmodell.
    pub anleitung: &'static str,
    /// JSON-Schema des Fachteils unter `auftrag`.
    pub schema: fn() -> Value,
    /// Nur die Angaben, die das Sprachmodell für diesen Auftrag braucht.
    pub auszug: fn(&Plan) -> R<Value>,
    /// Prüft den Fachteil und nennt die Folgen, ohne etwas zu ändern.
    pub vorschau: fn(&Plan, &str) -> R<Vorschau>,
    /// Führt den Fachteil über die vorhandene Fachoperation aus.
    pub ausfuehren: fn(&mut Plan, &str) -> R<String>,
    /// Stand außerhalb des Projekts, von dem der Auftrag abhängt.
    pub stand: Option<fn(&Plan) -> R<String>>,
    pub ruecknahme: Ruecknahme,
}
impl std::fmt::Debug for Fachauftrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Fachauftrag({})", self.name)
    }
}

/// Alle Fachaufträge in der Reihenfolge des Menüs.
pub(crate) static VERZEICHNIS: &[&Fachauftrag] = &[
    &crate::barrierefrei::FACHAUFTRAG,
    &crate::bestandspruefung::FACHAUFTRAG,
    &crate::laserscan::kandidaten::FACHAUFTRAG,
    &crate::trinkwasser::FACHAUFTRAG,
    &crate::trinkwasser::warmwasser::FACHAUFTRAG, // SAN-02, SAN-03
    &crate::abwasser::FACHAUFTRAG,                // SAN-04, SAN-05
    &crate::strangschema::FACHAUFTRAG,            // SAN-06
    &crate::regenwasser::FACHAUFTRAG,             // REG-01
    &crate::regenwasser::ANLAGENAUFTRAG,          // REG-02, REG-03
    &crate::regenwasser::VERBUNDAUFTRAG,          // REG-04
    &crate::baukoerper::dach::FACHAUFTRAG,        // BIM-13
    &crate::baukoerper::dach::FORMAUFTRAG,        // BIM-36
    &crate::gruendach::FACHAUFTRAG,               // BIM-23
    &crate::flachdach::FACHAUFTRAG,               // BIM-25
    &crate::solar::FACHAUFTRAG,                   // BIM-22
    &crate::dacheinbau::FACHAUFTRAG,              // BIM-24
    &crate::vorbau::FACHAUFTRAG,                  // BIM-38
    &crate::dachsicherheit::FACHAUFTRAG,          // BIM-26
    &crate::erschliessung::FACHAUFTRAG,           // BIM-16
    &crate::achsen::FACHAUFTRAG,                  // BIM-33
    &crate::hausgruppe::FACHAUFTRAG,              // BIM-40
    &crate::halle::HALLENAUFTRAG,                 // BIM-42
    &crate::halle::GARAGENAUFTRAG,                // BIM-42
    &crate::balkon::FACHAUFTRAG,                  // BIM-32
    &crate::keller::FACHAUFTRAG,                  // BIM-37
    &crate::schornstein::FACHAUFTRAG,             // BIM-37
    &crate::fussbodenheizung::FACHAUFTRAG,        // HEI-03
    &crate::baukoerper::wandform::fachauftrag::FACHAUFTRAG, // BIM-46
    &crate::raumdaten::FACHAUFTRAG,               // BIM-27
    &crate::text::FACHAUFTRAG,                    // PLN-07
    &crate::raumtypen::FACHAUFTRAG,               // BIM-35
    &crate::einheiten::FACHAUFTRAG,               // BIM-34
    &crate::zonen::FACHAUFTRAG,                   // ENE-01, KUE-01
    &crate::analyse::bauphysik::fachauftrag::AUFTRAG,
    &crate::gebaeudehuelle::FACHAUFTRAG,          // ENE-02, ENE-03
    &crate::listen::FACHAUFTRAG,                  // PLN-08
    &crate::leistungsverzeichnis::FACHAUFTRAG,    // PLN-09
    &crate::kostenfortschreibung::FACHAUFTRAG,    // PLN-10
    &crate::fachformate::FACHAUFTRAG,             // IFC-13
    &crate::agentenlauf::fenster::AUFTRAG,
    &crate::oeffnung::REIHENAUFTRAG,              // BIM-27
    &crate::tuer::FACHAUFTRAG,                    // BIM-39
    &crate::glaswand::FACHAUFTRAG,                // BIM-39
    &crate::ausbau::FACHAUFTRAG,                  // BIM-41
    &crate::anschlussdetail::FACHAUFTRAG,         // DET-03, DET-04
    &crate::anschlussdetail::SERIENAUFTRAG,       // DET-06
    &crate::elektro::FACHAUFTRAG,                 // ELT-09
    &crate::elektro::EINSPEISUNGSAUFTRAG,         // ELT-09
    &crate::planbuch::FACHAUFTRAG,                // PLN-05
    &crate::ausfuehrung::FACHAUFTRAG,             // PLN-13
    &crate::regelwerk::FACHAUFTRAG,
    &crate::richtpreise::FACHAUFTRAG, // KOS-01
    &crate::blender::FACHAUFTRAG,
    &crate::bcf::fenster::FACHAUFTRAG,
    &super::tragwerk::FACHAUFTRAG, // STR-17
    &crate::tragwerksumbau::FACHAUFTRAG, // STR-09
    &crate::stabmodell::FACHAUFTRAG, // STR-02, STR-05
    &crate::gelaende::erdarbeit::hanghaus::formen::fachauftrag::FACHAUFTRAG, // LAND-02
    &crate::gelaende::erdarbeit::hanghaus::formen::hang::fachauftrag::FACHAUFTRAG, // LAND-05
    &crate::gelaende::erdarbeit::hanghaus::formen::verkehr::fachauftrag::FACHAUFTRAG, // LAND-08
    &crate::grundstueck::fachauftrag::FLURSTUECKE, // LAND-03
    &crate::grundstueck::fachauftrag::AUFLAGEN,    // LAND-04
    &crate::grundstueck::lageplan::fachauftrag::FACHAUFTRAG, // LAND-12
    &crate::grundstueck::fachauftrag::GRUNDLAGEN,  // EUR-08
    &crate::gelaende::aufnahmen::fachauftrag::FACHAUFTRAG, // LAND-01
    &crate::gelaende::erdarbeit::hanghaus::formen::erdauftrag::BAUGRUND,     // LAND-06
    &crate::gelaende::erdarbeit::hanghaus::formen::erdauftrag::BAUGRUBE,     // LAND-07
    &crate::gelaende::erdarbeit::hanghaus::formen::garten::fachauftrag::FREIANLAGEN, // LAND-09
    &crate::gelaende::erdarbeit::hanghaus::formen::garten::fachauftrag::BAEUME,      // LAND-09
    &crate::aussenleitungen::FACHAUFTRAG, // LAND-10
    &crate::referenzen::staende::FACHAUFTRAG, // KOD-04
    &crate::kollision::FACHAUFTRAG,       // KOD-05
    &crate::durchbruch::FACHAUFTRAG,      // KOD-06
    &crate::uebergabe::FACHAUFTRAG,       // PLN-12, KOD-07
    &crate::papierplan::FACHAUFTRAG,      // ENT-04
    &crate::textentwurf::FACHAUFTRAG,     // KI-08
    &crate::gelaende::erdarbeit::hanghaus::formen::wasser::fachauftrag::FACHAUFTRAG, // LAND-11
    &crate::mitrechnung::entscheidung::fachauftrag::FACHAUFTRAG, // LIVE-04
    &crate::mitrechnung::kosten::FACHAUFTRAG,     // KOS-02
    &crate::mitrechnung::tragwerk::standort::fachauftrag::FACHAUFTRAG, // LIVE-06
    &crate::ifc_fach::fachauftrag::FACHAUFTRAG,   // IFC-10
];

/// STR-17 · Zusatz für Fachaufträge mit mehreren unabhängigen Vorschlägen.
/// Jede Zeile der Vorschau ist einer davon und lässt sich einzeln abwählen.
pub(crate) struct Sammlung {
    pub fach: &'static str,
    /// Prüft die ganze Antwort, bevor der Fachteil gelesen wird.
    pub antwort: fn(&Value) -> R<()>,
    /// Verkleinert den Fachteil auf die gewählten Vorschläge.
    pub auswahl: fn(&str, &[bool]) -> R<String>,
}
static SAMMLUNGEN: &[&Sammlung] = &[&super::tragwerk::SAMMLUNG, &crate::agentenlauf::fenster::SAMMLUNG];

pub(crate) fn sammlung(f: &Fachauftrag) -> Option<&'static Sammlung> {
    SAMMLUNGEN.iter().copied().find(|s| s.fach == f.name)
}

pub(crate) fn finde(name: &str) -> Option<&'static Fachauftrag> {
    VERZEICHNIS.iter().copied().find(|f| f.name == name)
}

/// Folgen eines Auftrags vor der Übernahme.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Vorschau {
    /// Betroffene Bauteile oder Einträge, zum Beispiel „Wand #101“.
    pub betroffen: Vec<String>,
    pub aenderungen: Vec<Zeile>,
    /// Was das Modul selbst an Unsicherheiten erkennt.
    pub unsicher: Vec<String>,
    /// Nur eine Auskunft. Es gibt nichts zu übernehmen.
    pub auskunft: bool,
}

/// Eine Zeile der Vorschau.
pub(crate) fn zeile(
    titel: impl Into<String>,
    vorher: Option<String>,
    nachher: Option<String>,
) -> Zeile {
    Zeile {
        titel: titel.into(),
        vorher,
        nachher,
    }
}

/// Modellstand, zu dem ein Vorschlag gehört. Weicht er ab, ist der Vorschlag
/// weder aktuell noch übernehmbar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stand {
    projekt: String,
    revision: u64,
    geschoss: usize,
    /// Zusätzlicher Stand des Moduls, etwa das geöffnete BCF-Paket.
    modul: String,
}
impl Stand {
    pub(crate) fn gleicher_bezug(&self, neu:&Self)->bool {
        self.projekt==neu.projekt && self.geschoss==neu.geschoss && self.modul==neu.modul
    }
    pub fn neu(p: &Plan, f: &Fachauftrag) -> R<Self> {
        let modul = match f.stand {
            Some(stand) => stand(p)?,
            None => String::new(),
        };
        Ok(Self {
            // BIM-40: Der Vorschlag gilt dem Haus, für das er entstand.
            projekt: crate::hausgruppe::namensraum(&p.book, &p.book.meta.uid),
            revision: p.revision.current(),
            geschoss: p.book.index(),
            modul,
        })
    }
}

/// Geprüfte Antwort des Agenten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Antwort {
    Frage(String),
    /// Dafür ist ein anderes KIONOV-Modul zuständig.
    Verweis(grenze::Thema),
    Vorschlag(Vorschlag),
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorschlag {
    pub anlass: String,
    /// Unsicherheiten, die der Agent selbst nennt.
    pub unsicher: Vec<String>,
    /// Fachteil als JSON, genau so geht er an das Modul.
    pub json: String,
    pub vorschau: Vorschau,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Umschlag {
    fachauftrag: String,
    anlass: Option<String>,
    unsicherheiten: Option<Vec<String>>,
    auftrag: Option<Value>,
    frage: Option<String>,
    fachmodul: Option<grenze::Thema>,
}

/// Einzeiliger, nicht leerer Text bis `max` Zeichen.
fn satz(t: &str, max: usize, was: &str) -> R<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(format!("Antwort des Agenten: {was} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!(
            "Antwort des Agenten: {was} ist zu lang oder enthält Steuerzeichen."
        ));
    }
    Ok(t)
}

/// Prüft eine Antwort vollständig. Am Projekt ändert sich nichts.
pub(crate) fn pruefen(p: &Plan, f: &Fachauftrag, text: &str) -> R<Antwort> {
    if text.len() > ANTWORT_BYTES {
        return Err("Die Antwort des Agenten ist zu lang.".into());
    }
    // STR-17: Verbotene Felder zuerst, mit eigener Meldung.
    if let Some(s) = sammlung(f) {
        if let Ok(v) = serde_json::from_str(text.trim()) {
            (s.antwort)(&v)?;
        }
    }
    let u: Umschlag = serde_json::from_str(text.trim())
        .map_err(|e| format!("Die Antwort des Agenten ist unlesbar: {e}"))?;
    if u.fachauftrag != f.name {
        let gemeint = finde(&u.fachauftrag).map_or("einem unbekannten Fachauftrag", |g| g.titel);
        return Err(format!(
            "Die Antwort gehört zu {gemeint}, gewählt ist {}.",
            f.titel
        ));
    }
    if let Some(thema) = u.fachmodul {
        if u.auftrag.is_some() || u.frage.is_some() {
            return Err("Die Antwort verweist auf ein Fachmodul und enthält zugleich einen Auftrag oder eine Rückfrage.".into());
        }
        return Ok(Antwort::Verweis(thema));
    }
    if let Some(frage) = u.frage {
        if u.auftrag.is_some() {
            return Err("Die Antwort enthält Rückfrage und Auftrag zugleich.".into());
        }
        return satz(&frage, ANLASS_ZEICHEN, "Die Rückfrage").map(Antwort::Frage);
    }
    let anlass = satz(
        u.anlass.as_deref().unwrap_or_default(),
        ANLASS_ZEICHEN,
        "Der Anlass",
    )?;
    let genannt = u
        .unsicherheiten
        .ok_or("Antwort des Agenten: Die Angabe zu Unsicherheiten fehlt.")?;
    if genannt.len() > UNSICHER_ANZAHL {
        return Err("Antwort des Agenten: Zu viele Unsicherheiten.".into());
    }
    let unsicher = genannt
        .iter()
        .map(|t| satz(t, UNSICHER_ZEICHEN, "Eine Unsicherheit"))
        .collect::<R<Vec<_>>>()?;
    let json = u
        .auftrag
        .filter(Value::is_object)
        .ok_or("Antwort des Agenten: Der Fachteil „auftrag“ fehlt.")?
        .to_string();
    crate::hausgruppe::fachauftrag_frei(&p.book, f.name)?; // BIM-47
    let vorschau = (f.vorschau)(p, &json)?;
    Ok(Antwort::Vorschlag(Vorschlag {
        anlass,
        unsicher,
        json,
        vorschau,
    }))
}

/// Schema der ganzen Antwort mit dem Fachteil des Moduls.
fn antwortschema(f: &Fachauftrag) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["fachauftrag"],
        "properties": {
            "fachauftrag": {"type": "string", "enum": [f.name]},
            "anlass": {"type": "string"},
            "unsicherheiten": {"type": "array", "items": {"type": "string"}},
            "auftrag": (f.schema)(),
            "frage": {"type": "string"},
            "fachmodul": {"type": "string", "enum": grenze::THEMEN},
        }
    })
}
