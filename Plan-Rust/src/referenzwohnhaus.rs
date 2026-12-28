//! BIM-20 · Referenzwohnhaus. Ein erfundenes Haus mit Keller, zwei
//! Wohngeschossen, Satteldach, Anbau und gemischten Baustoffen, dazu ein
//! Umbau mit Bestand, Rückbau und Neubau. Es entsteht aus dem leeren Blatt
//! nur über die Fachoperationen, die auch Zeichenwerkzeuge und Agent senden.
//! Entwurf und Sollmaße stehen unter `Test/BIM-20`. Mit dem Referenzhaus der
//! Tragwerkstests hat dieses Gebäude nichts zu tun.
use crate::{
    app::Plan,
    ausbau,
    baukoerper::{
        dach::{vorgabe, Aenderung, Dach, Dachtyp, Form, Kante},
        gruendung::serie::{Platte, Streifen},
    },
    detail::material::System,
    ebenen,
    kern::Pt,
    referenzgebaeude::*,
    stapel::{self, Mode, Request},
    treppe::{self, Stair},
};

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzwohnhaus";
pub(crate) const GEBAEUDE: Gebaeude = Gebaeude {
    name: NAME,
    hinweis: "Neubau und Umbau · mit Strg+Z bis zum leeren Blatt",
    neubau: &NEUBAU,
    umbau: &UMBAU,
    start: EG,
};

const UG: usize = 0;
const EG: usize = 1;
const OG: usize = 2;

/// Achsen des Haupthauses im Uhrzeigersinn: Nord, Ost, Süd, West.
const AUSSEN: [(Pt, Pt); 4] = [
    (Pt { x: 0., y: 0. }, Pt { x: 10., y: 0. }),
    (Pt { x: 10., y: 0. }, Pt { x: 10., y: 9. }),
    (Pt { x: 10., y: 9. }, Pt { x: 0., y: 9. }),
    (Pt { x: 0., y: 9. }, Pt { x: 0., y: 0. }),
];
const NORD: (Pt, Pt) = AUSSEN[0];
const OST: (Pt, Pt) = AUSSEN[1];
const SUED: (Pt, Pt) = AUSSEN[2];
const WEST: (Pt, Pt) = AUSSEN[3];
/// Innenwände A (24 cm) und B, C, D (12 cm).
const A: (Pt, Pt) = (Pt { x: 0., y: 3.5 }, Pt { x: 10., y: 3.5 });
const B: (Pt, Pt) = (Pt { x: 0., y: 5.9 }, Pt { x: 10., y: 5.9 });
const C: (Pt, Pt) = (Pt { x: 6., y: 0. }, Pt { x: 6., y: 3.5 });
const D: (Pt, Pt) = (Pt { x: 4., y: 5.9 }, Pt { x: 4., y: 9. });
/// Anbau im Osten: Nord, Ost, Süd.
const ANBAU: [(Pt, Pt); 3] = [
    (Pt { x: 10., y: 4.5 }, Pt { x: 14., y: 4.5 }),
    (Pt { x: 14., y: 4.5 }, Pt { x: 14., y: 8.5 }),
    (Pt { x: 14., y: 8.5 }, Pt { x: 10., y: 8.5 }),
];
/// Neue Trennwand im Obergeschoss.
const TRENNWAND: (Pt, Pt) = (Pt { x: 3., y: 0. }, Pt { x: 3., y: 3.5 });

pub(crate) const NEUBAU: [Abschnitt; 9] = [
    ab("Erdgeschoss", erdgeschoss),
    ab("Öffnungen im Erdgeschoss", oeffnungen),
    ab("Obergeschoss", obergeschoss),
    ab("Keller", keller),
    ab("Treppen", treppen),
    ab("Anbau", anbau),
    ab("Dächer", daecher),
    ab("Gründung", gruendung),
    ab("Innenausbau", innenausbau),
];
pub(crate) const UMBAU: [Abschnitt; 3] = [
    ab("Bestand", bestand),
    ab("Umbau im Erdgeschoss", umbau_erdgeschoss),
    ab("Umbau im Obergeschoss", umbau_obergeschoss),
];

