//! Glastrennwände im Schnitt und im Mengenauszug. Grundriss und 3D lesen die
//! Teile direkt aus dem Wandmodell.
use super::{raster, Mengen, Raster, Teilart};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::tuer::Angabenart;

pub(crate) const GLAS: u32 = 0xd9edf5;
pub(crate) const PROFIL: u32 = 0x5a6871;

/// Eine Glastrennwand mit Geschoss, Höhe ihrer OK FFB und Raster.
pub(crate) struct Eintrag<'a> {
    pub ebene: usize,
    pub z: f64,
    pub wand: &'a Item,
    pub raster: Raster,
}

pub(crate) fn alle<'a>(doc: &'a Doc, book: &'a Book) -> Vec<Eintrag<'a>> {
    if book.glaswaende.is_empty() {
        return vec![];
    }
    let haus = book.house.as_ref().filter(|h| !h.levels.is_empty());
    let mut out = Vec::new();
    for ebene in 0..haus.map_or(1, |h| h.levels.len()) {
        let plan = haus.map_or(doc, |h| h.doc(doc, ebene));
        let z = haus.map_or(0., |h| h.z(ebene));
        for wand in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
            if let Some(raster) = raster(plan, book, wand) {
                out.push(Eintrag { ebene, z, wand, raster });
            }
        }
    }
    out
}

/// Geschnittene Teile als Viereck aus Abstand auf der Schnittlinie und Höhe.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    for e in alle(doc, book) {
        let glas = book.glaswaende.zu(e.wand.id).map_or(0.01, |g| g.glas);
        let u = (e.wand.b - e.wand.a) * (1. / e.wand.a.dist(e.wand.b).max(1e-9));
        let n = Pt::new(-u.y, u.x);
        for t in &e.raster.teile {
            let (h, farbe) = if t.art == Teilart::Glas { (glas / 2., GLAS) } else { (e.raster.tiefe / 2., PROFIL) };
            let p = |x: f64, d: f64| e.wand.a + u * x + n * d;
            let poly = [p(t.x[0], -h), p(t.x[1], -h), p(t.x[1], h), p(t.x[0], h)];
            if let Some((s0, s1)) = crate::stuetze::ansicht::durchgang(&poly, a, b) {
                let z = t.z.map(|z| e.z + z);
                out.push(([[s0, z[0]], [s1, z[0]], [s1, z[1]], [s0, z[1]]], farbe));
            }
        }
    }
    out
}

/// Kennwerte in einer Zeile, etwa für das Fenster.
pub(crate) fn kurz(m: &Mengen) -> String {
    format!(
        "{} Glasfelder · {:.2} m² Glas · {:.2} m Pfosten · {:.2} m Riegel",
        m.felder, m.glas, m.pfosten, m.riegel
    )
    .replace('.', ",")
}

pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let alle = alle(doc, book);
    if alle.is_empty() {
        return None;
    }
    let zahl = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if m.lang == 2 { s } else { s.replace('.', ",") }
    };
    let rows = alle
        .iter()
        .filter_map(|e| {
            let g = book.glaswaende.zu(e.wand.id)?;
            let q = e.raster.mengen();
            let mm = |v: f64| zahl(v * 1000., 0);
            let angaben: Vec<String> = Angabenart::ALLE
                .iter()
                .filter_map(|a| g.angaben.get(a).map(|x| format!("{} {} ({})", a.titel(), x.wert, x.quelle)))
                .collect();
            Some(vec![
                book.level_label(e.ebene, m.lang, false),
                format!("W-{:02}", e.wand.id),
                format!("{} × {}", zahl(e.raster.x[1] - e.raster.x[0], 3), zahl(e.raster.hoehe, 3)),
                format!("{} · {}", q.felder, zahl(q.glas, 3)),
                zahl(q.pfosten, 3),
                zahl(q.riegel, 3),
                format!("{} × {} · {}", mm(g.profil[0]), mm(e.raster.tiefe), mm(g.glas)),
                if angaben.is_empty() { "offen".into() } else { angaben.join(" · ") },
            ])
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Glastrennwände", "Pareti divisorie vetrate", "Glazed partitions", "Cloisons vitrées"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Wand", "Parete", "Wall", "Mur"),
            s("Länge × Höhe m", "Lunghezza × altezza m", "Length × height m", "Longueur × hauteur m"),
            s("Glasfelder · m²", "Vetri · m²", "Panes · m²", "Vitrages · m²"),
            s("Pfosten m", "Montanti m", "Mullions m", "Montants m"),
            s("Riegel m", "Traversi m", "Transoms m", "Traverses m"),
            s("Profil · Glas mm", "Profilo · Vetro mm", "Profile · Glass mm", "Profil · Verre mm"),
            s("Angaben mit Quelle", "Indicazioni con fonte", "Details with source", "Indications avec source"),
        ],
        rows,
        info: s(
            "Sichtbare Glasflächen und Profillängen aus dem Raster, ohne Einstand, Verschnitt und Türen. Pfosten laufen über die ganze Höhe durch.",
            "Superfici vetrate visibili e lunghezze dei profili, senza sfridi e porte.",
            "Visible glass areas and profile lengths from the grid, without waste and doors.",
            "Surfaces vitrées visibles et longueurs de profilés, sans chutes ni portes.",
        ),
    })
}
