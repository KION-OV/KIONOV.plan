//! ENT-03. Alle Griffe bleiben bis zur Kalibrierung in Bildkoordinaten.
use image::GrayImage;
mod karo;
mod mauerwerk;
pub(super) const MEHRERE_GRUNDRISSE: &str =
    "Mehrere Wandgruppen auf dem Blatt. Bitte einen Grundriss als Ausschnitt wählen.";
mod raumkante;
mod raumzug;
pub(super) mod strich;
use mauerwerk::{massiv, schwelle};
use raumkante::{einzellinie, konturpruefung, tuerzeichen};
pub(super) type P = [f64; 2];
pub(super) fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub(super) fn project([a, b]: [P; 2], p: P) -> (P, f64) {
    let [x, y] = [b[0] - a[0], b[1] - a[1]];
    let t = (((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (x * x + y * y).max(1e-10)).clamp(0., 1.);
    ([a[0] + x * t, a[1] + y * t], t)
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Lines {
    pub ring: Vec<P>,
    pub inside: Vec<[P; 2]>,
    // Bildmarken ohne gesicherte Öffnungsart, nie als Bauteil einfügen.
    pub luecken: Vec<[P; 2]>,
    // Wandindex ab 0, relative Mitte, Breite in Bildpunkten, Fenster
    pub cuts: Vec<(usize, f64, f64, bool)>,
}
impl Lines {
    pub fn edges(&self) -> impl Iterator<Item = [P; 2]> + '_ {
        self.ring
            .iter()
            .zip(self.ring.iter().cycle().skip(1))
            .map(|(&a, &b)| [a, b])
            .chain(self.inside.iter().copied())
    }
}
/// Freihandzug aufteilen, ohne spitze oder einspringende Ecken zu begradigen.
pub(super) fn simplify(line: &[P], eps: f64) -> Vec<P> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let mut result = vec![];
    let mut stack = vec![(0, line.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let edge = [line[a], line[b]];
        if let Some((i, _)) = (a + 1..b)
            .map(|i| (i, dist(line[i], project(edge, line[i]).0)))
            .filter(|x| x.1 > eps)
            .max_by(|a, b| a.1.total_cmp(&b.1))
        {
            stack.push((i, b));
            stack.push((a, i));
        } else {
            result.push(line[a]);
        }
    }
    result.push(*line.last().unwrap());
    result
}
#[derive(Clone, Copy, Debug)]
struct Band {
    u: f64,
    lo: f64,
    hi: f64,
    half: f64,
}
impl Band {
    fn overlap(self, b: Self) -> f64 {
        self.hi.min(b.hi) - self.lo.max(b.lo)
    }
    fn reaches(self, u: f64, r: f64) -> bool {
        self.lo - r <= u && u <= self.hi + r
    }
}
// Ein schmaler Streifen folgt dem Stiftversatz. Kurze isolierte Striche und
// Beschriftungen zählen dabei nicht zur Länge einer Wand.
fn bands(mask: &[bool], w: usize, h: usize, vertical: bool, d: f64) -> Vec<Band> {
    let (n, len) = if vertical { (w, h) } else { (h, w) };
    let r = (d * 0.002).ceil() as usize;
    let mut wide = vec![false; n * len];
    for i in 0..n {
        for j in 0..len {
            if mask[if vertical { j * w + i } else { i * w + j }] {
                for k in i.saturating_sub(r)..=(i + r).min(n - 1) {
                    wide[k * len + j] = true;
                }
            }
        }
    }
    let mut runs = Vec::new();
    for i in 0..n {
        let (mut first, mut last, mut hits) = (0, 0, 0);
        for j in 0..=len {
            if j < len && wide[i * len + j] {
                if hits == 0 {
                    first = j;
                }
                last = j;
                hits += 1;
            } else if hits > 0 && (j == len || j - last > r * 2) {
                if (hits as f64) > d * 0.052 && hits * 4 > 3 * (last - first) {
                    runs.push(Band {
                        u: i as f64,
                        lo: first as f64,
                        hi: last as f64,
                        half: 0.,
                    });
                }
                hits = 0;
            }
        }
    }
    runs.sort_by(|a, b| (b.hi - b.lo).total_cmp(&(a.hi - a.lo)));
    let mut lines: Vec<Band> = vec![];
    for a in runs {
        if let Some(b) = lines
            .iter_mut()
            .find(|b| (a.u - b.u).abs() < d * 0.009 + 1. && a.overlap(**b) > -d * 0.015)
        {
            let (l, h) = ((b.u - b.half).min(a.u), (b.u + b.half).max(a.u));
            b.u = (l + h) / 2.;
            b.half = (h - l) / 2.;
            b.lo = b.lo.min(a.lo);
            b.hi = b.hi.max(a.hi);
        } else if lines.len() < 100 {
            lines.push(a)
        }
    }
    // Parallele Wandflächen mit gemeinsamer Lauflänge zusammenfassen.
    let mut out: Vec<Band> = vec![];
    for mut a in lines {
        a.half = 0.;
        if let Some(b) = out.iter_mut().find(|b| {
            (a.u - b.u).abs() < d * 0.034 && a.overlap(**b) > 0.55 * (a.hi - a.lo).min(b.hi - b.lo)
        }) {
            let (l, h) = ((b.u - b.half).min(a.u), (b.u + b.half).max(a.u));
            b.u = (l + h) / 2.;
            b.half = (h - l) / 2.;
            b.lo = b.lo.min(a.lo);
            b.hi = b.hi.max(a.hi);
        } else {
            out.push(a)
        }
    }
    out.sort_by(|a, b| a.lo.total_cmp(&b.lo));
    let mut merged: Vec<Band> = vec![];
    for a in out {
        if let Some(b) = merged
            .iter_mut()
            .find(|b| (a.u - b.u).abs() < d * 0.018 && a.lo - b.hi < d * 0.23)
        {
            b.hi = b.hi.max(a.hi);
            b.half = b.half.max(a.half);
        } else {
            merged.push(a)
        }
    }
    merged
}

// An jeder Kreuzung der äußeren Seite folgen. Nur geschlossene Wege
// verwenden. Sackgassen (Maße, Schrift, Möbelkanten) vorher abstreifen.
fn outline(xs: &[Band], ys: &[Band], d: f64) -> Vec<P> {
    let mut nodes = vec![];
    for x in xs {
        for y in ys {
            if x.reaches(y.u, d * 0.025) && y.reaches(x.u, d * 0.025) {
                nodes.push([x.u, y.u]);
            }
        }
    }
    if nodes.len() > 600 {
        return vec![];
    }
    let mut links = vec![[None; 4]; nodes.len()];
    for (i, a) in nodes.iter().enumerate() {
        for (j, b) in nodes.iter().enumerate() {
            if i == j {
                continue;
            }
            for k in 0..2 {
                if a[1 - k] != b[1 - k] || a[k] >= b[k] {
                    continue;
                }
                let bands = if k == 0 { ys } else { xs };
                if !bands.iter().any(|l| {
                    l.u == a[1 - k] && l.reaches(a[k], d * 0.025) && l.reaches(b[k], d * 0.025)
                }) {
                    continue;
                }
                if links[i][k].is_none_or(|z: usize| nodes[z][k] > b[k]) {
                    links[i][k] = Some(j);
                }
                if links[j][k + 2].is_none_or(|z: usize| nodes[z][k] < a[k]) {
                    links[j][k + 2] = Some(i);
                }
            }
        }
    }
    loop {
        let mut changed = false;
        for i in 0..links.len() {
            if links[i].iter().flatten().count() == 1 {
                for (k, v) in links[i].into_iter().enumerate() {
                    if let Some(j) = v {
                        links[j][(k + 2) % 4] = None;
                    }
                }
                links[i] = [None; 4];
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut best = vec![];
    let mut size = d * d * 0.12;
    let mut seen = vec![[false; 4]; nodes.len()];
    for start in 0..nodes.len() {
        for dir in 0..4 {
            let (mut i, mut k) = (start, dir);
            let mut ring = vec![];
            let mut area = 0.;
            while let Some(j) = links[i][k] {
                if seen[i][k] {
                    break;
                }
                seen[i][k] = true;
                area += (nodes[i][0] - nodes[j][0]) * (nodes[i][1] + nodes[j][1]) / 2.;
                let Some(next) = [3, 0, 1]
                    .map(|s| (k + s) % 4)
                    .into_iter()
                    .find(|&q| links[j][q].is_some())
                else {
                    break;
                };
                if next != k {
                    ring.push(nodes[j]);
                }
                (i, k) = (j, next);
                if (i, k) == (start, dir) {
                    if area > size
                        && ring.len() <= 32
                        && ring.iter().enumerate().all(|(i, q)| !ring[..i].contains(q))
                    {
                        best = ring;
                        size = area;
                    }
                    break;
                }
            }
        }
    }
    best
}
/// Eine helle Zeichnung auf dunklem Hintergrund braucht die umgekehrte
/// Strichsuche. Die Prüfung umfasst Blattrand und Bildmitte. Ein dunkler
/// Bildrahmen oder einzelne Lichtpunkte sollen dafür nicht reichen.
fn dunkles_blatt(img: &GrayImage) -> bool {
    let (w,h) = img.dimensions();
    if w<64 || h<64 {return false;}
    let mut hell=0;
    let mut rand=0;
    for i in 0..24 {
        for j in 0..24 {
            let v=img.get_pixel((2*i+1)*w/48,(2*j+1)*h/48)[0];
            if v>102 {
                hell+=1;
                if i==0||j==0||i==23||j==23 {rand+=1;}
            }
        }
    }
    hell<=130 && rand<=22
}
fn kontrastmaske(img: &GrayImage) -> (Vec<bool>, usize, Option<karo::Karo>) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut hist = [0usize; 256];
    for &v in img.as_raw() {
        hist[v as usize] += 1;
    }
    let percentile = |n: usize| {
        let mut s = 0;
        hist.iter()
            .position(|v| {
                s += v;
                s > w * h * n / 1000
            })
            .unwrap_or(255)
    };
    let ink = percentile(8);
    let paper = percentile(600);
    if paper <= 102 && dunkles_blatt(img) {
        let hell=percentile(999);
        let kontrast=hell.saturating_sub(paper);
        if hell>=159 && kontrast>=86 {
            let schwelle=paper+kontrast/2;
            let maske=img.as_raw().iter().map(|&v|(v as usize)>schwelle).collect();
            return (maske,kontrast,None);
        }
    }
    // Bei einer Kontur aus dünnen Stiftstrichen kann schon das
    // achte Promille zum Papier gehören.
    let fein = percentile(1);
    let ink = if paper.saturating_sub(ink)<52 && paper.saturating_sub(fein)>90 {
        fein
    } else { ink };
    let raster=karo::Karo::suchen(img,paper);
    let normal=(ink+paper)/2;
    // Bei deutlich dunkleren Strichen liegt das Raster schon außerhalb
    // der Wandmaske. Die Kontrastreserve erhält fein gezeichnete Türen.
    let threshold=raster.filter(|q|q.grenze+18<normal).map_or(normal,|r|r.grenze);
    let mask: Vec<bool> = img
        .as_raw()
        .iter()
        .map(|&v| (v as usize) < threshold.min(paper.saturating_sub(26)))
        .collect();
    (mask, paper.saturating_sub(ink),raster)
}

/// Die freie Fläche unter dem Zeiger bestimmt die Auswahl. Der Punkt
/// liegt immer im aktuell sichtbaren, gegebenenfalls entzerrten Bild.
pub(super) fn waehlen(img: &GrayImage, p: P, einzel: bool) -> Result<Lines, String> {
    let (w, h) = img.dimensions();
    if !(0.0..w as f64).contains(&p[0]) || !(0.0..h as f64).contains(&p[1]) {
        return Err("Innerhalb der Zeichnung in den gewünschten Raum klicken.".into());
    }
    let (maske, kontrast, raster) = kontrastmaske(img);
    if kontrast < 52 {
        return Err("Die Linien sind zu blass. Einen kleineren Ausschnitt wählen oder die Ecken nachzeichnen.".into());
    }
    let start = p[1] as u32 * w + p[0] as u32;
    if maske[start as usize] {
        return Err("In eine freie Fläche zwischen den Wänden klicken.".into());
    }
    raumzug::lesen(&maske,w as usize,h as usize,w.min(h) as f64,Some((start,einzel)))
        .or_else(||{
            if let Some(karo)=raster{
                if einzel{return karo.raum(&maske,w as usize,h as usize,Some(p)).map(Ok);}
                return karo.raum(&maske,w as usize,h as usize,None).filter(|l|{
                    l.edges().filter(|[a,b]|(a[1]>p[1])!=(b[1]>p[1]) && p[0]<a[0]+(p[1]-a[1])*(b[0]-a[0])/(b[1]-a[1])).count()%2==1
                }).map(Ok);
            }
            raumzug::einzelkontur(&maske,w as usize,h as usize,Some(start)).map(Ok)
        })
        .or_else(|| {
            // Der Grundriss kann nur einen kleinen Teil der Seite belegen.
            // Diese Suche gilt ausschließlich für die manuelle Raumauswahl.
            if !einzel {return None;}
            raumzug::angeklickt(&maske, w as usize, h as usize, start).map(Ok)
        })
        .ok_or("Hier ist kein geschlossener Raum erkennbar. Freie Bodenfläche anklicken, den Ausschnitt verkleinern oder Ecken setzen.")?
}

pub(super) fn detect(img: &GrayImage, room: bool) -> Result<Lines, String> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let d = w.min(h) as f64;
    let (mask, kontrast, raster) = kontrastmaske(img);
    if !room && kontrast >= 80 {
        if let Some(grundriss) = raumzug::lesen(&mask, w, h, d, None) {
            return grundriss;
        }
    }
    if let Some(karo)=raster{
        if let Some(raum)=karo.raum(&mask,w,h,None){return Ok(raum);}
        // Eine freie Raumkontur mit Versprüngen ist kein Rechteck.
        // Für die alternative Lesart muss ein Türzeichen nachweisbar sein.
        if room {
            if let Ok(raum)=kanten(&mask,w,h,kontrast,room){
                if raum.ring.len()>4 && raum.luecken.is_empty() && raum.cuts.iter().any(|q|!q.3){
                    return Ok(raum);
                }
            }
        }
        return Err("Karopapier erkannt. Kein eindeutiger Umriss für das ganze Blatt. Einen einzelnen Raum im Bild wählen, den Ausschnitt eingrenzen oder die Ecken setzen.".into());
    }
    kanten(&mask,w,h,kontrast,room)
}
fn kanten(mask:&[bool],w:usize,h:usize,kontrast:usize,room:bool)->Result<Lines,String>{
    let d=w.min(h)as f64;
    let mut xs = bands(mask, w, h, true, d);
    let mut ys = bands(mask, w, h, false, d);
    // Der fotografierte Blattrand ist keine Gebäudekante.
    for (lines, len) in [(&mut xs, w), (&mut ys, h)] {
        lines.retain(|b| b.u > d * 0.016 && b.u < (len as f64 - d * 0.016));
    }

    // Die zwei durchgehenden Ränder einer Wand tragen mehr als ein
    // kurzer Anschluss an ein Möbel. Bestimme beide Flanken erneut im Original.
    for (k, bands) in [&mut xs, &mut ys].into_iter().enumerate() {
        let n = if k == 0 { w } else { h };
        let radius = (d * 0.033) as usize;
        for a in bands.iter_mut() {
            let from = (a.u as usize).saturating_sub(radius);
            let to = (a.u as usize + radius + 1).min(n);
            let scores: Vec<_> = (from..to)
                .map(|u| {
                    (a.lo as usize..a.hi as usize)
                        .filter(|&v| mask[if k == 0 { v * w + u } else { u * w + v }])
                        .count()
                })
                .collect();
            let mut best = 0;
            let mut pair = None;
            for (i, &l) in scores.iter().enumerate() {
                if (l as f64) < 0.32 * (a.hi - a.lo) {
                    continue;
                }
                for (j, &r) in scores.iter().enumerate().skip(i + 1) {
                    if ((j - i) as f64) < d * 0.012
                        || ((j - i) as f64) > d * 0.036
                        || (r as f64) < 0.32 * (a.hi - a.lo)
                    {
                        continue;
                    }
                    let value = l.min(r) * 2 + l + r;
                    if value > best {
                        best = value;
                        pair = Some((from as f64 + (i + j) as f64 / 2., ((j - i) as f64) / 2.));
                    }
                }
            }
            if let Some((u, half)) = pair {
                a.u = u;
                a.half = half;
            } else {
                a.half = 0.;
            }
        }
        let mut joined: Vec<Band> = vec![];
        for a in bands.drain(..) {
            if let Some(b) = joined
                .iter_mut()
                .find(|b| (a.u - b.u).abs() < d * 0.01 && a.lo - b.hi < d * 0.22)
            {
                b.hi = b.hi.max(a.hi);
                b.half = b.half.max(a.half);
            } else {
                joined.push(a);
            }
        }
        *bands = joined;
    }
    let double = |bands: &[Band]| {
        bands
            .iter()
            .filter(|l| l.half > d * 0.007 && l.hi - l.lo > d * 0.45)
            .count()
            >= 2
    };
    if double(&xs) && double(&ys) {
        for lines in [&mut xs, &mut ys] {
            lines.retain(|l| l.half > d * 0.007);
        }
    }
    let mut ring = outline(&xs, &ys, d);
    schwelle(&mut ring, mask, w, h, d);
    if room && !(double(&xs) && double(&ys)) {
        einzellinie(&mut ring, mask, w, h, d);
    }
    if ring.len() < 3 {
        if kontrast >= 80 {
            if let Some(umriss) = raumzug::einzelkontur(mask, w, h, None) {
                return Ok(umriss);
            }
        }
        return Err(
            "Kein geschlossener Umriss. Ausschnitt eingrenzen oder die Ecken selbst setzen.".into(),
        );
    }
    for k in 0..2 {
        let unten = ring.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let oben = ring.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        let quer = if k == 1 { &ys } else { &xs };
        if oben - unten < d * 0.25
            && quer.iter().any(|q| {
                (q.u < unten - d * 0.15 || q.u > oben + d * 0.15) && q.hi - q.lo > d * 0.18
            })
        {
            return Err("Es ist nur ein schmaler Teil des Plans geschlossen. Bitte den gewünschten Grundriss eingrenzen.".into());
        }
    }
    let mut lines = Lines {
        ring,
        ..Default::default()
    };
    if d < 220. {
        return Ok(lines);
    }
    if massiv(&mut lines, mask, w, h, d, room)? {
        return Ok(lines);
    }
    konturpruefung(&lines, mask, w, h, d)?;
    let paired = lines
        .edges()
        .filter(|[a, b]| {
            let (bands, k) = if a[0] == b[0] { (&xs, 0) } else { (&ys, 1) };
            bands.iter().any(|l| l.u == a[k] && l.half > d * 0.007)
        })
        .count()
        * 2
        >= lines.ring.len();
    if !room {
        for (k, bands) in [&xs, &ys].into_iter().enumerate() {
            for l in bands {
                if (l.hi - l.lo < d * 0.27 && l.half == 0.) || (paired && l.half < d * 0.007) {
                    continue;
                }
                let mut edge = if k == 0 {
                    [[l.u, l.lo], [l.u, l.hi]]
                } else {
                    [[l.lo, l.u], [l.hi, l.u]]
                };
                if lines.edges().take(lines.ring.len()).any(|[a, b]| {
                    (a[k] - l.u).abs() < d * 0.02
                        && (b[k] - l.u).abs() < d * 0.02
                        && a[1 - k].max(b[1 - k]) > l.lo
                        && a[1 - k].min(b[1 - k]) < l.hi
                }) {
                    continue;
                }
                let mut joined = 0;
                for p in &mut edge {
                    let across = if k == 0 { &ys } else { &xs };
                    if let Some(b) = across
                        .iter()
                        .filter(|b| b.reaches(l.u, d * 0.026) && (b.u - p[1 - k]).abs() < d * 0.035)
                        .min_by(|a, b| (a.u - p[1 - k]).abs().total_cmp(&(b.u - p[1 - k]).abs()))
                    {
                        p[1 - k] = b.u;
                        joined += 1;
                    }
                }
                let mid = [
                    (edge[0][0] + edge[1][0]) * 0.5,
                    (edge[0][1] + edge[1][1]) * 0.5,
                ];
                if joined == 2
                    && (l.hi - l.lo > d * 0.18)
                    && lines
                        .edges()
                        .take(lines.ring.len())
                        .filter(|[a, b]| {
                            a[0] > mid[0] && a[0] == b[0] && (a[1] > mid[1]) != (b[1] > mid[1])
                        })
                        .count()
                        % 2
                        == 1
                {
                    lines.inside.push(edge)
                }
            }
        }
    }
    // Eine Tür nahe dem Anschluss lässt manchmal nur einen kurzen Stummel
    // der Querwand stehen. Nur bei sichtbaren Strichen an beiden Enden ergänzen.
    if paired && !room {
        let original = lines.inside.clone();
        for edge in original {
            let k = usize::from(edge[0][0] == edge[1][0]);
            for p in edge {
                if lines
                    .edges()
                    .filter(|&e| dist(project(e, p).0, p) < 1.)
                    .count()
                    > 1
                {
                    continue;
                }
                let mut best = None;
                for [a, b] in lines.edges().take(lines.ring.len()) {
                    if a[1 - k] != b[1 - k] || p[k] < a[k].min(b[k]) || p[k] > a[k].max(b[k]) {
                        continue;
                    }
                    let mut q = p;
                    q[1 - k] = a[1 - k];
                    let n = dist(p, q) as usize;
                    if (n as f64) < d * 0.14 {
                        continue;
                    }
                    let r = (d * 0.017).ceil() as usize;
                    let mut hits = 0;
                    let mut gap = 0;
                    let mut longest = 0;
                    let mut center = 0;
                    for j in 0..n {
                        let v = (p[1 - k] + (q[1 - k] - p[1 - k]) * j as f64 / n as f64) as usize;
                        let u = p[k] as usize;
                        let ink = |s: usize| {
                            if k == 0 {
                                s < w && v < h && mask[v * w + s]
                            } else {
                                s < h && v < w && mask[s * w + v]
                            }
                        };
                        let margin = (r / 2).max(1);
                        if (u.saturating_sub(r)..=u.saturating_sub(margin)).any(ink)
                            && (u + margin..=u + r).any(ink)
                        {
                            hits += 1;
                            gap = 0;
                        } else {
                            gap += 1;
                            if gap > longest {
                                longest = gap;
                                center = j - gap / 2;
                            }
                        }
                    }
                    if hits * 10 >= n * 4
                        && longest as f64 > d * 0.05
                        && (longest as f64) < d * 0.22
                        && center > longest / 2 + r
                        && center + longest / 2 + r / 2 < n
                    {
                        best = Some((q, center as f64 / n as f64, longest as f64));
                    }
                }
                if let Some((q, t, width)) = best {
                    lines
                        .cuts
                        .push((lines.ring.len() + lines.inside.len(), t, width, false));
                    lines.inside.push([p, q]);
                }
            }
        }
    }
    let duenn = !paired && mask.iter().filter(|&&b| b).take(w*h/18).count() < w*h/18;
    for (i, [a, b]) in lines.edges().collect::<Vec<_>>().into_iter().enumerate() {
        if lines.cuts.iter().any(|c| c.0 == i) {
            continue;
        }
        let k = usize::from(a[1] == b[1]);
        let bands = if k == 0 { &xs } else { &ys };
        let Some(l) = bands
            .iter()
            .find(|l| l.u == a[k] && l.reaches((a[1 - k] + b[1 - k]) * 0.5, 0.))
        else {
            continue;
        };
        let n = dist(a, b) as usize;
        let r = (d * 0.005).ceil() as i32;
        let mut start = 0;
        let mut state = 0;
        let mut kinds = vec![];
        for j in 0..=n {
            let v = (a[1 - k] + (b[1 - k] - a[1 - k]) * j as f64 / n.max(1) as f64).round() as i32;
            let at = |u: i32| {
                let (x, y) = if k == 0 { (u, v) } else { (v, u) };
                x >= 0
                    && y >= 0
                    && x < w as i32
                    && y < h as i32
                    && mask[y as usize * w + x as usize]
            };
            // Ein Fenster braucht einen eigenen Strich im Kern und helle
            // Zwischenräume zu beiden Flanken. Eine leicht versetzte Wandkante
            // oder eine geschwärzte Wand erfüllt diese Bedingung nicht.
            let kernstrich = || {
                let mitte = l.u.round() as i32;
                let halbe = l.half.round() as i32;
                let innen = (l.half * 0.44).round().max(1.) as i32;
                (-innen..=innen).any(|s| {
                    at(mitte + s)
                        && (-halbe..s).any(|q| !at(mitte + q))
                        && (s + 1..=halbe).any(|q| !at(mitte + q))
                })
            };
            let wide = (l.half.round() as i32 + r).max(r * 2);
            let typ = if j == n {
                0
            } else if !(-wide..=wide).any(|s| at(l.u.round() as i32 + s)) {
                1
            } else if paired && l.half > r as f64 * 1.35 && kernstrich() {
                2
            } else {
                0
            };
            kinds.push(typ);
        }
        // Kleine Aussetzer durch Kreuzungen mit Raster und Türbogen überbrücken.
        for j in 0..n {
            if kinds[j] != 0 {
                continue;
            }
            let next = (j + 1..(j + 2 * r as usize + 2).min(n)).find(|&q| kinds[q] != 0);
            if j > 0 && next.is_some_and(|q| kinds[q] == kinds[j - 1]) {
                kinds[j] = kinds[j - 1];
            }
        }
        for (j, typ) in kinds.into_iter().enumerate() {
            if typ != state {
                let width = (j - start) as f64;
                if state != 0
                    && (state != 2 || i < lines.ring.len())
                    && start > r as usize
                    && j < n
                    && (!room || paired)
                    && (paired || !duenn)
                    && width > d * 0.065
                    && width < d * 0.4
                {
                    lines
                        .cuts
                        .push((i, (start + j) as f64 / (2. * n as f64), width, state == 2))
                }
                start = j;
                state = typ;
            }
        }
    }
    if room {
        tuerzeichen(&mut lines, mask, w, h, d)
    }
    if duenn {raumzug::kontur::offene_stellen(&mut lines,mask,w,h);}
    Ok(lines)
}
