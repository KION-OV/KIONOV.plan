//! Punktweiser Vergleich auf den gemeinsamen Schnittdreiecken. Es
//! werden keine Spannungen in einen benachbarten Werkstoff fortgesetzt.
//! Einseitige Grenzwerte an derselben Koordinate bleiben getrennt.
//!
//! Ein Dreieckspolynom zweiten Grades hat sechs Bernstein-Koeffizienten.
//! Die Koeffizientenhülle kann die Einhaltung des Projektziels über die
//! ganze Zelle belegen. Wo sie dafür zu weit ist, wird nur die Auswertung
//! unterteilt. Ein unentschiedener Bereich bleibt als solcher sichtbar.
use super::*;
mod messort;
const K: usize = 13;
pub(super) const NAMEN: [&str; K] = [
    "Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy", "ux", "uy", "uz", "Q*x", "Q*y",
];
pub(super) fn einheit(k: usize) -> &'static str {
    match k {
        3..=5 => "kNm/m",
        8..=10 => "mm",
        _ => "kN/m",
    }
}
#[derive(Clone, Copy, Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ort {
    pub faces: [usize; 2],
    pub xyz_m: Punkt,
    pub reference: f64,
    pub refined: f64,
    pub limit: f64,
    pub ratio: f64,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Teil {
    pub component: &'static str,
    pub unit: &'static str,
    pub cells: usize,
    pub area_m2: f64,
    pub over: usize,
    pub unresolved: usize,
    /// Jeweils Referenz, Folgestufe und Differenz am selben Ort.
    pub rms: Punkt,
    pub worst: Ort,
    pub largest_change: Ort,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Satz {
    pub case: String,
    pub family: &'static str,
    pub member: String,
    pub components: Vec<Teil>,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ergebnis {
    pub zonen: [BTreeMap<String, [usize; 3]>; 3],
    pub wechsel: [BTreeMap<String, usize>; 3],
    pub messorte: Vec<crate::lauf::Feldpunkt>,
    pub exceeded: usize,
    pub uncertain: usize,
    pub comparisons: usize,
    pub unobserved: usize,
    pub by_member: Vec<Satz>,
    pub stored_all: bool,
    pub controlling: Option<Satz>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Fund {
    pub ort: Ort,
    pub fall: usize,
    pub komponente: usize,
    pub unsicher: bool,
    pub score: f64,
    pub gewicht: f64,
}
type Poly = [f64; 6];
type Koord = [Punkt; 3];
const ECKEN: Koord = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
fn in_welt(w: Punkt, p: Koord) -> Punkt {
    std::array::from_fn(|r| p[0][r] + w[1] * (p[1][r] - p[0][r]) + w[2] * (p[2][r] - p[0][r]))
}
fn mitte(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + 0.5 * (b[i] - a[i]))
}
fn wert(c: Poly, n: Punkt) -> f64 {
    let [x, y, z] = n;
    x * (x * c[0] + 2. * y * c[3]) + y * (y * c[1] + 2. * z * c[4]) + z * (z * c[2] + 2. * x * c[5])
}
fn ueber(c: Poly, p: Koord) -> Poly {
    // Teilpolynom über die Polarform q(a,b). Exakt einschließlich
    // aller neuen Kantenkoeffizienten, ohne ein zweites FE-Netz.
    let mut v = [0.; 6];
    for i in 0..3 {
        let a = p[i];
        let b = p[(i + 1) % 3];
        v[i] = wert(c, a);
        for j in 0..3 {
            let k = (j + 1) % 3;
            v[i + 3] += c[j] * a[j] * b[j] + c[j + 3] * (a[j] * b[k] + a[k] * b[j]);
        }
    }
    v
}
fn bern(v: Poly) -> Poly {
    let mut c = v;
    for i in 0..3 {
        c[i + 3] = 2. * v[i + 3] - 0.5 * (v[i] + v[(i + 1) % 3]);
    }
    c
}
fn quadrat(c: Poly) -> f64 {
    // Mittelwert q² über das Dreieck. Exakte baryzentrische
    // Monomintegration bis Grad 4, auch für innere Drehungen.
    let mut v = 0.;
    for i in 0..3 {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        v += 6. * c[i] * c[i]
            + 2. * c[i] * c[j]
            + 4. * c[3 + i] * c[3 + i]
            + 4. * c[3 + i] * c[3 + j]
            + 2. * c[3 + i] * (3. * (c[i] + c[j]) + c[k]);
    }
    (v / 90.).max(0.)
}
fn abzug(a: Poly, b: Poly) -> Poly {
    std::array::from_fn(|i| a[i] - b[i])
}
fn betrag(c: Poly) -> f64 {
    c.into_iter().fold(0., |a, b| a.max(b.abs()))
}

#[derive(Clone, Copy, Default, Debug)]
struct Differenz {
    // Punkte in lokalen baryzentrischen Koordinaten.
    ratio: f64,
    max: f64,
    krit: Punkt,
    spitze: Punkt,
    unsicher: bool,
}
impl Differenz {
    fn wert(&mut self, n: Punkt, a: f64, b: f64, abs: f64, rel: f64) {
        let diff = (a - b).abs();
        let k = diff / (abs + rel * a.abs().max(b.abs()));
        if k > self.ratio {
            self.ratio = k;
            self.krit = n;
        }
        if diff > self.max {
            self.max = diff;
            self.spitze = n;
        }
    }
    fn spitzen(&mut self, a: Poly, b: Poly, abs: f64, rel: f64) {
        let d = abzug(a, b);
        let mut pruefe = |n: Punkt| self.wert(n, wert(a, n), wert(b, n), abs, rel);
        for i in 0..3 {
            let j = (i + 1) % 3;
            // Ableitung entlang der Kante i → j.
            let kr = d[i] - 2. * d[3 + i] + d[j];
            if kr != 0. {
                let t = (d[i] - d[3 + i]) / kr;
                if t > 0. && t < 1. {
                    let mut n = [0.; 3];
                    n[i] = 1. - t;
                    n[j] = t;
                    pruefe(n);
                }
            }
        }
        // Innerer stationärer Punkt. Bei singulärer Hesse-Matrix
        // liegen die Extremwerte auch auf dem Rand.
        let u = d[0] - d[3];
        let v = d[0] - d[5];
        let x = d[1] - 2. * d[3] + d[0];
        let y = d[2] - 2. * d[5] + d[0];
        let z = d[4] + d[0] - d[3] - d[5];
        let det = x * y - z * z;
        if det != 0. {
            let (r, s) = ((u * y - v * z) / det, (v * x - u * z) / det);
            if r > 0. && s > 0. && r + s < 1. {
                pruefe([1. - r - s, r, s]);
            }
        }
    }
    // max(|a|,|b|) = (|a-b| + |a+b|)/2. Für beide Richtungen
    // ein gemeinsames t ∈ [-1,1] für die ganze Bernstein-Hülle
    // suchen. t(a+b) ist überall eine untere Schranke für |a+b|.
    fn huelle(a: Poly, b: Poly, abs: f64, rel: f64) -> bool {
        if !(0. ..=2.).contains(&rel) {
            return false;
        }
        [-1., 1.].into_iter().all(|s| {
            let (mut unten, mut oben) = (-1_f64, 1_f64);
            for (&x, y) in a.iter().zip(b) {
                let d = s * (1. - 0.5 * rel) * (x - y) - abs;
                let r = 0.5 * rel * (x + y);
                // Bei Rundungsunsicherheit keinen Nachweis ableiten.
                let z = d + 64. * f64::EPSILON * (x.abs() + y.abs() + abs);
                if r > 0. {
                    unten = unten.max(z / r);
                } else if r < 0. {
                    oben = oben.min(z / r);
                } else if z > 0. {
                    return false;
                }
            }
            unten <= oben
        })
    }
    fn grenze(
        &mut self,
        a: Poly,
        b: Poly,
        abs: f64,
        rel: f64,
        gebiet: Koord,
        stufe: usize,
        quadratisch: bool,
    ) {
        if self.ratio > 1. {
            return;
        }
        let d = abzug(a, b);
        if betrag(d) <= abs {
            return;
        }
        // |d| <= abs + rel max(|a|,|b|). Für ±d genügt jeweils
        // EINE über das ganze Teildreieck gültige affine Schranke
        // aus den Polynomen ±a, ±b. Keine Punktschrankenkombination.
        if [1., -1.].into_iter().all(|u| {
            [a, b].into_iter().any(|q| {
                [rel, -rel]
                    .into_iter()
                    .any(|v| (0..6).all(|i| u * d[i] - v * q[i] <= abs))
            })
        }) {
            return;
        }
        let m = [0, 1, 2].map(|i| mitte(ECKEN[i], ECKEN[(i + 1) % 3]));
        for n in [m[0], m[1], m[2], [1. / 3.; 3]] {
            self.wert(in_welt(n, gebiet), wert(a, n), wert(b, n), abs, rel);
        }
        if self.ratio > 1. {
            return;
        }
        if quadratisch && Self::huelle(a, b, abs, rel) {
            return;
        }
        if stufe == 0 {
            if quadratisch {
                // Schmale Überschreitungen bei Gegenzeichen finden.
                // Ein gefundener Punkt kann nur ein Verfehlen belegen.
                // Ohne gesicherte Hülle bleibt das Dreieck sonst offen.
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    let vor = a[i] + b[i];
                    if vor.signum() == (a[j] + b[j]).signum() {
                        continue;
                    }
                    let (mut l, mut r) = (ECKEN[i], ECKEN[j]);
                    for _ in 0..40 {
                        let n = mitte(l, r);
                        let (x, y) = (wert(a, n), wert(b, n));
                        self.wert(in_welt(n, gebiet), x, y, abs, rel);
                        if self.ratio > 1. {
                            return;
                        }
                        if vor.signum() == (x + y).signum() {
                            l = n;
                        } else {
                            r = n;
                        }
                    }
                }
            }
            self.unsicher = true;
            return;
        }
        for t in [
            [ECKEN[0], m[0], m[2]],
            [ECKEN[1], m[1], m[0]],
            [ECKEN[2], m[2], m[1]],
            m,
        ] {
            self.grenze(
                ueber(a, t),
                ueber(b, t),
                abs,
                rel,
                t.map(|n| in_welt(n, gebiet)),
                stufe - 1,
                quadratisch,
            );
        }
    }
    fn messen(a: Poly, b: Poly, abs: f64, rel: f64, gebogen: bool) -> Self {
        let mut d = Self {
            krit: ECKEN[0],
            spitze: ECKEN[0],
            ..Default::default()
        };
        for i in 0..3 {
            d.wert(ECKEN[i], a[i], b[i], abs, rel);
        }
        if gebogen {
            d.spitzen(a, b, abs, rel);
            d.grenze(a, b, abs, rel, ECKEN, 2, false);
            if d.unsicher && d.ratio <= 1. {
                d.unsicher = false;
                d.grenze(a, b, abs, rel, ECKEN, 5, true);
            }
        } else {
            // Affin: max(|a|,|b|) wechselt nur an a=b und a=-b.
            // Bei a=b verschwindet die Differenz. In jedem Teilpolygon
            // ist der Quotient zweier affiner Funktionen mit positivem
            // Nenner auf jeder Strecke monoton oder konstant. Deshalb
            // zusätzlich alle Schnitte der Kanten mit a+b=0 prüfen.
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (s, t) = (a[i] + b[i], a[j] + b[j]);
                if (s < 0. && t > 0.) || (s > 0. && t < 0.) {
                    let l = s / (s - t);
                    let mut n = [0.; 3];
                    n[i] = 1. - l;
                    n[j] = l;
                    d.wert(n, wert(a, n), wert(b, n), abs, rel);
                }
            }
        }
        d.unsicher &= d.ratio <= 1.;
        d
    }
}

