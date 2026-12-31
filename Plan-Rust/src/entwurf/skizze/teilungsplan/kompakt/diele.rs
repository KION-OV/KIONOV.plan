//! Rechteckige Skizzen mit einer ausdrücklich gewünschten Diele.
//! Diele und Zimmer liegen an der vorhandenen Haustür. Bei Bedarf
//! liegt ein kleiner Nebenraum in einer Ecke eines größeren Raums.
//! Alle Maße im lokalen System sind lichte Maße in Metern.
use super::*;
mod zeichnen;

#[derive(Clone, Copy)]
struct Tasche {
    klein: usize,
    gross: usize,
    breite: f64,
    tiefe: f64,
}

#[derive(Clone)]
struct Eingangsseite {
    ecke: Pt,
    x: Pt,
    y: Pt,
    lang: f64,
    breit: f64,
    rand: f64,
    wand: f64,
    breite: f64,
    eingang: Pt,
    stelle: f64,
    halb: f64,
    fassade: [Vec<(f64, f64, bool)>; 4],
}
impl Eingangsseite {
    fn neu(s: &Suche<'_>, wand: usize, anteil: f64, px: f64, breite: f64) -> Option<Self> {
        let q = &s.basis.lines.ring;
        if q.len() != 4 || wand >= 4 {
            return None;
        }
        let [a, b, c, d] = [1, 2, 3, 4].map(|i| s.v.world(q[(wand + i) % 4]));
        let la = a.dist(b);
        let br = a.dist(d);
        let [aussen, t] = s.basis.widths;
        if la < aussen + 1. || br < aussen + 1. {
            return None;
        }
        let x = (b - a) * (1. / la);
        let y = (d - a) * (1. / br);
        if (b + (d - a)).dist(c) > 1e-5 || (x.x * y.x + x.y * y.y).abs() > 1e-7 {
            return None;
        }
        let h = aussen / 2.;
        let mut fassade: [Vec<_>; 4] = Default::default();
        for &(i, z, w, f) in &s.basis.lines.cuts {
            if i >= 4 {
                return None;
            }
            let nr = (i + 4 - (wand + 1)) % 4;
            let l = if nr % 2 == 0 { la } else { br };
            let ort = if nr < 2 { z } else { 1. - z };
            let meter = w * s.basis.wandmass([q[i], q[(i + 1) % 4]]).ok()?;
            fassade[nr].push((ort * l - h, 0.5 * meter, f));
        }
        let stelle = (1. - anteil) * br - h;
        let halb = 0.5 * px * s.basis.wandmass([q[wand], q[(wand + 1) % 4]]).ok()?;
        Some(Self {
            ecke: a + (x + y) * h,
            x,
            y,
            lang: la - aussen,
            breit: br - aussen,
            rand: h,
            wand: t,
            breite,
            eingang: a + y * (stelle + h),
            stelle,
            halb,
            fassade,
        })
    }
    fn punkt(&self, x: f64, y: f64) -> Pt {
        self.ecke + self.x * x + self.y * y
    }
    fn frei(&self, seite: usize, x: f64) -> bool {
        self.fassade[seite]
            .iter()
            .all(|&(m, h, _)| (x - m).abs() >= h + 0.5 * self.wand + 0.06 - 1e-7)
    }
}

/// Eine durchgehende Diele oder ein Zimmer als Abschluss.
/// Die Reihenfolge beider Seiten ist durch den Index der Wünsche bestimmt.
#[derive(Clone)]
struct Schnitt {
    flur: usize,
    ende: Option<usize>,
    tasche: Option<Tasche>,
    laenge: f64,
    seiten: [f64; 2],
    tiefe: [f64; 2],
    teile: [Vec<usize>; 2],
    masse: Vec<f64>,
    frei: usize,
}

