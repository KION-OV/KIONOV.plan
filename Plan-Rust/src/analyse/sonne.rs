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
use super::rechenstand::{lauf, parameter, REGEL};
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};

const STAND: (&str, u32) = ("Sonnenstand mit Zeitgleichung", 1);
const STAB: (&str, u32) = ("Stabschatten", 1);
const RASTER: (&str, u32) = ("Direktbesonnung im 3 × 3-Raster", 1);
pub(super) const VERFAHREN: [Verfahren; 3] = [
    Verfahren {
        name: STAND.0,
        version: STAND.1,
        rechne: position,
    },
    Verfahren {
        name: STAB.0,
        version: STAB.1,
        rechne: stab,
    },
    Verfahren {
        name: RASTER.0,
        version: RASTER.1,
        rechne: raster,
    },
];

fn position(w: &Werte) -> Result<Ausgabe, String> {
    let lat = w.get("sonne/breitengrad", "°")?;
    let lon = w.get("sonne/laengengrad", "°")?;
    let angle = w.get("sonne/nordwinkel", "°")?;
    let h = w.get("sonne/stunde", "h")?;
    let min = w.get("sonne/minute", "min")?;
    let offset = w.get("sonne/utc", "h")?;
    let n = w.get("sonne/sonnendatum", "d")?;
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
    let mut out = Ausgabe::default();
    out.wert("hoehe", z.clamp(-1., 1.).asin().to_degrees())
        .wert("azimut", east.atan2(north).to_degrees().rem_euclid(360.))
        .wert("nord", angle)
        .wert("x", dir.x)
        .wert("y", dir.y)
        .wert("z", z);
    Ok(out)
}

fn strahl(w: &Werte) -> Result<V, String> {
    Ok([
        w.get("sonnenstand.x", "1")?,
        w.get("sonnenstand.y", "1")?,
        w.get("sonnenstand.z", "1")?,
    ])
}

fn stab(w: &Werte) -> Result<Ausgabe, String> {
    let [x, y, z] = strahl(w)?;
    let pole = w.get("sonne/stab", "m")?;
    let p = shadow(Pt::new(x, y), z, pole);
    let mut out = Ausgabe::default();
    out.wert("x", p.x)
        .wert("y", p.y)
        .wert("laenge", p.dist(Pt::default()))
        .wert("stab", pole);
    Ok(out)
}

fn szene(m: &Model, doc: &Doc, b: &Book) -> Result<(Vec<Triangle>, Vec<Triangle>), String> {
    if !m.gaps.is_empty() || m.zones.is_empty() {
        return Err("Zonenmodell für die Verschattung schließen.".into());
    }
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
    Ok((walls, site))
}
fn fenster(m: &Model) -> impl Iterator<Item = (&huelle::Face, &huelle::Opening, String)> {
    m.faces.iter().filter(|f| f.to.is_none()).flat_map(|f| {
        f.openings
            .iter()
            .filter(|o| o.kind == crate::kern::Kind::Window)
            .map(move |o| {
                (
                    f,
                    o,
                    format!("licht/{}", hash(&(&f.token, f.a, f.b, &o.token))),
                )
            })
    })
}

pub(super) fn ergaenzen(r: &mut Rechenmodell, m: &Model, s: &Settings, d: &Doc, b: &Book) {
    let mut keys = Vec::new();
    for (i, name) in [
        "breitengrad",
        "laengengrad",
        "nordwinkel",
        "stunde",
        "minute",
        "utc",
    ]
    .iter()
    .enumerate()
    {
        parameter(r, &mut keys, s, 3, i, &format!("sonne/{name}"));
    }
    if let Ok(n) = day(&s.date) {
        let key = "sonne/sonnendatum";
        r.eingabe(key, Eingabe::neu(Art::Randbedingung, n, "d", key, &s.date));
        keys.push(key.into());
    }
    r.schritt(
        "sonnenstand",
        STAND,
        REGEL,
        keys,
        &[
            ("hoehe", "°"),
            ("azimut", "°"),
            ("nord", "°"),
            ("x", "1"),
            ("y", "1"),
            ("z", "1"),
        ],
    );
    let beam = || {
        vec![
            "sonnenstand.x".into(),
            "sonnenstand.y".into(),
            "sonnenstand.z".into(),
        ]
    };
    let mut keys = beam();
    parameter(r, &mut keys, s, 3, 6, "sonne/stab");
    r.schritt(
        "stabschatten",
        STAB,
        REGEL,
        keys,
        &[("x", "m"), ("y", "m"), ("laenge", "m"), ("stab", "m")],
    );
    let mut keys = beam();
    // Ein gemeinsamer Geometriebeleg für alle Öffnungen. Die Reihenfolge
    // der Dreiecke ist für den Schnitt mit einem Strahl unerheblich.
    let mut aufbau = || -> Result<(), String> {
        if fenster(m).next().is_none() {
            return Err("Keine Außenfenster im geschlossenen Zonenmodell.".into());
        }
        let (walls, site) = szene(m, d, b)?;
        for (k, mut ts) in [("licht/huellkoerper", walls), ("licht/standort", site)] {
            ts.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut input = Eingabe::neu(Art::Geometrie, ts.len() as f64, "1", k, &hash(&ts));
            input.dreiecke_m = ts;
            r.eingabe(k, input);
            keys.push(k.into());
        }
        for (f, o, key) in fenster(m) {
            let token = b.identity.key(&format!("item/{}", o.id));
            for (name, v, u) in [
                ("flaeche", o.area, "m²"),
                ("ax", o.a.x, "m"),
                ("ay", o.a.y, "m"),
                ("bx", o.b.x, "m"),
                ("by", o.b.y, "m"),
                ("nx", f.outward.x, "1"),
                ("ny", f.outward.y, "1"),
                ("wanddicke", f.thickness, "m"),
                ("bruestung", o.sill, "m"),
                ("hoehe", o.height, "m"),
                ("niveau", m.zones[f.from].z, "m"),
            ] {
                let k = format!("{key}/{name}");
                if r.eingaben.contains_key(&k) {
                    return Err("Fensterabschnitt nicht eindeutig.".into());
                }
                r.eingabe(
                    &k,
                    Eingabe::neu(Art::Geometrie, v, u, &token, &hash(&(name, v, u))),
                );
                keys.push(k);
            }
        }
        Ok(())
    };
    if let Err(grund) = aufbau() {
        // Ein fehlendes Raster darf kein gültiges Nullergebnis liefern.
        r.eingaben.retain(|k, _| !k.starts_with("licht/"));
        keys = beam();
        let k = "licht/grundlage";
        r.eingabe(
            k,
            Eingabe::neu(Art::Geometrie, m.gaps.len() as f64, "1", k, &grund),
        );
        keys.push(k.into());
    }
    keys.sort();
    r.schritt(
        "besonnung",
        RASTER,
        REGEL,
        keys,
        &[("frei", "m²"), ("standort", "m²"), ("dreiecke", "1")],
    );
}

