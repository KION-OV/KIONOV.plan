//! Lokale Zuordnung zum selben Auftragsschema wie eine geprüfte Modellantwort.
use super::*;

pub(super) fn antwort(obj: Value) -> String {
    json!({"fachauftrag":"bauphysik","anlass":"Am aktuellen Plan mit den vorhandenen Facheingaben prüfen.","unsicherheiten":[],"auftrag":obj}).to_string()
}
fn frage(text: &str) -> String {
    json!({"fachauftrag":"bauphysik","frage":text}).to_string()
}
fn ziel(t: &str) -> Option<u32> {
    t.strip_prefix('f')?.parse().ok()
}
fn zahl(t: &str) -> Option<f64> {
    match t {
        "ein" | "einen" | "eins" => Some(1.),
        "zwei" => Some(2.),
        "drei" => Some(3.),
        "vier" => Some(4.),
        "fünf" => Some(5.),
        "sechs" => Some(6.),
        _ => t.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.),
    }
}
fn breite(p: &Plan, woerter: &[&str]) -> String {
    let nachfrage="Auf welche absolute Breite in m, cm oder mm soll ich das einzelne markierte Fenster setzen?";
    let Some(id) = p.sel else {
        return frage("Welches Fenster meinst du? Bitte zuerst ein Fenster auswählen.");
    };
    if let Err(e) = fenster(p, id) {
        return frage(&e);
    }
    let mut wert = None;
    let mut mass = None;
    let mut ziel_id = None;
    let mut objekt = false;
    for &w in woerter {
        if let Some(f) = ziel(w) {
            if f != id || ziel_id.replace(f).is_some() {
                return frage("Ist das genannte Fenster einzeln im aktuellen Geschoss markiert?");
            }
            objekt = true;
            continue;
        }
        if matches!(w, "fenster" | "fensterbreite") {
            objekt = true;
            continue;
        }
        if matches!(
            w,
            "mach"
                | "mache"
                | "bitte"
                | "hier"
                | "dieses"
                | "das"
                | "die"
                | "des"
                | "fensters"
                | "gewählte"
                | "markierte"
                | "ausgewählte"
                | "ausgewählten"
                | "markierten"
                | "gewählten"
                | "breit"
                | "breite"
                | "auf"
                | "von"
                | "zu"
                | "setze"
                | "setz"
                | "stelle"
                | "stell"
                | "ein"
                | "einstellen"
                | "ändern"
                | "ändere"
                | "änder"
                | "kannst"
                | "du"
                | "mir"
                | "soll"
                | "sein"
                | "werden"
                | "bauphysik"
                | "bringen"
                | "machen"
                | "verbreitere"
                | "verkleinere"
                | "vergrößere"
        ) {
            continue;
        }
        let mut rest = w;
        for (u, f) in [
            ("millimeter", 0.001),
            ("zentimeter", 0.01),
            ("meter", 1.),
            ("cm", 0.01),
            ("mm", 0.001),
            ("m", 1.),
        ] {
            if let Some(t) = w.strip_suffix(u) {
                if mass.replace(f).is_some() || !t.is_empty() && zahl(t).is_none() {
                    return frage(nachfrage);
                }
                rest = t;
                break;
            }
        }
        if !rest.is_empty() {
            let Some(v) = zahl(rest) else {
                return frage(nachfrage);
            };
            if wert.replace(v).is_some() || rest.starts_with('+') {
                return frage(nachfrage);
            }
        }
    }
    match (wert, mass) {
        (Some(v), Some(m)) if objekt => {
            antwort(json!({"vorgang":"fensterbreite","fenster":id,"breite_m":v*m}))
        }
        _ => frage(nachfrage),
    }
}
const BEGRIFFE: [&[&str]; 14] = [
    &[
        "wärmedurchgang",
        "waermedurchgang",
        "u-wert",
        "u-werte",
        "u-wertes",
    ],
    &["wärmebrücke", "wärmebrücken", "waermebruecke", "psi-wert"],
    &[
        "raumklima",
        "stundenbilanz",
        "energiebedarf",
        "energiebilanz",
        "stundenlauf",
    ],
    &["tageslicht", "licht", "beleuchtung", "kunstlicht"],
    &["schall", "schallschutz", "akustik"],
    &["hygrothermik"],
    &["glaser", "glaserprofil"],
    &["anschlussfeuchte"],
    &["monatsbilanz"],
    &["rechenblatt", "procasaclima"],
    &["fem", "temperaturfeld"],
    &["modellanschluss", "anschluss"],
    &["tageslichtquotient", "tageslichtquotienten"],
    &["gutachten", "bauteilfeuchte"],
];
pub(crate) fn lokal(p: &Plan, text: &str, gewaehlt: bool) -> Option<String> {
    if text.starts_with('{') {
        return serde_json::from_str::<Value>(text)
            .ok()
            .filter(|v| v["fachauftrag"] == "bauphysik")
            .map(|_| text.into());
    }
    let lower = text.to_lowercase().replace(',', ".");
    let w = lower
        .split(|c: char| c.is_whitespace() || ":;?!/".contains(c))
        .map(|t| t.trim_end_matches('.'))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>();
    let hat = |q: &[&str]| q.iter().any(|k| w.contains(k));
    let fen = hat(&["fenster", "fensters", "fensterbreite"]) || w.iter().any(|q| ziel(q).is_some());
    let mass = hat(&["breite", "breit", "fensterbreite", "breiter", "schmaler"]);
    let mut verfahren = (0..14)
        .filter(|i| hat(BEGRIFFE[*i]) || w.contains(&VERFAHREN[*i]))
        .collect::<Vec<_>>();
    if lower.contains("dynamische feuchte") {
        verfahren.push(13);
        verfahren.sort();
        verfahren.dedup();
    }
    let quelle = hat(&["quelle", "quellen", "ausgabe", "ausgabestand"]);
    let variante = hat(&["variante", "varianten"]);
    let rechnen = hat(&[
        "berechne",
        "berechnen",
        "rechnen",
        "rechne",
        "ermittle",
        "simuliere",
        "simulieren",
        "starte",
    ]);
    let vergleich = hat(&["vergleich", "vergleiche", "vergleichst", "vergleichen"]);
    let zeigen = hat(&[
        "zeig",
        "zeige",
        "zeigen",
        "welche",
        "welcher",
        "wie",
        "ergebnis",
        "ergebnisse",
        "werte",
        "auslesen",
        "stand",
        "status",
    ]);
    let wechseln = hat(&[
        "aktiviere",
        "aktivieren",
        "wechsle",
        "wechsel",
        "wechseln",
        "wähle",
        "wählen",
        "umschalten",
        "schalte",
    ]);
    if !(gewaehlt
        || fen && (mass || hat(&["mach", "mache", "verbreitere", "verkleinere", "vergrößere"]))
        || hat(&["bauphysik", "klimahaus"])
        || !verfahren.is_empty() && (rechnen || vergleich || zeigen)
        || variante && (quelle || wechseln))
    {
        return None;
    }
    if hat(&[
        "nicht",
        "kein",
        "keine",
        "oder",
        "statt",
        "ohne",
        "nachweis",
        "nachweisen",
        "freigabe",
        "zertifizieren",
        "normgerecht",
        "genehmigen",
    ]) {
        return Some(frage("Welche einzelne Aktion soll ich ausführen? Fachliche Freigaben kann ich nicht erteilen."));
    }
    if fen && mass {
        if !hat(&[
            "mach",
            "mache",
            "setze",
            "setz",
            "stelle",
            "stell",
            "ändern",
            "ändere",
            "änder",
            "soll",
            "einstellen",
            "verbreitere",
            "verkleinere",
            "vergrößere",
            "machen",
            "bringen",
        ]) {
            return Some(frage(
                "Soll ich die Breite ändern? Bitte die gewünschte Zielbreite mit Einheit angeben.",
            ));
        }
        return Some(breite(p, &w));
    }
    let q = |s: &str| Some(frage(s));
    if fen && !mass && !matches!(verfahren.as_slice(), [2 | 3 | 4 | 12]) {
        return q("Welches Fenstermaß soll sich ändern? Bitte die Zielbreite mit Einheit angeben.");
    }
    if rechnen
        && (hat(&[
            "verschiebe",
            "lösche",
            "ändere",
            "ersetze",
            "setze",
            "zeichne",
            "falls",
            "wenn",
            "außer",
            "zuerst",
            "danach",
        ]) || w.iter().any(|t| {
            t.strip_prefix('w')
                .is_some_and(|s| s.parse::<u32>().is_ok())
        }))
    {
        return q("Die Rechnung verwendet die gespeicherten Facheingaben. Bitte erst das gewünschte Bauteil und seine Werte im Fachbereich prüfen. Welches einzelne Verfahren soll ich danach berechnen?");
    }
    if verfahren.len() > 1
        || rechnen && vergleich
        || wechseln && (rechnen || vergleich || quelle || !verfahren.is_empty())
    {
        return q(
            "Welches einzelne Verfahren oder welche einzelne Änderung soll ich zuerst prüfen?",
        );
    }
    let d = match laden(p) {
        Ok(v) => v,
        Err(e) => return q(&e),
    };
    let mut i = d.studie.selected;
    // Buchstaben in Quellentiteln sind keine Variantenauswahl.
    let genannt = |name: &str| {
        if quelle {
            w.windows(2).any(|s| s[0] == "variante" && s[1] == name)
        } else {
            w.contains(&name)
        }
    };
    let a = genannt("a");
    let b = genannt("b");
    if !vergleich && (a && b || variante && !(a || b) && !zeigen)
        || w.windows(2)
            .any(|s| s[0] == "variante" && !matches!(s[1], "a" | "b" | "ist" | "gilt"))
    {
        return q("Welche Variante soll ich verwenden, A oder B?");
    }
    if a || b {
        i = b as usize
    }
    let fall = ["A", "B"][i];
    if quelle && !zeigen && !rechnen && !vergleich && verfahren.is_empty() {
        if w.iter().filter(|x| **x == "quelle").count() != 1
            || w.iter()
                .filter(|x| matches!(**x, "ausgabe" | "ausgabestand"))
                .count()
                != 1
        {
            return q("Welche einzelne Quelle und welche Ausgabe gelten für die Variante?");
        }
        let original = text
            .split_whitespace()
            .map(|t| t.trim_matches(|c| matches!(c, ':' | ',' | ';')))
            .collect::<Vec<_>>();
        let mut werte = [String::new(), String::new()];
        let mut index = None;
        let mut skip = false;
        for t in original {
            if skip {
                skip = false;
                continue;
            }
            match t.to_lowercase().as_str() {
                "quelle" => index = Some(0usize),
                "ausgabe" | "ausgabestand" => index = Some(1),
                "variante" => {
                    index = None;
                    skip = true
                }
                "eingabe" | "annahme" | "als" => index = None,
                _ => {
                    if let Some(j) = index {
                        if !werte[j].is_empty() {
                            werte[j].push(' ')
                        }
                        werte[j].push_str(t)
                    }
                }
            }
        }
        if werte.iter().any(|v| v.is_empty()) || hat(&["eingabe"]) && hat(&["annahme"]) {
            return q("Welche Quelle und Ausgabe gelten? Zum Beispiel „Bauphysik Variante A Quelle Planstand Ausgabe 2 als Annahme“.");
        }
        return Some(antwort(
            json!({"vorgang":"quelle","variante":fall,"quelle":werte[0],"ausgabe":werte[1],"annahme":!hat(&["eingabe"])}),
        ));
    }
    if wechseln && variante {
        return Some(antwort(json!({"vorgang":"variante","variante":fall})));
    }
    let Some(&v) = verfahren.first() else {
        if zeigen && !rechnen && !vergleich && (quelle || variante || hat(&["stand", "status"])) {
            return Some(antwort(json!({"vorgang":"stand"})));
        }
        return q("Welches Verfahren soll ich berechnen oder anzeigen? Für KlimaHaus bitte Monatsbilanz oder Rechenblatt angeben.");
    };
    if !rechnen && !vergleich && !zeigen || quelle && rechnen {
        return q("Soll ich berechnen, ein vorhandenes Ergebnis zeigen oder A und B vergleichen?");
    }
    let mut obj = json!({"vorgang":if vergleich{"vergleich"}else if rechnen{"rechnen"}else{"ergebnis"},"verfahren":VERFAHREN[v]});
    if !vergleich {
        obj["variante"] = json!(fall)
    }
    let model = &d.studie.project.cases[i].model;
    let padded = format!(" {} ", w.join(" "));
    let is_match = |n: &str| {
        !n.trim().is_empty() && padded.contains(&format!(" {} ", n.trim().to_lowercase()))
    };
    // Stable room keys include slashes. Match them before splitting names
    // into storey and room number. A number may repeat on several floors.
    let keys = lower
        .split_whitespace()
        .map(|t| t.trim_matches(|c| matches!(c, '.' | ':' | '?' | '!' | ';')))
        .collect::<Vec<_>>();
    let mut zones = model
        .zones
        .iter()
        .filter(|z| keys.contains(&z.id.to_lowercase().as_str()))
        .collect::<Vec<_>>();
    if zones.is_empty() {
        zones = model.zones.iter().filter(|z| is_match(&z.name)).collect();
        if zones.is_empty() {
            zones = model
                .zones
                .iter()
                .filter(|z| {
                    z.name
                        .rsplit_once(" · ")
                        .is_some_and(|(_, name)| is_match(name))
                })
                .collect();
        }
    }
    if !matches!(v, 2 | 3 | 4 | 12) && (hat(&["raum", "zone"]) || !zones.is_empty()) {
        return q(
            "Dieses Verfahren verwendet keinen einzelnen Raum. Welches Verfahren ist gemeint?",
        );
    }
    if matches!(v, 2 | 3 | 4 | 12) {
        if fen
            && w.iter()
                .filter_map(|s| ziel(s))
                .any(|id| fenster(p, id).is_err())
        {
            return q("Welches Fenster ist gemeint? Bitte ein einzelnes Fenster markieren.");
        }
        if let [z] = zones.as_slice() {
            obj["raum"] = json!(z.id)
        } else if !zones.is_empty()
            || hat(&["raum", "zone"])
            || w.iter().any(|t| {
                t.strip_prefix('r')
                    .is_some_and(|s| s.parse::<usize>().is_ok())
            })
        {
            return q("Welcher Raum ist gemeint? Bitte einen eindeutigen Namen oder die Raumkennung angeben.");
        } else if matches!(v, 3 | 4 | 12) && model.zones.len() > 1 {
            if let Some((f, _)) = p
                .sel
                .filter(|id| fenster(p, *id).is_ok())
                .and_then(|id| model.opening(id))
                .filter(|_| hat(&["hier", "markiert", "markierten", "ausgewählten"]))
            {
                obj["raum"] = json!(model.zones[f.from].id)
            } else {
                return q("Für welchen Raum? Bitte die Raumkennung angeben oder „hier“ am einzeln ausgewählten Fenster verwenden.");
            }
        }
    }
    if rechnen && (d.stand.quelle[i].trim().is_empty() || d.stand.ausgabe[i].trim().is_empty()) {
        return q(&format!("Welche Quelle und Ausgabe gelten? Bitte zuerst „Bauphysik Variante {fall} Quelle … Ausgabe … als Annahme“ oder die Angaben im Fachformular ergänzen."));
    }
    Some(antwort(obj))
}