#[derive(Clone)]
struct Folge {
    reihe: [Vec<usize>; 2],
    breite: Vec<f64>,
    links: bool,
    schnitt: Schnitt,
    kosten: f64,
}
impl Schnitt {
    fn berechnen(
        a: &Eingangsseite,
        mut masse: Vec<f64>,
        frei: usize,
        flur: usize,
        ende: Option<usize>,
        tasche: Option<Tasche>,
        teile: [Vec<usize>; 2],
        versatz: Option<(f64, f64)>,
    ) -> Option<Self> {
        let t = a.wand;
        if let Some(q) = tasche {
            masse[q.gross] += (q.breite + t) * (q.tiefe + t);
        }
        let trenn = [0, 1].map(|i| (teile[i].len() - 1) as f64 * t);
        let soll = [0, 1].map(|i| teile[i].iter().map(|&j| masse[j]).sum::<f64>());
        let quer = a.breit - 2. * t;
        let laenge = if let Some((l, _)) = versatz {
            l
        } else {
            match ende {
                None => a.lang,
                Some(i) if i != frei => a.lang - t - masse[i] / a.breit,
                Some(_) => {
                    // Bei veränderlichem Endzimmer ergibt sich die Länge der
                    // Diele aus den drei lichten Flächenstreifen.
                    let mut lo = trenn[0].max(trenn[1]) + 0.01;
                    let mut hi = a.lang - t - 0.8;
                    let sum = |x: f64| {
                        masse[flur] / x + soll[0] / (x - trenn[0]) + soll[1] / (x - trenn[1])
                    };
                    if hi <= lo || sum(hi) > quer {
                        return None;
                    }
                    for _ in 0..30 {
                        let x = (lo + hi) * 0.5;
                        if sum(x) > quer {
                            lo = x
                        } else {
                            hi = x
                        }
                    }
                    (lo + hi) * 0.5
                }
            }
        };
        if laenge <= trenn[0].max(trenn[1]) + a.breite {
            return None;
        }
        if ende.is_some() && a.lang - laenge - t < a.breite + 0.03 {
            return None;
        }
        let mut tiefe = [0, 1].map(|i| soll[i] / (laenge - trenn[i]));
        let mut seiten = [laenge; 2];
        if let Some((_, offset)) = versatz {
            // Der gemeinsame Abschluss kann ein Fenster treffen. Beide
            // Zimmerreihen dürfen einzeln vor der Diele enden. Der letzte
            // Raum umfasst dann die Versprünge. Seine Fläche muss offen sein.
            if ende != Some(frei) {
                return None;
            }
            let gang = masse[flur] / laenge;
            let spiel = gang * 0.5 - a.halb - 0.06;
            if spiel < 0. {
                return None;
            }
            tiefe[0] = a.stelle - gang * 0.5 - t + spiel * offset;
            tiefe[1] = quer - gang - tiefe[0];
            for i in 0..2 {
                if tiefe[i] <= 0. {
                    return None;
                }
                seiten[i] = trenn[i] + soll[i] / tiefe[i];
                let ecke = laenge - seiten[i];
                if ecke < 0.3 || ecke > 0.5 * laenge {
                    return None;
                }
            }
        } else {
            for i in 0..2 {
                if teile[i].contains(&frei) {
                    tiefe[i] = quer - tiefe[1 - i] - masse[flur] / laenge
                }
            }
        }
        if ende.is_some() && (!a.frei(0, seiten[0] + t * 0.5) || !a.frei(2, seiten[1] + t * 0.5)) {
            return None;
        }
        let gang = quer - tiefe[0] - tiefe[1];
        if tiefe.iter().any(|&v| v < a.breite + 0.04)
            || gang < a.breite + 0.15
            || a.stelle - a.halb < tiefe[0] + t + 0.06
            || a.stelle + a.halb > a.breit - tiefe[1] - t - 0.06
        {
            return None;
        }
        for y in [tiefe[0] + t * 0.5, a.breit - tiefe[1] - t * 0.5] {
            if !a.frei(3, y) || ende.is_none() && !a.frei(1, y) {
                return None;
            }
        }
        Some(Self {
            flur,
            ende,
            tasche,
            laenge,
            seiten,
            tiefe,
            teile,
            masse,
            frei,
        })
    }
    fn breiten(&self, a: &Eingangsseite) -> Option<Vec<f64>> {
        let t = a.wand;
        let mut b = vec![0.; self.masse.len()];
        for (i, teil) in self.teile.iter().enumerate() {
            let mut rest = self.seiten[i] - t * (teil.len() - 1) as f64;
            for &j in teil {
                if j != self.frei {
                    b[j] = self.masse[j] / self.tiefe[i];
                    rest -= b[j];
                }
            }
            if teil.contains(&self.frei) {
                b[self.frei] = rest;
            }
            for &j in teil {
                let mut licht = b[j];
                if let Some(q) = self.tasche.filter(|q| q.gross == j) {
                    if self.tiefe[i] - q.tiefe - t < 0.85 {
                        return None;
                    }
                    licht -= q.breite + t;
                }
                if licht < a.breite + 0.15 {
                    return None;
                }
            }
        }
        Some(b)
    }
}

