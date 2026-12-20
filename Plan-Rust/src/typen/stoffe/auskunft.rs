//! Auskunft aus den aktuellen Typbindungen, auch bei Arbeit in einem anderen Geschoss.
use super::*;
fn parse(line: &str) -> Option<(bool, &str)> {
    for (start, end, it) in [
        ("wo ist ", " verbaut", false),
        ("wie viel ", " ist verbaut", false),
        ("wie viel ", " brauchen wir", false),
        ("wo verwenden wir ", "", false),
        ("dove usiamo ", "", true),
        ("dove è usata ", "", true),
        ("dove è usato ", "", true),
        ("quanta ", " abbiamo usato", true),
        ("quanto ", " abbiamo usato", true),
    ] {
        if let Some(q) = line.strip_prefix(start).and_then(|v| v.strip_suffix(end)) {
            let name = q.trim();
            let name = if it {
                name.strip_prefix("la ")
                    .or_else(|| name.strip_prefix("il "))
                    .unwrap_or(name)
            } else {
                name
            };
            if !name.is_empty() {
                return Some((it, name));
            }
        }
    }
    None
}
impl Plan {
    pub(crate) fn material_report(&self, line: &str) -> Option<String> {
        let line = line.trim().trim_end_matches(['.', '?', '!']).to_lowercase();
        let (it, name) = parse(line.strip_prefix("bitte ").unwrap_or(&line))?;
        let records = catalog(&self.doc, &self.book, &[]);
        let mut results = records.iter().filter(|r| {
            r.key
                .value
                .name
                .split(" / ")
                .any(|s| s.to_lowercase() == name)
                || r.key.value.name.to_lowercase() == name
                || r.key.id.to_lowercase() == name
        });
        let Some(r) = results.next() else {
            // Andere Fachfragen übernimmt die normale Gesprächsführung.
            return None;
        };
        if results.next().is_some() {
            return Some(
                if it {
                    "Più materiali con lo stesso nome. Verifica la fonte nella libreria."
                } else {
                    "Mehrere Materialstände. Bitte Quelle in der Baustoffliste prüfen."
                }
                .into(),
            );
        }
        let scopes = r.uses.iter().map(|u| u.kind).collect();
        let (n, v) = r.totals(&scopes);
        let mut levels = BTreeMap::<usize, usize>::new();
        let mut local = 0;
        for u in &r.uses {
            local += u.local.len();
            for (_, ix, _) in &u.walls {
                *levels.entry(*ix).or_default() += 1;
            }
        }
        let mass = fmt(v * r.key.value.rho);
        let volume = fmt(v);
        let mut report = if it {
            format!("Pareti · {name} · {n} pareti · asse {volume} m³ netti · {mass} kg.")
        } else {
            format!("Wandaufbauten · {name} · {n} Wände · Achse {volume} m³ netto · {mass} kg.")
        };
        if let Some(m) = r.model(&scopes) {
            let title = if it { "Modello" } else { "Modell" };
            report.push_str(&format!(
                " {title} {} m³ · {} kg.",
                fmt(m),
                fmt(m * r.key.value.rho)
            ));
        } else {
            report.push_str(if it {
                " Volumi 3D incompleti. Verificare le singole pareti."
            } else {
                " 3D-Mengen unvollständig. Einzelwände prüfen."
            });
        }
        for (ix, n) in levels {
            report.push_str(&format!(" {} × {n}.", self.book.level_name(ix)));
        }
        if local > 0 {
            report.push_str(&if it {
                format!(" {local} eccezioni locali escluse dal tipo.")
            } else {
                format!(" {local} lokale Ausnahmen vom Typ ausgenommen.")
            });
        }
        Some(report)
    }
}
