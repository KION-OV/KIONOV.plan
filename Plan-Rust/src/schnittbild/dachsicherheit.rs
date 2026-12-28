//! BIM-26: Wartungswege, Geländer, Schneefänge, Seile und Anschlagpunkte im
//! Gebäudeschnitt. Sie stehen auf der Dachhaut und überdecken keine Schicht.
use super::*;
use crate::dachsicherheit::Schnittzeichen;

const SICHERUNG: u32 = 0xc66210;
const FANG: u32 = 0x2c5c9e;

pub(super) fn zeichnen(b: &mut Bild, v: &Page, zeichen: &[Schnittzeichen]) {
    for z in zeichen {
        match *z {
            Schnittzeichen::Belag { x, z, dicke } => {
                let ecke = |i: usize, h: f64| [v.x(x[i]), v.y(z[i] + h)];
                b.poly(&[ecke(0, 0.), ecke(1, 0.), ecke(1, dicke), ecke(0, dicke)], SUB, INK, 0.5);
            }
            Schnittzeichen::Pfosten { x, z, fang } => {
                let farbe = if fang { FANG } else { SICHERUNG };
                let (x, unten, oben) = (v.x(x), v.y(z[0]), v.y(z[1]));
                b.line([x, unten], [x, oben], 1.4, farbe);
                for y in [oben, (oben + unten) * 0.5] {
                    b.circle([x, y], 1.6, farbe, farbe, 0.5);
                }
            }
            Schnittzeichen::Punkt { x, z } => {
                let (x, unten, oben) = (v.x(x), v.y(z[0]), v.y(z[1]));
                b.line([x, unten], [x, oben], 1.1, SICHERUNG);
                b.circle([x, oben], 2.2, WHITE, SICHERUNG, 1.);
            }
        }
    }
}
