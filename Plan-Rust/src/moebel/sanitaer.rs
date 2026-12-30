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

/// ENT-01. Nur ausdrücklich zugeordnete Entnahmen am bisherigen Anschluss
/// mitführen. Andere Punktlagen und die Spülenbindung bleiben im Netz.
pub(super) fn anschluesse(b: &mut Book, neu: &[Piece]) -> Result<(), String> {
    let mut aenderungen = Vec::new();
    for (&strang, daten) in &b.trinkwasser.straenge {
        for (&punkt, eintrag) in &daten.entnahmen {
            let Some(id) = &eintrag.objekt else { continue };
            let Some(alt) = b.volumes.furniture.iter().find(|f| f.id == *id) else { continue };
            let Some(nach) = neu.iter().find(|f| f.id == *id) else { continue };
            if alt == nach || alt.level != nach.level || alt.family != nach.family
                || !matches!(alt.family, Family::Basin | Family::Toilet | Family::Shower | Family::Washer)
            {
                continue;
            }
            let Some(ix) = alt.ix(b) else { continue };
            let ort = |f: &Piece| f.centre - normal(f.axis()) * (0.5 * f.size[1]);
            if ort(alt).dist(ort(nach)) > 1e-6 {
                aenderungen.push((strang, punkt, ix, ort(alt), ort(nach)));
            }
        }
    }
    if aenderungen.is_empty() { return Ok(()) }
    let mut netz = b.network.clone();
    let mut geaendert = false;
    for (strang, punkt, ix, alt, nach) in aenderungen {
        geaendert |= netz.entnahme_mitfuehren(b, strang, punkt, ix, alt, nach)?;
    }
    if geaendert {
        netz.validate()?;
        b.trinkwasser.revision = b.trinkwasser.revision.checked_add(1)
            .ok_or("Keine weitere Eingaberevision der Trinkwasserdaten möglich.")?;
        b.network = netz;
    }
    Ok(())
}

#[test]
fn anschluss_beim_versetzen_bleibt_am_waschtisch() {
    let mut b = Book::default();
    b.network = crate::netze::trinkwasser::pruefnetz(&b);
    let ort = Pt::new(10., 2.);
    let mut f = probe_waschtisch(&b, 0, ort);
    f.centre.y += f.size[1] * 0.5;
    let id = f.id.clone();
    b.volumes.furniture.push(f.clone());
    let d = Doc::default();
    let stelle = crate::netze::trinkwasser::straenge(&d, &b)[&1].punkte.iter()
        .find(|(_, p)| p.ort == ort).map(|(&id,_)|id).unwrap();
    b.trinkwasser.straenge.entry(1).or_default().entnahmen.entry(stelle).or_default().objekt=Some(id);
    f.centre.x += 0.75;
    let mut p = Box::new(crate::app::Plan::new(&eframe::egui::Context::default()));
    p.load_project(d, b, "Synthetischer Anschluss");
    let vorher = p.book.network.clone();
    p.set_pieces(vec![f]).unwrap();
    let neu = crate::netze::trinkwasser::straenge(&p.doc, &p.book);
    assert_eq!(neu[&1].punkte[&stelle].ort, Pt::new(10.75, 2.));
    assert_eq!(p.book.trinkwasser.revision, 1);
    let (_, gelesen) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(gelesen.network, p.book.network);
    p.history(false);
    assert_eq!(p.book.network, vorher);
    assert_eq!(p.book.trinkwasser.revision, 0);
}
