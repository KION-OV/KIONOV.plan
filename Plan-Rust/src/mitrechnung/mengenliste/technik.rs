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

/// Baugruben und Stützmauern aus LAND-07, dazu Abtrag und Auftrag im Gelände.
pub(super) fn erdbau(u: &Umgebung) -> Vec<Posten> {
    let site = &u.book.site;
    let (mut out, grube) = site.baugrubenposten();
    let Some((abtrag, auftrag, teilweise)) = site.erdmassen() else { return out };
    let mut weg = "Bestandsgelände gegen geplantes Gelände".to_owned();
    if grube > 0.0005 {
        weg.push_str(&format!(", {} m³ in der Baugrube abgezogen", zahl(grube, 3)));
    }
    for (art, name, menge, weg) in [
        ("erdbau/abtrag", "Aushub und Abtrag", abtrag, "Bestandsgelände gegen geplantes Gelände"),
        ("erdbau/auftrag", "Auftrag", (auftrag - grube).max(0.), weg.as_str()),
    ] {
        let p = Posten::neu(art, 0, art, name, (menge, Kubikmeter)).weil(weg);
        out.push(if teilweise {
            p.fehlt("Bestandsgelände und Planung überdecken sich nur teilweise.")
        } else {
            p
        });
    }
    out
}
