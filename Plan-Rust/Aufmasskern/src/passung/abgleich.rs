//! Ausgeglichener k-d-Baum. Jeder Zielpunkt zählt pro Schritt höchstens einmal.
use super::{Result, Rigid, Xyz, MAX_MM};
type Row = (Xyz, usize);
pub(super) struct Cloud {
    nodes: Vec<Row>,
    input: Vec<Xyz>,
}
fn build(a: &mut [Row], level: usize) {
    if a.len() < 2 {
        return;
    }
    let axis = level % 3;
    let (b, _, c) = a.select_nth_unstable_by(a.len() / 2, |x, y| {
        x.0[axis].total_cmp(&y.0[axis]).then(x.1.cmp(&y.1))
    });
    build(b, level + 1);
    build(c, level + 1);
}
fn closest(a: &[Row], level: usize, p: Xyz, result: &mut (f64, usize)) {
    if a.is_empty() {
        return;
    }
    let i = a.len() / 2;
    let (q, j) = a[i];
    let d = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2);
    if d < result.0 || d == result.0 && j < result.1 {
        *result = (d, j)
    }
    if result.0 == 0. {
        return;
    }
    let s = p[level % 3] - q[level % 3];
    let (a, b) = if s < 0. {
        (&a[..i], &a[i + 1..])
    } else {
        (&a[i + 1..], &a[..i])
    };
    closest(a, level + 1, p, result);
    if s * s <= result.0 {
        closest(b, level + 1, p, result)
    }
}
impl Cloud {
    pub fn new(target: &[Xyz]) -> Self {
        let mut nodes: Vec<_> = target.iter().enumerate().map(|(i, &p)| (p, i)).collect();
        nodes.sort_by(|a, b| {
            a.0[0]
                .total_cmp(&b.0[0])
                .then(a.0[1].total_cmp(&b.0[1]))
                .then(a.0[2].total_cmp(&b.0[2]))
        });
        nodes.dedup_by(|a, b| a.0 == b.0);
        build(&mut nodes, 0);
        Self {
            nodes,
            input: target.to_vec(),
        }
    }
    pub fn pairs(
        &self,
        source: &[Xyz],
        pose: Rigid,
        poll: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Vec<(Xyz, Xyz, f64)>> {
        let mut seen = vec![(usize::MAX, f64::INFINITY); self.input.len()];
        for (i, p) in source.iter().enumerate() {
            if i & 1023 == 0 {
                poll()?
            }
            let mut found = ((MAX_MM / 1000.).powi(2), usize::MAX);
            closest(&self.nodes, 0, pose.map(*p), &mut found);
            if found.1 != usize::MAX && found.0 < seen[found.1].1 {
                seen[found.1] = (i, found.0)
            }
        }
        let mut v = seen
            .into_iter()
            .zip(&self.input)
            .filter_map(|((i, d), &p)| (i != usize::MAX).then(|| (source[i], p, d)))
            .collect::<Vec<_>>();
        v.sort_by(|x, y| x.2.total_cmp(&y.2));
        Ok(v)
    }
}
