//! BIM-37 · Geländehöhe entlang gerader Strecken, etwa an den Außenwänden
//! eines Kellers. Die Knicke liegen genau an den Dreieckskanten, dazwischen
//! ist das Profil gerade. Eine Baugrube ist kein fertiges Gelände. Liegt nur
//! sie als Planung vor, gilt der Bestand.
use super::super::terrain::Node;
use super::*;

/// Weg ab dem Anfang der Strecke und Höhe über Projekt-Null.
pub(crate) type Profil = Vec<(f64, f64)>;
const BAUGRUBE: &str = "Keller · Baugrube";

impl Site {
    /// Geländenetz für Bauteile am fertigen Haus. `true` heißt geplant.
    fn fertiges_gelaende(&self) -> Option<(Terrain, bool)> {
        let bestand = self.land.as_ref()?;
        let geplant = self.work.as_ref().and_then(|w| match &w.design {
            Target::Plane(g) => g.surface(bestand).ok(),
            Target::Points(t) if t.source != BAUGRUBE => Some(t.clone()),
            Target::Points(_) => None,
        });
        Some(match geplant {
            Some(t) => (t, true),
            None => (bestand.clone(), false),
        })
    }
    /// `None` ohne Geländeaufnahme, sonst ob die Planung gilt.
    pub(crate) fn gelaende_geplant(&self) -> Option<bool> {
        self.fertiges_gelaende().map(|g| g.1)
    }
    /// Geländeprofil je Strecke. Scheitert, wenn das Netz eine Strecke nicht
    /// ganz überdeckt.
    pub(crate) fn gelaendeprofile(&self, strecken: &[(Pt, Pt)]) -> R<Vec<Profil>> {
        let (t, _) = self.fertiges_gelaende().ok_or("Bestandsgelände fehlt.")?;
        let tin = t.triangulate()?;
        strecken.iter().map(|&(a, b)| profil(&t, &tin, a, b, self.datum)).collect()
    }
    /// Gelände aus einzelnen Höhenpunkten. Die ersten vier bilden den Rand.
    pub(crate) fn aus_hoehen(punkte: &[(Pt, f64)], name: &str) -> R<Self> {
        let node = |(i, &(p, z)): (usize, &(Pt, f64))| Node { code: format!("G{}", i + 1), p, z };
        let land = Terrain {
            points: punkte.iter().enumerate().map(node).collect(),
            limits: (0..punkte.len().min(4)).collect(),
            source: name.into(),
            ..Default::default()
        };
        land.triangulate()?;
        let site = Self { land: Some(land), show_land: true, ..Self::default() };
        site.validate()?;
        Ok(site)
    }
}

fn profil(t: &Terrain, tin: &[[usize; 3]], a: Pt, b: Pt, datum: f64) -> R<Profil> {
    const TOL: f64 = 1e-7;
    let laenge = a.dist(b);
    // Anteile auf der Strecke mit den Höhen an beiden Enden.
    let mut teile: Vec<[(f64, f64); 2]> = Vec::new();
    for &d in tin {
        let [p, q, r] = d.map(|i| &t.points[i]);
        let seite = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let doppelt = seite(p.p, q.p, r.p);
        let gewichte = |x: Pt| {
            let (u, v) = (seite(q.p, r.p, x) / doppelt, seite(r.p, p.p, x) / doppelt);
            [u, v, 1. - u - v]
        };
        let (ga, gb) = (gewichte(a), gewichte(b));
        let (mut von, mut bis) = (0_f64, 1_f64);
        for i in 0..3 {
            let (x, y) = (ga[i] + TOL, gb[i] + TOL);
            if x < 0. && y < 0. {
                bis = -1.;
            } else if x < 0. {
                von = von.max(x / (x - y));
            } else if y < 0. {
                bis = bis.min(x / (x - y));
            }
        }
        if bis - von < 1e-9 {
            continue;
        }
        let hoehe = |s: f64| {
            let g = |i: usize| ga[i] + (gb[i] - ga[i]) * s;
            g(0) * p.z + g(1) * q.z + g(2) * r.z - datum
        };
        teile.push([(von, hoehe(von)), (bis, hoehe(bis))]);
    }
    teile.sort_by(|x, y| x[0].0.total_cmp(&y[0].0).then(y[1].0.total_cmp(&x[1].0)));
    let mut out: Profil = Vec::new();
    let mut bis = 0.;
    for [(s0, z0), (s1, z1)] in teile {
        if s0 > bis + 1e-6 {
            break;
        }
        if s1 <= bis + 1e-9 {
            continue;
        }
        let start = s0.max(bis);
        let z = z0 + (z1 - z0) * (start - s0) / (s1 - s0);
        if out.last().is_none_or(|v| (v.1 - z).abs() > 1e-6) {
            out.push((start * laenge, z));
        }
        out.push((s1 * laenge, z1));
        bis = s1;
    }
    if bis < 1. - 1e-6 {
        return Err("Das Gelände reicht nicht bis an alle Außenwände.".into());
    }
    if let Some(l) = out.last_mut() {
        l.0 = laenge;
    }
    Ok(out)
}
