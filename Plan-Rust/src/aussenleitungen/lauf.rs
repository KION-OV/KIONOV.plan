//! Aufgelöste Leitungen: Stationen, Höhen am Rohr und Belege. Ein Punkt am
//! Schacht oder am Haus folgt diesem Bauteil bei jeder Auswertung.
use super::*;
use crate::kern::Doc;
use crate::netze::uebergabe::uebergaben;

/// Plätze in [`Stelle::kote`].
pub(crate) const SOHLE: usize = 0;
pub(crate) const ACHSE: usize = 1;
pub(crate) const SCHEITEL: usize = 2;
pub(crate) const UNTEN: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stelle {
    pub ort: Pt,
    /// Länge im Grundriss ab dem ersten Punkt.
    pub station: f64,
    /// Absolute Höhen von Sohle, Achse, Scheitel und Unterkante. Was ohne
    /// Durchmesser nicht folgt, bleibt leer.
    pub kote: [Option<f64>; 4],
    pub hoehe: Option<Beleg>,
    pub lage: Beleg,
    pub an: Option<Anschluss>,
    /// Der Übergabepunkt im Haus fehlt.
    pub lose: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lauf {
    pub id: u32,
    pub stellen: Vec<Stelle>,
    /// Stationen zwischen den Außenwänden. Davor und danach gehört die Leitung
    /// zum Haus.
    pub aussen: [f64; 2],
}

/// Verlässlichkeit eines Werts zwischen zwei Belegen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Guete {
    pub herkunft: Herkunft,
    pub genau: Option<f64>,
}
impl Guete {
    fn aus(b: &Beleg) -> Self {
        Self { herkunft: b.herkunft, genau: b.genauigkeit }
    }
    /// Es zählt der schlechtere Beleg.
    pub fn mit(self, o: Self) -> Self {
        let genau = self.genau.zip(o.genau).map(|(a, b)| a.max(b));
        Self { herkunft: self.herkunft.max(o.herkunft), genau }
    }
}

/// Höhen am Rohr aus einer Angabe.
pub(crate) fn koten(z: f64, bezug: Bezug, aussen: Option<f64>, innen: Option<f64>) -> [Option<f64>; 4] {
    let achse = match bezug {
        Bezug::Achse => Some(z),
        Bezug::Sohle => innen.map(|d| z + d / 2.),
        Bezug::Scheitel => aussen.map(|d| z - d / 2.),
    };
    let ab = |d: Option<f64>, k: f64| achse.zip(d).map(|(a, d)| a + k * d / 2.);
    [
        if bezug == Bezug::Sohle { Some(z) } else { ab(innen, -1.) },
        achse,
        if bezug == Bezug::Scheitel { Some(z) } else { ab(aussen, 1.) },
        ab(aussen, -1.),
    ]
}

/// Kleinster Abstand zweier Strecken im Grundriss.
pub(crate) fn streckenabstand(a: [Pt; 2], b: [Pt; 2]) -> f64 {
    if kreuzung(a, b).is_some() {
        return 0.;
    }
    let punkt = |p: Pt, [a, b]: [Pt; 2]| p.dist(a + (b - a) * fuss(p, [a, b]));
    punkt(a[0], b).min(punkt(a[1], b)).min(punkt(b[0], a)).min(punkt(b[1], a))
}
/// Anteil des nächsten Punkts auf der Strecke, 0 bis 1.
pub(crate) fn fuss(p: Pt, [a, b]: [Pt; 2]) -> f64 {
    let (d, q) = (b - a, p - a);
    let n = d.x * d.x + d.y * d.y;
    if n < 1e-18 { 0. } else { ((q.x * d.x + q.y * d.y) / n).clamp(0., 1.) }
}
/// Schnittpunkt als Anteil auf beiden Strecken. Parallele Strecken haben keinen.
pub(crate) fn kreuzung([a, b]: [Pt; 2], [c, d]: [Pt; 2]) -> Option<[f64; 2]> {
    let (u, v, w) = (b - a, d - c, c - a);
    let n = u.x * v.y - u.y * v.x;
    if n.abs() < 1e-9 * a.dist(b) * c.dist(d) || n == 0. {
        return None;
    }
    let s = (w.x * v.y - w.y * v.x) / n;
    let t = (w.x * u.y - w.y * u.x) / n;
    let r = -1e-9..=1. + 1e-9;
    (r.contains(&s) && r.contains(&t)).then_some([s, t])
}

