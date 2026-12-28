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
    detail::{material::System, Spec},
    ebenen,
    kern::{Doc, Item, Kind, Op, Pt},
    oeffnung,
    stapel::{self, Mode, Request},
    treppe::{self, Stair},
};
use eframe::egui::Context;

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzwohnhaus";
type R<T> = Result<T, String>;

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

/// Ein Bauabschnitt. Er besteht aus einer oder mehreren Fachoperationen, von
/// denen jede ein eigener Schritt im Verlauf ist.
pub(crate) struct Abschnitt {
    pub titel: &'static str,
    tun: fn(&mut Plan) -> R<()>,
}
const fn ab(titel: &'static str, tun: fn(&mut Plan) -> R<()>) -> Abschnitt {
    Abschnitt { titel, tun }
}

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

// ---- Kleine Helfer über den Fachoperationen ----

fn wand(p: &Plan, (a, b): (Pt, Pt)) -> R<u32> {
    let gleich = |u: Pt, v: Pt| u.dist(v) < 1e-6;
    p.doc
        .items
        .iter()
        .find(|w| w.kind == Kind::Wall && (gleich(w.a, a) && gleich(w.b, b) || gleich(w.a, b) && gleich(w.b, a)))
        .map(|w| w.id)
        .ok_or_else(|| format!("Wand von {:.2} | {:.2} nach {:.2} | {:.2} fehlt.", a.x, a.y, b.x, b.y))
}
fn alle(p: &Plan, achsen: &[(Pt, Pt)]) -> R<Vec<u32>> {
    achsen.iter().map(|w| wand(p, *w)).collect()
}
fn geschoss(p: &mut Plan, ix: usize) -> R<()> {
    if p.switch_floor(ix) {
        Ok(())
    } else {
        Err(p.notice.as_ref().map_or_else(|| "Geschoss fehlt.".into(), |n| n.0.clone()))
    }
}
/// Zeichnet Wände wie das Wandwerkzeug, alle in einem Schritt.
fn zeichnen(p: &mut Plan, hoehe: f64, waende: &[((Pt, Pt), f64)]) -> R<()> {
    let ops: Vec<Op> = waende
        .iter()
        .map(|&((a, b), thick)| Op::Add {
            item: Item { id: 0, kind: Kind::Wall, a, b, thick, height: hoehe, ..Item::default() },
        })
        .collect();
    let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    p.commit_drawing(d)
}
/// Setzt eine Öffnung mit der Mitte beim Punkt `ort` auf der Wandachse.
fn oeffnen(p: &mut Plan, achse: (Pt, Pt), ort: Pt, bauart: &str) -> R<()> {
    let id = wand(p, achse)?;
    oeffnen_in(p, id, ort, bauart)
}
fn oeffnen_in(p: &mut Plan, id: u32, ort: Pt, bauart: &str) -> R<()> {
    let w = p.doc.items.iter().find(|w| w.id == id).ok_or("Wand fehlt.")?;
    oeffnung::Auftrag::Setzen {
        wand: id,
        mitte: w.a.dist(ort),
        bauart: bauart.into(),
        breite: None,
        hoehe: None,
        bruestung: None,
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(p)
    .map(|_| ())
}
/// Tauscht die Öffnung bei `ort` gegen eine andere Bauart mit deren Maßen.
fn ersetzen(p: &mut Plan, achse: (Pt, Pt), ort: Pt, bauart: &str) -> R<()> {
    let host = wand(p, achse)?;
    let id = p
        .doc
        .items
        .iter()
        .find(|i| i.host == host && i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(ort) < 1e-3)
        .map(|i| i.id)
        .ok_or("Die Öffnung fehlt.")?;
    oeffnung::Auftrag::Entfernen { id }.ausfuehren(p)?;
    oeffnen(p, achse, ort, bauart)
}

// ---- Wandaufbauten in Millimetern von außen nach innen. ----

fn aussenwand(schichten: [f32; 4], stoff: System) -> Spec {
    let [aussen, daemmung, kern, innen] = schichten;
    let mut s = Spec::for_wall(schichten.iter().sum());
    (s.outside, s.insulation, s.core, s.inside) = (aussen, daemmung, kern, innen);
    // Fensterrahmen in der Dämmebene, 15 mm vor der Tragschicht.
    s.recess = (aussen + daemmung - 15.).min(s.total() - s.frame - 10.);
    s.wood = stoff == System::Clt;
    s.assign_material(stoff);
    s
}
fn innenwand(putz: f32, kern: f32) -> Spec {
    let mut s = Spec::default();
    s.set_partition(true);
    (s.outside, s.inside, s.core) = (putz, putz, kern);
    s
}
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

// ---- Aufbau und Einstieg ----

/// Führt Bauabschnitte aus. Bei einem Fehler nennt die Meldung den Abschnitt.
pub(crate) fn ausfuehren(p: &mut Plan, abschnitte: &[Abschnitt]) -> R<()> {
    for a in abschnitte {
        (a.tun)(p).map_err(|e| format!("{NAME} · {}: {e}", a.titel))?;
    }
    Ok(())
}
/// Leeres Blatt mit den üblichen Grundtypen, unabhängig von der offenen Datei.
pub(crate) fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.replace(Doc::default(), NAME);
    p.leer_typen();
    p
}
/// Baut die ganze Serie auf einem eigenen Blatt auf. Die offene Datei bleibt
/// dabei unberührt.
pub(crate) fn bauen() -> R<Box<Plan>> {
    let mut p = leer();
    ausfuehren(&mut p, &NEUBAU)?;
    ausfuehren(&mut p, &UMBAU)?;
    geschoss(&mut p, EG)?;
    Ok(p)
}
impl Plan {
    /// Zeigt die Serie. Der Verlauf bleibt erhalten, damit sich das Haus mit
    /// Strg+Z bis zum leeren Blatt zurückverfolgen lässt.
    pub(crate) fn show_reference_house(&mut self, mut q: Box<Plan>) {
        self.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), NAME);
        self.back = std::mem::take(&mut q.back);
        self.revision = std::mem::take(&mut q.revision);
        self.perspective = true;
        self.bau.gap = 0.;
        self.bau.cap = true;
        self.ng.stamps = true;
        self.ng.agenda = false;
        self.view.pitch = 0.42;
        self.view.yaw = 0.65;
        self.note(
            "Referenzwohnhaus · erfundenes Beispiel mit Neubau und Umbau. Strg+Z geht Schritt für Schritt bis zum leeren Blatt zurück.",
            false,
        );
    }
}
