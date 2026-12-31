//! Kurze, eindeutige Eingaben für die Aufteilung einer gezeichneten Hülle.
//! Unbekannte Angaben dürfen nicht unbemerkt aus der Raumliste verschwinden.
use super::*;

pub(super) type Liste = Vec<(String, Option<f64>)>;

pub(super) fn nutzung(text: &str) -> R<&'static str> {
    let s = text.trim().to_lowercase();
    if let Some((name, _)) = varianten::space(&s) {
        return Ok(name);
    }
    Ok(match s.as_str() {
        "flur"|"gang"|"korridor" => "Flur",
        "diele"|"eingangsbereich"|"eingang"|"vorraum" => "Diele",
        "garderobe"=>"Garderobe",
        "ankleide"|"ankleidezimmer"=>"Ankleide",
        "lager"|"abstellraum"|"abstellkammer"=>"Abstellraum",
        "speis"|"speisekammer"=>"Speisekammer",
        "hauswirtschaft"|"hauswirtschaftsraum"|"hwr"=>"Hauswirtschaft",
        "waschküche"|"waschraum"=>"Waschküche",
        "arbeiten"|"arbeitsraum"|"arbeitsplätze"|"buero"=>"Büro",
        "werkstatt"=>"Werkstatt",
        "besprechung"|"besprechungsraum"=>"Besprechung",
        "garage"=>"Garage",
        "keller"|"kellerraum"=>"Keller",
        "wohnküche"=>"Wohnküche",
        "sanitär"|"duschbad"|"dusche"=>"Duschbad",
        "zimmer"=>"Zimmer",
        _=>return Err(format!("Raum „{}“ prüfen. Namen und Flächen mit Kommas trennen oder den Raum direkt in der Zeichnung beschriften.",text.chars().take(32).collect::<String>()))
    })
}
pub(super) fn ziel(a: Option<f64>) -> R<Option<f64>> {
    if a.is_some_and(|x| !(1.0..=2000.).contains(&x)) {
        return Err("Sollfläche zwischen 1 und 2.000 m² wählen. Ohne Angabe bleibt der Flächenwunsch offen.".into());
    }
    Ok(a)
}
/// Das Raumbuch erhält für gleiche Nutzungen in derselben Liste eindeutige Namen.
pub(super) fn benennen(l: &mut Liste) -> R<()> {
    if !(2..=8).contains(&l.len()) {
        return Err("Für die Aufteilung zwei bis acht Räume nennen.".into());
    }
    let mut neu = std::collections::BTreeMap::new();
    let mut zahl = std::collections::BTreeMap::new();
    for (name, _) in l.iter() {
        *zahl.entry(name.clone()).or_insert(0) += 1;
    }
    for (name, _) in l {
        if zahl[&*name] > 1 {
            let nr = neu.entry(name.clone()).or_insert(0);
            *nr += 1;
            *name = format!("{name} {nr}");
        }
    }
    Ok(())
}
pub(super) fn kurz(l: &[(String, Option<f64>)]) -> String {
    l.iter()
        .map(|(name, a)| {
            // Die Nummer hat nur das Raumbuch vergeben. Für die erneute Eingabe
            // stammen die Namen in dieser Liste aus der festen Nutzungsauswahl.
            let name = name.split_whitespace().next().unwrap_or(name);
            match a {
                Some(x) => format!("{} {} m²", name, x.to_string().replace('.', ",")),
                None => name.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn lesen(text: &str) -> R<Liste> {
    let mut norm = String::new();
    let lower = text.to_lowercase().replace(['\n', ';'], ",");
    let mut it = lower.chars().peekable();
    while let Some(c) = it.next() {
        if c == ','
            && norm.ends_with(|x: char| x.is_ascii_digit())
            && it.peek().is_some_and(char::is_ascii_digit)
        {
            norm.push('.');
        } else {
            norm.push(c)
        }
    }
    let mut liste = Vec::new();
    for teil in norm.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let mut w = teil.split_whitespace().peekable();
        while let Some(wort) = w.next() {
            if wort == "und" && !liste.is_empty() && w.peek().is_some() {
                continue;
            }
            let n = match wort {
                "ein" | "eine" | "einen" | "einmal" => Some(1),
                "zwei" => Some(2),
                "drei" => Some(3),
                "vier" => Some(4),
                "fünf" => Some(5),
                "sechs" => Some(6),
                "sieben" => Some(7),
                "acht" => Some(8),
                _ => wort.parse::<usize>().ok(),
            };
            let name = nutzung(if n.is_some() {
                w.next().ok_or("Raumnamen ergänzen.")?
            } else {
                wort
            })?;
            let n = n.unwrap_or(1);
            if n == 0 || n > 8 - liste.len() {
                return Err("Die Aufteilung ist für zwei bis acht Räume möglich.".into());
            }
            let je = w.next_if_eq(&"je").is_some();
            let a = if let Some(token) = w.next_if(|x| x.starts_with(|c: char| c.is_ascii_digit()))
            {
                let roh = token
                    .strip_suffix("m²")
                    .or_else(|| token.strip_suffix("m2"))
                    .or_else(|| token.strip_suffix("qm"))
                    .unwrap_or(token);
                if roh.len() == token.len() {
                    let _ = w.next_if(|x| matches!(*x, "m²" | "m2" | "qm"));
                }
                ziel(Some(roh.parse::<f64>().map_err(|_| {
                    "Fläche in m² angeben, zum Beispiel „Bad 6,5 m²“."
                })?))?
            } else if je {
                return Err("Nach „je“ eine Fläche angeben.".into());
            } else {
                None
            };
            for _ in 0..n {
                liste.push((name.to_owned(), a));
            }
        }
    }
    benennen(&mut liste)?;
    Ok(liste)
}

#[test]
fn skizze_liste_vollstaendig_und_eindeutig() {
    let l = lesen("Flur 8,25 m², zwei Kinderzimmer je 12qm, Wohnen und Küche").unwrap();
    assert_eq!(l.len(), 5);
    assert_eq!(l[0].1, Some(8.25));
    assert_eq!(l[2], ("Kind 2".into(), Some(12.)));
    assert_eq!(lesen(&kurz(&l)).unwrap(), l);
    for ung in [
        "Küche 10 cm, Wohnen",
        "Bad, unbekannt, Küche",
        "Wohnen, Bad je",
        "Küche und Bad neben Eingang",
        "Technik 0, Bad",
        "zwei Zimmer, sieben WC",
    ] {
        assert!(lesen(ung).is_err(), "{ung}");
    }
}
