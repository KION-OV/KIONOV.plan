//! Geometrische Näherung. Die Sonnenuhr berücksichtigt Längengrad und Zeitgleichung.
//! Am Öffnungsraster zählen direkt sichtbare Sonnenstrahlen, kein diffuses Licht.
use super::*;
use std::f64::consts::TAU;
type V = [f64; 3];
type Triangle = [V; 3];
#[derive(Serialize, Debug)]
pub(super) struct Sun {
    pub altitude_deg: f64,
    pub azimuth_deg: f64,
    pub north_deg: f64,
    pub pole_m: f64,
    pub shadow: Pt,
    pub windows: Vec<Window>,
    pub reference_triangles: usize,
    pub clear_m2: f64,
    pub site_m2: f64,
}
#[derive(Serialize, Debug)]
pub(super) struct Window {
    pub id: u32,
    pub zone: usize,
    pub center: Pt,
    pub area_m2: f64,
    pub base_m2: f64,
    pub site_m2: f64,
}
fn xyz(p: Pt, z: f64) -> V {
    [p.x, p.y, z]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(super) fn hit(o: V, d: V, t: &Triangle) -> bool {
    let e = sub(t[1], t[0]);
    let f = sub(t[2], t[0]);
    let h = cross(d, f);
    let det = dot(e, h);
    if det.abs() < 1e-10 {
        return false;
    }
    let v = sub(o, t[0]);
    let u = dot(v, h) / det;
    if !(-1e-9..=1.000000001).contains(&u) {
        return false;
    }
    let q = cross(v, e);
    let w = dot(d, q) / det;
    w >= -1e-9 && u + w <= 1.000000001 && dot(f, q) / det > 1e-5
}
fn day(date: &str) -> Result<f64, String> {
    if !crate::ausgabe::date_ok(date) {
        return Err("Sonnendatum als JJJJ-MM-TT ergänzen.".into());
    }
    let leap = crate::ausgabe::date_ok(&format!("{}-02-29", &date[..4]));
    let m = date[5..7].parse::<usize>().unwrap();
    let d = date[8..].parse::<usize>().unwrap();
    Ok(
        ([0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m - 1]
            + d
            + usize::from(leap && m > 2)) as f64,
    )
}
pub(super) fn rotate(east: f64, north: f64, angle: f64) -> Pt {
    let (s, c) = angle.to_radians().sin_cos();
    Pt::new(east * c + north * s, east * s - north * c)
}
pub(super) fn shadow(p: Pt, z: f64, height: f64) -> Pt {
    p * (-height / z)
}
/// BIM-13: Wandköpfe unter dem Dach, Giebel und Attika. Rahmen und Glas der
/// Giebelfenster zählen nicht.
pub(super) fn dachwaende(doc: &Doc, b: &Book) -> Vec<Triangle> {
    use crate::baukoerper::dach::wand;
    wand::koepfe(doc, b)
        .iter()
        .flat_map(|k| wand::dreiecke(&k.huelle, wand::hoehe_von(b, k.ix), [0; 3]))
        .map(|f| f.points.map(|(p, z)| xyz(p, z)))
        .collect()
}
pub(super) fn calculate(m: &Model, s: &Settings, doc: &Doc, b: &Book) -> Result<Sun, String> {
    let [lat, lon, angle, h, min, offset, pole] = s.values(3)?;
    let n = day(&s.date)?;
    if !m.gaps.is_empty() {
        return Err("Zonenmodell für die Verschattung schließen.".into());
    }
    let phi = lat.to_radians();
    let delta = (23.45 * (TAU * (284. + n) / 365.).sin()).to_radians();
    let v = TAU * (n - 81.) / 364.;
    let eq = 9.87 * (2. * v).sin() - 7.53 * v.cos() - 1.5 * v.sin();
    let omega = (((h - offset) * 60. + min + 4. * lon + eq) / 4. - 180.).to_radians();
    let east = -delta.cos() * omega.sin();
    let north = phi.cos() * delta.sin() - phi.sin() * delta.cos() * omega.cos();
    let z = phi.sin() * delta.sin() + phi.cos() * delta.cos() * omega.cos();
    if z <= 1e-5 {
        return Err("Die Sonne steht am oder unter dem Horizont.".into());
    }
    let dir = rotate(east, north, angle);
    let beam = xyz(dir, z);
    let mut walls = Vec::<Triangle>::new();
    let mut count = 0usize;
    // opake Hüllkörper für die Eigenverschattung. Ein Strahl startet an der Außenkante.
    for f in m.faces.iter().filter(|f| f.to.is_none()) {
        let zone = &m.zones[f.from];
        let a = f.a + f.outward * (0.5 * f.thickness);
        let b = f.b + f.outward * (0.5 * f.thickness);
        let low = zone.z;
        let high = low + zone.height;
        walls.push([xyz(a, low), xyz(b, low), xyz(b, high)]);
        walls.push([xyz(b, high), xyz(a, high), xyz(a, low)]);
        count += f.openings.len();
    }
    if let Some(h) = &b.house {
        for (ix, l) in h.levels.iter().enumerate() {
            let z = h.z(ix);
            walls.extend(
                crate::platte::dreiecke(&l.plate.outline)
                    .into_iter()
                    .map(|t| t.map(|p| xyz(p, z))),
            );
        }
        walls.extend(
            crate::platte::dreiecke(&h.roof.outline)
                .into_iter()
                .map(|t| t.map(|p| xyz(p, h.top()))),
        );
    }
    walls.extend(
        b.volumes
            .mesh(b, 0., true)
            .iter()
            .map(|f| f.points.map(|(p, z)| xyz(p, z))),
    );
    walls.extend(dachwaende(doc, b)); // BIM-13
    let site: Vec<_> = b
        .site
        .mesh()
        .iter()
        .map(|f| f.points.map(|(p, z)| xyz(p, z)))
        .collect();
    if (walls.len() + site.len()).saturating_mul(9 * count) > 24_000_000 {
        return Err("Zu viele Flächen für das Fensterraster. Standortreferenz reduzieren.".into());
    }
    let mut out = Sun {
        altitude_deg: z.clamp(-1., 1.).asin().to_degrees(),
        azimuth_deg: east.atan2(north).to_degrees().rem_euclid(360.),
        north_deg: angle,
        pole_m: pole,
        shadow: shadow(dir, z, pole),
        windows: Vec::new(),
        reference_triangles: site.len(),
        clear_m2: 0.,
        site_m2: 0.,
    };
    for f in m.faces.iter().filter(|f| f.to.is_none()) {
        for o in f
            .openings
            .iter()
            .filter(|o| o.kind == crate::kern::Kind::Window)
        {
            let mut w = Window {
                id: o.id,
                zone: f.from,
                center: (o.a + o.b) * 0.5,
                area_m2: o.area,
                base_m2: 0.,
                site_m2: 0.,
            };
            if huelle::dot(dir, f.outward) > 0. {
                for x in 0..3 {
                    for y in 0..3 {
                        let p = o.a
                            + (o.b - o.a) * ((x as f64 + 0.5) / 3.)
                            + f.outward * (0.5 * f.thickness + 1e-4);
                        let point = xyz(
                            p,
                            m.zones[f.from].z + o.sill + o.height * (y as f64 + 0.5) / 3.,
                        );
                        if walls.iter().any(|t| hit(point, beam, t)) {
                            continue;
                        }
                        w.base_m2 += o.area / 9.;
                        if !site.iter().any(|t| hit(point, beam, t)) {
                            w.site_m2 += o.area / 9.;
                        }
                    }
                }
            }
            out.clear_m2 += w.base_m2;
            out.site_m2 += w.site_m2;
            out.windows.push(w);
        }
    }
    Ok(out)
}
