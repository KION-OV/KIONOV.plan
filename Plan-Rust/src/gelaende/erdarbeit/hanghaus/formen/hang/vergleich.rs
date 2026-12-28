//! LAND-05 · Zwei Höhenvarianten nebeneinander: Mengen, Anschlüsse,
//! Übergänge und die Flächen, in denen sie voneinander abweichen.
use super::*;
use std::collections::HashMap;

/// Ergebnis einer Variante.
#[derive(Clone, Debug)]
pub(in super::super) struct Stand {
    pub name: String,
    pub eg: f64,
    /// Gegen die Bestandsmessung.
    pub mengen: Totals,
    pub befunde: Vec<Befund>,
    pub neigungen: Vec<Neigung>,
}
/// Zusammenhängende Fläche, in der die zweite Variante höher oder tiefer liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Flaeche {
    pub m2: f64,
    pub m3: f64,
    /// Größter Unterschied mit Vorzeichen, zweite minus erste Variante.
    pub groesste: f64,
    pub mitte: Pt,
}
#[derive(Clone, Debug)]
pub(in super::super) struct Vergleich {
    pub staende: [Stand; 2],
    pub flaechen: Vec<Flaeche>,
    /// Teilflächen für das Bild, mit der Höhe der zweiten Variante.
    pub teile: Vec<(Vec<V>, f64)>,
    pub gleich_m2: f64,
}
/// Höhen vor und nach dem Wechsel. `None`, wenn es den Eintrag nur einmal gibt.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Zeile {
    pub name: String,
    pub werte: [String; 2],
    pub geaendert: bool,
}

