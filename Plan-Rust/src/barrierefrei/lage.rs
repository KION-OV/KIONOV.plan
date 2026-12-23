//! Lage einer Bewegungsfläche aus ihrem Bezug und umgekehrt.
use super::geometrie::{dot, einheit, Koerper};
use super::umgebung::wand_zu;
use super::{Angaben, Bewegungsflaeche, Bezug, R};
use crate::ausbau::geometrie::ebenen_doc;
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::oeffnung::wandform;

/// Bezugskante: Mitte, Richtung entlang der Kante und Richtung davor.
#[derive(Clone, Copy, Debug)]
struct Kante {
    mitte: Pt,
    quer: Pt,
    vor: Pt,
}
fn kante(doc: &Doc, book: &Book, ix: usize, bezug: &Bezug) -> R<Option<Kante>> {
    match bezug {
        Bezug::Frei { .. } => Ok(None),
        Bezug::Tuer { tuer, seite, .. } => {
            let ebene = ebenen_doc(doc, book, ix).ok_or("Das Geschoss gibt es nicht mehr.")?;
            let fehlt = || format!("Die Tür {tuer} gibt es in diesem Geschoss nicht mehr.");
            let item = ebene
                .items
                .iter()
                .find(|i| i.id == *tuer && i.kind == Kind::Door)
                .ok_or_else(fehlt)?;
            let wand = wand_zu(ebene, item).ok_or_else(fehlt)?;
            let l = wandform::lage(book, item, wand, *seite);
            Ok(Some(Kante {
                mitte: l.mitte + l.aussen * (l.dicke / 2.),
                quer: l.rechts,
                vor: l.aussen,
            }))
        }
        Bezug::Objekt { objekt, .. } => {
            let fehlt = || "Den Einrichtungsgegenstand gibt es in diesem Geschoss nicht mehr.";
            let r = book
                .volumes
                .furniture
                .iter()
                .find(|p| p.id == *objekt && p.ix(book) == Some(ix))
                .ok_or_else(fehlt)?
                .stellflaeche();
            let quer = einheit(r[1] - r[0]).ok_or_else(fehlt)?;
            let vor = einheit(r[3] - r[0]).ok_or_else(fehlt)?;
            Ok(Some(Kante {
                mitte: (r[2] + r[3]) * 0.5,
                quer,
                vor,
            }))
        }
    }
}

/// Lage der Bewegungsfläche in Projektkoordinaten.
pub(super) fn koerper(doc: &Doc, book: &Book, ix: usize, a: &Angaben) -> R<Koerper> {
    let k = kante(doc, book, ix, &a.bezug)?;
    let (mitte, winkel) = match (&a.bezug, k) {
        (Bezug::Frei { mitte }, _) => (*mitte, 0.),
        (Bezug::Tuer { quer, vor, .. } | Bezug::Objekt { quer, vor, .. }, Some(k)) => (
            k.mitte + k.quer * *quer + k.vor * (vor + a.form.halbe_tiefe()),
            k.quer.y.atan2(k.quer.x).to_degrees(),
        ),
        _ => return Err("Der Bezug der Bewegungsfläche fehlt.".into()),
    };
    Ok(Koerper {
        mitte,
        winkel: winkel + a.drehung,
        form: a.form,
    })
}

/// Bezug so, dass die Bewegungsfläche mit ihrer Mitte an diesem Punkt liegt.
pub(super) fn bezug_bei(doc: &Doc, book: &Book, ix: usize, a: &Angaben, punkt: Pt) -> R<Bezug> {
    // Auf ein Tausendstel Millimeter, damit ein anliegender Rand anliegt.
    // `+ 0.` macht aus −0 eine 0.
    let rund = |v: f64| (v * 1e6).round() / 1e6 + 0.;
    let Some(k) = kante(doc, book, ix, &a.bezug)? else {
        return Ok(Bezug::Frei {
            mitte: Pt::new(rund(punkt.x), rund(punkt.y)),
        });
    };
    let d = punkt - k.mitte;
    let mut neu = a.bezug.clone();
    if let Bezug::Tuer { quer, vor, .. } | Bezug::Objekt { quer, vor, .. } = &mut neu {
        *quer = rund(dot(d, k.quer));
        *vor = rund(dot(d, k.vor) - a.form.halbe_tiefe());
    }
    Ok(neu)
}

/// Lage einer gespeicherten Fläche. `Err` nennt den fehlenden Bezug.
pub(super) fn lage(doc: &Doc, book: &Book, f: &Bewegungsflaeche) -> R<(usize, Koerper)> {
    let ix = f.ix(book).ok_or("Das Geschoss gibt es nicht mehr.")?;
    Ok((ix, koerper(doc, book, ix, &f.angaben)?))
}
