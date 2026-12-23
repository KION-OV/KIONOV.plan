//! Durchgehend lotrechte Elemente zwischen Boden und Decke. Eine Stütze zeigt
//! mindestens zwei Seiten über Eck oder einen Kreisbogen und verdrängt den
//! Boden in ihrem Grundriss. Letzteres trennt sie von einer Wandnische.
use super::ausgleich::{median, rechteck, Kasten, Kreis, P2};
use super::*;

const FELD: f64 = 0.05;
struct Umriss {
    querschnitt: Querschnitt,
    mitte: P2,
    /// Drehung der Breite im Grundriss.
    winkel: f64,
    rms: f64,
    hinweise: Vec<String>,
}
enum Urteil {
    Treffer(Umriss),
    Offen(&'static str),
    Nichts,
}
#[derive(Clone, Copy)]
pub(super) struct Seite {
    pub lage: f64,
    pub rms: f64,
    /// Mittlerer Punktabstand auf der Seite.
    pub abstand: f64,
}
fn xy(p: &V) -> P2 {
    [p.x, p.y]
}

pub(super) fn suche(s: &mut Suche, raum: &Raum) -> Result<()> {
    let m = [0, 1].map(|k| (raum.bereich[0][k] + raum.bereich[1][k]) / 2.);
    let [z0, z1] = raum.hoehen(m[0], m[1]);
    let (lo, hi) = (z0 + 0.1, z1 - 0.1);
    let n = (((hi - lo) / 0.1).ceil() as usize).clamp(4, 60);
    let schicht = |z: f64| (((z - lo) / (hi - lo) * n as f64) as usize).min(n - 1);
    let mut zellen = BTreeMap::<[i64; 2], (u64, Vec<usize>)>::new();
    for &i in &s.frei {
        let p = s.p[i];
        if p.z >= lo && p.z < hi && raum.enthaelt(&p) {
            let e = zellen
                .entry([(p.x / FELD).floor() as i64, (p.y / FELD).floor() as i64])
                .or_default();
            e.0 |= 1u64 << schicht(p.z);
            e.1.push(i);
        }
    }
    let grenze = 3u32.max((0.3 * n as f64).ceil() as u32);
    let hoch = zellen
        .iter()
        .filter(|(_, c)| c.0.count_ones() >= grenze)
        .map(|(k, _)| *k)
        .collect::<BTreeSet<_>>();
    for gruppe in gruppen(hoch) {
        (s.check)()?;
        let spanne = [0, 1].map(|k| {
            let a = gruppe.iter().map(|c| c[k]).min().unwrap_or(0);
            let b = gruppe.iter().map(|c| c[k]).max().unwrap_or(0);
            (b - a + 1) as f64 * FELD
        });
        if spanne[0].hypot(spanne[1]) > 1.75 {
            continue;
        }
        let mut belegt = vec![0usize; n];
        let mut ring = BTreeSet::new();
        for &[x, y] in &gruppe {
            for &i in &zellen[&[x, y]].1 {
                belegt[schicht(s.p[i].z)] += 1;
            }
            for dx in -1..=1 {
                for dy in -1..=1 {
                    ring.insert([x + dx, y + dy]);
                }
            }
        }
        let voll = belegt
            .iter()
            .filter(|n| **n > 0)
            .map(|n| *n as f64)
            .collect::<Vec<_>>();
        let mindest = (0.25 * median(&voll)).max(2.);
        let da = (0..n)
            .filter(|&k| belegt[k] as f64 >= mindest)
            .collect::<Vec<_>>();
        let (Some(&erste), Some(&letzte)) = (da.first(), da.last()) else {
            continue;
        };
        if erste > 4 || letzte + 3 < n || da.len() * 2 < n {
            continue;
        }
        let ids = ring
            .iter()
            .filter_map(|k| zellen.get(k))
            .flat_map(|c| c.1.iter().copied())
            .collect::<Vec<_>>();
        // Oben kann ein Unterzug anschließen. Er soll den Umriss nicht stören.
        let oben = z0 + 0.75 * (z1 - z0);
        let punkte = ids
            .iter()
            .filter(|&&i| s.p[i].z <= oben)
            .map(|&i| xy(&s.p[i]))
            .collect::<Vec<_>>();
        let ort = ids.iter().map(|&i| s.p[i]).sum::<V>() / ids.len().max(1) as f64;
        let hoehe = oben - lo;
        match umriss(s, raum, &dicht(&punkte), hoehe) {
            Urteil::Nichts => {}
            Urteil::Offen(grund) => s.offen(ort, grund),
            Urteil::Treffer(u) => {
                let fest = raum.hoehen(u.mitte[0], u.mitte[1]);
                aufnehmen(s, u, &ids, fest);
            }
        }
    }
    Ok(())
}
/// Im Grundriss liegen Punkte einer lotrechten Fläche dicht übereinander.
/// Einzelne Störpunkte fallen dadurch weg.
fn dicht(q: &[P2]) -> Vec<P2> {
    let zelle = |p: &P2| p.map(|x| (x / 0.02).floor() as i64);
    let mut zahl = HashMap::<[i64; 2], usize>::new();
    for p in q {
        *zahl.entry(zelle(p)).or_default() += 1;
    }
    let nachbarn = q
        .iter()
        .map(|p| {
            let [x, y] = zelle(p);
            let mut n = 0;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    n += zahl.get(&[x + dx, y + dy]).copied().unwrap_or(0);
                }
            }
            n as f64
        })
        .collect::<Vec<_>>();
    let grenze = (0.2 * median(&nachbarn)).max(3.);
    q.iter()
        .zip(&nachbarn)
        .filter(|(_, n)| **n >= grenze)
        .map(|(p, _)| *p)
        .collect()
}
fn umriss(s: &Suche, raum: &Raum, q: &[P2], hoehe: f64) -> Urteil {
    if q.len() < 40 {
        return Urteil::Nichts;
    }
    let kappe = 3. * s.t;
    let kreis = Kreis::neu(q, 8);
    let ck = kreis.map_or(f64::INFINITY, |k| k.kosten(q, kappe));
    let (winkel, cr) = rechteck(q, kappe);
    let gut = 0.7 * s.t;
    if ck.min(cr) >= gut {
        return Urteil::Offen(
            "Durchgehendes Element ohne eindeutigen Rechteck- oder Kreisquerschnitt.",
        );
    }
    match kreis {
        Some(k) if ck <= cr => rund(s, raum, q, k),
        _ => eckig(s, raum, q, winkel, hoehe),
    }
}
fn rund(s: &Suche, raum: &Raum, q: &[P2], k: Kreis) -> Urteil {
    let d = 2. * k.r;
    if d < 0.16 {
        // Rohrdurchmesser. Die Leitungssuche prüft die Stelle.
        return Urteil::Nichts;
    }
    if d > 1.2 {
        return Urteil::Offen("Großer lotrechter Zylinder, keine übliche Stütze.");
    }
    let treffer = q
        .iter()
        .filter(|p| k.abstand(**p).abs() <= s.t)
        .collect::<Vec<_>>();
    let bogen = treffer
        .iter()
        .map(|p| ((p[1] - k.m[1]).atan2(p[0] - k.m[0]).to_degrees() / 10.).floor() as i64)
        .collect::<BTreeSet<_>>()
        .len()
        * 10;
    if bogen < 100 {
        return Urteil::Offen("Rundung nur zu einem kleinen Teil erfasst.");
    }
    let rms =
        (treffer.iter().map(|p| k.abstand(**p).powi(2)).sum::<f64>() / treffer.len() as f64).sqrt();
    let mut hinweise = vec![format!("Rund {bogen}° des Umfangs erfasst.")];
    let innen = |p: P2, rand: f64| k.abstand(p) <= rand;
    let kern = std::f64::consts::PI * (k.r - 0.04).max(0.).powi(2);
    let flaeche = |r: f64| std::f64::consts::PI * (k.r + r).powi(2);
    match standflaeche(s, raum, &innen, kern, flaeche(0.25) - flaeche(0.03)) {
        Boden::Frei => {}
        Boden::Unklar => hinweise.push(UNKLAR.into()),
        Boden::Belegt => return Urteil::Offen(NISCHE),
    }
    Urteil::Treffer(Umriss {
        querschnitt: Querschnitt::Rund {
            durchmesser: Mass {
                wert: d,
                unsicherheit: (4. * rms).max(0.001),
                herkunft: Herkunft::Gemessen,
            },
        },
        mitte: k.m,
        winkel: 0.,
        rms,
        hinweise,
    })
}
/// Eine Seite zählt, wenn Punkte mindestens 60 Prozent ihrer Länge belegen.
fn seite(u: &[f64], v: &[f64], lage: f64, [v0, v1]: P2, t: f64, hoehe: f64) -> Option<Seite> {
    let auf = u
        .iter()
        .zip(v)
        .filter(|(u, _)| (**u - lage).abs() <= t)
        .map(|(u, v)| (*u, *v))
        .collect::<Vec<_>>();
    if auf.len() < 8 || v1 - v0 < 0.02 {
        return None;
    }
    let n = (((v1 - v0) / 0.025).round() as i64).max(2);
    let belegt = auf
        .iter()
        .map(|(_, v)| (((v - v0) / (v1 - v0) * n as f64).floor() as i64).clamp(0, n - 1))
        .collect::<BTreeSet<_>>()
        .len();
    if (belegt as f64) < 0.6 * n as f64 {
        return None;
    }
    let lage = median(&auf.iter().map(|(u, _)| *u).collect::<Vec<_>>());
    let rms = (auf.iter().map(|(u, _)| (u - lage).powi(2)).sum::<f64>() / auf.len() as f64).sqrt();
    Some(Seite {
        lage,
        rms,
        abstand: ((v1 - v0) * hoehe / auf.len() as f64).sqrt(),
    })
}
/// Maß zwischen zwei Seiten. Ist nur eine sichtbar, endet das Maß an der
/// Wandfläche oder am Ende der Nachbarseite und gilt als abgeleitet.
pub(super) fn spanne(
    a: Option<Seite>,
    b: Option<Seite>,
    grenze: P2,
    wand: impl Fn(f64) -> Option<f64>,
) -> Option<(P2, Mass, bool)> {
    let (lage, sigma, extra, herkunft, an_wand) = match (a, b) {
        (Some(a), Some(b)) => (
            [a.lage, b.lage],
            a.rms.hypot(b.rms),
            0.,
            Herkunft::Gemessen,
            false,
        ),
        (Some(x), None) => {
            let w = wand(grenze[1]);
            let rand = [x.lage, w.unwrap_or(grenze[1])];
            (
                rand,
                x.rms * 1.5,
                x.abstand,
                Herkunft::Abgeleitet,
                w.is_some(),
            )
        }
        (None, Some(x)) => {
            let w = wand(grenze[0]);
            let rand = [w.unwrap_or(grenze[0]), x.lage];
            (
                rand,
                x.rms * 1.5,
                x.abstand,
                Herkunft::Abgeleitet,
                w.is_some(),
            )
        }
        (None, None) => return None,
    };
    let mass = Mass {
        wert: lage[1] - lage[0],
        unsicherheit: (2. * sigma + extra).max(0.001),
        herkunft,
    };
    (mass.wert > 0.).then_some((lage, mass, an_wand))
}
fn eckig(s: &Suche, raum: &Raum, q: &[P2], winkel: f64, hoehe: f64) -> Urteil {
    let k = Kasten::neu(q, winkel);
    let g = k.grenze;
    let (qa, qb) = ([g[0], g[1]], [g[2], g[3]]);
    let sa = [g[0], g[1]].map(|l| seite(&k.a, &k.b, l, qb, s.t, hoehe));
    let sb = [g[2], g[3]].map(|l| seite(&k.b, &k.a, l, qa, s.t, hoehe));
    let (sin, cos) = winkel.sin_cos();
    let (ea, eb) = (V::new(cos, sin, 0.), V::new(-sin, cos, 0.));
    // Wandflächen einen Meter über dem Boden suchen.
    let z = raum.boden.o.z + 1.;
    let ma = (g[0] + g[1]) / 2.;
    let mb = (g[2] + g[3]) / 2.;
    let mitte = ea * ma + eb * mb + V::new(0., 0., z);
    let a = spanne(sa[0], sa[1], qa, |l| {
        s.wand(mitte, ea, l - ma).map(|x| x + ma)
    });
    let b = spanne(sb[0], sb[1], qb, |l| {
        s.wand(mitte, eb, l - mb).map(|x| x + mb)
    });
    let (Some((la, breite, wa)), Some((lb, tiefe, wb))) = (a, b) else {
        return Urteil::Offen(
            "Nur Flächen einer Richtung erfasst. Querschnitt und Tiefe sind nicht bestimmbar.",
        );
    };
    if [breite.wert, tiefe.wert]
        .iter()
        .any(|m| !(0.1..=1.2).contains(m))
    {
        return Urteil::Offen("Lotrechtes Element außerhalb üblicher Stützenmaße.");
    }
    let halb = [breite.wert / 2., tiefe.wert / 2.];
    let (ca, cb) = ((la[0] + la[1]) / 2., (lb[0] + lb[1]) / 2.);
    let innen = |p: P2, rand: f64| {
        let x = p[0] * cos + p[1] * sin - ca;
        let y = p[1] * cos - p[0] * sin - cb;
        x.abs() <= halb[0] + rand && y.abs() <= halb[1] + rand
    };
    let flaeche = |r: f64| (2. * (halb[0] + r)).max(0.) * (2. * (halb[1] + r)).max(0.);
    let mut hinweise = Vec::new();
    match standflaeche(
        s,
        raum,
        &innen,
        flaeche(-0.04),
        flaeche(0.25) - flaeche(0.03),
    ) {
        Boden::Frei => {}
        Boden::Unklar => hinweise.push(UNKLAR.into()),
        Boden::Belegt => return Urteil::Offen(NISCHE),
    }
    let sichtbar = sa.iter().chain(&sb).filter(|x| x.is_some()).count();
    hinweise.push(format!("{sichtbar} von 4 Seiten erfasst."));
    if wa || wb {
        hinweise.push(
            "Schließt an eine Wand an. Die Einbindung in die Wand ist nicht sichtbar.".into(),
        );
    }
    hinweise.push("Schacht oder raumhohes Möbel mit gleichem Umriss vor Ort ausschließen.".into());
    let auf = sa.iter().chain(&sb).flatten().map(|x| x.rms);
    let rms = auf.fold(0., f64::max);
    Urteil::Treffer(Umriss {
        querschnitt: Querschnitt::Rechteck { breite, tiefe },
        mitte: [ca * cos - cb * sin, ca * sin + cb * cos],
        winkel,
        rms,
        hinweise,
    })
}
const NISCHE: &str = "Bodenpunkte innerhalb des Umrisses. Eher Nische oder Rücksprung als Stütze.";
const UNKLAR: &str = "Der Boden rundum ist zu dünn erfasst, um eine Nische auszuschließen.";
enum Boden {
    Frei,
    Unklar,
    Belegt,
}
/// Vergleicht die Punktdichte am Boden im Umriss mit der im Streifen daneben.
fn standflaeche(
    s: &Suche,
    raum: &Raum,
    innen: &dyn Fn(P2, f64) -> bool,
    kern: f64,
    ring: f64,
) -> Boden {
    let (mut drin, mut rundum) = (0., 0.);
    for p in &s.p {
        if (p.z - raum.boden.z(p.x, p.y)).abs() > 3. * s.t {
            continue;
        }
        let q = xy(p);
        if innen(q, -0.04) {
            drin += 1.;
        } else if innen(q, 0.25) && !innen(q, 0.03) {
            rundum += 1.;
        }
    }
    let dichte = rundum / ring.max(1e-9);
    if rundum < 10. || dichte * kern < 4. {
        Boden::Unklar
    } else if drin / kern > 0.3 * dichte {
        Boden::Belegt
    } else {
        Boden::Frei
    }
}
fn aufnehmen(s: &mut Suche, u: Umriss, ids: &[usize], [z0, z1]: [f64; 2]) {
    let (sin, cos) = u.winkel.sin_cos();
    // Abstand zum Umriss, innen negativ.
    let abstand = |p: &V| {
        let [x, y] = [p.x - u.mitte[0], p.y - u.mitte[1]];
        match &u.querschnitt {
            Querschnitt::Rund { durchmesser } => x.hypot(y) - durchmesser.wert / 2.,
            Querschnitt::Rechteck { breite, tiefe } => ((x * cos + y * sin).abs()
                - breite.wert / 2.)
                .max((y * cos - x * sin).abs() - tiefe.wert / 2.),
        }
    };
    let belege = ids
        .iter()
        .copied()
        .filter(|&i| abstand(&s.p[i]).abs() <= s.t)
        .collect::<Vec<_>>();
    let mut teile = laeufe(
        &belege.iter().map(|&i| s.p[i].z - z0).collect::<Vec<_>>(),
        0.1,
    );
    let hoehe = z1 - z0;
    let [mx, my] = u.mitte;
    let ort = |h: f64| s.welt(V::new(mx, my, z0 + h));
    let (Some(erster), Some(letzter)) = (teile.first().copied(), teile.last().copied()) else {
        return;
    };
    // Die Suche beginnt 10 cm über dem Boden und endet 10 cm unter der Decke.
    let unten = erster.von > 0.25;
    let oben = hoehe - letzter.bis > 0.25;
    if !unten {
        teile[0].von = 0.;
    }
    if !oben {
        let k = teile.len() - 1;
        teile[k].bis = hoehe;
    }
    let mut liste = abschnitte(&teile, ort);
    let angenommen = |a: f64, b: f64| Abschnitt {
        von: ort(a),
        bis: ort(b),
        herkunft: Herkunft::Angenommen,
        punkte: 0,
    };
    if unten {
        liste.insert(0, angenommen(0., erster.von));
    }
    if oben {
        liste.push(angenommen(letzter.bis, hoehe));
    }
    let rund =
        matches!(&u.querschnitt, Querschnitt::Rund { durchmesser } if durchmesser.wert < 0.2);
    let mut hinweise = u.hinweise;
    hinweise.extend(verdeckt(&liste));
    let k = Kandidat {
        klasse: Klasse::Stuetze,
        alternativen: if rund { vec![Klasse::Leitung] } else { vec![] },
        querschnitt: u.querschnitt,
        richtung: [cos, sin, 0.],
        abschnitte: liste,
        boden: Some(s.welt(V::new(mx, my, z0))[2]),
        decke: Some(s.welt(V::new(mx, my, z1))[2]),
        rms: u.rms,
        punkte: s.nummern(&belege),
        hinweise,
    };
    let weg = ids
        .iter()
        .copied()
        .filter(|&i| abstand(&s.p[i]) <= 2. * s.t)
        .collect::<Vec<_>>();
    s.entnehmen(&weg);
    s.befund.kandidaten.push(k);
}
