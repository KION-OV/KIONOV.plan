pub(super) fn band(ui: &Ui, r: &mut Rect, id: &str, labels: &[&str], idx: &mut usize) {
    let b = boxat(r.left(), r.top(), r.width().min(740.), 37.);
    if let Some(i) = tabs(ui, b, id, labels, *idx) {
        *idx = i
    }
    r.min.y += 50.;
}
pub(super) fn summary(ui: &Ui, r: &mut Rect, pairs: &[(&str, String)]) {
    let p = ui.painter();
    let k = pairs.len() as f32;
    let w = r.width() / k;
    if r.height() < 324. {
        return;
    }
    let strip = boxat(r.left(), r.top(), r.width(), 64.);
    p.rect_filled(strip, 9, WHITE);
    line(p, strip, strip.bottom());
    p.rect_filled(boxat(strip.left(), strip.top() + 8., 3., 48.), 2, PET);
    for (i, (key, value)) in pairs.iter().enumerate() {
        if i > 0 {
            let x = r.left() + w * i as f32;
            stroke(p, pos2(x, r.top() + 10.), pos2(x, r.top() + 54.), 1., LINE);
        }
        stat(
            p,
            boxat(r.left() + i as f32 * w, r.top(), w, 64.),
            key,
            value,
            i == 0,
        )
    }
    r.min.y += 78.;
}
pub(super) fn empty(ui: &Ui, r: Rect, ico: &str, label: &str, message: &str) {
    let p = ui.painter();
    panel(p, r);
    let pt = r.center() - vec2(0., 39.);
    p.circle_filled(pt, 25., MINT);
    icon(p, pt, ico, 24., PET);
    middle(p, pt + vec2(0., 51.), label, title(18.), INK);
    let g = p.layout(message.into(), font(13.), DIM, (r.width() - 46.).min(410.));
    p.galley(pt + vec2(-g.size().x * 0.5, 73.), g, DIM);
}
pub(super) fn table(
    ui: &mut Ui,
    r: Rect,
    key: &str,
    cols: &[(&str, f32)],
    data: &[Vec<String>],
    selected: Option<usize>,
) -> Option<usize> {
    panel(ui.painter(), r);
    let w = r.width() - 28.;
    let x = r.left() + 14.;
    let y = r.top();
    let mut result = None;
    let cells = |p: &Painter, y: f32, values: &[&str], header: bool, active: bool| {
        let mut start = x;
        for (j, ((_, ratio), val)) in cols.iter().zip(values.iter()).enumerate() {
            let width = w * ratio;
            let rect = boxat(start + 5., y, width - 8., 35.);
            let f = if header {
                bold(11.5)
            } else if j == 0 || active {
                bold(14.)
            } else {
                font(14.)
            };
            let color = if header {
                DIM
            } else if active && j == 0 {
                PET
            } else {
                INK
            };
            let numeric = (key == "compare" || key == "kh-energy") && j >= 2 || key == "kh-totals" && j >= 1;
            if numeric {
                right(p, rect.right(), rect.center().y, val, f, color);
            } else {
                fit(p, rect, val, f, color);
            }
            start += width;
        }
    };
    cells(
        ui.painter(),
        y + 5.,
        &cols.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        true,
        false,
    );
    line(ui.painter(), r, y + 43.);
    let area = Rect::from_min_max(
        pos2(r.left() + 4., y + 44.),
        r.right_bottom() - vec2(4., 5.),
    );
    let mut b = sub(ui, area, key);
    let spacing = b.spacing().item_spacing.y;
    ScrollArea::vertical()
        .id_salt(key)
        .auto_shrink([false, false])
        .show_rows(&mut b, 39. - spacing, data.len(), |ui, range| {
            for i in range {
                let row = &data[i];
                let (r, _) = ui.allocate_exact_size(
                    vec2(ui.available_width() - 1., 39. - spacing),
                    Sense::hover(),
                );
                let r = r
                    .expand2(vec2(0., spacing * 0.5))
                    .translate(vec2(0., spacing * 0.5));
                let resp = hit(ui, r, (key, i), &row.join("  "));
                let selected = selected == Some(i);
                if selected || resp.hovered() {
                    ui.painter()
                        .rect_filled(r, 6, if selected { MINT } else { PAPER });
                }
                if selected {
                    ui.painter().rect_filled(
                        boxat(r.left(), r.top() + 4., 3., r.height() - 8.),
                        3,
                        PET,
                    );
                }
                cells(
                    ui.painter(),
                    r.top() + 2.,
                    &row.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
                    false,
                    selected,
                );
                if resp.clicked() {
                    result = Some(i)
                }
                resp.on_hover_text(row.join("   ·   "));
                line(ui.painter(), r.shrink(8.), r.bottom());
            }
        });
    result
}

pub(super) fn split_layer(s: &str, l: Lang) -> &str {
    let mut p = s.split(" / ");
    let a = p.next().unwrap_or(s);
    l.t(a, p.next().unwrap_or(a))
}
