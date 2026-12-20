//! Messung und unabhängige Kontrollpunkte für einen neuen Gebäudeentwurf.
use super::*;

/// Sprach- und Textauftrag. Ein Abstand zum Gelände ist nie die Brüstung
/// ab Geschossbezug. Explizite Einheiten und nur ein Mindestmaß zulassen.
pub(crate) fn window_minimum(line: &str) -> Result<Option<f64>,String> {
    let low = line.to_lowercase().replace(',', ".");
    let words: Vec<_> = low.split_whitespace()
        .map(|w| w.trim_end_matches([':', ';', '!', '?', '.'])).collect();
    let mut result = None;
    for (index, key) in words.iter().enumerate() {
        if !matches!(*key, "geländeabstand" | "mindestens" | "almeno") { continue; }
        if *key != "geländeabstand" && !words[..index].iter().rev().take(7)
            .any(|w| w.starts_with("fenster") || w.starts_with("finestr")) { continue; }
        let args = &words[index+1..];
        let raw = args.first().copied().unwrap_or("");
        let end = raw.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(raw.len());
        let (unit, rest) = if end == raw.len() {
            (args.get(1).copied().unwrap_or(""), args.get(2..).unwrap_or_default())
        } else { (&raw[end..], &args[1..]) };
        if *key != "geländeabstand" && !matches!(rest,
            ["über", "dem", "gelände" | "bestandsgelände", ..]
            | ["über", "gelände" | "bestandsgelände", ..]
            | ["sopra", "il", "terreno", ..] | ["dal", "terreno", ..]) { continue; }
        let factor = match unit {
            "mm" | "millimeter" | "millimetri" => 1000.,
            "cm" | "zentimeter" | "centimetri" => 100.,
            "m" | "meter" | "metri" => 1.,
            _ => return Err("Geländeabstand in mm, cm oder m angeben.".into()),
        };
        if raw.starts_with('.') { return Err("Zahl mit führender Null angeben.".into()); }
        let v = raw[..end].parse::<f64>().map_err(|_| "Geländeabstand als Zahl angeben.")? / factor;
        if !v.is_finite() || v <= 0. || result.replace(v).is_some() {
            return Err("Genau einen positiven Geländeabstand angeben.".into());
        }
    }
    Ok(result)
}

/// Kleinste ganzzahlige Brüstung in mm über dem Geschossbezug. Der
/// ungünstigste Abstand gilt für die gesamte Außenkante im Bestands-TIN.
/// Der bestehende Wert bleibt unverändert, wenn er bereits genügt.
pub(crate) fn raised_sill(
    window: &Item, wall_height: f64, gap: [f64; 2], minimum: f64, it: bool,
) -> Result<Option<u16>, String> {
    let [low, high] = gap;
    if window.kind != Kind::Window || ![low, high, minimum, window.sill, window.height, wall_height]
        .iter().all(|n| n.is_finite()) || low > high || minimum <= 0. || window.sill < 0.
        || window.height <= 0. || window.sill + window.height > wall_height + 1e-9 {
        return Err(if it { "Verifica finestra, quota e distanza minima." }
            else { "Fenster, Höhenbezug und Mindestabstand prüfen." }.into());
    }
    if low + 1e-9 >= minimum { return Ok(None); }
    // Ein Nanometer Toleranz fängt Rundungsreste des Höhenbezugs ab.
    let mm = ((window.sill + minimum - low - 1e-9) * 1000.).ceil();
    if mm > u16::MAX as f64 || mm / 1000. + window.height > wall_height + 1e-9 {
        return Err(if it { format!("Finestra #{} · La sommità supererebbe la parete. Altezza invariata.", window.id) }
            else { format!("Fenster #{} · Die Oberkante läge über der Wand. Fensterhöhe bleibt erhalten.", window.id) });
    }
    Ok(Some(mm as u16))
}

