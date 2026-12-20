use super::*;
const COLS: &str = "Name;Art;X_B_m;Y_B_m;Z_B_m;X_A_m;Y_A_m;Z_A_m";
pub fn csv(marks: &[Mark]) -> String {
    let mut s = format!("{COLS}\r\n");
    for p in marks {
        let kind = if p.role == Role::Anchor {
            "Pass"
        } else {
            "Kontrolle"
        };
        s += &format!("{};{}", p.id, kind);
        for n in p.source.iter().chain(&p.target) {
            s += &format!(";{n:.10}")
        }
        s += "\r\n";
    }
    s
}
pub fn parse(input: &str) -> Result<Vec<Mark>> {
    if input.len() > 256 * 1024 {
        return Err("Die Punktliste ist größer als 256 KiB.".into());
    }
    let mut lines = input
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty());
    if lines.next().map(|l| l.trim()) != Some(COLS) {
        return Err("Die erste Zeile muss den Spalten der CSV-Vorlage entsprechen.".into());
    }
    let mut v = vec![];
    for (i, l) in lines.enumerate() {
        let a = l.split(';').map(str::trim).collect::<Vec<_>>();
        let msg = || {
            format!(
                "Zeile {} · Name, Pass oder Kontrolle und sechs Zahlen in Metern angeben.",
                i + 2
            )
        };
        if a.len() != 8 || !safe(a[0]) || i >= 256 {
            return Err(msg());
        }
        let role = match a[1].to_lowercase().as_str() {
            "pass" | "p" => Role::Anchor,
            "kontrolle" | "k" => Role::Check,
            _ => return Err(msg()),
        };
        let xyz = |j: usize| -> Result<Xyz> {
            let mut xyz = [0.; 3];
            for k in 0..3 {
                xyz[k] = a[j + k]
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_err(|_| msg())?
            }
            if !wolke::valid(xyz) {
                return Err(msg());
            }
            Ok(xyz)
        };
        v.push(Mark {
            id: a[0].into(),
            role,
            source: xyz(2)?,
            target: xyz(5)?,
        });
    }
    if v.is_empty() {
        return Err("Die Punktliste ist leer.".into());
    }
    Ok(v)
}
pub(super) fn safe(n: &str) -> bool {
    !n.trim().is_empty()
        && n.trim() == n
        && n.len() <= 96
        && !n.starts_with(['=', '+', '-', '@'])
        && !n.chars().any(|c| {
            c.is_control() || matches!(c,';'|'"'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
}
pub fn residuals(f: &Report) -> String {
    let mut s = "Name;Art;dX_mm;dY_mm;dZ_mm;Abstand_mm;bis_20_mm\r\n".to_string();
    for p in &f.marks {
        let kind = if p.role == Role::Anchor {
            "Pass"
        } else {
            "Kontrolle"
        };
        let [x, y, z] = p.difference(f.pose()).map(|n| 1000. * n);
        let d = p.mm(f.pose());
        s += &format!(
            "{};{kind};{x:.6};{y:.6};{z:.6};{d:.6};{}\r\n",
            p.id,
            if d <= 20. + 1e-6 { "ja" } else { "nein" }
        );
    }
    s
}
pub fn documents(record: &Record) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = vec![(
        "Stationen.json".into(),
        serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?,
    )];
    if let Some(pair) = &record.pair {
        if !pair.fit.marks.iter().all(|m| safe(&m.id)) {
            return Err("Geeignete Bezeichnungen für den Bericht wählen.".into());
        }
        files.push(("Punktliste.csv".into(), csv(&pair.fit.marks).into_bytes()));
        files.push(("Abweichungen.csv".into(), residuals(&pair.fit).into_bytes()))
    }
    Ok(files)
}
