//! Freie Kurvenzüge und geprüfte Profile mit dauerhaftem Geschossbezug.
//! Die geometrische Wandprüfung bleibt beim Bauteil. Dieses Werkzeug
//! erzeugt zunächst Konstruktionsgeometrie auf der Geschossebene.
use crate::{app::Plan, detail::Book};
use geometriekern::{Bounds, Curve, Edge, Index, Issue, Path, Point, Problem, Profile, Properties};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod auftrag;
pub(crate) mod ausformprobe;
mod dialog;
pub(crate) mod export;
mod fang;
#[cfg(test)]
mod fangtest;
mod mass;
mod modell;
pub(crate) mod praxis;
mod probe;
mod skizze;
#[cfg(test)]
mod tests;
mod zeichnung;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
pub(crate) use modell::Receipt as ProfileChange;
pub(crate) use modell::{Drawing, Registry};
pub(crate) use probe::{run, screen};
pub(crate) use zeichnung::overlay;
type R<T> = Result<T, String>;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn decimal(x: f64, n: usize) -> String {
    let mut s = format!("{x:.n$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into()
    }
    s.replace('.', ",")
}
fn mm(x: f64) -> String {
    decimal(x * 1000., 3)
}
fn xy(a: Point) -> String {
    format!("{} / {}", mm(a.x), mm(a.y))
}
fn number(v: &str) -> R<f64> {
    mass::length(v)
}
fn ring_name(i: usize) -> String {
    if i == 0 {
        "Außenrand".into()
    } else {
        format!("Öffnung {i}")
    }
}
fn label(i: Index) -> String {
    format!("{} · Kante {}", ring_name(i.ring), i.edge + 1)
}
pub(crate) fn cause(issue: Issue) -> String {
    let problem = match issue.why {
        Problem::Empty => "Zuerst einen Startpunkt und die erste Kante setzen.",
        Problem::Open => {
            "Die Kontur ist offen. Zum Anfang weiterzeichnen oder mit einer Linie schließen."
        }
        Problem::Coordinate => "Punkt außerhalb des zulässigen Zeichenbereichs.",
        Problem::TooShort => "Die Kante ist zu kurz. Endpunkt versetzen.",
        Problem::Arc => "Kreisbogen braucht drei verschiedene Punkte außerhalb einer Geraden.",
        Problem::Cusp => "Richtungswechsel läuft zurück. Anschluss oder Splinegriff prüfen.",
        Problem::Touch => "Zwei Ränder berühren sich oder liegen weniger als 0,001 mm auseinander.",
        Problem::Crossing => "Kanten schneiden sich. Die Kontur muss sich ohne Kreuzung schließen.",
        Problem::Unresolved => {
            "Der Abstand ist numerisch nicht sicher prüfbar. Die Kanten weiter trennen."
        }
        Problem::Degenerate => "Geschlossene Kontur ohne ausreichende Fläche.",
        Problem::Outside => "Die Öffnung liegt außerhalb des Profils.",
        Problem::Nested => "Eine Öffnung liegt in einer anderen. Inseln separat zeichnen.",
        Problem::Budget => "Profil zu umfangreich für die Prüfung. Abschnitte getrennt prüfen.",
    };
    match (issue.at, issue.other) {
        (Some(a), Some(b)) if a != b => format!("{} und {}. {problem}", label(a), label(b)),
        (Some(a), _) => format!("{}. {problem}", label(a)),
        _ => problem.into(),
    }
}
#[derive(Clone, Debug)]
enum Measure {
    Trace(geometriekern::Trace),
    Region(Properties),
}
impl Measure {
    fn area(&self) -> Option<f64> {
        match self {
            Self::Trace(_) => None,
            Self::Region(p) => Some(p.area),
        }
    }
    fn bounds(&self) -> Bounds {
        match self {
            Self::Trace(t) => t.bounds,
            Self::Region(p) => p.bounds,
        }
    }
    fn summary(&self) -> String {
        match self {
            Self::Trace(t) => format!("Kurvenzug  ·  {} m", decimal(t.length, 4)),
            Self::Region(r) => format!(
                "{} m² netto  ·  {} m Rand",
                decimal(r.area, 5),
                decimal(r.length, 4)
            ),
        }
    }
}
fn inspect(g: &Profile) -> Result<Measure, Issue> {
    if !g.outside.closed() && g.holes.is_empty() {
        g.outside.trace().map(Measure::Trace)
    } else {
        g.measure().map(Measure::Region)
    }
}
pub(crate) fn niche() -> Profile {
    let mut path = Path::new(p(0., 0.));
    path.edges = vec![
        Edge::line(p(6., 0.)),
        Edge::line(p(6., 2.)),
        Edge::arc(p(7., 3.), p(6., 4.)),
        Edge::line(p(6., 5.)),
        Edge::line(p(4., 5.)),
        Edge::cubic(p(10. / 3., 6.), p(8. / 3., 6.), p(2., 5.)),
        Edge::line(p(2., 4.4)),
        Edge::line(p(1., 4.4)),
        Edge::line(p(1., 5.)),
        Edge::line(p(0., 5.)),
        Edge::line(p(0., 0.)),
    ];
    Profile {
        outside: path,
        holes: vec![Path::circle(p(2., 2.), 0.65).unwrap()],
    }
}
