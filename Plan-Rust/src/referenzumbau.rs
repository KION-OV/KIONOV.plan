//! BIM-31 · Referenzumbau. Ein erfundenes älteres Wohn- und Geschäftshaus,
//! das über vier Bauzustände umgenutzt, teilweise abgebrochen, erweitert und
//! im Dach ausgebaut wird. Es entsteht aus dem leeren Blatt nur über die
//! Fachoperationen, die auch Zeichenwerkzeuge und Agent senden. Entwurf und
//! Sollmaße stehen unter `Test/BIM-31`.
use crate::{
    app::Plan,
    ausbau,
    baukoerper::{
        dach::{daecher, innen, vorgabe, Aenderung, Dach, Dachtyp, Form, Kante},
        gruendung::serie::{Platte, Streifen},
        wandform::{Head, Profile},
    },
    detail::material::System,
    ebenen,
    kern::{Item, Kind, Op, Pt},
    oeffnung,
    platte::balken::Balkenlage,
    referenzgebaeude::*,
    treppe::{self, Stair},
};

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzumbau";
pub(crate) const GEBAEUDE: Gebaeude = Gebaeude {
    name: NAME,
    hinweis: "Umnutzung, Anbau und Dachausbau · mit Strg+Z bis zum leeren Blatt",
    neubau: &BESTAND,
    umbau: &UMBAU,
    start: EG,
};

const EG: usize = 0;
const OG: usize = 1;
const DG: usize = 2;

/// Lichte Höhe in Erdgeschoss, Obergeschoss und Anbau.
const LICHT: f64 = 3.24;
/// Lichte Höhe im Dachgeschoss bis zur Kehlbalkendecke.
const LICHT_DG: f64 = 2.5;
/// Mittlere Höhe des Kniestocks unter dem Dach.
const KNIESTOCK: f64 = 1.25;
/// Dachunterseite in der Außenflucht über dem Fußboden im Dachgeschoss.
const DACH_UNTEN: f64 = 1.;
const DICKE: f64 = 0.5;
const HALB: f64 = DICKE / 2.;

const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Achsen im Uhrzeigersinn: Nord, Ost, Süd, West.
const AUSSEN: [Achse; 4] =
    [(pt(0., 0.), pt(12., 0.)), (pt(12., 0.), pt(12., 10.)), (pt(12., 10.), pt(0., 10.)), (pt(0., 10.), pt(0., 0.))];
const NORD: Achse = AUSSEN[0];
const OST: Achse = AUSSEN[1];
const SUED: Achse = AUSSEN[2];
const WEST: Achse = AUSSEN[3];
/// Innenwände A (24 cm) und B, C, D (12 cm).
const A: Achse = (pt(0., 5.), pt(12., 5.));
const B: Achse = (pt(0., 2.6), pt(12., 2.6));
const C: Achse = (pt(6., 0.), pt(6., 2.6));
const D: Achse = (pt(8., 5.), pt(8., 10.));
/// Reste von Wand D nach dem Teilabbruch im Obergeschoss.
const D_RESTE: [Achse; 2] = [(pt(8., 5.), pt(8., 6.)), (pt(8., 8.5), pt(8., 10.))];
/// Giebelhälften im Dachgeschoss. Der First liegt über y 5,00.
const GIEBEL: [Achse; 4] = [WEST_NORD, WEST_SUED, OST_NORD, OST_SUED];
const WEST_NORD: Achse = (pt(0., 5.), pt(0., 0.));
const WEST_SUED: Achse = (pt(0., 10.), pt(0., 5.));
const OST_NORD: Achse = (pt(12., 0.), pt(12., 5.));
const OST_SUED: Achse = (pt(12., 5.), pt(12., 10.));
/// Anbau im Norden: West, Nord, Ost.
const ANBAU: [Achse; 3] =
    [(pt(1., 0.), pt(1., -4.)), (pt(1., -4.), pt(5.5, -4.)), (pt(5.5, -4.), pt(5.5, 0.))];
