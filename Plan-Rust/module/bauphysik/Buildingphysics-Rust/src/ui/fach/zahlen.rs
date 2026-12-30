pub(super) fn n(l: Lang, q: f64, d: usize, u: &str) -> String {
    format!("{} {u}", l.num(q, d)).trim_end().to_owned()
}
pub(super) fn opt(l: Lang, q: Option<f64>, d: usize, u: &str) -> String {
    q.map(|v| n(l, v, d, u)).unwrap_or_else(|| "–".into())
}
