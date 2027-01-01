//! Gemeinsame starre Sohle zweier überlappender Rechtecke. Vorprüfung
//! des Vollkontakts aus Kraft- und Momentengleichgewicht, ohne Zugfedern.
use super::*;

struct Sohle {
    a: f64,
    mitte: P,
    // Integrale x², xy, y² in Schwerpunktachsen, m⁴.
    flaechenmomente: [f64; 3],
    ecken: Vec<P>,
}
impl Sohle {
    fn neu(p: &Rechteck, q: &Rechteck) -> Option<Self> {
        if p.z != q.z {
            return None;
        }
        let schnitt = schneiden(&p.ecken, &q.ecken);
        if flaeche(&schnitt) <= BERUEHRUNG {
            return None;
        }
        let (a, mitte) = vereinigung(&p.ecken, &q.ecken, &schnitt);
        let mut m = [0.; 3];
        let lokal = |[x, y]: P| [x - mitte[0], y - mitte[1]];
        // Signierte Dreiecke mit dem Schwerpunkt als gemeinsamem Ursprung.
        for (ring, v) in [(&p.ecken, 1.), (&q.ecken, 1.), (&schnitt, -1.)] {
            for i in 0..ring.len() {
                let [x, y] = lokal(ring[i]);
                let [u, w] = lokal(ring[(i + 1) % ring.len()]);
                let d = v * (x * w - y * u) / 12.;
                m[0] += d * (x * x + x * u + u * u);
                m[1] += d * (x * y + u * w + (x * w + y * u) / 2.);
                m[2] += d * (y * y + y * w + w * w);
            }
        }
        let ecken = p.ecken.iter().chain(&q.ecken).copied().map(lokal).collect();
        Some(Self {
            a,
            mitte,
            flaechenmomente: m,
            ecken,
        })
    }
    fn druck(&self, n: f64, mx: f64, my: f64) -> Option<P> {
        let [xx, xy, yy] = self.flaechenmomente;
        let det = xx * yy - xy * xy;
        if !(det > 0. && self.a > 0. && n > 0.) {
            return None;
        }
        let dx = (my * yy + mx * xy) / det;
        let dy = (-mx * xx - my * xy) / det;
        let mut extrem = [f64::INFINITY, f64::NEG_INFINITY];
        for &[x, y] in &self.ecken {
            let p = n / self.a + x * dx + y * dy;
            if !p.is_finite() {
                return None;
            }
            extrem = [extrem[0].min(p), extrem[1].max(p)];
        }
        Some(extrem)
    }
    fn last(&self, f: &Fundament, fall: &Value) -> Option<[f64; 3]> {
        let q = &fall["atBaseLocal"];
        let (s, c) = f.winkel.to_radians().sin_cos();
        let (n, u, v) = (-q[2].as_f64()?, q[3].as_f64()?, q[4].as_f64()?);
        Some([
            n,
            c * u - s * v - (f.ort[1] - self.mitte[1]) * n,
            s * u + c * v + (f.ort[0] - self.mitte[0]) * n,
        ])
    }
}
// Nur vollständig zugeordnete Laufkombinationen bei identischen
// Flächenlasten. Keine Paarrechnung bei weiteren Überlappungen.
pub(super) fn paar(werte: &[(usize, Fundament, Value)]) -> Vec<(usize, usize, String)> {
    let mut aus = vec![];
    let r: Vec<_> = werte
        .iter()
        .map(|(_, f, _)| Rechteck::fundament(f))
        .collect();
    let mut paare = vec![];
    let mut zahl = vec![0; r.len()];
    for (i, p) in r.iter().enumerate() {
        for j in i + 1..r.len() {
            if flaeche(&schneiden(&p.ecken, &r[j].ecken)) > BERUEHRUNG {
                zahl[i] += 1;
                zahl[j] += 1;
                paare.push((i, j));
            }
        }
    }
    for (i, j) in paare {
        let (a, f, x) = &werte[i];
        let (b, g, y) = &werte[j];
        if zahl[i] != 1
            || zahl[j] != 1
            || a == b
            || f.knoten.keys().any(|k| g.knoten.contains_key(k))
            || !f.oberbau_allein
            || !g.oberbau_allein
            || [f.tiefe, f.beton, f.erde, f.satt, f.wasser]
                != [g.tiefe, g.beton, g.erde, g.satt, g.wasser]
        {
            continue;
        }
        let Some(s) = Sohle::neu(&r[i], &r[j]) else {
            continue;
        };
        let (Some(xs), Some(ys)) = (x.as_array(), y.as_array()) else {
            continue;
        };
        for (p, fp) in xs.iter().zip(&f.faelle) {
            let Some(name) = p["sourceCombination"].as_str() else {
                continue;
            };
            let passt = |v: &Value| v["sourceCombination"] == name && v["kind"] == p["kind"];
            if xs.iter().filter(|v| passt(v)).count() != 1
                || ys.iter().filter(|v| passt(v)).count() != 1
            {
                continue;
            }
            let Some((q, fq)) = ys.iter().zip(&g.faelle).find(|(q, _)| passt(q)) else {
                continue;
            };
            if fp.gw != fq.gw
                || fp.trocken != fq.trocken
                || fp.situation != fq.situation
                || p["factors"] != q["factors"]
            {
                continue;
            }
            let (Some([n1, u, v]), Some([n2, w, z]), Some(gewicht)) = (
                s.last(f, p),
                s.last(g, q),
                p["additionalCompressionKN"].as_f64(),
            ) else {
                continue;
            };
            let n = n1 + n2 + gewicht * s.a / (f.bx * f.by);
            let (mx, my) = (u + w, v + z);
            let text = match s.druck(n, mx, my) {
                Some([min, max]) if min >= 0. => {
                    format!("rechnerischer Vollkontakt {min:.3} bis {max:.3} kPa")
                }
                Some([min, _]) => format!(
                    "Vollkontakt unmöglich (Minimum {min:.3} kPa). Teilkontakt gesondert berechnen"
                ),
                None => "kein auswertbarer Druckzustand".into(),
            };
            aus.push((*a,*b,format!("{} + {} · {name} · Vorprüfung gemeinsame starre Sohle {:.3} m² · N {n:.3} kN, Mx/My um Schwerpunkt {mx:.3}/{my:.3} kNm · {text}. Gemeinsamer Nachweis offen.",f.id,g.id,s.a)));
        }
    }
    aus
}

