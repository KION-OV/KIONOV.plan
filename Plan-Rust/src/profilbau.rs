//! Parametrische Profilkörper. Dauerhaft bleiben die Referenzen und Maße.
//! Vorschau und Export erzeugen ihre Netze getrennt aus derselben Geometrie.
use crate::{
    app::Plan,
    baukoerper::{uid, Face},
    detail::Book,
    kern::Pt,
    profil::Drawing,
};
use geometriekern::koerper::{Error, Form, Motion, Quantities, Side, Skin, Solid};
use geometriekern::{Edge, GeometryKernel, Path, Point, Profile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod auftrag;
mod ausgabe;
pub(crate) mod darstellung;
mod dialog;
mod modell;
mod probe;
pub(crate) mod schnitt;
#[cfg(test)]
mod tests;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
pub(crate) use modell::{Body, Purpose, Registry};
pub(crate) use probe::{dimensioned_example, run, screen, terrace_for_edit};
type R<T> = Result<T, String>;
fn f(v: f64, k: usize) -> String {
    let mut t = format!("{v:.k$}");
    if k > 0 {
        while t.ends_with('0') {
            t.pop();
        }
        if t.ends_with('.') {
            t.pop();
        }
    }
    if t == "-0" {
        return "0".into();
    }
    t.replace('.', ",")
}
fn meter(v: f64) -> String {
    format!("{} m", f(v, 5))
}
fn area(v: f64) -> String {
    format!("{} m²", f(v, 6))
}
fn mass(v: f64) -> String {
    format!("{} m³", f(v, 6))
}
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn label(m: Motion) -> &'static str {
    match m {
        Motion::Extrude { .. } => "Extrusion",
        Motion::Revolve { .. } => "Drehung",
        Motion::Sweep { .. } => "Profilführung",
    }
}
fn dimensions(form: Form) -> String {
    let z = meter(form.base);
    match form.motion {
        Motion::Extrude { height, offset } => format!(
            "Höhe {} · seitlich X {} / Y {} · UK {z}",
            meter(height),
            meter(offset.x),
            meter(offset.y)
        ),
        Motion::Revolve {
            axis,
            inner,
            start,
            angle,
        } => format!(
            "Achse {} / {} · innen {} · Start {}° · Bogen {}° · UK {z}",
            meter(axis.x),
            meter(axis.y),
            meter(inner),
            f(start.to_degrees(), 5),
            f(angle.to_degrees(), 5)
        ),
        Motion::Sweep { offset } => format!("Versatz {} · UK {z}", meter(offset)),
    }
}
pub(crate) fn explain(e: Error) -> String {
    match e{
 Error::Profile(s)=>format!("Profil prüfen. {}",crate::profil::cause(s)),
 Error::Parameters=>"Die Maße liegen außerhalb des gültigen Bereichs. Höhe und Weg müssen positiv sein. Den Drehwinkel zwischen −360° und 360° wählen.".into(),
 Error::Axis=>"Einen positiven Innenradius und eine gültige Achse verwenden. Das Profil muss außerhalb der Achse liegen.".into(),
 Error::MissingRail=>"Für eine Führung braucht es einen offenen Leitweg aus Linien und Kreisbögen.".into(),
 Error::ExtraRail=>"Nur die Profilführung verwendet einen Leitweg.".into(),
 Error::ClosedRail=>"Der Leitweg muss offen sein.".into(),
 Error::CurvedRail(i)=>format!("Kante {} im Leitweg ersetzen. Hier sind Linien und Kreisbögen möglich.",i+1),
 Error::Corner(i)=>format!("Vor Kante {} fehlt ein tangentialer Anschluss. Den Übergang abrunden.",i+1),
 Error::InsideBend(i)=>format!("Im Bogen {} reicht der Innenradius für diesen Querschnitt und Versatz nicht aus.",i+1),
 Error::Crossing(_)=>"Das Profil würde sich entlang der Führung überschneiden. Breite und Lage des Wegs prüfen.".into(),
 Error::Limit=>"Für die gewählte Auflösung entsteht eine zu umfangreiche Oberfläche. Auflösung oder Querschnitt anpassen.".into(),
 Error::Empty=>"Ein vollständiges Profil und einen Weg mit Länge angeben.".into(),
 Error::Section=>"Schnitt an dieser Stelle nicht eindeutig. Lage geringfügig ändern und das Profil prüfen.".into(),
 Error::Tessellation=>"Die Oberfläche konnte nicht geschlossen werden. Feinere Auflösung wählen oder die Kontur prüfen.".into(),
 }
}
