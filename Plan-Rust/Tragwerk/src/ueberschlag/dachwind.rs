//! LIVE-06 · Wind auf die Sparren eines einfachen Sattel- oder Pultdachs.
//!
//! Aus der Sparrenlage entsteht ein rechteckiges Dach. Bereiche und Beiwerte
//! kommen aus der Gebäudehülle, siehe [`Dachwind`]. Der Wind wirkt senkrecht
//! auf die Dachfläche. Das Gelände gilt auf Höhe von Projekt-Null.
use super::{
    holzlage::{laenge, Dachlage, Sparrenart},
    standort::Windansatz,
    P2,
};
use crate::gebaeudelasten::Dachwind;

/// Innendruck, der bei Sog hebt und bei Druck zusätzlich drückt. Ungünstigere
/// der beiden Werte nach DIN EN 1991-1-4 7.2.9 (6), Anmerkung 2.
const INNEN: [f64; 2] = [0.2, -0.3];
/// Beiwerte beim Abheben: entlastendes Gewicht nach DIN EN 1990/NA Tab.
/// NA.A.1.2 (A) und NTC 2018 Tab. 2.6.I, Wind als veränderliche Last.
const ABHEBEN: P2 = [0.9, 1.5];
/// So weit in m dürfen Traufen und Firste beider Dachseiten voneinander
/// abweichen.
const GLEICH: f64 = 0.3;

/// Abheben der Sparren von ihren Auflagern.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Windwert {
    /// Böenstaudruck in kN/m².
    pub druck: f64,
    /// Höhe des Dachs über Projekt-Null in m.
    pub hoehe: f64,
    /// Größte Kraft in kN, die einen Sparren vom Auflager hebt, mit
    /// Sicherheiten. Null, wenn das Gewicht des Dachs immer reicht.
    pub abheben: f64,
    /// Dieselbe Kraft ohne die Randsparren am Giebel.
    pub regel: f64,
    /// Kennung der Wand oder Pfette unter dem maßgebenden Auflager.
    pub lager: Option<String>,
}
impl Windwert {
    /// Nimmt eine Auflagerkraft aus G und Q quer zum Sparren auf.
    pub(super) fn auflager(&mut self, [g, q]: P2, am_giebel: bool, lager: Option<String>) {
        let zug = -(ABHEBEN[0] * g + ABHEBEN[1] * q);
        if !am_giebel {
            self.regel = self.regel.max(zug);
        }
        if zug > self.abheben {
            self.abheben = zug;
            self.lager = lager;
        }
    }
}

/// Dach mit eigenen Achsen: X von der Traufe zum First, Y längs der Traufe.
pub(super) struct Huelle {
    wind: Dachwind,
    qp: f64,
    achse: P2,
    null: P2,
    breite: f64,
    /// Breite des Randstreifens am Giebel in m.
    rand: f64,
    pult: bool,
}

