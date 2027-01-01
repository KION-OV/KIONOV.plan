//! Zusatzdiagnose bei unveränderten Zielen. Die Zuordnung gilt für die
//! ganze Schnittzelle und verdeckt keine Einzelwerte.
use super::*;

fn ort(p: Punkt) -> [i64; 3] {
    p.map(|x| (x * 1e9).round() as i64)
}
fn teile(m: &Netz) -> Vec<BTreeSet<&str>> {
    let mut v = vec![BTreeSet::new(); m.punkte.len()];
    for (q, _, id) in &m.schalen {
        for &i in q {
            v[i].insert(id.as_str());
        }
    }
    for (i, j, _, _, id) in &m.staebe {
        v[*i].insert(id.as_str());
        v[*j].insert(id.as_str());
    }
    v
}

pub(super) fn zonen(s: &System, m: &Netz) -> Vec<usize> {
    let mut punkt = m
        .lager
        .difference(&m.verteilt)
        .copied()
        .collect::<BTreeSet<_>>();
    for a in m.arme.iter().filter(|v| !m.linienenden.contains(&v.ende)) {
        punkt.extend([a.bezug, a.ende]);
    }
    let lasten = s
        .lasten
        .iter()
        .filter_map(|l| l.punkt.map(ort))
        .collect::<BTreeSet<_>>();
    for (i, q) in m.punkte.iter().enumerate() {
        if lasten.contains(&ort(*q)) {
            punkt.insert(i);
        }
    }
    let linie = m
        .arme
        .iter()
        .filter(|v| m.linienenden.contains(&v.ende))
        .flat_map(|v| [v.bezug, v.ende])
        .collect::<BTreeSet<_>>();
    let verbindung = teile(m);
    let mut kanten = BTreeMap::new();
    for (q, _, id) in &m.schalen {
        for (&a, &b) in q.iter().zip(q.iter().cycle().skip(1)) {
            *kanten.entry((id, a.min(b), a.max(b))).or_insert(0usize) += 1;
        }
    }
    let mut rand = BTreeSet::new();
    for ((id, i, j), n) in kanten {
        if n == 1 {
            rand.extend([(id, i), (id, j)]);
        }
    }
    m.schalen
        .iter()
        .map(|(q, _, id)| {
            if q.iter().any(|i| punkt.contains(i)) {
                0
            } else if q
                .iter()
                .any(|&i| linie.contains(&i) || rand.contains(&(id, i)) || verbindung[i].len() > 1)
            {
                1
            } else {
                2
            }
        })
        .collect()
}

fn naehte(m: &Netz) -> BTreeMap<(&str, &str), f64> {
    let mut kanten = BTreeMap::<(usize, usize), BTreeSet<&str>>::new();
    for (q, _, id) in &m.schalen {
        for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
            kanten.entry((i.min(j), i.max(j))).or_default().insert(id);
        }
    }
    for &(i, j, _, _, ref id) in &m.staebe {
        kanten.entry((i.min(j), i.max(j))).or_default().insert(id);
    }
    let mut aus = BTreeMap::new();
    for ((i, j), ids) in kanten {
        if ids.len() < 2 {
            continue;
        }
        let l = norm(minus(m.punkte[i], m.punkte[j]));
        for (k, &a) in ids.iter().enumerate() {
            for &b in ids.iter().skip(k + 1) {
                *aus.entry((a, b)).or_default() += l;
            }
        }
    }
    aus
}

