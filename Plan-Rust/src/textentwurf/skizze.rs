//! ENT-03 · Teilung einer geschlossenen Skizze, unabhängig vom Bildmaßstab.
//! Für jede Raumgrenze werden nur zusammenhängende Wandabschnitte geprüft.
//! Ein schräg aufgenommenes Blatt bleibt im eigenen Koordinatensystem.
type P = [f64; 2];

fn kreuz(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn schnitt(a: P, b: P, k: usize, x: f64) -> P {
    let t = (x - a[k]) / (b[k] - a[k]);
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}
/// Flächenanteil bis zur Station x. Auch bei mehreren Teilen heben
/// sich die künstlichen Verbindungsstrecken auf der Schnittgeraden auf.
fn davor(ring: &[P], k: usize, x: f64) -> f64 {
    let mut erster = None;
    let mut ende = None;
    let mut summe = 0.;
    let mut punkt = |p| {
        if let Some(q) = ende {
            summe += kreuz(q, p)
        } else {
            erster = Some(p)
        }
        ende = Some(p);
    };
    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if a[k] <= x {
            punkt(a)
        }
        if (a[k] <= x) != (b[k] <= x) {
            punkt(schnitt(a, b, k, x))
        }
    }
    match (erster, ende) {
        (Some(p), Some(q)) => 0.5 * (summe + kreuz(q, p)).abs(),
        _ => 0.,
    }
}
fn wand(ring: &[P], k: usize, x: f64) -> Option<[P; 2]> {
    if ring.iter().any(|p| (p[k] - x).abs() < 0.01) {
        return None;
    }
    let mut hits = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|(a, b)| (a[k] > x) != (b[k] > x))
        .map(|(&a, &b)| schnitt(a, b, k, x));
    let (a, b) = (hits.next()?, hits.next()?);
    if hits.next().is_some() {
        return None;
    }
    Some(if a[1 - k] < b[1 - k] { [a, b] } else { [b, a] })
}

/// Ein durchgehender Schnitt hat genau zwei Schnittpunkte. Die beiden
/// Teilumrisse behalten die Richtung und alle einspringenden Ecken.
pub(crate) fn bereiche(ring: &[P], k: usize, x: f64) -> Result<[Vec<P>; 2], String> {
    if k > 1 || !x.is_finite() || wand(ring, k, x).is_none() {
        return Err("Kein durchgehender Querschnitt vorhanden.".into());
    }
    let mut teile = [vec![], vec![]];
    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let nr = usize::from(a[k] > x);
        teile[nr].push(a);
        if (a[k] > x) != (b[k] > x) {
            let q = schnitt(a, b, k, x);
            teile[0].push(q);
            teile[1].push(q);
        }
    }
    Ok(teile)
}

/// Die Zielwerte sind kumulierte Flächenanteile. Neben den Zielpunkten
/// stehen Ausweichstellen zwischen Öffnungen zur Wahl. Eine geordnete
/// Folge verhindert, dass eine frühe Trennung die letzte Wand verdrängt.
pub(crate) fn aufteilen(
    ring: &[P],
    anteile: &[f64],
    k: usize,
    abstand: f64,
    frei: impl Fn([P; 2]) -> bool,
) -> Result<Vec<[P; 2]>, String> {
    if !(3..=34).contains(&ring.len())
        || !(1..=7).contains(&anteile.len())
        || k > 1
        || !abstand.is_finite()
        || abstand <= 0.
        || anteile
            .iter()
            .any(|q| !q.is_finite() || *q <= 0. || *q >= 1.)
        || anteile.windows(2).any(|p| p[0] >= p[1])
    {
        return Err("Raumaufteilung und Maßstab prüfen.".into());
    }
    let lo = ring.iter().fold(f64::INFINITY, |s, p| s.min(p[k]));
    let hi = ring.iter().fold(f64::NEG_INFINITY, |s, p| s.max(p[k]));
    let gesamt = davor(ring, k, hi);
    if gesamt < 1e-6 || hi - lo < abstand * (anteile.len() + 1) as f64 {
        return Err(
            "Zu wenig Platz für die Raumfolge. Richtung wechseln oder weniger Räume wählen.".into(),
        );
    }
    // Die gewünschte Teilung zuerst direkt versuchen. Die Rasterstellen
    // werden nur gebraucht, wenn mindestens eine Wand ausweichen muss.
    let mut stationen = Vec::with_capacity(3 * anteile.len());
    let mut direkt = Vec::with_capacity(anteile.len());
    let mut vorher = lo;
    for anteil in anteile {
        let (mut unten, mut oben) = (lo, hi);
        for _ in 0..34 {
            let x = 0.5 * (unten + oben);
            if davor(ring, k, x) < gesamt * anteil {
                unten = x
            } else {
                oben = x
            }
        }
        if unten >= vorher + abstand && unten <= hi - abstand {
            if let Some(s) = wand(ring, k, unten).filter(|&s| frei(s)) {
                direkt.push(s);
            }
        }
        vorher = unten;
        stationen.extend([unten, unten - 0.05 * abstand, oben + 0.05 * abstand]);
    }
    if direkt.len() == anteile.len() {
        return Ok(direkt);
    }
    stationen.extend((1..256).map(|i| lo + (hi - lo) * i as f64 / 256.));
    stationen.sort_by(f64::total_cmp);
    stationen.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    let stellen: Vec<_> = stationen
        .into_iter()
        .filter_map(|x| {
            if x < lo + abstand || x > hi - abstand {
                return None;
            }
            let s = wand(ring, k, x)?;
            frei(s).then(|| (x, davor(ring, k, x) / gesamt, s))
        })
        .collect();
    let mut kosten = vec![f64::INFINITY; stellen.len()];
    let mut wege = Vec::new();
    for (i, &ziel) in anteile.iter().enumerate() {
        let mut neu = vec![f64::INFINITY; stellen.len()];
        let mut davor = vec![usize::MAX; stellen.len()];
        let mut schritt = 0;
        let mut beste = (f64::INFINITY, usize::MAX);
        for (j, &(x, anteil, _)) in stellen.iter().enumerate() {
            while schritt < j && stellen[schritt].0 <= x - abstand {
                if kosten[schritt] < beste.0 {
                    beste = (kosten[schritt], schritt)
                }
                schritt += 1;
            }
            neu[j] = (anteil - ziel).powi(2) + if i == 0 { 0. } else { beste.0 };
            davor[j] = beste.1;
        }
        wege.push(davor);
        kosten = neu;
    }
    let Some(mut j) = (0..kosten.len())
        .filter(|&j| kosten[j].is_finite())
        .min_by(|&a, &b| kosten[a].total_cmp(&kosten[b]))
    else {
        return Err("Keine durchgehende Teilung gefunden. Richtung wechseln oder Wände einzeln an freien Stellen einzeichnen.".into());
    };
    let mut waende = vec![];
    for weg in wege.iter().rev() {
        waende.push(stellen[j].2);
        j = weg[j];
    }
    waende.reverse();
    Ok(waende)
}
