//! Maßstäblicher Grundriss neben dem Fachformular. Die Kamera liegt in
//! Modellkoordinaten, damit sich bei einer Größenänderung weder das Ziel
//! verschiebt noch die Trefferprüfung vom sichtbaren Bild abweicht.
use super::*;

#[derive(Clone, Copy, PartialEq, Default)]
enum Ziel {
    #[default]
    Geschoss,
    Raum,
    Frei,
}

#[derive(Default)]
pub(super) struct Ausschnitt {
    ziel: Ziel,
    bezug: Option<(usize, usize)>,
    mitte: Pos2,
    zoom: f32,
    schritt: f32,
}

fn massstab(rahmen: Rect, bereich: Rect) -> f32 {
    ((rahmen.width() - 70.).max(40.) / bereich.width().max(0.1))
        .min((rahmen.height() - 78.).max(40.) / bereich.height().max(0.1))
}

impl Ausschnitt {
    pub(super) fn lage(&self) -> Kartenlage {
        match self.ziel {
            Ziel::Geschoss => Kartenlage::Geschoss,
            Ziel::Raum => Kartenlage::Raum,
            Ziel::Frei => Kartenlage::Frei {
                mitte: [self.mitte.x, self.mitte.y],
                zoom: self.zoom,
            },
        }
    }

    pub(super) fn wiederherstellen(&mut self, lage: &Kartenlage, geschoss: usize, raum: usize) {
        *self = Self::default();
        self.bezug = Some((geschoss, raum));
        self.ziel = match lage {
            Kartenlage::Geschoss => Ziel::Geschoss,
            Kartenlage::Frei { mitte, zoom }
                if mitte.iter().all(|v| v.is_finite() && v.abs() < 1e7)
                    && (1. ..=64.).contains(zoom) =>
            {
                self.mitte = pos2(mitte[0], mitte[1]);
                self.zoom = *zoom;
                Ziel::Frei
            }
            _ => Ziel::Raum,
        };
    }

    pub(super) fn leiste(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 2.;
        if ui
            .small_button("+")
            .on_hover_text("Vergrößern · Mausrad")
            .clicked()
        {
            self.schritt = 1.35;
        }
        if ui
            .small_button("−")
            .on_hover_text("Verkleinern · Mausrad")
            .clicked()
        {
            self.schritt = 1. / 1.35;
        }
        if ui
            .selectable_label(self.ziel == Ziel::Raum, "Raum")
            .on_hover_text("Den gewählten Raum mit seinen Öffnungen einpassen")
            .clicked()
        {
            self.ziel = Ziel::Raum;
        }
        if ui
            .selectable_label(self.ziel == Ziel::Geschoss, "Alles")
            .on_hover_text("Ganzes Geschoss · Doppelklick im Grundriss")
            .clicked()
        {
            self.ziel = Ziel::Geschoss;
        }
    }

    fn um_punkt(&mut self, faktor: f32, relativ: Vec2, basis: f32, grenze: Rect) {
        let vorher = self.zoom;
        self.zoom = (vorher * faktor).clamp(1., 64.);
        if self.zoom <= 1. {
            self.ziel = Ziel::Geschoss;
            self.mitte = grenze.center();
        } else {
            // Der Punkt unter dem Mauszeiger bleibt beim Zoomen fest.
            self.mitte += relativ * ((1. / vorher - 1. / self.zoom) / basis);
            self.ziel = Ziel::Frei;
        }
    }

    fn vorbereiten(
        &mut self,
        rahmen: Rect,
        grenze: Rect,
        wahl: Option<(usize, usize, Rect)>,
    ) -> f32 {
        let basis = massstab(rahmen, grenze);
        let neu = wahl.map(|(g, i, _)| (g, i));
        if self.bezug != neu && self.ziel == Ziel::Frei {
            self.ziel = Ziel::Raum;
        }
        self.bezug = neu;
        if wahl.is_none() {
            self.ziel = Ziel::Geschoss;
        }
        if self.ziel == Ziel::Raum {
            if let Some((_, _, raum)) = wahl {
                self.zoom = (massstab(rahmen, raum) / basis).clamp(1., 64.);
                self.mitte = raum.center();
            }
        } else if self.ziel == Ziel::Geschoss {
            self.zoom = 1.;
            self.mitte = grenze.center();
        }
        if self.schritt > 0. {
            let faktor = std::mem::take(&mut self.schritt);
            self.um_punkt(faktor, Vec2::ZERO, basis, grenze);
        }
        basis
    }

