//! LAND-12 · Was Lageplan und Absteckung vom Gelände brauchen: die Netze von
//! Bestand und Planung, die Achsen der Wege und die Mengen der Freianlagen.
//! Hier wird nur gelesen.
use super::verkehr::achse::Zugteil;
use super::*;
use crate::detail::Book;

/// Dreiecksnetz in lokalen Metern, X nach rechts, Y nach unten, Z absolut.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Netz {
    pub punkte: Vec<[f64; 3]>,
    pub dreiecke: Vec<[usize; 3]>,
}
/// Volumen zwischen zwei Netzen in m³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Unterschied {
    pub abtrag: f64,
    pub auftrag: f64,
    /// Die Netze decken nicht dieselbe Fläche ab.
    pub teilweise: bool,
}
impl Netz {
    fn aus(t: &Terrain) -> R<Self> {
        Ok(Self {
            punkte: t.points.iter().map(|n| [n.p.x, n.p.y, n.z]).collect(),
            dreiecke: t.triangulate()?,
        })
    }
    pub(crate) fn validate(&self) -> R<()> {
        let n = self.punkte.len();
        let gut = n <= 2 * terrain::PUNKTE
            && self.dreiecke.len() <= 4 * terrain::PUNKTE
            && self.punkte.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e5)
            && self.dreiecke.iter().flatten().all(|&i| i < n);
        gut.then_some(()).ok_or_else(|| "Das festgehaltene Gelände ist beschädigt.".into())
    }
    pub(crate) fn ecken(&self) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
        self.dreiecke.iter().map(|d| d.map(|i| self.punkte[i]))
    }
    /// Höhe an einem Ort, außerhalb des Netzes keine.
    pub(crate) fn hoehe(&self, p: Pt) -> Option<f64> {
        self.ecken().find_map(|[a, b, c]| {
            let f = |p: [f64; 2], q: [f64; 3], r: [f64; 3]| (q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1]);
            let q = [p.x, p.y];
            let ganz = f([a[0], a[1]], b, c);
            let g = [f(q, b, c) / ganz, f(q, c, a) / ganz, f(q, a, b) / ganz];
            g.iter().all(|g| *g >= -1e-9).then(|| g[0] * a[2] + g[1] * b[2] + g[2] * c[2])
        })
    }
    /// Fläche im Grundriss in m².
    pub(crate) fn grundflaeche(&self) -> f64 {
        self.ecken()
            .map(|[a, b, c]| ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.)
            .sum()
    }
    fn oberflaeche(&self) -> R<Surface> {
        Surface::from_triangles(&self.ecken().collect::<Vec<_>>()).map_err(fault)
    }
    /// Abtrag und Auftrag vom alten zum neuen Netz.
    pub(crate) fn unterschied(&self, neu: &Self) -> R<Unterschied> {
        let t = Earthwork::compare(&self.oberflaeche()?, &neu.oberflaeche()?).map_err(fault)?.totals;
        let rest = t.outside_before.max(t.outside_after);
        Ok(Unterschied { abtrag: t.cut, auftrag: t.fill, teilweise: rest > 1e-8 * t.common.max(1.) })
    }
    /// Höhenlinien als einzelne Strecken mit ihrer Höhe.
    pub(crate) fn hoehenlinien(&self, abstand: f64) -> R<Vec<(f64, [Pt; 2])>> {
        let v = self.oberflaeche()?.contours(abstand, 0.).map_err(fault)?;
        Ok(v.into_iter().map(|l| (l.height, [Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)])).collect())
    }
}

/// Stück einer Achse im Grundriss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Element {
    Gerade { a: Pt, b: Pt },
    /// `rechts` gilt in Laufrichtung.
    Bogen { a: Pt, m: Pt, b: Pt, rechts: bool },
}
/// Querschnitt an einer Station mit absoluten Höhen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Querschnitt {
    pub station: f64,
    pub achse: [f64; 3],
    pub links: [f64; 3],
    pub rechts: [f64; 3],
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Weg {
    pub name: String,
    pub art: &'static str,
    pub laenge: f64,
    pub elemente: Vec<Element>,
    /// Station und Höhe der Achse. An einer Stufe steht eine Station zweimal.
    pub gradiente: Vec<[f64; 2]>,
    pub querschnitte: Vec<Querschnitt>,
    pub ring: Vec<Pt>,
}
/// Ecken eines Stellplatzes mit absoluten Höhen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stellflaeche {
    pub name: String,
    pub ecken: [[f64; 3]; 4],
}
/// Menge der Freianlagen mit dauerhafter Kennung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gartenmenge {
    pub schluessel: String,
    pub name: String,
    pub einheit: &'static str,
    pub menge: Option<f64>,
}

