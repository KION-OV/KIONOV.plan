//! ENE-01, KUE-01 · Thermische Zonen im echten Fenster. Die Bilder zeigen die
//! Abnahmefälle aus `Test/ENE-01`.
use super::technikbild;
use crate::{
    app::Plan,
    zonen::{pruefhaus, Auftrag},
};
use std::time::Duration;

pub(super) const NAMEN: [&str; 7] = [
    "Zonen-Vorschlag",
    "Zonen-Plan-EG",
    "Zonen-Keller",
    "Zonen-Grenzflaechen",
    "Zonen-3D",
    "Zonen-Lasten-Luft",
    "Zonen-Offene-Punkte",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.zonen = Default::default();
    p.entry.open = false;
    p.section.open = false;
    let (haus, name) = match ix {
        0 => (pruefhaus::wohnhaus(), pruefhaus::WOHNHAUS),
        5 => (pruefhaus::zwei_zonen(), pruefhaus::ZWEI),
        _ => (pruefhaus::wohnhaus_mit_keller(), pruefhaus::WOHNHAUS),
    };
    let mut q = haus.expect(name);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), name);
    p.perspective = ix == 4;
    p.ng.stamps = true;
    p.ng.agenda = false;
    p.fit = true;
    if ix != 5 {
        assert!(p.switch_floor(usize::from(ix != 2)));
    }
    match ix {
        3 => p.zonen.zeigen(1, Some(1)),
        4 => {
            // Farben ohne Fenster.
            Auftrag::Anzeigen { sichtbar: true }.ausfuehren(p).expect("Farben");
            p.bau.gap = 3.;
        }
        5 => p.zonen.zeigen(2, None),
        6 => p.zonen.zeigen(3, None),
        2 => p.zonen.zeigen(0, Some(2)),
        1 => p.zonen.zeigen(0, Some(1)),
        _ => p.zonen.zeigen(0, None),
    }
    p.zonen_abwarten(Duration::from_secs(60));
}

/// Keep the numbering of the full PLAN gallery unchanged. The two
/// comparisons are local to the separate --cae-zonen run.
pub(super) const VERGLEICH: [&str; 2] = ["Zonen-Innenwaende", "Zonen-Wandende"];

pub(super) fn einzeln(p: &mut Plan, ix: usize) {
    use crate::kern::Pt;
    use crate::referenzgebaeude::{bauen, wand, zeichnen};
    use crate::zonen::stand::{Stufe, Ziel};
    if ix < NAMEN.len() {
        screen(p, ix);
        return;
    }
    technikbild::schliessen(p);
    p.zonen = Default::default();
    p.entry.open = false;
    p.section.open = false;
    let wohnhaus = ix == NAMEN.len();
    let (mut q, name) = if wohnhaus {
        let mut q = bauen(&crate::referenzwohnhaus::GEBAEUDE).expect("Referenzwohnhaus");
        if q.book.zonen.liste.is_empty() {
            Auftrag::VorschlagUebernehmen.ausfuehren(&mut q).expect("Thermische Zonen");
        }
        (q, "Wohnhaus nach Umbau")
    } else {
        (pruefhaus::zwei_zonen().expect("Zwei Räume"), pruefhaus::ZWEI)
    };
    let innen = (Pt::new(0., 1.2), Pt::new(1.5, 1.2));
    let ausserhalb = (Pt::new(0., 3.8), Pt::new(-1.5, 3.8));
    if !wohnhaus {
        zeichnen(&mut q, 2.5, &[(innen, 0.1)]).expect("Innenwand");
        zeichnen(&mut q, 2.5, &[(ausserhalb, 0.1)]).expect("Freies Wandende");
    }
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), name);
    p.perspective = false;
    p.fit = true;
    p.ng.stamps = true;
    p.ng.agenda = false;
    p.zonen.zeigen(3, None);
    p.zonen_abwarten(Duration::from_secs(60));
    let s = p.zonen.stand().expect("Zonenstand");
    let befund = |id, stufe| {
        s.befunde.iter().any(|b| {
            b.ziel == Some(Ziel::Bauteil { ix: p.book.index(), id }) && b.stufe == stufe
        })
    };
    if wohnhaus {
        assert_eq!(s.raeume.len(), 14);
        assert_eq!(s.offen(), 0, "{:?}", s.befunde);
        for id in [6, 59] {
            assert!(befund(id, Stufe::Hinweis), "W{id} im Wohnhaus");
        }
    } else {
        let id = wand(p, innen).expect("Wand im Raum");
        assert!(befund(id, Stufe::Hinweis) && !befund(id, Stufe::Offen));
        assert!(befund(wand(p, ausserhalb).expect("Wand außen"), Stufe::Offen));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_zonen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.into_iter().chain(VERGLEICH).enumerate() {
            einzeln(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.zonen.fenster, ix != 4, "{name}");
            assert!(p.zonen_sichtbar() && p.zonen.stand().is_some(), "{name}");
        }
    }
}
