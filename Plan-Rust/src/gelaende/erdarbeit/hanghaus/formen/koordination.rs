//! LAND-10 · Was die Außenleitungen vom Gelände brauchen: Bestand, Planung,
//! Aushub, Baugruben und Stützmauern. Hier wird nur gelesen.
use super::*;

const GELAENDE_FEHLT: &str = "Zuerst ein Grundstück mit Höhenpunkten übernehmen.";

struct Netz {
    t: Terrain,
    tin: Vec<[usize; 3]>,
}
impl Netz {
    fn neu(t: Terrain) -> R<Self> {
        let tin = t.triangulate()?;
        Ok(Self { t, tin })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grubenlage {
    pub name: String,
    pub phase: u8,
    pub sohle: f64,
    /// Kontur der Sohle.
    pub ring: Vec<Pt>,
    /// Senkrechte Kanten mit Verbau. Eine Einbindetiefe kennt das Modell nicht.
    pub verbau: Vec<[Pt; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mauerlage {
    pub a: Pt,
    pub b: Pt,
    pub breite: f64,
    pub hoehe: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Oberflaeche {
    Bestand,
    Planung,
}

/// Station und Höhe, je Zug ohne Lücke.
pub(crate) type Zuege = Vec<Vec<[f64; 2]>>;

pub(crate) struct Koordination {
    bestand: Netz,
    /// Nur bei einer eigenen Planung, sonst gilt der Bestand.
    planung: Option<Netz>,
    pub gruben: Vec<Grubenlage>,
    pub mauern: Vec<Mauerlage>,
    /// Unterseiten des ausgehobenen gewachsenen Bodens.
    aushub: Vec<[V; 3]>,
}

fn flaeche([a, b, c]: [V; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}
/// Höhe der Dreiecksebene an einer Stelle.
fn ebene([a, b, c]: [V; 3], p: Pt) -> f64 {
    let q = v(p, 0.);
    (flaeche([q, b, c]) * a[2] + flaeche([a, q, c]) * b[2] + flaeche([a, b, q]) * c[2]) / flaeche([a, b, c])
}
/// Anteil der Strecke über dem Dreieck im Grundriss, Anfang und Ende 0 bis 1.
fn anteil(d: [V; 3], a: Pt, b: Pt) -> Option<[f64; 2]> {
    let sinn = flaeche(d).signum();
    let (mut lo, mut hi) = (0_f64, 1_f64);
    for i in 0..3 {
        let (p, q) = (d[i], d[(i + 1) % 3]);
        let lang = (q[0] - p[0]).hypot(q[1] - p[1]);
        let innen = |r: Pt| {
            let t = sinn * flaeche([p, q, v(r, 0.)]) / lang;
            if t.abs() < 1e-9 { 0. } else { t }
        };
        let (s, t) = (innen(a), innen(b));
        if s <= 0. && t <= 0. && (s < 0. || t < 0.) {
            return None;
        }
        if s * t < 0. {
            let u = s / (s - t);
            if s < 0. {
                lo = lo.max(u);
            } else {
                hi = hi.min(u);
            }
        }
    }
    (hi - lo > 1e-9).then_some([lo, hi])
}

impl Koordination {
    fn neu(site: &Site) -> R<Self> {
        let bestand = Netz::neu(site.land.clone().ok_or(GELAENDE_FEHLT)?)?;
        let planung = match site.work.as_ref().map(|w| &w.design) {
            None => None,
            Some(Target::Plane(g)) => Some(Netz::neu(g.surface(&bestand.t)?)?),
            Some(Target::Points(t)) => Some(Netz::neu(t.clone())?),
        };
        let forms = site.forms();
        let end = planung.as_ref().unwrap_or(&bestand);
        let schnitt = grube::group(&forms.pit, &end.t, &end.tin, site.datum)?;
        let mut aushub: Vec<[V; 3]> = Vec::new();
        for s in schnitt.iter().flat_map(|c| &c.steps) {
            for (a, b) in &s.pieces {
                let summe = |d: &[V; 3]| d.iter().map(|p| p[2]).sum::<f64>();
                aushub.push(if summe(a) < summe(b) { *a } else { *b });
            }
        }
        aushub.retain(|d| flaeche(*d).abs() > 1e-9);
        let mut gruben = Vec::new();
        for (i, p) in forms.pit.iter().enumerate() {
            let ring = p.ring();
            let n = ring.len();
            let name = p.bau.as_ref().map(|b| b.name.trim().to_owned()).filter(|t| !t.is_empty());
            gruben.push(Grubenlage {
                name: format!("Baugrube {}", name.unwrap_or_else(|| (i + 1).to_string())),
                phase: p.phase,
                sohle: p.floor(site.datum),
                verbau: (0..n)
                    .filter(|&k| p.senkrecht(k) == Some(baugrube::Art::Verbau))
                    .map(|k| [ring[k], ring[(k + 1) % n]])
                    .collect(),
                ring,
            });
        }
        let mauern = forms.wall.iter().map(|w| Mauerlage { a: w.a, b: w.b, breite: w.width, hoehe: w.height }).collect();
        Ok(Self { bestand, planung, gruben, mauern, aushub })
    }

    fn netz(&self, o: Oberflaeche) -> &Netz {
        match o {
            Oberflaeche::Bestand => &self.bestand,
            Oberflaeche::Planung => self.planung.as_ref().unwrap_or(&self.bestand),
        }
    }
    pub(crate) fn hoehe(&self, o: Oberflaeche, p: Pt) -> Option<f64> {
        let n = self.netz(o);
        n.t.height(&n.tin, p)
    }
    /// Gelände über einer Strecke. Außerhalb der Aufnahme gibt es keine Höhe.
    pub(crate) fn profil(&self, o: Oberflaeche, a: Pt, b: Pt) -> Zuege {
        let n = self.netz(o);
        abfrage::profil(&n.t, &n.tin, &[a, b]).map(|p| p.zuege).unwrap_or_default()
    }

    /// Dreiecke des Aushubs, deren Umriss höchstens `rand` neben dem Rechteck
    /// der Strecke liegt.
    fn nahe(&self, a: Pt, b: Pt, rand: f64) -> impl Iterator<Item = &[V; 3]> {
        let lo = [a.x.min(b.x) - rand, a.y.min(b.y) - rand];
        let hi = [a.x.max(b.x) + rand, a.y.max(b.y) + rand];
        self.aushub
            .iter()
            .filter(move |d| (0..2).all(|i| d.iter().any(|p| p[i] >= lo[i]) && d.iter().any(|p| p[i] <= hi[i])))
    }
    /// Tiefste Aushubfläche aller Bauphasen über einer Strecke.
    pub(crate) fn aushub(&self, a: Pt, b: Pt) -> Zuege {
        type Teil = ([f64; 2], [f64; 2]);
        let lang = a.dist(b);
        let teile: Vec<Teil> = self
            .nahe(a, b, 0.)
            .filter_map(|d| {
                let u = anteil(*d, a, b)?;
                Some((u, u.map(|t| ebene(*d, a + (b - a) * t))))
            })
            .collect();
        let an = |(u, z): &Teil, t: f64| z[0] + (z[1] - z[0]) * (t - u[0]) / (u[1] - u[0]);
        let mut marken: Vec<f64> = teile.iter().flat_map(|t| t.0).collect();
        // Wo sich zwei Phasen kreuzen, wechselt die tiefere Fläche.
        for (i, p) in teile.iter().enumerate() {
            for q in &teile[i + 1..] {
                let (lo, hi) = (p.0[0].max(q.0[0]), p.0[1].min(q.0[1]));
                if hi - lo > 1e-9 {
                    let (s, t) = (an(p, lo) - an(q, lo), an(p, hi) - an(q, hi));
                    if s * t < 0. {
                        marken.push(lo + (hi - lo) * s / (s - t));
                    }
                }
            }
        }
        marken.sort_by(f64::total_cmp);
        marken.dedup_by(|x, y| (*x - *y).abs() * lang < 1e-6);
        let mut out: Zuege = Vec::new();
        for w in marken.windows(2) {
            let mitte = (w[0] + w[1]) * 0.5;
            let tiefste = teile
                .iter()
                .filter(|t| t.0[0] <= mitte && mitte <= t.0[1])
                .min_by(|p, q| an(p, mitte).total_cmp(&an(q, mitte)));
            let Some(t) = tiefste else { continue };
            let [von, bis] = [w[0], w[1]].map(|u| [u * lang, an(t, u)]);
            match out.last_mut().filter(|z| z.last().is_some_and(|p| (p[0] - von[0]).abs() < 1e-6)) {
                Some(z) => {
                    // Am Verbau springt die Fläche an derselben Station.
                    if z.last().is_some_and(|p| (p[1] - von[1]).abs() > 1e-6) {
                        z.push(von);
                    }
                    z.push(bis);
                }
                None => out.push(vec![von, bis]),
            }
        }
        out
    }
    /// Kleinster Abstand einer Strecke zum Aushub im Grundriss, wenn er
    /// höchstens `bis` beträgt.
    pub(crate) fn aushub_abstand(&self, a: Pt, b: Pt, bis: f64) -> Option<f64> {
        let abstand = |d: &[V; 3]| {
            if anteil(*d, a, b).is_some() {
                return 0.;
            }
            let p = d.map(|q| Pt::new(q[0], q[1]));
            let kante = |i: usize| crate::aussenleitungen::streckenabstand([a, b], [p[i], p[(i + 1) % 3]]);
            kante(0).min(kante(1)).min(kante(2))
        };
        self.nahe(a, b, bis).map(abstand).min_by(f64::total_cmp).filter(|d| *d <= bis)
    }
    /// Grenze der Geländeaufnahme.
    pub(crate) fn grenze(&self) -> Vec<Pt> {
        self.bestand.t.plot()
    }
}

type Stand = R<std::rc::Rc<Koordination>>;
thread_local! {
    /// Netze und Aushub gelten, bis sich das Gelände ändert. Fenster, Mengen
    /// und Ausgabe fragen dadurch ohne neue Rechnung.
    static LETZTE: std::cell::RefCell<Option<(Site, Stand)>> = const { std::cell::RefCell::new(None) };
}

impl Site {
    /// Gelände, Baugruben und Mauern für die Koordination der Leitungen.
    pub(crate) fn koordination(&self) -> Stand {
        LETZTE.with(|l| {
            let mut l = l.borrow_mut();
            if let Some((_, k)) = l.as_ref().filter(|(s, _)| s == self) {
                return k.clone();
            }
            let k = Koordination::neu(self).map(std::rc::Rc::new);
            *l = Some((self.clone(), k.clone()));
            k
        })
    }
    /// Synthetisches Prüfgrundstück mit Keller und Stützmauer. `sohle` ist die
    /// Aushubsohle in absoluter Höhe.
    pub(crate) fn leitungsbeispiel(sohle: f64) -> R<Self> {
        const CSV: &str = include_str!("../../../../../Test/LAND-10/Grundstueck.csv");
        let base = Self {
            land: Some(Terrain::parse(CSV, "Synthetisches Prüfgrundstück".into())?),
            datum: 102.,
            show_land: true,
            ..Default::default()
        };
        let forms = Forms {
            wall: vec![Wall { a: Pt::new(16., 22.), b: Pt::new(26., 22.), height: 1.2, width: 0.3, bauphase: None }],
            ..Default::default()
        };
        let studie = Study::prepare(&base, &forms)?;
        let keller = baugrube::Vorgang::Baugrube(baugrube::Bauschritt::GrubeAnlegen {
            name: "Keller".into(),
            bauwerk: vec![[14., 8.], [24., 8.], [24., 16.], [14., 16.]],
            arbeitsraum: 0.6,
            sohle,
            ausladung: 0.5,
            phase: 1,
            seiten: vec![],
        });
        let (_, studie, _) = studie.eintragen(&base, &forms, &keller)?;
        Ok(studie.site)
    }
}
