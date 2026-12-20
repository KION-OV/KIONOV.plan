use super::*;

fn back_args(text: &str) -> Option<(bool, &str)> {
    for (it, prefix) in [
        (false, "teile die rückwand "),
        (false, "rückwand "),
        (true, "dividi lo schienale "),
        (true, "schienale "),
    ] {
        if let Some(args) = text.strip_prefix(prefix) {
            let args = if prefix == "rückwand " {
                args.strip_suffix(" teilen").unwrap_or(args)
            } else {
                args
            };
            return Some((it, args));
        }
    }
    None
}
pub(super) fn back_language(text: &str) -> Option<bool> {
    back_args(text).map(|p| p.0)
}
pub(super) fn back(text: &str) -> Option<Change> {
    use rueckwand::Request::*;
    let (it, args) = back_args(text)?;
    let request = match (it, args) {
        (false, "für garnica") | (true, "per garnica") => Garnica,
        (false, "für wisa") | (true, "per wisa") => Wisa,
        (false, "je spalte" | "pro spalte") | (true, "per colonna") => JeSpalte,
        (false, "einteilig") | (true, "intero") => Einteilig,
        _ => {
            let ids = args
                .strip_prefix(tr(it, "nach spalte ", "dopo la colonna "))?
                .split(tr(it, " und ", " e "))
                .map(|s| {
                    if !s.bytes().all(|c| c.is_ascii_digit()) {
                        return None;
                    }
                    s.parse::<u8>().ok()
                })
                .collect::<Option<Vec<_>>>()?;
            Nach(ids)
        }
    };
    Some(Change {
        rueckwand: Some(request),
        ..Default::default()
    })
}

pub(super) fn copy_language(text: &str) -> Option<bool> {
    if text.starts_with("werkstattkopie") {
        Some(false)
    } else if text.starts_with("copia in falegnameria")
        || text.starts_with("prepara copia in falegnameria")
        || text.starts_with("prepara 1 copia in falegnameria")
        || text.starts_with("apri copia in falegnameria")
    {
        Some(true)
    } else {
        None
    }
}
pub(super) fn copy(text: &str) -> Option<Change> {
    let it = copy_language(text)?;
    let mut c = Change {
        werkstattkopie: Some(true),
        ..Default::default()
    };
    if matches!(text, "werkstattkopie öffnen" | "apri copia in falegnameria") {
        return Some(c);
    }
    let prepared = if it {
        text.strip_prefix("prepara 1 ")
            .or_else(|| text.strip_prefix("prepara "))
            .filter(|s| s.starts_with("copia in falegnameria"))
    } else {
        text.strip_suffix(" vorbereiten")
    };
    if let Some(base) = prepared {
        c.nur_vorbereiten = Some(true);
        if base == tr(it, "werkstattkopie", "copia in falegnameria") {
            return Some(c);
        }
    }
    let text = prepared.unwrap_or(text);
    let tail = text.strip_prefix(tr(it, "werkstattkopie mit ", "copia in falegnameria con "))?;
    for token in tail.split(tr(it, " und ", " e ")) {
        if let Some(p) = token
            .strip_prefix(tr(it, "offene träger ", "supporti mancanti "))
            .or_else(|| {
                if !it {
                    token.strip_prefix("offenen trägern ")
                } else {
                    None
                }
            })
        {
            if prepared.is_none()
                || !matches!(p, "garnica" | "wisa")
                || c.offene_traeger.replace(p.into()).is_some()
            {
                return None;
            }
        } else if let Some(p) = token.strip_prefix(tr(it, "korpus ", "scocca ")) {
            if !matches!(p, "garnica" | "wisa") || c.korpus_traeger.replace(p.into()).is_some() {
                return None;
            }
        } else if token != tr(it, "sichtkanten 1 mm", "bordi a vista 1 mm")
            || c.sichtkante_mm.replace(1).is_some()
        {
            return None;
        }
    }
    Some(c)
}

