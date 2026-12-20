use super::*;
pub(super) fn values(t: Totals) -> [f64; 11] {
    [
        t.common,
        t.outside_before,
        t.outside_after,
        t.cut_area,
        t.fill_area,
        t.same_area,
        t.cut,
        t.fill,
        t.surplus,
        t.min_rise,
        t.max_rise,
    ]
}
pub(super) fn close(a: Totals, b: Totals) -> bool {
    values(a).into_iter().zip(values(b)).all(|(m, n)| {
        m.is_finite() && n.is_finite() && (m - n).abs() <= 1e-9_f64.max(n.abs() * 1e-11)
    })
}
pub(super) fn partial(t: Totals) -> bool {
    t.outside_before.max(t.outside_after) > 1e-8 * t.common.max(1.)
}
pub(super) fn decimal(n: f64, d: usize) -> String {
    let x = if n.abs() < 0.5 * 10f64.powi(-(d as i32)) {
        0.
    } else {
        n
    };
    format!("{x:.d$}").replace('.', ",")
}
pub(super) fn area(m: f64) -> String {
    format!("{} m²", decimal(m, 2))
}
pub(super) fn mass(m: f64) -> String {
    format!("{} m³", decimal(m, 3))
}
pub(super) fn z(m: f64) -> String {
    format!("{} m", decimal(m, 3))
}
pub(super) fn balance(t: Totals) -> String {
    let x = t.surplus;
    if x.abs() < 0.0005 {
        "Ausgeglichen".into()
    } else if x > 0. {
        format!("{} Überschuss", mass(x))
    } else {
        format!("{} Fehlmenge", mass(-x))
    }
}
pub(super) fn number(v: &str) -> R<f64> {
    let n = v.trim().replace(',', ".");
    if n.is_empty() || n.chars().any(|c| !c.is_ascii_digit() && !"-+.".contains(c)) {
        return Err("Dezimalzahl ohne Tausendertrennzeichen eingeben.".into());
    }
    n.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e5)
        .ok_or_else(|| "Wert und Einheit prüfen.".into())
}
pub(super) fn plain(x: f64) -> String {
    let s = format!("{x:.12}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
