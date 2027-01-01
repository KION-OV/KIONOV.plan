//! Vergleich am realen Streifen. Knotenkräfte sind bei Halbierung der
//! Einflusslänge keine vergleichbaren Punktlasten. Die virtuelle Arbeit
//! wird deshalb in beiden Netzen mit denselben linearen Testfunktionen
//! des Ausgangsverbunds ausgewertet, einschließlich der beiden Randhüte.
//! Zusätzlich die zu Biegung und Rotation des Balkens konjugierten Kräfte
//! auf denselben Stationen vergleichen. Beide Vergleiche bleiben bindend.
use super::*;
use crate::{
    fem::norm,
    lauf::streifen::{druck, Messung},
    system::minus,
};

type Last = [f64; 6];
fn station(a: Punkt, b: Punkt, x: Punkt) -> R<f64> {
    let d = minus(b, a);
    let t = crate::polygon::dot(minus(x, a), d) / crate::polygon::dot(d, d);
    let ort = plus(a, d.map(|q| q * t));
    if norm(minus(x, ort)) > 1e-8 || !(-1e-8..=1. + 1e-8).contains(&t) {
        return Err("Station außerhalb der Streifenachse.".into());
    }
    Ok(t.clamp(0., 1.))
}
fn intervall(x: &[f64], t: f64) -> R<(usize, f64)> {
    if x.len() < 2 || t < x[0] - 1e-8 || t > x[x.len() - 1] + 1e-8 {
        return Err("Station außerhalb der Kontaktlinie.".into());
    }
    let i = x.partition_point(|&s| s < t).clamp(1, x.len() - 1) - 1;
    let h = x[i + 1] - x[i];
    if h <= 1e-10 {
        return Err("Doppelte Streifenstation.".into());
    }
    Ok((i, ((t - x[i]) / h).clamp(0., 1.)))
}
// Transponierte Interpolation der Stabachse. Die Querverschiebung
// ist kubisch, die Verdrehung e × u' dazu quadratisch. Ein Quermoment
// leistet daher auch Arbeit an der Translation des groben Stabknotens.
fn hermite(a: Punkt, b: Punkt, t: f64, k: Last) -> [Last; 2] {
    use crate::{polygon::dot, system::kreuz};
    let d = minus(b, a);
    let l = norm(d);
    let e = d.map(|x| x / l);
    let [x, y, z, mx, my, mz] = k;
    let f = [x, y, z];
    let m = [mx, my, mz];
    let n = dot(e, f);
    let torsion = dot(e, m);
    let q = kreuz(m, e);
    let biegung = kreuz(e, f);
    let h = t * t * (3. - 2. * t);
    let dh = 6. * t * (1. - t) / l;
    let formen = [
        (
            1. - t,
            1. - h,
            -dh,
            l * t * (1. - t).powi(2),
            (1. - t) * (1. - 3. * t),
        ),
        (t, h, dh, -l * t * t * (1. - t), t * (3. * t - 2.)),
    ];
    formen.map(|(w, h, dh, g, dg)| {
        let mut r = [0.; 6];
        for j in 0..3 {
            r[j] = w * n * e[j] + h * (f[j] - n * e[j]) + dh * q[j];
            r[j + 3] = w * torsion * e[j] + g * biegung[j] + dg * (m[j] - torsion * e[j]);
        }
        r
    })
}
fn verteilen(orte: &[Punkt], werte: &[(Punkt, Last)], stab: bool) -> R<Vec<Last>> {
    let (a, b) = (orte[0], orte[orte.len() - 1]);
    let x = orte
        .iter()
        .map(|&q| station(a, b, q))
        .collect::<R<Vec<_>>>()?;
    let mut aus = vec![[0.; 6]; x.len()];
    let mut treffer = vec![false; x.len()];
    for &(p, kraft) in werte {
        let (i, t) = intervall(&x, station(a, b, p)?)?;
        let kraefte = if stab {
            hermite(orte[i], orte[i + 1], t, kraft)
        } else {
            [kraft.map(|v| v * (1. - t)), kraft.map(|v| v * t)]
        };
        for (j, w) in [(i, 1. - t), (i + 1, t)] {
            treffer[j] |= w > 1e-10;
            for k in 0..6 {
                aus[j][k] += kraefte[j - i][k];
            }
        }
    }
    if treffer.contains(&false) {
        return Err("Unbelegter Abschnitt im Streifenverbund.".into());
    }
    // Die Projektion reproduziert Translation und Starrkörperdrehung.
    // Damit müssen Last und Moment um den Ursprung erhalten bleiben.
    let mut rest = [0.; 6];
    // Unabhängige Arbeitsprobe für w = s² und den zugehörigen
    // Neigungsvektor bei horizontalen Streifen (s in m ab Verbundbeginn).
    let e = minus(b, a).map(|v| v / norm(minus(b, a)));
    let mut arbeit = 0_f64;
    for (p, f, w) in werte
        .iter()
        .map(|&(p, f)| (p, f, 1.))
        .chain(orte.iter().zip(&aus).map(|(&p, &f)| (p, f, -1.)))
    {
        let mom = crate::system::kreuz(p, [f[0], f[1], f[2]]);
        if stab {
            let s = crate::polygon::dot(e, minus(p, a));
            arbeit += w * s * (s * f[2] + 2. * (e[1] * f[3] - e[0] * f[4]));
        }
        for j in 0..3 {
            rest[j] += w * f[j];
            rest[3 + j] += w * (f[3 + j] + mom[j]);
        }
    }
    if !arbeit.is_finite() || arbeit.abs() > 1e-5 {
        return Err("Biegearbeit am Streifen bei der Projektion verändert.".into());
    }
    if rest.iter().any(|q| !q.is_finite() || q.abs() > 1e-5) {
        return Err("Kraft oder Moment des Verbunds bei der Projektion verändert.".into());
    }
    Ok(aus)
}

