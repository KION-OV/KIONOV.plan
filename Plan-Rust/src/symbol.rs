//! Original plan and drafting symbols on a 20 × 20 point grid.
use eframe::egui::{pos2, Color32, Painter, Pos2, Shape, Stroke};

/// Paint a single toolbar glyph. The caller supplies the current control colour.
pub fn icon(p: &Painter, c: Pos2, name: &str, color: Color32) {
    let at = |x: f32, y: f32| pos2(c.x + x - 10.0, c.y + y - 10.0);
    let stroke = Stroke::new(1.55_f32, color);
    let fine = Stroke::new(1.15_f32, color);
    let edge = |x, y, u, v, s: Stroke| {
        p.line_segment([at(x, y), at(u, v)], s);
    };
    let line = |x, y, u, v| edge(x, y, u, v, stroke);
    let detail = |x, y, u, v| edge(x, y, u, v, fine);
    let path = |points: &[(f32, f32)], closed: bool, s: Stroke| {
        let points = points.iter().map(|&(x, y)| at(x, y)).collect();
        p.add(if closed {
            Shape::closed_line(points, s)
        } else {
            Shape::line(points, s)
        });
    };
    let open = |points: &[(f32, f32)]| path(points, false, stroke);
    let outline = |points: &[(f32, f32)]| path(points, true, stroke);
    let frame = |x, y, u, v| outline(&[(x, y), (u, y), (u, v), (x, v)]);
    let dot = |x, y, r| {
        p.circle_filled(at(x, y), r, color);
    };

    match name {
        "select" => outline(&[
            (3.0, 2.0),
            (17.2, 9.0),
            (11.2, 10.5),
            (15.1, 16.3),
            (12.3, 18.1),
            (8.4, 12.2),
            (5.0, 16.7),
        ]),
        "wall" => {
            // Section hatch belongs only to the material inside the L.
            outline(&[
                (2.5, 17.5),
                (2.5, 2.5),
                (17.5, 2.5),
                (17.5, 7.5),
                (7.5, 7.5),
                (7.5, 17.5),
            ]);
            for d in [0.0, 5.0, 10.0] {
                detail(2.5 + d, 7.5, 7.5 + d, 2.5);
            }
            for d in [5.0, 10.0] {
                detail(2.5, 7.5 + d, 7.5, 2.5 + d);
            }
        }
        "rect" => {
            open(&[(5.5, 4.0), (17.0, 4.0), (17.0, 13.5)]);
            open(&[(14.5, 16.0), (3.0, 16.0), (3.0, 6.5)]);
            frame(1.7, 2.7, 4.9, 5.9);
            frame(15.1, 14.1, 18.3, 17.3);
        }
        "line" => {
            line(5.1, 14.9, 14.9, 5.1);
            for (x, y) in [(3.7, 16.3), (16.3, 3.7)] {
                p.circle_stroke(at(x, y), 1.9, stroke);
            }
        }
        "circle" => {
            p.circle_stroke(c, 7.7, stroke);
            detail(10.0, 10.0, 15.4, 4.6);
            dot(10.0, 10.0, 1.35);
        }
        "door" => {
            // The arc and the leaf share their hinge at the left jamb.
            frame(1.5, 14.0, 4.5, 17.0);
            frame(15.5, 14.0, 18.5, 17.0);
            line(4.5, 14.0, 4.5, 3.0);
            let arc = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2 * i as f32 / 16.0;
                    at(4.5 + 11.0 * a.sin(), 14.0 - 11.0 * a.cos())
                })
                .collect();
            p.add(Shape::line(arc, fine));
            dot(4.5, 14.0, 1.05);
        }
        "window" => {
            frame(1.5, 5.5, 4.5, 14.5);
            frame(15.5, 5.5, 18.5, 14.5);
            for y in [7.0, 10.0, 13.0] {
                detail(4.5, y, 15.5, y);
            }
            line(10.0, 7.0, 10.0, 13.0);
        }
        "dim" => {
            for x in [3.7, 16.3] {
                detail(x, 4.0, x, 13.0);
                line(x - 2.3, 10.3, x + 2.3, 5.7);
            }
            detail(1.1, 8.0, 18.9, 8.0);
            line(3.7, 15.7, 16.3, 15.7);
        }
        "light" => {
            p.circle_stroke(c, 5.65, stroke);
            line(6.0, 6.0, 14.0, 14.0);
            line(6.0, 14.0, 14.0, 6.0);
            for (dx, dy) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
                detail(
                    10.0 + 7.0 * dx,
                    10.0 + 7.0 * dy,
                    10.0 + 9.0 * dx,
                    10.0 + 9.0 * dy,
                );
            }
        }
        "air" => {
            // Four-way ceiling diffuser.
            frame(2.5, 2.5, 17.5, 17.5);
            frame(7.5, 7.5, 12.5, 12.5);
            for dx in [-1.0, 1.0] {
                for dy in [-1.0, 1.0] {
                    detail(
                        10.0 + 2.5 * dx,
                        10.0 + 2.5 * dy,
                        10.0 + 7.5 * dx,
                        10.0 + 7.5 * dy,
                    );
                }
            }
        }
        "pan" => {
            line(1.7, 10.0, 18.3, 10.0);
            line(10.0, 1.7, 10.0, 18.3);
            for d in [-1.0, 1.0] {
                let tip = 10.0 + 8.3 * d;
                let base = 10.0 + 5.3 * d;
                open(&[(base, 7.0), (tip, 10.0), (base, 13.0)]);
                open(&[(7.0, base), (10.0, tip), (13.0, base)]);
            }
        }
        "fit" => {
            for dx in [-1.0, 1.0] {
                for dy in [-1.0, 1.0] {
                    let (x, y) = (10.0 + 7.5 * dx, 10.0 + 7.5 * dy);
                    open(&[(x - 5.0 * dx, y), (x, y), (x, y - 5.0 * dy)]);
                }
            }
            p.circle_stroke(c, 2.35, fine);
        }
        "undo" | "redo" => {
            let x = |v| if name == "redo" { 20.0 - v } else { v };
            open(&[(x(7.4), 3.0), (x(2.6), 7.8), (x(7.4), 12.6)]);
            open(&[
                (x(2.8), 7.8),
                (x(13.0), 7.8),
                (x(14.8), 8.15),
                (x(16.3), 9.15),
                (x(17.3), 10.65),
                (x(17.65), 12.4),
                (x(17.3), 14.15),
                (x(16.3), 15.65),
                (x(14.8), 16.65),
                (x(13.0), 17.0),
                (x(9.0), 17.0),
            ]);
        }
        "new" => {
            outline(&[
                (3.7, 1.8),
                (11.5, 1.8),
                (16.3, 6.6),
                (16.3, 18.2),
                (3.7, 18.2),
            ]);
            open(&[(11.5, 1.8), (11.5, 6.6), (16.3, 6.6)]);
            line(10.0, 9.2, 10.0, 15.2);
            line(7.0, 12.2, 13.0, 12.2);
        }
        "open" => {
            open(&[
                (1.7, 16.6),
                (1.7, 3.4),
                (7.6, 3.4),
                (9.6, 5.6),
                (16.5, 5.6),
                (16.5, 8.5),
            ]);
            outline(&[(1.7, 16.6), (4.0, 8.5), (18.5, 8.5), (16.2, 16.6)]);
        }
        "save" => {
            outline(&[
                (2.4, 2.4),
                (14.2, 2.4),
                (17.6, 5.8),
                (17.6, 17.6),
                (2.4, 17.6),
            ]);
            open(&[(6.0, 2.4), (6.0, 7.3), (13.2, 7.3), (13.2, 2.4)]);
            open(&[(6.0, 17.6), (6.0, 11.2), (14.0, 11.2), (14.0, 17.6)]);
        }
        "export" => {
            open(&[
                (8.6, 4.3),
                (2.6, 4.3),
                (2.6, 17.4),
                (15.7, 17.4),
                (15.7, 11.4),
            ]);
            line(8.7, 11.3, 17.4, 2.6);
            open(&[(10.9, 2.6), (17.4, 2.6), (17.4, 9.1)]);
        }
        "ai" => {
            outline(&[
                (8.5, 3.7),
                (9.9, 7.8),
                (11.7, 9.6),
                (15.8, 11.0),
                (11.7, 12.4),
                (9.9, 14.2),
                (8.5, 18.3),
                (7.1, 14.2),
                (5.3, 12.4),
                (1.2, 11.0),
                (5.3, 9.6),
                (7.1, 7.8),
            ]);
            line(15.6, 1.25, 15.6, 7.25);
            line(12.6, 4.25, 18.6, 4.25);
            dot(15.6, 16.6, 1.1);
        }
        "cube" => {
            outline(&[
                (10.0, 1.5),
                (17.5, 5.7),
                (17.5, 14.3),
                (10.0, 18.5),
                (2.5, 14.3),
                (2.5, 5.7),
            ]);
            open(&[(2.5, 5.7), (10.0, 10.0), (17.5, 5.7)]);
            line(10.0, 10.0, 10.0, 18.5);
        }
        "plan" => {
            frame(2.3, 2.3, 17.7, 17.7);
            line(11.0, 2.3, 11.0, 10.7);
            line(17.7, 10.0, 9.5, 10.0);
            line(2.3, 10.0, 5.8, 10.0);
            line(8.0, 13.6, 8.0, 17.7);
        }
        "trash" => {
            line(1.9, 5.0, 18.1, 5.0);
            open(&[(7.0, 5.0), (7.0, 2.0), (13.0, 2.0), (13.0, 5.0)]);
            open(&[(4.0, 5.0), (5.0, 18.0), (15.0, 18.0), (16.0, 5.0)]);
            detail(8.0, 8.2, 8.3, 14.9);
            detail(12.0, 8.2, 11.7, 14.9);
        }
        "copy" => {
            frame(6.8, 6.8, 17.8, 17.8);
            open(&[
                (4.6, 13.2),
                (2.2, 13.2),
                (2.2, 2.2),
                (13.2, 2.2),
                (13.2, 4.6),
            ]);
        }
        "check" => open(&[(2.3, 10.2), (7.2, 15.1), (17.7, 4.6)]),
        "close" => {
            line(4.0, 4.0, 16.0, 16.0);
            line(4.0, 16.0, 16.0, 4.0);
        }
        "plus" | "minus" => {
            line(3.0, 10.0, 17.0, 10.0);
            if name == "plus" {
                line(10.0, 3.0, 10.0, 17.0);
            }
        }
        _ => {}
    }
}
