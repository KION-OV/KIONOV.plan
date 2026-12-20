//! Synthetisches Wohnhaus mit zurückgesetztem Eingang im Nordosten.
use crate::kern::{Doc, Item, Kind, Pt};

pub fn haus() -> Doc {
    let mut items = Vec::with_capacity(36);

    // Außenkontur im Uhrzeigersinn. Der Eingang öffnet sich in den Wohnbereich.
    // Der 1,50 m breite Flur verbindet Arbeitszimmer, Bad und beide Schlafzimmer.
    for (x1, y1, x2, y2) in [
        (0.0, 0.0, 8.0, 0.0), // 1 · Nordwand für den ersten Entwurf
        (8.0, 0.0, 8.0, 2.0),
        (8.0, 2.0, 12.0, 2.0),
        (12.0, 2.0, 12.0, 8.0),
        (12.0, 8.0, 0.0, 8.0),
        (0.0, 8.0, 0.0, 0.0),
        (8.0, 3.25, 0.0, 3.25), // 7 · oberer Flurabschluss
        (0.0, 4.75, 7.2, 4.75),
        (5.6, 0.0, 5.6, 3.25),
        (8.0, 2.0, 8.0, 3.25),
        (3.6, 4.75, 3.6, 8.0),
        (7.2, 4.75, 7.2, 8.0),
    ] {
        items.push(Item {
            id: items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(x1, y1),
            b: Pt::new(x2, y2),
            thick: if items.len() < 6 { 0.36 } else { 0.12 },
            ..Item::default()
        });
    }

    // Die Endpunkte folgen jeweils der Richtung der Wandachse.
    for (host, x1, y1, x2, y2, sill, height) in [
        (3, 8.65, 2.0, 9.75, 2.0, 0.0, 2.25), // 13 · Haustür
        (7, 5.15, 3.25, 4.2, 3.25, 0.0, 2.1),
        (7, 7.55, 3.25, 6.65, 3.25, 0.0, 2.1),
        (8, 2.2, 4.75, 3.1, 4.75, 0.0, 2.1),
        (8, 4.1, 4.75, 5.0, 4.75, 0.0, 2.1),
        (6, 0.0, 2.7, 0.0, 0.55, 0.9, 1.5), // 18 · Arbeitszimmer
        (6, 0.0, 4.4, 0.0, 3.6, 0.9, 1.5),
        (2, 8.0, 0.45, 8.0, 1.55, 1.35, 1.05),
        (5, 2.8, 8.0, 0.8, 8.0, 0.9, 1.5),
        (5, 6.4, 8.0, 4.4, 8.0, 0.9, 1.5),
        (5, 11.2, 8.0, 8.0, 8.0, 0.15, 2.25),
        (4, 12.0, 3.0, 12.0, 5.4, 0.9, 1.5),
    ] {
        items.push(Item {
            back_swing: false,
            id: items.len() as u32 + 1,
            kind: if sill == 0.0 {
                Kind::Door
            } else {
                Kind::Window
            },
            a: Pt::new(x1, y1),
            b: Pt::new(x2, y2),
            host,
            thick: items[(host - 1) as usize].thick,
            height,
            sill,
        });
    }

    // Außenmaße auf den Wandachsen und beide Maße des Rücksprungs.
    for (x1, y1, x2, y2) in [
        (0.0, -0.75, 8.0, -0.75),
        (8.0, 1.25, 12.0, 1.25),
        (12.75, 0.0, 12.75, 2.0),
        (12.75, 2.0, 12.75, 8.0),
        (0.0, 8.75, 12.0, 8.75),
        (-0.75, 0.0, -0.75, 8.0),
    ] {
        items.push(Item {
            id: items.len() as u32 + 1,
            kind: Kind::Dim,
            a: Pt::new(x1, y1),
            b: Pt::new(x2, y2),
            ..Item::default()
        });
    }

    for (kind, x, y) in [
        (Kind::Light, 2.8, 1.625),
        (Kind::Light, 1.8, 6.375),
        (Kind::Light, 5.4, 6.375),
        (Kind::Light, 9.6, 6.375),
        (Kind::Air, 6.8, 1.625),
        (Kind::Air, 9.6, 4.0),
    ] {
        let p = Pt::new(x, y);
        items.push(Item {
            id: items.len() as u32 + 1,
            kind,
            a: p,
            b: p,
            ..Item::default()
        });
    }
    Doc { items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::{opening, validate};

    #[test]
    fn nordwand_hat_platz_fuer_das_beispielfenster() {
        let doc = haus();
        validate(&doc).unwrap();
        assert_eq!(doc.items.len(), 36);
        let window = opening(&doc, 1, Pt::new(4.0, 0.0), Kind::Window, 2.0).unwrap();
        assert_eq!(window.a, Pt::new(3.0, 0.0));
        assert_eq!(window.b, Pt::new(5.0, 0.0));
    }
}