pub(super) fn messen(
    a: Sichtlauf<'_>,
    b: Sichtlauf<'_>,
    g: &schnitte::Grenzen,
    raster: &mut BTreeMap<String, Vec<Punkt>>,
    stop: &AtomicBool,
) -> R<Vec<Messung>> {
    let mut aus = Vec::new();
    if a.m.sohlen.keys().ne(b.m.sohlen.keys())
        || a.m.sohlmatrix.is_empty() != b.m.sohlmatrix.is_empty()
    {
        return Err("Streifen oder Bettungsansatz im Kontrollnetz geändert.".into());
    }
    if a.m.sohlen.is_empty() {
        return Ok(aus);
    }
    for (k, name) in a.m.faelle.iter().enumerate() {
        abbrechen(stop)?;
        let netze = [a, b];
        let druecke = netze.map(|v| {
            let mut d = BTreeMap::new();
            druck(v.m, &v.l.faelle[k], &mut d);
            d
        });
        let arme = netze.map(|v| v.m.anschlusskraefte(&v.l.faelle[k]));
        for id in a.m.sohlen.keys() {
            let mut paar = |ort_m: Punkt,
                            groesse: &str,
                            einheit: &str,
                            werte: [f64; 2],
                            bereich: Option<[Punkt; 2]>|
             -> R<()> {
                if !werte.iter().all(|v| v.is_finite()) {
                    return Err(format!("{id} · {name} · {groesse} fehlt."));
                }
                // Für Pressungen gibt es kein absolutes Ziel in kPa. Die
                // relative Grenze gilt ohne Zuschlag in einer fremden Einheit.
                let grenze = g.limit(werte[0], werte[1], einheit);
                aus.push(Messung {
                    teil: id.clone(),
                    fall: name.clone(),
                    ort_m,
                    groesse: groesse.into(),
                    einheit: einheit.into(),
                    werte,
                    grenze,
                    bereich,
                });
                Ok(())
            };
            let elemente = netze.map(|v| {
                v.m.staebe
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| &t.4 == id)
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            });
            if elemente.iter().any(Vec::is_empty) {
                return Err(format!("{id} · Fundamentstab fehlt."));
            }
            let enden = [0, 1].map(|r| {
                let m = netze[r].m;
                let an = elemente[r][0];
                let ab = *elemente[r].last().unwrap();
                [
                    (m.punkte[m.staebe[an].0], an),
                    (m.punkte[m.staebe[ab].1], ab),
                ]
            });
            let druckwerte = [0, 1].map(|r| {
                netze[r].m.sohlen[id]
                    .iter()
                    .zip(&druecke[r][id].streifen)
                    .map(|(&(i, _, _), v)| (i, v.3))
                    .collect::<BTreeMap<_, _>>()
            });
            for u in 0..2 {
                let p = enden[0][u].0;
                if norm(minus(p, enden[1][u].0)) > 1e-8 {
                    return Err(format!("{id} · Streifenende verschoben."));
                }
                for (j, c) in ["N", "Qy", "Qz", "T", "My", "Mz"].iter().enumerate() {
                    let v = [0, 1].map(|r| {
                        netze[r].l.faelle[k].enden[enden[r][u].1][6 * u + j]
                            * if u == 0 { -1. } else { 1. }
                    });
                    paar(
                        p,
                        &format!("Ende {} · {c}", ["A", "B"][u]),
                        if j < 3 { "kN" } else { "kNm" },
                        v,
                        None,
                    )?;
                    if j < 3 && !a.m.sohlmatrix.is_empty() {
                        // Zusätzlich zum diskreten Stabende einen Freischnitt
                        // mit linear verteilter Bodenpressung ausgeben. Das
                        // äquivalente Lastpaar hat denselben ersten Moment.
                        let frei = [0, 1].map(|r| {
                            let m = netze[r].m;
                            let el = enden[r][u].1;
                            let (i, l, breite, _, _) = m.staebe[el];
                            let druck = |n| druckwerte[r][&n];
                            let reaktion = norm(minus(m.punkte[i], m.punkte[l]))
                                * breite
                                * (druck(i) + druck(l) + druck([i, l][u]))
                                / 6.;
                            v[r] + [1., -1.][u] * reaktion * m.stabachsen(el)[j][2]
                        });
                        paar(
                            p,
                            &format!("Freischnitt {} · {c}", ["A", "B"][u]),
                            "kN",
                            frei,
                            None,
                        )?;
                    }
                }
            }
            let (von, bis) = (enden[0][0].0, enden[0][1].0);
            let richtung = minus(bis, von);
            let s = |p: Punkt| crate::polygon::dot(minus(p, von), richtung);
            let mut reihen = [Vec::new(), Vec::new()];
            let mut stellen = Vec::new();
            let mut last = [Vec::new(), Vec::new()];
            for r in 0..2 {
                let m = netze[r].m;
                let f = &netze[r].l.faelle[k];
                let d = &druecke[r][id];
                if !d.rest_kn.is_finite()
                    || d.rest_kn >= 1e-5
                    || (d.flaeche_m2 - druecke[0][id].flaeche_m2).abs() > 1e-7
                {
                    return Err(format!(
                        "{id} · Fläche oder Gleichgewicht der Sohle prüfen."
                    ));
                }
                for (&(i, _, _), &(q, _, _, p)) in m.sohlen[id].iter().zip(&d.streifen) {
                    let t = station(von, bis, m.punkte[i])?;
                    reihen[r].push((t, -f.u[i][2], p));
                    stellen.push((t, q));
                }
                reihen[r].sort_by(|x, y| x.0.total_cmp(&y.0));
                for (arm, kraft) in m.arme.iter().zip(&arme[r]).filter(|(x, _)| &x.id == id) {
                    last[r].push((m.punkte[arm.ende], kraft.0));
                }
                last[r].sort_by(|x, y| s(x.0).total_cmp(&s(y.0)));
                if last[r].len() < 2 {
                    return Err(format!("{id} · Kein durchgehender Verbund."));
                }
            }
            let xs = reihen
                .each_ref()
                .map(|v| v.iter().map(|q| q.0).collect::<Vec<_>>());
            stellen.sort_by(|x, y| x.0.total_cmp(&y.0));
            stellen.dedup_by(|x, y| (x.0 - y.0).abs() < 1e-10);
            for (t, ort) in stellen {
                let mut v = [[0.; 2]; 2];
                for r in 0..2 {
                    let (i, h) = intervall(&xs[r], t)?;
                    let (l, u) = (reihen[r][i], reihen[r][i + 1]);
                    v[0][r] = (1. - h) * l.1 + h * u.1;
                    v[1][r] = (1. - h) * l.2 + h * u.2;
                }
                paar(ort, "Setzung", "mm", v[0], None)?;
                paar(ort, "Sohlpressung", "kN/m²", v[1], None)?;
            }
            let orte = raster
                .entry(id.clone())
                .or_insert_with(|| last[0].iter().map(|v| v.0).collect());
            for (art, stab) in [("Verbund", false), ("Stabverbund", true)] {
                let alt = verteilen(orte, &last[0], stab).map_err(|e| format!("{id} · {e}"))?;
                let neu = verteilen(orte, &last[1], stab).map_err(|e| format!("{id} · {e}"))?;
                for (i, &p) in orte.iter().enumerate() {
                    let bereich = [orte[i.saturating_sub(1)], orte[(i + 1).min(orte.len() - 1)]];
                    for (j, c) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].iter().enumerate() {
                        paar(
                            p,
                            &format!("{art} · {c}"),
                            if j < 3 { "kN" } else { "kNm" },
                            [alt[i][j], neu[i][j]],
                            Some(bereich),
                        )?;
                    }
                }
            }
        }
    }
    Ok(aus)
}

