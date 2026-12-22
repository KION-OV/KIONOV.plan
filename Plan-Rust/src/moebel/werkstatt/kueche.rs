//! Der Dialog hält die konkrete Möbelfassung fest. Das Ziel bleibt beim
//! Zeichnen in einem anderen Stockwerk gebunden. Nur die Werkstatt erzeugt Teile.
use super::*;
use serde_json::json;
use std::collections::VecDeque;

#[derive(Default)]
pub(in crate::moebel) struct Memory {
    focus: Option<(Piece, usize)>,
    steps: VecDeque<(Piece, Piece, usize, u64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    piece: Piece,
    index: usize,
    instruction: String,
    pub it: bool,
}
#[derive(Debug, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    // Lieferant und Nenndicke sind ausschließlich lokal gebundene Paare.
    #[serde(skip)]
    frame: Option<(Ply, i32)>,
    #[serde(skip)]
    bottom: Option<(Ply, i32)>,
    holzkasten: Option<bool>,
    kastentiefe_mm: Option<u16>,
    breite_mm: Option<u16>,
    auszuege: Option<u8>,
    fachboeden: Option<u8>,
    dekor: Option<String>,
}
pub(crate) enum Task {
    Done(R<String>),
    Agent(Box<Target>),
}
pub(crate) const RULES: &str = r#"Interpretiere ausschließlich den Auftrag zum gebundenen Küchenmodul. Das Ziel und der Typ sind fest. Gib exakt ein JSON-Objekt ohne Markdown aus.
{"breite_mm":null,"auszuege":null,"fachboeden":null,"dekor":null,"holzkasten":null,"kastentiefe_mm":null}
Holzschubkästen oder cassetti in legno nur bei explizitem Wunsch als holzkasten true, nur Fronten oder solo frontali als false. Bei gewöhnlichen Auszügen holzkasten null lassen. Die ausdrücklich gewünschte Tiefe eines Holzschubkastens in kastentiefe_mm, niemals in breite_mm. Eine reine Änderung der Kastentiefe am vorhandenen Holzkasten setzt nur kastentiefe_mm. Für unveränderte Felder immer null.
Ändere ausschließlich ausdrücklich verlangte Felder. Für die Breite absolute ganze mm aus dem Auftrag und der aktuellen Modulbreite berechnen. Niemals runden. Auszüge/cassetti und Fachböden/ripiani als absolute ganze Anzahl ausgeben, nur beim passenden Typ. Dekor nur für die Front dieses Moduls, als exakter Code aus der Auswahl oder "standard" für Rückkehr zum gemeinsamen Dekor. Andere Felder bleiben null. Bei Fragen, unklaren, verneinten, unvollständigen oder über den Umfang hinausgehenden Aufträgen alle Felder null. Keine zusätzlichen Felder."#;

