//! Ergänzende Palettensymbole im selben 20 × 20-Raster wie `symbol.rs`.
//! Vorhandene Zeichen werden dort gezeichnet und nicht verdoppelt.
use eframe::egui::{pos2, Color32, Painter, Pos2, Shape, Stroke};

pub(super) fn zeichnen(p: &Painter, c: Pos2, name: &str, farbe: Color32) {
    let at = |x: f32, y: f32| pos2(c.x + x - 10., c.y + y - 10.);
    let strich = Stroke::new(1.55_f32, farbe);
    let fein = Stroke::new(1.15_f32, farbe);
    let linie = |pts: &[(f32, f32)], s: Stroke| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    match name {
        // Platte im Schnitt mit Schraffur.
        "slab" => {
            linie(&[(2., 7.), (18., 7.), (18., 12.), (2., 12.), (2., 7.)], strich);
            for x in [5., 9., 13.] {
                linie(&[(x, 12.), (x + 4., 7.)], fein);
            }
            linie(&[(4., 12.), (4., 17.)], fein);
            linie(&[(16., 12.), (16., 17.)], fein);
        }
        // Satteldach über der Traufe.
        "roof" => {
            linie(&[(1.5, 11.), (10., 3.5), (18.5, 11.)], strich);
            linie(&[(4.5, 9.5), (4.5, 17.), (15.5, 17.), (15.5, 9.5)], fein);
        }
        // Treppenlauf in der Ansicht.
        "stair" => {
            linie(
                &[(2., 17.), (2., 14.), (6., 14.), (6., 10.), (10., 10.), (10., 6.), (14., 6.), (14., 2.5), (18., 2.5)],
                strich,
            );
            linie(&[(2., 17.), (18., 17.)], fein);
        }
        // Stütze im Grundriss: Quadrat mit Diagonalen.
        "column" => {
            linie(&[(5., 5.), (15., 5.), (15., 15.), (5., 15.), (5., 5.)], strich);
            linie(&[(5., 5.), (15., 15.)], fein);
            linie(&[(15., 5.), (5., 15.)], fein);
        }
        // BIM-33 · Achsraster: zwei Achsen je Richtung mit Blasen.
        "axes" => {
            for x in [8., 15.] {
                linie(&[(x, 5.), (x, 18.)], fein);
                p.circle_stroke(at(x, 3.), 2., fein);
            }
            for y in [9., 15.] {
                linie(&[(5., y), (18., y)], fein);
                p.circle_stroke(at(3., y), 2., fein);
            }
        }
        // BIM-11 · Luftraum: Deckenöffnung mit Diagonalkreuz und Höhensprung.
        "void" => {
            linie(&[(3., 3.), (17., 3.), (17., 13.), (3., 13.), (3., 3.)], strich);
            linie(&[(3., 3.), (17., 13.)], fein);
            linie(&[(17., 3.), (3., 13.)], fein);
            linie(&[(3., 17.), (9., 17.), (9., 15.5), (17., 15.5)], fein);
        }
        "text" => {
            linie(&[(4., 4.), (16., 4.)], strich);
            linie(&[(10., 4.), (10., 17.)], strich);
            linie(&[(7.5, 17.), (12.5, 17.)], fein);
        }
        // Schnittlinie mit Blickrichtungspfeilen.
        "section" => {
            linie(&[(10., 2.), (10., 18.)], Stroke::new(1.15_f32, farbe));
            linie(&[(4., 2.), (10., 2.)], strich);
            linie(&[(10., 18.), (16., 18.)], strich);
            linie(&[(6., 5.), (4., 2.), (6., -0.5)], fein);
            linie(&[(14., 20.5), (16., 18.), (14., 15.5)], fein);
        }
        _ => crate::symbol::icon(p, c, name, farbe),
    }
}
