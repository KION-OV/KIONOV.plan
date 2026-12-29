//! Lichte Höhen und Rauminhalt unter dem Dach. Dachflächen und Gauben werden
//! als Ebenen mit Raum- und Geschossflächen geschnitten. Es gibt kein Raster
//! und damit keinen Rundungsfehler aus einer Schrittweite.
use crate::baukoerper::dach::{ccw, clip, daecher, Dach, Dachtyp, Ebene};
use crate::brandschutz::formen::{self, Formen};
use crate::detail::Book;
use crate::kern::Pt;

type Kasten = (Pt, Pt);

/// Teil der Dachhaut. Von mehreren Ebenen gilt die höchste.
struct Dachstueck {
    flaeche: Formen,
    kasten: Kasten,
    /// Dachhaut über Projektnull und lotrechte Dicke des Aufbaus.
    haut: Vec<(Ebene, f64)>,
}
#[derive(Default)]
pub(super) struct Daecher {
    stuecke: Vec<Dachstueck>,
    /// Dächer, deren Flächen sich nicht bilden lassen.
    pub fehler: Vec<String>,
}

/// Fläche mit einheitlicher Begrenzung nach oben.
pub(super) struct Stueck {
    flaeche: Formen,
    /// Dachunterseite über dem Fußboden. Leer ohne Dach.
    ebenen: Vec<Ebene>,
    /// Decke über dem Fußboden. Ohne Decke reicht der Raum bis ans Dach.
    decke: Option<f64>,
}

fn kasten(ring: &[Pt]) -> Kasten {
    ring.iter().fold((Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN)), |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}
fn kasten_von(f: &Formen) -> Kasten {
    let alle: Vec<Pt> = f.iter().flatten().flatten().map(|p| Pt::new(p[0], p[1])).collect();
    kasten(&alle)
}
fn getrennt(a: Kasten, b: Kasten) -> bool {
    a.0.x >= b.1.x || b.0.x >= a.1.x || a.0.y >= b.1.y || b.0.y >= a.1.y
}
fn gehoben(e: Ebene, dz: f64) -> Ebene {
    Ebene { gx: e.gx, gy: e.gy, c: e.c + dz }
}
/// Teil der Fläche, in dem die Ebene mindestens auf `h` liegt.
fn ab_hoehe(f: &Formen, e: Ebene, h: f64) -> Formen {
    if f.is_empty() {
        return Vec::new();
    }
    let (lo, hi) = kasten_von(f);
    let rand = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
    // `clip` behält Werte bis null.
    let innen = clip(&rand, Ebene { gx: -e.gx, gy: -e.gy, c: h - e.c });
    formen::schnitt(f, &formen::aus(&innen))
}
/// Rauminhalt zwischen Null und der Ebene über der Fläche.
fn inhalt(f: &Formen, e: Ebene) -> f64 {
    let ring = |r: &formen::Ring| {
        let p = formen::punkte(r);
        let o = p[0];
        let (mut doppelt, mut sx, mut sy) = (0., 0., 0.);
        for (k, q) in p.iter().enumerate() {
            let (u, v) = (*q - o, p[(k + 1) % p.len()] - o);
            let c = u.x * v.y - u.y * v.x;
            doppelt += c;
            sx += (u.x + v.x) * c;
            sy += (u.y + v.y) * c;
        }
        if doppelt.abs() < 1e-12 {
            return 0.;
        }
        // Fläche mal Höhe im Schwerpunkt, bei einer Ebene exakt.
        (doppelt * 0.5).abs() * e.at(o + Pt::new(sx, sy) * (1. / (3. * doppelt)))
    };
    f.iter()
        .flat_map(|form| form.iter().enumerate())
        .map(|(i, r)| if i == 0 { ring(r) } else { -ring(r) })
        .sum()
}

impl Daecher {
    /// `z` ist der Fußboden je Geschoss.
    pub fn aus(book: &Book, z: &[f64]) -> Self {
        let mut out = Self::default();
        for d in daecher(book) {
            let Some(ix) = (0..z.len()).find(|i| book.identity.part("storey", i) == d.level) else {
                out.fehler.push(format!("{}: Das Bezugsgeschoss des Dachs fehlt.", d.name));
                continue;
            };
            if let Err(e) = out.aufnehmen(d, z[ix]) {
                out.fehler.push(format!("{}: {e} Höhen und Rauminhalt gelten dort ohne Dach.", d.name));
            }
        }
        out
    }
    fn aufnehmen(&mut self, d: &Dach, z: f64) -> Result<(), String> {
        let typ = Dachtyp::finden(&d.typ).ok_or("Der Dachaufbau ist unbekannt.")?;
        let flaechen = d.feinflaechen()?; // BIM-36: Bogen des Tonnendachs in feinen Sehnen
        let mut offen: Vec<Formen> = flaechen.iter().map(|f| formen::aus(&f.ring)).collect();
        let mut neu = Vec::new();
        for g in &d.gauben {
            let ix = g.flaeche(d, &flaechen)?;
            let dach = &flaechen[ix];
            for (feld, ebene) in g.rahmen(d)?.stuecke() {
                let feld = ccw(feld.to_vec());
                let form = formen::aus(&feld);
                offen[ix] = formen::ohne(&offen[ix], &form);
                neu.push(Dachstueck {
                    flaeche: form,
                    kasten: kasten(&feld),
                    haut: vec![
                        (gehoben(dach.ebene, z), Dach::aufbauhoehe(typ, dach.neigung)),
                        (gehoben(ebene, z), Dach::aufbauhoehe(typ, g.neigung)),
                    ],
                });
            }
        }
        for (f, flaeche) in flaechen.iter().zip(offen) {
            neu.push(Dachstueck {
                flaeche,
                kasten: kasten(&f.ring),
                haut: vec![(gehoben(f.ebene, z), Dach::aufbauhoehe(typ, f.neigung))],
            });
        }
        self.stuecke.extend(neu);
        Ok(())
    }

