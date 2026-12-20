//! Eine eng begrenzte, bewusst eindeutige Eingabe für Text und Diktat.
//! Unklare Richtungen und nicht genannte Öffnungen werden nie ergänzt.
use super::*;
const HELP:&str="Pro Öffnung Nummer, Abstand, Einheit und Richtung nennen. Zum Beispiel „Fenster 125 um 125 mm zum Wandende“.";
fn tokens(input: &str) -> Vec<String> {
    let src = input.trim().to_lowercase();
    let mut parts = vec![];
    let mut token = String::new();
    let mut iter = src.chars().peekable();
    let push = |s: &mut String, p: &mut Vec<String>| {
        if !s.is_empty() {
            p.push(std::mem::take(s))
        }
    };
    while let Some(c) = iter.next() {
        if c.is_alphabetic() {
            if token.ends_with(|x: char| x.is_ascii_digit()) {
                push(&mut token, &mut parts)
            }
            token.push(c)
        } else if c.is_ascii_digit() {
            if token.ends_with(char::is_alphabetic) {
                push(&mut token, &mut parts)
            }
            token.push(c)
        } else if (c == ',' || c == '.')
            && token.ends_with(|x: char| x.is_ascii_digit())
            && iter.peek().is_some_and(|x| x.is_ascii_digit())
        {
            token.push('.')
        } else {
            push(&mut token, &mut parts);
            if c == ';' || c == ',' || c == '\n' {
                parts.push("und".into())
            } else if !c.is_whitespace() && c != '.' && c != ':' {
                parts.push(if c == '−' {
                    "-".into()
                } else {
                    c.to_string()
                })
            }
        }
    }
    push(&mut token, &mut parts);
    parts
}
pub(super) fn looks_like(input: &str) -> bool {
    let t = tokens(input);
    let count = t
        .iter()
        .filter(|x| {
            matches!(
                x.as_str(),
                "fenster" | "tür" | "tuer" | "öffnung" | "finestra" | "porta" | "#"
            )
        })
        .count();
    count >= 2
        && t.iter().any(|x| matches!(x.as_str(), "und" | "e"))
        && t.iter().any(|x| {
            matches!(
                x.as_str(),
                "versetze"
                    | "verschiebe"
                    | "verschieben"
                    | "versetzen"
                    | "sposta"
                    | "wandanfang"
                    | "wandende"
                    | "+"
                    | "-"
            )
        })
}
fn prefix(t: &mut &[&str], words: &[&str]) -> bool {
    if t.first().is_some_and(|n| words.contains(n)) {
        *t = &t[1..];
        true
    } else {
        false
    }
}
fn next<'a>(t: &mut &[&'a str]) -> R<&'a str> {
    let (a, b) = t.split_first().ok_or(HELP)?;
    *t = b;
    Ok(*a)
}
fn line(mut words: &[&str], a: &Basis) -> R<Line> {
    prefix(&mut words, &["bitte"]);
    if words.starts_with(&["per", "favore"]) {
        words = &words[2..]
    }
    prefix(&mut words, &["versetze", "verschiebe", "sposta"]);
    prefix(&mut words, &["bitte"]);
    prefix(&mut words, &["das", "die", "la"]);
    let window = prefix(&mut words, &["fenster", "finestra"]);
    let door = !window && prefix(&mut words, &["tür", "tuer", "porta"]);
    if !door && !window {
        prefix(&mut words, &["öffnung", "oeffnung", "apertura"]);
    }
    prefix(&mut words, &["nummer", "nr", "numero"]);
    prefix(&mut words, &["#"]);
    let id = next(&mut words)?.parse::<u32>().map_err(|_| HELP)?;
    let cut = &a
        .items
        .get(&id)
        .ok_or_else(|| format!("#{id} ist keine vorhandene Öffnung."))?
        .item;
    if (window && cut.kind != crate::kern::Kind::Window)
        || (door && cut.kind != crate::kern::Kind::Door)
    {
        return Err(format!("Die genannte Art stimmt bei #{id} nicht."));
    }
    prefix(&mut words, &["um", "di"]);
    let sign = if prefix(&mut words, &["+", "plus"]) {
        1
    } else if prefix(&mut words, &["-", "minus", "meno"]) {
        -1
    } else {
        0
    };
    let n = next(&mut words)?.parse::<f64>().map_err(|_| HELP)?;
    let factor = match next(&mut words)? {
        "mm" | "millimeter" | "millimetri" => 1.,
        "cm" | "zentimeter" | "centimetri" => 10.,
        "m" | "meter" | "metri" => 1000.,
        _ => return Err(HELP.into()),
    };
    let direction = if words.starts_with(&["zum", "wandende"]) {
        words = &words[2..];
        1
    } else if words.starts_with(&["zum", "wandanfang"]) {
        words = &words[2..];
        -1
    } else if words.starts_with(&["verso", "fine", "parete"]) {
        words = &words[3..];
        1
    } else if words.starts_with(&["verso", "inizio", "parete"]) {
        words = &words[3..];
        -1
    } else {
        0
    };
    prefix(&mut words, &["verschieben", "versetzen"]);
    if !words.is_empty()
        || (sign != 0 && direction != 0 && sign != direction)
        || sign == 0 && direction == 0
    {
        return Err(HELP.into());
    }
    let mm = n
        * factor
        * if sign != 0 {
            sign as f64
        } else {
            direction as f64
        };
    if !mm.is_finite() || (mm * 1000. - (mm * 1000.).round()).abs() > 1e-6 {
        return Err(HELP.into());
    }
    let mut line = Line::new(Some(id));
    line.number = format!("{mm:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",");
    line.amount()?;
    Ok(line)
}
pub(super) fn parse(text: &str, b: &Basis) -> R<Vec<Line>> {
    if text.len() > 8000 {
        return Err("Auftrag bitte kürzen.".into());
    }
    let v = tokens(text);
    let v = v.iter().map(|t| t.as_str()).collect::<Vec<_>>();
    let mut list = vec![];
    let mut seen = BTreeSet::new();
    if v.last().is_some_and(|x| *x == "und" || *x == "e") {
        return Err(HELP.into());
    }
    for row in v
        .split(|x| *x == "und" || *x == "e")
        .filter(|row| !row.is_empty())
    {
        let l = line(row, b)?;
        if !seen.insert(l.key()) || list.len() >= LIMIT {
            return Err(format!("Bis zu {LIMIT} verschiedene Öffnungen angeben."));
        }
        list.push(l);
    }
    if list.is_empty() {
        return Err(HELP.into());
    }
    Ok(list)
}