// Nur ein ausdrücklich auf das ganze Möbel bezogener Auftrag.
pub(super) fn language(text: &str) -> Option<bool> {
    let s = text.trim_end_matches('?');
    if s == "plattenstärken" || s.starts_with("plattenstärken ") {
        Some(false)
    } else if s == "spessori pannelli" || s.starts_with("spessori pannelli ") {
        Some(true)
    } else {
        None
    }
}
pub(super) fn parse(text: &str) -> Option<Change> {
    let it = language(text)?;
    let args = text.strip_prefix(if it {
        "spessori pannelli "
    } else {
        "plattenstärken "
    })?;
    let mut b = Boards::default();
    if args != tr(it, "automatisch", "automatici") {
        for s in args.split(tr(it, " und ", " e ")) {
            let words = s.split_whitespace().collect::<Vec<_>>();
            let [name, n, u] = words.as_slice() else {
                return None;
            };
            if !n.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let mm = sprache::length(n, u)?;
            let slot = match (it, *name) {
                (false, "korpus") | (true, "scocca") => &mut b.case_mm,
                (false, "front" | "fronten") | (true, "frontali" | "frontale") => &mut b.front_mm,
                (false, "rückwand") | (true, "schienale") => &mut b.back_mm,
                (false, "regalböden" | "fachböden") | (true, "ripiani") => &mut b.shelf_mm,
                _ => return None,
            };
            if slot.replace(mm).is_some() {
                return None;
            }
        }
    }
    Some(Change {
        platten_mm: Some(b),
        ..Default::default()
    })
}
impl Target {
    pub(super) fn update_back(&self, p: &mut Plan, request: rueckwand::Request) -> R<String> {
        let mut next = self.piece.clone();
        let size = next.size.map(|v| 1000. * v);
        let a = next.asset.as_mut().unwrap();
        a.set_back(request, size).map_err(|e| {
            p.furnishing.cabinet.focus = Some(self.clone());
            if self.it {
                "Verifica divisori, spessore e formato dello schienale.".to_string()
            } else {
                e
            }
        })?;
        next.asset.as_ref().unwrap().validate(&next)?;
        let label = next.asset.as_ref().unwrap().back_label(size, self.it);
        self.store(p, next, self.column)?;
        Ok(format!(
            "{} · {label} · {}",
            self.name(),
            tr(
                self.it,
                "Träger separat wählen",
                "Supporto da scegliere separatamente"
            )
        ))
    }
    pub(super) fn board_status(&self) -> R<String> {
        let it = self.it;
        let b = self.piece.asset.as_ref().unwrap().boards;
        let mut line = format!(
            "{} · {} · {}",
            self.room,
            self.piece.name(),
            self.piece.board_report(it)?
        );
        for (label, n) in [
            (tr(it, "Korpus", "Scocca"), b.case_mm),
            (tr(it, "Front", "Frontali"), b.front_mm),
            (tr(it, "Rückwand", "Schienale"), b.back_mm),
            (tr(it, "Regalböden", "Ripiani"), b.shelf_mm),
        ] {
            line += &format!(
                " · {label} {}",
                n.map_or_else(|| "Auto".to_string(), |v| format!("{v} mm"))
            );
        }
        let a = self.piece.asset.as_ref().unwrap();
        if !a.back.whole() {
            line += &format!(
                " · {}",
                a.back_label(self.piece.size.map(|v| v * 1000.), it)
            );
        }
        Ok(line)
    }
    pub(super) fn update_boards(&self, p: &mut Plan, b: Boards) -> R<String> {
        let mut next = self.piece.clone();
        let a = next.asset.as_mut().unwrap();
        let old = a.boards;
        a.boards = if b.empty() {
            b
        } else {
            Boards {
                case_mm: b.case_mm.or(old.case_mm),
                front_mm: b.front_mm.or(old.front_mm),
                back_mm: b.back_mm.or(old.back_mm),
                shelf_mm: b.shelf_mm.or(old.shelf_mm),
            }
        };
        if let Err(e) = next.asset.as_ref().unwrap().validate(&next) {
            p.furnishing.cabinet.focus = Some(self.clone());
            return Err(if self.it {
                "Verifica spessori, ripiani e larghezze fisse.".into()
            } else {
                e
            });
        }
        let status = Self {
            piece: next.clone(),
            ..self.clone()
        }
        .board_status()?;
        self.store(p, next, self.column)?;
        Ok(status)
    }
}
