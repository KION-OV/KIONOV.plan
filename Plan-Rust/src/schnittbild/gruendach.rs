//! BIM-23: Begrünung und Kiesstreifen im Gebäudeschnitt. Die Schichten liegen
//! als geneigte Zellen auf der Dachhaut und folgen damit denselben
//! Linienregeln wie der Dachaufbau.
use super::zellen::{Art, Zellen};
use super::*;
use crate::gruendach::Schnittlage;

fn art(name: &str) -> Art {
    match name {
        "Substrat" => Art::Substrat,
        "Kies" => Art::Kies,
        "Schubschwelle" => Art::Holz,
        "Randprofil" => Art::Deckung,
        "Schutzlage" | "Wurzelschutzbahn" => Art::Abdichtung,
        // Dränschicht und Retentionslage.
        _ => Art::Luft,
    }
}
pub(super) fn zeichnen(b: &mut Bild, z: &mut Zellen, v: &Page, lagen: &[Schnittlage]) {
    for l in lagen {
        let unten = l.unten.map(|h| v.y(h));
        let oben = l.unten.map(|h| v.y(h + l.dicke));
        z.schraeg(b, v.x(l.x0), v.x(l.x1), oben, unten, art(l.name), None);
    }
}
