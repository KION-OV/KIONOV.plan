//! Sichtbare Rohre als Zylinder. Eine Zufallssuche mit festem Startwert findet
//! kurze Stücke, danach wächst die Achse bis zum nächsten Bogen. Lücken bleiben
//! Annahmen. Eine Raumecke zeigt höchstens 90 Grad eines Bogens und scheidet
//! dadurch aus.
use super::ausgleich::{quer, Kreis, Zylinder, P2};
use super::*;

const ZELLE: f64 = 0.2;
const FELD: f64 = 0.05;
const VERSUCHE: usize = 1200;
const RUNDEN: usize = 40;
const HOECHSTENS: usize = 14;
/// Mindestens sichtbarer Teil des Umfangs in Grad.
const BOGEN: usize = 120;
/// Mindestens sichtbare Länge.
const LAENGE: f64 = 0.4;
type Raster = HashMap<[i64; 3], Vec<usize>>;

struct Zufall(u64);
impl Zufall {
    fn unter(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}
fn zelle(p: &V) -> [i64; 3] {
    [p.x, p.y, p.z].map(|x| (x / ZELLE).floor() as i64)
}
/// Zulässiger Abstand vom Mantel. Bei dünnen Rohren enger als sonst.
fn spiel(r: f64, t: f64) -> f64 {
    t.min(0.35 * r + 0.002)
}
struct Strang {
    zylinder: Zylinder,
    laeufe: Vec<Lauf>,
    belege: Vec<usize>,
}

pub(super) fn suche(s: &mut Suche) -> Result<()> {
    let mut zufall = Zufall(0x94d0_49bb_1331_11eb);
    let (mut gefunden, mut leer) = (0, 0);
    for _ in 0..RUNDEN {
        let saat = s
            .frei
            .iter()
            .copied()
            .filter(|&i| !s.eben[i])
            .collect::<Vec<_>>();
        if gefunden == HOECHSTENS || leer == 2 || saat.len() < 24 {
            break;
        }
        let mut raster = Raster::new();
        for &i in &s.frei {
            raster.entry(zelle(&s.p[i])).or_default().push(i);
        }
        let mut best: Option<(usize, Zylinder, V)> = None;
        for n in 0..VERSUCHE {
            if n % 64 == 0 {
                (s.check)()?;
            }
            if let Some(v) = versuch(s, &raster, &saat, &mut zufall) {
                if best.as_ref().is_none_or(|b| v.0 > b.0) {
                    best = Some(v);
                }
            }
        }
        let Some((_, start, mitte)) = best else {
            leer += 1;
            continue;
        };
        (s.check)()?;
        let Some(strang) = wachsen(s, start, mitte) else {
            let weg = s
                .frei
                .iter()
                .copied()
                .filter(|&i| (s.p[i] - mitte).norm() < 0.1)
                .collect::<Vec<_>>();
            s.entnehmen(&weg);
            continue;
        };
        let z = strang.zylinder;
        let nah = s
            .frei
            .iter()
            .copied()
            .filter(|&i| {
                let k = (z.lage(&s.p[i]).0 / FELD).floor() as i64;
                strang
                    .laeufe
                    .iter()
                    .any(|q| k >= q.zellen[0] && k <= q.zellen[1])
            })
            .collect::<Vec<_>>();
        let sichtbar = strang.laeufe.iter().map(|l| l.bis - l.von).sum::<f64>();
        let umfang = pruefen(&s.p, &nah, &z, s.t).map(|(_, b)| b);
        if let Some(umfang) = umfang.filter(|_| sichtbar >= LAENGE) {
            let grenze = z.r + 3. * spiel(z.r, s.t);
            let weg = nah
                .iter()
                .copied()
                .filter(|&i| z.lage(&s.p[i]).1 <= grenze)
                .collect::<Vec<_>>();
            let k = kandidat(s, &strang, umfang);
            s.befund.kandidaten.push(k);
            s.entnehmen(&weg);
            gefunden += 1;
        } else {
            s.entnehmen(&strang.belege);
        }
    }
    Ok(())
}
fn bogen(z: &Zylinder, p: &[V], ids: &[usize]) -> usize {
    ids.iter()
        .map(|&i| (z.winkel(&p[i]).to_degrees() / 15.).floor() as i64)
        .collect::<BTreeSet<_>>()
        .len()
        * 15
}
/// Zahl der Mantelpunkte und sichtbarer Bogen. Punkte im Kern oder knapp
/// außerhalb sprechen gegen ein Rohr.
fn pruefen(p: &[V], ids: &[usize], z: &Zylinder, t: f64) -> Option<(usize, usize)> {
    let t = spiel(z.r, t);
    let (mut mantel, mut schale, mut kern) = (Vec::new(), 0usize, 0usize);
    for &i in ids {
        let d = z.lage(&p[i]).1 - z.r;
        if d.abs() <= t {
            mantel.push(i);
        } else if d < 0. {
            kern += 1;
        } else if d <= t + 0.008 {
            schale += 1;
        }
    }
    let n = mantel.len();
    if n < 12 || z.rms > 0.55 * t || schale as f64 > 0.12 * n as f64 || kern as f64 > 0.1 * n as f64
    {
        return None;
    }
    let b = bogen(z, p, &mantel);
    (b >= BOGEN).then_some((n, b))
}
fn versuch(
    s: &Suche,
    raster: &Raster,
    saat: &[usize],
    zufall: &mut Zufall,
) -> Option<(usize, Zylinder, V)> {
    let a = s.p[saat[zufall.unter(saat.len())]];
    let k = zelle(&a).map(|v| v + zufall.unter(5) as i64 - 2);
    let nachbarn = raster.get(&k)?;
    let j = nachbarn[zufall.unter(nachbarn.len())];
    let b = s.p[j];
    let l = (b - a).norm();
    if s.eben[j] || !(0.15..=0.6).contains(&l) {
        return None;
    }
    let d = (b - a) / l;
    let rand = V::repeat(0.07);
    let (lo, hi) = (zelle(&(a.inf(&b) - rand)), zelle(&(a.sup(&b) + rand)));
    let mut lokal = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                if let Some(v) = raster.get(&[x, y, z]) {
                    lokal.extend_from_slice(v);
                }
            }
        }
    }
    let band = lokal
        .iter()
        .copied()
        .filter(|&i| {
            let u = s.p[i] - a;
            let x = u.dot(&d);
            x > -0.02 && x < l + 0.02 && (u - d * x).norm() < 0.03
        })
        .collect::<Vec<_>>();
    if band.len() < 12 {
        return None;
    }
    let mitte = band.iter().map(|&i| s.p[i]).sum::<V>() / band.len() as f64;
    let mut streu = nalgebra::Matrix3::<f64>::zeros();
    for &i in &band {
        let u = s.p[i] - mitte;
        streu += u * u.transpose();
    }
    let e = streu.symmetric_eigen();
    let m = (0..3).max_by(|&i, &j| e.eigenvalues[i].total_cmp(&e.eigenvalues[j]))?;
    let achse = e.eigenvectors.column(m).into_owned();
    let (x, y) = quer(&achse);
    let q = band
        .iter()
        .map(|&i| {
            let u = s.p[i] - mitte;
            [u.dot(&x), u.dot(&y)]
        })
        .collect::<Vec<P2>>();
    let kreis = Kreis::neu(&q, 4).filter(|k| (0.004..0.1).contains(&k.r))?;
    let o = mitte + x * kreis.m[0] + y * kreis.m[1];
    let z = Zylinder::neu(&s.p, &band, o, achse, kreis.r, 3)?;
    let (sa, sb) = (z.lage(&a).0, z.lage(&b).0);
    let stueck = lokal
        .into_iter()
        .filter(|&i| {
            let l = z.lage(&s.p[i]).0;
            l > sa.min(sb) && l < sa.max(sb)
        })
        .collect::<Vec<_>>();
    let mantel = stueck
        .iter()
        .copied()
        .filter(|&i| (z.lage(&s.p[i]).1 - z.r).abs() <= spiel(z.r, s.t))
        .collect::<Vec<_>>();
    if mantel.len() < 12 {
        return None;
    }
    let z = Zylinder::neu(&s.p, &mantel, z.o, z.d, z.r, 3)
        .filter(|z| (0.004..=0.085).contains(&z.r))?;
    let (n, _) = pruefen(&s.p, &stueck, &z, s.t)?;
    Some((n, z, mitte))
}
/// Sichtbare Stücke auf dem Mantel mit ihren Punkten.
fn stuecke(s: &Suche, z: &Zylinder) -> Vec<(Lauf, Vec<usize>)> {
    let t = spiel(z.r, s.t);
    let mut felder = BTreeMap::<i64, Vec<(f64, usize)>>::new();
    for &i in &s.frei {
        let (l, d) = z.lage(&s.p[i]);
        if (d - z.r).abs() <= t {
            felder
                .entry((l / FELD).floor() as i64)
                .or_default()
                .push((l, i));
        }
    }
    let mut out = Vec::<(Lauf, Vec<usize>)>::new();
    for (k, punkte) in felder.into_iter().filter(|(_, p)| p.len() >= 2) {
        let von = punkte.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let bis = punkte.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let n = punkte.len();
        let ids = punkte.into_iter().map(|p| p.1);
        if let Some((l, liste)) = out.last_mut().filter(|q| k - q.0.zellen[1] <= 3) {
            l.zellen[1] = k;
            l.bis = bis;
            l.n += n;
            liste.extend(ids);
        } else {
            let zellen = [k, k];
            out.push((
                Lauf {
                    zellen,
                    von,
                    bis,
                    n,
                },
                ids.collect(),
            ));
        }
    }
    // Eine Kante in der Flucht streift den Mantel nur auf einem schmalen Bogen.
    out.retain(|(l, ids)| l.zellen[1] - l.zellen[0] >= 2 && l.n >= 8 && bogen(z, &s.p, ids) >= 75);
    out
}
/// Verlängert die Achse. Mit jeder Runde wird sie genauer und darf eine
/// größere Lücke überbrücken.
fn wachsen(s: &Suche, mut z: Zylinder, mitte: V) -> Option<Strang> {
    // Eindeutige Richtung: nach oben, sonst nach rechts oder hinten.
    let vorn = if z.d.z.abs() > 0.7 {
        z.d.z
    } else if z.d.x.abs() > 0.3 {
        z.d.x
    } else {
        z.d.y
    };
    if vorn < 0. {
        z.d = -z.d;
    }
    z.o += z.d * (mitte - z.o).dot(&z.d);
    let luecke = |a: &Lauf, b: &Lauf| (b.zellen[0] - a.zellen[1] - 1) as f64 * FELD;
    // Abstand des Stücks von der Fundstelle bei null.
    let entfernt = |l: &Lauf| l.zellen[0].max(-l.zellen[1]).max(0);
    let mut fertig = None;
    for reichweite in [0.6, 1.2, 3., 3., 3., 3.] {
        let alle = stuecke(s, &z);
        let j = (0..alle.len()).min_by_key(|&j| entfernt(&alle[j].0))?;
        let (mut a, mut b) = (j, j);
        while a > 0 && luecke(&alle[a - 1].0, &alle[a].0) <= reichweite {
            a -= 1;
        }
        while b + 1 < alle.len() && luecke(&alle[b].0, &alle[b + 1].0) <= reichweite {
            b += 1;
        }
        let teil = &alle[a..=b];
        let belege = teil
            .iter()
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect::<Vec<_>>();
        z = Zylinder::neu(&s.p, &belege, z.o, z.d, z.r, 6)?;
        fertig = Some(Strang {
            zylinder: z,
            laeufe: teil.iter().map(|(l, _)| *l).collect(),
            belege,
        });
    }
    fertig
}
fn kandidat(s: &Suche, strang: &Strang, umfang: usize) -> Kandidat {
    let z = &strang.zylinder;
    let durchmesser = 2. * z.r;
    let liste = abschnitte(&strang.laeufe, |l| s.welt(z.o + z.d * l));
    let mut hinweise = vec![
        format!("Rund {umfang}° des Umfangs erfasst."),
        "Außenmaß einschließlich Dämmung. Das Medium ist nicht messbar.".into(),
        "Handlauf, Gestänge oder Kabelrohr mit gleicher Form ausschließen.".into(),
    ];
    hinweise.extend(verdeckt(&liste));
    let steht = z.d.z.abs() > 0.996 && durchmesser >= 0.1;
    Kandidat {
        klasse: Klasse::Leitung,
        alternativen: if steht { vec![Klasse::Stuetze] } else { vec![] },
        querschnitt: Querschnitt::Rund {
            durchmesser: Mass {
                wert: durchmesser,
                unsicherheit: (2. * z.rms).max(4. * z.sr).max(0.0005),
                herkunft: Herkunft::Gemessen,
            },
        },
        richtung: z.d.into(),
        abschnitte: liste,
        boden: None,
        decke: None,
        rms: z.rms,
        punkte: s.nummern(&strang.belege),
        hinweise,
    }
}