#[test]
fn str08_paar_bindet_lauf_last_und_wasserstand() {
    let ort = |x, y| [x, y, -0.5];
    let a = Fundament {
        id: "A".into(),
        ort: ort(2., 0.),
        bx: 4.,
        by: 2.,
        dicke: 0.5,
        oberbau_allein: true,
        faelle: vec![ec7::Fall::default()],
        ..Default::default()
    };
    let b = Fundament {
        id: "B".into(),
        ort: ort(0., 1.5),
        winkel: 90.,
        bx: 3.,
        ..a.clone()
    };
    let fall = |n: f64, mx: f64, my: f64, z: f64| serde_json::json!([{"kind":"ULS_STR","sourceCombination":"STR 1","atBaseLocal":[0.,0.,-n,mx,my,0.],"additionalCompressionKN":z,"factors":[1.,1.,1.]}]);
    // Druck 100 kPa, davon 10 aus der gemeinsamen Platte. Teil B
    // erhält das Quadrat der Überdeckung nicht. Sein Rest hat 5 m²
    // mit Schwerpunkt (-0,1 / 1,7), lokal (+0,2 / +0,1).
    let mut werte = vec![
        (0, a, fall(720., 0., 0., 80.)),
        (1, b, fall(450., -45., 90., 60.)),
    ];
    let aus = paar(&werte);
    assert_eq!(aus.len(), 1);
    assert!(aus[0].2.contains("100.000 bis 100.000"), "{aus:?}");
    werte[1].1.faelle[0].gw = Some(0.1);
    assert!(paar(&werte).is_empty());
    werte[1].1.faelle[0].gw = None;
    werte[1].2[0]["sourceCombination"] = serde_json::json!("STR 2");
    assert!(paar(&werte).is_empty());
}
#[test]
fn str08_starre_sohle_grenze_und_schiefes_kreuz() {
    let a = Rechteck::neu("A", [2., 0., 0.], 0., [4., 2.], 0.5);
    let s = Sohle::neu(&a, &a).unwrap();
    // N/A = 75 kPa, W = 16/3 m³, Randspannung null bei 400 kNm.
    let [min, max] = s.druck(600., 0., 400.).unwrap();
    assert!(min.abs() < 1e-10 && (max - 150.).abs() < 1e-10);
    assert!(s.druck(600., 0., 400.001).unwrap()[0] < 0.);
    assert!(s.druck(0., 0., 0.).is_none());
    let b = Rechteck::neu("B", [0., 1.5, 0.], 90., [3., 2.], 0.5);
    let s = Sohle::neu(&a, &b).unwrap();
    // L-Sohle mit vorgegebener linearer Pressung 100 + 2x - 3y
    // in globalen Achsen. Flächenintegrale über die beiden Rechtecke
    // abzüglich des Quadrats [0,1]².
    let n = 1300. + 2. * 15.5 - 3. * 8.5;
    let mx = -(100. * 8.5 - 2. * 0.25 - 3. * (8. / 3. + 18. - 1. / 3.)) + n * s.mitte[1];
    let my = 100. * 15.5 + 2. * (128. / 3. + 2. - 1. / 3.) + 3. * 0.25 - n * s.mitte[0];
    let [min, max] = s.druck(n, mx, my).unwrap();
    assert!((min - 89.).abs() < 1e-9 && (max - 111.).abs() < 1e-9);
}
