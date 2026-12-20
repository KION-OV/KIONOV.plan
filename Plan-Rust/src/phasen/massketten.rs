use super::*;
// Stationen in ganzzahligen Millimetern. Das Runden der Stationen erhält die Schließsumme.
// Die lichte Breite hat Vorrang vor den einzeln gerundeten Endpunkten.
fn interval(a: f64, b: f64, min: i64, max: i64) -> [i64; 2] {
    let length = mm((b - a).abs()).min(max - min);
    let l = mm((a + b) * 0.5 - length as f64 / 2000.).clamp(min, max - length);
    [l, l + length]
}
fn mm(x: f64) -> i64 {
    (x * 1000.).round() as i64
}
fn sorted(mut pts: Vec<i64>) -> Vec<i64> {
    pts.sort_unstable();
    pts.dedup();
    pts
}
fn line(
    svg: &mut String,
    pts: &[i64],
    zero: f32,
    offset: f32,
    s: f32,
    vertical: bool,
    sign: f32,
    name: &str,
) {
    if pts.len() < 2 {
        return;
    }
    let pos = |n: i64| zero + n as f32 * s / 1000.;
    let start = pos(pts[0]);
    let end = pos(*pts.last().unwrap());
    let transform = if vertical {
        format!("translate({offset} 2970) rotate(-90)")
    } else {
        format!("translate(0 {offset})")
    };
    let _ = write!(
        svg,
        r##"<g transform="{transform}" stroke="#345365" stroke-width="1.7" fill="none"><path d="M{start} 0H{end}"/><text x="{}" y="7" font-size="21" fill="#087788" stroke="none" text-anchor="end">{name}</text>"##,
        if vertical { end + 147. } else { start - 277. }
    );
    for &p in pts {
        let x = pos(p);
        let _ = write!(svg, r#"<path d="M{x} -15v30m-7 -8l14 -14"/>"#);
    }
    let mut last = end.min(start) - 100.;
    for pair in pts.windows(2) {
        let a = pos(pair[0]);
        let b = pos(pair[1]);
        let center = (a + b) * 0.5;
        let len = pair[1] - pair[0];
        let label = if name == "Gesamt" {
            format!("{:.3} m", len as f64 / 1000.)
        } else {
            len.to_string()
        };
        let half = label.len() as f32 * 7.8 + 6.;
        let x = center.max(last + half);
        last = x + half;
        let y = if sign < 0. { -16. } else { 36. };
        if x > center + 1. {
            let _ = write!(svg, r#"<path d="M{center} 0L{x} {}"/>"#, sign * 11.);
        }
        let _ = write!(
            svg,
            r##"<text x="{x}" y="{y}" stroke="white" paint-order="stroke" stroke-width="3" font-size="26" fill="#193949">{label}</text>"##
        );
    }
    svg.push_str("</g>");
}
pub(super) fn draw(doc: &Doc, bounds: Rect, s: f32) -> String {
    let mut svg = String::from(
        r##"<g font-family="sans-serif" fill="#25495a" text-anchor="middle" font-size="30">"##,
    );
    let walls: Vec<_> = doc.items.iter().filter(|v| v.kind == Kind::Wall).collect();
    for vertical in [false, true] {
        let axis = |p: Pt| if vertical { -p.y } else { p.x };
        let cross = |p: Pt| if vertical { p.x } else { p.y };
        let ticks = sorted(
            walls
                .iter()
                .flat_map(|w| [mm(axis(w.a)), mm(axis(w.b))])
                .collect(),
        );
        if ticks.len() < 2 {
            continue;
        }
        let lo = ticks[0];
        let hi = *ticks.last().unwrap();
        let zero = if vertical {
            1485. + bounds.center().y * s
        } else {
            2100. - bounds.center().x * s
        };
        let mid = if vertical {
            bounds.center().x
        } else {
            bounds.center().y
        };
        let center = if vertical { 2100. } else { 1485. };
        for sign in [-1_f32, 1.] {
            let edge = walls
                .iter()
                .flat_map(|w| [cross(w.a), cross(w.b)])
                .map(|p| p as f32 * sign)
                .fold(f32::NEG_INFINITY, f32::max)
                * sign;
            let outer = center + (edge - mid) * s;
            let mut gaps = vec![lo, hi];
            for w in &walls {
                if (cross(w.a) - cross(w.b)).abs() > 1e-6 || (cross(w.a) as f32 - mid) * sign < 0. {
                    continue;
                }
                let face = |q: &&&Item| {
                    (cross(q.a) - cross(q.b)).abs() < 1e-6
                        && (cross(q.a) - cross(w.a)) * sign as f64 > 1e-6
                };
                let hidden = |p: f64| {
                    walls
                        .iter()
                        .filter(face)
                        .any(|q| p > axis(q.a).min(axis(q.b)) && p < axis(q.a).max(axis(q.b)))
                };
                if !hidden((axis(w.a) + axis(w.b)) * 0.5) {
                    gaps.extend([mm(axis(w.a)), mm(axis(w.b))]);
                }
                for v in doc
                    .items
                    .iter()
                    .filter(|v| v.host == w.id && v.kind.is_opening())
                {
                    if !hidden((axis(v.a) + axis(v.b)) * 0.5) {
                        gaps.extend(interval(
                            axis(v.a),
                            axis(v.b),
                            mm(axis(w.a).min(axis(w.b))),
                            mm(axis(w.a).max(axis(w.b))),
                        ));
                    }
                }
            }
            for (n, (list, name)) in [
                (sorted(gaps), "Öffnungen"),
                (ticks.clone(), "Achsen"),
                (vec![lo, hi], "Gesamt"),
            ]
            .iter()
            .enumerate()
            {
                line(
                    &mut svg,
                    list,
                    zero,
                    outer + sign * (72. + n as f32 * 80.),
                    s,
                    vertical,
                    sign,
                    name,
                );
            }
        }
    }
    svg.push_str(r#"<text x="160" y="2735" text-anchor="start" font-size="32">Teilmaße in mm · Bezug Wandachsen · Modellöffnungen und Wandabschnitte im Maßprotokoll</text>"#);
    svg
}
pub(super) fn chains(doc: &Doc, level: &str, stage: &str, csv: &mut String) -> Vec<String> {
    build(doc, level, stage, csv, None)
}
pub(super) fn list(ui: &mut Ui, doc: &Doc) {
    build(doc, "", "", &mut String::new(), Some(ui));
}
fn build(
    doc: &Doc,
    level: &str,
    stage: &str,
    csv: &mut String,
    mut ui: Option<&mut Ui>,
) -> Vec<String> {
    let mut rows = vec![];
    for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        let len = width(w);
        if len < 1e-7 {
            continue;
        }
        let station = |p: Pt| {
            let v = p - w.a;
            let u = w.b - w.a;
            (v.x * u.x + v.y * u.y) / len
        };
        let mut holes: Vec<_> = doc
            .items
            .iter()
            .filter(|v| v.host == w.id && v.kind.is_opening())
            .map(|v| {
                let [a, b] = interval(station(v.a), station(v.b), 0, mm(len));
                (a, b, v.id)
            })
            .collect();
        holes.sort_unstable();
        let mut ticks = vec![0, mm(len)];
        for &(a, b, _) in &holes {
            ticks.extend([a, b]);
        }
        let ticks = sorted(ticks);
        let mut text = vec![];
        for p in ticks.windows(2) {
            let part = p[1] - p[0];
            let key = holes
                .iter()
                .find(|h| p[0] >= h.0 && p[1] <= h.1)
                .map_or("Wand".into(), |h| format!("Ö{}", h.2));
            let _ = writeln!(
                csv,
                "{stage};{};{};{};{};{part};{key};{}",
                crate::kosten::quote(level),
                w.id,
                p[0],
                p[1],
                mm(len)
            );
            text.push(if key == "Wand" {
                part.to_string()
            } else {
                format!("{key} ({part})")
            });
        }
        if let Some(u) = ui.as_deref_mut() {
            u.horizontal_wrapped(|u| {
                u.label(bold(format!("W{} · {} mm", w.id, mm(len)), 14.));
                u.label(text.join(" + "));
            });
            u.separator();
            continue;
        }
        for (n, c) in text.chunks(7).enumerate() {
            rows.push(format!(
                "<tr><td>{stage} · {}</td><td>W{} {}</td><td>{}</td><td>{}</td></tr>",
                crate::papier::escape(level),
                w.id,
                if n == 0 { "" } else { "↳" },
                c.join(" + "),
                if n == 0 {
                    mm(len).to_string()
                } else {
                    String::new()
                }
            ));
        }
    }
    rows
}
#[test]
fn h1_ketten() {
    assert_eq!(interval(1.6387, 3.16149, 0, 12000), [1639, 3162]);
    let ticks = sorted(vec![mm(0.), mm(0.3334), mm(0.6666), mm(1.), mm(1.)]);
    assert_eq!(ticks, vec![0, 333, 667, 1000]);
    assert_eq!(ticks.windows(2).map(|v| v[1] - v[0]).sum::<i64>(), 1000);
}
