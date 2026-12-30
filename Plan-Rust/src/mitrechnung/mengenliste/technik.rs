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
        .chain(fussbodenheizung(u))
        .collect()
}

/// HEI-03 · Verteiler einmal, Rohr je Raum und Kreis, einschließlich Anbindung.
/// Der Preis je Meter und der Stückpreis stammen aus der üblichen Kostenzuordnung.
fn fussbodenheizung(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    if u.book.fussbodenheizung.is_empty() {
        return out;
    }
    let v = crate::fussbodenheizung::verlegung(u.doc, u.book);
    for x in v.verteiler {
        let ger = &u.book.fussbodenheizung.verteiler[&x.id];
        out.push(
            Posten::neu(
                format!("fussbodenheizung/verteiler/{}", x.id),
                x.ebene,
                "technik/heizkreisverteiler",
                x.titel,
                (1., Stueck),
            )
            .aus(format!(
                "{} × {} × {} mm",
                zahl(ger.breite * 1000., 1),
                zahl(ger.tiefe * 1000., 1),
                zahl(ger.hoehe * 1000., 1)
            ))
            .weil(format!("{} angeschlossene Kreise", x.kreise)),
        );
    }
    for r in v.raeume {
        if r.kreise.is_empty() {
            out.push(
                Posten::neu(
                    format!("fussbodenheizung/{}/offen", r.id),
                    r.ebene,
                    "technik/heizrohr",
                    r.name,
                    (0., Meter),
                )
                .fehlt("Kreisaufteilung fehlt."),
            );
            continue;
        }
        for k in r.kreise {
            let titel = format!("{} · {}", r.name, k.kennung);
            let mut p = Posten::neu(
                format!("fussbodenheizung/{}", k.kennung),
                r.ebene,
                "technik/heizrohr",
                titel,
                (k.gesamtlaenge.unwrap_or_default(), Meter),
            );
            if let Some(rohr) = &r.rohr {
                p = p.aus(format!(
                    "{} · {} × {} mm",
                    rohr.bezeichnung.trim(),
                    zahl(rohr.aussen * 1000., 2),
                    zahl(rohr.wand * 1000., 2)
                ));
            }
            out.push(match k.gesamtlaenge {
                _ if k.veraltet => p.fehlt("Kreis nach Grundrissänderung prüfen."),
                _ if k.bogenfehler => p.fehlt("Rohrführung und Biegeradius korrigieren."),
                _ if r.rohr.is_none() => p.fehlt("Heizrohr fehlt."),
                None => p.fehlt("Anbindung zum Verteiler fehlt."),
                Some(l) => {
                    let art = if k.feldweg.is_some() {
                        "mit Feldbögen"
                    } else {
                        "als Polygonzug, Biegeradius offen"
                    };
                    p.weil(format!(
                        "{} m im Feld {} und {} m für Vor- und Rücklauf auf gemeinsamer Trasse. Ohne Verschnitt.",
                        zahl(k.feldlaenge, 3),
                        art,
                        zahl(l - k.feldlaenge, 3)
                    ))
                }
            });
        }
    }
    out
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
