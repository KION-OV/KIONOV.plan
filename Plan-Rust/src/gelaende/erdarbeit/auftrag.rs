//! Der lokale Auftrag bestimmt die Bezugshöhe so, dass sich geometrisch
//! Abtrag und Auftrag ausgleichen. Eine Verdichtung wird nicht unterstellt.
use super::*;
pub(super) const EXAMPLE: &str = "Plane Gelände mit gleicher Erdmenge, X 2 Prozent, Y -1 Prozent";
pub(crate) fn recognizes(s: &str) -> bool {
    let v = s.trim().to_lowercase();
    [
        "plane gelände",
        "planum ",
        "gleiche erdmengen",
        "pianifica terreno",
        "compensa sterri",
    ]
    .iter()
    .any(|a| v == a.trim() || v.starts_with(&format!("{} ", a.trim())))
}
fn tokens(s: &str) -> R<Vec<String>> {
    if s.len() > 720 || s.chars().any(|x| x.is_control() && !x.is_whitespace()) {
        return Err("Einen kurzen Geländeauftrag eingeben.".into());
    }
    let v = s
        .trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .replace('−', "-")
        .replace("%", " % ")
        .replace([';', ':'], " ");
    Ok(v.split_whitespace()
        .map(|x| x.trim_end_matches(',').to_owned())
        .filter(|x| !x.is_empty())
        .collect())
}
fn intent(text: &str, initial: Grade) -> R<(Grade, bool)> {
    let t = tokens(text)?;
    let e =
        "Zielhöhe in Metern oder gleiche Erdmengen und beide Neigungen X und Y in Prozent angeben.";
    let mut cursor = 0;
    let mut eat = |phrase: &str| {
        let a = phrase.split_whitespace().collect::<Vec<_>>();
        if t[cursor..]
            .iter()
            .take(a.len())
            .map(String::as_str)
            .eq(a.iter().copied())
        {
            cursor += a.len();
            true
        } else {
            false
        }
    };
    let balance = if eat("plane gelände mit gleicher erdmenge")
        || eat("plane gelände mit gleichen erdmengen")
        || eat("gleiche erdmengen")
        || eat("compensa sterri e riporti")
        || eat("pianifica terreno in pareggio")
    {
        true
    } else if eat("plane gelände auf") || eat("planum auf") || eat("pianifica terreno a") {
        false
    } else {
        return Err(e.into());
    };
    let mut request = initial;
    let mut parts = t[cursor..].iter().map(String::as_str).peekable();
    let measure = |s: Option<&str>| s.ok_or_else(|| e.to_string()).and_then(bilanz::number);
    if !balance {
        request.z = measure(parts.next())?;
        if !matches!(parts.next(), Some("m" | "meter" | "metri")) {
            return Err(e.into());
        }
    }
    let mut used = [false; 2];
    for _ in 0..2 {
        if matches!(parts.peek(), Some(&"mit" | &"und" | &"con" | &"e")) {
            parts.next();
        }
        let i = match parts.next() {
            Some("x") => 0,
            Some("y") => 1,
            _ => return Err(e.into()),
        };
        if used[i] {
            return Err("X und Y jeweils einmal angeben.".into());
        }
        used[i] = true;
        let sign = if matches!(parts.peek(), Some(&"minus" | &"meno")) {
            parts.next();
            -1.
        } else {
            1.
        };
        let v = measure(parts.next())? * sign;
        if !matches!(parts.next(), Some("prozent" | "%" | "percento")) {
            return Err(e.into());
        }
        if i == 0 {
            request.sx = v
        } else {
            request.sy = v
        }
    }
    if parts.next().is_some() {
        return Err("Zusätzliche Anweisung unklar. Nur das Planum angeben.".into());
    }
    Ok((request, balance))
}
fn solve(land: &Terrain, mut request: Grade, balance: bool) -> R<Grade> {
    let c = Calculation::build(land, &Target::Plane(request))?;
    if balance {
        let b = c.result.totals;
        // I(z) = Integral(Bestand - z - Gefälle) = I(z0) - A (z-z0).
        request.z += b.surplus / b.common;
        let t = Calculation::build(land, &Target::Plane(request))?
            .result
            .totals;
        if t.surplus.abs() > 2e-8 * t.common.max(1.) || bilanz::partial(t) {
            return Err("Ausgleich nicht eindeutig. Bezugspunkt und Gelände prüfen.".into());
        }
    }
    Ok(request)
}
impl Trace {
    pub(super) fn create(t: &Terrain, initial: Grade, s: &str) -> R<Self> {
        initial.valid()?;
        let task = s.trim().to_owned();
        let (input, balance) = intent(&task, initial)?;
        let request = solve(t, input, balance)?;
        Ok(Self {
            task,
            initial,
            request,
            balance,
        })
    }
    pub(super) fn verify(&self, t: &Terrain) -> R<()> {
        let d = Self::create(t, self.initial, &self.task)?;
        if self.balance != d.balance
            || self.request.sx != d.request.sx
            || self.request.sy != d.request.sy
            || self.request.x != d.request.x
            || self.request.y != d.request.y
            || !self.request.z.is_finite()
            || (self.request.z - d.request.z).abs() > 1e-8
        {
            return Err("Die Auftragshöhe lässt sich nicht nachvollziehen.".into());
        }
        Ok(())
    }
}
