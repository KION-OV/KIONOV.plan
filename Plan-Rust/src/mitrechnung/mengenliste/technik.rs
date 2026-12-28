//! Leitungsnetz, Solaranlage und Erdarbeiten.
use super::{zahl, Einheit::*, Posten, Umgebung};

pub(super) fn netz(u: &Umgebung) -> Vec<Posten> {
    u.book
        .network
        .mengen(u.book)
        .into_iter()
        .map(|n| {
            let menge = n.laenge.map_or((1., Stueck), |l| (l, Meter));
            let mut p = Posten::neu(n.kennung, n.ix, n.art, n.name, menge).aus(n.fach);
            if let Some([a, b]) = n.groesse {
                p.herleitung = if (a - b).abs() < 1e-9 {
                    format!("Nennmaß {} mm", zahl(a, 0))
                } else {
                    format!("{} × {} mm", zahl(a, 0), zahl(b, 0))
                };
            }
            p
        })
        .collect()
}

pub(super) fn solar(u: &Umgebung) -> Vec<Posten> {
    crate::solar::auswerten(u.book)
        .felder
        .into_iter()
        .map(|f| {
            let p = Posten::neu(
                format!("solar/{}", f.id),
                f.ebene.unwrap_or(0),
                "technik/solar",
                format!("{} · {}", f.art.titel(), f.name),
                (f.anzahl as f64, Stueck),
            )
            .aus(f.art.titel())
            .auch(f.modulflaeche, Quadratmeter)
            .weil("Gültige Module auf dem Dach");
            match f.fehler {
                Some(e) => p.fehlt(e),
                None => p,
            }
        })
        .collect()
}

pub(super) fn erdbau(u: &Umgebung) -> Vec<Posten> {
    let Some((abtrag, auftrag, teilweise)) = u.book.site.erdmassen() else { return Vec::new() };
    [("erdbau/abtrag", "Aushub und Abtrag", abtrag), ("erdbau/auftrag", "Auftrag", auftrag)]
        .into_iter()
        .map(|(art, name, menge)| {
            let p = Posten::neu(art, 0, art, name, (menge, Kubikmeter)).weil("Bestandsgelände gegen geplantes Gelände");
            if teilweise {
                p.fehlt("Bestandsgelände und Planung überdecken sich nur teilweise.")
            } else {
                p
            }
        })
        .collect()
}
