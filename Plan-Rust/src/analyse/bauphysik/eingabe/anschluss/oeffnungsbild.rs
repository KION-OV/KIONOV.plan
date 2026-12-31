//! Ansicht einer Öffnung in der Wandebene. Die vier Linien stammen direkt
//! aus dem Anschlussverzeichnis der Variante. Ein auf mehrere Räume verteiltes
//! Fenster hat darin nur einen Umfang. Eine Laibung gehört ggf. nur einem Raum.
use super::{Case, Kind, Lang, Line};
use crate::app::{EDGE, INK, PAPER, SOFT, SUB, TEAL, WHITE};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui};

const GENAU: f64 = 1e-6;

/// Reihenfolge im Uhrzeigersinn ab der oberen Kante. Die Blickrichtung
/// folgt der Achse im Fachmodell. "Links" ist immer links in dieser Ansicht.
struct Umriss {
    kanten: [usize; 4],
    breite: f64,
    hoehe: f64,
    unten: f64,
    tuer: bool,
}

fn gleich(a: [f64; 3], b: [f64; 3]) -> bool {
    a.into_iter().zip(b).all(|(p, q)| (p - q).abs() <= GENAU)
}

fn einzelner(mut it: impl Iterator<Item = usize>) -> Option<usize> {
    let v = it.next()?;
    it.next().is_none().then_some(v)
}

impl Umriss {
    fn neu(c: &Case, zeilen: &[Line], index: usize) -> Option<Self> {
        let w = zeilen.get(index)?;
        let tuer = match w.kind {
            Kind::DoorHead | Kind::DoorJamb | Kind::Threshold => true,
            Kind::Head | Kind::Jamb | Kind::Sill => false,
            _ => return None,
        };
        if w.parts.is_empty() {
            return None;
        }
        let teile = zeilen
            .iter()
            .enumerate()
            .filter(|(_, l)| l.floor == w.floor && l.parts == w.parts);
        let art = if tuer { Kind::DoorHead } else { Kind::Head };
        let oben = einzelner(
            teile
                .clone()
                .filter_map(|(i, l)| (l.kind == art).then_some(i)),
        )?;
        let sturz = &zeilen[oben];
        let (a, b) = if (sturz.a[0], sturz.a[1]) <= (sturz.b[0], sturz.b[1]) {
            (sturz.a, sturz.b)
        } else {
            (sturz.b, sturz.a)
        };
        let breite = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !breite.is_finite() || breite < GENAU || (a[2] - b[2]).abs() > GENAU {
            return None;
        }
        let zone = |j: usize| {
            c.model
                .zones
                .get(j)
                .filter(|r| r.floor == w.floor)
                .map(|r| r.z)
        };
        let boden = zone(*sturz.zones.first()?)?;
        let art = if tuer { Kind::Threshold } else { Kind::Sill };
        let sohle = einzelner(
            teile
                .clone()
                .filter_map(|(i, l)| (l.kind == art).then_some(i)),
        )?;
        let z = zeilen[sohle].a[2];
        let unten = z - boden;
        let hoehe = a[2] - z;
        if !unten.is_finite() || !hoehe.is_finite() || unten < -GENAU || hoehe < GENAU {
            return None;
        }
        let fuss = |p: [f64; 3]| [p[0], p[1], z];
        let passt = |l: &Line, p, q, laenge: f64| {
            (l.metres - laenge).abs() <= GENAU
                && ((gleich(l.a, p) && gleich(l.b, q)) || (gleich(l.a, q) && gleich(l.b, p)))
                && !l.zones.is_empty()
                && l.zones
                    .iter()
                    .all(|&j| zone(j).is_some_and(|h| (h - boden).abs() <= GENAU))
        };
        if !passt(sturz, a, b, breite) || !passt(&zeilen[sohle], fuss(a), fuss(b), breite) {
            return None;
        }
        let seite = if tuer { Kind::DoorJamb } else { Kind::Jamb };
        let pfosten =
            |p| {
                einzelner(teile.clone().filter_map(|(i, l)| {
                    (l.kind == seite && passt(l, p, fuss(p), hoehe)).then_some(i)
                }))
            };
        let kanten = [oben, pfosten(b)?, sohle, pfosten(a)?];
        if !kanten.contains(&index) {
            return None;
        }
        Some(Self {
            kanten,
            breite,
            hoehe,
            unten: unten.max(0.),
            tuer,
        })
    }

