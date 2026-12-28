//! BIM-25: Gefälledämmung im Gebäudeschnitt. Die Unterseite ist eben, die
//! Dämmung keilförmig, die Abdichtung folgt dem Gefälle. Ein geschnittener
//! Notüberlauf öffnet die Attika.
use super::dachschnitt::art;
use super::zellen::{Art, Zellen};
use super::*;
use crate::flachdach::{Schnittbild, Schnittlage};

pub(super) fn zeichnen(b: &mut Bild, z: &mut Zellen, v: &Page, s: &Schnittbild) {
    let umriss = |l: &Schnittlage| ([v.x(l.x0), v.x(l.x1)], l.oben.map(|h| v.y(h)), l.unten.map(|h| v.y(h)));
    let koerper: Vec<_> = s.koerper.iter().chain(&s.oeffnungen).map(umriss).collect();
    z.ausschneiden(&koerper);
    let lagen = s.lagen.iter().map(|l| (l, art(l.name)));
    for (l, art) in lagen.chain(s.oeffnungen.iter().map(|l| (l, Art::Luft))) {
        let ([x0, x1], oben, unten) = umriss(l);
        z.schraeg(b, x0, x1, oben, unten, art, None);
    }
}
