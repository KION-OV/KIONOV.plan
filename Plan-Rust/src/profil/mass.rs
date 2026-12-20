//! Explizite Maßangaben ohne Rückgriff auf Anzeige- oder Fangrundung.
use super::*;
use geometriekern::konstruktion::Frame;
pub(super) const EXAMPLE: &str =
    "Anbau 4,25 m × 280 cm ab X 200 mm Y 3800 mm bei 17,5 Grad UK 1120 mm";
const HOW:&str="Maße mit Einheit eintragen. Beispiel „Anbau 4,25 m × 280 cm ab X 200 mm Y 3800 mm bei 17,5 Grad UK 1120 mm“.";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
    Absolute,
    Relative,
    Polar,
}
impl Mode {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Absolute => "X und Y",
            Self::Relative => "Versatz",
            Self::Polar => "Länge / Winkel",
        }
    }
    pub fn labels(self) -> [&'static str; 2] {
        match self {
            Self::Absolute => ["X", "Y"],
            Self::Relative => ["ΔX", "ΔY"],
            Self::Polar => ["L", "°"],
        }
    }
}
fn parse(s: &str, angle: bool) -> R<f64> {
    let q = s
        .trim()
        .to_ascii_lowercase()
        .replace('−', "-")
        .replace(',', ".");
    if q.is_empty() || q.len() > 48 {
        return Err("Ein vollständiges Maß eingeben.".into());
    }
    let n = q
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.')))
        .unwrap_or(q.len());
    let (num, u) = q.split_at(n);
    let x = num
        .parse::<f64>()
        .map_err(|_| "Dezimalzahl mit Komma oder Punkt eintragen.")?;
    let v = if angle {
        match u.trim() {
            "" | "°" | "grad" | "gradi" | "deg" => x.to_radians(),
            "gon" => x * std::f64::consts::PI / 200.,
            "rad" => x,
            _ => return Err("Winkel in °, gon oder rad angeben.".into()),
        }
    } else {
        match u.trim() {
            "" | "mm" | "millimeter" | "millimetri" => x / 1000.,
            "cm" | "zentimeter" | "centimetri" => x / 100.,
            "m" | "meter" | "metri" => x,
            _ => return Err("Längen in mm, cm oder m angeben.".into()),
        }
    };
    if !v.is_finite()
        || v.abs()
            > if angle {
                std::f64::consts::TAU * 1e4
            } else {
                geometriekern::LIMIT
            }
    {
        return Err("Wert außerhalb des Zeichenbereichs.".into());
    }
    Ok(v)
}
pub(super) fn length(s: &str) -> R<f64> {
    parse(s, false)
}
pub(super) fn angle(s: &str) -> R<f64> {
    parse(s, true)
}
pub(super) fn height(z: f64) -> R<f64> {
    if z.is_finite() && z.abs() <= 10000. {
        Ok(z)
    } else {
        Err("Bezugshöhe zwischen −10.000 und +10.000 m angeben.".into())
    }
}
pub(super) fn point(axis: Frame, mode: Mode, values: [&str; 2]) -> R<Point> {
    let x = length(values[0])?;
    let y = parse(values[1], mode == Mode::Polar)?;
    match mode {
        Mode::Absolute => Ok(p(x, y)),
        Mode::Relative => axis.place(p(x, y)).map_err(cause),
        Mode::Polar => axis.polar(x, y).map_err(cause),
    }
}
pub(super) fn describe(axis: Frame, mode: Mode, target: Point) -> [String; 2] {
    let d = axis.parameters(target);
    match mode {
        Mode::Absolute => [mm(target.x), mm(target.y)],
        Mode::Relative => [mm(d.x), mm(d.y)],
        Mode::Polar => [mm(d.length()), decimal(d.y.atan2(d.x).to_degrees(), 5)],
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placement {
    pub radians: f64,
    pub z: f64,
}
pub(super) fn project(base: Point, x: f64, y: f64, pose: Placement) -> R<Profile> {
    height(pose.z)?;
    if !pose.radians.is_finite() || pose.radians.abs() > std::f64::consts::TAU * 1e4 {
        return Err("Winkel ungültig.".into());
    }
    let frame = Frame::new(base, Point::polar(pose.radians)).map_err(cause)?;
    let points = [
        base,
        frame.place(p(x, 0.)).map_err(cause)?,
        frame.place(p(x, y)).map_err(cause)?,
        frame.place(p(0., y)).map_err(cause)?,
    ];
    let g = Profile::new(Path::polygon(&points).map_err(cause)?);
    g.measure().map_err(cause)?;
    Ok(g)
}
pub(super) fn detected(s: &str) -> bool {
    matches!(
        s.split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase()
            .as_str(),
        "anbau" | "ampliamento"
    )
}
pub(super) fn order(s: &str) -> R<auftrag::Recipe> {
    let words = auftrag::tokens(&s.replace('°', " grad "))?;
    let mut list = words.iter().map(String::as_str);
    if !matches!(list.next(), Some("anbau" | "ampliamento")) {
        return Err(HOW.into());
    }
    fn value<'a>(list: &mut impl Iterator<Item = &'a str>, angle: bool) -> R<f64> {
        let n = list.next().ok_or(HOW)?;
        let u = list.next().ok_or(HOW)?;
        parse(&format!("{n} {u}"), angle)
    }
    let width = value(&mut list, false)?;
    if list.next() != Some("x") {
        return Err(HOW.into());
    }
    let depth = value(&mut list, false)?;
    if !matches!(list.next(), Some("ab" | "da")) || list.next() != Some("x") {
        return Err(HOW.into());
    }
    let x = value(&mut list, false)?;
    if list.next() != Some("y") {
        return Err(HOW.into());
    }
    let y = value(&mut list, false)?;
    if !matches!(list.next(), Some("bei" | "a")) {
        return Err(HOW.into());
    }
    let turn = value(&mut list, true)?;
    if !matches!(list.next(), Some("uk" | "quota")) {
        return Err(HOW.into());
    }
    let z = height(value(&mut list, false)?)?;
    if list.next().is_some() {
        return Err(HOW.into());
    }
    Ok(auftrag::Recipe {
        breite: width * 1000.,
        tiefe: depth * 1000.,
        start_x: x * 1000.,
        start_y: y * 1000.,
        durchmesser: 0.,
        mitte_x: 0.,
        mitte_y: 0.,
        placement: Some(Placement { radians: turn, z }),
    })
}