/// Neue Trennwand im Obergeschoss.
const E: Achse = (pt(8., 0.), pt(8., 2.6));
/// Neue Wände im Dachgeschoss. H folgt ab y 8,75 dem Dach.
const F: Achse = (pt(0., 5.5), pt(12., 5.5));
const G: Achse = (pt(0., 2.5), pt(12., 2.5));
const H: Achse = (pt(6., 5.5), pt(6., 8.75));
const H_SCHRAEGE: Achse = (pt(6., 8.75), pt(6., 10.));

/// Bauart mit eigenen Maßen: Breite, Höhe, Brüstung.
type Mass = [f64; 3];
const SCHAUFENSTER: Mass = [2.5, 2.2, 0.4];
const BUEROFENSTER: Mass = [2.5, 1.7, 0.9];
const LUKE: Mass = [0.6, 0.8, 0.9];

pub(crate) const BESTAND: [Abschnitt; 9] = [
    ab("Erdgeschoss", erdgeschoss),
    ab("Obergeschoss", obergeschoss),
    ab("Laden und Eingang", laden),
    ab("Fenster im Obergeschoss", fenster_obergeschoss),
    ab("Dachgeschoss", dachgeschoss),
    ab("Treppen", treppen),
    ab("Satteldach", satteldach),
    ab("Gründung", gruendung),
    ab("Bestand festhalten", bestand),
];
pub(crate) const UMBAU: [Abschnitt; 5] = [
    ab("Rückbau", rueckbau),
    ab("Büro im Erdgeschoss", buero),
    ab("Umbau im Obergeschoss", umbau_obergeschoss),
    ab("Anbau", anbau),
    ab("Dachausbau", dachausbau),
];

// ---- Zusätzliche Helfer über den Fachoperationen ----