fn skalar(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

impl Huelle {
    pub fn neu(d: &Dachlage, ffb: f64, ansatz: &Windansatz) -> Result<Self, String> {
        let nur = || "Der Wind ist nur für einfache Sattel- und Pultdächer mit gleich geneigten Seiten gerechnet.".to_owned();
        if d.sparren.iter().any(|s| s.art == Sparrenart::Schraeg) {
            return Err(nur());
        }
        let staebe: Vec<_> = d
            .sparren
            .iter()
            .filter(|s| s.art == Sparrenart::Sparren)
            .map(|s| (s, [[s.von[0], s.von[1]], [s.bis[0], s.bis[1]]]))
            .filter(|(_, a)| laenge(a) >= 0.5)
            .collect();
        let laengster = staebe.iter().max_by(|a, b| laenge(&a.1).total_cmp(&laenge(&b.1)));
        let (s0, a0) = laengster.ok_or_else(nur)?;
        let l0 = laenge(a0);
        let u = [(a0[1][0] - a0[0][0]) / l0, (a0[1][1] - a0[0][1]) / l0];
        let v = [-u[1], u[0]];
        let neigung = |s: &super::Sparren, l: f64| ((s.bis[2] - s.von[2]) / l).atan().to_degrees();
        // Ein Dach mit genau 45° darf nicht durch Rundung aus der Tabelle fallen.
        let alpha = (neigung(s0, l0) * 1e6).round() / 1e6;
        // Je Seite: Traufe und First in X, Traufhöhe.
        let mut seiten: [Option<[f64; 3]>; 2] = [None, None];
        let mut quer = [f64::INFINITY, f64::NEG_INFINITY];
        for (s, a) in &staebe {
            let l = laenge(a);
            let mit = skalar([(a[1][0] - a[0][0]) / l, (a[1][1] - a[0][1]) / l], u);
            if mit.abs() < 0.999 || (neigung(s, l) - alpha).abs() > 1. {
                return Err(nur());
            }
            let nr = usize::from(mit < 0.);
            let (von, bis) = (mit.signum() * skalar(a[0], u), mit.signum() * skalar(a[1], u));
            let t = seiten[nr].get_or_insert([von, bis, s.von[2]]);
            *t = [t[0].min(von), t[1].max(bis), t[2].min(s.von[2])];
            let y = skalar(a[0], v);
            quer = [quer[0].min(y), quer[1].max(y)];
        }
        let [Some([traufe, first, z]), andere] = seiten else {
            return Err(nur());
        };
        let mut tiefe = first - traufe;
        if let Some([t2, f2, z2]) = andere {
            // Die Gegenseite zählt entlang −X.
            let weit = |a: f64, b: f64| (a - b).abs() > GLEICH;
            if weit(first, -f2) || weit(tiefe, f2 - t2) || weit(z, z2) {
                return Err(nur());
            }
            tiefe = -t2 - traufe;
        }
        let breite = quer[1] - quer[0] + d.breite;
        let wind = Dachwind::neu(andere.is_some(), [tiefe, breite], ffb + z, alpha)?;
        let null = [0, 1].map(|i| traufe * u[i] + (quer[0] - d.breite / 2.) * v[i]);
        Ok(Self {
            qp: ansatz.druck(wind.hoehe())?,
            rand: tiefe.min(2. * wind.hoehe()) / 10.,
            wind,
            achse: u,
            null,
            breite,
            pult: andere.is_none(),
        })
    }
    pub fn wert(&self) -> Windwert {
        Windwert {
            druck: self.qp,
            hoehe: self.wind.hoehe(),
            ..Default::default()
        }
    }
    pub fn soglagen(&self) -> Vec<usize> {
        self.wind.lagen(true)
    }
    fn ort(&self, p: P2) -> P2 {
        let r = [p[0] - self.null[0], p[1] - self.null[1]];
        [skalar(r, self.achse), skalar(r, [-self.achse[1], self.achse[0]])]
    }
    /// Liegt der Sparren im Randstreifen am Giebel?
    pub fn am_giebel(&self, achse: &[P2; 2]) -> bool {
        let y = self.ort(achse[0])[1];
        y.min(self.breite - y) < self.rand
    }
    /// Größte drückende Windlast je m Grundriss in kN/m. `ende` nennt das
    /// erste und das letzte Auflager.
    pub fn druck(&self, achse: &[P2; 2], cos: f64, einzug: f64, ende: P2) -> Vec<(P2, f64)> {
        let summe = |t: &Vec<(P2, f64)>| t.iter().map(|([a, b], w)| (b - a) * w).sum::<f64>();
        let lagen = self.wind.lagen(false).into_iter();
        lagen
            .map(|i| self.last(i, achse, [cos, einzug], ende, 10., &|_| 0., INNEN[1]))
            .max_by(|a, b| summe(a).total_cmp(&summe(b)))
            .unwrap_or_default()
    }
    /// Hebende Windlast einer Lage je m Grundriss in kN/m, mit Minuszeichen.
    pub fn sog(&self, lage: usize, achse: &[P2; 2], mass: P2, ende: P2, flaeche: f64) -> Vec<(P2, f64)> {
        let hinauf = (self.ort(achse[1])[0] - self.ort(achse[0])[0]).signum();
        let unten = |oben: bool| {
            // Am First eines Satteldachs gibt es keinen Überstand.
            if oben && !self.pult {
                INNEN[0]
            } else {
                let aussen = if oben { hinauf } else { -hinauf };
                self.wind.unter_ueberstand(lage, aussen, flaeche)
            }
        };
        self.last(lage, achse, mass, ende, flaeche, &unten, INNEN[0])
    }
    #[allow(clippy::too_many_arguments)]
    fn last(
        &self,
        lage: usize,
        achse: &[P2; 2],
        [cos, einzug]: P2,
        [a, b]: P2,
        flaeche: f64,
        ueberstand: &dyn Fn(bool) -> f64,
        innen: f64,
    ) -> Vec<(P2, f64)> {
        let (p, q) = (self.ort(achse[0]), self.ort(achse[1]));
        let teile = self.wind.entlang(lage, (p[1] + q[1]) / 2., [p[0], q[0]], &[a, b], flaeche);
        teile
            .into_iter()
            .map(|(x, aussen)| {
                let mitte = (x[0] + x[1]) / 2.;
                let unten = if mitte < a {
                    ueberstand(false)
                } else if mitte > b {
                    ueberstand(true)
                } else {
                    innen
                };
                // Senkrecht zum Dach je m Schräge, umgerechnet auf den Grundriss.
                // `Stab::geneigt` macht daraus wieder die Last quer zum Sparren.
                (x, self.qp * (aussen - unten) * einzug / (cos * cos))
            })
            .collect()
    }
}