    fn zeile(&self, sp: Lang, n: usize) -> &'static str {
        match (n, self.tuer) {
            (0, true) => sp.t("Türsturz", "Architrave della porta"),
            (0, false) => sp.t("Fenstersturz", "Architrave della finestra"),
            (1, _) => sp.t("Laibung rechts", "Spalletta destra"),
            (2, true) => sp.t("Schwelle", "Soglia"),
            (2, false) => sp.t("Fensterbank", "Davanzale"),
            _ => sp.t("Laibung links", "Spalletta sinistra"),
        }
    }

    fn zeichnen(&self, r: Rect) -> Rect {
        let s = ((r.width() - 124.) as f64 / self.breite)
            .min((r.height() - 86.) as f64 / (self.hoehe + self.unten))
            .max(0.);
        let w = (self.breite * s) as f32;
        let h = (self.hoehe * s) as f32;
        let br = (self.unten * s) as f32;
        let mx = r.center().x;
        let y = r.center().y + (h + br) * 0.5;
        Rect::from_min_max(pos2(mx - w * 0.5, y - br - h), pos2(mx + w * 0.5, y - br))
    }

    fn linien(&self, r: Rect) -> [[Pos2; 2]; 4] {
        let f = self.zeichnen(r);
        let a = f.left_top();
        let b = f.right_top();
        let c = f.right_bottom();
        let d = f.left_bottom();
        [[a, b], [b, c], [c, d], [d, a]]
    }

    fn treffer(&self, r: Rect, p: Pos2) -> Option<usize> {
        let linien = self.linien(r);
        let mut d: Vec<_> = linien
            .iter()
            .enumerate()
            .map(|(i, [a, b])| {
                let q = Rect::from_two_pos(*a, *b).clamp(p);
                (i, p.distance(q))
            })
            .filter(|(_, dist)| *dist <= 9.)
            .collect();
        d.sort_by(|x, y| x.1.total_cmp(&y.1));
        // Direkt auf einer Ecke eine der beiden Zeilen wählen lassen.
        if d.len() >= 2 && (d[0].1 - d[1].1).abs() < 2. {
            return None;
        }
        d.first().map(|(i, _)| self.kanten[*i])
    }
}

fn mass(m: f64) -> String {
    format!("{m:.3} m").replace('.', ",")
}

impl Umriss {
    fn bild(&self, sp: Lang, ui: &mut Ui, index: usize) -> Option<usize> {
        let w = ui.available_width().clamp(198., 840.);
        let (r, antwort) =
            ui.allocate_exact_size(vec2(w, (w * 0.57).clamp(230., 328.)), Sense::click());
        let p = ui.painter_at(r);
        let f = self.zeichnen(r);
        let kanten = self.linien(r);
        let unten = f.bottom() + (self.unten / self.hoehe) as f32 * f.height();
        let linie = Stroke::new(1_f32, SUB);
        p.rect_filled(r, 4., PAPER);
        p.rect_filled(f, 0., if self.tuer { WHITE } else { SOFT });
        let (x, y) = (f.left(), f.top());
        let (u, v) = (f.right(), f.bottom());
        let schrift = FontId::proportional(13.);
        let tick = |q: Pos2| {
            p.line_segment([q + vec2(-3., 3.), q + vec2(3., -3.)], linie);
        };
        // Maße liegen außerhalb der Öffnung und zählen nicht als Anschluss.
        p.line_segment(
            [pos2(x - 22., unten), pos2(u + 24., unten)],
            Stroke::new(2_f32, SUB),
        );
        for q in [x, u] {
            p.line_segment([pos2(q, y - 3.), pos2(q, y - 23.)], linie);
            tick(pos2(q, y - 15.));
        }
        p.line_segment([pos2(x - 4., y - 15.), pos2(u + 4., y - 15.)], linie);
        p.text(
            pos2(f.center().x, y - 18.),
            Align2::CENTER_BOTTOM,
            mass(self.breite),
            schrift.clone(),
            INK,
        );
        for q in [y, v] {
            p.line_segment([pos2(u + 4., q), pos2(u + 18., q)], linie);
            tick(pos2(u + 11., q));
        }
        p.line_segment([pos2(u + 11., y - 4.), pos2(u + 11., v + 4.)], linie);
        p.text(
            pos2(u + 14., f.center().y),
            Align2::LEFT_CENTER,
            format!("{:.3}", self.hoehe).replace('.', ","),
            schrift.clone(),
            INK,
        );
        if self.unten > GENAU {
            if unten - v >= 19. {
                for q in [v, unten] {
                    p.line_segment([pos2(x - 18., q), pos2(x - 3., q)], linie);
                    tick(pos2(x - 11., q));
                }
                p.line_segment([pos2(x - 11., v), pos2(x - 11., unten)], linie);
                p.text(
                    pos2(x - 14., (v + unten) / 2.),
                    Align2::RIGHT_CENTER,
                    format!("{:.3}", self.unten).replace('.', ","),
                    schrift.clone(),
                    INK,
                );
            } else {
                p.line_segment([pos2(x - 28., v), pos2(x, v)], linie);
            }
        }
        p.text(
            pos2(f.center().x, unten + 9.),
            Align2::CENTER_TOP,
            sp.t("Fußboden · ±0,000 m", "Pavimento · ±0,000 m"),
            FontId::proportional(12.),
            SUB,
        );
        let unter_maus = antwort.hover_pos().and_then(|p| self.treffer(r, p));
        for i in [false, true] {
            for (j, &k) in self.kanten.iter().enumerate() {
                let aktiv = k == index;
                if aktiv != i {
                    continue;
                }
                let schiene = if aktiv {
                    Stroke::new(4.5_f32, Color32::from_rgb(188, 87, 0))
                } else if Some(k) == unter_maus {
                    Stroke::new(4_f32, TEAL)
                } else {
                    Stroke::new(2_f32, INK)
                };
                p.line_segment(kanten[j], schiene);
                if aktiv {
                    for q in kanten[j] {
                        p.circle_filled(q, 4.0, WHITE);
                        p.circle_stroke(q, 4.0, Stroke::new(2_f32, schiene.color));
                    }
                }
            }
        }
        if unter_maus.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if antwort.clicked() {
            return antwort
                .interact_pointer_pos()
                .and_then(|q| self.treffer(r, q));
        }
        None
    }

