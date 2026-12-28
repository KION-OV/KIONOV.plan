//! Schnitt durch die engste Stelle zwischen Haus und Grenze. Station 0 liegt
//! auf der Grenze, positiv zeigt vom Baugrundstück weg.
use super::haus::Hauslage;
use super::pruefung::{engste_stelle, Lagebild, Pruefung};
use super::*;
use crate::detail::Book;
use crate::wegsuche::grenzwert::gueltig;
use flurstuecke::{kanten, lot, weg};
use umgebung::{treffpunkt, Ebenenart, Hoehen};

/// Länge des Schnitts je Seite der Grenze in Metern.
const WEITE: f64 = 40.;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub von: f64,
    pub bis: f64,
    pub unten: f64,
    pub oben: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Nachbar {
    pub name: String,
    pub von: f64,
    pub bis: f64,
    pub hoehen: Hoehen,
    pub hoehensystem: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schnitt {
    /// Grenzpunkt des Schnitts und Richtung zum Nachbarn, im Gitter.
    pub ort: XY,
    pub richtung: XY,
    pub haus: Vec<Teil>,
    /// LAND-14: Untergeschosse und Linien der Dachhaut.
    pub unten: Vec<Teil>,
    pub dach: Vec<[[f64; 2]; 2]>,
    /// Stationen und absolute Höhen des Bestandsgeländes.
    pub gelaende: Vec<Vec<[f64; 2]>>,
    /// Station, bis zu der das Haus nach dem Mindestabstand reichen darf.
    pub abstand: Option<f64>,
    /// Dasselbe für Untergeschosse.
    pub abstand_unten: Option<f64>,
    /// Anfang und Ende der Abstandsfläche.
    pub abstandsflaeche: Option<[f64; 2]>,
    pub nachbarn: Vec<Nachbar>,
    /// Flurstück jenseits der Grenze, wenn bekannt.
    pub drueben: Option<String>,
}
impl Schnitt {
    /// Station der Hauskante, die dem Nachbarn am nächsten liegt. Trifft der
    /// Schnitt nur den Keller, zählt dieser.
    pub(crate) fn hauskante(&self) -> f64 {
        let teile = if self.haus.is_empty() { &self.unten } else { &self.haus };
        teile.iter().map(|t| t.bis).fold(f64::NEG_INFINITY, f64::max)
    }
    pub(crate) fn gelaende_bei(&self, s: f64) -> Option<f64> {
        self.gelaende.iter().flat_map(|z| z.windows(2)).find_map(|w| {
            let ([a, u], [b, v]) = (w[0], w[1]);
            (a - 1e-9..=b + 1e-9).contains(&s).then(|| u + (v - u) * ((s - a) / (b - a)).clamp(0., 1.))
        })
    }
}

/// Grenzpunkt und Richtung zum Nachbarn.
fn achse(l: &Lagebild) -> R<(XY, XY)> {
    // Steht das Haus über der Grenze, zeigt der Schnitt den Überstand.
    // Bei gleichem Abstand zählt die Wandmitte vor der Ecke.
    let mut ueber: Option<(f64, XY, XY)> = None;
    let mitten = l.hauskanten().map(|(a, b)| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
    for q in mitten.chain(l.hauskanten().map(|k| k.0)).filter(|&q| !l.auf_land(q)) {
        let naechste = l
            .grenzen()
            .map(|(c, d)| {
                let (x, t) = lot(q, c, d);
                (x, [c[0] + (d[0] - c[0]) * t, c[1] + (d[1] - c[1]) * t])
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((x, g)) = naechste {
            if x > 0.01 && ueber.is_none_or(|u| x > u.0 + 1e-6) {
                ueber = Some((x, q, g));
            }
        }
    }
    if let Some((x, q, g)) = ueber {
        return Ok((g, [(q[0] - g[0]) / x, (q[1] - g[1]) / x]));
    }
    let (h, g, (c, d)) = engste_stelle(l).ok_or("Haus oder Grenze fehlt.")?;
    let x = weg(h, g);
    if x > 0.01 {
        return Ok((g, [(g[0] - h[0]) / x, (g[1] - h[1]) / x]));
    }
    let k = weg(c, d);
    let n = [(d[1] - c[1]) / k, -(d[0] - c[0]) / k];
    let innen = l.auf_land([g[0] + n[0] * 0.01, g[1] + n[1] * 0.01]);
    Ok((g, if innen { [-n[0], -n[1]] } else { n }))
}

pub(crate) fn schneiden(book: &Book, haus: &Hauslage, p: &Pruefung) -> R<Schnitt> {
    let l = Lagebild::neu(book, haus)?;
    let (ort, richtung) = achse(&l)?;
    let bei = |s: f64| [ort[0] + richtung[0] * s, ort[1] + richtung[1] * s];
    let (a, b) = (bei(-WEITE), bei(WEITE));
    let station = |t: f64| t * 2. * WEITE - WEITE;
    let teil = |ring: &[Pt], unten: f64, oben: f64| {
        let ring: Vec<XY> = ring.iter().map(|&q| l.lage.gitter(q)).collect();
        let (lo, hi) = kanten(&ring)
            .filter_map(|(c, d)| treffpunkt(a, b, c, d))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| (lo.min(t), hi.max(t)));
        (hi > lo).then(|| Teil { von: station(lo), bis: station(hi), unten, oben })
    };
    let teile: Vec<Teil> = haus.koerper.iter().filter_map(|k| teil(&k.ring, k.unten, k.oben)).collect();
    let unten: Vec<Teil> = haus.untergeschosse.iter().filter_map(|u| teil(&u.ring, u.unten, u.oben)).collect();
    if teile.is_empty() && unten.is_empty() {
        return Err("Der Schnitt trifft das Haus nicht.".into());
    }
    let (p0, p1) = (l.lage.lokal(a), l.lage.lokal(b));
    let mut dach = Vec::new();
    for d in &haus.dach {
        for (x, y) in crate::platte::strecken(&d.ring, p0, p1) {
            dach.push([x, y].map(|x| [x - WEITE, d.hoehe(p0 + (p1 - p0) * (x / (2. * WEITE)))]));
        }
    }
    let gelaende = book
        .site
        .bestandsprofil(&[l.lage.lokal(a), l.lage.lokal(b)])
        .unwrap_or_default()
        .into_iter()
        .map(|z| z.into_iter().map(|[s, h]| [s - WEITE, h]).collect())
        .collect();
    let auflagen = &l.g.auflagen.liste;
    let abstand = auflagen
        .iter()
        .filter(|a| a.art == Art::Grenzabstand)
        .filter_map(|a| gueltig(a.wert.as_ref(), &book.regelwerk, "").ok())
        .map(|w| -w.wert)
        .min_by(f64::total_cmp);
    let abstand_unten = auflagen
        .iter()
        .filter(|a| a.art == Art::Grenzabstand && !unten.is_empty())
        .filter_map(|a| a.ansaetze.get(&Posten::Unten)?.gueltig(&book.regelwerk, "").ok())
        .map(|w| -w)
        .min_by(f64::total_cmp);
    // Nur Wände, die zur Grenze zeigen, reichen mit ihrer Fläche hinüber.
    let abstandsflaeche = p
        .waende
        .iter()
        .filter_map(|w| {
            let n = w.aussen();
            let c = n[0] * richtung[0] + n[1] * richtung[1];
            let t = treffpunkt(a, b, w.von, w.bis)?;
            let tiefe = w.tiefe_bei(weg(w.von, bei(station(t))));
            (c > 0.01).then(|| [station(t), station(t) + tiefe / c])
        })
        .max_by(|x, y| x[1].total_cmp(&y[1]));
    let nachbarn = l
        .g
        .geschnitten(a, b, Ebenenart::Nachbar)
        .into_iter()
        .map(|(e, o, lo, hi)| Nachbar {
            name: o.name.clone(),
            von: station(lo),
            bis: station(hi),
            hoehen: o.hoehen,
            hoehensystem: e.hoehensystem.clone(),
        })
        .collect();
    let q = bei(0.05);
    let drueben = l
        .g
        .parzellen()?
        .into_iter()
        .map(|p| p.flurstueck)
        .find(|f| innen_punkt(q, &f.aussen) && !f.innen.iter().any(|h| innen_punkt(q, h)))
        .map(|f| f.kennung);
    Ok(Schnitt { ort, richtung, haus: teile, unten, dach, gelaende, abstand, abstand_unten, abstandsflaeche, nachbarn, drueben })
}
