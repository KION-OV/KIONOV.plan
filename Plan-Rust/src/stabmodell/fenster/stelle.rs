//! Positionsmarke im Stab und in den Verläufen. An Lastsprüngen bleiben
//! die beiden Seiten derselben Stelle einzeln anwählbar.
use super::*;

pub(super) fn id(m: &Modell, teil: &str) -> Id {
    Id::new(("Stabstelle", &m.pruefwert, teil))
}

pub(super) fn waehlen(ui: &mut Ui, v: &Verlauf, teil: &str, fall: usize, id: Id) -> Option<usize> {
    let ende = v.stationen.len().checked_sub(1)?;
    let mut ix = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(ende / 2)
        .min(ende);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(format!("{}  ·  {}", kennung(teil), FAELLE[fall]), 14.));
        if ui
            .add_enabled(ix > 0, Button::new("←"))
            .on_hover_text("Vorige Station")
            .clicked()
        {
            ix -= 1;
        }
        if ui
            .add_enabled(ix < ende, Button::new("→"))
            .on_hover_text("Nächste Station")
            .clicked()
        {
            ix += 1;
        }
        let s = &v.stationen[ix];
        let seite = if ix > 0 && v.stationen[ix - 1].x == s.x {
            " · rechts"
        } else if ix < ende && v.stationen[ix + 1].x == s.x {
            " · links"
        } else {
            ""
        };
        ui.label(bold(format!("x = {} m{seite}", zahl(s.x, 3)), 13.).color(TEAL));
        ui.label(txt(format!("L = {} m", zahl(v.laenge(), 3))));
    });
    ui.data_mut(|d| d.insert_temp(id, ix));
    Some(ix)
}

pub(super) fn markieren(
    ui: &mut Ui,
    antwort: &Response,
    innen: Rect,
    v: &Verlauf,
    id: Id,
    ix: usize,
    y: f32,
) {
    let lang = v.laenge().max(1e-6);
    let ort = |x: f64| innen.left() + (x / lang) as f32 * innen.width();
    let x = ort(v.stationen[ix].x);
    let p = ui.painter_at(antwort.rect);
    p.vline(x, innen.y_range(), Stroke::new(1.3f32, TEAL));
    p.circle(pos2(x, y), 4., WHITE, Stroke::new(2.0f32, TEAL));
    if antwort.clicked() || antwort.dragged() {
        if let Some(pos) = antwort.interact_pointer_pos() {
            if let Some((j, _)) = v.stationen.iter().enumerate().min_by(|(_, a), (_, b)| {
                (ort(a.x) - pos.x)
                    .abs()
                    .total_cmp(&(ort(b.x) - pos.x).abs())
            }) {
                ui.data_mut(|d| d.insert_temp(id, j));
                ui.ctx().request_repaint();
            }
        }
    }
}

pub(super) fn stab(ui: &mut Ui, v: &Verlauf, id: Id, ix: usize, lager: &[f64]) {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click_and_drag());
    let innen = r.shrink2(vec2(10., 4.));
    let p = ui.painter_at(r);
    let y = innen.center().y;
    p.rect_filled(r, 2, PAPER);
    p.hline(innen.x_range(), y, Stroke::new(5.0f32, NAVY));
    for x in lager {
        let q = pos2(
            innen.left() + (*x / v.laenge().max(1e-6)) as f32 * innen.width(),
            y + 2.,
        );
        p.add(Shape::convex_polygon(
            vec![q, q + vec2(-6., 9.), q + vec2(6., 9.)],
            NAVY,
            Stroke::NONE,
        ));
    }
    markieren(ui, &a, innen, v, id, ix, y);
    a.on_hover_text("Auf den Stab klicken oder ziehen, um die berechnete Station zu wählen.");
}
