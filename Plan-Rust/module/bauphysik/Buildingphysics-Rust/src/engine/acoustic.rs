//! Geometric room acoustics, octave-band energy model. All levels are unweighted.
mod assemblies;
use super::{Cancel, light::Map, room::*};
use crate::model::*;
use anyhow::{Result, ensure};
use assemblies::{Paths, Surfaces};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
const SPEED: f64 = 343.;
const DT: f64 = 0.01;
const COUNT: usize = 1201;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reflection {
    pub via: Option<[f64; 3]>,
    pub length: f64,
    pub arrival_ms: f64,
    pub strength_db: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Band {
    pub hz: i32,
    pub area: f64,
    pub rt: Option<f64>,
    pub diffuse_s: f64,
    pub decay: Vec<f64>,
    pub air: Option<f64>,
    pub impact: Option<f64>,
    pub plant: Option<f64>,
    #[serde(default)]
    pub plant_air: Option<f64>,
    #[serde(default)]
    pub plant_solid: Option<f64>,
    pub outdoor: Option<f64>,
    pub glass: Option<f64>,
    pub composite: Option<f64>,
    pub room_db: Option<f64>,
    #[serde(default)]
    pub path_share: Option<[f64; 5]>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sound {
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub contacts:Vec<Contact>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub pairs:Vec<Pair>,
    pub bands: Vec<Band>,
    pub paths: Vec<Reflection>,
    pub map: Map,
    pub source: [f64; 3],
    pub receiver: [f64; 3],
    pub volume: f64,
    pub rays: usize,
    pub adjacent: Option<usize>,
    pub above: Option<usize>,
    pub window_area: f64,
    pub facade_area: f64,
}
/// Level transfer used per band with a known effective reduction index.
pub fn receiving_level(source: f64, reduction: f64, area: f64, absorption: f64) -> f64 {
    source - reduction + db(area / absorption)
}
fn db(w: f64) -> f64 {
    10. * w.max(1e-14).log10()
}
fn ratio(l: f64) -> f64 {
    10f64.powf(l / 10.)
}
fn alpha(a: &Acoustics, kind: Surface, i: usize) -> f64 {
    match kind {
        Surface::Wall => a.absorption[i],
        Surface::Glass => 0.6 * a.absorption[i],
        Surface::Floor => a.floor[i],
        Surface::Ceiling => {
            a.absorption[i] * (1. - a.ceiling_fraction) + a.ceiling[i] * a.ceiling_fraction
        }
    }
}
fn line_slope(series: &[f64]) -> Option<f64> {
    let (mut n, mut sx, mut sy, mut xx, mut xy) = (0., 0., 0., 0., 0.);
    for (i, &y) in series.iter().enumerate() {
        if (-35.0..=-5.0).contains(&y) {
            let x = i as f64 * DT;
            n += 1.;
            sx += x;
            sy += y;
            xx += x * x;
            xy += x * y;
        }
    }
    if n < 4. || series.last().copied().unwrap_or(0.) > -35. {
        return None;
    }
    let slope = (n * xy - sx * sy) / (n * xx - sx * sx);
    (slope < -1e-6).then_some(-60. / slope)
}
fn decay(
    room: &Room,
    surfaces: &Surfaces,
    a: &Acoustics,
    src: DVec3,
    stop: &Cancel,
) -> Result<Vec<Vec<f64>>> {
    let mut losses = vec![vec![0.; COUNT]; 7];
    let mut rng = Rng(414);
    for i in 0..a.rays {
        if i % 16 == 0 {
            stop.check()?
        }
        let phi = i as f64 * TAU * 0.618033988749895;
        let z = 2. * (i as f64 + 0.5) / a.rays as f64 - 1.;
        let rad = (1. - z * z).sqrt();
        let mut d = DVec3::new(rad * phi.cos(), rad * phi.sin(), z);
        let mut at = src;
        let mut dist = 0.;
        let mut energy = [1.; 7];
        for _ in 0..1600 {
            let Some(h) = room.cast(at, d) else {
                anyhow::bail!("Raum nicht geschlossen / Ambiente aperto")
            };
            dist += h.distance;
            let idx = (dist / (SPEED * DT)).ceil() as usize;
            if idx >= COUNT {
                break;
            }
            let mut max: f64 = 0.;
            for k in 0..7 {
                let loss = energy[k] * surfaces.hit(&h, k);
                energy[k] -= loss;
                losses[k][idx] += loss;
                max = max.max(energy[k]);
            }
            if max < 1e-6 {
                break;
            }
            at = h.point + h.normal * BIAS * 4.;
            d = if rng.unit() < 0.22 {
                hemisphere(h.normal, rng.unit(), rng.unit())
            } else {
                d - 2. * d.dot(h.normal) * h.normal
            };
        }
    }
    for line in &mut losses {
        let mut remaining = 1.;
        for q in line.iter_mut() {
            remaining -= *q / a.rays as f64;
            *q = db(remaining)
        }
    }
    Ok(losses)
}
/// Direct sound plus first-order images with visibility of both path segments.
fn images(
    room: &Room,
    src: DVec3,
    rcv: DVec3,
    surfaces: &Surfaces,
    ix: usize,
) -> (f64, Vec<Reflection>) {
    let mut paths = Vec::new();
    let mut sum = 0.;
    let mut add = |via: Option<DVec3>, dist: f64, reflection: f64| {
        let gain = reflection / (4. * PI * dist.max(0.1).powi(2));
        sum += gain;
        paths.push(Reflection {
            via: via.map(|v| v.to_array()),
            length: dist,
            arrival_ms: dist / SPEED * 1000.,
            strength_db: db(gain),
        });
    };
    if room.clear(src, rcv) {
        add(None, src.distance(rcv), 1.)
    }
    let mut mirrors = vec![
        (DVec3::ZERO, DVec3::Z),
        (DVec3::Z * room.zone.height, -DVec3::Z),
    ];
    for f in &room.sides {
        let norm = f.outward.v().normalize().extend(0.);
        let org = f.a.v().extend(0.);
        if !mirrors
            .iter()
            .any(|(q, n)| norm.dot(*n).abs() > 1. - 1e-9 && norm.dot(*q - org).abs() < BIAS)
        {
            mirrors.push((org, norm))
        }
    }
    for (q, n) in mirrors {
        let image = src - 2. * (src - q).dot(n) * n;
        let ray = image - rcv;
        if ray.length() < BIAS {
            continue;
        }
        let Some(h) = room.cast(rcv, ray.normalize()) else {
            continue;
        };
        if (h.point - q).dot(n).abs() > 1e-5
            || h.distance > ray.length()
            || !room.clear(src, h.point)
        {
            continue;
        }
        add(Some(h.point), ray.length(), 1. - surfaces.hit(&h, ix))
    }
    paths.sort_by(|a, b| a.length.total_cmp(&b.length));
    (sum, paths)
}
pub fn calculate(c: &Case, zone: usize, stop: &Cancel) -> Result<Sound> {
    let room = Room::new(c, zone)?;
    let a = &c.acoustic_input();
    ensure!(
        c.finish().is_none_or(|q| !q.source.trim().is_empty()),
        "Quelle der Oberfläche fehlt / Manca la fonte della finitura"
    );
    ensure!(
        !a.provenance.trim().is_empty(),
        "Akustikdaten und Quelle ergänzen / Inserire dati acustici e fonte"
    );
    ensure!(
        (64..=50000).contains(&a.rays)
            && (0.0..=1.).contains(&a.ceiling_fraction)
            && a.target_s > 0.,
        "Akustik / Acustica"
    );
    for x in [&a.absorption, &a.ceiling, &a.floor] {
        ensure!(x.iter().all(|v| (0.0..=1.).contains(v)), "α · 0 … 1")
    }
    ensure!(
        a.path_delta.iter().all(|v| (-150.0..=150.).contains(v))
            && a.flank
                .as_ref()
                .is_none_or(|arr| arr.iter().all(|v| (-120.0..=250.).contains(v))),
        "Flanke / Percorso laterale"
    );
    for x in [
        &a.glazing,
        &a.partition,
        &a.impact,
        &a.power,
        &a.outside,
        &a.structure,
    ] {
        ensure!(x.iter().all(|v| (-120.0..=250.).contains(v)), "dB")
    }
    let src = room.at(a.source)?;
    let rec = room.at(a.receiver)?;
    ensure!(
        src.distance(rec) > 0.1,
        "Abstand > 0,1 m / Distanza > 0,1 m"
    );
    let surfaces = Surfaces::new(c, &room, zone, a);
    let links = Paths::new(c, &room, zone, a);
    let (area, windows, adj, above) = (
        links.external_area(),
        links.glass_area(),
        links.adjacent,
        links.above,
    );
    let lines = decay(&room, &surfaces, a, src, stop)?;
    let mut bands = Vec::new();
    let volume = room.zone.volume;
    let mut paths = Vec::new();
    for (i, decay) in lines.into_iter().enumerate() {
        let absorption = surfaces.absorption[i];
        ensure!(absorption > 0., "Absorption > 0 / Assorbimento > 0");
        let diffuse_s = 0.161 * volume / absorption;
        let rt = line_slope(&decay);
        let (gain, early) = images(&room, src, rec, &surfaces, i);
        if i == 3 {
            paths = early
        }
        let room_db = a.present[3].then(|| a.power[i] + db(gain + 4. / absorption));

        let lateral = a.flank.as_ref().map_or(a.flank_db, |arr| arr[i]);
        let flanks = a.path_delta.map(|offset| ratio(-lateral - offset) * 0.25);
        let flank = flanks.iter().sum::<f64>();
        let direct = links.direct(i).filter(|_| a.present[5]);
        let air = direct.map(|v| -db(v + flank) + db(absorption / links.contact_area()));
        let path_share = direct
            .map(|v| [v, flanks[0], flanks[1], flanks[2], flanks[3]].map(|x| x / (v + flank)));
        let impact = links.impact.map(|ln| ln[i] + db(10. / absorption));
        let glass = links.glass_r(i);
        let composite = links
            .exterior(i)
            .filter(|_| a.present[5])
            .map(|t| -db(t + flank));
        let outdoor = composite
            .filter(|_| a.present[4])
            .map(|r| receiving_level(a.outside[i], r, area, absorption));
        let plant_air = room_db.map(|v| v - a.silencer_db);
        let plant_solid = a
            .source_present(3)
            .then(|| a.power[i] + db(4. / absorption) - a.structure[i]);
        let plant = plant_air
            .zip(plant_solid)
            .map(|(x, y)| db(ratio(x) + ratio(y)));
        bands.push(Band {
            hz: BANDS[i],
            area: absorption,
            rt,
            diffuse_s,
            decay,
            air,
            impact,
            plant,
            outdoor,
            glass,
            composite,
            room_db,
            plant_air,
            plant_solid,
            path_share,
        });
    }
    let (cols, rows, points) = room.points(18, rec.z);
    let values = points
        .into_iter()
        .map(|pos| {
            pos.map(|q| {
                (if a.present[3] { a.power[3] } else { 0. })
                    + db(images(&room, src, q, &surfaces, 3).0 + 4. / bands[3].area)
            })
        })
        .collect();
    let contacts=assemblies::contacts(c,zone,&room,&bands)?;
    Ok(Sound {
        pairs: pairs(c,zone,&contacts)?,
        contacts,
        bands,
        paths,
        map: Map { cols, rows, values },
        source: src.to_array(),
        receiver: rec.to_array(),
        volume,
        rays: a.rays,
        adjacent: adj,
        above,
        window_area: windows,
        facade_area: area,
    })
}

/// Direct airborne transmission for one receiving room and one actual separating element.
/// The total and the four flanking paths in Band are separate estimates.
#[derive(Clone,Debug,Serialize,Deserialize,Default)]
pub struct Spectrum { pub source:String, pub r_db:[f64;7] }
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Contact {
    pub key:String, pub source:String, pub sender:Option<String>,pub receiver:String,
    pub vertical:bool, pub area:f64, pub r_db:Option<[f64;7]>,pub difference_db:Option<[f64;7]>,
}
pub fn contacts(c:&Case,zone:usize)->Result<Vec<Contact>>{
    assemblies::contacts(c,zone,&Room::new(c,zone)?,&[])
}

/// Measured or separately calculated L1-L2 for ONE indirect route. Including
/// the direct component here would count it twice. Direction matters because
/// the destination room absorption is already included in the supplied D.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Bypass {
    pub sender: Option<String>,
    pub receiver: String,
    pub route: String,
    pub source: String,
    pub difference_db: [Option<f64>; 7],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pair {
    pub sender: Option<String>,
    pub receiver: String,
    pub indirect: Vec<Bypass>,
    pub direct_db: [Option<f64>; 7],
    pub combined_db: [Option<f64>; 7],
}
fn pairs(c: &Case, zone: usize, contacts: &[Contact]) -> Result<Vec<Pair>> {
    use std::collections::BTreeSet;
    let receiver = &c.model.zones[zone].id;
    let mut senders: BTreeSet<_> = contacts.iter().map(|q| q.sender.clone()).collect();
    let mut keys = BTreeSet::new();
    for q in &c.bypasses {
        let known = |id: &str| c.model.zones.iter().any(|z| z.id == id);
        ensure!(known(&q.receiver) && q.sender.as_ref().is_none_or(|id| id != &q.receiver && known(id)),
                "Schallweg neu zuordnen / Riassegnare percorso");
        if &q.receiver != receiver { continue; }
        ensure!(!q.route.trim().is_empty() && !q.source.trim().is_empty()
            && keys.insert((&q.sender,q.route.trim()))
            && q.difference_db.iter().flatten().all(|d| (-120.0..=250.).contains(d)),
            "Schallweg, Quelle oder Spektrum prüfen / Controllare percorso, fonte o spettro");
        senders.insert(q.sender.clone());
    }
    let mut out = Vec::new();
    for sender in senders {
        let direct: Vec<_> = contacts.iter().filter(|q| q.sender==sender).collect();
        let indirect: Vec<_> = c.bypasses.iter().filter(|q| &q.receiver==receiver && q.sender==sender).cloned().collect();
        let sum = |i:usize, all:bool| -> Option<f64> {
            let mut power = 0.;
            for q in &direct {
                power += ratio(-q.difference_db?[i]);
            }
            if all {
                for q in &indirect {
                    power += ratio(-q.difference_db[i]?);
                }
            }
            (power > 0.).then(|| -10. * power.log10())
        };
        let direct_db = std::array::from_fn(|i| sum(i,false));
        let combined_db = std::array::from_fn(|i| sum(i,true));
        out.push(Pair { sender, receiver: receiver.clone(), indirect, direct_db, combined_db });
    }
    Ok(out)
}