pub(crate) struct Survey {
    terrain: Terrain,
    triangles: Vec<[usize; 3]>,
    pub datum: f64,
    pub checks: usize,
    pub xy: Vec<(String, f64)>,
    pub max_mm: f64,
    pub tolerance_mm: f64,
}
impl Survey {
    pub fn read(data: &str, checks: &str, source: String) -> Result<Self, String> {
        let terrain = Terrain::parse(data, source)?;
        let triangles = terrain.triangulate()?;
        let mut heights = String::new();
        let mut anchors = Vec::new();
        let mut xy: Vec<(String, f64)> = Vec::new();
        for (i, row) in checks.trim_start_matches('\u{feff}').lines().enumerate() {
            let fields: Vec<_> = row.split(';').map(str::trim).collect();
            if fields.first() != Some(&"L") {
                heights.push_str(row);
            } else {
                let ["L", code, x, y] = fields.as_slice() else {
                    return Err(format!("Zeile {} · L;ID;X;Y erwartet.", i + 1));
                };
                let point = terrain
                    .points
                    .iter()
                    .find(|q| q.code == *code)
                    .ok_or_else(|| format!("Zeile {} · Unbekannter Lagepunkt.", i + 1))?;
                let num = |s: &str| {
                    s.replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && v.abs() <= 1e5)
                        .ok_or_else(|| format!("Zeile {} · Ungültige Lage.", i + 1))
                };
                let target = Pt::new(num(x)?, num(y)?);
                if xy.len() >= 256
                    || xy.iter().any(|(id, _)| id == *code)
                    || anchors
                        .iter()
                        .any(|&(_, p): &(Pt, Pt)| p.dist(target) < 1e-5)
                {
                    return Err(
                        "Maximal 256 verschiedene Lagepunkte mit eindeutigen Kennungen wählen."
                            .into(),
                    );
                }
                anchors.push((point.p, target));
                xy.push((point.code.clone(), point.p.dist(target) * 1000.));
            }
            heights.push('\n');
        }
        if !anchors.is_empty() {
            let area = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if !anchors.iter().skip(2).any(|&(p, q)| {
                let a = area(anchors[0].0, anchors[1].0, p);
                let b = area(anchors[0].1, anchors[1].1, q);
                a.abs() > 1e-6 && b.abs() > 1e-6 && a.signum() == b.signum()
            }) {
                return Err("Für die Lage drei nicht kollineare Festpunkte mit gleicher Orientierung wählen.".into());
            }
        }
        xy.sort_by(|a, b| b.1.total_cmp(&a.1));
        let controls = hanghaus::check_points(&terrain, &heights)?;
        if controls.len() < 2 {
            return Err("Mindestens zwei unabhängige Kontrollpunkte wählen.".into());
        }
        let max_mm = controls
            .iter()
            .map(|q| q.error_mm().abs())
            .fold(0., f64::max);
        let datum = (terrain.points.iter().map(|q| q.z).sum::<f64>() / terrain.points.len() as f64
            * 1000.)
            .round()
            / 1000.;
        Ok(Self {
            terrain,
            triangles,
            datum,
            checks: controls.len(),
            xy,
            max_mm,
            tolerance_mm: 20.,
        })
    }
    pub fn boundary(&self) -> Vec<Pt> {
        self.terrain.plot()
    }
    pub fn level(&self, p: Pt) -> Option<f64> {
        self.terrain.height(&self.triangles, p)
    }
    /// Höhenextrema entlang der Öffnung. In jedem Geländedreieck ist Z linear.
    /// Nicht über ungemessene Abschnitte einer konkaven Grenze interpolieren.
    pub fn edge_levels(&self, a: Pt, b: Pt) -> Option<[f64; 2]> {
        self.terrain.edge_levels(&self.triangles, a, b)
    }
}

impl Terrain {
    fn edge_levels(&self, triangles: &[[usize; 3]], a: Pt, b: Pt) -> Option<[f64; 2]> {
        if a.dist(b) <= 1e-8 { return None; }
        let mut spans = Vec::new();
        for tri in triangles {
            let weights = |p: Pt| {
                let [x,y,z] = tri.map(|i| self.points[i].p - p);
                let cross = |u: Pt, v: Pt| u.x * v.y - u.y * v.x;
                let area = cross(y-x,z-x);
                [cross(y,z)/area, cross(z,x)/area, cross(x,y)/area]
            };
            let (left, right) = (weights(a), weights(b));
            let (mut lo, mut hi) = (0_f64, 1_f64);
            for (u,v) in left.into_iter().zip(right) {
                if u < -1e-10 && v < -1e-10 {
                    hi = -1.;
                    break;
                }
                if u < -1e-10 { lo = lo.max(u / (u-v)); }
                if v < -1e-10 { hi = hi.min(u / (u-v)); }
            }
            if lo <= hi {
                let height = |t: f64| (0..3).map(|k| {
                    let z = self.points[tri[k]].z;
                    (left[k] + t * (right[k] - left[k])) * z
                }).sum::<f64>();
                spans.push((lo,hi,height(lo),height(hi)));
            }
        }
        spans.sort_by(|x,y| x.0.total_cmp(&y.0));
        let (mut end, mut low, mut high) = (0_f64, f64::INFINITY, f64::NEG_INFINITY);
        for (lo,hi,z0,z1) in spans {
            if lo > end + 1e-9 { return None; }
            end = end.max(hi);
            low = low.min(z0.min(z1));
            high = high.max(z0.max(z1));
        }
        (end >= 1. - 1e-9 && low.is_finite() && high.is_finite()).then_some([low,high])
    }

}

