//! Innenausbau, Fassaden und Möbel.
use super::{zahl, Einheit::*, Posten, Umgebung};
use crate::ausbau::{ansicht::schichtflaeche, geometrie, geometrie::Lage, Art, Stoff};

/// Grundfläche aller eigenen Fußböden eines Geschosses in m².
pub(super) fn bodenflaeche(u: &Umgebung) -> f64 {
    if u.book.ausbau.is_empty() {
        return 0.;
    }
    geometrie::ebene(u.doc, u.book, u.ix)
        .iter()
        .filter_map(|(_, l)| l.as_ref().ok())
        .filter(|l| l.art == Art::Boden)
        .filter_map(|l| l.teile.first().map(|t| schichtflaeche(l, t)))
        .sum()
}

/// Bauteilart einer Schicht. Aufbauten über einem Hohlraum haben eigene Arten,
/// weil Stützen, Abhänger und Tragschienen mit im Preis stehen.
fn schichtart(l: &Lage, stoff: Stoff) -> &'static str {
    let hohl = l.teile.iter().any(|t| t.stoff.hohl());
    match (l.art, stoff) {
        (Art::Boden, Stoff::Belag) => "boden/belag",
        (Art::Boden, Stoff::Estrich | Stoff::Platte) if hohl => "boden/hohlboden",
        (Art::Boden, Stoff::Estrich) => "boden/estrich",
        (Art::Boden, Stoff::Trittschall) => "boden/trittschall",
        (Art::Boden, Stoff::Daemmung) => "boden/daemmung",
        (Art::Boden, _) => "boden/trockenestrich",
        (Art::Wand, Stoff::Putz) => "wand/innenputz",
        (Art::Wand, Stoff::Daemmung) => "ausbau/daemmung",
        (Art::Wand, _) => "ausbau/wandbekleidung",
        (Art::Decke, Stoff::Putz) => "ausbau/deckenputz",
        (Art::Decke, Stoff::Daemmung) => "ausbau/daemmung",
        (Art::Decke, _) if l.felder.is_some() => "ausbau/rasterdecke",
        (Art::Decke, _) if hohl => "ausbau/unterdecke",
        (Art::Decke, _) => "ausbau/deckenbekleidung",
        (Art::Sockel, _) => "ausbau/sockelleiste",
    }
}

pub(super) fn bekleidungen(u: &Umgebung) -> Vec<Posten> {
    if u.book.ausbau.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (id, lage) in geometrie::ebene(u.doc, u.book, u.ix) {
        let Some(a) = u.book.ausbau.get(id) else { continue };
        let kennung = format!("ausbau/{}", a.name());
        let l = match lage {
            Ok(l) => l,
            Err(e) => {
                let name = format!("{} · {}", a.name(), a.typ.name);
                out.push(Posten::neu(kennung, u.ix, "ausbau/bauteil", name, (0., Quadratmeter)).fehlt(e));
                continue;
            }
        };
        // BIM-41: Revisionsöffnungen kommen zur Fläche dazu.
        if !l.luken.is_empty() {
            let flaeche: f64 = l.luken.iter().map(|k| k.mass[0] * k.mass[1]).sum();
            let name = format!("{} · Revisionsöffnungen", a.name());
            out.push(
                Posten::neu(&kennung, u.ix, "ausbau/revision", name, (l.luken.len() as f64, Stueck))
                    .auch(flaeche, Quadratmeter),
            );
        }
        for t in l.teile.iter().filter(|t| !t.stoff.hohl()) {
            let laibung: f64 = l
                .laibungen
                .iter()
                .filter(|x| x.stoff == t.stoff && x.name == t.name)
                .map(|x| x.flaeche)
                .sum();
            let flaeche = schichtflaeche(&l, t);
            if l.art == Art::Sockel {
                let name = format!("{} · {}", a.name(), t.name);
                out.push(
                    Posten::neu(&kennung, u.ix, schichtart(&l, t.stoff), name, (l.laenge, Meter))
                        .aus(&t.name)
                        .dick(t.dicke)
                        .auch(flaeche, Quadratmeter)
                        .weil(format!("Umfang {} m ohne Türen", zahl(l.umfang, 3))),
                );
                continue;
            }
            let weg = if laibung > 1e-9 {
                format!("{} m² Ansicht + {} m² Laibungen", zahl(flaeche, 3), zahl(laibung, 3))
            } else {
                "Fläche im Raum ohne Türen und Fenster".into()
            };
            out.push(
                Posten::neu(
                    &kennung,
                    u.ix,
                    schichtart(&l, t.stoff),
                    format!("{} · {}", a.name(), t.name),
                    (flaeche + laibung, Quadratmeter),
                )
                .aus(&t.name)
                .dick(t.dicke)
                .weil(weg),
            );
        }
    }
    out
}

pub(super) fn fassaden(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for f in crate::fassade::mengen::je_geschoss(u.doc, u.book) {
        let kennung = format!("fassade/{}", f.id);
        let art = if f.pfosten_riegel { "fassade/pfosten_riegel" } else { "fassade/bekleidung" };
        let neu = |art: &str, name: String, menge| Posten::neu(&kennung, f.ebene, art, name, menge).am(f.wand);
        match &f.werte {
            Ok((flaeche, profile)) => {
                out.push(
                    neu(art, f.titel.clone(), (*flaeche, Quadratmeter))
                        .aus(f.stoff)
                        .dick(f.dicke)
                        .weil("Platten und Füllungen ohne Ausschnitte"),
                );
                out.push(
                    neu("fassade/profil", format!("{} · Unterkonstruktion", f.titel), (*profile, Meter))
                        .weil("Länge aller Profile"),
                );
            }
            Err(e) => out.push(neu(art, f.titel.clone(), (0., Quadratmeter)).aus(f.stoff).fehlt(e)),
        }
    }
    out
}

pub(super) fn moebel(u: &Umgebung) -> Vec<Posten> {
    u.book
        .volumes
        .furniture
        .iter()
        .filter_map(|p| {
            let art = if p.sanitaer() { "technik/sanitaerobjekt" } else { "moebel/stueck" };
            let ix = p.ix(u.book)?;
            Some(Posten::neu(format!("moebel/{}", p.id), ix, art, p.name(), (1., Stueck)).aus(p.name()).weil(p.material()))
        })
        .collect()
}
