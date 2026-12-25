//! Schnittflächen der Schnittbox. Wandschichten schließt der Shader selbst,
//! weil jede als eigenes Prisma vorliegt. Platten bestehen aus einzelnen
//! Flächen. Für sie entsteht je Lage und Dreieck ein Prisma, das nur im
//! Schnitt gezeichnet wird. Bei freien Körpern steht im vierten Farbwert, ob
//! die Hülle geschlossen ist. Nur dann darf ihre Rückseite als Schnitt gelten.
use super::*;
use crate::raum::{holzdecke, Brick};
use std::collections::HashMap;

/// Schraffur im Schnitt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Stoff {
    Ohne = 0,
    Tragend = 1,
    Daemmung = 2,
    Holz = 3,
    /// Einschichtige Wand: außen Putzton, im Schnitt tragender Baustoff.
    Massiv = 4,
}
const TRAGEND: Rgb = [146, 166, 178];
const DAEMMUNG: Rgb = [217, 190, 144];
const STUFE: u8 = 20;
/// Mehr Platten als in jedem üblichen Projekt. Darüber bleibt der Schnitt offen.
const GRENZE: usize = 200_000;
/// Freie Körper werden nur bis zu dieser Zahl von Dreiecken geprüft.
const PRUEFEN: usize = 150_000;

pub(super) fn stoff(rgb: Rgb) -> Stoff {
    match rgb {
        // Wandkern, Randbeton, Rohdecke, Stahlbeton von Stützen und Trägern
        [164, 180, 189] | [155, 166, 175] | TRAGEND | [178, 178, 172] => Stoff::Tragend,
        [230, 199, 139] | [212, 184, 139] | DAEMMUNG => Stoff::Daemmung,
        holzdecke::HOLZ | holzdecke::BEPLANKUNG | [198, 162, 112] | [198, 137, 69] => Stoff::Holz,
        _ => Stoff::Ohne,
    }
}
/// Vierter Farbwert eines Prismas. Unter 128 liegt die Außenhaut ohne Kanten.
pub(super) fn prisma(b: &Brick) -> u8 {
    let s = if b.massiv { Stoff::Massiv } else { stoff(b.color) } as u8 * STUFE;
    if b.skin {
        s
    } else {
        255 - s
    }
}

/// Lagen einer Platte als Prismen, von der Rohdecke bis zum Belag.
pub(super) fn platte(d: &Deck, out: &mut Vec<mesh::Body>) {
    let mut lage = |t: [V; 3], lo: f32, hi: f32, color: Rgb| {
        if hi - lo <= 0.0001 || out.len() >= GRENZE {
            return;
        }
        let [a, mut b, mut c] = t;
        let flaeche = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if flaeche.abs() < 1e-9 {
            return;
        }
        if flaeche < 0. {
            std::mem::swap(&mut b, &mut c)
        }
        out.push(mesh::Body::from(&Brick {
            owner: 0,
            skin: true,
            massiv: false,
            floor: [a.z(lo), b.z(lo), c.z(lo), c.z(lo)],
            top: hi,
            rise: 0.,
            color,
        }));
    };
    for &t in &d.triangles {
        match d.holz {
            // Zwischen den Balken ist nichts bekannt. Der Hohlraum bleibt offen.
            Some([unten, _, oben]) => {
                lage(t, unten.0, unten.1, unten.2);
                lage(t, oben.0, oben.1, oben.2);
            }
            None => lage(t, d.low, d.joint, TRAGEND),
        }
    }
    match &d.finish {
        Some(faces) => {
            for f in faces.iter().filter(|f| f.horizontal) {
                if f.wall {
                    lage(f.triangle, d.joint, d.top, f.color([0; 3]));
                } else {
                    for (lo, hi, rgb) in d.aufbau {
                        lage(f.triangle, lo, hi, rgb);
                    }
                }
            }
        }
        None => {
            for &t in &d.triangles {
                for (lo, hi, rgb) in d.aufbau {
                    lage(t, lo, hi, rgb);
                }
            }
        }
    }
}