    pub(super) fn abbildung(
        &mut self,
        a: &Response,
        grenze: Rect,
        wahl: Option<(usize, usize, Rect)>,
    ) -> (Pos2, f32) {
        let r = a.rect;
        if a.double_clicked() {
            self.ziel = Ziel::Geschoss;
        }
        let basis = self.vorbereiten(r, grenze, wahl);
        if let Some(pos) = a.hover_pos() {
            let rad = a.ctx.input_mut(|i| {
                if i.modifiers.is_none() {
                    std::mem::take(&mut i.smooth_scroll_delta.y)
                } else {
                    0.
                }
            });
            if rad != 0. {
                self.um_punkt(
                    (rad * 0.0035).clamp(-1., 1.).exp(),
                    pos - r.center(),
                    basis,
                    grenze,
                );
            }
        }
        let skala = self.zoom * basis;
        if self.zoom > 1. && a.dragged() {
            self.ziel = Ziel::Frei;
            self.mitte -= a.drag_delta() / skala;
            a.ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        self.mitte = grenze.clamp(self.mitte);
        (self.mitte, skala)
    }
}

/// Eine beschriftete Strecke in Metern behält beim Vergrößern ein ruhiges
/// Raster von 1, 2 und 5. Sie beschreibt die Zeichnung, keinen Druckmaßstab.
pub(super) fn massleiste(p: &Painter, r: Rect, skala: f32) {
    if !skala.is_finite() || skala <= 0. || r.width() < 200. || r.height() < 125. {
        return;
    }
    let ziel = (r.width() * 0.22).clamp(65., 122.) / skala;
    let zehn = 10_f32.powf(ziel.log10().floor());
    let m = if ziel >= 5. * zehn {
        5.
    } else if ziel >= 2. * zehn {
        2.
    } else {
        1.
    } * zehn;
    let breite = m * skala;
    let text = if m < 1. {
        format!(
            "{} cm",
            dec(f64::from(m * 100.), if m < 0.01 { 1 } else { 0 })
        )
    } else {
        format!("{} m", dec(f64::from(m), 0))
    };
    let a = r.left_bottom() + vec2(15., -16.);
    let b = a + vec2(breite, 0.);
    let leiste = Rect::from_min_max(a - vec2(6., 11.), b + vec2(64., 11.));
    p.rect_filled(leiste, 3., WHITE.gamma_multiply(0.95));
    let stift = Stroke::new(1.4_f32, NAVY);
    p.line_segment([a, b], stift);
    for f in [0., 0.5, 1.] {
        let x = a + vec2(f * breite, 0.);
        p.line_segment([x - vec2(0., 4.), x + vec2(0., 4.)], stift);
    }
    p.text(b + vec2(8., 0.), Align2::LEFT_CENTER, text, sem(11.), NAVY);
}

/// Die lichte Kontur auch bei nicht rechteckigen Schächten erhalten.
/// Namen und Maße stehen in der Raumansicht, damit die Beschriftung der
/// Nachbarräume auch bei kleinen Öffnungen lesbar bleibt.
pub(super) fn schacht(p: &Painter, r: Rect, ring: &[Pt], tr: impl Fn(Pt) -> Pos2, markiert: bool) {
    if ring.len() < 3 {
        return;
    }
    let mut pfad: Vec<_> = ring.iter().copied().map(tr).collect();
    let umriss = Rect::from_points(&pfad);
    if !r.intersects(umriss) || umriss.width().min(umriss.height()) < 4. {
        return;
    }
    pfad.push(pfad[0]);
    let farbe = if markiert { TEAL } else { SUB };
    p.extend(Shape::dashed_line(
        &pfad,
        Stroke::new(if markiert { 2_f32 } else { 1_f32 }, farbe),
        6.,
        3.,
    ));
}

/// Je Treppe einmal zeichnen. Die Liste an einer Zone gilt für das ganze
/// Geschoss. In der Mitte bleibt der Grundriss für die Raumauswahl offen.
pub(super) fn treppen(p: &Painter, r: Rect, loecher: &[(Pt, Pt)], tr: impl Fn(Pt) -> Pos2) {
    let stift = Stroke::new(1_f32, SUB);
    for &(a, b) in loecher {
        let kontur = Rect::from_two_pos(tr(a), tr(b));
        let kurz = kontur.width().min(kontur.height());
        if !kontur.intersects(r) || kurz < 4. {
            continue;
        }
        let punkte = [
            kontur.left_top(),
            kontur.right_top(),
            kontur.right_bottom(),
            kontur.left_bottom(),
            kontur.left_top(),
        ];
        p.extend(Shape::dashed_line(&punkte, stift, 4., 3.));
        if kurz > 14. {
            p.line_segment(
                [kontur.left_top(), kontur.right_bottom()],
                Stroke::new(1_f32, EDGE),
            );
            p.line_segment(
                [kontur.left_bottom(), kontur.right_top()],
                Stroke::new(1_f32, EDGE),
            );
        }
    }
}

/// Maß der gewählten Öffnung bzw. des zu dieser Zone gehörenden Abschnitts.
/// Die Maßlinie folgt der tatsächlichen Wandachse, auch bei schrägen Wänden.
pub(super) fn oeffnung(p: &Painter, r: Rect, a: Pos2, b: Pos2, normal: Vec2, titel: &str) {
    if (b - a).length() < 8. || !r.shrink(5.).intersects(Rect::from_two_pos(a, b)) {
        return;
    }
    let mitte = a + (b - a) * 0.5;
    let text = p.layout_no_wrap(titel.to_owned(), sem(11.), NAVY);
    let groesse = text.size() + vec2(12., 6.);
    let Some((n, kasten)) = [normal, -normal].into_iter().find_map(|n| {
        let versatz = if n.x.abs() > 0.65 {
            groesse.x * 0.54 + 13.
        } else {
            24.
        };
        let k = Rect::from_center_size(mitte + n * versatz, groesse);
        r.shrink(2.).contains_rect(k).then_some((n, k))
    }) else {
        return;
    };
    let linie = Stroke::new(1_f32, GOLD);
    for q in [a, b] {
        p.line_segment([q + n * 5., q + n * 15.], linie);
    }
    p.line_segment([a + n * 11., b + n * 11.], linie);
    p.line_segment([mitte + n * 11., kasten.center()], linie);
    p.rect_filled(kasten, 3., WHITE);
    p.rect_stroke(kasten, 3., linie, StrokeKind::Inside);
    p.galley(kasten.min + vec2(6., 3.), text, NAVY);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_folgt_dem_zeiger_und_dem_naechsten_raum() {
        let r = Rect::from_min_size(pos2(40., 20.), vec2(640., 410.));
        let haus = Rect::from_min_max(pos2(-8., -3.), pos2(20., 12.));
        let raum = Rect::from_min_max(pos2(-7., -2.), pos2(-2., 4.));
        let mut a = Ausschnitt::default();
        let k = a.vorbereiten(r, haus, Some((0, 3, haus)));
        let punkt = vec2(42., -43.);
        let welt = a.mitte + punkt / k;
        a.um_punkt(2., punkt, k, haus);
        assert!(welt.distance(a.mitte + punkt / (k * a.zoom)) < 1e-4);
        a.vorbereiten(r, haus, Some((1, 4, raum)));
        assert_eq!(a.mitte, raum.center());
        assert!(a.zoom > 1.);
        a.um_punkt(0.001, punkt, k, haus);
        assert_eq!(a.mitte, haus.center());
        assert_eq!(a.zoom, 1.);
    }
}
