//! BIM-16 · Testtreppen ohne Haus für 3D, Schnitt und Mengen.
use super::form::{Entwurf, Form};
use super::Stair;
use crate::kern::Pt;

/// Geschosshöhe der Testtreppen.
pub(crate) const HOEHE: f64 = 2.80;
/// Formen mit Knick, die 3D und Schnitt gesondert aufbauen.
pub(crate) const FORMEN: [Form; 4] = [Form::LPodest, Form::UPodest, Form::Viertel, Form::Halb];

/// Formtreppe mit 16 Steigungen à 17,5 cm und 28 cm Auftritt, Antritt im
/// Ursprung, erster Lauf nach +y, Wendung nach rechts.
pub(crate) fn treppe(f: Form) -> Stair {
    let n = 16;
    let e = Entwurf {
        start: Pt::new(0., 0.),
        richtung: Pt::new(0., 1.),
        breite: 1.0,
        treads: n - 1,
        auftritt: 0.63 - 2. * HOEHE / n as f64,
        nach_links: false,
        erster: None,
        auge: 0.10,
    };
    let (knicke, end) = e.anlegen(f).unwrap();
    let mut s = Stair {
        start: e.start,
        end,
        rises: n,
        width: 1.0,
        ..Stair::sample()
    };
    s.art.form = f;
    s.art.knicke = knicke;
    s.linie().pruefen(f).unwrap();
    s
}
/// Stufenhöhe des Auftritts `j` (oben).
pub(crate) fn oben(s: &Stair, j: usize) -> f64 {
    HOEHE * (j + 1) as f64 / s.rises as f64
}
/// Dieselbe Treppe um `d` verschoben.
pub(crate) fn verschoben(mut s: Stair, d: Pt) -> Stair {
    s.start = s.start + d;
    s.end = s.end + d;
    for k in &mut s.art.knicke {
        *k = *k + d;
    }
    s
}
