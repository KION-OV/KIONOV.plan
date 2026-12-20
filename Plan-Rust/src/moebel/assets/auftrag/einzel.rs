//! Aufträge an ein einzelnes Teil dürfen nie auf die gesamte Spalte fallen.
use super::*;

pub(super) fn mentions(line: &str) -> bool {
    if let Some((part, rest)) = line.split_once(' ') {
        if matches!(part, "regalboden" | "fachboden" | "ripiano")
            && rest
                .split_once(' ')
                .is_some_and(|(_, action)| row_action(action, part == "ripiano").is_some())
        {
            return true;
        }
    }
    let mut words = line.split_whitespace().peekable();
    while let Some(w) = words.next() {
        if matches!(w, "rücksprung" | "arretramento")
            || matches!(w, "schublade" | "cassetto")
                && words.peek().is_some_and(|n| sprache::num(n).is_some())
        {
            return true;
        }
    }
    false
}

fn row_action(action: &str, it: bool) -> Option<reihen::Action> {
    use reihen::Action::*;
    Some(match (it, action) {
        (false, "darüber einfügen" | "oben einfügen") | (true, "inserisci sopra") => Oben,
        (false, "darunter einfügen" | "unten einfügen") | (true, "inserisci sotto") => Unten,
        (false, "darüber kopieren" | "nach oben kopieren" | "nach oben duplizieren")
        | (true, "copia sopra" | "duplica sopra") => KopieOben,
        (false, "darunter kopieren" | "nach unten kopieren" | "nach unten duplizieren")
        | (true, "copia sotto" | "duplica sotto") => KopieUnten,
        (false, "entfernen" | "löschen") | (true, "elimina" | "rimuovi") => Entfernen,
        _ => return None,
    })
}

pub(super) fn follow(line: &str) -> Option<(bool, String)> {
    let line = line
        .strip_prefix("und ")
        .or_else(|| line.strip_prefix("e "))
        .unwrap_or(line);
    let (kind, rest) = line.split_once(' ')?;
    // Bei vorangestelltem Verb nur ein vollständig bestimmtes Einzelteil zulassen.
    if matches!(
        kind,
        "kopiere"
            | "dupliziere"
            | "entferne"
            | "lösche"
            | "copia"
            | "duplica"
            | "elimina"
            | "rimuovi"
    ) {
        let it = matches!(kind, "copia" | "duplica" | "elimina" | "rimuovi");
        let (part, op) = match kind {
            "entferne" | "lösche" => (rest, "entfernen"),
            "elimina" | "rimuovi" => (rest, "elimina"),
            _ if it => rest
                .strip_suffix(" sopra")
                .map(|s| (s, "copia sopra"))
                .or_else(|| rest.strip_suffix(" sotto").map(|s| (s, "copia sotto")))?,
            _ => rest
                .strip_suffix(" nach oben")
                .map(|s| (s, "darüber kopieren"))
                .or_else(|| {
                    rest.strip_suffix(" nach unten")
                        .map(|s| (s, "darunter kopieren"))
                })?,
        };
        if !matches!(
            part.split_whitespace().next()?,
            "die"
                | "den"
                | "il"
                | "schublade"
                | "cassetto"
                | "regalboden"
                | "fachboden"
                | "ripiano"
        ) {
            return None;
        }
        return follow(&format!("{part} {op}")).filter(|(lang, _)| *lang == it);
    }
    let (it, word) = match kind {
        "schublade" | "boden" | "regalboden" | "fachboden" => (false, kind),
        "cassetto" | "ripiano" => (true, kind),
        "die" | "den" | "il" => {
            let (ordinal, tail) = rest.split_once(' ')?;
            let (part, action) = tail.split_once(' ')?;
            let it = kind == "il";
            let suffix = match (kind, part) {
                ("die", "schublade") => "e",
                ("den", "regalboden" | "fachboden") => "en",
                ("il", "cassetto" | "ripiano") => "o",
                _ => return None,
            };
            let n = sprache::ordinal_index(ordinal, suffix, it)?;
            let instruction = format!("{part} {n} {action}");
            return mentions(&instruction).then_some((it, instruction));
        }
        _ => return None,
    };
    (mentions(line) && sprache::num(rest.split_whitespace().next()?).is_some())
        .then(|| (it, format!("{word} {rest}")))
}