/// Zeichnet Wände mit eigener Höhe in einem Schritt: Achse, Dicke, Höhe.
fn zeichnen_je_hoehe(p: &mut Plan, waende: &[(Achse, f64, f64)]) -> R<()> {
    let ops: Vec<Op> = waende
        .iter()
        .map(|&((a, b), thick, height)| Op::Add {
            item: Item { id: 0, kind: Kind::Wall, a, b, thick, height, ..Item::default() },
        })
        .collect();
    let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    p.commit_drawing(d)
}
/// Löscht Wände mit ihren Öffnungen in einem Schritt.
fn abbrechen(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    let ops: Vec<Op> = alle(p, achsen)?.into_iter().map(|id| Op::Delete { id }).collect();
    let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    p.commit_drawing(d)
}
/// Setzt eine Öffnung mit eigenen Maßen.
fn oeffnen_mit(p: &mut Plan, achse: Achse, ort: Pt, bauart: &str, [breite, hoehe, bruestung]: Mass) -> R<()> {
    let id = wand(p, achse)?;
    let w = p.doc.items.iter().find(|w| w.id == id).ok_or("Wand fehlt.")?;
    oeffnung::Auftrag::Setzen {
        wand: id,
        mitte: w.a.dist(ort),
        bauart: bauart.into(),
        breite: Some(breite),
        hoehe: Some(hoehe),
        bruestung: Some(bruestung),
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(p)
    .map(|_| ())
}
fn entfernen(p: &mut Plan, achse: Achse, ort: Pt) -> R<()> {
    let host = wand(p, achse)?;
    let id = p
        .doc
        .items
        .iter()
        .find(|i| i.host == host && i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(ort) < 1e-3)
        .map(|i| i.id)
        .ok_or("Die Öffnung fehlt.")?;
    oeffnung::Auftrag::Entfernen { id }.ausfuehren(p).map(|_| ())
}
/// Führt Wände im Dachgeschoss bis zur Unterseite des Satteldachs. Jede Wand
/// liegt unter genau einer Dachfläche.
fn ans_dach(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    for achse in achsen {
        let id = wand(p, *achse)?;
        let mitte = (achse.0 + achse.1) * 0.5;
        let dach = daecher(&p.book).iter().find(|d| d.form == Form::Sattel).ok_or("Das Satteldach fehlt.")?;
        let roof = p
            .book
            .volumes
            .bodies
            .iter()
            .find(|b| dach.flaechen.contains(&b.id) && innen(&b.ring, mitte))
            .map(|b| b.id.clone())
            .ok_or("Über der Wand liegt keine Dachfläche.")?;
        let form = Profile { head: Some(Head { roof, gap: 0. }), ..Default::default() };
        p.wandform_setzen(id, Some(form), false)?;
    }
    Ok(())
}
fn leichte_waende(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    let ids = alle(p, achsen)?;
    p.wandtyp_zuweisen("Innenwand leicht 12", &innenwand(10., 100.), &ids)
}

// ---- Bestand ----

fn erdgeschoss(p: &mut Plan) -> R<()> {
    zeichnen(p, LICHT, &AUSSEN.map(|w| (w, DICKE)))?;
    zeichnen(p, LICHT, &[(A, 0.24), (B, 0.12), (C, 0.12), (D, 0.12)])?;
    aussenwand_bestand(p, &AUSSEN)?;
    let ids = alle(p, &[A])?;
    p.wandtyp_zuweisen("Innenwand tragend 24", &innenwand(15., 210.), &ids)?;
    leichte_waende(p, &[B, C, D])?;
    // Diese Öffnungen hat auch das Obergeschoss.
    for (achse, x, y, bauart) in [
        (NORD, 3.5, 0., "fenster_dk"),
        (NORD, 9., 0., "fenster_dk"),
        (OST, 12., 3.7, "fenster_dk"),
        (SUED, 10., 10., "fenster_2"),
        (A, 1., 5., "tuer_innen"),
        (A, 9.5, 5., "tuer_innen"),
        (B, 4.5, 2.6, "tuer_innen"),
        (B, 10.5, 2.6, "tuer_innen"),
    ] {
        oeffnen(p, achse, pt(x, y), bauart)?;
    }
    Ok(())
}
fn aussenwand_bestand(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    let ids = alle(p, achsen)?;
    p.wandtyp_zuweisen("Bestand Vollziegel gedämmt 50", &aussenwand([20., 140., 320., 20.], System::Masonry), &ids)
}
/// Holzbalkendecke mit 25 cm Rohdicke. Die Balken spannen von Nord nach Süd.
fn holzbalkendecke(e: &mut ebenen::Edit) {
    let balken = Balkenlage { richtung: 90., beplankung: 0.025, ..Default::default() };
    e.thick = balken.dicke();
    e.holz = Some(balken);
}
fn geschoss_aendern(p: &mut Plan, aendern: impl FnOnce(&mut ebenen::Edit)) -> R<()> {
    let mut e = ebenen::Edit::from(p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?);
    aendern(&mut e);
    let v = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(v.doc, v.book, false)?;
    p.height = p.current_height();
    Ok(())
}
fn obergeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    geschoss_aendern(p, holzbalkendecke)
}
fn laden(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    oeffnen(p, WEST, pt(0., 3.7), "tuer_haus")?;
    for x in [1.7, 4.5] {
        oeffnen_mit(p, SUED, pt(x, 10.), "fenster_fest", SCHAUFENSTER)?;
    }
    oeffnen(p, SUED, pt(6.9, 10.), "tuer_2")?;
    oeffnen(p, D, pt(8., 6.), "tuer_innen")
}
fn fenster_obergeschoss(p: &mut Plan) -> R<()> {
    geschoss(p, OG)?;
    oeffnen(p, WEST, pt(0., 3.7), "fenster_dk")?;
    for x in [1.7, 4.5, 6.9] {
        oeffnen(p, SUED, pt(x, 10.), "fenster_2")?;
    }
    Ok(())
}
fn dachgeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(false))?;
    geschoss_aendern(p, |e| {
        e.height = LICHT_DG;
        e.roof = 0.2;
        e.cap = vec![pt(0.25, 1.5), pt(11.75, 1.5), pt(11.75, 8.5), pt(0.25, 8.5)];
    })?;
    let mut waende = vec![(NORD, DICKE, KNIESTOCK), (SUED, DICKE, KNIESTOCK)];
    waende.extend(GIEBEL.map(|w| (w, DICKE, LICHT_DG)));
    zeichnen_je_hoehe(p, &waende)?;
    aussenwand_bestand(p, &[NORD, SUED, WEST_NORD, WEST_SUED, OST_NORD, OST_SUED])?;
    for (achse, x) in [(WEST_NORD, 0.), (OST_NORD, 12.)] {
        oeffnen_mit(p, achse, pt(x, 4.), "fenster_dk", LUKE)?;
    }
    Ok(())
}
fn treppen(p: &mut Plan) -> R<()> {
    for lower in [EG, OG] {
        let treppe = Stair {
            lower,
            nr: 0, // BIM-27: einzige Treppe je Geschosspaar
            start: pt(2.2, 4.3),
            end: pt(7.33, 4.3),
            width: 1.,
            rises: 20,
            covered: 6,
            margin: 0.05,
            art: Default::default(),
        };
        treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p)?;
    }
    Ok(())
}
fn satteldach(p: &mut Plan) -> R<()> {
    geschoss(p, DG)?;
    let mut v = vorgabe(p, Form::Sattel);
    v.typ = "ziegel-sparren-200".into();
    v.neigung = 45.;
    v.ueberstand = 0.5;
    v.traufe = DACH_UNTEN + Dach::aufbauhoehe(Dachtyp::finden(&v.typ).ok_or("Der Dachtyp fehlt.")?, v.neigung);
    let (x, y) = (12. + HALB, 10. + HALB);
    p.dach_aus_umriss(vec![pt(-HALB, -HALB), pt(x, -HALB), pt(x, y), pt(-HALB, y)], &v)?;
    ans_dach(p, &[NORD, SUED])?;
    ans_dach(p, &GIEBEL)
}
/// Halbe Breite eines Streifenfundaments. Die Streifen stoßen stumpf an.
const STREIFEN: f64 = 0.325;
fn gruendung(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    let ids = alle(p, &AUSSEN)?;
    let streifen: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(i, &wand)| {
            let s = if i % 2 == 0 { -STREIFEN } else { STREIFEN };
            Streifen { wand, anfang: s, ende: s }
        })
        .collect();
    p.gruendung_anlegen(EG, None, &streifen)
}
fn bestand(p: &mut Plan) -> R<()> {
    p.umbau_bestand("Bestand")?;
    p.umbau_stand(true, "Bestand").map(|_| ())
}

