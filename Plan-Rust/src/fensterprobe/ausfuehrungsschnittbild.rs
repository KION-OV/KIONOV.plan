//! PLN-14 · Ausführungsschnitte und Ansichten im Planbuch. Die ersten beiden
//! Bilder zeigen das Referenzwohnhaus, das dritte das Referenzhotel. Gelände,
//! Abhängung und Unterzug sind frei gewählte Prüfwerte.
use super::technikbild;
use crate::{
    app::Plan,
    ausbau, ausfuehrung,
    kern::Pt,
    planbuch::Auftrag,
    querschnitt::Axis,
    referenzgebaeude::bauen,
    referenzhotel, referenzwohnhaus, stuetze,
};

pub(super) const NAMEN: [&str; 6] = [
    "Ausfuehrungsschnitt-Wohnhaus",
    "Ausfuehrungsschnitt-Treppe",
    "Ausfuehrungsschnitt-Hotel",
    "Ausfuehrungsschnitt-Gelaende",
    "Ausfuehrungsansicht-Sued",
    "Ausfuehrungsansicht-West-Gelaende",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    let g = if ix == 2 { &referenzhotel::GEBAEUDE } else { &referenzwohnhaus::GEBAEUDE };
    p.show_reference(g, bauen(g).expect(g.name));
    p.perspective = false;
    let (a, b) = match ix {
        1 => (Pt::new(-1.5, 4.68), Pt::new(15.5, 4.68)),
        2 => (Pt::new(1.9, -1.5), Pt::new(1.9, 15.5)),
        _ => (Pt::new(1.8, -1.5), Pt::new(1.8, 10.5)),
    };
    p.book.section = Some(Axis { a, b });
    if matches!(ix, 3 | 5) {
        let punkte = [([-5., -5.], -0.30), ([15., -5.], -0.30), ([15., 15.], -0.80), ([-5., 15.], -0.80)];
        let punkte = punkte.map(|(p, z)| (Pt::new(p[0], p[1]), z));
        p.book.site = crate::gelaende::Site::aus_hoehen(&punkte, "Synthetische Aufnahme").expect("Gelände");
        let ort = ausbau::Ort::Raum { punkt: Pt::new(2., 7.4) };
        ausbau::Auftrag::Anlegen { ebene: 1, typ: "DB-02".into(), ort, waende: Vec::new() }
            .ausfuehren(p)
            .expect("Abhängung");
        stuetze::Auftrag::Traeger {
            ebene: 1,
            typ: "T-STB30-50".into(),
            a: Pt::new(0.5, 1.7),
            b: Pt::new(3.5, 1.7),
            unter_decke: 0.,
        }
        .ausfuehren(p)
        .expect("Unterzug");
    }
    let (art, objekt, nr) = match ix {
        4 => (ausfuehrung::ansicht::NAME, "0", "AA-01"),
        5 => (ausfuehrung::ansicht::NAME, "1", "AA-01"),
        _ => (ausfuehrung::schnitt::NAME, "haupt", "AS-01"),
    };
    let blatt = Auftrag::Ausfuehrungsblatt { zeichnung: art.into(), gegenstand: objekt.into() };
    blatt.ausfuehren(p).expect(NAMEN[ix]);
    p.blatt_oeffnen(nr).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_ausfuehrungsschnitte_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.sheets.open, "{name}");
        }
    }
}