fn innenwaende(p: &mut Plan, tragend: &[(Pt, Pt)], leicht: &[(Pt, Pt)]) -> R<()> {
    if !tragend.is_empty() {
        let ids = alle(p, tragend)?;
        p.wandtyp_zuweisen("Innenwand tragend 24", &innenwand(15., 210.), &ids)?;
    }
    let ids = alle(p, leicht)?;
    p.wandtyp_zuweisen("Innenwand leicht 12", &innenwand(10., 100.), &ids)
}

// ---- Neubau ----

fn erdgeschoss(p: &mut Plan) -> R<()> {
    zeichnen(p, 2.73, &AUSSEN.map(|w| (w, 0.36)))?;
    zeichnen(p, 2.73, &[(A, 0.24), (B, 0.12), (C, 0.12), (D, 0.12)])?;
    let ids = alle(p, &AUSSEN)?;
    p.wandtyp_zuweisen("EG außen Mauerwerk 36", &aussenwand([15., 90., 240., 15.], System::Masonry), &ids)?;
    innenwaende(p, &[A], &[B, C, D])
}
fn oeffnungen(p: &mut Plan) -> R<()> {
    for (achse, x, y, bauart) in [
        (NORD, 1.8, 0., "fenster_2"),
        (NORD, 4.3, 0., "fenster_2"),
        (NORD, 8., 0., "fenster_2"),
        (OST, 10., 1.8, "fenster_dk"),
        (SUED, 7., 9., "hebeschiebe"),
        (SUED, 2., 9., "fenster_2"),
        (WEST, 0., 7.4, "fenster_dk"),
        (WEST, 0., 4.9, "tuer_haus"),
        (WEST, 0., 1.8, "fenster_dk"),
        (A, 1.5, 3.5, "tuer_innen"),
        (A, 8.8, 3.5, "tuer_innen"),
        (B, 2., 5.9, "tuer_innen"),
        (B, 8.9, 5.9, "tuer_innen"),
    ] {
        oeffnen(p, achse, Pt::new(x, y), bauart)?;
    }
    Ok(())
}
fn obergeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    let mut e = ebenen::Edit::from(p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?);
    e.height = 2.5;
    let v = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(v.doc, v.book, false)?;
    p.height = p.current_height();
    ersetzen(p, WEST, Pt::new(0., 4.9), "fenster_dk")?;
    ersetzen(p, SUED, Pt::new(7., 9.), "fenster_3")?;
    let ids = alle(p, &AUSSEN)?;
    p.wandtyp_zuweisen("OG außen Brettsperrholz 36", &aussenwand([20., 200., 120., 20.], System::Clt), &ids)
}
fn keller(p: &mut Plan) -> R<()> {
    let r = Request { mode: Mode::Insert, source: 0, destination: 0, name: "Keller".into(), clear: 2.73 };
    let v = stapel::prepare(p.doc.clone(), p.book.clone(), &r)?;
    p.finish_stack(v)?;
    geschoss(p, UG)?;
    zeichnen(p, 2.73, &AUSSEN.map(|w| (w, 0.36)))?;
    zeichnen(p, 2.73, &[(A, 0.24), (B, 0.12)])?;
    let ids = alle(p, &AUSSEN)?;
    p.wandtyp_zuweisen("Keller außen Stahlbeton 36", &aussenwand([10., 100., 240., 10.], System::Reinforced), &ids)?;
    innenwaende(p, &[A], &[B])?;
    oeffnen(p, A, Pt::new(1.5, 3.5), "tuer_innen")?;
    oeffnen(p, B, Pt::new(2., 5.9), "tuer_innen")
}
fn treppen(p: &mut Plan) -> R<()> {
    for lower in [UG, EG] {
        let treppe = Stair {
            lower,
            nr: 0, // BIM-27: einzige Treppe je Geschosspaar
            start: Pt::new(3.5, 4.2),
            end: Pt::new(7.82, 4.2),
            width: 1.,
            rises: 17,
            covered: 3,
            margin: 0.05,
            art: Default::default(),
        };
        treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p)?;
    }
    Ok(())
}
fn anbau(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    zeichnen(p, 2.73, &ANBAU.map(|w| (w, 0.30)))?;
    let ids = alle(p, &ANBAU)?;
    p.wandtyp_zuweisen("Anbau außen Brettsperrholz 30", &aussenwand([20., 160., 100., 20.], System::Clt), &ids)?;
    oeffnen(p, OST, Pt::new(10., 7.), "tuer_2")?;
    oeffnen(p, ANBAU[1], Pt::new(14., 6.5), "fenster_3")?;
    oeffnen(p, ANBAU[2], Pt::new(12., 8.5), "fenstertuer")
}
/// Umriss des Anbaus ab der Außenkante des Haupthauses.
fn anbau_umriss() -> Vec<Pt> {
    vec![Pt::new(10.18, 4.35), Pt::new(14.15, 4.35), Pt::new(14.15, 8.65), Pt::new(10.18, 8.65)]
}
fn daecher(p: &mut Plan) -> R<()> {
    geschoss(p, OG)?;
    let v = vorgabe(p, Form::Sattel);
    p.dach_aus_gebaeude(Pt::new(5., 2.), &v)?;
    geschoss(p, EG)?;
    let mut v = vorgabe(p, Form::Pult);
    v.typ = "blech-sparren-240".into();
    v.neigung = 10.;
    v.ueberstand = 0.;
    v.traufe = p.dach_auflage(EG, Dachtyp::finden(&v.typ).ok_or("Der Dachtyp fehlt.")?, v.neigung);
    let mut d = Dach::neu(&p.book, EG, anbau_umriss(), &v)?;
    // Die Traufe liegt im Osten, der Pultfirst an der Hauswand.
    for t in &mut d.teile {
        let n = t.ring.len();
        for i in 0..n {
            let x = (t.ring[i].x + t.ring[(i + 1) % n].x) * 0.5;
            t.kanten[i] = if (x - 14.15).abs() < 1e-6 {
                Kante::Traufe
            } else if (x - 10.18).abs() < 1e-6 {
                Kante::Pultfirst
            } else {
                Kante::Giebel
            };
        }
    }
    p.dach_setzen(Aenderung::Neu(d)).map(|_| ())
}
fn gruendung(p: &mut Plan) -> R<()> {
    // Halbe Streifenbreite: Die Streifen stoßen an den Ecken stumpf an.
    const HALB: f64 = 0.325;
    geschoss(p, UG)?;
    let ids = alle(p, &AUSSEN)?;
    let streifen: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(i, &wand)| {
            let s = if i % 2 == 0 { -HALB } else { HALB };
            Streifen { wand, anfang: s, ende: s }
        })
        .collect();
    p.gruendung_anlegen(UG, None, &streifen)?;
    geschoss(p, EG)?;
    let ids = alle(p, &ANBAU)?;
    let platte = Platte { umriss: anbau_umriss(), dicke: 0.25, oberkante: -0.11 };
    p.gruendung_anlegen(
        EG,
        Some(platte),
        &[
            Streifen { wand: ids[0], anfang: 0.18, ende: HALB },
            Streifen { wand: ids[1], anfang: -HALB, ende: -HALB },
            Streifen { wand: ids[2], anfang: HALB, ende: 0.18 },
        ],
    )
}
fn innenausbau(p: &mut Plan) -> R<()> {
    let ort = ausbau::Ort::Raum { punkt: Pt::new(7., 7.5) };
    ausbau::Auftrag::Anlegen { ebene: EG, typ: "FB-01".into(), ort, waende: vec![] }
        .ausfuehren(p)
        .map(|_| ())
}

// ---- Umbau ----

fn bestand(p: &mut Plan) -> R<()> {
    p.umbau_bestand("Bestand")?;
    p.umbau_stand(true, "Bestand").map(|_| ())
}
fn umbau_erdgeschoss(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    let b = wand(p, B)?;
    p.umbau_teilabbruch(b, 5., 8.)
}
fn umbau_obergeschoss(p: &mut Plan) -> R<()> {
    geschoss(p, OG)?;
    let hoehe = p.current_height();
    zeichnen(p, hoehe, &[(TRENNWAND, 0.12)])?;
    innenwaende(p, &[], &[TRENNWAND])?;
    oeffnen(p, TRENNWAND, Pt::new(3., 1.7), "tuer_innen")?;
    oeffnen(p, OST, Pt::new(10., 7.4), "fenster_dk")?;
    p.umbau_stand(false, "Umbau").map(|_| ())
}
