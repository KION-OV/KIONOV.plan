//! BIM-11 · Konturen folgen verschobenen Wänden. Eine Halbebene oder ein
//! Bereich, dessen Kontur genau eine Raumkontur ist, bleibt nach einer
//! Änderung am Grundriss an diesem Raum. Frei gezeichnete Konturen bleiben
//! stehen.
use super::{schnittflaeche, Hoehen, Teilebenen, EPS};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::platte::decke::{self, Decken};

/// Dieselben Ecken, gleich in welcher Reihenfolge und mit welchem Anfang.
fn gleich(a: &[Pt], b: &[Pt]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| p.dist(*q) < 1e-6))
}

fn neue_kontur(kontur: &[Pt], alt: &[Vec<Pt>], neu: &[Vec<Pt>]) -> Option<Vec<Pt>> {
    if !alt.iter().any(|r| gleich(r, kontur)) || neu.iter().any(|r| gleich(r, kontur)) {
        return None;
    }
    neu.iter()
        .map(|r| (schnittflaeche(kontur, r), r))
        .filter(|(f, _)| *f > EPS)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, r)| decke::werkzeug::ausrichten(r.clone()))
}

/// Führt die Konturen des Geschosses `ebene` nach, wenn sich seine Räume
/// zwischen `alt` und `neu` geändert haben. Bleibt das Ergebnis ungültig,
/// ändert sich nichts. Liefert die Zahl der nachgeführten Konturen.
pub(crate) fn nachfuehren(alt: &Doc, neu: &Doc, book: &mut Book, ebene: usize) -> usize {
    let m = &book.teilebenen;
    if m.teile_auf(ebene).next().is_none() && !m.bereiche.values().any(|b| b.ebene == ebene) {
        return 0;
    }
    let raeume = |d: &Doc| crate::raeume::erkennen(d).into_iter().map(|r| r.punkte).collect::<Vec<_>>();
    let (vor, nach) = (raeume(alt), raeume(neu));
    let mut modell: Teilebenen = m.clone();
    let mut decken: Decken = book.decken.clone();
    let mut zahl = 0;
    for t in modell.teile.values_mut().filter(|t| t.ebene == ebene) {
        let Some(k) = neue_kontur(&t.kontur, &vor, &nach) else { continue };
        if let Some(d) = t.decke.filter(|d| decken.liste.contains_key(d)) {
            match (decke::Auftrag::Kontur { decke: d, kontur: k.clone() }).anwenden(&decken) {
                Ok((n, _)) => decken = n,
                Err(_) => continue,
            }
        }
        t.kontur = k;
        zahl += 1;
    }
    // Öffnungen von Schacht und Rampe folgen ihrem Bauteil, nicht dem Raum.
    for b in modell.bereiche.values_mut().filter(|b| b.ebene == ebene && !b.art.gefuehrt()) {
        if let Some(k) = neue_kontur(&b.kontur, &vor, &nach) {
            b.kontur = k;
            zahl += 1;
        }
    }
    if zahl == 0 || modell.pruefe(&Hoehen::aus(book)).is_err() || modell.abgleichen(&mut decken).is_err() {
        return 0;
    }
    book.teilebenen = modell;
    book.decken = decken;
    zahl
}
