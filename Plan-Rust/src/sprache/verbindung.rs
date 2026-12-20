//! Die Wortzeiten und die CAD-Ausführung benutzen dieselbe Reihenfolge.
//! Ein ausdrücklich genanntes Auswahlobjekt darf nie zum Maustreffer werden.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Reference {
    PointOrSelection,
    Selected,
    Pointed,
}

impl Reference {
    pub(crate) fn for_wall(words: &str) -> Self {
        if words.contains("ausgewählte wand") || words.contains("ausgewählten wand")
            || words.contains("markierte wand") || words.contains("markierten wand")
            || words.contains("parete selezionata") {
            Self::Selected
        } else {
            Self::PointOrSelection
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Join {
    pub first: Option<Reference>,
    pub last: Reference,
    pub center_door: bool,
}

pub(crate) fn center_door(words: &str) -> bool {
    matches!(
        words,
        "setze die tür wieder mittig"
            | "setze die tür mittig"
            | "tür wieder mittig setzen"
            | "zentriere die tür"
            | "richte die tür wieder mittig aus"
            | "centra la porta"
            | "rimetti la porta al centro"
            | "ricentra la porta"
    )
}

impl Join {
    pub fn parse(line: &str) -> Option<Self> {
        use Reference::*;
        if line.contains('?') {
            return None;
        }
        let text = line
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty() && *s != "bitte")
            .collect::<Vec<_>>()
            .join(" ");
        let text = text.strip_prefix("per favore ").unwrap_or(&text);
        let text = text.strip_suffix(" per favore").unwrap_or(text);
        let follow = text
            .split_once(" und ")
            .or_else(|| text.split_once(" e "))
            .filter(|(_, end)| center_door(end));
        let text = follow.map_or(text, |(join, _)| join);
        let (left, right) = if let Some(rest) = text
            .strip_prefix("verbinde ")
            .or_else(|| text.strip_prefix("verbinden "))
        {
            rest.split_once(" mit ")?
        } else if let Some(rest) = text.strip_suffix(" verbinden") {
            if let Some(last) = rest.strip_prefix("mit ") {
                ("", last)
            } else {
                rest.split_once(" mit ")?
            }
        } else if let Some(rest) = text
            .strip_prefix("collegala con ")
            .or_else(|| text.strip_prefix("unisci a "))
        {
            ("", rest)
        } else {
            let rest = text
                .strip_prefix("collega ")
                .or_else(|| text.strip_prefix("unisci "))?;
            rest.split_once(" con ")
                .or_else(|| rest.split_once(" a "))
                .or_else(|| {
                    rest.strip_suffix(" alla parete selezionata")
                        .map(|s| (s, "la parete selezionata"))
                })?
        };
        let source = |s| match s {
            "diese wand" | "dieser wand" | "der wand" | "questa parete" | "questo muro" => {
                Some(PointOrSelection)
            }
            "die ausgewählte wand"
            | "der ausgewählten wand"
            | "die markierte wand"
            | "der markierten wand"
            | "la parete selezionata"
            | "il muro selezionato" => Some(Selected),
            "der hier" | "dieser hier" | "questa qui" | "questo qui" => Some(Pointed),
            _ => None,
        };
        let mut last = source(right)?;
        let first = if left.is_empty() {
            if last == Selected {
                return None;
            }
            None
        } else {
            if matches!(
                left,
                "dieser wand" | "der wand" | "der ausgewählten wand" | "der markierten wand"
            ) {
                return None;
            }
            let mut first = source(left)?;
            match (first, last) {
                (Pointed, _) | (Selected, Selected) => return None,
                (Selected, _) => last = Pointed,
                (_, Selected) => first = Pointed,
                _ => {}
            }
            Some(first)
        };
        Some(Self {
            first,
            last,
            center_door: follow.is_some(),
        })
    }

    pub fn count(self) -> usize {
        1 + usize::from(self.first.is_some()) + usize::from(self.center_door)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spoken_join_never_guesses_or_drops_a_qualification() {
        for line in [
            "Verbinde die ausgewählte Wand mit dieser Wand nicht.",
            "Bitte verbinde diese Wand mit der hier und lösche die Tür.",
            "Non collegare la parete selezionata con questa parete.",
            "Diese Wand mit dieser Wand verhindern.",
            "Die ausgewählte Wand mit der ausgewählten Wand verbinden.",
            "Verbinde Wand 7 mit der hier.",
            "Erneuere die ausgewählte Wand mit dieser Wand und setze die Tür wieder mittig.",
            "Erinnere die ausgewählte Wand mit dieser Wand.",
            "Verbinde diese Wand mit der hier?",
        ] {
            assert_eq!(Join::parse(line), None, "{line}");
        }
    }
}
