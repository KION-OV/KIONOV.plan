//! Kleine, geschlossene Befehlssprache für lokale Transkripte.
//! Unbekannte oder nicht verbrauchte Wörter führen nie zu einer Aktion.
use super::*;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Measure {
    Width,
    Height,
    Sill,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Action {
    Select(u32),
    Size(u32, Measure, f64),
    Details(BTreeSet<u32>),
    Output(Meta),
}
const OBJECT:&str="Objekt unklar. Typ und Nummer im aktiven Geschoss angeben. / Indicare tipo e numero al piano attivo.";
const UNIT:&str="Genau ein Zielmaß mit Einheit angeben, z. B. 1,20 m. / Indicare una sola misura con unità, per esempio 1,20 m.";
const FIELD: &str =
    "Breite, Höhe oder Brüstung ausdrücklich nennen. / Specificare larghezza, altezza o davanzale.";
const AMBIG:&str="Auftrag unklar. Bitte einen der Beispielsätze anpassen. / Comando ambiguo. Adattare uno degli esempi.";
const PRINT:&str="Ausgabe prüfen. Beispiel A2, 1:50, Italienisch. / Verificare tavola, ad esempio A2, 1:50, italiano.";
pub(crate) fn digit(s: &str) -> &str {
    match s {
        "null" | "zero" => "0",
        "eins" | "uno" | "un" => "1",
        "zwei" | "due" => "2",
        "drei" | "tre" => "3",
        "vier" | "quattro" => "4",
        "fünf" | "cinque" => "5",
        "sechs" | "sei" => "6",
        "sieben" | "sette" => "7",
        "acht" | "otto" => "8",
        "neun" | "nove" => "9",
        "zehn" | "dieci" => "10",
        "zwanzig" | "venti" => "20",
        "einundzwanzig" | "ventuno" => "21",
        "zweiundzwanzig" | "ventidue" => "22",
        "fünfundzwanzig" | "venticinque" => "25",
        "dreißig" | "trenta" => "30",
        "vierzig" | "quaranta" => "40",
        "fünfzig" | "cinquanta" => "50",
        "sechzig" | "sessanta" => "60",
        "siebzig" | "settanta" => "70",
        "achtzig" | "ottanta" => "80",
        "neunzig" | "novanta" => "90",
        "hundert" | "einhundert" | "cento" => "100",
        "zweihundert" | "duecento" => "200",
        _ => s,
    }
}
fn tokens(input: &str) -> Result<Vec<String>, String> {
    if input.trim().is_empty() || input.len() > 2000 {
        return Err(AMBIG.into());
    }
    let s = input
        .to_lowercase()
        .replace("l'altezza", "altezza")
        .replace("l’altezza", "altezza");
    let chars: Vec<_> = s.chars().collect();
    let mut list = Vec::<String>::new();
    let mut tok = String::new();
    let mut num = false;
    for (i, &c) in chars.iter().enumerate() {
        // Bindestriche gehören ausschließlich zu einer eigenständigen Kennung.
        // Niemals ein Minuszeichen hinter "auf" oder "breit" verschlucken.
        if c == '-'
            && matches!(tok.as_str(), "f" | "t" | "w")
            && chars.get(i + 1).is_some_and(char::is_ascii_digit)
        {
            list.push(std::mem::take(&mut tok));
            continue;
        }
        if matches!(c, ',' | '.')
            && num
            && !tok.is_empty()
            && chars.get(i + 1).is_some_and(char::is_ascii_digit)
        {
            tok.push('.');
            continue;
        }
        let number = c.is_ascii_digit();
        if !c.is_alphanumeric() || number != num {
            if !tok.is_empty() {
                list.push(digit(&tok).to_string());
                tok.clear()
            }
        }
        num = number;
        if c.is_alphanumeric() {
            tok.push(c);
        } else if c == ':' {
            list.push(":".into());
        } else if !c.is_whitespace() && !matches!(c, '.' | ',' | '!' | '?') {
            return Err(AMBIG.into());
        }
    }
    if !tok.is_empty() {
        list.push(digit(&tok).to_string());
    }
    let mut j = 0;
    while j < list.len() {
        if matches!(&*list[j], "komma" | "virgola") {
            if j == 0
                || j + 1 >= list.len()
                || ![&list[j - 1], &list[j + 1]]
                    .iter()
                    .all(|s| s.chars().all(|x| x.is_ascii_digit()))
            {
                return Err(UNIT.into());
            }
            let decimal = format!("{}.{}", list[j - 1], list[j + 1]);
            list.splice(j - 1..=j + 1, [decimal]);
        } else {
            j += 1
        }
    }
    Ok(list)
}
fn target(s: &str) -> Option<Kind> {
    match s {
        "fenster" | "fensters" | "finestra" | "finestre" | "f" => Some(Kind::Window),
        "tür" | "tuer" | "porta" | "t" => Some(Kind::Door),
        "wand" | "parete" | "muro" | "w" => Some(Kind::Wall),
        _ => None,
    }
}
fn factor(s: &str) -> Option<f64> {
    match s {
        "m" | "meter" | "metern" | "metro" | "metri" => Some(1.0),
        "cm" | "zentimeter" | "zentimetern" | "centimetro" | "centimetri" => Some(0.01),
        "mm" | "millimeter" | "millimetern" | "millimetro" | "millimetri" => Some(0.001),
        _ => None,
    }
}
fn length(tokens: &[&str]) -> Result<f64, String> {
    let [n, unit] = tokens else {
        return Err(UNIT.into());
    };
    let raw = n.parse::<f64>().map_err(|_| UNIT)?;
    let v = raw * factor(unit).ok_or(UNIT)?;
    if !v.is_finite() || v < 0. || v > 100. || n.split_once('.').is_some_and(|(_, b)| b.len() > 3) {
        return Err(UNIT.into());
    }
    Ok(v)
}
fn output(args: &[&str], origin: &Meta) -> Result<Action, String> {
    let mut m = origin.clone();
    let mut seen = [false; 4];
    let mut t = args;
    while !t.is_empty() {
        let (key, n) = match t {
            ["planausgabe" | "ausgabe" | "druck" | "tavola" | "tavole" | "stampa" | "plan"
            | "pdf" | "bereite" | "vor" | "prepara" | "für" | "per" | "auf" | "in" | "format"
            | "formato" | "die" | "la" | "im" | "maßstab" | "scala" | "und" | "e" | "bitte", ..] =>
            {
                t = &t[1..];
                continue;
            }
            ["a", num, ..] => {
                m.format = SIZES
                    .iter()
                    .position(|v| *v == format!("A{num}"))
                    .ok_or(PRINT)?;
                (0, 2)
            }
            ["1", ":" | "zu" | "a", num, ..] => {
                m.scale = num.parse().map_err(|_| PRINT)?;
                (1, 3)
            }
            ["italienisch" | "italiano" | "italiana", ..] => {
                m.lang = 1;
                (2, 1)
            }
            ["deutsch" | "tedesco" | "tedesca", ..] => {
                m.lang = 0;
                (2, 1)
            }
            ["englisch" | "inglese", ..] => {
                m.lang = 2;
                (2, 1)
            }
            ["französisch" | "francese", ..] => {
                m.lang = 3;
                (2, 1)
            }
            ["index" | "indice" | "revision" | "revisione", v, ..]
                if v.len() == 1 && v.chars().all(|c| c.is_ascii_alphanumeric()) =>
            {
                m.revision = v.to_ascii_uppercase();
                (3, 2)
            }
            _ => return Err(PRINT.into()),
        };
        if seen[key] {
            return Err(PRINT.into());
        }
        seen[key] = true;
        t = &t[n..];
    }
    m.validate()?;
    if &m == origin {
        return Err("Ausgabe unverändert. / Tavola invariata.".into());
    }
    Ok(Action::Output(m))
}
pub(super) fn parse(text: &str, p: &Plan) -> Result<Action, String> {
    let words = tokens(text)?;
    let mut t: Vec<_> = words.iter().map(String::as_str).collect();
    let has = |choices: &[&str]| t.iter().any(|s| choices.contains(s));
    if has(&[
        "planausgabe",
        "ausgabe",
        "druck",
        "tavola",
        "tavole",
        "stampa",
        "pdf",
    ]) {
        return output(&t, &p.book.meta);
    }
    let group = has(&[
        "details",
        "detailgruppe",
        "detail",
        "anschlüsse",
        "dettagli",
        "gruppo",
    ]);
    let selected = has(&[
        "dieses",
        "diese",
        "dieser",
        "ausgewählte",
        "markierte",
        "questa",
        "questo",
        "selezionata",
        "selezionato",
    ]);
    let all = has(&["alle", "tutte"]);
    let active = has(&["geschoss", "ebene", "piano"]);
    let choose = has(&["wähle", "markiere", "auswählen", "seleziona", "scegli"]);
    let mut kind = None;
    let mut field = None;
    t.retain(|&s| {
        if let Some(k) = target(s) {
            if kind.is_some_and(|x| x != k) {
                return true;
            }
            kind = Some(k);
            return false;
        }
        let f = match s {
            "breite" | "breit" | "larghezza" | "larga" | "largo" => Some(Measure::Width),
            "höhe" | "hoch" | "altezza" | "alta" | "alto" => Some(Measure::Height),
            "brüstung" | "brüstungshöhe" | "davanzale" | "parapetto" => Some(Measure::Sill),
            _ => None,
        };
        if let Some(f) = f {
            if field.is_some() {
                return true;
            }
            field = Some(f);
            return false;
        }
        !matches!(
            s,
            "bitte"
                | "die"
                | "der"
                | "das"
                | "den"
                | "auf"
                | "von"
                | "an"
                | "aus"
                | "mit"
                | "für"
                | "nummer"
                | "nr"
                | "im"
                | "dieser"
                | "dieses"
                | "diese"
                | "markierte"
                | "ausgewählte"
                | "selezionato"
                | "selezionata"
                | "questo"
                | "questa"
                | "della"
                | "del"
                | "dei"
                | "di"
                | "per"
                | "la"
                | "le"
                | "il"
                | "delle"
                | "al"
                | "in"
                | "sul"
                | "a"
                | "numero"
                | "stelle"
                | "stellen"
                | "ein"
                | "ändere"
                | "setze"
                | "setzen"
                | "mach"
                | "mache"
                | "imposta"
                | "modifica"
                | "wähle"
                | "markiere"
                | "auswählen"
                | "seleziona"
                | "scegli"
                | "details"
                | "detailgruppe"
                | "detail"
                | "anschlüsse"
                | "dettagli"
                | "gruppo"
                | "bereite"
                | "vor"
                | "prepara"
                | "öffne"
                | "apri"
                | "alle"
                | "tutte"
                | "geschoss"
                | "ebene"
                | "piano"
                | "aktiven"
                | "aktuelle"
                | "aktuellen"
                | "attivo"
                | "corrente"
        )
    });
    let k = kind.ok_or(OBJECT)?;
    let by_id = |id: u32| {
        crate::app::find(&p.doc, id)
            .filter(|i| i.kind == k)
            .map(|_| id)
            .ok_or_else(|| OBJECT.to_owned())
    };
    if group {
        if k != Kind::Window || field.is_some() || choose {
            return Err(AMBIG.into());
        }
        let mut ids = BTreeSet::new();
        if all && t.is_empty() && !selected {
            let count = p.book.house.as_ref().map_or(1, |h| h.levels.len());
            for ix in 0..count {
                if active && ix != p.book.index() {
                    continue;
                }
                let doc = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix));
                ids.extend(doc.items.iter().filter(|i| i.kind == k).map(|i| i.id));
            }
        } else if selected && !all && t.is_empty() {
            ids.insert(by_id(p.sel.ok_or(OBJECT)?)?);
        } else if !selected && !all {
            let mut conj = true;
            for token in t {
                if matches!(token, "und" | "e") {
                    if conj {
                        return Err(AMBIG.into());
                    }
                    conj = true;
                    continue;
                }
                let id = token.parse::<u32>().map_err(|_| OBJECT)?;
                let item = crate::app::find(p.book.plan(&p.doc, id), id)
                    .filter(|i| i.kind == k)
                    .ok_or(OBJECT)?;
                if active {
                    by_id(id)?;
                }
                if !ids.insert(item.id) {
                    return Err(OBJECT.into());
                }
                conj = false;
            }
            if conj {
                return Err(OBJECT.into());
            }
        } else {
            return Err(OBJECT.into());
        }
        if ids.is_empty() {
            return Err(OBJECT.into());
        }
        return Ok(Action::Details(ids));
    }
    if all || active {
        return Err(AMBIG.into());
    }
    let id = if selected {
        by_id(p.sel.ok_or(OBJECT)?)?
    } else {
        let id = t.first().ok_or(OBJECT)?.parse().map_err(|_| OBJECT)?;
        t.remove(0);
        by_id(id)?
    };
    if field.is_none() && choose && t.is_empty() {
        return Ok(Action::Select(id));
    }
    if choose {
        return Err(AMBIG.into());
    }
    let field = field.ok_or(FIELD)?;
    if field == Measure::Width && !k.is_opening() || field == Measure::Sill && k != Kind::Window {
        return Err(FIELD.into());
    }
    let parts: Vec<_> = t
        .split(|w| matches!(*w, "nein" | "korrektur" | "anzi" | "correzione"))
        .collect();
    let v = match &parts[..] {
        [a] => length(a)?,
        [a, b] => {
            length(a)?;
            length(b)?
        }
        _ => return Err(UNIT.into()),
    };
    Ok(Action::Size(id, field, v))
}

#[test]
fn bindestrich_nur_nach_kennzeichen() {
    assert_eq!(
        tokens("F-21 T-13 W-01").unwrap(),
        ["f", "21", "t", "13", "w", "01"]
    );
    for bad in [
        "auf-1,8 m",
        "breit-2 m",
        "finestra -1m",
        "Fenster F--21",
        "Fenster F- 1",
        "Wand −2",
    ] {
        assert!(tokens(bad).is_err(), "{bad}");
    }
}