/// Suche die Reihenfolge entlang einer Fassade, ohne die Fenster
/// zu verschieben. Nicht passende Abzweige fallen sofort weg.
fn ordnen(
    a: &Eingangsseite,
    seite: usize,
    werte: &[f64],
    licht: &[f64],
    ids: &mut [usize],
    i: usize,
    x: f64,
    kosten: f64,
    beste: &mut Vec<(f64, Vec<usize>)>,
) {
    for j in i..ids.len() {
        ids.swap(i, j);
        let id = ids[i];
        let ende = x + werte[id];
        let letzter = i + 1 == ids.len();
        if letzter || a.frei(seite, ende + 0.5 * a.wand) {
            let fenster = a.fassade[seite]
                .iter()
                .any(|&(m, _, f)| f && m > x && m < ende);
            let wert = kosten + if fenster { 0. } else { licht[id] };
            if letzter {
                beste.push((wert, ids.to_vec()));
                beste.sort_by(|x, y| x.0.total_cmp(&y.0));
                beste.truncate(3);
            } else {
                ordnen(
                    a,
                    seite,
                    werte,
                    licht,
                    ids,
                    i + 1,
                    ende + a.wand,
                    wert,
                    beste,
                )
            }
        }
        ids.swap(i, j);
    }
}
fn folgen(schnitt: Schnitt, a: &Eingangsseite, licht: &[f64], vorn: &mut Vec<Folge>) {
    let Some(b) = schnitt.breiten(a) else { return };
    let mut seiten: [Vec<(f64, Vec<usize>)>; 2] = Default::default();
    let mut kosten = 0.;
    let form = |x: f64, y: f64| 0.006 * (x / y + y / x - 2.);
    for (i, seite) in seiten.iter_mut().enumerate() {
        let mut z = schnitt.teile[i].clone();
        for &id in &z {
            kosten += form(b[id], schnitt.tiefe[i]);
        }
        ordnen(a, i * 2, &b, licht, &mut z, 0, 0., 0., seite);
        if seite.is_empty() {
            return;
        }
    }
    if let Some(j) = schnitt.ende {
        kosten += form(a.lang - schnitt.laenge - a.wand, a.breit);
        kosten += 0.01 * (2. * schnitt.laenge - schnitt.seiten[0] - schnitt.seiten[1]);
        if !a.fassade[1].iter().any(|o| o.2)
            && !(0..2).any(|i| {
                a.fassade[i * 2]
                    .iter()
                    .any(|o| o.2 && o.0 > schnitt.seiten[i])
            })
        {
            kosten += licht[j];
        }
    }
    for (u, p) in &seiten[0] {
        for (v, q) in &seiten[1] {
            for links in [true, false] {
                if !links && schnitt.tasche.is_none() {
                    continue;
                }
                let wert = kosten + u + v;
                if vorn.len() >= 24 && vorn.last().is_some_and(|x| x.kosten <= wert) {
                    continue;
                }
                let nr = vorn.partition_point(|x| x.kosten <= wert);
                vorn.insert(
                    nr,
                    Folge {
                        reihe: [p.clone(), q.clone()],
                        breite: b.clone(),
                        links,
                        schnitt: schnitt.clone(),
                        kosten: wert,
                    },
                );
                vorn.truncate(24);
            }
        }
    }
}

