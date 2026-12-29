//! PLN-17 · Bodenplan, Deckenplan, Dachaufsicht und Aufbauten im echten
//! Fenster. Boden und Decke zeigen das Erdgeschoss des Referenzwohnhauses mit
//! der Belegung aus `Test/PLN-17/Handrechnung.md`, das Flachdach stammt aus
//! dem Prüfbild von BIM-25.
use super::{flachdachbild, technikbild};
use crate::{
    app::Plan,
    ausbau::{
        verlegung::{Bodenablauf, Fuge, Fugenart, Muster},
        Auftrag, Ort, Verlegung,
    },
    ausfuehrung::{aufbauten, bodenplan, dachaufsicht, deckenplan},
    kern::{Item, Kind, Pt},
    referenzgebaeude::{ausfuehren, leer},
    referenzwohnhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 5] = [
    "Flaechenplan-Boden",
    "Flaechenplan-Decke",
    "Flaechenplan-Dachaufsicht",
    "Flaechenplan-Flachdach",
    "Flaechenplan-Aufbauten",
];

/// Erdgeschoss des Referenzwohnhauses.
pub(crate) const EG: usize = 1;
pub(crate) const NORDWEST: Pt = Pt { x: 3., y: 1.5 };
pub(crate) const NORDOST: Pt = Pt { x: 8., y: 1.5 };
pub(crate) const FLUR: Pt = Pt { x: 1., y: 5.4 };
pub(crate) const SUEDOST: Pt = Pt { x: 7., y: 7.5 };

/// Neubau ohne den späteren Umbau. Das Erdgeschoss ist offen.
pub(crate) fn wohnhaus() -> Result<Box<Plan>, String> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, GEBAEUDE.neubau)?;
    Ok(p)
}
/// Legt ein Bauteil im Raum an und liefert seine Nummer.
pub(crate) fn anlegen(p: &mut Plan, typ: &str, punkt: Pt) -> Result<u32, String> {
    Auftrag::Anlegen { ebene: EG, typ: typ.into(), ort: Ort::Raum { punkt }, waende: vec![] }.ausfuehren(p)?;
    p.book.ausbau.liste.keys().next_back().copied().ok_or_else(|| format!("{typ} fehlt."))
}
/// Fußboden im Raum Nordost: Feinsteinzeug mit Gefälle zu einem Ablauf.
pub(crate) fn mit_ablauf() -> Verlegung {
    Verlegung {
        richtung: Some(0.),
        muster: Some(Muster::Kreuzfuge),
        format: Some([0.6, 0.6]),
        gefaelle: Some(1.5),
        ablaeufe: vec![Bodenablauf { punkt: Pt::new(7.94, 1.78), name: String::new(), nennweite: Some(70) }],
        ..Default::default()
    }
}
/// Belegung des Erdgeschosses aus der Handrechnung. Südwest und Anbau bleiben
/// ohne Fußboden, der Parkettboden im Raum Südost gehört schon zum Haus.
/// Liefert die Nummern der Fußböden Nordwest, Nordost und Flur.
pub(crate) fn belegen(p: &mut Plan) -> Result<[u32; 3], String> {
    let suedost = p.book.ausbau.liste.keys().next().copied().ok_or("Der Parkettboden fehlt.")?;
    let nordwest = anlegen(p, "FB-01", NORDWEST)?;
    let nordost = anlegen(p, "FB-02", NORDOST)?;
    let flur = anlegen(p, "FB-02", FLUR)?;
    anlegen(p, "SL-01", SUEDOST)?;
    anlegen(p, "DB-04", NORDWEST)?;
    anlegen(p, "DB-02", NORDOST)?;
    anlegen(p, "DB-01", FLUR)?;
    let parkett = |grad: f64| Verlegung {
        richtung: Some(grad),
        muster: Some(Muster::Wild),
        format: Some([1.8, 0.18]),
        ..Default::default()
    };
    let fliesen = Verlegung {
        richtung: Some(0.),
        muster: Some(Muster::Kreuzfuge),
        format: Some([0.6, 0.6]),
        fugen: vec![Fuge { von: Pt::new(2.5, 3.62), bis: Pt::new(2.5, 5.84), art: Fugenart::Bewegung }],
        ..Default::default()
    };
    let liste = [(suedost, parkett(0.)), (nordwest, parkett(90.)), (nordost, mit_ablauf()), (flur, fliesen)];
    let liste = liste.map(|(ausbau, v)| Auftrag::Verlegen { ausbau, verlegung: Some(v) });
    Auftrag::ausfuehren_alle(&liste, p)?;
    Ok([nordwest, nordost, flur])
}
/// Leuchten und Luftöffnungen im Erdgeschoss, je Punkt eine Auslassmitte.
pub(crate) fn auslaesse(p: &mut Plan) -> Result<(), String> {
    let orte = [(Kind::Light, 6.94, 1.18), (Kind::Light, 8.94, 1.18), (Kind::Air, 7.94, 2.58), (Kind::Light, 2., 4.73), (Kind::Light, 8.5, 4.73)];
    let mut d = p.doc.clone();
    let mut id = d.items.iter().map(|i| i.id).max().unwrap_or(0);
    if let Some(h) = &p.book.house {
        for ix in 0..h.levels.len() {
            id = h.doc(&p.doc, ix).items.iter().map(|i| i.id).fold(id, u32::max);
        }
    }
    for (kind, x, y) in orte {
        id += 1;
        d.items.push(Item { id, kind, a: Pt::new(x, y), b: Pt::new(x, y), ..Default::default() });
    }
    p.try_commit_all(d, p.book.clone(), false)
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    if ix == 3 {
        flachdachbild::screen(p, 0);
    } else {
        p.show_reference(&GEBAEUDE, wohnhaus().expect(NAME));
        belegen(p).expect("Innenausbau");
        auslaesse(p).expect("Leuchten");
    }
    p.perspective = false;
    let eg = p.book.identity.part("storey", EG);
    let (art, objekt, nr) = match ix {
        0 => (&bodenplan::BLATTART, eg.as_str(), "BP-01"),
        1 => (&deckenplan::BLATTART, eg.as_str(), "DP-01"),
        4 => (&aufbauten::BLATTART, "", "AU-01"),
        _ => (&dachaufsicht::BLATTART, "", "DA-01"),
    };
    let blatt = crate::planbuch::Auftrag::Ausfuehrungsblatt { zeichnung: art.name.into(), gegenstand: objekt.into() };
    blatt.ausfuehren(p).expect(NAMEN[ix]);
    p.blatt_oeffnen(nr).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_flaechenplaene_laesst_sich_herstellen() {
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
