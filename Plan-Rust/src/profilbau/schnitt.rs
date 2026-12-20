//! Eine Verknüpfung erhält die Modellkörper und alle Konstruktionsmaße.
//! Das sichtbare Ergebnis wird aus den ursprünglichen Flächen berechnet.
use super::{modell::level_z, *};
use geometriekern::koerper::{Face as Triangle, Position};
use geometriekern::verschneiden::{
    Boundary, EdgeKey, Error as Fault, Operand, Operation, Section, Segment, Source, Surface,
};
use std::collections::BTreeSet;
mod darstellung;
mod dialog;
mod eingabe;
mod export;
mod modell;
mod probe;
#[cfg(test)]
mod tests;
pub(crate) use dialog::Editor;
pub(crate) use eingabe::recognizes;
pub(crate) use modell::{Link, Registry};
use modell::{Outcome, Receipt, Reference, ResultSet, Seed};
pub(crate) use probe::{house_view, run, screen};
fn caption(op: Operation) -> &'static str {
    match op {
        Operation::Difference => "Abziehen",
        Operation::Union => "Vereinigen",
        Operation::Intersection => "Schnittmenge",
    }
}
fn problem(e: Fault) -> String {
    match e{
        Fault::Input(e)=>explain(e),
        Fault::Curved=>"Der Querschnitt enthält Bögen oder Splines. Die Verschneidung unterstützt derzeit gerade Profilkanten.".into(),
        Fault::Motion=>"Eine gerade oder schräg versetzte Extrusion wählen. Gedrehte und geführte Formen bleiben eigenständig.".into(),
        Fault::Complexity=>"Die Zerlegung ist zu umfangreich. Komplexe Ränder in kürzere Abschnitte gliedern.".into(),
        Fault::Coincidence=>"Die Flächen sind numerisch nicht sicher trennbar. Bitte die Lage der Kanten prüfen.".into(),
        Fault::Open=>"Die Schnittflächen lassen sich nicht dicht verbinden. Keine Übernahme möglich.".into(),
        Fault::Inverted=>"Die Materialseite oder das Volumen ist widersprüchlich. Keine Übernahme möglich.".into(),
        Fault::Section=>"Der Querschnitt lässt sich hier nicht schließen. Bitte die Schnittebene verschieben.".into(),
    }
}
fn source_label(s: Source) -> String {
    let title = if s.tool { "Werkzeug" } else { "Ziel" };
    let kind = match s.surface {
        Surface::Bottom => "Unterseite".to_string(),
        Surface::Top => "Oberseite".to_string(),
        Surface::Edge { ring: 0, edge } => format!("Rand {}", edge + 1),
        Surface::Edge { ring, edge } => format!("Loch {ring} · Rand {}", edge + 1),
    };
    format!("{title} · {kind}")
}
fn edge_name(k: EdgeKey) -> String {
    let [a, b] = k.pair;
    let suffix = if k.piece == 0 {
        String::new()
    } else {
        format!(" · Teil {}", k.piece + 1)
    };
    format!("{} × {}{suffix}", source_label(a), source_label(b))
}
fn length(q: &Segment) -> f64 {
    (0..3)
        .map(|k| (q.end[k] - q.start[k]).powi(2))
        .sum::<f64>()
        .sqrt()
}
fn vector(q: Position) -> String {
    format!("{} / {} / {} m", f(q[0], 5), f(q[1], 5), f(q[2], 5))
}
fn part<'a>(b: &'a Book, id: &str) -> R<&'a Body> {
    b.solids.0.get(id).ok_or_else(|| {
        "Der gewählte Profilkörper fehlt. Bitte die Verknüpfung zuerst lösen.".into()
    })
}
fn place<'a>(b: &'a Book, id: &str) -> R<(usize, Operand<'a>)> {
    let obj = part(b, id)?;
    let q = obj.source(&b.sketches)?;
    let (i, z) = level_z(b, q)?;
    Ok((
        i,
        Operand {
            drawing: &q.shape,
            form: Form {
                base: z + obj.form.base,
                motion: obj.form.motion,
            },
        },
    ))
}
fn operand_volume(q: Operand<'_>) -> R<f64> {
    let s = GeometryKernel::construct(q.drawing, q.form, None).map_err(explain)?;
    Ok(s.quantities.volume)
}