fn suchen(
    s: &Suche<'_>,
    a: &Eingangsseite,
    flur: usize,
    stop: &AtomicBool,
    versetzt: bool,
) -> R<Vec<Folge>> {
    let n = s.wuensche.len();
    let ziel = &s.basis.soll;
    let offen = ziel.iter().filter(|&&m| m == 0.).count();
    let rest = ((a.breit * a.lang - ziel.iter().sum::<f64>()) / (offen.max(1) as f64)).max(1.);
    let masse = ziel
        .iter()
        .map(|&m| if m == 0. { rest } else { m })
        .collect::<Vec<_>>();
    let frei = ziel.iter().position(|&x| x == 0.).unwrap_or_else(|| {
        masse
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0
    });
    if versetzt && (ziel[frei] > 0. || frei == flur) {
        return Ok(vec![]);
    }
    let licht = s
        .wuensche
        .iter()
        .map(|w| lichtbedarf(&w.0))
        .collect::<Vec<_>>();
    let mut taschen = vec![None];
    // Den kleinsten gewünschten Nebenraum an der Diele anordnen.
    let klein = (0..n)
        .filter(|&i| i != flur && i != frei && prio(&s.wuensche[i].0) >= ENDPUNKT)
        .min_by(|&i, &j| masse[i].total_cmp(&masse[j]));
    if let Some(klein) = klein {
        let breite = (0.68 * masse[klein]).sqrt().max(a.breite + 0.20);
        let tiefe = masse[klein] / breite;
        if tiefe > a.breite + 0.04 {
            for gross in 0..n {
                if gross != flur && gross != klein && masse[gross] > masse[klein] {
                    taschen.push(Some(Tasche {
                        klein,
                        gross,
                        breite,
                        tiefe,
                    }));
                }
            }
        }
    }
    let mut vorn = vec![];
    for tasche in taschen {
        for ende in std::iter::once(None).chain((0..n).map(Some)) {
            if ende
                .is_some_and(|j| j == flur || tasche.is_some_and(|q| j == q.gross || j == q.klein))
            {
                continue;
            }
            if versetzt && ende != Some(frei) {
                continue;
            }
            let ids = (0..n)
                .filter(|&i| i != flur && Some(i) != ende && !tasche.is_some_and(|q| q.klein == i))
                .collect::<Vec<_>>();
            if ids.len() < 2 {
                continue;
            }
            for maske in 1..(1 << ids.len()) - 1 {
                if stop.load(Ordering::Acquire) {
                    return Err("Raumaufteilung abgebrochen.".into());
                }
                let mut teile = [vec![], vec![]];
                for (j, &i) in ids.iter().enumerate() {
                    teile[(maske >> j) & 1].push(i)
                }
                if versetzt {
                    for i in 7..=18 {
                        for f in [0., -0.5, 0.5, -0.9, 0.9, -1., 1.] {
                            let mass = Some((a.lang * i as f64 / 20., f));
                            if let Some(schnitt) = Schnitt::berechnen(
                                a,
                                masse.clone(),
                                frei,
                                flur,
                                ende,
                                tasche,
                                teile.clone(),
                                mass,
                            ) {
                                folgen(schnitt, a, &licht, &mut vorn);
                            }
                        }
                    }
                } else if let Some(schnitt) =
                    Schnitt::berechnen(a, masse.clone(), frei, flur, ende, tasche, teile, None)
                {
                    folgen(schnitt, a, &licht, &mut vorn);
                }
            }
        }
    }
    Ok(vorn)
}

pub(super) fn vorschlaege(s: &Suche<'_>, stop: &AtomicBool) -> R<Vec<Variante>> {
    let mut ergebnis = vec![];
    let Some(breite) = s.tuer else {
        return Ok(ergebnis);
    };
    let Some(flur) = s.wuensche.iter().position(|w| prio(&w.0) == 0.) else {
        return Ok(ergebnis);
    };
    if s.basis.lines.ring.len() != 4 || s.wuensche.len() < 4 {
        return Ok(ergebnis);
    }
    let mut seiten = [false; 4];
    for &(wand, t, px, fenster) in &s.basis.lines.cuts {
        if fenster || wand >= 4 || seiten[wand] {
            continue;
        }
        seiten[wand] = true;
        let Some(a) = Eingangsseite::neu(s, wand, t, px, breite) else {
            continue;
        };
        for versetzt in [false, true] {
            if versetzt && ergebnis.iter().filter(|v: &&Variante| v.trifft).count() >= 3 {
                continue;
            }
            for f in suchen(s, &a, flur, stop, versetzt)? {
                if stop.load(Ordering::Acquire) {
                    return Err("Raumaufteilung abgebrochen.".into());
                }
                if let Ok(v) = f.umsetzen(s, &a) {
                    ergebnis.push(v)
                }
            }
        }
    }
    Ok(ergebnis)
}