#[test]
fn streifen_mit_linearer_setzung_und_kubischer_verbundprobe() -> R<()> {
    for n in [1, 2, 4, 8] {
        let mut m = Netz::default();
        m.faelle = vec!["G".into()];
        m.material.insert("S".into(), [30e6, 0.2]);
        let h = 3. / n as f64;
        let mut lasten = Vec::new();
        // p = 20 (1+x) kPa bei w = (1+x) mm. Diese starre Bewegung
        // erzeugt keine Biegung. Die äußere Last wird über unabhängige
        // Gaußpunkte gegen die linearen vertikalen Freiheitsgrade integriert.
        for i in 0..=n {
            m.punkte.push([h * i as f64, 0., 0.]);
            m.fix.insert(i, [true, true, false, true, false, true]);
        }
        for i in 0..n {
            m.staebe.push((i, i + 1, 0.65, 0.50, "S".into()));
            for u in [-1., 1.] {
                let t = 0.5 * (1. + u / 3_f64.sqrt());
                let f = -0.65 * 20. * (1. + (i as f64 + t) * h) * h / 2.;
                m.lasten.push((i, 2, (1. - t) * f, 0));
                m.lasten.push((i + 1, 2, t * f, 0));
            }
            // Unabhängig davon eine konstante Last von 1 kN/m mit
            // Einspannmomenten ±h²/12 auf dieselben alten Enden abbilden.
            for (j, sign) in [(i, -1.), (i + 1, 1.)] {
                lasten.push((m.punkte[j], [0., 0., h / 2., 0., sign * h * h / 12., 0.]));
            }
        }
        let mut s = System::default();
        s.streifen.insert("S".into(), 20.);
        s.streifen_integral = true;
        crate::lauf::streifen::einsetzen(&s, &mut m)?;
        let l = fem::rechnen(&m, false)?;
        let f = &l.faelle[0];
        let mut d = BTreeMap::new();
        druck(&m, f, &mut d);
        let b = &d["S"];
        assert!((b.kraft_kn - 97.5).abs() < 1e-6 && b.rest_kn < 1e-6);
        assert!((f.reaktion[4] + 175.5).abs() < 1e-6);
        assert!((f.arbeit.as_ref().unwrap().federn - 0.273).abs() < 1e-8);
        for (p, _, _, q) in &b.streifen {
            assert!((q - 20. * (1. + p[0])).abs() < 1e-6);
        }
        let v = verteilen(&[m.punkte[0], m.punkte[n]], &lasten, true)?;
        assert!((v[0][4] + 0.75).abs() < 1e-10 && (v[1][4] - 0.75).abs() < 1e-10);
        assert!(v.iter().all(|q| (q[2] - 1.5).abs() < 1e-10));
    }
    Ok(())
}
