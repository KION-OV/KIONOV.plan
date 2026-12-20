//! Geradlinige Kontrastwechsel im Ausschnitt. Die Kennwerte bezeichnen
//! Bildanteile und liefern keine Längen im Gebäude.
use super::*;
use image::RgbImage;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct LineHint {
    pub at: u16,
    pub coverage: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Edges {
    pub vertical: Vec<LineHint>,
    pub horizontal: Vec<LineHint>,
    pub middle: u8,
    pub rim: u8,
}
fn marks(w: usize, h: usize, get: impl Fn(usize, usize) -> u32) -> Vec<LineHint> {
    let d = (w / 260).clamp(1, 5);
    let mut list = vec![];
    for x in d..(w - d) {
        let n = (0..h)
            .filter(|&y| get(x - d, y).abs_diff(get(x + d, y)) >= 38)
            .count();
        if n * 100 >= h * 36 {
            list.push((x, n))
        }
    }
    list.sort_unstable_by_key(|&(x, n)| (std::cmp::Reverse(n), x));
    let mut peaks = vec![];
    for (x, n) in list {
        if peaks
            .iter()
            .all(|(p, _): &(usize, usize)| p.abs_diff(x) * 100 >= w * 4)
        {
            peaks.push((x, n));
            if peaks.len() >= 8 {
                break;
            }
        }
    }
    peaks.sort_unstable();
    peaks
        .into_iter()
        .map(|(x, n)| LineHint {
            at: ((x * 1000 + w / 2) / w) as u16,
            coverage: ((n * 100 + h / 2) / h) as u8,
        })
        .collect()
}
impl Edges {
    pub(super) fn measure(im: &RgbImage) -> Self {
        let (w, h) = (im.width() as usize, im.height() as usize);
        let mut grey = vec![0u8; w * h];
        let mut sum = [0u32; 2];
        let mut count = [0u32; 2];
        for (i, p) in im.pixels().enumerate() {
            let val = (77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32 + 128) >> 8;
            grey[i] = val as u8;
            let x = i % w;
            let y = i / w;
            let inner = x >= w / 4 && x < 3 * w / 4 && y >= h / 4 && y < 3 * h / 4;
            if inner || x < w / 12 || x >= w - w / 12 || y < h / 12 || y >= h - h / 12 {
                let j = inner as usize;
                sum[j] += val;
                count[j] += 1;
            }
        }
        let avg = |i: usize| ((sum[i] + count[i] / 2) / count[i].max(1)) as u8;
        let vertical = marks(w, h, |x, y| grey[x + w * y] as u32);
        let horizontal = marks(h, w, |y, x| grey[x + w * y] as u32);
        Self {
            vertical,
            horizontal,
            middle: avg(1),
            rim: avg(0),
        }
    }
    pub(super) fn valid(&self) -> bool {
        [&self.vertical, &self.horizontal].into_iter().all(|ls| {
            ls.len() <= 8
                && ls
                    .iter()
                    .all(|a| a.at <= 1000 && (36..=100).contains(&a.coverage))
                && ls.windows(2).all(|p| p[0].at < p[1].at)
        })
    }
    pub(super) fn hint(&self) -> Class {
        let both = |a: &[LineHint]| a.iter().any(|e| e.at < 340) && a.iter().any(|e| e.at > 660);
        if !both(&self.vertical) || !self.horizontal.iter().any(|e| e.at < 340) {
            return Class::Open;
        }
        if both(&self.horizontal)
            && self
                .vertical
                .iter()
                .any(|v| (380..=620).contains(&v.at) && v.coverage >= 46)
        {
            return Class::Window;
        }
        Class::Open
    }
    pub(super) fn summary(&self) -> String {
        let v = self.vertical.len();
        let h = self.horizontal.len();
        format!(
            "{v} senkrechte und {h} waagrechte Kanten. Helligkeit innen {} / außen {}.",
            self.middle, self.rim
        )
    }
}