pub(super) fn vergleichen(
    s: &System,
    a: Sichtlauf<'_>,
    b: Sichtlauf<'_>,
    feld: &flaechen::Flächen,
    grenzen: &schnitte::Grenzen,
) -> R<crate::lauf::Netzabgleich> {
    let fix = |m: &Netz| {
        m.lager
            .difference(&m.verteilt)
            .map(|&i| (ort(m.punkte[i]), m.fix.get(&i).copied().unwrap_or_default()))
            .collect::<BTreeSet<_>>()
    };
    let arme = |m: &Netz| {
        m.arme
            .iter()
            .filter(|v| !m.linienenden.contains(&v.ende))
            .map(|v| {
                (
                    v.id.clone(),
                    v.ziel.clone(),
                    ort(m.punkte[v.ende]),
                    ort(m.punkte[v.bezug]),
                )
            })
            .collect::<BTreeSet<_>>()
    };
    if arme(a.m) != arme(b.m) {
        return Err("Anschluss oder Versatzarm verändert sich bei Verfeinerung.".into());
    }
    if fix(a.m) != fix(b.m) {
        return Err("Punktlager oder Freiheitsgrade verändern sich bei Verfeinerung.".into());
    }
    let bettung = |m: &Netz| {
        m.punkte
            .iter()
            .enumerate()
            .filter_map(|(i, _)| m.federn.get(&i))
            .map(|f| f[2])
            .sum::<f64>()
            + m.polster
                .iter()
                .flat_map(|p| &p.zellen)
                .flat_map(|z| z.k.iter().flatten())
                .sum::<f64>()
    };
    // Arbeit bei starrer Einheitsverschiebung und erste Momente
    // der Federverteilung. Gilt für Linienfedern und für beide
    // Bettungsmatrizen, auch wenn ihre Knoten unterschiedlich sind.
    let lager = |m: &Netz| {
        let mut werte = [[0.; 4]; 6];
        let mut addiere = |i: usize, j: usize, k: f64| {
            werte[j][0] += k;
            for d in 0..3 {
                werte[j][d + 1] += k * m.punkte[i][d];
            }
        };
        // Die vertikale Feder steht im reduzierten System am Master.
        // Für das erste Moment gilt ihre tatsächliche Lage am Fundament.
        let sohle = m
            .sohlen
            .values()
            .flatten()
            .map(|&(i, j, _)| (j, i))
            .collect::<BTreeMap<_, _>>();
        for &i in &m.lager {
            if let Some(v) = m.federn.get(&i) {
                for (j, &k) in v.iter().enumerate() {
                    addiere(
                        if j == 2 {
                            sohle.get(&i).copied().unwrap_or(i)
                        } else {
                            i
                        },
                        j,
                        k,
                    );
                }
            }
        }
        for f in &m.polster {
            for z in &f.zellen {
                for (i, row) in z.knoten.into_iter().zip(&z.k) {
                    addiere(i, 2, row.iter().sum());
                }
            }
        }
        werte
    };
    for (j, (x, y)) in lager(a.m).into_iter().zip(lager(b.m)).enumerate() {
        if x.iter().zip(y).any(|(u, v)| {
            !u.is_finite() || !v.is_finite() || (u - v).abs() > 1e-5 + 1e-9 * u.abs().max(v.abs())
        }) {
            return Err(format!("Lager · Richtung {} · Federsteifigkeit oder erste Momente verändern sich bei der Netzteilung. {x:?} gegen {y:?}.",j+1));
        }
    }
    let naht = |m: &Netz| teile(m).iter().filter(|v| v.len() > 1).count();
    let [vor, nach] = [a.m, b.m].map(naehte);
    if let Some((i, j)) = vor
        .keys()
        .chain(nach.keys())
        .find(|k| !vor.contains_key(*k) || !nach.contains_key(*k))
    {
        return Err(format!(
            "{i} · {j} · Gemeinsame FE-Kante nur in einer Netzstufe. Kopplung prüfen."
        ));
    }
    let mut verbund_m = Vec::new();
    // Die Endpunktvariante wurde oben als Paar einzelner Arme geprüft.
    for l in s.verbund.iter().filter(|l| !l.nur_enden) {
        verbund_m.push((
            l.id.clone(),
            l.ziel.clone(),
            l.oben,
            [l.laenge(a.m)?, l.laenge(b.m)?],
        ));
    }
    let mut v = crate::lauf::Netzabgleich {
        streifen: Vec::new(),
        verbund_m,
        naehte_m: vor
            .iter()
            .map(|(&(i, j), &l)| (i.into(), j.into(), [l, nach[&(i, j)]]))
            .collect(),
        gemeinsam_xyz: [[0; 2]; 3],
        neu_xyz: [[0; 2]; 3],
        lager: [a.m.lager.len(), b.m.lager.len()],
        bettung_kn_m: [bettung(a.m), bettung(b.m)],
        arme: b.m.arme.len() - b.m.linienenden.len(),
        linienarme: [a.m.linienenden.len(), b.m.linienenden.len()],
        nahtpunkte: [naht(a.m), naht(b.m)],
        arbeit: BTreeMap::new(),
        last_delta: [0.; 6],
        lager_delta: [0.; 6],
        rest: [0.; 2],
    };
    // Elementweise Grenzwerte bleiben im flächendeckenden Vergleich.
    // Zur Einordnung nur tatsächliche FE-Knoten der neuen Stufe betrachten.
    let index = |m: &Netz| {
        m.punkte
            .iter()
            .enumerate()
            .map(|(i, p)| (ort(*p), i))
            .collect::<BTreeMap<_, _>>()
    };
    let alt = index(a.m);
    let fein = index(b.m);
    let gemeinsam = alt
        .iter()
        .filter_map(|(p, &i)| Some((i, *fein.get(p)?)))
        .collect::<Vec<_>>();
    let mut neu = BTreeMap::new();
    for h in &feld.punkte {
        let p = ort(h.p);
        if !alt.contains_key(&p) {
            if let Some(&j) = fein.get(&p) {
                neu.entry(j).or_insert(h.alt);
            }
        }
    }
    let zaehlen = |z: &mut [[usize; 2]; 3], u: Punkt, w: Punkt| {
        for j in 0..3 {
            z[j][0] += 1;
            z[j][1] += usize::from((u[j] - w[j]).abs() > grenzen.limit(u[j], w[j], "mm"));
        }
    };
    for (name, (x, y)) in a.m.faelle.iter().zip(a.l.faelle.iter().zip(&b.l.faelle)) {
        if let (Some(u), Some(w)) = (&x.arbeit, &y.arbeit) {
            v.arbeit.insert(name.clone(), [u.clone(), w.clone()]);
        }
        for &(i, j) in &gemeinsam {
            zaehlen(&mut v.gemeinsam_xyz, x.u[i], y.u[j]);
        }
        for (&j, &h) in &neu {
            zaehlen(&mut v.neu_xyz, flaechen::interpolieren(a.m, x, h), y.u[j]);
        }
        v.rest[0] = v.rest[0].max(x.fehler);
        v.rest[1] = v.rest[1].max(y.fehler);
        for j in 0..6 {
            v.last_delta[j] = v.last_delta[j].max((x.last[j] - y.last[j]).abs());
            v.lager_delta[j] = v.lager_delta[j].max((x.reaktion[j] - y.reaktion[j]).abs());
        }
    }
    Ok(v)
}