fn polynome(
    v: &fem::Verlauf,
    p: Koord,
    q: Option<&schnitte::schub::Feld>,
    m: &Netz,
    i: usize,
    u: Koord,
) -> [Poly; K] {
    let mut erg = [[0.; 6]; K];
    for j in 0..3 {
        let a = v.bei(p[j]);
        for r in 0..8 {
            erg[r][j] = a[r];
        }
        for r in 0..3 {
            erg[8 + r][j] = u[j][r];
        }
        if let Some(t) = q {
            [erg[11][j], erg[12][j]] = t.ort(m, i, p[j]);
        }
    }
    for j in 0..3 {
        let k = (j + 1) % 3;
        for x in &mut erg {
            x[j + 3] = 0.5 * (x[j] + x[k]);
        }
        if m.innenrotation {
            let w = v.bei(mitte(p[j], p[k]));
            for h in 3..6 {
                erg[h][j + 3] = w[h];
            }
        }
    }
    if m.innenrotation {
        for y in &mut erg[3..6] {
            *y = bern(*y);
        }
    }
    erg
}
fn qfelder(r: Sichtlauf<'_>, k: usize) -> Option<&[Option<schnitte::schub::Feld>]> {
    r.schnitte
        .shear_recovery
        .as_ref()
        .and_then(|v| v.cases.get(k))
        .map(|z| z.feld.as_slice())
}