impl Site {
    /// Bestand und, wenn vorhanden, Planung.
    pub(crate) fn lagenetze(&self) -> R<Option<(Netz, Option<Netz>)>> {
        let Some(land) = &self.land else { return Ok(None) };
        let planung = match self.work.as_ref().map(|w| &w.design) {
            None => None,
            Some(Target::Plane(g)) => Some(Netz::aus(&g.surface(land)?)?),
            Some(Target::Points(t)) => Some(Netz::aus(t)?),
        };
        Ok(Some((Netz::aus(land)?, planung)))
    }
    /// Nur der Bestand bleibt, für Fälle ohne Planung.
    #[cfg(test)]
    pub(crate) fn planung_entfernen(&mut self) {
        self.work = None;
    }
    /// Gibt es überhaupt aufgenommenes Gelände?
    pub(crate) fn hat_gelaende(&self) -> bool {
        self.land.is_some()
    }
    /// Grenze der Geländeaufnahme in lokalen Metern.
    pub(crate) fn gelaendegrenze(&self) -> Vec<Pt> {
        self.land.as_ref().map(|t| t.plot()).unwrap_or_default()
    }
    /// Namen der Wege in ihrer Reihenfolge.
    pub(crate) fn wegnamen(&self) -> Vec<String> {
        let f = self.work.as_ref().and_then(|w| w.forms.as_deref());
        let v = f.and_then(|f| f.verkehr.as_deref());
        v.map(|v| v.strecken.iter().map(|s| s.name.clone()).collect()).unwrap_or_default()
    }
    /// Achsen, Ränder und Stellplätze auf dem geplanten Gelände.
    pub(crate) fn wege(&self) -> R<(Vec<Weg>, Vec<Stellflaeche>)> {
        let forms = self.forms();
        let (Some(land), Some(v)) = (&self.land, forms.verkehr.as_deref()) else {
            return Ok((vec![], vec![]));
        };
        let t = match self.work.as_ref().map(|w| &w.design) {
            None => land.clone(),
            Some(Target::Plane(g)) => g.surface(land)?,
            Some(Target::Points(t)) => t.clone(),
        };
        let stand = verkehr::Stand::neu(&forms, &t, &t.triangulate()?)?;
        let mut out = vec![];
        for (s, a) in v.strecken.iter().zip(&stand.achsen) {
            let elemente = a
                .zugteile()
                .into_iter()
                .map(|z| match z {
                    Zugteil::Gerade { a, b } => Element::Gerade { a, b },
                    Zugteil::Bogen { a, m, b, rechts } => Element::Bogen { a, m, b, rechts },
                })
                .collect();
            let mut gradiente: Vec<[f64; 2]> = vec![];
            for q in &a.abschnitte {
                for p in [[q.von, q.z[0]], [q.bis, q.z[1]]] {
                    let gleich = |l: &[f64; 2]| (l[0] - p[0]).abs() < 1e-6 && (l[1] - p[1]).abs() < 1e-6;
                    if !gradiente.last().is_some_and(gleich) {
                        gradiente.push(p);
                    }
                }
            }
            let schnitt = |q: &verkehr::achse::Station| Querschnitt {
                station: q.s,
                achse: [q.p.x, q.p.y, q.z],
                links: q.links,
                rechts: q.rechts,
            };
            out.push(Weg {
                name: s.name.clone(),
                art: s.nutzung.titel(),
                laenge: a.laenge,
                elemente,
                gradiente,
                querschnitte: a.stationen.iter().map(schnitt).collect(),
                ring: a.ring(),
            });
        }
        let plaetze = v.stellplaetze.iter().zip(&stand.stellplaetze);
        Ok((out, plaetze.map(|(s, e)| Stellflaeche { name: s.name.clone(), ecken: *e }).collect()))
    }
}

/// Mengen aus LAND-09, je Bauteil oder Schicht eine Zeile.
pub(crate) fn gartenmengen(book: &Book) -> Vec<Gartenmenge> {
    let Some((g, b)) = garten::bilanz::gespeichert(book) else { return vec![] };
    b.mengen(&g)
        .into_iter()
        .map(|q| Gartenmenge {
            menge: match q.einheit {
                "m²" => q.flaeche,
                "m³" => q.volumen,
                "m" => q.laenge,
                _ => q.stueck.map(f64::from),
            },
            name: format!("{} · {}", q.name, q.stoff),
            schluessel: q.kennung,
            einheit: q.einheit,
        })
        .collect()
}

/// Hanghaus H1 mit Zufahrt und Zugang aus LAND-08. `cm` hebt das EG an.
pub(crate) fn hanghaus(cm: i16) -> R<(Doc, Book)> {
    let (d, mut b) = super::super::project()?;
    b.site = b.site.hill_variant(cm)?;
    let forms = Forms::default();
    let studie = Study::prepare(&b.site, &forms)?;
    let wege = verkehr::beispiel::vorgaenge(false);
    let (_, studie, _) = studie.wege_aendern(&b.site, &forms, &wege)?;
    b.site = studie.site;
    b.site.validate()?;
    Ok((d, b))
}
