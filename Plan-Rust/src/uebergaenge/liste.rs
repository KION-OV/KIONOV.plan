//! Kurze, bewusst eindeutige Punktliste für Handmessungen.
//! Bild- und Scanbelege werden ausschließlich im Projekt verknüpft.
use super::*;
const COL: &str = "Bereich;Beleg;Einheit;Marke;Rolle;X;Y;Z";
pub(super) fn role(v: Role) -> &'static str {
    match v {
        Role::Check => "Kontrolle",
        Role::Anchor => "Passpunkt",
    }
}
pub(super) fn manual(a: &Atlas) -> Option<String> {
    if a.bindings.iter().any(Binding::bound) || a.nodes.iter().any(|s| s.ties.is_empty()) {
        return None;
    }
    let mut out = format!("{COL}\r\n");
    for (s, b) in a.nodes.iter().zip(&a.bindings) {
        let refname = match b {
            Binding::Project => "Projekt",
            Binding::Example => "Beispiel",
            Binding::Note(name) => name,
            _ => return None,
        };
        let unit = if s.relative { "rel" } else { "m" };
        for t in &s.ties {
            let [x, y, z] = t.at;
            out += &format!(
                "{};{refname};{unit};{};{};{x};{y};{z}\r\n",
                s.label,
                t.code,
                role(t.role)
            );
        }
    }
    Some(out)
}
pub(super) fn parse(text: &str) -> Result<Atlas> {
    if text.len() > 2 * 1024 * 1024 {
        return Err("Die Punktliste ist größer als 2 MiB.".into());
    }
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim) != Some(COL) {
        return Err(format!("Erwartete Kopfzeile   {COL}"));
    }
    let mut a = Atlas::default();
    let mut index = BTreeMap::new();
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let err = || {
            format!(
                "Zeile {} · Name, Beleg, Einheit, Marke, Rolle und Koordinaten prüfen.",
                n + 2
            )
        };
        let v: Vec<_> = line.split(';').map(str::trim).collect();
        if v.len() != 8 || n > 5000 {
            return Err(err());
        }
        let relative = match v[2] {
            "m" => false,
            "rel" => true,
            _ => return Err(err()),
        };
        let binding = match v[1] {
            "Projekt" => Binding::Project,
            "Beispiel" => Binding::Example,
            s => Binding::Note(s.to_owned()),
        };
        let label = v[0].to_owned();
        let k = *index.entry(label.clone()).or_insert_with(|| {
            let k = a.nodes.len();
            a.nodes.push(Station {
                label,
                relative,
                ties: vec![],
            });
            a.bindings.push(binding.clone());
            k
        });
        if a.bindings[k] != binding || a.nodes[k].relative != relative {
            return Err(err());
        }
        let role = match v[4] {
            "Passpunkt" => Role::Anchor,
            "Kontrolle" => Role::Check,
            _ => return Err(err()),
        };
        let number = |t: &str| t.replace(',', ".").parse::<f64>().map_err(|_| err());
        a.nodes[k].ties.push(Tie {
            code: v[3].to_owned(),
            role,
            at: [number(v[5])?, number(v[6])?, number(v[7])?],
            point: None,
        });
    }
    if a.nodes.len() < 2 {
        return Err(
            "Erst die Projektachsen, danach mindestens einen Aufnahmebereich angeben.".into(),
        );
    }
    a.validate()?;
    Ok(a)
}
pub(super) fn file(path: &Path) -> Result<Atlas> {
    use std::io::Read;
    let mut data = String::new();
    crate::aufnahme::depot::checked_file(path)?
        .take(2 * 1024 * 1024 + 1)
        .read_to_string(&mut data)
        .map_err(crate::aufnahme::depot::io)?;
    parse(&data)
}