impl Teil {
    fn buchen(
        &mut self,
        c: &flaechen::Schnittzelle,
        a: Poly,
        b: Poly,
        abs: f64,
        rel: f64,
        gebogen: bool,
        lokal: bool,
        marke: &mut Fund,
        fall: usize,
        h: usize,
    ) -> R<bool> {
        if !a.iter().chain(&b).all(|x| x.is_finite()) {
            return Err("Nicht endliches Schalenfeld in der adaptiven Netzfolge.".into());
        }
        let d = Differenz::messen(a, b, abs, rel, gebogen);
        let ort = |n| {
            let (x, y) = (wert(a, n), wert(b, n));
            let limit = abs + rel * x.abs().max(y.abs());
            Ort {
                faces: [c.i, c.j],
                xyz_m: in_welt(n, c.ps),
                reference: x,
                refined: y,
                limit,
                ratio: (x - y).abs() / limit,
            }
        };
        if d.ratio > self.worst.ratio || self.cells == 0 {
            self.worst = ort(d.krit);
        }
        if d.max > (self.largest_change.reference - self.largest_change.refined).abs()
            || self.cells == 0
        {
            self.largest_change = ort(d.spitze);
        }
        self.cells += 1;
        self.area_m2 += c.area;
        self.over += usize::from(d.ratio > 1.);
        self.unresolved += usize::from(d.unsicher);
        for (u, p) in self.rms.iter_mut().zip([a, b, abzug(a, b)]) {
            let integral = if gebogen {
                quadrat(p)
            } else {
                let [x, y, z, ..] = p;
                ((x + y + z).powi(2) + x * x + y * y + z * z) / 12.
            };
            *u += c.area * integral;
        }
        let wechsel = d.ratio > 1. && wert(a, d.krit) * wert(b, d.krit) < 0.;
        // Die Netzsteuerung bleibt unabhängig vom schärferen lokalen
        // Nachweis. Dieselben Eckindikatoren und Unterteilungen der
        // Hüllkurve wie vor dem affinen Vergleich wählen die Bereiche.
        // Für Ziel und Bericht sind alle neuen Überschreitungen gebucht.
        let d = if lokal && !gebogen {
            let mut hinweis = Differenz {
                krit: ECKEN[0],
                spitze: ECKEN[0],
                ..Default::default()
            };
            for i in 0..3 {
                hinweis.wert(ECKEN[i], a[i], b[i], abs, rel);
            }
            hinweis.grenze(a, b, abs, rel, ECKEN, 2, false);
            hinweis.unsicher &= hinweis.ratio <= 1.;
            hinweis
        } else {
            d
        };
        let score = if d.unsicher { 1. } else { d.ratio };
        if !score.is_finite() || !score.powi(2).is_finite() {
            return Err("Toleranz zu klein zur Skalierung der Feldabweichung.".into());
        }
        if score > marke.score || marke.ort.limit == 0. {
            *marke = Fund {
                ort: ort(d.krit),
                fall,
                komponente: h,
                unsicher: d.unsicher,
                score,
                gewicht: 0.,
            };
        }
        Ok(wechsel)
    }
}
pub(super) fn auswerten(
    s: &System,
    a: Sichtlauf<'_>,
    b: Sichtlauf<'_>,
    feld: &flaechen::Flächen,
    auftrag: &Auftrag,
    orte: Option<&[crate::lauf::Feldpunkt]>,
    grenzen: &schnitte::Grenzen,
    stop: &AtomicBool,
) -> R<(Ergebnis, Vec<Fund>)> {
    let mut fund = vec![Fund::default(); b.m.schalen.len()];
    let mut z = Ergebnis {
        stored_all: true,
        ..Default::default()
    };
    if fund.is_empty() {
        return Ok((z, fund));
    }
    let zonen = abgleich::zonen(s, b.m);
    let vorher = abgleich::zonen(s, a.m);
    let mut statistik = [[[0_usize; 4]; K]; 3];
    let mut auswahl = messort::Auswahl::default();
    let bezug = auftrag.knickfall.as_deref();
    let mut teile = BTreeMap::<&str, usize>::new();
    let teil =
        a.m.schalen
            .iter()
            .map(|(_, _, id)| {
                let i = teile.len();
                *teile.entry(id).or_insert(i)
            })
            .collect::<Vec<_>>();
    let mut namen = vec![""; teile.len()];
    for (name, k) in &teile {
        namen[*k] = name;
    }
    let rel = grenzen.relativ_prozent / 100.;
    let werte = |m: &Netz, t: &fem::Fall| {
        (0..m.schalen.len())
            .map(|i| fem::Verlauf::neu(m, t, i))
            .collect::<R<Vec<_>>>()
    };
    let mut area = vec![0.; fund.len()];
    for c in &feld.zellen {
        area[c.j] += c.area;
    }
    z.stored_all = teile.len().saturating_mul(b.l.faelle.len()) <= 20_000;
    let mut fuehrend = -1.;
    for (k, name) in b.m.faelle.iter().enumerate() {
        abbrechen(stop)?;
        let alt = &a.l.faelle[k];
        let neu = &b.l.faelle[k];
        let f = werte(a.m, alt)?;
        let g = werte(b.m, neu)?;
        let q = qfelder(a, k);
        let r = qfelder(b, k);
        let wege = feld
            .punkte
            .iter()
            .map(|h| {
                [
                    flaechen::interpolieren(a.m, alt, h.alt),
                    flaechen::interpolieren(b.m, neu, h.neu),
                ]
            })
            .collect::<Vec<_>>();
        let mut daten = namen
            .iter()
            .map(|id| Satz {
                member: id.to_string(),
                case: name.clone(),
                family: bauwerkslauf::familie(b.m, s, k),
                components: (0..K)
                    .map(|h| Teil {
                        component: NAMEN[h],
                        unit: einheit(h),
                        ..Default::default()
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let suchen = orte.is_none() && bezug.is_none_or(|v| v == name);
        for (i, c) in feld.zellen.iter().enumerate() {
            if i % 1024 == 0 {
                abbrechen(stop)?;
            }
            let alt = q.and_then(|v| v.get(c.i)).and_then(Option::as_ref);
            let neu = r.and_then(|v| v.get(c.j)).and_then(Option::as_ref);
            if alt.is_some() != neu.is_some() {
                return Err(format!(
                    "{} · Querkraftausgleich nur in einem Netz.",
                    a.m.schalen[c.i].2
                ));
            }
            let x = polynome(&f[c.i], c.ps, alt, a.m, c.i, c.orte.map(|h| wege[h][0]));
            let y = polynome(&g[c.j], c.ps, neu, b.m, c.j, c.orte.map(|h| wege[h][1]));
            if suchen {
                auswahl.beachten(k, c, vorher[c.i].min(zonen[c.j]), &x, &y, alt.is_some());
            }
            let w = &mut daten[teil[c.i]].components;
            for h in 0..if alt.is_some() { K } else { 11 } {
                let abs = grenzen.limit(0., 0., einheit(h));
                let (vor, offen) = (w[h].over, w[h].unresolved);
                let wechsel = w[h].buchen(
                    c,
                    x[h],
                    y[h],
                    abs,
                    rel,
                    a.m.innenrotation && (3..6).contains(&h),
                    !auftrag.einheitlich,
                    &mut fund[c.j],
                    k,
                    h,
                )?;
                let anzahl = &mut statistik[zonen[c.j]][h];
                anzahl[3] += usize::from(wechsel);
                anzahl[0] += 1;
                anzahl[1] += w[h].over - vor;
                anzahl[2] += w[h].unresolved - offen;
            }
        }
        for mut d in daten {
            d.components.retain(|v| v.cells > 0);
            let mut max = 0_f64;
            for t in &mut d.components {
                t.rms = t.rms.map(|x| (x / t.area_m2).sqrt());
                if !t.rms.iter().all(|v| v.is_finite()) {
                    return Err("Ungültiges Feldintegral in der automatischen Netzfolge.".into());
                }
                z.exceeded += t.over;
                z.uncertain += t.unresolved;
                z.comparisons += t.cells;
                max = max.max(t.worst.ratio);
            }
            if z.stored_all {
                z.by_member.push(d);
            } else if max > fuehrend {
                z.controlling = Some(d);
                fuehrend = max;
            }
        }
    }
    for (i, zone) in statistik.iter().enumerate() {
        for (h, &[n, ueber, offen, wechsel]) in zone.iter().enumerate() {
            if n > 0 {
                z.zonen[i].insert(NAMEN[h].into(), [n, ueber, offen]);
                z.wechsel[i].insert(NAMEN[h].into(), wechsel);
            }
        }
    }
    z.messorte = auswahl.auswerten(orte, &auftrag.messpunkte, [a, b], grenzen, stop)?;
    for (a0, u) in area.iter().zip(&mut fund) {
        if *a0 <= 0. || u.ort.limit <= 0. {
            z.unobserved += 1;
        }
        u.gewicht = *a0 * u.score.powi(2);
    }
    if z.unobserved > 0 {
        return Err("Die Netzfolge enthält Schalen ohne gemeinsamen Flächenvergleich.".into());
    }
    Ok((z, fund))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn innere_spitze_und_quadratisches_integral() {
        // 1−(x−0.2)²−2(y−0.3)². Keiner der sechs Stützwerte
        // überschreitet 0,99. Das innere Extremum ist 1.
        let x = |[_, x, y]: Punkt| 1. - (x - 0.2).powi(2) - 2. * (y - 0.3).powi(2);
        let v = bern([
            x(ECKEN[0]),
            x(ECKEN[1]),
            x(ECKEN[2]),
            x([0.5, 0.5, 0.]),
            x([0., 0.5, 0.5]),
            x([0.5, 0., 0.5]),
        ]);
        let d = Differenz::messen([0.; 6], v, 0.99, 0., true);
        assert!(
            d.ratio > 1. && (d.max - 1.).abs() < 1e-12 && (d.spitze[2] - 0.3).abs() < 1e-12,
            "{d:?}"
        );
        assert!((quadrat([1.; 6]) - 1.).abs() < 1e-12);
        assert!((quadrat([0., 1., 0., 0., 0., 0.]) - 1. / 15.).abs() < 1e-12);
        assert!((quadrat([0., 0., 0., 0.5, 0., 0.]) - 1. / 90.).abs() < 1e-12);
        // An Ecken und Kantenmitte innerhalb der Grenze. Die schmale
        // Zone des Vorzeichenwechsels liegt zwischen den Stützstellen.
        let linear = |x: f64, y: f64| [x, y, x, (x + y) / 2., (x + y) / 2., x];
        let r = Differenz::messen(linear(-3., 97.), linear(-3.011, 96.989), 0.01, 0.01, false);
        assert!(r.ratio > 1. && !r.unsicher && (r.krit[1] - 0.030055).abs() < 1e-10);
        // a=x²−0,03 und b=a+δ. Das Minimum des Nenners liegt
        // bei a=−b, also exakt bei 0,01 + 0,005δ.
        let a = [-0.03, 0.97, -0.03, -0.03, -0.03, -0.03];
        let probe = |d| Differenz::messen(a, a.map(|v| v + d), 0.01, 0.01, true);
        let gut = probe(0.01004);
        let rot = probe(0.01006);
        assert!(gut.ratio <= 1. && !gut.unsicher, "{gut:?}");
        assert!(rot.ratio > 1. && !rot.unsicher, "{rot:?}");
        let ok = Differenz::messen([0.; 6], v, 1.05, 0., true);
        assert!(!ok.unsicher && ok.ratio < 1., "{ok:?}");
    }
}