    /// Teilt eine Raumfläche nach ihrer oberen Begrenzung. `boden` ist der
    /// Fußboden, `licht` die lichte Höhe unter der Decke, `decke` der Umriss
    /// dieser Decke.
    pub fn raum(&self, raum: &Formen, boden: f64, licht: f64, decke: Option<&Formen>) -> Vec<Stueck> {
        let mut out = Vec::new();
        if raum.is_empty() {
            return out;
        }
        let mut rest = raum.clone();
        let k = kasten_von(raum);
        for s in self.stuecke.iter().filter(|s| !getrennt(s.kasten, k)) {
            let hier = formen::schnitt(&rest, &s.flaeche);
            if hier.is_empty() {
                continue;
            }
            rest = formen::ohne(&rest, &s.flaeche);
            let ebenen: Vec<Ebene> = s.haut.iter().map(|(e, dicke)| gehoben(*e, -dicke - boden)).collect();
            let (unter, frei) = match decke {
                Some(d) => (formen::schnitt(&hier, d), formen::ohne(&hier, d)),
                None => (Vec::new(), hier),
            };
            for (flaeche, decke) in [(unter, Some(licht)), (frei, None)] {
                if !flaeche.is_empty() {
                    out.push(Stueck { flaeche, ebenen: ebenen.clone(), decke });
                }
            }
        }
        if !rest.is_empty() {
            out.push(Stueck { flaeche: rest, ebenen: Vec::new(), decke: Some(licht) });
        }
        out
    }

    /// Rauminhalt über der Fläche ab `boden` bis zur Dachhaut. Der zweite Wert
    /// ist der Teil der Fläche ohne Dach darüber.
    pub fn bis_dachhaut(&self, flaeche: &Formen, boden: f64) -> (f64, Formen) {
        let mut rest = flaeche.clone();
        let mut v = 0.;
        if rest.is_empty() {
            return (v, rest);
        }
        let k = kasten_von(flaeche);
        for s in self.stuecke.iter().filter(|s| !getrennt(s.kasten, k)) {
            let hier = formen::schnitt(&rest, &s.flaeche);
            if hier.is_empty() {
                continue;
            }
            rest = formen::ohne(&rest, &s.flaeche);
            let ebenen: Vec<Ebene> = s.haut.iter().map(|(e, _)| gehoben(*e, -boden)).collect();
            for (i, e) in ebenen.iter().enumerate() {
                // Bereich, in dem diese Ebene die höchste ist.
                let mut oben = hier.clone();
                for (_, o) in ebenen.iter().enumerate().filter(|(j, _)| *j != i) {
                    let ueber = Ebene { gx: e.gx - o.gx, gy: e.gy - o.gy, c: e.c - o.c };
                    oben = ab_hoehe(&oben, ueber, 0.);
                }
                v += inhalt(&oben, *e);
            }
        }
        (v, rest)
    }
}

/// PLN-08: Über der ganzen Fläche liegt eine Decke und bis `h` steht nichts
/// im Weg. Nur dann gilt eine einzige lichte Höhe.
pub(super) fn einheitlich(stuecke: &[Stueck], flaeche: f64, h: f64) -> bool {
    stuecke.iter().all(|s| s.decke.is_some()) && (ab(stuecke, h) - flaeche).abs() < 1e-3
}

/// Grundfläche mit mindestens der lichten Höhe `h`.
pub(super) fn ab(stuecke: &[Stueck], h: f64) -> f64 {
    stuecke
        .iter()
        .filter(|s| s.decke.is_none_or(|d| d >= h - 1e-6))
        .map(|s| {
            if s.ebenen.is_empty() {
                return formen::flaeche(&s.flaeche);
            }
            let hoch = s
                .ebenen
                .iter()
                .fold(Vec::new(), |a: Formen, e| formen::vereint(&a, &ab_hoehe(&s.flaeche, *e, h)));
            formen::flaeche(&hoch)
        })
        .sum()
}
