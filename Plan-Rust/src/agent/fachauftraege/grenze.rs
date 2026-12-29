//! KI-10 · Grenze zu den spezialisierten Modulen. PLAN führt das Modell und
//! übernimmt geprüfte Rückgaben. Energie, Bauphysik, das Erkennen von
//! Bauteilen in Scans und Kollisionen bearbeitet das jeweilige Fachmodul. Der
//! Agent nennt es und den vorhandenen Weg, gesendet und gerechnet wird nichts.
//! STR-17: Statikfragen führen in den Bereich „Tragwerk“ im selben Programm.
use super::Fachauftrag;
use serde::Deserialize;

/// Thema eines Fachmoduls, wie es im Feld `fachmodul` einer Antwort steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Thema {
    Tragwerk,
    Energie,
    Bauphysik,
    Scan,
    Kollision,
}

/// Werte für das Antwortschema.
pub(super) const THEMEN: [&str; 5] = ["tragwerk", "energie", "bauphysik", "scan", "kollision"];

impl Thema {
    /// Antwort an den Nutzer mit Fachmodul und Weg.
    pub fn verweis(self) -> &'static str {
        match self {
            // STR-17: Das Tragwerk gehört jetzt zum Programm.
            Self::Tragwerk => "Statik und Bemessung bearbeitest du im Bereich „Tragwerk“. Der Fachauftrag „Tragwerksangaben“ bereitet Eingaben dafür vor. Es wurde nichts berechnet und nichts geändert.",
            Self::Energie => "Den Energiebedarf bearbeitet KIONOV.energy. Unter „Baustelle → Fachmodule“ kannst du dafür einen Auftrag erteilen und die Rückgabe prüfen. Die thermischen Zonen dafür legst du in PLAN mit dem Fachauftrag „Thermische Zonen“ fest. In PLAN wurde nichts berechnet und nichts geändert.",
            Self::Bauphysik => "Wärmebrücken, Feuchte und Wärmeverluste bearbeitet KIONOV.buildingphysics auf Grundlage des gespeicherten Plans. Unter „Baustelle → Fachmodule“ ist es noch nicht aufgeführt. Belegte Kennwerte trägst du in PLAN mit dem Fachauftrag „Hüllflächen und Wärmebrücken“ ein. In PLAN wurde nichts berechnet und nichts geändert.",
            Self::Scan => "Bauteile in Scans und Fotos erkennt KIONOV.survey. Unter „Baustelle → Fachmodule“ kannst du dafür einen Auftrag erteilen und geprüfte Wände und Öffnungen übernehmen. In PLAN wurde nichts geändert.",
            // KOD-05: Das eigene Modell prüft PLAN selbst.
            Self::Kollision => "Kollisionen und Wartungsräume im eigenen Modell zeigt „Koordination → Kollisionen & Wartungsräume“, der gleichnamige Fachauftrag wertet sie aus. Fremde IFC-Modelle prüft KIONOV.coordinate. Unter „Baustelle → Fachmodule“ kannst du dafür einen Auftrag erteilen. In PLAN wurde nichts geändert.",
        }
    }
}

/// Erkennt eine Anfrage an ein Fachmodul, bevor etwas gesendet wird. Im
/// Zweifel `None`: Ein Zeichenauftrag, der die Statik nur erwähnt, läuft
/// weiter wie bisher.
pub(crate) fn vorab(fach: Option<&Fachauftrag>, text: &str) -> Option<Thema> {
    // In den übrigen Fachaufträgen kommen diese Wörter regulär vor, etwa im
    // Titel einer BCF-Aufgabe. Dort entscheidet die Antwort des Agenten.
    if fach.is_some_and(|f| f.name != "scan_kandidaten") {
        return None;
    }
    let text = text.to_lowercase();
    let nennt = |teile: &[&str]| teile.iter().any(|t| text.contains(t));
    let beginnt = |anfaenge: &[&str]| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|w| anfaenge.iter().any(|a| w.starts_with(a)))
    };
    // Ein Auftrag für PLAN selbst.
    if beginnt(&[
        "zeichne",
        "verschieb",
        "setze",
        "lösch",
        "entfern",
        "kopier",
        "dreh",
        "änder",
        "bestätig",
        "übernimm",
        "übernehm",
    ]) {
        return None;
    }
    let erkennen = beginnt(&["erkenn", "such", "find"]);
    if erkennen && nennt(&["scan", "punktwolke", "foto"]) {
        return Some(Thema::Scan);
    }
    let pruefen = text.contains('?')
        || beginnt(&[
            "berechn",
            "rechne",
            "bemess",
            "prüf",
            "nachweis",
            "ermittl",
            "simulier",
            "analysier",
            "untersuch",
            "dimensionier",
        ]);
    if !erkennen && !pruefen {
        return None;
    }
    if nennt(&["kollision", "kollidier"]) {
        Some(Thema::Kollision)
    } else if nennt(&["wärmebrück", "wärmeverlust", "feuchteschutz", "tauwasser"]) {
        Some(Thema::Bauphysik)
    } else if nennt(&["energie"]) {
        Some(Thema::Energie)
    } else if nennt(&[
        "statik",
        "statisch",
        "tragfähig",
        "standsicher",
        "lastpfad",
        "bewehrung",
        "schnittgröße",
    ]) {
        Some(Thema::Tragwerk)
    } else {
        None
    }
}

