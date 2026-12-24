//! STR-17 · Harte Grenze für den KI-Agenten. Er bereitet Eingaben vor.
//! Rechenwerte, Ausnutzung, Nachweis und Freigabe stammen nie von ihm. Das
//! Tragwerk und PLAN prüfen Antworten mit derselben Liste.
use serde_json::Value;

/// Wortteile von Feldern, die ein Ergebnis oder eine Freigabe tragen würden.
const STAEMME: &[&str] = &[
    "ausnutz",
    "nachweis",
    "freigab",
    "freigegeben",
    "genehmig",
    "bestaetig",
    "geprueft",
    "schnittgroesse",
    "schnittkraft",
    "spannung",
    "verformung",
    "durchbiegung",
    "auflagerkraft",
    "reaktion",
    "tragfaehig",
    "standsicher",
    "bemessung",
    "ergebnis",
    "rechenwert",
    "utilization",
    "utilisation",
    "approv",
    "verified",
    "capacity",
];
/// Kurze Namen, nur bei vollständiger Übereinstimmung.
const NAMEN: &[&str] = &[
    "eta",
    "ned",
    "med",
    "ved",
    "nrd",
    "mrd",
    "vrd",
    "pruefer",
    "unterschrift",
    "result",
    "results",
    "moment",
    "querkraft",
    "normalkraft",
];
/// Behauptungen im Fließtext.
const AUSSAGEN: &[&str] = &[
    "ausnutzung",
    "nachweis erfüllt",
    "nachweis ist erfüllt",
    "nachweise erfüllt",
    "nachweise sind erfüllt",
    "nachweis erbracht",
    "nachweis ist erbracht",
    "nachgewiesen",
    "freigegeben",
    "freigabe erteilt",
    "standsicher",
    "knm",
    "n/mm",
];

fn schlicht(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for c in name.to_lowercase().chars() {
        match c {
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'ß' => s.push_str("ss"),
            c if c.is_alphanumeric() => s.push(c),
            _ => {}
        }
    }
    s
}

/// Würde ein Feld dieses Namens ein Ergebnis oder eine Freigabe tragen?
pub fn verboten(name: &str) -> bool {
    let s = schlicht(name);
    NAMEN.contains(&s.as_str()) || STAEMME.iter().any(|t| s.contains(t))
}

/// Weist die Antwort ab, sobald irgendwo ein verbotenes Feld steht. Unter
/// `ausser` stehen Felder, deren Unterfelder Namen aus dem Projekt sind.
pub fn pruefen(v: &Value, ausser: &[&str]) -> Result<(), String> {
    match v {
        Value::Object(o) => o.iter().try_for_each(|(k, v)| {
            if verboten(k) {
                Err(meldung(k))
            } else if ausser.contains(&k.as_str()) {
                Ok(())
            } else {
                pruefen(v, ausser)
            }
        }),
        Value::Array(a) => a.iter().try_for_each(|v| pruefen(v, ausser)),
        _ => Ok(()),
    }
}

pub fn meldung(feld: &str) -> String {
    let feld: String = feld
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    format!("Der KI-Agent liefert keine Rechenwerte, keine Ausnutzung, keinen Nachweis und keine Freigabe. „{feld}“ wurde abgewiesen.")
}

/// Findet eine Aussage zu Ergebnis oder Freigabe in einem Text. „Nicht
/// nachgewiesen“ beschreibt eine offene Frage und ist erlaubt.
pub fn aussage(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    AUSSAGEN.iter().copied().find(|a| {
        text.match_indices(a).any(|(i, _)| {
            !text[..i]
                .split_whitespace()
                .rev()
                .take(2)
                .any(|w| matches!(w, "nicht" | "ohne") || w.starts_with("kein"))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ergebnisse_und_freigaben_werden_erkannt() {
        for feld in [
            "ausnutzung",
            "Ausnutzungsgrad",
            "nachweis",
            "freigabe",
            "freigegeben",
            "schnittgrößen",
            "schnitt_groesse",
            "M_Ed",
            "eta",
            "prüfer",
            "bestaetigt",
            "utilization",
        ] {
            assert!(verboten(feld), "{feld}");
        }
        for feld in [
            "bauteile",
            "angabe",
            "wert",
            "einheit",
            "begruendung",
            "quelle",
            "pruefen",
            "lasten",
            "teilung",
            "eigengewicht",
        ] {
            assert!(!verboten(feld), "{feld}");
        }
    }

    #[test]
    fn auch_verschachtelte_felder_werden_abgewiesen() {
        let v = json!({"a": [{"b": {"nachweis": true}}]});
        assert!(pruefen(&v, &[]).unwrap_err().contains("nachweis"));
        // Namen von Lastfällen gibt das Projekt vor.
        let v = json!({"kombinationen": [{"name": "K", "faktoren": {"Verformung": 1.0}}]});
        assert!(pruefen(&v, &[]).is_err());
        assert!(pruefen(&v, &["faktoren"]).is_ok());
    }

    #[test]
    fn behauptungen_im_text() {
        for t in [
            "Die Ausnutzung beträgt 85 %.",
            "Der Nachweis ist erfüllt.",
            "Das Bauteil ist freigegeben.",
            "Moment 12 kNm am Auflager",
        ] {
            assert!(aussage(t).is_some(), "{t}");
        }
        for t in [
            "Die Tragfunktion ist nicht nachgewiesen.",
            "Gibt es eine statische Berechnung?",
            "Dicke 24 cm, die Decke liegt vermutlich auf.",
        ] {
            assert_eq!(aussage(t), None, "{t}");
        }
    }
}
