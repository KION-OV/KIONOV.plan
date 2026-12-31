//! Lokale Zuordnung zum selben Auftragsschema wie eine geprüfte Modellantwort.
use super::*;

pub(super) fn antwort(sp: Lang, obj: Value) -> String {
    json!({"fachauftrag":"bauphysik","anlass":sp.t("Am aktuellen Plan mit den vorhandenen Facheingaben prüfen.","Verificare con i dati disponibili nel piano attuale."),"unsicherheiten":[],"auftrag":obj}).to_string()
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
    let sp = sprache(p);
    let nachfrage=sp.t("Auf welche absolute Breite in m, cm oder mm soll ich das einzelne markierte Fenster setzen?","Quale larghezza finale in m, cm o mm devo applicare alla finestra selezionata?");
    let Some(id) = p.sel else {
        return frage(sp.t(
            "Welches Fenster meinst du? Bitte zuerst ein Fenster auswählen.",
            "Quale finestra intendi? Seleziona prima una finestra.",
        ));
    };
    if let Err(e) = fenster(p, id) {
        return frage(&e);
    }
    let mut wert = None;
    let mut mass = None;
    let mut ziel_id = None;
    let hat = |q: &[&str]| q.iter().any(|k| woerter.contains(k));
    let plus = hat(&[
        "verbreitern",
        "verbreitere",
        "breiter",
        "vergrößern",
        "vergrößere",
    ]);
    let minus = hat(&[
        "verschmälern",
        "verschmälere",
        "schmaler",
        "verkleinern",
        "verkleinere",
    ]);
    let delta = hat(&["um"]);
    if (plus && minus)
        || delta && (plus == minus || hat(&["auf"]))
        || !delta && hat(&["breiter", "schmaler"])
        || !delta && (plus || minus) && !hat(&["auf"])
    {
        return frage(sp.t(
            "Meinst du ein Zielmaß oder eine Änderung? Bitte Richtung, Maß und Einheit angeben.",
            "Intendi la larghezza finale o la differenza? Indica direzione, misura e unità.",
        ));
    }
    let mut objekt = hat(&["hier", "dieses", "dasjenige", "diese"]);
    for &w in woerter {
        if let Some(f) = ziel(w) {
            if f != id || ziel_id.replace(f).is_some() {
                return frage(sp.t(
                    "Ist das genannte Fenster einzeln im aktuellen Geschoss markiert?",
                    "La finestra indicata è l’unica selezionata nel piano attivo?",
                ));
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
            "um" | "was"
                | "heißt"
                | "heisst"
                | "bedeutet"
                | "bleibt"
                | "für"
                | "wand"
                | "außenwand"
                | "aussenwand"
                | "wenn"
                | "wir"
                | "der"
                | "dann"
                | "verbreitern"
                | "vergrößern"
                | "verkleinern"
                | "verschmälern"
                | "verschmälere"
                | "breiter"
                | "schmaler"
                | "mach"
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
        (Some(v), Some(m)) if objekt && delta => {
            let change = if minus { -v * m } else { v * m };
            antwort(
                sp,
                json!({"vorgang":"fensterdelta","fenster":id,"delta_m":change}),
            )
        }
        (Some(v), Some(m)) if objekt => antwort(
            sp,
            json!({"vorgang":"fensterbreite","fenster":id,"breite_m":v*m}),
        ),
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
    let sp = sprache(p);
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
    // The small offline grammar is also usable with the Italian forms.
    // Source titles and identifiers are taken from the original text below.
    let mut w = w;
    let italiano = w.iter().any(|t| {
        matches!(
            *t,
            "calcola"
                | "confronta"
                | "mostra"
                | "fonte"
                | "edizione"
                | "attiva"
                | "seleziona"
                | "casaclima"
                | "risultati"
                | "risultato"
        )
    });
    if italiano {
        for token in &mut w {
            *token = match *token {
                "calcola" => "berechne",
                "confronta" => "vergleiche",
                "mostra" => "zeige",
                "attiva" | "seleziona" => "wähle",
                "fonte" => "quelle",
                "edizione" => "ausgabe",
                "ipotesi" => "annahme",
                "dato" => "eingabe",
                "locale" | "stanza" => "raum",
                "qui" => "hier",
                "stato" => "stand",
                "risultati" | "risultato" => "ergebnis",
                "varianti" => "varianten",
                "non" => "nicht",
                "oppure" | "o" => "oder",
                "senza" => "ohne",
                "certifica" | "approva" => "freigabe",
                "modifica" | "sostituisci" | "sposta" | "elimina" => "ändere",
                "se" => "wenn",
                t => t,
            }
        }
    }
    if w.iter().any(|x| {
        matches!(
            *x,
            "finestra"
                | "larghezza"
                | "allarga"
                | "allargare"
                | "allarghiamo"
                | "restringi"
                | "restringere"
        )
    }) {
        let relative = w.iter().any(|x| {
            matches!(
                *x,
                "allarga" | "allargare" | "allarghiamo" | "restringi" | "restringere"
            )
        });
        for token in &mut w {
            *token = match *token {
                "finestra" => "fenster",
                "qui" => "hier",
                "questa" => "diese",
                "larghezza" => "breite",
                "larga" => "breit",
                "allarga" | "allargare" | "allarghiamo" => "verbreitern",
                "restringi" | "restringere" => "verschmälern",
                "di" if relative => "um",
                "imposta" | "porta" => "setze",
                "a" => "auf",
                "deve" => "soll",
                "essere" => "sein",
                "la" | "della" => "die",
                "se" => "wenn",
                "cosa" | "quanto" => "was",
                "resta" | "rimane" => "bleibt",
                "parete" => "wand",
                "esterna" => "außenwand",
                "tre" => "drei",
                "due" => "zwei",
                "quattro" => "vier",
                "metri" | "metro" => "meter",
                "centimetri" | "centimetro" => "zentimeter",
                "millimetri" | "millimetro" => "millimeter",
                "non" => "nicht",
                "oppure" | "o" => "oder",
                t => t,
            }
        }
    }
    let hat = |q: &[&str]| q.iter().any(|k| w.contains(k));
    let hinweis = hat(&["hier", "dieses", "diese"])
        && hat(&["breit", "breite", "breiter", "schmaler"])
        && (gewaehlt
            || hat(&["wand", "außenwand", "aussenwand"])
            || p.sel.is_some_and(|id| fenster(p, id).is_ok()));
    let fen = hinweis
        || hat(&["fenster", "fensters", "fensterbreite"])
        || w.iter().any(|q| ziel(q).is_some());
    let mass = hat(&[
        "verbreitern",
        "verbreitere",
        "verschmälern",
        "verschmälere",
        "breite",
        "breit",
        "fensterbreite",
        "breiter",
        "schmaler",
    ]);
    let mut verfahren = (0..14)
        .filter(|i| hat(BEGRIFFE[*i]) || w.contains(&VERFAHREN[*i]))
        .collect::<Vec<_>>();
    if italiano {
        for (i, label) in super::super::verfahren(Lang::It).iter().enumerate() {
            if lower.contains(&label.to_lowercase()) {
                verfahren.push(i);
            }
        }
        for (i, term) in [
            (0, "trasmittanza"),
            (1, "ponte termico"),
            (2, "clima interno"),
            (3, "luce naturale"),
            (4, "acustica"),
            (5, "igrotermia"),
            (7, "umidità nei nodi"),
            (8, "bilancio mensile"),
            (9, "foglio di calcolo"),
            (10, "campo di temperatura"),
            (11, "nodo sul modello"),
            (12, "fattore di luce diurna"),
            (13, "umidità dinamica"),
        ] {
            if lower.contains(term) {
                verfahren.push(i);
            }
        }
        verfahren.sort_unstable();
        verfahren.dedup();
    }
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
        || hat(&["bauphysik", "klimahaus", "casaclima"])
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
        return Some(frage(sp.t("Welche einzelne Aktion soll ich ausführen? Fachliche Freigaben kann ich nicht erteilen.","Quale singola azione devo eseguire? Non posso rilasciare approvazioni tecniche.")));
    }
    if fen && mass {
        if hat(&["außenwand", "aussenwand"]) {
            let d = match laden(p) {
                Ok(d) => d,
                Err(e) => return Some(frage(&e)),
            };
            if !p
                .sel
                .and_then(|id| d.studie.case().model.opening(id))
                .is_some_and(|(f, _)| f.to.is_none())
            {
                return Some(frage(sp.t("Welches Fenster an der Außenwand ist gemeint? Bitte ein einzelnes Außenfenster markieren.","Quale finestra della parete esterna intendi? Seleziona una sola finestra esterna.")));
            }
        }
        if !hat(&[
            "verbreitern",
            "verschmälern",
            "verschmälere",
            "breiter",
            "schmaler",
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
            return Some(frage(sp.t(
                "Soll ich die Breite ändern? Bitte die gewünschte Zielbreite mit Einheit angeben.",
                "Devo cambiare la larghezza? Indica la misura finale con l’unità.",
            )));
        }
        return Some(breite(p, &w));
    }
    let q = |s: &str| Some(frage(s));
    if fen && !mass && !matches!(verfahren.as_slice(), [2 | 3 | 4 | 12]) {
        return q(sp.t("Welches Fenstermaß soll sich ändern? Bitte die Zielbreite mit Einheit angeben.","Quale dimensione della finestra deve cambiare? Indica la larghezza finale con l’unità."));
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
        return q(sp.t("Die Rechnung verwendet die gespeicherten Facheingaben. Bitte erst das gewünschte Bauteil und seine Werte im Fachbereich prüfen. Welches einzelne Verfahren soll ich danach berechnen?","Il calcolo usa i dati salvati. Verifica prima componente e valori. Quale singolo metodo devo applicare?"));
    }
    if verfahren.len() > 1
        || rechnen && vergleich
        || wechseln && (rechnen || vergleich || quelle || !verfahren.is_empty())
    {
        return q(sp.t(
            "Welches einzelne Verfahren oder welche einzelne Änderung soll ich zuerst prüfen?",
            "Quale metodo o modifica devo verificare per primo?",
        ));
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
        return q(sp.t(
            "Welche Variante soll ich verwenden, A oder B?",
            "Quale variante devo usare, A o B?",
        ));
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
            return q(sp.t(
                "Welche einzelne Quelle und welche Ausgabe gelten für die Variante?",
                "Quale fonte e quale edizione valgono per la variante?",
            ));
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
                "quelle" | "fonte" => index = Some(0usize),
                "ausgabe" | "ausgabestand" | "edizione" => index = Some(1),
                "variante" => {
                    index = None;
                    skip = true
                }
                "eingabe" | "annahme" | "als" | "dato" | "ipotesi" | "come" => index = None,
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
            return q(sp.t("Welche Quelle und Ausgabe gelten? Zum Beispiel „Bauphysik Variante A Quelle Planstand Ausgabe 2 als Annahme“.","Quale fonte ed edizione valgono? Inserirle prima nel modulo."));
        }
        return Some(antwort(
            sp,
            json!({"vorgang":"quelle","variante":fall,"quelle":werte[0],"ausgabe":werte[1],"annahme":!hat(&["eingabe"])}),
        ));
    }
    if wechseln && variante {
        return Some(antwort(sp, json!({"vorgang":"variante","variante":fall})));
    }
    let Some(&v) = verfahren.first() else {
        if zeigen && !rechnen && !vergleich && (quelle || variante || hat(&["stand", "status"])) {
            return Some(antwort(sp, json!({"vorgang":"stand"})));
        }
        return q(sp.t("Welches Verfahren soll ich berechnen oder anzeigen? Für KlimaHaus bitte Monatsbilanz oder Rechenblatt angeben.","Quale metodo devo calcolare o mostrare? Per CasaClima scegli il bilancio mensile o il foglio di calcolo."));
    };
    if !rechnen && !vergleich && !zeigen || quelle && rechnen {
        return q(sp.t(
            "Soll ich berechnen, ein vorhandenes Ergebnis zeigen oder A und B vergleichen?",
            "Devo calcolare, mostrare un risultato disponibile o confrontare A e B?",
        ));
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
        return q(sp.t(
            "Dieses Verfahren verwendet keinen einzelnen Raum. Welches Verfahren ist gemeint?",
            "Questo metodo non riguarda un singolo locale. Quale metodo intendi?",
        ));
    }
    if matches!(v, 2 | 3 | 4 | 12) {
        if fen
            && w.iter()
                .filter_map(|s| ziel(s))
                .any(|id| fenster(p, id).is_err())
        {
            return q(sp.t(
                "Welches Fenster ist gemeint? Bitte ein einzelnes Fenster markieren.",
                "Quale finestra intendi? Seleziona una sola finestra.",
            ));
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
            return q(sp.t("Welcher Raum ist gemeint? Bitte einen eindeutigen Namen oder die Raumkennung angeben.","Quale locale intendi? Indica un nome univoco o il codice del locale."));
        } else if matches!(v, 3 | 4 | 12) && model.zones.len() > 1 {
            if let Some((f, _)) = p
                .sel
                .filter(|id| fenster(p, *id).is_ok())
                .and_then(|id| model.opening(id))
                .filter(|_| hat(&["hier", "markiert", "markierten", "ausgewählten"]))
            {
                obj["raum"] = json!(model.zones[f.from].id)
            } else {
                return q(sp.t("Für welchen Raum? Bitte die Raumkennung angeben oder „hier“ am einzeln ausgewählten Fenster verwenden.","Per quale locale? Indica il codice del locale o seleziona una sola finestra."));
            }
        }
    }
    if rechnen && (d.stand.quelle[i].trim().is_empty() || d.stand.ausgabe[i].trim().is_empty()) {
        return q(&fachtext!(sp,"Welche Quelle und Ausgabe gelten? Bitte zuerst „Bauphysik Variante {fall} Quelle … Ausgabe … als Annahme“ oder die Angaben im Fachformular ergänzen.","Quale fonte ed edizione valgono? Completa i dati della variante {fall} nel modulo."));
    }
    Some(antwort(sp, obj))
}
