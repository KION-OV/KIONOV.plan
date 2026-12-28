//! LAND-10 · Übergabepunkte des Hauses an die Leitungen im Außenbereich.
//! Gelesen werden die Zentralen des Leitungsnetzes und die Fallrohre der
//! Dachentwässerung. Die Kennung bleibt, solange das Bauteil besteht.
use super::*;
use crate::aussenleitungen::Sparte;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Uebergabe {
    pub kennung: String,
    pub name: String,
    pub sparte: Sparte,
    pub ort: Pt,
    /// Leitungsachse über Projekt-Null. Fehlt sie, bleibt die Höhe offen.
    pub hoehe: Option<f64>,
}

pub(crate) fn uebergaben(d: &Doc, b: &Book) -> Vec<Uebergabe> {
    let mut out = Vec::new();
    for (id, n) in &b.network.points {
        let sparte = match n.s {
            Power => Sparte::Strom,
            Water => Sparte::Trinkwasser,
            Drain => Sparte::Schmutzwasser,
            Heat => Sparte::Fernwaerme,
            _ => continue,
        };
        // Ein Punkt ohne gültiges Geschoss oder ohne seine Wand hat keine
        // verlässliche Lage.
        if n.role != Source || !n.level_ok(b) {
            continue;
        }
        let ort = match &n.wall {
            Some(w) => match w.position(n, d, b) {
                Ok(p) => p,
                Err(_) => continue,
            },
            None => n.p,
        };
        out.push(Uebergabe {
            kennung: format!("netz/{id}"),
            name: format!("{} · {}", n.name, n.group_name()),
            sparte,
            ort,
            hoehe: Some(n.height(b)),
        });
    }
    let daecher = crate::baukoerper::dach::daecher(b);
    for f in &b.regenwasser.fallrohre {
        if matches!(f.ziel, Some(crate::regenwasser::Ziel::Dach { .. })) {
            continue;
        }
        let ablauf = || {
            let alle = daecher.iter().flat_map(|d| &d.ablaeufe);
            alle.filter(|a| f.ablaeufe.contains(&a.id)).map(|a| a.ort).next()
        };
        let Some(ort) = f.masse.ort.or_else(ablauf) else { continue };
        // Das untere Ende des Fallrohrs sagt nichts über die Grundleitung.
        out.push(Uebergabe {
            kennung: format!("fallrohr/{}", f.id),
            name: format!("Fallrohr {}", f.name),
            sparte: Sparte::Regenwasser,
            ort,
            hoehe: None,
        });
    }
    out
}