/// Forms mit einer anderen gewählten Variante.
pub(in super::super) fn mit_variante(forms: &Forms, i: usize) -> R<Forms> {
    let mut f = forms.clone();
    let h = f.hang.as_mut().ok_or("Es gibt noch keine Varianten.")?;
    if i >= h.varianten.len() {
        return Err("Diese Variante gibt es nicht.".into());
    }
    h.aktiv = i;
    Ok(f)
}
impl Stand {
    fn neu(s: &Study) -> R<Self> {
        let v = s.hang().ok_or("Es gibt noch keine Varianten.")?.variante();
        Ok(Self {
            name: v.name.clone(),
            eg: v.eg,
            mengen: s.site.masses()?,
            befunde: s.befunde()?,
            neigungen: s.neigungen()?,
        })
    }
}
fn wurzel(v: &mut [usize], mut i: usize) -> usize {
    while v[i] != i {
        v[i] = v[v[i]];
        i = v[i];
    }
    i
}
impl Vergleich {
    pub fn neu(base: &Site, forms: &Forms, [a, b]: [usize; 2]) -> R<Self> {
        if a == b {
            return Err("Zwei verschiedene Varianten wählen.".into());
        }
        let studie = |i: usize| Study::prepare(base, &mit_variante(forms, i)?);
        let (a, b) = (studie(a)?, studie(b)?);
        let q =
            Earthwork::compare(&surface(&a.surface)?, &surface(&b.surface)?).map_err(fault)?;
        let mut teile = vec![];
        let mut gleich_m2 = 0.;
        for p in q.pieces {
            let groesste = p
                .rim
                .iter()
                .map(|r| r.rise())
                .max_by(|x, y| x.abs().total_cmp(&y.abs()))
                .unwrap_or(0.);
            if groesste.abs() <= GLEICH {
                gleich_m2 += p.area;
            } else {
                teile.push((p, groesste));
            }
        }
        // Teilflächen mit gemeinsamer Ecke und gleicher Richtung verbinden.
        let mut wurzeln = (0..teile.len()).collect::<Vec<_>>();
        let mut orte = HashMap::<(i64, i64, bool), usize>::new();
        for (i, (p, hoch)) in teile.iter().enumerate() {
            for r in &p.rim {
                let auf = |x: f64| (x * 1e5).round() as i64;
                let j = *orte
                    .entry((auf(r.at.x), auf(r.at.y), *hoch > 0.))
                    .or_insert(i);
                let (x, y) = (wurzel(&mut wurzeln, i), wurzel(&mut wurzeln, j));
                wurzeln[x] = y;
            }
        }
        let mut gruppen = BTreeMap::<usize, Flaeche>::new();
        for (i, (p, hoch)) in teile.iter().enumerate() {
            let mitte = p
                .rim
                .iter()
                .fold(Pt::default(), |m, r| m + Pt::new(r.at.x, r.at.y))
                * (1. / p.rim.len() as f64);
            let g = gruppen
                .entry(wurzel(&mut wurzeln, i))
                .or_insert(Flaeche {
                    m2: 0.,
                    m3: 0.,
                    groesste: 0.,
                    mitte: Pt::default(),
                });
            g.mitte = g.mitte + mitte * p.area;
            g.m2 += p.area;
            g.m3 += p.volume;
            if hoch.abs() > g.groesste.abs() {
                g.groesste = *hoch;
            }
        }
        let mut flaechen = gruppen
            .into_values()
            .map(|g| Flaeche {
                mitte: g.mitte * (1. / g.m2),
                ..g
            })
            .collect::<Vec<_>>();
        flaechen.sort_by(|x, y| y.m3.total_cmp(&x.m3));
        Ok(Self {
            staende: [Stand::neu(&a)?, Stand::neu(&b)?],
            flaechen,
            teile: teile
                .into_iter()
                .map(|(p, h)| {
                    let ring = p.rim.iter().map(|r| [r.at.x, r.at.y, r.after]).collect();
                    (ring, h)
                })
                .collect(),
            gleich_m2,
        })
    }
    pub fn anschluesse(&self) -> Vec<Zeile> {
        let [a, b] = &self.staende;
        a.befunde
            .iter()
            .zip(&b.befunde)
            .map(|(x, y)| {
                let text = |q: &Befund| match q.urteil() {
                    Some((t, _)) => format!("{} m · {t}", netz::meter(q.hoehe)),
                    None => format!("{} m", netz::meter(q.hoehe)),
                };
                let absatz = |q: &Befund| q.absatz().unwrap_or(0.);
                Zeile {
                    name: x.name.clone(),
                    werte: [text(x), text(y)],
                    geaendert: (x.hoehe - y.hoehe).abs() > GLEICH
                        || (absatz(x) - absatz(y)).abs() > GLEICH,
                }
            })
            .collect()
    }
    pub fn uebergaenge(&self) -> Vec<Zeile> {
        let [a, b] = &self.staende;
        a.neigungen
            .iter()
            .zip(&b.neigungen)
            .map(|(x, y)| Zeile {
                name: x.name.clone(),
                werte: [x.text(), y.text()],
                geaendert: (x.prozent() - y.prozent()).abs() > 0.005
                    || (x.steilste - y.steilste).abs() > 0.005,
            })
            .collect()
    }
}
impl Neigung {
    pub(in super::super) fn text(&self) -> String {
        let mittel = self.prozent();
        let mut t = if mittel.abs() < 0.005 {
            "eben".to_owned()
        } else {
            format!(
                "{} % {}",
                netz::meter(mittel.abs()),
                if mittel < 0. { "bergab" } else { "bergauf" }
            )
        };
        if self.steilste - mittel.abs() > 0.05 {
            t.push_str(&format!(", steilste Stelle {} %", netz::meter(self.steilste)));
        }
        t
    }
}
impl Flaeche {
    pub(in super::super) fn text(&self) -> String {
        format!(
            "{} · {} m² · {} m³ · bis {} m",
            if self.groesste > 0. {
                "höher"
            } else {
                "tiefer"
            },
            netz::meter(self.m2),
            netz::meter(self.m3),
            netz::meter(self.groesste.abs())
        )
    }
}