impl Lauf {
    pub fn laenge(&self) -> f64 {
        self.stellen.last().map_or(0., |s| s.station)
    }
    /// Aufeinanderfolgende Punkte mit Abstand.
    pub fn strecken(&self) -> impl Iterator<Item = [&Stelle; 2]> {
        self.stellen.windows(2).map(|w| [&w[0], &w[1]]).filter(|[a, b]| b.station - a.station > EPS)
    }
    fn strecke(&self, s: f64) -> Option<[&Stelle; 2]> {
        self.strecken().find(|[a, b]| (a.station - EPS..=b.station + EPS).contains(&s))
    }
    fn knoten(&self, s: f64) -> Option<&Stelle> {
        self.stellen.iter().find(|p| (p.station - s).abs() < EPS)
    }
    pub fn ort(&self, s: f64) -> Pt {
        let Some([a, b]) = self.strecke(s) else { return self.stellen[0].ort };
        let t = ((s - a.station) / (b.station - a.station)).clamp(0., 1.);
        a.ort + (b.ort - a.ort) * t
    }
    /// Höhe an einer Station. Zwischen zwei Punkten nur, wenn beide bekannt
    /// sind. Über eine unbekannte Höhe hinweg gibt es keinen Wert.
    pub fn kote(&self, was: usize, s: f64) -> Option<f64> {
        if let Some(p) = self.knoten(s) {
            return p.kote[was];
        }
        let [a, b] = self.strecke(s)?;
        let (za, zb) = (a.kote[was]?, b.kote[was]?);
        Some(za + (zb - za) * (s - a.station) / (b.station - a.station))
    }
    /// Irgendeine Höhe bekannt, auch ohne Durchmesser.
    pub fn hoehe_bekannt(&self, s: f64) -> bool {
        (0..4).any(|k| self.kote(k, s).is_some())
    }
    fn guete(&self, s: f64, von: impl Fn(&Stelle) -> Option<&Beleg>) -> Option<Guete> {
        if let Some(p) = self.knoten(s) {
            return von(p).map(Guete::aus);
        }
        let [a, b] = self.strecke(s)?;
        Some(Guete::aus(von(a)?).mit(Guete::aus(von(b)?)))
    }
    pub fn hoehenguete(&self, s: f64) -> Option<Guete> {
        self.guete(s, |p| p.hoehe.as_ref())
    }
    pub fn lageguete(&self, s: f64) -> Guete {
        self.guete(s, |p| Some(&p.lage)).unwrap_or(Guete { herkunft: Herkunft::Vermutet, genau: None })
    }
    /// Nächste Station zu einem Punkt und der Abstand im Grundriss.
    pub fn naechste(&self, p: Pt) -> (f64, f64) {
        self.strecken()
            .map(|[a, b]| {
                let t = fuss(p, [a.ort, b.ort]);
                (a.station + (b.station - a.station) * t, p.dist(a.ort + (b.ort - a.ort) * t))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap_or((0., f64::MAX))
    }
    /// Teilstrecken zwischen zwei Stationen.
    pub fn abschnitte(&self, [von, bis]: [f64; 2]) -> Vec<[f64; 2]> {
        self.strecken()
            .map(|[a, b]| [a.station.max(von), b.station.min(bis)])
            .filter(|[a, b]| b - a > EPS)
            .collect()
    }
    /// Rohrlänge außerhalb des Hauses. Mit unbekannter Höhe zählt die Länge im
    /// Grundriss, der zweite Wert ist dann falsch.
    pub fn rohrlaenge(&self) -> (f64, bool) {
        let mut ganz = true;
        let summe = self.abschnitte(self.aussen).into_iter().map(|[a, b]| {
            let hoehen = [SOHLE, ACHSE, SCHEITEL].into_iter().find_map(|k| self.neigung(k, a, b));
            ganz &= hoehen.is_some();
            (b - a).hypot(hoehen.unwrap_or(0.) * (b - a))
        });
        let summe = summe.sum();
        (summe, ganz)
    }
    /// Steigung zwischen zwei Stationen derselben Strecke, fallend negativ.
    fn neigung(&self, k: usize, a: f64, b: f64) -> Option<f64> {
        let [p, q] = self.strecke((a + b) * 0.5)?;
        Some((q.kote[k]? - p.kote[k]?) / (q.station - p.station))
    }
}

/// Umriss des untersten Geschosses.
pub(super) fn hausumriss(b: &Book) -> Option<Vec<Pt>> {
    let k = &b.house.as_ref()?.levels.first()?.plate.outline;
    (k.len() > 2).then(|| k.clone())
}

/// Alle Leitungen mit aufgelösten Anschlüssen.
pub(crate) fn laeufe(d: &Doc, b: &Book) -> Vec<Lauf> {
    let e = &b.aussenleitungen;
    let am_haus = |p: &Punkt| matches!(p.an, Some(Anschluss::Haus(_)));
    let haus = if e.leitungen.values().any(|l| l.punkte.iter().any(am_haus)) { uebergaben(d, b) } else { Vec::new() };
    let umriss = hausumriss(b);
    let null = b.site.projektnull();
    e.leitungen
        .iter()
        .map(|(&id, l)| {
            let mut stellen: Vec<Stelle> = Vec::new();
            for p in &l.punkte {
                let mut s = Stelle {
                    ort: p.ort,
                    station: 0.,
                    kote: [None; 4],
                    hoehe: None,
                    lage: p.lage.clone().unwrap_or_else(|| l.lage.clone()),
                    an: p.an.clone(),
                    lose: false,
                };
                let mut hoehe = p.hoehe.clone();
                match &p.an {
                    Some(Anschluss::Schacht(i)) => {
                        if let Some(x) = e.schaechte.get(i) {
                            (s.ort, s.lage) = (x.ort, x.lage.clone());
                        }
                    }
                    Some(Anschluss::Haus(k)) => match haus.iter().find(|u| u.kennung == *k) {
                        Some(u) => {
                            let beleg = Beleg {
                                herkunft: Herkunft::Plan,
                                genauigkeit: None,
                                quelle: Quelle {
                                    titel: "Leitungen im Haus".into(),
                                    stand: "aktueller Planstand".into(),
                                    fundstelle: String::new(),
                                },
                            };
                            (s.ort, s.lage) = (u.ort, beleg.clone());
                            let vom_haus = || u.hoehe.map(|z| Kote { z: z + null, bezug: Bezug::Achse, beleg });
                            hoehe = hoehe.or_else(vom_haus);
                        }
                        None => s.lose = true,
                    },
                    None => {}
                }
                if let Some(h) = hoehe {
                    s.kote = koten(h.z, h.bezug, l.aussen, l.innen);
                    s.hoehe = Some(h.beleg);
                }
                s.station = stellen.last().map_or(0., |v| v.station + v.ort.dist(s.ort));
                stellen.push(s);
            }
            let mut lauf = Lauf { id, aussen: [0., 0.], stellen };
            lauf.aussen[1] = lauf.laenge();
            if let Some(k) = &umriss {
                lauf.am_haus_kuerzen(k);
            }
            lauf
        })
        .collect()
}

impl Lauf {
    /// Stationen, an denen die Leitung einen Umriss schneidet.
    pub fn schnitte(&self, ring: &[Pt]) -> Vec<f64> {
        let mut out = Vec::new();
        for [a, b] in self.strecken() {
            for (i, p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                if let Some([s, _]) = kreuzung([a.ort, b.ort], [*p, q]) {
                    out.push(a.station + (b.station - a.station) * s);
                }
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < EPS);
        out
    }
    /// Beginnt oder endet die Leitung im Haus, zählt sie ab der Außenwand.
    fn am_haus_kuerzen(&mut self, ring: &[Pt]) {
        let drin = |s: Option<&Stelle>| {
            s.is_some_and(|s| matches!(s.an, Some(Anschluss::Haus(_))) && crate::teilgeschoss::innen(ring, s.ort))
        };
        let (vorn, hinten) = (drin(self.stellen.first()), drin(self.stellen.last()));
        let schnitte = self.schnitte(ring);
        if vorn {
            self.aussen[0] = schnitte.first().copied().unwrap_or(self.laenge());
        }
        if hinten {
            self.aussen[1] = schnitte.last().copied().unwrap_or(0.).max(self.aussen[0]);
        }
    }
}