/// Umlaufsinn eines freien Körpers. Offene Flächen erhalten keine Kappe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Huelle {
    Offen,
    Aussen,
    Innen,
}
/// Vierter Farbwert eines freien Dreiecks. 0 und 255 behalten ihre bisherige
/// Bedeutung für Putz und übrige offene Flächen.
pub(super) fn dreieck(rgb: Rgb, h: Huelle) -> u8 {
    let putz = matches!(rgb, crate::raum::WHITE | [247, 248, 244]);
    match (h, putz) {
        (Huelle::Offen, true) => 0,
        (Huelle::Offen, false) => 255,
        (Huelle::Aussen, true) => 50,
        (Huelle::Innen, true) => 40,
        (Huelle::Aussen, false) => 220 - stoff(rgb) as u8 * STUFE,
        (Huelle::Innen, false) => 210 - stoff(rgb) as u8 * STUFE,
    }
}
fn wurzel(eltern: &mut [u32], mut i: u32) -> u32 {
    while eltern[i as usize] != i {
        eltern[i as usize] = eltern[eltern[i as usize] as usize];
        i = eltern[i as usize];
    }
    i
}
/// Prüft jeden zusammenhängenden Körper: Jede Kante muss gleich oft in beiden
/// Richtungen vorkommen. Das Vorzeichen des Volumens liefert den Umlaufsinn.
pub(super) fn huellen(volumes: &[([V; 3], Rgb)]) -> Vec<Huelle> {
    let mut out = vec![Huelle::Offen; volumes.len()];
    if volumes.is_empty() || volumes.len() > PRUEFEN {
        return out;
    }
    let mut nummern: HashMap<[u32; 3], u32> = HashMap::with_capacity(volumes.len());
    let mut eltern: Vec<u32> = Vec::new();
    let ecken: Vec<[u32; 3]> = volumes
        .iter()
        .map(|(t, _)| {
            t.map(|p| {
                // -0,0 und 0,0 sind derselbe Ort.
                *nummern.entry([p.0, p.1, p.2].map(|x| (x + 0.).to_bits())).or_insert_with(|| {
                    eltern.push(eltern.len() as u32);
                    eltern.len() as u32 - 1
                })
            })
        })
        .collect();
    for &[a, b, c] in &ecken {
        for (p, q) in [(a, b), (b, c)] {
            let (p, q) = (wurzel(&mut eltern, p), wurzel(&mut eltern, q));
            eltern[p.max(q) as usize] = p.min(q);
        }
    }
    let mut kanten: HashMap<(u32, u32), i32> = HashMap::with_capacity(volumes.len() * 2);
    // Volumen auf den ersten Punkt des Körpers bezogen, sonst fehlen Stellen.
    let mut inhalt: HashMap<u32, (V, f64)> = HashMap::new();
    for (&[a, b, c], (t, _)) in ecken.iter().zip(volumes) {
        let (bezug, v) = inhalt.entry(wurzel(&mut eltern, a)).or_insert((t[0], 0.));
        let [p, q, r] = t.map(|p| {
            [p.0 as f64 - bezug.0 as f64, p.1 as f64 - bezug.1 as f64, p.2 as f64 - bezug.2 as f64]
        });
        *v += p[0] * (q[1] * r[2] - q[2] * r[1]) + p[1] * (q[2] * r[0] - q[0] * r[2])
            + p[2] * (q[0] * r[1] - q[1] * r[0]);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if p != q {
                *kanten.entry((p.min(q), p.max(q))).or_default() += if p < q { 1 } else { -1 };
            }
        }
    }
    let mut offen = vec![false; eltern.len()];
    for (&(p, _), &n) in &kanten {
        if n != 0 {
            offen[wurzel(&mut eltern, p) as usize] = true
        }
    }
    for (h, &[a, ..]) in out.iter_mut().zip(&ecken) {
        let k = wurzel(&mut eltern, a);
        let v = inhalt[&k].1;
        if !offen[k as usize] && v.abs() > 1e-9 {
            *h = if v > 0. { Huelle::Aussen } else { Huelle::Innen }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Würfel mit nach außen zeigenden Flächen, bei `um` umgekehrt.
    fn wuerfel(x: f32, um: bool) -> Vec<([V; 3], Rgb)> {
        let p = |i: usize| V(x + (i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32);
        [
            [0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4],
            [1, 3, 7, 5], [3, 2, 6, 7], [2, 0, 4, 6],
        ]
        .into_iter()
        .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
        .map(|t| {
            let [a, b, c] = t.map(p);
            (if um { [a, c, b] } else { [a, b, c] }, [178, 178, 172])
        })
        .collect()
    }
    #[test]
    fn nur_geschlossene_koerper_erhalten_eine_kappe() {
        let mut v = wuerfel(0., false);
        v.extend(wuerfel(3., true));
        let mut offen = wuerfel(6., false);
        offen.pop();
        v.extend(offen);
        let h = huellen(&v);
        assert!(h[..12].iter().all(|h| *h == Huelle::Aussen));
        assert!(h[12..24].iter().all(|h| *h == Huelle::Innen));
        assert!(h[24..].iter().all(|h| *h == Huelle::Offen));
        assert_eq!([dreieck(v[0].1, h[0]), dreieck(v[0].1, h[12]), dreieck(v[0].1, h[24])], [200, 190, 255]);
    }
    /// Deckt sich mit der Rechnung von Hand: 2 Dreiecke je Lage. Rohdecke
    /// 0,20 m, dazu Dämmung, Estrich und Belag zusammen 0,11 m.
    #[test]
    fn platte_ist_von_unterkante_bis_oberkante_ohne_luecke_gefuellt() {
        let mut plate = crate::gebaeude::Plate::from_outline(
            [(0., 0.), (4., 0.), (4., 6.), (0., 6.)].map(|(x, y)| crate::kern::Pt::new(x, y)).to_vec(),
            false,
        );
        (plate.slab, plate.finish, plate.screed, plate.top) = (0.2, 0.11, 0.065, 0.005);
        let d = Deck::new(&plate, Default::default(), 3., true, false, None);
        let mut out = Vec::new();
        platte(&d, &mut out);
        let mut lagen: Vec<_> = out.iter().map(|b| b.hoehen()).collect();
        assert_eq!(lagen.len(), 8);
        lagen.sort_by(|a, b| a[0].total_cmp(&b[0]));
        lagen.dedup();
        assert_eq!(lagen.len(), 4);
        assert!((lagen[0][0] - 2.69).abs() < 1e-5 && (lagen[3][1] - 3.).abs() < 1e-5);
        assert!(lagen.windows(2).all(|w| (w[0][1] - w[1][0]).abs() < 1e-5));
    }
    #[test]
    fn wandschichten_unterscheiden_sich_im_schnitt() {
        let b = |color, skin, massiv| Brick {
            owner: 1, skin, massiv, floor: [V(0., 0., 0.); 4], top: 1., rise: 0., color,
        };
        let putz = crate::raum::WHITE;
        let werte = [
            prisma(&b(putz, true, false)),
            prisma(&b([164, 180, 189], true, false)),
            prisma(&b([230, 199, 139], true, false)),
            prisma(&b(holzdecke::HOLZ, true, false)),
            prisma(&b(putz, true, true)),
        ];
        assert_eq!(werte, [0, 20, 40, 60, 80]);
        assert_eq!(prisma(&b(holzdecke::HOLZ, false, false)), 195);
    }
}
