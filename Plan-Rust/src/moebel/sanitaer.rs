//! SAN-01 · Sanitärobjekte der Möblierung, die einen Trinkwasseranschluss
//! brauchen. Küchenzeilen zählen nur mit eindeutigem Spülenschrank.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sanitaerobjekt {
    pub id: String,
    pub art: &'static str,
    pub ix: usize,
    /// Mitte der Rückseite. Ausgangslage für eine neue Entnahmestelle.
    pub anschluss: Pt,
    mitte: Pt,
    achse: Pt,
    halb: [f64; 2],
}
impl Sanitaerobjekt {
    /// PLN-19: Umriss im Grundriss. Eine Spüle hat nur ihre Rückseite.
    pub fn umriss(&self) -> [Pt; 4] {
        let (u, v) = (self.achse * self.halb[0], normal(self.achse) * self.halb[1]);
        [self.mitte - u - v, self.mitte + u - v, self.mitte + u + v, self.mitte - u + v]
    }
    /// Abstand eines Punkts zum Umriss im Grundriss, innerhalb 0.
    pub fn abstand(&self, p: Pt) -> f64 {
        let v = p - self.mitte;
        let x = (dot(self.achse, v).abs() - self.halb[0]).max(0.);
        let y = (dot(normal(self.achse), v).abs() - self.halb[1]).max(0.);
        x.hypot(y)
    }
}

pub(crate) fn objekte(b: &Book) -> Vec<Sanitaerobjekt> {
    b.volumes
        .furniture
        .iter()
        .filter_map(|f| {
            let art = match f.family {
                Family::Basin => "Waschtisch",
                Family::Toilet => "WC",
                Family::Shower => "Dusche",
                Family::Washer => "Waschmaschine",
                Family::Kitchen => "Spüle",
                _ => return None,
            };
            let ix = f.ix(b)?;
            let achse = f.axis();
            let (anschluss, mitte, halb) = if f.family == Family::Kitchen {
                let (at, _, breite, _, _) = f.sink_zone()?;
                (at, at, [breite, 0.])
            } else {
                (
                    f.centre - normal(achse) * (f.size[1] * 0.5),
                    f.centre,
                    [f.size[0] * 0.5, f.size[1] * 0.5],
                )
            };
            Some(Sanitaerobjekt {
                id: f.id.clone(),
                art,
                ix,
                anschluss,
                mitte,
                achse,
                halb,
            })
        })
        .collect()
}

/// PLN-16: Sanitärobjekt mit Breite, Tiefe, Mitte und Drehung in Grad. Bei 0°
/// zeigt der Rücken nach Norden.
pub(crate) fn stueck(b: &Book, ix: usize, art: &str, [breite, tiefe]: [f64; 2], mitte: Pt, grad: f64) -> Result<Piece, String> {
    let family = match art {
        "Waschtisch" => Family::Basin,
        "WC" => Family::Toilet,
        "Dusche" => Family::Shower,
        _ => return Err(format!("{art} ist kein Sanitärobjekt.")),
    };
    let mut p = Piece::new(family, b.identity.part("storey", ix));
    (p.centre, p.angle) = (mitte, grad.to_radians());
    (p.size[0], p.size[1]) = (breite, tiefe);
    Ok(p)
}

/// Waschtisch für Prüffälle an einer festen Stelle.
#[cfg(test)]
pub(crate) fn probe_waschtisch(b: &Book, ix: usize, mitte: Pt) -> Piece {
    Piece {
        centre: mitte,
        ..Piece::new(Family::Basin, b.identity.part("storey", ix))
    }
}
