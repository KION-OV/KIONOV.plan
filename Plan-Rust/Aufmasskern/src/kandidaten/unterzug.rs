//! Waagrechte Balken unter der Decke. Verlangt werden eine Unterseite und
//! mindestens eine lotrechte Seite, die bis zur Decke reicht. Ein frei
//! hängender Kanal hat dieselbe Form, erreicht die Decke aber nicht.
use super::ausgleich::{gekappt, median, quantil, streifen, Kasten, Kreis, P2};
use super::stuetze::{spanne, Seite};
use super::*;

const FELD: f64 = 0.05;
/// Größte Unterbrechung, über die zwei gleiche Balken zusammengehören.
const LUECKE: f64 = 3.;
enum Urteil {
    Treffer(Box<Kandidat>, Vec<usize>),
    Offen(&'static str),
    Nichts,
}

pub(super) fn suche(s: &mut Suche, raum: &Raum) -> Result<()> {
    let mut zellen = BTreeMap::<[i64; 2], Vec<usize>>::new();
    for &i in &s.frei {
        let p = s.p[i];
        let [z0, z1] = raum.hoehen(p.x, p.y);
        if raum.enthaelt(&p) && p.z >= (z1 - 1.).max(z0 + 1.5) && p.z <= z1 - 3. * s.t {
            zellen
                .entry([(p.x / FELD).floor() as i64, (p.y / FELD).floor() as i64])
                .or_default()
                .push(i);
        }
    }
    let dicht = zellen
        .iter()
        .filter(|(_, c)| c.len() >= 3)
        .map(|(k, _)| *k)
        .collect::<BTreeSet<_>>();
    let mut balken = Vec::new();
    for gruppe in gruppen(dicht) {
        (s.check)()?;
        let ids = gruppe
            .iter()
            .flat_map(|k| zellen[k].iter().copied())
            .collect::<Vec<_>>();
        if ids.len() < 60 {
            continue;
        }
        let ort = ids.iter().map(|&i| s.p[i]).sum::<V>() / ids.len() as f64;
        match beurteilen(s, raum, &ids, gruppe.len()) {
            Urteil::Nichts => {}
            Urteil::Offen(grund) => s.offen(ort, grund),
            Urteil::Treffer(k, weg) => {
                s.entnehmen(&weg);
                balken.push(*k);
            }
        }
    }
    for mut k in verbinden(balken, s.t) {
        k.hinweise.extend(verdeckt(&k.abschnitte));
        s.befund.kandidaten.push(k);
    }
    Ok(())
}
/// Anteil der Zehnzentimeterfelder entlang der Achse mit mindestens einem Punkt.
fn belegung(a: impl Iterator<Item = f64>, [von, bis]: P2) -> f64 {
    let n = (((bis - von) / 0.1).round() as i64).max(2);
    let da = a
        .map(|a| (((a - von) / (bis - von) * n as f64).floor() as i64).clamp(0, n - 1))
        .collect::<BTreeSet<_>>();
    da.len() as f64 / n as f64
}
/// Dreht die Achse so, dass beide Seiten gemeinsam am besten parallel liegen.
fn ausrichten(q: &[P2], h: &[f64], unten: f64, mut winkel: f64, t: f64) -> f64 {
    for _ in 0..3 {
        let k = Kasten::neu(q, winkel);
        let (mut zaehler, mut nenner) = (0., 0.);
        for lage in [k.grenze[2], k.grenze[3]] {
            let auf = (0..q.len())
                .filter(|&i| seitlich(h[i], unten) && (k.b[i] - lage).abs() <= 2.5 * t)
                .collect::<Vec<_>>();
            if auf.len() < 20 {
                continue;
            }
            let n = auf.len() as f64;
            let ma = auf.iter().map(|&i| k.a[i]).sum::<f64>() / n;
            let mb = auf.iter().map(|&i| k.b[i]).sum::<f64>() / n;
            for &i in &auf {
                zaehler += (k.a[i] - ma) * (k.b[i] - mb);
                nenner += (k.a[i] - ma).powi(2);
            }
        }
        if nenner > 0. {
            winkel += f64::atan(zaehler / nenner);
        }
    }
    winkel
}
/// Zwischen Deckenanschluss und Unterkante, ohne die Kanten selbst.
fn seitlich(h: f64, unten: f64) -> bool {
    h > 0.04 && h < unten - 0.04
}
fn beurteilen(s: &Suche, raum: &Raum, ids: &[usize], zellen: usize) -> Urteil {
    let t = s.t;
    let q = ids
        .iter()
        .map(|&i| [s.p[i].x, s.p[i].y])
        .collect::<Vec<P2>>();
    // Abstand unter der Decke, nach unten wachsend.
    let h = ids
        .iter()
        .map(|&i| raum.decke.z(s.p[i].x, s.p[i].y) - s.p[i].z)
        .collect::<Vec<_>>();
    let winkel = streifen(&q);
    let k = Kasten::neu(&q, winkel);
    if k.laenge() < 1. || k.breite() < 0.08 {
        return Urteil::Nichts;
    }
    let tief = quantil(&h, 0.98);
    let unterseite = h
        .iter()
        .copied()
        .filter(|h| (h - tief).abs() <= 2. * t)
        .collect::<Vec<_>>();
    let unten = median(&unterseite);
    let [z0, z1] = raum.hoehen(s.p[ids[0]].x, s.p[ids[0]].y);
    if unten < 0.08 || unten > (z1 - z0 - 1.5).min(1.) - 0.05 {
        return Urteil::Nichts;
    }
    if zellen as f64 * FELD * FELD < 0.5 * k.laenge() * k.breite()
        || k.breite() > 1.
        || k.laenge() < 2. * k.breite()
    {
        return Urteil::Offen(
            "Bauteile in mehreren Richtungen oder flächiges Bauteil unter der Decke.",
        );
    }
    let winkel = ausrichten(&q, &h, unten, winkel, t);
    let k = Kasten::neu(&q, winkel);
    let g = k.grenze;
    let schnitt =
        k.b.iter()
            .zip(&h)
            .map(|(b, h)| [*b, *h])
            .collect::<Vec<P2>>();
    let umriss = gekappt(
        schnitt.iter().map(|p| {
            (p[0] - g[2])
                .abs()
                .min((p[0] - g[3]).abs())
                .min((p[1] - unten).abs())
        }),
        3. * t,
    );
    if let Some(rund) = Kreis::neu(&schnitt, 8).filter(|r| r.r <= 0.5) {
        if rund.kosten(&schnitt, 3. * t) < umriss {
            // Dünne Rohre prüft anschließend die Leitungssuche.
            return if rund.r <= 0.085 {
                Urteil::Nichts
            } else {
                Urteil::Offen("Rundes Element unter der Decke, für die Leitungssuche zu groß.")
            };
        }
    }
    if umriss >= t {
        return Urteil::Offen("Element unter der Decke ohne eindeutigen Rechteckquerschnitt.");
    }
    let laengs = [g[0], g[1]];
    let boden = (0..q.len())
        .filter(|&i| (h[i] - unten).abs() <= 2. * t && k.b[i] > g[2] + 0.02 && k.b[i] < g[3] - 0.02)
        .collect::<Vec<_>>();
    if boden.len() < 20 || belegung(boden.iter().map(|&i| k.a[i]), laengs) < 0.5 {
        return Urteil::Offen("Unterseite des Elements unter der Decke zu wenig erfasst.");
    }
    let (sin, cos) = winkel.sin_cos();
    let darunter = s
        .frei
        .iter()
        .filter(|&&i| {
            let p = &s.p[i];
            let a = p.x * cos + p.y * sin;
            let b = p.y * cos - p.x * sin;
            let h = raum.decke.z(p.x, p.y) - p.z;
            a > g[0] && a < g[1] && b > g[2] && b < g[3] && h > unten + 0.03 && h < unten + 0.3
        })
        .count();
    if darunter as f64 > 0.2 * boden.len() as f64 {
        return Urteil::Offen(
            "Unter dem Element schließen weitere Flächen an. Eher Wand oder Möbel.",
        );
    }
    let mut hoch = false;
    let seiten = [g[2], g[3]].map(|lage| {
        let auf = (0..q.len())
            .filter(|&i| seitlich(h[i], unten) && (k.b[i] - lage).abs() <= t)
            .collect::<Vec<_>>();
        if auf.len() < 20 || belegung(auf.iter().map(|&i| k.a[i]), laengs) < 0.4 {
            return None;
        }
        hoch |= quantil(&auf.iter().map(|&i| h[i]).collect::<Vec<_>>(), 0.02) <= 0.1;
        let lage = median(&auf.iter().map(|&i| k.b[i]).collect::<Vec<_>>());
        let n = auf.len() as f64;
        let rms = (auf.iter().map(|&i| (k.b[i] - lage).powi(2)).sum::<f64>() / n).sqrt();
        Some(Seite {
            lage,
            rms,
            abstand: (k.laenge() * unten / n).sqrt(),
        })
    });
    if seiten.iter().all(Option::is_none) {
        return Urteil::Offen("Keine lotrechte Seite des Elements unter der Decke erfasst.");
    }
    if !hoch {
        return Urteil::Offen("Das Element erreicht die Decke nicht. Eher Kanal als Unterzug.");
    }
    let (ea, eb) = (V::new(cos, sin, 0.), V::new(-sin, cos, 0.));
    let ma = (g[0] + g[1]) / 2.;
    let mb = (g[2] + g[3]) / 2.;
    let [mx, my] = [ma * cos - mb * sin, ma * sin + mb * cos];
    let [z0, z1] = raum.hoehen(mx, my);
    let mitte = V::new(mx, my, z1 - unten + 0.05);
    let Some((lage, breite, an_wand)) = spanne(seiten[0], seiten[1], [g[2], g[3]], |l| {
        s.wand(mitte, eb, l - mb).map(|x| x + mb)
    }) else {
        return Urteil::Nichts;
    };
    if !(0.08..=1.).contains(&breite.wert) {
        return Urteil::Offen("Element unter der Decke außerhalb üblicher Balkenbreiten.");
    }
    let quadrate = boden.iter().map(|&i| (h[i] - unten).powi(2)).sum::<f64>();
    let streu = (quadrate / boden.len() as f64).sqrt();
    let tiefe = Mass {
        wert: unten,
        unsicherheit: (2. * streu.hypot(raum.decke.rms)).max(0.001),
        herkunft: Herkunft::Gemessen,
    };
    let belege = (0..q.len())
        .filter(|&i| {
            let b = k.b[i];
            let auf_seite = seiten.iter().flatten().any(|x| (b - x.lage).abs() <= t);
            ((h[i] - unten).abs() <= t && b >= lage[0] - t && b <= lage[1] + t)
                || (auf_seite && h[i] < unten)
        })
        .collect::<Vec<_>>();
    let mut teile = laeufe(&belege.iter().map(|&i| k.a[i]).collect::<Vec<_>>(), 0.1);
    let (Some(erster), Some(letzter)) = (teile.first().copied(), teile.last().copied()) else {
        return Urteil::Nichts;
    };
    // Nahe der Wand fehlen Punkte nur, weil sie zur Wandfläche zählen.
    if let Some(x) = s.wand(mitte, ea, erster.von - ma) {
        teile[0].von = (x + ma).min(erster.von);
    }
    if let Some(x) = s.wand(mitte, ea, letzter.bis - ma) {
        let n = teile.len() - 1;
        teile[n].bis = (x + ma).max(letzter.bis);
    }
    let cb = (lage[0] + lage[1]) / 2.;
    let achse = |a: f64| {
        let p = ea * a + eb * cb;
        s.welt(V::new(p.x, p.y, raum.decke.z(p.x, p.y) - unten / 2.))
    };
    let richtung = V::from(achse(letzter.bis)) - V::from(achse(erster.von));
    let Some(richtung) = richtung.try_normalize(1e-6) else {
        return Urteil::Nichts;
    };
    let mut hinweise = vec![format!(
        "Unterseite und {} von 2 Seiten erfasst.",
        seiten.iter().flatten().count()
    )];
    if an_wand {
        hinweise.push("Schließt längs an eine Wand an. Die Einbindung ist nicht sichtbar.".into());
    }
    hinweise
        .push("Auflager und Tragwirkung sind nicht sichtbar. Verkofferung ausschließen.".into());
    let nummern = belege.iter().map(|&i| ids[i]).collect::<Vec<_>>();
    let weg = (0..q.len())
        .filter(|&i| {
            h[i] <= unten + 2. * t && k.b[i] >= lage[0] - 2. * t && k.b[i] <= lage[1] + 2. * t
        })
        .map(|i| ids[i])
        .collect();
    let kandidat = Kandidat {
        klasse: Klasse::Unterzug,
        alternativen: vec![],
        querschnitt: Querschnitt::Rechteck { breite, tiefe },
        richtung: richtung.into(),
        abschnitte: abschnitte(&teile, achse),
        boden: Some(s.welt(V::new(mx, my, z0))[2]),
        decke: Some(s.welt(V::new(mx, my, z1))[2]),
        rms: seiten.iter().flatten().map(|x| x.rms).fold(streu, f64::max),
        punkte: s.nummern(&nummern),
        hinweise,
    };
    Urteil::Treffer(Box::new(kandidat), weg)
}

fn masse(k: &Kandidat) -> Option<[f64; 2]> {
    match &k.querschnitt {
        Querschnitt::Rechteck { breite, tiefe } => Some([breite.wert, tiefe.wert]),
        Querschnitt::Rund { .. } => None,
    }
}
fn umdrehen(k: &mut Kandidat) {
    k.richtung = k.richtung.map(|x| -x);
    k.abschnitte.reverse();
    for a in &mut k.abschnitte {
        std::mem::swap(&mut a.von, &mut a.bis);
    }
}
/// Fluchten zwei Balken mit gleichem Querschnitt, ist das Stück dazwischen
/// verdeckt oder fehlt. Es wird als Annahme eingefügt, nie als gemessen.
fn fortsetzung(a: &Kandidat, b: &Kandidat, t: f64) -> bool {
    let (Some(ma), Some(mb)) = (masse(a), masse(b)) else {
        return false;
    };
    let e = V::from(a.richtung);
    let versatz = V::from(b.anfang()) - V::from(a.ende());
    let laengs = versatz.dot(&e);
    e.dot(&V::from(b.richtung)) > 0.9998
        && (0.01..=LUECKE).contains(&laengs)
        && (versatz - e * laengs).norm() <= 2. * t
        && (0..2).all(|k| (ma[k] - mb[k]).abs() <= 2. * t)
}
fn vereinen(a: &mut Kandidat, b: Kandidat) {
    if b.laenge() > a.laenge() {
        a.querschnitt = b.querschnitt;
    }
    let luecke = Abschnitt {
        von: a.ende(),
        bis: b.anfang(),
        herkunft: Herkunft::Angenommen,
        punkte: 0,
    };
    a.abschnitte.push(luecke);
    a.abschnitte.extend(b.abschnitte);
    a.rms = a.rms.max(b.rms);
    a.punkte.extend(b.punkte);
    a.punkte.sort_unstable();
    a.punkte.dedup();
    for h in b.hinweise {
        if !a.hinweise.contains(&h) {
            a.hinweise.push(h);
        }
    }
    let achse = V::from(a.ende()) - V::from(a.anfang());
    if let Some(e) = achse.try_normalize(1e-6) {
        a.richtung = e.into();
    }
}
fn verbinden(mut liste: Vec<Kandidat>, t: f64) -> Vec<Kandidat> {
    for k in &mut liste {
        let r = k.richtung;
        // Einheitliche Richtung. Ein Balken nahe der Y-Achse zeigt nach hinten.
        let vorn = if r[0].abs() > 0.3 { r[0] } else { r[1] };
        if vorn < 0. {
            umdrehen(k);
        }
    }
    let paar = |l: &[Kandidat]| {
        (0..l.len())
            .flat_map(|i| (0..l.len()).map(move |j| (i, j)))
            .find(|&(i, j)| i != j && fortsetzung(&l[i], &l[j], t))
    };
    while let Some((i, j)) = paar(&liste) {
        let b = liste.remove(j);
        vereinen(&mut liste[if j < i { i - 1 } else { i }], b);
    }
    liste
}