fn tr(it: bool, de: &'static str, ita: &'static str) -> &'static str {
    if it {
        ita
    } else {
        de
    }
}
/// Nur die lokale Stimme liest die Änderung in Worten. Der Monitor und
/// die strukturierte Rückmeldung behalten sämtliche Vorher-Nachher-Werte.
pub(crate) fn readback(report: &str) -> String {
    let it = report.starts_with("Cucina ") || report.starts_with("Modifica cucina ");
    let mut parts = report.split(" · ");
    let head = parts.next().unwrap_or_default();
    let Some((name, n)) = head.rsplit_once(" M") else {
        return report.to_owned();
    };
    let Ok(index) = n.parse::<usize>() else {
        return report.to_owned();
    };
    let mut answer = format!("{name}, {} {index}.", tr(it, "Modul", "modulo"));
    for field in parts {
        let value = field
            .replace(
                "Birkensperrholz",
                tr(it, "Birkensperrholz", "multistrato di betulla"),
            )
            .replace(" → ", tr(it, " auf ", " a "))
            .replace(" × ", tr(it, " mal ", " per "))
            .replace(" / ", ", ")
            .replace(" mm", tr(it, " Millimeter", " millimetri"));
        let spoken = if let Some(l) = value.strip_suffix(" l") {
            format!(
                "{} {l} {}",
                tr(it, "Insgesamt", "In totale"),
                tr(it, "Liter", "litri")
            )
        } else if field == "Führung offen" || field == "Guide da definire" {
            tr(
                it,
                "Die Führung ist noch offen",
                "Le guide sono da definire",
            )
            .into()
        } else if let Some((left, right)) = field.split_once(" → ") {
            let (label, old) = left.rsplit_once(' ').unwrap_or(("", left));
            if old == right && matches!(label, "Platten gesamt" | "Pannelli totali") {
                continue;
            }
            if old.parse::<usize>().is_ok() {
                format!(
                    "{label} {} {old} {} {}",
                    tr(it, "von", "da"),
                    tr(it, "auf", "a"),
                    right.replace(" mm", tr(it, " Millimeter", " millimetri"))
                )
            } else {
                value
            }
        } else {
            value
        };
        answer.push_str(&format!(" {}.", spoken.trim()));
    }
    answer
}
fn number(s: &str) -> Option<usize> {
    let s = s.trim_start_matches('#');
    if s.bytes().all(|c| c.is_ascii_digit()) {
        return s.parse().ok();
    }
    [
        "null|zero",
        "eins|ein|einen|uno|un",
        "zwei|due",
        "drei|tre",
        "vier|quattro",
        "fünf|cinque",
        "sechs|sei",
        "sieben|sette",
        "acht|otto",
        "neun|nove",
        "zehn|dieci",
        "elf|undici",
        "zwölf|dodici",
        "dreizehn|tredici",
        "vierzehn|quattordici",
        "fünfzehn|quindici",
        "sechzehn|sedici",
    ]
    .iter()
    .position(|v| v.split('|').any(|k| k == s))
}
fn clean(text: &str) -> String {
    text.trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .replace(", ", " ")
        .replace(',', ".")
        .replace(':', " ")
        .replace('’', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn prefix(s: &str) -> Option<(bool, &str, Option<bool>)> {
    let s = s
        .strip_prefix("in der ")
        .or_else(|| s.strip_prefix("nella "))
        .unwrap_or(s);
    for (start, it, floor) in [
        ("küche im erdgeschoss ", false, Some(true)),
        ("küche im eg ", false, Some(true)),
        ("küche eg ", false, Some(true)),
        ("cucina al piano terra ", true, Some(true)),
        ("cucina piano terra ", true, Some(true)),
        ("küche im obergeschoss ", false, Some(false)),
        ("küche im og ", false, Some(false)),
        ("cucina al primo piano ", true, Some(false)),
        ("küche ", false, None),
        ("cucina ", true, None),
    ] {
        if let Some(rest) = s.strip_prefix(start) {
            return Some((it, rest, floor));
        }
    }
    None
}
fn code(i: usize) -> &'static str {
    DECORS[i].2.split('_').next().unwrap()
}
fn decor(text: &str) -> Option<String> {
    if matches!(text, "standard" | "standarddekor" | "decorativo standard") {
        return Some("standard".into());
    }
    (1..DECORS.len())
        .find(|&i| {
            let name = DECORS[i]
                .0
                .split_whitespace()
                .skip(3)
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            name == text || code(i).eq_ignore_ascii_case(text)
        })
        .map(|i| code(i).into())
}
// Nur vollständige Zahlwörter und Maße normalisieren. Dezimalstellen,
// Vorzeichen und Produktcodes bleiben zur eindeutigen Prüfung erhalten.
fn dimensions(text: &str) -> String {
    let mut parts = vec![];
    for token in text.split_whitespace() {
        let mut word = token;
        if let Some((i, _)) = token.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
            if i > 0 && matches!(&token[i..], "cm" | "mm") {
                parts.push(&token[..i]);
                word = &token[i..];
            }
        }
        parts.push(match word {
            "millimeter" | "millimetern" | "millimetri" | "millimetro" => "mm",
            "zentimeter" | "zentimetern" | "centimetri" | "centimetro" => "cm",
            "dreißig" | "dreissig" | "trenta" => "30",
            "fünfunddreißig" | "trentacinque" => "35",
            "vierzig" | "quaranta" => "40",
            "fünfundvierzig" | "quarantacinque" => "45",
            "fünfzig" | "cinquanta" => "50",
            "fünfundfünfzig" | "cinquantacinque" => "55",
            "sechzig" | "sessanta" => "60",
            "siebzig" | "settanta" => "70",
            "achtzig" | "ottanta" => "80",
            "neunzig" | "novanta" => "90",
            _ => word,
        });
    }
    parts.join(" ")
}
impl Change {
    fn parse(line: &str) -> Option<Self> {
        let mut c = Self::default();
        for part in line
            .replace(" ed ", " e ")
            .replace(" und ", " e ")
            .split(" e ")
        {
            let t = part
                .strip_prefix("mit ")
                .or_else(|| part.strip_prefix("con "))
                .unwrap_or(part);
            let normalized = dimensions(t);
            let tokens = normalized.split_whitespace().collect::<Vec<_>>();
            match tokens.as_slice() {
                [role @ ("rahmen" | "telaio" | "boden" | "fondo"), brand @ .., n, "mm"] => {
                    let slot = if matches!(*role, "rahmen" | "telaio") {
                        &mut c.frame
                    } else {
                        &mut c.bottom
                    };
                    if slot.is_some() {
                        return None;
                    }
                    let product = match brand {
                        ["wisa", "birch", "premium"] | ["wisa-birch", "premium"] => {
                            Ply::WisaPremium
                        }
                        ["garnica", "efficiency", "poplar"] => Ply::GarnicaPoplar,
                        ["birkensperrholz"] | ["multistrato", "di", "betulla"] => Ply::Free,
                        _ => return None,
                    };
                    *slot = Some((product, number(n)?.try_into().ok()?));
                }
                ["nur", "fronten"] | ["solo", "frontali"] if c.holzkasten.is_none() => {
                    c.holzkasten = Some(false)
                }
                ["holzschubkästen" | "holzschubladen"] | ["cassetti", "in", "legno"]
                    if c.holzkasten.is_none() =>
                {
                    c.holzkasten = Some(true)
                }
                [n, "holzschubkästen" | "holzschubladen"] | [n, "cassetti", "in", "legno"]
                    if c.auszuege.is_none() && c.holzkasten.is_none() =>
                {
                    c.auszuege = Some(number(n)?.try_into().ok()?);
                    c.holzkasten = Some(true)
                }
                ["kastentiefe", n, unit]
                | ["profondità", "cassetti", n, unit]
                | ["profondità", "dei", "cassetti", n, unit]
                | ["cassetti", "profondi", n, unit]
                | ["schubladen", n, unit, "tief"]
                | ["schubladentiefe", n, unit]
                    if c.kastentiefe_mm.is_none() && matches!(*unit, "cm" | "mm") =>
                {
                    c.kastentiefe_mm = Some(
                        number(n)?
                            .checked_mul(if *unit == "cm" { 10 } else { 1 })?
                            .try_into()
                            .ok()?,
                    );
                }
                [n, "auszüge" | "auszügen" | "cassetti" | "schubladen" | "cassetto" | "auszug"]
                    if c.auszuege.is_none() =>
                {
                    c.auszuege = Some(number(n)?.try_into().ok()?)
                }
                [n, "fachböden" | "ripiani" | "einlegeböden" | "ripiano" | "fachboden"]
                    if c.fachboeden.is_none() =>
                {
                    c.fachboeden = Some(number(n)?.try_into().ok()?)
                }
                [n, unit, "breit"] | ["breite" | "larghezza" | "largo", n, unit] | [n, unit]
                    if c.breite_mm.is_none() && matches!(*unit, "cm" | "mm") =>
                {
                    c.breite_mm = Some(
                        number(n)?
                            .checked_mul(if *unit == "cm" { 10 } else { 1 })?
                            .try_into()
                            .ok()?,
                    );
                }
                _ if c.dekor.is_none() => {
                    let name = [
                        "front in ",
                        "front ",
                        "dekor ",
                        "frontale in ",
                        "frontale ",
                        "finitura ",
                    ]
                    .iter()
                    .find_map(|p| t.strip_prefix(p))?;
                    c.dekor = Some(decor(name)?);
                }
                _ => return None,
            }
        }
        Some(c)
    }
    pub(crate) fn decode(text: &str) -> R<Self> {
        let c: Self = serde_json::from_str(text).map_err(|_| "Küche · JSON / Cucina · JSON")?;
        if c.dekor
            .as_ref()
            .is_some_and(|s| s != "standard" && !(1..DECORS.len()).any(|i| code(i) == s))
        {
            return Err("Frontdekor unbekannt · Decorativo sconosciuto".into());
        }
        Ok(c)
    }
}
impl Target {
    fn system(&self) -> &System {
        self.piece.shop.as_ref().unwrap().system.as_ref().unwrap()
    }
    fn bay(&self) -> &Bay {
        &self.system().bays[self.index]
    }
    pub(crate) fn name(&self) -> String {
        format!("{} M{:02}", tr(self.it, "Küche", "Cucina"), self.index + 1)
    }
    pub(crate) fn valid(&self, p: &Plan) -> R<()> {
        if !p.book.volumes.furniture.iter().any(|f| f == &self.piece) {
            return Err(tr(
                self.it,
                "Küche inzwischen geändert. Modul erneut nennen.",
                "Cucina modificata. Indica di nuovo il modulo.",
            )
            .into());
        }
        Ok(())
    }
    pub(crate) fn payload(&self) -> String {
        let b = self.bay();
        let colors: Vec<_> = (1..DECORS.len())
            .map(|i| json!([code(i), DECORS[i].0]))
            .collect();
        json!({"sprache":if self.it{"it"}else{"de"},"modul":self.index+1,"typ":b.kind.title(),"breite_mm":b.width,
          "anzahl":b.count,"holzkasten":b.wood.is_some(),"kastentiefe_mm":b.wood_depth(),"dekore":colors,"auftrag":self.instruction}).to_string()
    }
    fn summary(&self) -> String {
        let b = self.bay();
        let m = self.piece.shop.as_ref().unwrap();
        let n = m
            .boards
            .iter()
            .filter(|a| a.name.starts_with(&format!("M{:02} ", self.index + 1)))
            .count();
        let row = match b.kind {
            Front::Drawer | Front::Hob => {
                format!(" · {} {}", b.count, tr(self.it, "Auszüge", "cassetti"))
            }
            Front::Open | Front::Left | Front::Right | Front::Pair => {
                format!(" · {} {}", b.count, tr(self.it, "Fachböden", "ripiani"))
            }
            _ => String::new(),
        };
        let face = if matches!(b.kind, Front::Gap | Front::Open | Front::Purchase) {
            String::new()
        } else {
            format!(
                " · {}",
                DECORS[b.decor.unwrap_or(self.system().finish[1])].0
            )
        };
        let boxes = b.wood_depth().map_or_else(String::new, |depth| {
            format!(
                " · {} {depth} mm",
                tr(self.it, "Kastentiefe", "Profondità cassetti")
            )
        });
        format!(
            "{} · {} mm{row}{boxes}{face} · {n} {}",
            self.name(),
            b.width,
            tr(self.it, "Platten", "pannelli")
        )
    }
    fn inside(&self) -> R<String> {
        let b = self.bay();
        let spec = b.wood.ok_or(tr(
            self.it,
            "Nur Fronten modelliert. Innenmaße fehlen.",
            "Sono presenti solo i frontali. Misure interne non disponibili.",
        ))?;
        let mut heights = vec![];
        let mut litres = 0.;
        let mut width = 0;
        let mut depth = 0;
        for i in 0..b.count {
            let [w, d, h] = spec.body(self.system(), self.index, i)?.inside;
            width = w;
            depth = d;
            heights.push(h.to_string());
            litres += f64::from(w) * f64::from(d) * f64::from(h) / 1e6;
        }
        Ok(format!(
            "{} · {} {width} × {depth} mm · {} {} mm · {} l",
            self.name(),
            tr(
                self.it,
                "Innenbreite × Tiefe",
                "Larghezza interna × profondità"
            ),
            tr(self.it, "Höhen von unten", "Altezze dal basso"),
            heights.join(" / "),
            format!("{litres:.1}").replace('.', ",")
        ))
    }
    pub(crate) fn follow_wall(&mut self, movement: &Reflow) {
        if let Some((_, new)) = movement.moves.iter().find(|(old, _)| old == &self.piece) {
            self.piece = new.clone();
        }
    }
    fn explicit(&self) -> R<Change> {
        Change::parse(&self.instruction).ok_or_else(|| {
            tr(
                self.it,
                "Küchenauftrag unklar. Modul, Stückzahl und Maße prüfen.",
                "Richiesta cucina ambigua. Controlla modulo, quantità e misure.",
            )
            .into()
        })
    }
    pub(crate) fn preflight(&self) -> R<()> {
        self.draft(self.explicit()?).map(|_| ())
    }
    pub(crate) fn finish(&self, p: &mut Plan) -> R<String> {
        self.apply(p, self.explicit()?)
    }
    pub(crate) fn apply(&self, p: &mut Plan, c: Change) -> R<String> {
        self.valid(p)?;
        let (after, report) = self.draft(c)?;
        if after != self.piece {
            p.replace_furniture_at_level(&self.piece, &after, self.it)?;
            let mem = &mut p.furnishing.kitchen;
            if mem.steps.len() >= 24 {
                mem.steps.pop_front();
            }
            mem.steps.push_back((
                self.piece.clone(),
                after.clone(),
                self.index,
                p.revision.epoch(),
            ));
        }
        p.furnishing.kitchen.focus = Some((after, self.index));
        Ok(report)
    }
    fn draft(&self, c: Change) -> R<(Piece, String)> {
        let it = self.it;
        let err = tr(
            it,
            "Auftrag passt nicht zum Modul. Keine Änderung.",
            "Richiesta incompatibile con il modulo. Nessuna modifica.",
        );
        if Change::parse(&self.instruction).is_some_and(|expected| expected != c) {
            return Err(err.into());
        }
        if c == Change::default() {
            return Err(tr(
                it,
                "Küche · Bitte Änderung eindeutig angeben.",
                "Cucina · Specifica la modifica.",
            )
            .into());
        }
        let mut after = self.piece.clone();
        let mut design = *after.shop.take().unwrap();
        let s = design.system.as_mut().unwrap();
        let available = s.depth - s.front - s.back;
        let b = &mut s.bays[self.index];
        if matches!(b.kind, Front::Gap | Front::Purchase) {
            return Err(err.into());
        }
        let mut diff = vec![];
        if let Some(mm) = c.breite_mm {
            if !(120..=2400).contains(&mm) {
                return Err(err.into());
            }
            if b.width != i32::from(mm) {
                diff.push(format!("{} → {mm} mm", b.width));
                b.width = i32::from(mm)
            }
        }
        for (num, drawer) in [(c.auszuege, true), (c.fachboeden, false)] {
            if let Some(n) = num {
                if n > 12
                    || (drawer && (n == 0 || !matches!(b.kind, Front::Drawer | Front::Hob)))
                    || (!drawer
                        && !matches!(
                            b.kind,
                            Front::Open | Front::Left | Front::Right | Front::Pair
                        ))
                {
                    return Err(err.into());
                }
                if i32::from(n) != b.count {
                    let unit = if drawer {
                        tr(it, "Auszüge", "cassetti")
                    } else {
                        tr(it, "Fachböden", "ripiani")
                    };
                    diff.push(format!("{unit} {} → {n}", b.count));
                    b.count = i32::from(n)
                }
            }
        }
        if let Some(on) = c.holzkasten {
            let explicit = if on {
                ["holz", "legno"]
                    .iter()
                    .any(|w| self.instruction.contains(w))
            } else {
                ["nur fronten", "solo frontali"]
                    .iter()
                    .any(|w| self.instruction.contains(w))
            };
            if !explicit || b.kind != Front::Drawer {
                return Err(err.into());
            }
            if on != b.wood.is_some() {
                b.wood = on.then(|| Drawer::new(available));
                diff.push(
                    if on {
                        tr(it, "Holzschubkästen", "Cassetti in legno")
                    } else {
                        tr(it, "Nur Fronten", "Solo frontali")
                    }
                    .to_string(),
                );
            }
        }
        if let Some(mm) = c.kastentiefe_mm {
            let spec = b.wood.as_mut().ok_or(err)?;
            if spec.length != i32::from(mm) {
                diff.push(format!(
                    "{} {} → {mm} mm",
                    tr(it, "Kastentiefe", "Profondità cassetti"),
                    spec.length
                ));
                spec.length = i32::from(mm)
            }
        }
        for (frame, selection) in [(true, c.frame), (false, c.bottom)] {
            if let Some((product, mm)) = selection {
                let d = b.wood.as_mut().ok_or(err)?;
                let (name, old, gauge) = if frame {
                    (
                        tr(it, "Rahmen", "Telaio"),
                        &mut d.frame_product,
                        &mut d.side,
                    )
                } else {
                    (
                        tr(it, "Boden", "Fondo"),
                        &mut d.bottom_product,
                        &mut d.floor,
                    )
                };
                product.check(mm).map_err(|_| {
                    format!(
                        "{name} · {} · {mm} mm · {}",
                        product.name(),
                        tr(it, "Dicke nicht im Katalog", "Spessore fuori catalogo")
                    )
                })?;
                if (*old, *gauge) != (product, mm) {
                    diff.push(format!(
                        "{name} {} {gauge} mm → {} {mm} mm",
                        old.name(),
                        product.name()
                    ));
                    *old = product;
                    *gauge = mm;
                }
            }
        }
        let wood = b.wood.is_some();
        if let Some(id) = c.dekor {
            if b.kind == Front::Open {
                return Err(err.into());
            }
            let new = if id == "standard" {
                None
            } else {
                Some((1..DECORS.len()).find(|&i| code(i) == id).ok_or(err)?)
            };
            if new != b.decor {
                let desc = |id: Option<usize>| id.map_or("Standard", code);
                diff.push(format!("{} → {}", desc(b.decor), desc(new)));
                b.decor = new;
            }
        }
        if diff.is_empty() {
            return Ok((self.piece.clone(), self.summary()));
        }
        design.rebuild().map_err(|_| err)?;
        let old_n = self.piece.shop.as_ref().unwrap().boards.len();
        let n = design.boards.len();
        design.install(&mut after).map_err(|_| err)?;
        let mut check = String::new();
        if c.breite_mm.is_some() {
            check += tr(it, " · Anschlüsse prüfen", " · Verificare gli allacci");
        }
        if wood {
            check += tr(it, " · Führung offen", " · Guide da definire");
        }
        Ok((
            after,
            format!(
                "{} · {} · {} {old_n} → {n}{check}",
                self.name(),
                diff.join(" · "),
                tr(it, "Platten gesamt", "Pannelli totali")
            ),
        ))
    }
}
impl Plan {
    pub(crate) fn drawer_demo(&mut self) -> R<()> {
        let line =
            "Küche im EG Modul drei mit vier Holzschubkästen und Kastentiefe 450 mm und Front U702";
        self.kitchen_local(line).ok_or("Küchenauftrag fehlt.")??;
        self.open_joinery();
        Ok(())
    }
    pub(in crate::moebel) fn replace_furniture_at_level(&mut self, old: &Piece, new: &Piece, it: bool) -> R<()> {
        let error = if old.asset.is_some(){
            tr(it,"Möbel oder Stellplatz inzwischen geändert. Keine Übernahme.","Mobile o spazio modificati. Nessuna modifica.")
        }else{tr(
            it,
            "Küche oder Stellplatz inzwischen geändert. Keine Übernahme.",
            "Cucina o spazio modificati. Nessuna modifica.",
        )};
        let ix = old.ix(&self.book).ok_or(error)?;
        let mut list = self.book.volumes.furniture.clone();
        let item = list.iter_mut().find(|f| *f == old).ok_or(error)?;
        *item = new.clone();
        let (mut d, mut b) = (self.doc.clone(), self.book.clone());
        if let Some(h) = b.house.as_mut() {
            h.switch(&mut d, ix)
        }
        let mut sweep = false;
        let rooms = planung::spaces(&d, &b);
        let fits = rooms
            .iter()
            .filter(|s| (s.info.offset - new.offset).abs() < 0.001)
            .any(|s| match s.check(new, &d, &b, &list, new.automatic) {
                Ok(()) => true,
                Err(e) => {
                    sweep |= e.contains("Holzschubkasten");
                    false
                }
            });
        if !fits {
            if let Some(hit)=rooms.iter().find(|r|r.contains(new.centre))
                .and_then(|r|r.opening_conflict(new,&d,&b,&list)){
                return Err(hit.message(it));
            }
            return Err(if sweep {
                tr(
                    it,
                    "Platz vor dem Auszug fehlt. Küche unverändert.",
                    "Manca spazio per aprire il cassetto. Cucina invariata.",
                )
            } else {
                error
            }
            .into());
        }
        self.set_pieces(list)
    }
    pub(crate) fn kitchen_step(&self) -> Option<(u64, usize)> {
        self.furnishing
            .kitchen
            .steps
            .back()
            .map(|(_, _, i, order)| (*order, i + 1))
    }
    pub(crate) fn undo_kitchen(&mut self, it: bool) -> R<String> {
        let (before, after, index, _) = self.furnishing.kitchen.steps.back().cloned().ok_or(tr(
            it,
            "Kein Küchenschritt offen.",
            "Nessuna modifica della cucina da annullare.",
        ))?;
        self.replace_furniture_at_level(&after, &before, it)?;
        self.furnishing.kitchen.steps.pop_back();
        self.furnishing.kitchen.focus = Some((before, index));
        Ok(format!(
            "{} M{:02}",
            tr(
                it,
                "Küchenänderung zurückgenommen",
                "Modifica cucina annullata"
            ),
            index + 1
        ))
    }
    // Ein Folgeauftrag darf weder das inzwischen sichtbare Geschoss noch
    // den Gesprächsfokus als Ersatz für die benannte Küche verwenden.
    pub(crate) fn kitchen_after_route(&self, text: &str, floor: usize, it: bool) -> R<Box<Target>> {
        let line = clean(text);
        let error = tr(
            it,
            "Küche mit Geschoss und Modulnummer der Wand zuordnen.",
            "Indica cucina, piano e numero del modulo sul piano della parete.",
        );
        if !matches!(prefix(&line),Some((lang,_,Some(_))) if lang==it) {
            return Err(error.into());
        }
        let k = self.kitchen_target(&line).ok_or(error)??;
        if k.piece.ix(&self.book) != Some(floor) {
            return Err(error.into());
        }
        Ok(Box::new(k))
    }
    fn kitchen_target(&self, line: &str) -> Option<R<Target>> {
        let no = |it| {
            Some(Err(tr(
                it,
                "Küche oder Modul nicht eindeutig. Geschoss und Modulnummer nennen.",
                "Cucina o modulo non univoci. Specifica piano e numero del modulo.",
            )
            .into()))
        };
        for (key, it) in [("und dort ", false), ("e nello stesso modulo ", true)] {
            if let Some(rest) = line.strip_prefix(key) {
                let Some((piece, index)) = &self.furnishing.kitchen.focus else {
                    return None;
                };
                let bound = Target {
                    piece: piece.clone(),
                    index: *index,
                    it,
                    instruction: rest.into(),
                };
                return Some(bound.valid(self).map(|_| bound));
            }
        }
        let (it, rest, ground) = prefix(line)?;
        let Some(rest) = rest.strip_prefix(if it { "modulo " } else { "modul " }) else {
            return None;
        };
        let rest = rest
            .strip_prefix(if it { "numero " } else { "nummer " })
            .unwrap_or(rest);
        let (number_text, action) = rest.split_once(' ').unwrap_or((rest, ""));
        let Some(n) = number(number_text).filter(|n| (1..=16).contains(n)) else {
            return no(it);
        };
        let ix = match ground {
            Some(g) => self.book.house.as_ref().map_or(0, |h| h.datum.ground) + usize::from(!g),
            None => self.book.index(),
        };
        if ix >= self.book.house.as_ref().map_or(1, |h| h.levels.len()) {
            return no(it);
        }
        let level = self.book.identity.part("storey", ix);
        let mut candidates = self
            .book
            .volumes
            .furniture
            .iter()
            .filter(|f| f.level == level && f.family == Family::Kitchen);
        let Some(piece) = candidates.next() else {
            return no(it);
        };
        if candidates.next().is_some()
            || piece
                .shop
                .as_ref()
                .and_then(|d| d.system.as_ref())
                .is_none_or(|s| n > s.bays.len())
        {
            return no(it);
        }
        Some(Ok(Target {
            piece: piece.clone(),
            index: n - 1,
            it,
            instruction: action.into(),
        }))
    }
    pub(crate) fn kitchen_task(&mut self, text: &str, astra: bool) -> Option<Task> {
        let tmp = clean(text);
        let line = tmp
            .strip_prefix("bitte ")
            .or_else(|| tmp.strip_prefix("per favore "))
            .unwrap_or(&tmp);
        match line {
            "bodenübergang ausarbeiten" | "belagswechsel ausarbeiten" =>return Some(Task::Done(self.threshold_request())),
            "bodenübergang kork" =>return Some(Task::Done(self.threshold_manual(Some(crate::platte::boden::schwelle::Profile::Cork)))),
            "bodenübergang edelstahl" =>return Some(Task::Done(self.threshold_manual(Some(crate::platte::boden::schwelle::Profile::Steel)))),
            "bodenübergang messing" =>return Some(Task::Done(self.threshold_manual(Some(crate::platte::boden::schwelle::Profile::Brass)))),
            "bodenübergang entfernen" =>return Some(Task::Done(self.threshold_manual(None))),
            "kühlschrank anschließen" | "kühlschranksteckdose nachführen" | "collega il frigorifero"=>return Some(Task::Done(self.fridge_command(false))),
            "schnitt durch die kühlschranksteckdose" | "schnitt durch den kühlschrank" | "sezione frigorifero"=>return Some(Task::Done(self.fridge_command(true))),
            "küchentür einsetzen" | "küchentür 90 cm" | "porta cucina 90 cm"=>return Some(Task::Done(self.kitchen_door(900))),
            "küchentür 85 cm" | "porta cucina 85 cm"=>return Some(Task::Done(self.kitchen_door(850))),
            "küchentür 80 cm" | "porta cucina 80 cm"=>return Some(Task::Done(self.kitchen_door(800))),
            "innenfenster über der arbeitsplatte" | "fenster über der arbeitsplatte einfügen" => {
                return Some(Task::Done(self.interior_window([900,800,1250,200,150])));
            }
            s if s=="schnitt durch das innenfenster" || s.starts_with("innenfenster ")=>{
                return Some(Task::Done(self.window_command(s)));
            }
            "schnitt durch den abwasseranschluss" | "schnitt durch das abwasserrohr" => {
                return Some(Task::Done(self.connection_command("Abwasser")));
            }
            "schnitt durch den trinkwasseranschluss" | "schnitt durch das wasserrohr" => {
                return Some(Task::Done(self.connection_command("Trinkwasser")));
            }
            "schnitt durch die steckdose" => {
                return Some(Task::Done(self.connection_command("Elektro")));
            }
            "spüle anschließen" | "spüle an dieser wand anschließen" => {
                return Some(Task::Done(self.sel.ok_or_else(||"Küchenwand auswählen.".to_string())
                    .and_then(|id|self.connect_sink(id))));
            }
            "küche an diese wand" | "küchenzeile an diese wand" | "küche an der steckdose ausrichten" => {
                return Some(Task::Done(self.sel.ok_or_else(||"Küchenwand auswählen.".to_string())
                    .and_then(|id|self.align_kitchen(id))));
            }
            "letzte küchenänderung zurück"
            | "letzter küchenänderung zurück"
            | "küchenänderung zurücknehmen"
            | "küche zurück" => return Some(Task::Done(self.undo_kitchen(false))),
            "annulla l'ultima modifica della cucina"
            | "annulla l'ultima modifica in cucina"
            | "annulla modifica cucina" => return Some(Task::Done(self.undo_kitchen(true))),
            _ => (),
        }
        let target = match self.kitchen_target(line)? {
            Ok(t) => t,
            Err(e) => return Some(Task::Done(Err(e))),
        };
        if matches!(
            target.instruction.trim_end_matches('?'),
            "innenmaße"
                | "innenmasse"
                | "stauraum"
                | "wie viel stauraum"
                | "wieviel stauraum"
                | "wie viel stauraum habe ich"
                | "misure interne"
                | "volume interno"
                | "quanto spazio"
                | "quanto spazio ho"
        ) {
            self.furnishing.kitchen.focus = Some((target.piece.clone(), target.index));
            return Some(Task::Done(target.inside()));
        }
        if matches!(
            target.instruction.as_str(),
            "" | "prüfen" | "maße" | "maße?" | "verifica" | "misure" | "misure?"
        ) {
            self.furnishing.kitchen.focus = Some((target.piece.clone(), target.index));
            return Some(Task::Done(Ok(target.summary())));
        }
        if target.instruction.contains('?')
            || target.instruction.split_whitespace().any(|w| {
                matches!(
                    w,
                    "nicht"
                        | "kein"
                        | "keine"
                        | "keinen"
                        | "keinesfalls"
                        | "nie"
                        | "non"
                        | "senza"
                        | "modul"
                        | "modulo"
                        | "löschen"
                        | "entfernen"
                        | "elimina"
                        | "cancella"
                        | "verschieben"
                        | "sposta"
                )
            })
        {
            return Some(Task::Done(Err(tr(
                target.it,
                "Küche unverändert. Nur ein Modul pro Auftrag.",
                "Cucina invariata. Un modulo per richiesta.",
            )
            .into())));
        }
        // Keine freie Interpretation von Fabrikaten oder Dicken über den
        // Auftrag für Frontdekore. Auch mit dem KI-Agenten den exakten Katalog benutzen.
        let material = target.instruction.split_whitespace().any(|w| {
            matches!(
                w,
                "rahmen"
                    | "telaio"
                    | "boden"
                    | "fondo"
                    | "wisa"
                    | "wisa-birch"
                    | "garnica"
                    | "birkensperrholz"
                    | "multistrato"
            )
        });
        if astra && !material {
            return Some(Task::Agent(Box::new(target)));
        }
        Some(Task::Done(match Change::parse(&target.instruction) {
            Some(c) => target.apply(self, c),
            None => Err(tr(
                target.it,
                "Küche · Zum Beispiel „Küche im EG Modul drei vier Auszüge“.",
                "Cucina · Ad esempio «Cucina al piano terra modulo tre quattro cassetti».",
            )
            .into()),
        }))
    }
    pub(in crate::moebel) fn kitchen_local(&mut self, text: &str) -> Option<R<String>> {
        if let Task::Done(r) = self.kitchen_task(text, false)? {
            Some(r)
        } else {
            None
        }
    }
}
