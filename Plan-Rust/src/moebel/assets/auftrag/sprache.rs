use super::*;

pub(super) fn num(s: &str) -> Option<u16> {
    Some(match s {
        "null" | "zero" => 0,
        "eins" | "ein" | "eine" | "einen" | "uno" | "un" | "una" => 1,
        "zwei" | "due" => 2,
        "drei" | "tre" => 3,
        "vier" | "quattro" => 4,
        "fünf" | "cinque" => 5,
        "sechs" | "sei" => 6,
        "sieben" | "sette" => 7,
        "acht" | "otto" => 8,
        "neun" | "nove" => 9,
        "zehn" | "dieci" => 10,
        "elf" | "undici" => 11,
        "zwölf" | "dodici" => 12,
        _ => s.parse().ok()?,
    })
}
pub(super) fn normal(text: &str) -> String {
    text.to_lowercase()
        .replace([':', ',', ';'], " ")
        .replace('’', "'")
        .replace('%', " % ")
        .replace('°', " grad ")
        .split_whitespace()
        .map(|s| num(s).map_or_else(|| s.to_owned(), |n| n.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}
fn room_key(s: &str) -> String {
    normal(s)
        .replace("camera da letto", "schlafen")
        .replace("camera", "schlafen")
        .replace("schlafzimmer", "schlafen")
        .replace("wohnzimmer", "wohnen")
        .replace("soggiorno", "wohnen")
        .replace("corridoio", "flur")
        .replace("bagno", "bad")
        .replace("cucina", "küche")
}
fn spaces(p: &Plan, ix: usize) -> Vec<planung::Space> {
    let (mut d, mut b) = (p.doc.clone(), p.book.clone());
    if let Some(h) = b.house.as_mut() {
        h.switch(&mut d, ix)
    }
    planung::spaces(&d, &b)
}
pub(super) fn room(p: &Plan, piece: &Piece) -> Option<String> {
    spaces(p, piece.ix(&p.book)?)
        .into_iter()
        .find(|r| r.contains(piece.centre) && (r.info.offset - piece.offset).abs() < 0.001)
        .map(|r| r.title())
}
fn set<T>(v: &mut Option<T>, value: T) -> Option<()> {
    if v.is_some() {
        return None;
    }
    *v = Some(value);
    Some(())
}
fn motion(words: &[&str], c: &mut Change) -> Option<usize> {
    let (angle, label) = match words {
        ["öffnungswinkel" | "türwinkel" | "winkel", ..] => (true, 1),
        ["angolo", "di", "apertura", ..] => (true, 3),
        ["angolo", ..] => (true, 1),
        ["auszugsweg" | "auszugslänge" | "estrazione", ..] => (false, 1),
        _ => return None,
    };
    let i = label
        + usize::from(matches!(
            words.get(label),
            Some(&"auf" | &"a" | &"al" | &"von" | &"di")
        ));
    let v = num(words.get(i)?)?;
    let unit = words.get(i + 1)?;
    if angle && matches!(*unit, "grad" | "gradi") {
        set(&mut c.winkel_grad, v)?;
    } else if !angle && matches!(*unit, "%" | "prozent" | "percento") {
        set(&mut c.auszug_prozent, v)?;
    } else {
        return None;
    }
    Some(i + 2)
}
pub(super) fn motion_matches(text: &str, c: &Change) -> bool {
    let clean = normal(text);
    let words = clean.split_whitespace().collect::<Vec<_>>();
    let mut found = Change::default();
    for (i, w) in words.iter().enumerate() {
        if matches!(
            *w,
            "öffnungswinkel"
                | "türwinkel"
                | "winkel"
                | "angolo"
                | "auszugsweg"
                | "auszugslänge"
                | "estrazione"
        ) && motion(&words[i..], &mut found).is_none()
        {
            return false;
        }
    }
    found.winkel_grad == c.winkel_grad && found.auszug_prozent == c.auszug_prozent
}
pub(super) fn local(text: &str, b: &Bay) -> Option<Change> {
    if einzel::mentions(text) || einzel::follow(text).is_some() {
        return einzel::parse(text, b);
    }
    if let Some((op, rest)) = BayLayout::split(text) {
        let empty = Bay::new(Front::Open, 0);
        let base = if matches!(op, BayLayout::LeerLinks | BayLayout::LeerRechts) {
            &empty
        } else {
            b
        };
        let mut c = if rest.is_empty() {
            Change::default()
        } else {
            fields(rest, base)?
        };
        c.anordnung = Some(op);
        return Some(c);
    }
    fields(text, b)
}
fn grip_style(s: &str) -> Option<Grip> {
    Some(match s {
        "knopf" | "pomolo" => Grip::Knopf,
        "waagrecht" | "waagerecht" | "horizontal" | "orizzontale" => Grip::Waagrecht,
        "senkrecht" | "vertikal" | "verticale" => Grip::Senkrecht,
        "automatisch" | "automatica" => Grip::Auto,
        _ => return None,
    })
}
pub(super) fn mentions_grip_layout(text: &str) -> bool {
    text.contains("griffposition")
        || text.contains("posizione maniglia")
        || (text.contains("griff") || text.contains("maniglia"))
            && text.split_whitespace().any(|w| grip_style(w).is_some())
}
pub(super) fn mentions_width(text: &str) -> bool {
    text.split_whitespace()
        .any(|w| w.contains("breit") || w.starts_with("larg") || w == "luce")
}
pub(super) fn length(value: &str, unit: &str) -> Option<u16> {
    num(value)?.checked_mul(match unit {
        "cm" | "zentimeter" | "centimetri" => 10,
        "mm" | "millimeter" | "millimetri" => 1,
        _ => return None,
    })
}
pub(super) fn fields(text: &str, b: &Bay) -> Option<Change> {
    let mut c = Change::default();
    let (s, d) = b.counts();
    let words = text.split_whitespace().collect::<Vec<_>>();
    let mut at = 0;
    while at < words.len() {
        let w = &words[at..];
        let count = match w {
            ["breite", "wieder", "automatisch", ..] => {
                set(&mut c.breite_auto, true)?;
                3
            }
            ["breite", "automatisch" | "freigeben", ..] | ["larghezza", "automatica", ..] => {
                set(&mut c.breite_auto, true)?;
                2
            }
            ["lichte", "breite", ..]
            | ["larghezza", "netta", ..]
            | ["breite" | "fachbreite" | "spaltenbreite" | "larghezza" | "larga" | "luce", ..] => {
                let i = if matches!(w, ["lichte", "breite", ..] | ["larghezza", "netta", ..]) {
                    2
                } else {
                    1
                };
                let i = i + usize::from(matches!(w.get(i), Some(&"auf" | &"a" | &"di")));
                set(&mut c.lichte_mm, length(w.get(i)?, w.get(i + 1)?)?)?;
                i + 2
            }
            [value, unit, "breit", ..] if length(value, unit).is_some() => {
                set(&mut c.lichte_mm, length(value, unit)?)?;
                3
            }
            ["öffnungswinkel" | "türwinkel" | "winkel" | "angolo" | "auszugsweg"
            | "auszugslänge" | "estrazione", ..] => motion(w, &mut c)?,
            ["mit" | "und" | "bitte" | "dann" | "con" | "e" | "poi" | "mach" | "mache" | "metti"
            | "setz" | "setze" | "imposta", ..] => 1,
            [n, kind @ ("regalböden" | "regalboden" | "fachböden" | "fachboden" | "böden"
            | "ripiani" | "ripiano" | "schubladen" | "schublade" | "auszüge" | "auszug"
            | "cassetti" | "cassetto"), tail @ ..] => {
                let drawers = matches!(
                    *kind,
                    "schubladen" | "schublade" | "auszüge" | "auszug" | "cassetti" | "cassetto"
                );
                let old = if drawers { d } else { s };
                let n = usize::from(num(n)?);
                let (value, skip) = match tail {
                    ["mehr", ..] => (old.checked_add(n)?, 1),
                    ["weniger", ..] => (old.checked_sub(n)?, 1),
                    ["in", "più", ..] => (old.checked_add(n)?, 2),
                    ["in", "meno", ..] => (old.checked_sub(n)?, 2),
                    _ => (n, 0),
                };
                set(
                    if drawers {
                        &mut c.schubladen
                    } else {
                        &mut c.boeden
                    },
                    u8::try_from(value).ok()?,
                )?;
                2 + skip
            }
            ["unten" | "oben", ..] => {
                set(&mut c.block_oben, w[0] == "oben")?;
                1
            }
            ["in", "basso" | "alto", ..] => {
                set(&mut c.block_oben, w[1] == "alto")?;
                2
            }
            ["anschlag" | "türanschlag" | "tür" | "cerniera" | "anta", tail @ ..] => {
                let i = usize::from(tail.first() == Some(&"a"));
                set(
                    &mut c.front,
                    match *tail.get(i)? {
                        "links" | "sinistra" => "links",
                        "rechts" | "destra" => "rechts",
                        _ => return None,
                    }
                    .into(),
                )?;
                2 + i
            }
            ["offen" | "aperto", ..] => {
                set(&mut c.front, "offen".into())?;
                1
            }
            ["kleiderstange" | "appendiabiti", ..] => {
                set(&mut c.front, "stange".into())?;
                1
            }
            ["griffposition", "automatisch", ..] => {
                set(&mut c.griff_x, 0)?;
                2
            }
            ["posizione", "maniglia", "automatica", ..] => {
                set(&mut c.griff_x, 0)?;
                3
            }
            ["griffposition", n, "%" | "prozent", "von", "links", ..] => {
                set(&mut c.griff_x, num(n).filter(|n| (5..=95).contains(n))?)?;
                5
            }
            ["posizione", "maniglia", n, "%" | "percento", "da", "sinistra", ..] => {
                set(&mut c.griff_x, num(n).filter(|n| (5..=95).contains(n))?)?;
                6
            }
            ["griff" | "maniglia", style, ..] if grip_style(style).is_some() => {
                set(&mut c.griffform, grip_style(style)?)?;
                2
            }
            [label @ ("griff" | "griffhöhe" | "maniglia" | "blockhöhe" | "blocco"), tail @ ..] => {
                let i = usize::from(matches!(tail.first(), Some(&"auf" | &"a" | &"al")));
                let v = num(tail.get(i)?)?;
                if !matches!(tail.get(i + 1), Some(&"%" | &"prozent" | &"percento")) {
                    return None;
                }
                set(
                    if matches!(*label, "blockhöhe" | "blocco") {
                        &mut c.block_prozent
                    } else {
                        &mut c.griff_prozent
                    },
                    v,
                )?;
                3 + i
            }
            [label @ ("boden" | "regalboden" | "fachboden" | "ripiano" | "fuge" | "fuga"), index, "auf" | "a", value, unit, ..] =>
            {
                let mm = length(value, unit)?;
                let (top, skip) = match &w[5..] {
                    ["von", "oben", ..] => (true, 2),
                    ["dall'alto", ..] => (true, 1),
                    ["von", "unten", ..] | ["dal", "basso", ..] => (false, 2),
                    _ => (false, 0),
                };
                let slot = match (matches!(*label, "fuge" | "fuga"), top) {
                    (true, true) => &mut c.fuge_von_oben_mm,
                    (true, false) => &mut c.fuge_mm,
                    (false, true) => &mut c.boden_von_oben_mm,
                    (false, false) => &mut c.boden_mm,
                };
                set(slot, [num(index)?, mm])?;
                5 + skip
            }
            _ => return None,
        };
        at += count;
    }
    if c.lichte_mm
        .is_some_and(|mm| !(50..=12000).contains(&mm) || c.breite_auto.is_some())
    {
        return None;
    }
    (c != Change::default()).then_some(c)
}
// Eine eindeutige Höhenangabe kann die letzte Spaltenadresse fortführen.
// Unvollständige Sätze nie als Teilauftrag übernehmen.
fn ordinal(line: &str) -> Option<(bool, String)> {
    let tokens = line.split_whitespace().collect::<Vec<_>>();
    let [article, number, part, verb, value, unit] = tokens.as_slice() else {
        return None;
    };
    let (it, label) = match (*article, *part, *verb) {
        ("den", "regalboden" | "fachboden", "auf") => (false, "regalboden"),
        ("die", "fuge", "auf") => (false, "fuge"),
        ("il", "ripiano", "a") => (true, "ripiano"),
        ("la", "fuga", "a") => (true, "fuga"),
        _ => return None,
    };
    let suffix = match *article {
        "den" => "en",
        "die" => "e",
        "il" => "o",
        _ => "a",
    };
    let n = ordinal_index(number, suffix, it)?;
    let instruction = format!("{label} {n} {verb} {value} {unit}");
    local(&instruction, &Bay::new(Front::Open, 0))?;
    Some((it, instruction))
}
pub(super) fn ordinal_index(number: &str, suffix: &str, it: bool) -> Option<usize> {
    let stems = if it {
        [
            "prim",
            "second",
            "terz",
            "quart",
            "quint",
            "sest",
            "settim",
            "ottav",
            "non",
            "decim",
            "undicesim",
            "dodicesim",
        ]
    } else {
        [
            "erst", "zweit", "dritt", "viert", "fünft", "sechst", "siebt", "acht", "neunt",
            "zehnt", "elft", "zwölft",
        ]
    };
    let stem = number.strip_suffix(suffix)?;
    stems.iter().position(|&s| s == stem).map(|i| i + 1)
}
pub(super) fn matches_kind(piece: &Piece, kind: &str) -> bool {
    let Some(asset) = &piece.asset else {
        return false;
    };
    match kind {
        "kleiderschrank" | "schrank" | "armadio" => piece.family == Family::Wardrobe,
        "regal" | "bücherregal" | "libreria" => asset.key.starts_with('R'),
        "kommode" | "cassettiera" => asset.key.starts_with('N'),
        "sideboard" => asset.key == "N09",
        "sofa" | "divano" => piece.family == Family::Sofa,
        "bett" | "letto" => matches!(piece.family, Family::Bed | Family::Single),
        "sessel" | "poltrona" => {
            piece.family == Family::Chair && asset.spec().is_some_and(|s| s.form == Lounge)
        }
        "stuhl" | "sedia" => asset
            .spec()
            .is_some_and(|s| matches!(s.form, SlatChair | Shell)),
        "hocker" | "sgabello" => asset.spec().is_some_and(|s| s.form == Stool),
        "tisch" | "tavolo" => matches!(piece.family, Family::Coffee | Family::Dining),
        "couchtisch" | "tavolino" => piece.family == Family::Coffee,
        "schreibtisch" | "scrivania" => piece.family == Family::Desk,
        "bank" | "panca" => piece.family == Family::Bench,
        "möbel" | "mobile" => true,
        _ => false,
    }
}
fn address(p: &Plan, line: &str) -> Option<R<Target>> {
    if let Some(it) =
        plattenauftrag::copy_language(line).or_else(|| plattenauftrag::back_language(line))
    {
        return Some(
            p.furnishing
                .cabinet
                .focus
                .clone()
                .ok_or_else(|| conflict(it))
                .map(|last| Target {
                    it,
                    instruction: line.into(),
                    ..last
                }),
        );
    }
    if let Some(it) = plattenauftrag::language(line) {
        return Some(
            p.furnishing
                .cabinet
                .focus
                .clone()
                .ok_or_else(|| conflict(it))
                .map(|last| Target {
                    it,
                    instruction: line.into(),
                    ..last
                }),
        );
    }
    if let Some((it, instruction)) = einzel::follow(line) {
        return Some(
            p.furnishing
                .cabinet
                .focus
                .clone()
                .ok_or_else(|| conflict(it))
                .map(|last| Target {
                    it,
                    instruction,
                    ..last
                }),
        );
    }
    for (prefix, it) in [
        ("auswahl ", false),
        ("und noch ", false),
        ("selezione ", true),
        ("e ancora ", true),
    ] {
        if let Some(action) = line
            .strip_prefix(prefix)
            .filter(|s| stellplatz::parse(s).is_some())
        {
            return Some(
                p.furnishing
                    .cabinet
                    .focus
                    .clone()
                    .ok_or_else(|| conflict(it))
                    .map(|last| Target {
                        instruction: action.into(),
                        it,
                        ..last
                    }),
            );
        }
    }
    if let Some((it, instruction)) = BayLayout::follow(line) {
        return Some(
            p.furnishing
                .cabinet
                .focus
                .clone()
                .ok_or_else(|| conflict(it))
                .and_then(|last| {
                    if BayLayout::split(&instruction).is_none() && !mentions_width(&instruction) {
                        return Err(error(it));
                    }
                    Ok(Target {
                        it,
                        instruction,
                        ..last
                    })
                }),
        );
    }
    if let Some((it, instruction)) = ordinal(line) {
        return Some(
            p.furnishing
                .cabinet
                .focus
                .clone()
                .ok_or_else(|| conflict(it))
                .map(|last| Target {
                    it,
                    instruction,
                    ..last
                }),
        );
    }
    for (prefix, it) in [
        ("und in dieser spalte ", false),
        ("in dieser spalte ", false),
        ("e in questa colonna ", true),
        ("in questa colonna ", true),
    ] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some(
                p.furnishing
                    .cabinet
                    .focus
                    .clone()
                    .ok_or_else(|| conflict(it))
                    .map(|mut last| {
                        last.it = it;
                        last.instruction = rest.into();
                        last
                    }),
            );
        }
    }
    let (kind, rest) = line.split_once(' ')?;
    let it = match kind {
        "schrank" | "kleiderschrank" | "regal" | "bücherregal" | "kommode" | "sideboard"
        | "möbel" | "sofa" | "sessel" | "stuhl" | "hocker" | "tisch" | "couchtisch"
        | "schreibtisch" | "bett" | "bank" => false,
        "armadio" | "libreria" | "cassettiera" | "mobile" | "divano" | "poltrona" | "sedia"
        | "sgabello" | "tavolo" | "tavolino" | "scrivania" | "letto" | "panca" => true,
        _ => return None,
    };
    let movement = stellplatz::split(rest);
    let (place, action) = if let Some(pair) = movement {
        pair
    } else if let Some(action) = rest.strip_prefix(if it { "colonna " } else { "spalte " }) {
        ("", action)
    } else {
        rest.split_once(if it { " colonna " } else { " spalte " })?
    };
    let ground = p.book.house.as_ref().map_or(0, |h| h.datum.ground);
    let mut ix = p.book.index();
    let mut location = place.to_owned();
    for (name, floor) in [
        ("im erdgeschoss", ground),
        ("im eg", ground),
        ("al piano terra", ground),
        ("im obergeschoss", ground + 1),
        ("im og", ground + 1),
        ("al primo piano", ground + 1),
    ] {
        if format!(" {location} ").contains(&format!(" {name} ")) {
            ix = floor;
            location = location.replace(name, "");
            break;
        }
    }
    if ix >= p.book.house.as_ref().map_or(1, |h| h.levels.len()) {
        return Some(Err(error(it)));
    }
    let location = location
        .trim()
        .trim_start_matches("im ")
        .trim_start_matches("in ")
        .trim_start_matches("raum ")
        .trim_start_matches("locale ");
    let key = room_key(location);
    let (index, command) = if movement.is_some() {
        ("1", action)
    } else {
        action.split_once(' ').unwrap_or((action, ""))
    };
    let Some(n) = num(index).filter(|n| (1..=10).contains(n)) else {
        return Some(Err(error(it)));
    };
    let level = p.book.identity.part("storey", ix);
    let spaces = spaces(p, ix);
    let mut choices = p.book.volumes.furniture.iter().filter_map(|piece| {
        if piece.level != level || (movement.is_none() && !piece.has_bays()) {
            return None;
        }
        if !matches_kind(piece, kind) {
            return None;
        }
        let r = spaces
            .iter()
            .find(|r| r.contains(piece.centre) && (r.info.offset - piece.offset).abs() < 0.001)?;
        if !key.is_empty()
            && key != room_key(&r.info.name)
            && key != room_key(&r.title())
            && key != room_key(&r.info.number)
        {
            return None;
        }
        Some(Target {
            piece: piece.clone(),
            room: r.title(),
            column: n as usize - 1,
            it,
            instruction: command.into(),
        })
    });
    let Some(found) = choices.next() else {
        return Some(Err(tr(
            it,
            "Kein passendes Möbel in diesem Raum.",
            "Nessun mobile corrispondente nel locale.",
        )
        .into()));
    };
    if choices.next().is_some() {
        return Some(Err(tr(
            it,
            "Mehrere Möbel passen. Bitte den Raum nennen.",
            "Più mobili disponibili. Indica il locale.",
        )
        .into()));
    }
    if movement.is_none() && found.column >= found.piece.asset.as_ref().unwrap().bays.len() {
        return Some(Err(error(it)));
    }
    Some(Ok(found))
}
// Nur an der Stelle der Spaltenadresse und nur bei einer vollständig
// lokal verständlichen Anweisung. Mitschrift, Zahlen und Verben bleiben erhalten.
fn cabinet_words(line: &str) -> Option<String> {
    for word in ["schalte", "kalte"] {
        let Some((prefix, rest)) = line.split_once(&format!(" {word} ")) else {
            continue;
        };
        if matches!(prefix, "in dieser" | "und in dieser")
            || (matches!(
                prefix.split_whitespace().next(),
                Some(
                    "schrank"
                        | "kleiderschrank"
                        | "regal"
                        | "bücherregal"
                        | "sideboard"
                        | "kommode"
                )
            ) && rest.split_whitespace().next().and_then(num).is_some())
        {
            return Some(format!("{prefix} spalte {rest}"));
        }
    }
    None
}
// Anders als die freie Spracheingabe darf eine kurze Lesung niemals
// eine auslegungsbedürftige Aktion an den externen Agenten delegieren.
pub(crate) fn fast_command([plain, proposed, checked]: [String; 3], it: bool) -> bool {
    let clean = |line: &str| {
        let line = normal(line.trim().trim_end_matches(['.', '!']));
        match line
            .strip_suffix(" prozent")
            .or_else(|| line.strip_suffix(" percento"))
        {
            Some(start) => format!("{start} %"),
            None => line,
        }
    };
    if [&plain, &proposed, &checked].iter().any(|s| {
        s.contains(['?', '-', '+', '/'])
            || s.contains("..")
            || s.trim().trim_end_matches(['.', '!']).contains(['.', '!'])
            || s.as_bytes()
                .windows(3)
                .any(|w| w[0].is_ascii_digit() && w[1] == b',' && w[2].is_ascii_digit())
    }) {
        return false;
    }
    let candidate = clean(&proposed);
    if candidate != clean(&checked) {
        return false;
    }
    // Keine allgemeine Ähnlichkeitssuche. Die neutrale Lesung darf nur
    // bei den aufgeführten Fachwörtern von zwei Fachlesungen abweichen.
    let raw = clean(&plain).replace("schalteanschlag", "schalte anschlag");
    // Nur dieser einzelne, vollständig bezifferte Auszugsbefehl. Die beiden
    // Fachlesungen müssen sich in Wortlaut, Zeigeziel und Wert decken.
    let drawer_pull = !it
        && matches!(candidate.split_whitespace().collect::<Vec<_>>().as_slice(),
        ["diese"|"dieser","schublade","auszugsweg",n,"%"] if num(n).is_some_and(|v|(10..=90).contains(&v)));
    // Zwei unabhängige Fachlesungen müssen den vollständigen Folgesatz
    // bestätigen. Keine allgemeine Korrektur von „piani“ oder „vani“.
    let shelf_follow = it
        && raw
            .strip_prefix("in questa colonna ")
            .and_then(|s| s.strip_suffix(" biani"))
            .and_then(|n| n.parse::<u16>().ok())
            .is_some_and(|n| (2..=12).contains(&n));
    let mut neutral = raw.split_whitespace();
    for token in candidate.split_whitespace() {
        let Some(word) = neutral.next() else {
            return false;
        };
        if word != token
            && !(drawer_pull && word == "auszugsmeg" && token == "auszugsweg")
            && !(shelf_follow && word == "biani" && token == "ripiani")
            && !matches!(
                (word, token),
                ("schank", "schrank")
                    | ("egalböden", "regalböden")
                    | ("schuladen", "schubladen")
                    | ("terba", "terra")
            )
        {
            return false;
        }
    }
    if neutral.next().is_some() {
        return false;
    }
    let line = candidate
        .strip_prefix(if it { "per favore " } else { "bitte " })
        .unwrap_or(&candidate);
    if let Some((language, kind, action)) = zeigen::prefix(line) {
        if language == it
            && matches!(
                kind,
                "schublade" | "cassetto" | "regalboden" | "fachboden" | "ripiano"
            )
        {
            let dummy = if matches!(kind, "schublade" | "cassetto") {
                Front::Drawers
            } else {
                Front::Open
            };
            if einzel::parse(&format!("{kind} 1 {action}"), &Bay::new(dummy, 1)).is_some_and(|c| {
                c.reihe
                    .is_some_and(|r| r.aktion != reihen::Action::Entfernen)
            }) {
                return true;
            }
        }
    }
    if let Some((italian, _)) = ordinal(line) {
        return it == italian;
    }
    if let Some((italian, action)) = BayLayout::follow(line) {
        return it == italian
            && matches!(
                BayLayout::split(&action),
                Some((
                    BayLayout::Spiegeln
                        | BayLayout::SchrankSpiegeln
                        | BayLayout::SpiegelLinks
                        | BayLayout::SpiegelRechts,
                    ""
                ))
            );
    }
    if line
        == if it {
            "annulla modifica mobile"
        } else {
            "schrank zurück"
        }
    {
        return true;
    }
    let corrected = cabinet_words(line);
    let line = corrected.as_deref().unwrap_or(line);
    let follow = if it {
        "in questa colonna "
    } else {
        "in dieser spalte "
    };
    let clause = if let Some((italian, _, rest)) = zeigen::prefix(line) {
        if italian != it {
            return false;
        }
        if let Some(action) = rest.strip_prefix(if it { "colonna " } else { "spalte " }) {
            let Some((n, command)) = action.split_once(' ') else {
                return false;
            };
            if !num(n).is_some_and(|n| (1..=10).contains(&n)) {
                return false;
            }
            command
        } else {
            rest
        }
    } else if let Some(action) = line
        .strip_prefix(if it { "e " } else { "und " })
        .unwrap_or(line)
        .strip_prefix(follow)
    {
        action
    } else {
        let Some((kind, rest)) = line.split_once(' ') else {
            return false;
        };
        if if it {
            !matches!(kind, "armadio" | "libreria" | "cassettiera" | "mobile")
        } else {
            !matches!(
                kind,
                "schrank" | "kleiderschrank" | "regal" | "bücherregal" | "kommode" | "sideboard"
            )
        } {
            return false;
        }
        let key = if it { "colonna " } else { "spalte " };
        let Some(address) = rest
            .strip_prefix(key)
            .or_else(|| rest.split_once(&format!(" {key}")).map(|(_, a)| a))
        else {
            return false;
        };
        let Some((n, action)) = address.split_once(' ') else {
            return false;
        };
        if !num(n).is_some_and(|n| (1..=10).contains(&n)) {
            return false;
        }
        action
    };
    if line.split_whitespace().any(|w| {
        matches!(
            w,
            "nicht"
                | "kein"
                | "keine"
                | "non"
                | "nessun"
                | "nein"
                | "senza"
                | "ohne"
                | "statt"
                | "oder"
                | "oppure"
                | "wand"
                | "parete"
                | "muro"
                | "hier"
                | "qui"
                | "porta"
                | "tür"
                | "fenster"
                | "finestra"
        )
    }) {
        return false;
    }
    local(clause, &Bay::new(Front::Open, 0)).is_some()
}
#[cfg(test)]
#[test]
fn schrank_kurzlesung_gegenrechnen() {
    let ok = |s: &str, t: &str, u: &str, it| fast_command([s.into(), t.into(), u.into()], it);
    let short = "In questa colonna, tre ripiani.";
    for (line, it) in [
        ("Spiegle diese Spalte", false),
        ("Specchia tutto l’armadio", true),
        ("Dupliziere diese Spalte gespiegelt nach links", false),
    ] {
        assert!(ok(line, line, line, it));
        assert!(!ok(line, line, line, !it));
        assert!(!ok(line, "Spalte rechts duplizieren", line, it));
    }
    assert!(!ok(
        "Spiegle diese Spalte",
        "Spiegle den Schrank",
        "Spiegle den Schrank",
        false
    ));
    let raw = "In questa colonna, tre biani.";
    assert!(ok(raw, short, "In questa colonna 3 ripiani", true));
    assert!(!ok(raw, short, short, false));
    for bad in [
        "In questa colonna tre vani",
        "In questa colonna tre piani",
        "In questa colonna non tre biani",
        "In questa colonna due biani",
        "In questa colonna tre biani?",
        "In questa colonna tre biani in alto",
    ] {
        assert!(!ok(bad, short, short, true));
        assert!(!ok(raw, bad, short, true));
        assert!(!ok(raw, short, bad, true));
    }
    let de = "Schrank im EG Schlafen 1 Spalte zwei 4 Regalböden und drei Schubladen unten";
    let it = "Armadio al piano terra camera 1 colonna due 4 ripiani e 3 cassetti in basso";
    for (line, italian, terms) in [
        (
            de,
            false,
            [
                ("unten", "oben"),
                ("1", "2"),
                ("zwei", "drei"),
                ("4", "5"),
                ("drei", "keine"),
                ("EG", "OG"),
            ],
        ),
        (
            it,
            true,
            [
                ("basso", "alto"),
                ("1", "2"),
                ("due", "tre"),
                ("4", "5"),
                ("3", "non 3"),
                ("piano terra", "primo piano"),
            ],
        ),
    ] {
        assert!(ok(line, line, line, italian));
        for (old, new) in terms {
            let other = line.replace(old, new);
            assert!(!ok(&other, line, line, italian));
            assert!(!ok(line, &other, line, italian));
            assert!(!ok(line, line, &other, italian));
        }
    }
    for line in [
        "Schrank zurück?",
        "Schrank nicht zurück",
        "Schrank zurück. Schrank zurück.",
        "Diese Wand mit dieser Wand verbinden",
        "Und in dieser Spalte nicht 2 Schubladen",
        "Und in dieser Spalte Fuge 1 auf 1,5 cm",
        "Und in dieser Spalte 2 Schubladen und die Wand löschen",
    ] {
        assert!(!ok(line, line, line, false));
    }
    assert!(ok(
        "Und in dieser Schalteanschlag links.",
        "Und in dieser Schalte Anschlag links.",
        "Und in dieser Schalte Anschlag links.",
        false
    ));
    assert!(ok(
        "E in questa colonna cerniera a sinistra.",
        "E in questa colonna cerniera a sinistra.",
        "E in questa colonna cerniera a sinistra.",
        true
    ));
}
fn cabinet_line(text: &str) -> String {
    let cleaned = normal(text.trim().trim_end_matches(['.', '!']));
    match cleaned
        .strip_prefix("bitte ")
        .or_else(|| cleaned.strip_prefix("per favore "))
    {
        Some(rest) => rest.into(),
        None => cleaned,
    }
}
impl Plan {
    pub(crate) fn waiting_for_cut(&self, text: &str) -> bool {
        self.preparing_cut()
            && matches!(
                cabinet_line(text).as_str(),
                "vorbereitete kopie öffnen"
                    | "apri copia preparata"
                    | "werkstattkopie öffnen"
                    | "apri copia in falegnameria"
            )
    }
    pub(crate) fn cabinet_task(&mut self, text: &str, astra: bool) -> Option<Task> {
        self.cabinet_task_at(text, astra, None)
    }
    pub(crate) fn cabinet_task_at(
        &mut self,
        text: &str,
        astra: bool,
        pick: Option<Pick>,
    ) -> Option<Task> {
        let cleaned = cabinet_line(text);
        let line = cleaned.as_str();
        match line {
            "vorbereitete kopie öffnen" | "apri copia preparata" => {
                return Some(Task::Done(
                    self.open_preparation(None, line.starts_with("apri")),
                ))
            }
            "vorbereitete kopie verwerfen" | "scarta copia preparata" => {
                return Some(Task::Done(
                    self.drop_preparation(line.starts_with("scarta")),
                ))
            }
            "möbel zurück"
            | "schrank zurück"
            | "letzte schrankänderung zurück"
            | "möbeländerung zurücknehmen" => return Some(Task::Done(self.undo_cabinet(false))),
            "annulla modifica mobile" | "annulla l'ultima modifica dell'armadio" => {
                return Some(Task::Done(self.undo_cabinet(true)))
            }
            _ => (),
        }
        let (verb, line) = stellplatz::verb(line);
        let corrected = cabinet_words(line);
        let resolved = zeigen::address(self, line, pick)
            .or_else(|| address(self, corrected.as_deref().unwrap_or(line)))?;
        // Keine Folgebearbeitung eines alten Schranks nach unklarer Adressierung.
        self.furnishing.cabinet.focus = None;
        let target = match resolved {
            Ok(t) => t,
            Err(e) => return Some(Task::Done(Err(e))),
        };
        if let Err(e) = target.valid(self) {
            return Some(Task::Done(Err(e)));
        }
        let it = target.it;
        let action = target.instruction.as_str();
        if let Some(delta) = stellplatz::parse(action) {
            if !stellplatz::compatible(verb, delta)
                || line
                    .split_whitespace()
                    .any(|w| matches!(w, "spalte" | "colonna" | "schalte" | "kalte"))
            {
                return Some(Task::Done(Err(stellplatz::hint(it))));
            }
            return Some(if astra {
                Task::Astra(Box::new(target))
            } else {
                Task::Done(target.apply(self, stellplatz::change(delta)))
            });
        }
        if !verb.is_empty() {
            return Some(Task::Done(Err(stellplatz::hint(it))));
        }
        if matches!(
            action.trim_end_matches('?'),
            "stellplatz" | "position" | "posizione"
        ) || (!target.piece.has_bays()
            && matches!(action.trim_end_matches('?'), "" | "maße" | "misure"))
        {
            let reply = target.position();
            self.furnishing.cabinet.focus = Some(target);
            return Some(Task::Done(Ok(reply)));
        }
        if !target.piece.has_bays() {
            return Some(Task::Done(Err(stellplatz::hint(it))));
        }
        if let Some(language) = plattenauftrag::back_language(action) {
            let full = zeigen::prefix(line).map_or(line, |(_, _, rest)| rest);
            let Some(c) = plattenauftrag::back(action).filter(|_| language == it && full == action)
            else {
                return Some(Task::Done(Err(error(it))));
            };
            return Some(if astra {
                Task::Astra(Box::new(target))
            } else {
                Task::Done(target.apply(self, c))
            });
        }
        if let Some(language) = plattenauftrag::copy_language(action) {
            let full = zeigen::prefix(line).map_or(line, |(_, _, rest)| rest);
            let Some(c) = plattenauftrag::copy(action).filter(|_| language == it && full == action)
            else {
                self.furnishing.cabinet.focus = Some(target);
                return Some(Task::Done(Err(error(it))));
            };
            return Some(
                if astra
                    && (c.korpus_traeger.is_some()
                        || c.sichtkante_mm.is_some()
                        || c.offene_traeger.is_some())
                {
                    Task::Astra(Box::new(target))
                } else {
                    Task::Done(target.apply(self, c))
                },
            );
        }
        if plattenauftrag::language(action).is_some() {
            let full = zeigen::prefix(line).map_or(line, |(_, _, rest)| rest);
            if action != full || plattenauftrag::language(action) != Some(it) {
                return Some(Task::Done(Err(error(it))));
            }
            if matches!(
                action.trim_end_matches('?'),
                "plattenstärken" | "spessori pannelli"
            ) {
                let reply = target.board_status();
                self.furnishing.cabinet.focus = Some(target);
                return Some(Task::Done(reply));
            }
            let Some(c) = plattenauftrag::parse(action) else {
                self.furnishing.cabinet.focus = Some(target);
                return Some(Task::Done(Err(error(it))));
            };
            return Some(if astra {
                Task::Astra(Box::new(target))
            } else {
                Task::Done(target.apply(self, c))
            });
        }
        if einzel::mentions(action) || einzel::follow(action).is_some() {
            let Some(c) = einzel::parse(action, target.bay()) else {
                self.furnishing.cabinet.focus = Some(target);
                return Some(Task::Done(Err(error(it))));
            };
            return Some(if astra {
                Task::Astra(Box::new(target))
            } else {
                Task::Done(target.apply(self, c))
            });
        }
        if (mentions_width(action) || mentions_grip_layout(action))
            && local(action, target.bay()).is_none()
        {
            return Some(Task::Done(Err(error(it))));
        }
        if BayLayout::mentioned(action) {
            let Some(op) = local(action, target.bay()).and_then(|c| c.anordnung) else {
                return Some(Task::Done(Err(error(it))));
            };
            if op == BayLayout::SchrankSpiegeln
                && !BayLayout::follow(line)
                    .is_some_and(|(lang, command)| lang == it && command == action)
            {
                return Some(Task::Done(Err(error(it))));
            }
            if !op.allowed(
                target.column,
                target.piece.asset.as_ref().unwrap().bays.len(),
            ) {
                self.furnishing.cabinet.focus = Some(target);
                return Some(Task::Done(Err(tr(
                    it,
                    "Spalte am Rand oder Anzahl außerhalb von 1 bis 10.",
                    "Colonna al bordo o numero di colonne fuori da 1 a 10.",
                )
                .into())));
            }
        }
        let maximize = match action {
            "öffnungswinkel maximieren"
            | "winkel maximieren"
            | "massimizza angolo"
            | "massimizza angolo di apertura" => Some(true),
            "auszugsweg maximieren" | "massimizza estrazione" | "massimizza l'estrazione" => {
                Some(false)
            }
            _ => None,
        };
        if let Some(door) = maximize {
            self.furnishing.cabinet.focus = Some(target.clone());
            return Some(Task::Done((|| {
                let next = self.maximize_motion(&target.piece, target.column, door, it)?;
                let b = &next.asset.as_ref().unwrap().bays[target.column];
                let (old, new, unit, label) = if door {
                    (
                        target.bay().angle,
                        b.angle,
                        "°",
                        tr(it, "Öffnungswinkel", "Angolo"),
                    )
                } else {
                    (
                        target.bay().pull,
                        b.pull,
                        " %",
                        tr(it, "Auszugsweg", "Estrazione"),
                    )
                };
                let line = format!(
                    "{} · {label} {old}{unit} → {new}{unit} · {} {} mm",
                    target.name(),
                    tr(it, "Überstand", "Sporgenza"),
                    next.front_reach_mm(target.column)
                );
                target.store(self, next, target.column)?;
                Ok(line)
            })()));
        }
        if matches!(
            action.trim_end_matches('?'),
            "freiraum" | "öffnungsraum" | "spazio libero" | "spazio di apertura"
        ) {
            let reach = target.piece.front_reach_mm(target.column);
            let mut line = target.name();
            line += &format!(" · {} {reach} mm · ", tr(it, "Überstand", "Sporgenza"));
            match self.cabinet_clearance(&target.piece, it) {
                Ok(()) => {
                    line += tr(
                        it,
                        "Keine Kollision beim einzelnen Öffnen erkannt.",
                        "Nessun conflitto rilevato aprendo un frontale alla volta.",
                    )
                }
                Err(reason) => line += &reason,
            }
            self.furnishing.cabinet.focus = Some(target);
            return Some(Task::Done(Ok(line)));
        }
        if corrected.is_some() && local(action, target.bay()).is_none() {
            return Some(Task::Done(Err(error(it))));
        }
        if matches!(
            action.trim_end_matches('?'),
            "" | "aufteilung" | "maße" | "divisione" | "misure" | "aufbau"
        ) {
            let [w, depth, h] = target.piece.size.map(|v| (1000. * v).round() as u32);
            let mut line = format!(
                "{} · {w} × {depth} × {h} mm · {}",
                target.name(),
                target.bay().describe(it)
            );
            if matches!(action.trim_end_matches('?'), "maße" | "misure") {
                line += &target.measurements();
            }
            self.furnishing.cabinet.focus = Some(target);
            return Some(Task::Done(Ok(line)));
        }
        let remove = matches!(action, "ganze spalte entfernen" | "elimina colonna intera");
        if action.contains('?')
            || !remove
                && action.split_whitespace().any(|w| {
                    matches!(
                        w,
                        "nicht"
                            | "kein"
                            | "keine"
                            | "non"
                            | "nessun"
                            | "spalte"
                            | "colonna"
                            | "statt"
                            | "oder"
                            | "oppure"
                            | "vielleicht"
                            | "forse"
                    )
                })
        {
            return Some(Task::Done(Err(error(it))));
        }
        if astra {
            return Some(Task::Astra(Box::new(target)));
        }
        Some(Task::Done(
            local(action, target.bay())
                .ok_or_else(|| error(it))
                .and_then(|c| target.apply(self, c)),
        ))
    }
}