// ---- Umbau ----

fn rueckbau(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    abbrechen(p, &[D])?;
    geschoss(p, OG)?;
    let d = wand(p, D)?;
    p.umbau_teilabbruch(d, 1., 3.5)?;
    p.umbau_stand(false, "Rückbau").map(|_| ())
}
fn buero(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    for x in [1.7, 4.5] {
        entfernen(p, SUED, pt(x, 10.))?;
        oeffnen_mit(p, SUED, pt(x, 10.), "fenster_fest", BUEROFENSTER)?;
    }
    ersetzen(p, SUED, pt(6.9, 10.), "tuer_2")?;
    ersetzen(p, WEST, pt(0., 3.7), "tuer_haus")?;
    let ort = ausbau::Ort::Raum { punkt: pt(6., 7.5) };
    ausbau::Auftrag::Anlegen { ebene: EG, typ: "FB-01".into(), ort, waende: vec![] }
        .ausfuehren(p)
        .map(|_| ())
}
fn umbau_obergeschoss(p: &mut Plan) -> R<()> {
    geschoss(p, OG)?;
    abbrechen(p, &D_RESTE)?;
    for x in [1.7, 4.5, 6.9, 10.] {
        ersetzen(p, SUED, pt(x, 10.), "fenster_2")?;
    }
    zeichnen(p, LICHT, &[(E, 0.12)])?;
    leichte_waende(p, &[E])?;
    oeffnen(p, E, pt(8., 1.4), "tuer_innen")
}
/// Umriss des Anbaus ab der Außenkante des Hauses.
fn anbau_umriss() -> Vec<Pt> {
    vec![pt(0.85, -4.15), pt(5.65, -4.15), pt(5.65, -HALB), pt(0.85, -HALB)]
}
fn anbau(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    zeichnen(p, LICHT, &ANBAU.map(|w| (w, 0.30)))?;
    let ids = alle(p, &ANBAU)?;
    p.wandtyp_zuweisen("Anbau außen Brettsperrholz 30", &aussenwand([20., 160., 100., 20.], System::Clt), &ids)?;
    ersetzen(p, NORD, pt(3.5, 0.), "tuer_2")?;
    oeffnen(p, ANBAU[1], pt(3.25, -4.), "hebeschiebe")?;
    oeffnen(p, ANBAU[2], pt(5.5, -2.), "fenster_2")?;
    let mut v = vorgabe(p, Form::Flach);
    v.typ = "gruendach-extensiv".into();
    v.ueberstand = 0.;
    v.traufe = p.dach_auflage(EG, Dachtyp::finden(&v.typ).ok_or("Der Dachtyp fehlt.")?, v.anfangsneigung());
    let mut d = Dach::neu(&p.book, EG, anbau_umriss(), &v)?;
    // Das Gefälle führt vom Haus weg nach Norden.
    for t in &mut d.teile {
        let n = t.ring.len();
        for i in 0..n {
            let y = (t.ring[i].y + t.ring[(i + 1) % n].y) * 0.5;
            t.kanten[i] = if (y + 4.15).abs() < 1e-6 { Kante::Traufe } else { Kante::Giebel };
        }
    }
    p.dach_setzen(Aenderung::Neu(d))?;
    // Unterkante wie die Bodenplatte des Hauses. Die seitlichen Streifen
    // beginnen am Rand des Hausfundaments.
    let platte = Platte { umriss: anbau_umriss(), dicke: 0.22, oberkante: -0.11 };
    p.gruendung_anlegen(
        EG,
        Some(platte),
        &[
            Streifen { wand: ids[0], anfang: STREIFEN, ende: STREIFEN },
            Streifen { wand: ids[1], anfang: -STREIFEN, ende: -STREIFEN },
            Streifen { wand: ids[2], anfang: STREIFEN, ende: STREIFEN },
        ],
    )?;
    p.umbau_stand(false, "Umnutzung und Anbau").map(|_| ())
}
fn dachausbau(p: &mut Plan) -> R<()> {
    geschoss(p, DG)?;
    for (nord, sued, x) in [(WEST_NORD, WEST_SUED, 0.), (OST_NORD, OST_SUED, 12.)] {
        ersetzen(p, nord, pt(x, 4.), "fenster_dk")?;
        oeffnen(p, sued, pt(x, 7.), "fenster_2")?;
    }
    // Das Stück unter der Schräge bekommt seine mittlere Höhe.
    let schraege = (LICHT_DG + KNIESTOCK) / 2.;
    zeichnen_je_hoehe(p, &[(F, 0.12, LICHT_DG), (G, 0.12, LICHT_DG), (H, 0.12, LICHT_DG), (H_SCHRAEGE, 0.12, schraege)])?;
    leichte_waende(p, &[F, G, H, H_SCHRAEGE])?;
    ans_dach(p, &[H_SCHRAEGE])?;
    oeffnen(p, F, pt(3., 5.5), "tuer_innen")?;
    oeffnen(p, F, pt(9., 5.5), "tuer_innen")?;
    oeffnen(p, G, pt(10., 2.5), "tuer_innen")?;
    p.umbau_stand(false, "Dachausbau").map(|_| ())
}