fn raster(w: &Werte) -> Result<Ausgabe, String> {
    if let Some(i) = w.0.get("licht/grundlage") {
        return Err(i.herkunft.stand.clone());
    }
    let beam = strahl(w)?;
    let dir = Pt::new(beam[0], beam[1]);
    let mesh = |k: &str| -> Result<&[Triangle], String> {
        let n = w.get(k, "1")?;
        let ts = &w.0[k].dreiecke_m;
        if ts.len() as f64 != n {
            return Err(format!("Geometrie für {k} fehlt."));
        }
        Ok(ts)
    };
    let walls = mesh("licht/huellkoerper")?;
    let site = mesh("licht/standort")?;
    let mut out = Ausgabe::default();
    let (mut clear, mut total) = (0., 0.);
    for key in w.schluessel().filter_map(|k| k.strip_suffix("/flaeche")) {
        let get = |name: &str, u: &str| w.get(&format!("{key}/{name}"), u);
        let a = Pt::new(get("ax", "m")?, get("ay", "m")?);
        let b = Pt::new(get("bx", "m")?, get("by", "m")?);
        let outward = Pt::new(get("nx", "1")?, get("ny", "1")?);
        let thickness = get("wanddicke", "m")?;
        let z = get("niveau", "m")? + get("bruestung", "m")?;
        let height = get("hoehe", "m")?;
        let area = get("flaeche", "m²")?;
        let (mut base, mut visible) = (0., 0.);
        if huelle::dot(dir, outward) > 0. {
            for x in 0..3 {
                for y in 0..3 {
                    let p =
                        a + (b - a) * ((x as f64 + 0.5) / 3.) + outward * (0.5 * thickness + 1e-4);
                    let point = xyz(p, z + height * (y as f64 + 0.5) / 3.);
                    if walls.iter().any(|t| hit(point, beam, t)) {
                        continue;
                    }
                    base += area / 9.;
                    if !site.iter().any(|t| hit(point, beam, t)) {
                        visible += area / 9.;
                    }
                }
            }
        }
        out.zwischenwert(&format!("{key}/frei"), base, "m²")
            .zwischenwert(&format!("{key}/standort"), visible, "m²");
        clear += base;
        total += visible;
    }
    out.wert("frei", clear)
        .wert("standort", total)
        .wert("dreiecke", site.len() as f64);
    Ok(out)
}

pub(super) fn lesen(m: &Model, r: &Rechenstand) -> Result<Sun, String> {
    let pos = lauf(r, "sonnenstand")?;
    let stab = lauf(r, "stabschatten")?;
    let raster = lauf(r, "besonnung")?;
    let mut windows = Vec::new();
    for (f, o, key) in fenster(m) {
        let value = |name: &str| {
            raster
                .zwischenwerte
                .get(&format!("{key}/{name}"))
                .map(|x| x.0)
                .ok_or("Fensterbeleg fehlt.")
        };
        windows.push(Window {
            id: o.id,
            zone: f.from,
            center: (o.a + o.b) * 0.5,
            area_m2: o.area,
            base_m2: value("frei")?,
            site_m2: value("standort")?,
        });
    }
    Ok(Sun {
        altitude_deg: pos.werte["hoehe"].0,
        azimuth_deg: pos.werte["azimut"].0,
        north_deg: pos.werte["nord"].0,
        pole_m: stab.werte["stab"].0,
        shadow: Pt::new(stab.werte["x"].0, stab.werte["y"].0),
        windows,
        reference_triangles: raster.werte["dreiecke"].0 as usize,
        clear_m2: raster.werte["frei"].0,
        site_m2: raster.werte["standort"].0,
    })
}

#[cfg(test)]
pub(super) fn calculate(m: &Model, s: &Settings, d: &Doc, b: &Book) -> Result<Sun, String> {
    let mut r = Rechenmodell::default();
    ergaenzen(&mut r, m, s, d, b);
    let mut stand = Rechenstand::default();
    stand.uebernehme(r)?;
    stand.rechne(&VERFAHREN)?;
    lesen(m, &stand)
}