impl Site {
    /// Übernommene Entwürfe und manuell gezeichnete Geschosse. Die Außenkante
    /// folgt der aktuellen Hülle, auch wenn die Wand andersherum gezeichnet ist.
    pub(crate) fn opening_gap(&self, doc: &Doc, opening: &Item, floor_z: f64) -> Option<[f64; 2]> {
        let terrain = self.land.as_ref()?;
        // Eine reine Katasterkontur erhält intern durchgehend Z=0.
        // Ohne unterscheidbare Höhendaten keine Geländeaussage.
        if !opening.kind.is_opening() || terrain.points.iter().all(|n| n.z == 0.) {
            return None;
        }
        let wall = doc.items.iter().find(|i| i.id == opening.host && i.kind == Kind::Wall)?;
        let ring = crate::platte::opening_outline(doc,opening.a,opening.b).ok()?;
        let (&a, &b) = ring.iter().zip(ring.iter().cycle().skip(1)).find(|&(&a,&b)| {
            terrain::on(opening.a, a, b) && terrain::on(opening.b, a, b)
        })?;
        // umriss liefert einen positiv orientierten Umring.
        let offset = Pt::new(b.y-a.y, a.x-b.x) * (0.5 * wall.thick / a.dist(b));
        let tin = terrain.triangulate().ok()?;
        let [lo, hi] = terrain.edge_levels(&tin, opening.a + offset, opening.b + offset)?;
        let z = self.datum + floor_z + opening.sill;
        Some([z-hi,z-lo])
    }
}

impl Survey {
    pub fn site(&self) -> Result<Site, String> {
        if !(0.1..=1000.).contains(&self.tolerance_mm) || self.max_mm > self.tolerance_mm + 1e-7 {
            return Err(format!("Höhenkontrolle {:.1} mm außerhalb der Vorgabe. Lage, Achsen und Höhenbezug prüfen.",self.max_mm));
        }
        if let Some((id, d)) = self.xy.first() {
            if *d > self.tolerance_mm + 1e-7 {
                return Err(format!("Lagekontrolle {id} · {d:.1} mm außerhalb der Vorgabe. Bezug und Achsen prüfen."));
            }
        }
        let site = Site {
            land: Some(self.terrain.clone()),
            datum: self.datum,
            show_land: true,
            ..Default::default()
        };
        site.validate()?;
        Ok(site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kantenprofil_mit_bruchlinie_und_luecke() {
        let data = "P;A;0;0;0\nP;B;1;0;2\nP;C;4;0;0\nP;D;4;4;0\nP;E;1;4;2\nP;F;0;4;0\nG;A;B;C;D;E;F\nB;B;E";
        let terrain = Terrain::parse(data,"Test".into()).unwrap();
        let mut s = Survey { triangles: terrain.triangulate().unwrap(), terrain,
            datum: 0., checks: 0, xy: vec![], max_mm: 0., tolerance_mm: 20. };
        let (a,b) = (Pt::new(0.,2.),Pt::new(4.,2.));
        assert!(s.level(Pt::new(2.,2.)).unwrap() < 1.5);
        for (start,end) in [(a,b),(b,a)] {
            let [lo,hi] = s.edge_levels(start,end).unwrap();
            assert!(lo.abs() < 1e-8 && (hi-2.).abs() < 1e-8);
        }
        assert_eq!(s.edge_levels(Pt::new(1.,0.), Pt::new(1.,4.)), Some([2.,2.]));
        assert!(s.edge_levels(a,a).is_none());
        // Eine Einbuchtung zwischen Anfang und Mitte lässt alle drei Stichproben gültig.
        let notch = "P;A;0;0;0\nP;B;0.5;0;0\nP;C;0.5;3;0\nP;D;1.5;3;0\nP;E;1.5;0;0\nP;F;4;0;0\nP;G;4;4;0\nP;H;0;4;0\nG;A;B;C;D;E;F;G;H";
        s.terrain = Terrain::parse(notch,"Einbuchtung".into()).unwrap();
        s.triangles = s.terrain.triangulate().unwrap();
        for p in [a, Pt::new(2.,2.), b] { assert!(s.level(p).is_some()); }
        assert!(s.edge_levels(a,b).is_none());
    }
}