#[cfg(test)]
mod pruefung {
    use super::*;
    use crate::{
        agent::fachauftraege::{
            finde,
            probe::{antwort, letzte_karte},
            pruefen, Antwort,
        },
        app::Plan,
        detail::Book,
        rahmen::agent::Rolle,
    };
    use eframe::egui::Context;
    use serde_json::json;

    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(crate::beispiel::haus(), Book::default(), "KI-10 Grenze");
        p
    }

    #[test]
    fn anfragen_an_fachmodule_werden_erkannt() {
        for (text, thema) in [
            ("Prüfe die Statik der Decke", Thema::Tragwerk),
            ("Ist die Stütze tragfähig?", Thema::Tragwerk),
            ("Berechne den Energiebedarf", Thema::Energie),
            ("Ermittle die Wärmebrücken am Sockel", Thema::Bauphysik),
            ("Erkenne Stützen im Scan", Thema::Scan),
            ("Suche Wände in der Punktwolke", Thema::Scan),
            ("Gibt es Kollisionen mit dem Kanal?", Thema::Kollision),
        ] {
            assert_eq!(vorab(None, text), Some(thema), "{text}");
        }
    }

    #[test]
    fn eigene_auftraege_laufen_weiter() {
        for text in [
            "Verschiebe Wand 1 nach der Prüfung der Statik um 20 cm",
            "Zeichne eine tragende Wand von X 0 nach X 4",
            "Bestätige die im Scan gefundene Stütze",
            "Wand 1 auf 24 cm",
        ] {
            assert_eq!(vorab(None, text), None, "{text}");
        }
        // Eine BCF-Aufgabe darf von Kollisionen und Statik handeln.
        let text = "Kommentar: Kollision und Statik bitte prüfen";
        assert_eq!(vorab(finde("bcf_aufgaben"), text), None);
        let scan = finde("scan_kandidaten");
        let text = "Erkenne weitere Stützen im Scan";
        assert_eq!(vorab(scan, text), Some(Thema::Scan));
    }

    /// Der Verweis braucht kein Sprachmodell und kein Konto.
    #[test]
    fn verweis_sendet_und_aendert_nichts() {
        for fach in [None, finde("scan_kandidaten")] {
            let mut p = plan();
            p.konto.remote = true;
            p.fach_waehlen(fach);
            let (doc, stand) = (p.doc.clone(), p.revision.current());
            p.prompt = "Erkenne alle Stützen im Scan".into();
            p.agent_senden(&Context::default());
            let e = p.rahmen.agent.verlauf.last().unwrap();
            assert_eq!(e.rolle, Rolle::Agent, "{}", e.text);
            assert!(e.text.contains("KIONOV.survey"));
            assert!(e.text.contains("Baustelle → Fachmodule"));
            assert!(p.job.is_none() && p.proposal.is_none() && p.prompt.is_empty());
            assert!(letzte_karte(&p).is_none());
            assert!(p.doc == doc && p.revision.current() == stand);
        }
    }

    #[test]
    fn antwort_kann_auf_ein_fachmodul_verweisen() {
        let p = plan();
        let f = finde("bestandspruefung").unwrap();
        for name in THEMEN {
            let text = json!({"fachauftrag": f.name, "fachmodul": name}).to_string();
            let Ok(Antwort::Verweis(t)) = pruefen(&p, f, &text) else {
                panic!("{name}");
            };
            // STR-17: Das Tragwerk ist ein Bereich von PLAN.
            let weg = match t {
                Thema::Tragwerk => "Bereich „Tragwerk“",
                _ => "KIONOV.",
            };
            assert!(t.verweis().contains(weg), "{name}");
        }
        let fremd = json!({"fachauftrag": f.name, "fachmodul": "heizlast"}).to_string();
        assert!(pruefen(&p, f, &fremd).is_err());
        // Verweis und Auftrag zugleich sind widersprüchlich.
        let mut beides: serde_json::Value =
            serde_json::from_str(&antwort(f, &json!({"befehl": "pruefen"}))).unwrap();
        beides["fachmodul"] = json!("tragwerk");
        assert!(pruefen(&p, f, &beides.to_string()).is_err());
    }
}