pub(super) fn parse(text: &str, b: &Bay) -> Option<Change> {
    let line = follow(text).map(|(_, s)| s);
    let line = line.as_deref().unwrap_or(text);
    let (part, rest) = line.split_once(' ')?;
    let (nr, action) = rest.split_once(' ')?;
    let n = sprache::num(nr).filter(|n| (1..=12).contains(n))?;
    let (s, k) = b.counts();
    let drawer = matches!(part, "schublade" | "cassetto");
    if drawer || matches!(part, "regalboden" | "fachboden" | "ripiano") {
        if let Some(op) = row_action(action, matches!(part, "ripiano" | "cassetto")) {
            if usize::from(n) > if drawer { k } else { s } {
                return None;
            }
            return Some(Change {
                reihe: Some(reihen::Edit::new((drawer, n as u8), op)),
                ..Default::default()
            });
        }
    }
    if matches!(part, "regalboden" | "boden" | "fachboden" | "ripiano") && n as usize <= s {
        let mm = match action.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["rücksprung" | "arretramento", v, u]
            | ["rücksprung" | "arretramento", "auf" | "di", v, u] => sprache::length(v, u)?,
            _ => return None,
        };
        return Some(Change {
            ruecksprung_mm: Some([n, mm]),
            ..Default::default()
        });
    }
    if !matches!(part, "schublade" | "cassetto") || n as usize > k {
        return None;
    }
    let nr = Some(n as u8);
    if matches!(
        action,
        "wie spalte" | "come la colonna" | "zurücksetzen" | "ripristina"
    ) {
        return Some(Change {
            schublade_nr: nr,
            wie_spalte: Some(true),
            ..Default::default()
        });
    }
    let mut c = sprache::fields(action, b)?;
    if c != (Change {
        griffform: c.griffform,
        griff_prozent: c.griff_prozent,
        griff_x: c.griff_x,
        auszug_prozent: c.auszug_prozent,
        ..Default::default()
    }) || c.auszug_prozent.is_some_and(|v| !(10..=90).contains(&v))
        || c.griff_prozent.is_some_and(|v| !(5..=95).contains(&v))
    {
        return None;
    }
    c.schublade_nr = nr;
    Some(c)
}
impl Change {
    pub(super) fn individual(&self) -> bool {
        self.reihe.is_some()
            || self.schublade_nr.is_some()
            || self.wie_spalte.is_some()
            || self.ruecksprung_mm.is_some()
    }
    pub(super) fn edit_part(&self, b: &mut Bay, it: bool) -> R<Vec<String>> {
        let (s, k) = b.counts();
        if let Some([nr, mm]) = self.ruecksprung_mm {
            if nr == 0 || nr as usize > s {
                return Err(error(it));
            }
            b.set_setback(nr as u8, mm);
        } else {
            let n = self
                .schublade_nr
                .filter(|&n| n > 0 && n as usize <= k)
                .ok_or_else(|| error(it))?;
            let old = b.drawer(n);
            let row = if self.wie_spalte == Some(true) {
                Drawer::default()
            } else {
                Drawer {
                    pull: self.auszug_prozent.or(old.pull),
                    height: self.griff_prozent.or(old.height),
                    style: self.griffform.or(old.style),
                    x: self.griff_x.or(old.x),
                }
            };
            b.set_drawer(n, row);
        }
        Ok(Vec::new())
    }
}
impl Bay {
    pub(super) fn part_summary(&self, (drawer, n): (bool, u8), it: bool, d: f64) -> String {
        if !drawer {
            return format!(
                "{} {n} {} {} mm",
                tr(it, "Boden", "Ripiano"),
                tr(it, "Rücksprung", "arretramento"),
                self.setback(n)
            );
        }
        let row = self.drawer(n);
        let pull = row.travel(self);
        let style = row.style(self).unwrap_or(Grip::Auto).label(it);
        let x = row.x(self).unwrap_or(50);
        let mut line = format!(
            "{} {n} {} {pull} % {style} · {:.0} mm · {} {} % · {x} % {}",
            tr(it, "Schublade", "Cassetto"),
            tr(it, "Auszug", "Estrazione"),
            d * f64::from(pull) / 100.,
            tr(it, "Griffhöhe", "Altezza maniglia"),
            row.height(self),
            tr(it, "von links", "da sinistra")
        );
        if row == Drawer::default() {
            line += tr(it, " · wie Spalte", " · come la colonna");
        }
        line
    }
    pub(super) fn individual_report(&self, it: bool) -> String {
        let mut line = String::new();
        for (n, row) in &self.drawers {
            line += &format!(" · {} {n}", tr(it, "Schublade", "Cassetto"));
            if let Some(v) = row.pull {
                line += &format!(" {} {v} %", tr(it, "Auszug", "Estrazione"));
            }
            if let Some(s) = row.style {
                line += &format!(" {}", s.label(it));
            }
            if let Some(v) = row.height {
                line += &format!(" {} {v} %", tr(it, "Griffhöhe", "Altezza maniglia"));
            }
            if let Some(v) = row.x {
                if v == 0 {
                    line += tr(it, " mittig", " al centro");
                } else {
                    line += &format!(" {v} % {}", tr(it, "von links", "da sinistra"));
                }
            }
        }
        for (n, mm) in &self.setbacks {
            line += &format!(
                " · {} {n} {} {mm} mm",
                tr(it, "Boden", "Ripiano"),
                tr(it, "Rücksprung", "arretramento")
            );
        }
        line
    }
}