    fn zeilen(&self, sp: Lang, ui: &mut Ui, l: &[Line], index: usize) -> Option<usize> {
        let mut wahl = None;
        ui.strong(sp.t("Kanten der Öffnung", "Bordi dell’apertura"));
        let summe: f64 = self.kanten.iter().map(|&i| l[i].metres).sum();
        ui.label(fachtext!(
            sp,
            "Umfang {} · Maße in m",
            "Perimetro {} · misure in m",
            mass(summe)
        ));
        ui.add_space(4.);
        for (i, &j) in self.kanten.iter().enumerate() {
            let zeile = format!("{}   ·   {}", self.zeile(sp, i), mass(l[j].metres));
            let antwort = ui
                .selectable_label(j == index, zeile)
                .on_hover_text(fachtext!(
                    sp,
                    "Linie {} · {}",
                    "Linea {} · {}",
                    j + 1,
                    l[j].label()
                ));
            if antwort.clicked() {
                wahl = Some(j);
            }
        }
        ui.separator();
        let titel = if self.tuer {
            sp.t("Schwellenhöhe", "Altezza della soglia")
        } else {
            sp.t("Brüstung", "Parapetto")
        };
        ui.label(format!("{titel}   {}", mass(self.unten)));
        ui.label(fachtext!(
            sp,
            "Oberkante   {}",
            "Bordo superiore   {}",
            mass(self.unten + self.hoehe)
        ));
        ui.small(sp.t(
            "Kante in der Zeichnung oder in der Liste auswählen.",
            "Selezionare il bordo nel disegno o nell’elenco.",
        ));
        wahl
    }
}

pub(super) fn zeigen(sp: Lang, ui: &mut Ui, c: &Case, l: &[Line], k: usize) -> Option<usize> {
    let s = Umriss::neu(c, l, k)?;
    let w = ui.available_width();
    if w < 220. || !w.is_finite() {
        return None;
    }
    egui::Frame::new()
        .stroke(Stroke::new(1_f32, EDGE))
        .inner_margin(10.)
        .corner_radius(4.)
        .show(ui, |ui| {
            if w >= 655. {
                ui.horizontal_top(|ui| {
                    let breit = (ui.available_width() * 0.57).clamp(295., 840.);
                    let a = ui
                        .allocate_ui_with_layout(
                            vec2(breit, 0.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| s.bild(sp, ui, k),
                        )
                        .inner;
                    ui.add_space(8.);
                    let b = ui.vertical(|ui| s.zeilen(sp, ui, l, k)).inner;
                    a.or(b)
                })
                .inner
            } else {
                let a = s.bild(sp, ui, k);
                let b = s.zeilen(sp, ui, l, k);
                a.or(b)
            }
        })
        .inner
}

#[test]
fn vier_kanten_von_f13_auswaehlen() -> Result<(), String> {
    let p = crate::zonen::pruefhaus::wohnhaus_mit_keller()?;
    let d = crate::analyse::bauphysik::daten::Daten::laden(&p)?;
    let c = d.studie.case();
    let mut liste = c.junctions().graph.lines;
    let k = liste
        .iter()
        .position(|l| {
            l.kind == Kind::Head
                && l.parts.iter().any(|q| {
                    q.split_once('-')
                        .is_some_and(|(a, b)| a == "F" && b.parse::<u32>() == Ok(13))
                })
        })
        .ok_or("Sturz fehlt")?;
    let s = Umriss::neu(c, &liste, k).ok_or("Umfang von F13 fehlt")?;
    assert!((s.breite - 2.51).abs() < GENAU && (s.hoehe - 2.26).abs() < GENAU);
    assert!(s.unten.abs() < GENAU);
    for w in [270., 650.] {
        let r = Rect::from_min_size(pos2(7., 10.), vec2(w, 280.));
        for (i, [a, b]) in s.linien(r).into_iter().enumerate() {
            let j = s.kanten[i];
            assert_eq!(s.treffer(r, a + (b - a) * 0.5), Some(j));
            assert_eq!(s.treffer(r, a), None);
            assert_eq!(Umriss::neu(c, &liste, j).unwrap().kanten, s.kanten);
        }
        assert_eq!(s.treffer(r, r.center()), None);
    }
    for &j in &s.kanten {
        let l = &mut liste[j];
        std::mem::swap(&mut l.a, &mut l.b);
    }
    assert_eq!(Umriss::neu(c, &liste, k).unwrap().kanten, s.kanten);
    liste[s.kanten[1]].a[2] += 0.01;
    assert!(Umriss::neu(c, &liste, k).is_none());
    Ok(())
}
