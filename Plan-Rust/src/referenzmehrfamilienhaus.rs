//! BIM-30 · Referenzmehrfamilienhaus. Ein erfundenes Haus mit neun Wohnungen
//! in drei Geschossen über einem Keller, mit Treppenraum, Aufzug, Balkonen und
//! Satteldach. Es entsteht aus dem leeren Blatt nur über die Fachoperationen,
//! die auch Zeichenwerkzeuge und KI-Agent senden. Entwurf, Sollmaße und offene
//! Punkte stehen unter `Test/BIM-30`. Schallschutz, Brandschutz und
//! Barrierefreiheit sind Angaben ohne Nachweis.
use crate::{
    app::Plan,
    ausgabe::Meta,
    barrierefrei,
    baukoerper::{
        dach::{self, vorgabe, Ablauf, Aenderung, Dach, Form, Kante},
        gruendung::serie::Streifen,
    },
    balkon::{self, Entwaesserung, Gefaelle, Gelaender, Lage, Lagerung, Lasten, Wasserweg},
    brandschutz,
    dacheinbau::{self, Einbau},
    detail::{material::System, Spec},
    erschliessung::{self, Aufzug, Schachtangabe},
    kern::{Op, Pt},
    oeffnung::{
        self,
        reihe::{Abschnitt as Reihenabschnitt, Reihe},
    },
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::*,
    regenwasser::{Bauform, Rinnenmass, Rohrmass},
    solar::{self, Beleg},
    stapel::{self, Mode, Request},
    treppe::{self, form, Stair},
};

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzmehrfamilienhaus";
pub(crate) const GEBAEUDE: Gebaeude = Gebaeude {
    name: NAME,
    hinweis: "Neun Wohnungen, Aufzug, Satteldach · mit Strg+Z bis zum leeren Blatt",
    neubau: &NEUBAU,
    umbau: &[],
    start: EG,
};

const KG: usize = 0;
const EG: usize = 1;
const OG1: usize = 2;
const OG2: usize = 3;
/// Lichte Höhe aller Geschosse.
const LICHT: f64 = 2.73;

const fn w(ax: f64, ay: f64, bx: f64, by: f64) -> Achse {
    (Pt { x: ax, y: ay }, Pt { x: bx, y: by })
}

/// Außenwände im Uhrzeigersinn: Nord, Ost, Süd, West.
const AUSSEN: [Achse; 4] = [w(0., 0., 21., 0.), w(21., 0., 21., 12.), w(21., 12., 0., 12.), w(0., 12., 0., 0.)];
const NORD: Achse = AUSSEN[0];
const OST: Achse = AUSSEN[1];
const SUED: Achse = AUSSEN[2];
const WEST: Achse = AUSSEN[3];
/// Treppenraum: Westwand, Ostwand, Südwand.
const TREPPENRAUM: [Achse; 3] = [w(8.5, 0., 8.5, 6.), w(14., 0., 14., 6.), w(8.5, 6., 14., 6.)];
/// Aufzugsschacht unter der Südwand des Treppenraums.
const SCHACHT: [Achse; 2] = [w(10.5, 6., 10.5, 8.2), w(8.5, 8.2, 10.5, 8.2)];
/// Trennwände der mittleren Wohnung nach Westen und Osten.
const TRENNWAND: [Achse; 2] = [w(8.5, 6., 8.5, 12.), w(14., 6., 14., 12.)];

/// Flurwände, in allen Geschossen gleich: West Nord, West Süd, Ost Nord, Ost Süd.
const FLUR: [Achse; 4] = [w(0., 4.2, 8.5, 4.2), w(0., 6., 8.5, 6.), w(14., 4.2, 21., 4.2), w(14., 6., 21., 6.)];
/// Weitere Innenwände der Wohnung West. Die letzte trennt „Wohnen“ und „Kind 2“.
const W_WEST: [Achse; 4] = [w(3.6, 0., 3.6, 4.2), w(6.2, 0., 6.2, 4.2), w(2.2, 4.2, 2.2, 6.), w(5.2, 6., 5.2, 12.)];
const W_MITTE: [Achse; 2] = [w(10.5, 8.2, 14., 8.2), w(11.9, 6., 11.9, 8.2)];
const W_OST: Achse = w(19.6, 4.2, 19.6, 6.);
/// Nur in den Obergeschossen: Bad, Kind.
const W_OST_OG: [Achse; 2] = [w(16.4, 0., 16.4, 4.2), w(18.2, 6., 18.2, 12.)];
/// Nur in der barrierefrei geplanten Wohnung im Erdgeschoss.
const W_OST_EG: Achse = w(17., 0., 17., 4.2);
/// Trennwände der Abstellräume im Keller.
const ZELLEN: [Achse; 7] = [
    w(1.7, 6., 1.7, 12.),
    w(3.4, 6., 3.4, 12.),
    w(5.1, 6., 5.1, 12.),
    w(6.8, 6., 6.8, 12.),
    w(15.75, 6., 15.75, 12.),
    w(17.5, 6., 17.5, 12.),
    w(19.25, 6., 19.25, 12.),
];

pub(crate) const NEUBAU: [Abschnitt; 12] = [
    ab("Erdgeschoss", erdgeschoss),
    ab("Öffnungen", oeffnungen),
    ab("1. Obergeschoss", obergeschoss_1),
    ab("2. Obergeschoss", obergeschoss_2),
    ab("Keller", keller),
    ab("Barrierefrei geplante Wohnung", barrierefreie_wohnung),
    ab("Treppen und Aufzug", treppen),
    ab("Balkone und Terrassen", balkone),
    ab("Dach", dachbau),
    ab("Gründung", gruendung),
    ab("Räume", raeume),
    ab("Angaben und Planformat", angaben),
];

// ---- Wände ----

fn leicht(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    let ids = alle(p, achsen)?;
    // „Innenwand 12“ heißt schon der Grundtyp des leeren Blatts, der keine
    // Schichten führt. Ein gleicher Name würde ihn ohne Aufbau übernehmen.
    p.wandtyp_zuweisen("Innenwand leicht 12", &innenwand(10., 100.), &ids)
}
/// Treppenraum, Schacht und Wohnungstrennwände, alle 24 cm.
fn kernwaende(p: &mut Plan) -> R<()> {
    let mut beton: Spec = innenwand(15., 210.);
    beton.assign_material(System::Reinforced);
    let ids = alle(p, &[&TREPPENRAUM[..], &SCHACHT].concat())?;
    p.wandtyp_zuweisen("Treppenraum und Schacht Stahlbeton 24", &beton, &ids)?;
    let ids = alle(p, &TRENNWAND)?;
    p.wandtyp_zuweisen("Wohnungstrennwand Mauerwerk 24", &innenwand(15., 210.), &ids)
}
/// Außenwände, Kernwände und die genannten leichten Wände in einem Schritt.
fn grundriss(p: &mut Plan, innen: &[Achse]) -> R<()> {
    let mut alle: Vec<(Achse, f64)> = AUSSEN.map(|a| (a, 0.40)).to_vec();
    alle.extend(TREPPENRAUM.iter().chain(&SCHACHT).chain(&TRENNWAND).map(|a| (*a, 0.24)));
    alle.extend(innen.iter().map(|a| (*a, 0.12)));
    zeichnen(p, LICHT, &alle)
}
fn erdgeschoss(p: &mut Plan) -> R<()> {
    let innen = [&FLUR[..], &W_WEST, &W_MITTE, &[W_OST]].concat();
    grundriss(p, &innen)?;
    let ids = alle(p, &AUSSEN)?;
    let spec = aussenwand([15., 130., 240., 15.], System::Masonry);
    p.wandtyp_zuweisen("Außenwand Mauerwerk 40", &spec, &ids)?;
    kernwaende(p)?;
    leicht(p, &innen)
}

// ---- Öffnungen ----

/// Breite und Höhe, wenn sie von der Bauart abweichen.
type Mass = Option<(f64, f64)>;
const WOHNUNGSTUER: Mass = Some((1.01, 2.135));
const AUFZUGSTUER: Mass = Some((0.90, 2.10));

/// Einzelne Öffnungen gleicher Bauart in einem Schritt. Jede Lage nennt die
/// Mitte auf der Wandachse.
fn setzen(p: &mut Plan, bauart: &str, mass: Mass, lagen: &[(Achse, f64, f64)]) -> R<()> {
    let abschnitte = lagen
        .iter()
        .map(|&(achse, x, y)| {
            let wand = wand(p, achse)?;
            let a = p.doc.items.iter().find(|i| i.id == wand).ok_or("Die Wand fehlt.")?.a;
            Ok(Reihenabschnitt { wand, erste: a.dist(Pt::new(x, y)), abstand: 0., anzahl: 1 })
        })
        .collect::<R<Vec<_>>>()?;
    reihe(p, bauart, mass, abschnitte)
}
fn reihe(p: &mut Plan, bauart: &str, mass: Mass, abschnitte: Vec<Reihenabschnitt>) -> R<()> {
    Reihe {
        bauart: Some(bauart.into()),
        breite: mass.map(|m| m.0),
        hoehe: mass.map(|m| m.1),
        abschnitte,
        ..Default::default()
    }
    .ausfuehren(p)
    .map(|_| ())
}
/// Alles, was in den drei Wohngeschossen gleich ist.
fn oeffnungen(p: &mut Plan) -> R<()> {
    setzen(
        p,
        "fenster_2",
        None,
        &[
            (NORD, 1.9, 0.),
            (NORD, 4.9, 0.),
            (NORD, 18.7, 0.),
            (WEST, 0., 9.),
            (OST, 21., 9.),
            (SUED, 6.9, 12.),
            (SUED, 12.3, 12.),
            (SUED, 19.5, 12.),
        ],
    )?;
    setzen(p, "fenster_dk", None, &[(NORD, 7.3, 0.), (NORD, 15.2, 0.)])?;
    setzen(p, "hebeschiebe", None, &[(SUED, 3., 12.), (SUED, 16.1, 12.)])?;
    setzen(p, "fenstertuer", None, &[(SUED, 10.2, 12.)])?;
    setzen(p, "tuer_innen", WOHNUNGSTUER, &tueren_treppenraum())?;
    setzen(p, "tuer_schiebe", AUFZUGSTUER, &[(TREPPENRAUM[2], 9.5, 6.)])?;
    setzen(
        p,
        "tuer_innen",
        None,
        &[
            (FLUR[0], 2.9, 4.2),
            (FLUR[0], 4.9, 4.2),
            (FLUR[0], 7.3, 4.2),
            (FLUR[1], 3.7, 6.),
            (FLUR[1], 6.9, 6.),
            (W_WEST[2], 2.2, 5.1),
            (W_MITTE[1], 11.9, 7.1),
            (W_MITTE[0], 11.25, 8.2),
        ],
    )
}
/// Türen vom Treppenraum nach Westen, Osten und Süden.
fn tueren_treppenraum() -> [(Achse, f64, f64); 3] {
    [(TREPPENRAUM[0], 8.5, 5.1), (TREPPENRAUM[1], 14., 5.1), (TREPPENRAUM[2], 11.25, 6.)]
}

// ---- Weitere Geschosse ----

fn obergeschoss_1(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    zeichnen(p, LICHT, &W_OST_OG.map(|a| (a, 0.12)))?;
    leicht(p, &W_OST_OG)?;
    setzen(
        p,
        "tuer_innen",
        None,
        &[(FLUR[2], 15.2, 4.2), (FLUR[2], 17.6, 4.2), (FLUR[3], 16.1, 6.), (FLUR[3], 18.9, 6.), (W_OST, 19.6, 5.1)],
    )?;
    setzen(p, "fenster_2", None, &[(NORD, 12.6, 0.)])
}
/// Wohnung 2.1 hat einen großen Wohnraum statt „Wohnen“ und „Kind 2“.
fn obergeschoss_2(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    let host = wand(p, FLUR[1])?;
    let id = p
        .doc
        .items
        .iter()
        .find(|i| i.host == host && i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(Pt::new(6.9, 6.)) < 1e-3)
        .map(|i| i.id)
        .ok_or("Die Tür zu „Kind 2“ fehlt.")?;
    oeffnung::Auftrag::Entfernen { id }.ausfuehren(p)?;
    let id = wand(p, W_WEST[3])?;
    let d = crate::anschluss::apply(&p.doc, &[Op::Delete { id }], p.linked)?;
    p.commit_drawing(d)
}
fn keller(p: &mut Plan) -> R<()> {
    let r = Request { mode: Mode::Insert, source: 0, destination: 0, name: "Keller".into(), clear: LICHT };
    let v = stapel::prepare(p.doc.clone(), p.book.clone(), &r)?;
    p.finish_stack(v)?;
    geschoss(p, KG)?;
    let innen = [&FLUR[..], &ZELLEN].concat();
    grundriss(p, &innen)?;
    let ids = alle(p, &AUSSEN)?;
    let spec = aussenwand([10., 140., 240., 10.], System::Reinforced);
    p.wandtyp_zuweisen("Kellerwand Stahlbeton 40", &spec, &ids)?;
    kernwaende(p)?;
    leicht(p, &innen)?;
    let [a, b, c] = tueren_treppenraum();
    setzen(p, "tuer_innen", WOHNUNGSTUER, &[a, b, c, (FLUR[2], 16., 4.2)])?;
    setzen(p, "tuer_2", None, &[(FLUR[0], 7., 4.2)])?;
    setzen(p, "tuer_schiebe", AUFZUGSTUER, &[(TREPPENRAUM[2], 9.5, 6.)])?;
    // Je Abstellraum eine Tür in der Mitte.
    let [west, ost] = [wand(p, FLUR[1])?, wand(p, FLUR[3])?];
    reihe(
        p,
        "tuer_innen",
        None,
        vec![
            Reihenabschnitt { wand: west, erste: 0.85, abstand: 1.7, anzahl: 5 },
            Reihenabschnitt { wand: ost, erste: 0.875, abstand: 1.75, anzahl: 4 },
        ],
    )
}
fn barrierefreie_wohnung(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    zeichnen(p, LICHT, &[(W_OST_EG, 0.12)])?;
    leicht(p, &[W_OST_EG])?;
    setzen(
        p,
        "tuer_innen",
        WOHNUNGSTUER,
        &[(FLUR[2], 15.5, 4.2), (FLUR[2], 18.2, 4.2), (FLUR[3], 16.1, 6.), (W_OST, 19.6, 5.1)],
    )?;
    setzen(p, "tuer_haus", None, &[(NORD, 12.6, 0.)])
}

// ---- Treppen und Aufzug ----

/// Podesttreppe mit 8 und 7 Auftritten zu 27 cm.
fn podesttreppe(lower: usize) -> R<Stair> {
    let start = Pt::new(9.3, 3.66);
    let entwurf = form::Entwurf {
        start,
        richtung: Pt::new(0., -1.),
        breite: 1.2,
        treads: 16,
        auftritt: 0.27,
        nach_links: true,
        erster: Some(8),
        auge: 0.1,
    };
    let (knicke, end) = entwurf.anlegen(form::Form::UPodest)?;
    Ok(Stair {
        lower,
        nr: 0,
        start,
        end,
        width: 1.2,
        rises: 17,
        covered: 1,
        margin: 0.05,
        art: form::Art { form: form::Form::UPodest, knicke, nutzung: form::Nutzung::Sonstige, ..Default::default() },
    })
}
fn treppen(p: &mut Plan) -> R<()> {
    for lower in [KG, EG, OG1] {
        let treppe = podesttreppe(lower)?;
        treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p)?;
    }
    let angabe = Schachtangabe {
        name: "Aufzug".into(),
        von: KG,
        bis: OG2,
        kontur: rechteck(8.62, 6.12, 10.38, 8.08),
        // Den Schacht umschließen die Wände des Grundrisses.
        wand: 0.,
        aufzug: Some(Aufzug {
            kabine_breite: 1.1,
            kabine_tiefe: 1.4,
            tuerseite: 0,
            tuer_breite: 0.9,
            tuer_hoehe: 2.1,
            halte: vec![KG, EG, OG1, OG2],
            grube: 1.1,
            sohle: Some(0.25),
            grubenwand: Some(0.25),
            kopf: 3.4,
            vorplatz: 1.5,
            vorplatzhoehe: None,
        }),
    };
    erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(p).map(|_| ())
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}

// ---- Balkone, Dach, Gründung ----

/// Westliches Ende der drei Balkone oder Terrassen vor der Südfassade.
const PLATTEN: [f64; 3] = [1., 9.2, 14.4];

fn balkone(p: &mut Plan) -> R<()> {
    let Beleg { quelle, stand } = erfunden();
    let schicht = |stoff: &str, dicke| Some(Lage::Schicht { stoff: stoff.into(), dicke: Some(dicke) });
    let mut liste = Vec::new();
    for ebene in [EG, OG1, OG2] {
        // Terrassen sind tiefer und dünner als Balkone und liegen auf.
        let terrasse = ebene == EG;
        let (art, tiefe, dicke) = if terrasse { (balkon::Art::Terrasse, 3., 0.15) } else { (balkon::Art::Balkon, 1.8, 0.20) };
        for (i, x) in PLATTEN.into_iter().enumerate() {
            liste.push(balkon::Angabe {
                name: format!("Wohnung {}.{}", ebene - EG, i + 1),
                art,
                ebene,
                umriss: rechteck(x, 12.2, x + 4., 12.2 + tiefe),
                oberkante: -0.02,
                dicke,
                // Vom Haus weg nach Süden.
                gefaelle: Some(Gefaelle { prozent: 2., nach: 2 }),
                abdichtung: if terrasse { Some(Lage::Keine) } else { schicht("Abdichtungsbahn", 0.005) },
                belag: schicht("Betonwerkstein", 0.04),
                gelaender: Some(if terrasse { Gelaender::Keins } else { Gelaender::Gelaender { hoehe: 1., ohne: vec![] } }),
                lagerung: Some(if terrasse { Lagerung::Erdreich } else { Lagerung::Auskragend }),
                trennung: (!terrasse).then_some(0.08),
                entwaesserung: Some(Entwaesserung {
                    weg: if terrasse { Wasserweg::Kante } else { Wasserweg::Rinne },
                    ziel: String::new(),
                }),
                lasten: Some(Lasten {
                    nutzlast: Some(4.),
                    ausbaulast: Some(1.),
                    holmlast: (!terrasse).then_some(0.5),
                    quelle: quelle.clone(),
                    stand: stand.clone(),
                }),
            });
        }
    }
    balkon::Auftrag::Mehrere { balkone: liste }.ausfuehren(p).map(|_| ())
}
/// Quelle aller Lasten der Balkone und Produktwerte an Dach und Solaranlage.
fn erfunden() -> Beleg {
    Beleg { quelle: "Erfundener Prüfwert für das Referenzgebäude".into(), stand: "BIM-30".into() }
}
/// Traufe im Norden oder Süden als Teil und Kante.
fn traufe(d: &Dach, sued: bool) -> R<(usize, usize)> {
    for (i, t) in d.teile.iter().enumerate() {
        for (k, rolle) in t.kanten.iter().enumerate() {
            let y = (t.ring[k].y + t.ring[(k + 1) % t.ring.len()].y) * 0.5;
            if *rolle == Kante::Traufe && (y > 6.) == sued {
                return Ok((i, k));
            }
        }
    }
    Err("Die Traufe fehlt.".into())
}
fn dachbau(p: &mut Plan) -> R<()> {
    geschoss(p, OG2)?;
    let v = vorgabe(p, Form::Sattel);
    p.dach_aus_gebaeude(Pt::new(4., 3.), &v)?;
    let d = dach::daecher(&p.book).first().ok_or("Das Dach fehlt.")?.clone();
    for (teil, kante) in [traufe(&d, false)?, traufe(&d, true)?] {
        let masse = Rinnenmass {
            bauform: Some(Bauform::Halbrund),
            breite: Some(150.),
            gefaelle: Some(3.),
            ..Default::default()
        };
        p.dach_setzen(Aenderung::Rinne { dach: d.id.clone(), teil, kante, masse })?;
    }
    for (i, (x, y)) in [(0.2, -0.6), (20.8, -0.6), (0.2, 12.6), (20.8, 12.6)].into_iter().enumerate() {
        let ablauf =
            Ablauf { id: String::new(), name: format!("Ablauf {}", i + 1), ort: Pt::new(x, y), durchmesser: None };
        let masse = Rohrmass { durchmesser: Some(100.), ..Default::default() };
        p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf, masse })?;
    }
    dachfenster(p, &d.id)?;
    solaranlage(p, &d)
}
fn dachfenster(p: &mut Plan, dach: &str) -> R<()> {
    let liste: Vec<_> = [3.5, 8.5, 12.5, 17.5]
        .into_iter()
        .enumerate()
        .map(|(i, x)| dacheinbau::Vorgang::Setzen {
            einbau: Einbau {
                id: format!("dachfenster-{}", i + 1),
                name: format!("Dachfenster {}", i + 1),
                art: dacheinbau::Art::Dachfenster,
                dach: dach.into(),
                flaeche: Default::default(),
                ort: Pt::new(x, 2.5),
                breite: 0.9,
                laenge: 1.4,
                rund: false,
                hoehe: 0.05,
                oeffnung: Some(dacheinbau::Oeffnung::Schwing),
                abstand: None,
                produkt: None,
                verglasung: None,
            },
        })
        .collect();
    p.dacheinbau_setzen(&liste).map(|_| ())
}
fn solaranlage(p: &mut Plan, d: &Dach) -> R<()> {
    let (teil, kante) = traufe(d, true)?;
    let modul = solar::Modul {
        id: "pv-pruefmodul".into(),
        name: "Prüfmodul 400 W".into(),
        art: solar::Art::Photovoltaik,
        breite: 1100.,
        laenge: 1700.,
        dicke: Some(35.),
        leistung: Some(400.),
        masse: None,
        apertur: None,
        strom: None,
        beleg: erfunden(),
    };
    let angabe = solar::Angabe {
        dach: d.id.clone(),
        teil,
        kante,
        modul: modul.id.clone(),
        format: solar::Format::Hoch,
        fuge: 20.,
        aufstellung: solar::Aufstellung::Dachparallel {},
        abstand: solar::Abstand { rand: 0.5, hindernis: 0.3, beleg: erfunden() },
        brandschutz: None,
        unterbau: None,
    };
    let feld = solar::Vorgang::Feld { id: "pv-sued".into(), name: "Solaranlage Süd".into(), angabe };
    p.solar_setzen(&[solar::Vorgang::Modul { modul }, feld]).map(|_| ())
}
fn gruendung(p: &mut Plan) -> R<()> {
    // Halbe Streifenbreite: Die Streifen stoßen an den Ecken stumpf an.
    const HALB: f64 = 0.325;
    geschoss(p, KG)?;
    let mut streifen = Vec::new();
    for (i, wand) in alle(p, &AUSSEN)?.into_iter().enumerate() {
        let s = if i % 2 == 0 { -HALB } else { HALB };
        streifen.push(Streifen { wand, anfang: s, ende: s });
    }
    // Unter x 8,50 und 14,00 laufen Treppenraum- und Trennwand durch.
    for (achse, anfang, ende) in [
        (TREPPENRAUM[0], HALB, 0.),
        (TREPPENRAUM[1], HALB, 0.),
        (TREPPENRAUM[2], HALB, HALB),
        (TRENNWAND[0], 0., HALB),
        (TRENNWAND[1], 0., HALB),
    ] {
        streifen.push(Streifen { wand: wand(p, achse)?, anfang, ende });
    }
    p.gruendung_anlegen(KG, None, &streifen)
}

// ---- Räume und Angaben ----

/// Punkt im Raum, Name, Nutzung.
type Raum = (f64, f64, &'static str, &'static str);

const AUFENTHALT: &str = "Aufenthaltsraum";
const NEBENRAUM: &str = "Nebenraum";
const VERKEHR: &str = "Verkehrsfläche";
const SANITAER: &str = "Sanitärraum";
const LAGER: &str = "Abstellraum";

static R_WEST: [Raum; 7] = [
    (7., 5.1, "Flur", VERKEHR),
    (2., 8.5, "Wohnen, Essen, Kochen", AUFENTHALT),
    (1.8, 2., "Schlafen", AUFENTHALT),
    (4.9, 2., "Kind 1", AUFENTHALT),
    (7.3, 2., "Bad", SANITAER),
    (1., 5.1, "Abstellraum", LAGER),
    (7., 8.5, "Kind 2", AUFENTHALT),
];
static R_MITTE: [Raum; 3] =
    [(11.2, 7.1, "Flur", VERKEHR), (11., 10., "Wohnen, Schlafen, Kochen", AUFENTHALT), (13., 7.1, "Bad", SANITAER)];
static R_OST: [Raum; 6] = [
    (15., 5.1, "Flur", VERKEHR),
    (15.5, 9., "Wohnen, Essen, Kochen", AUFENTHALT),
    (19., 2., "Schlafen", AUFENTHALT),
    (15.2, 2., "Bad", SANITAER),
    (20.3, 5.1, "Abstellraum", LAGER),
    (19.6, 9., "Kind", AUFENTHALT),
];
const R_KELLER: [Raum; 5] = [
    (3., 5.1, "Kellerflur West", VERKEHR),
    (16., 5.1, "Kellerflur Ost", VERKEHR),
    (4., 2., "Fahrradraum", NEBENRAUM),
    (18., 2., "Technik", "Technikraum"),
    (11., 10., "Waschküche", NEBENRAUM),
];
/// Mitte der Abstellräume und die Wohnung, zu der sie gehören.
const R_ZELLEN: [(f64, &str); 9] = [
    (0.85, "0.1"),
    (2.55, "1.1"),
    (4.25, "2.1"),
    (5.95, "0.2"),
    (7.65, "1.2"),
    (14.875, "2.2"),
    (16.625, "0.3"),
    (18.375, "1.3"),
    (20.125, "2.3"),
];

/// Räume der Wohnung. In 2.1 entfällt „Kind 2“, in 0.3 „Kind“.
fn wohnung(ebene: usize, lage: usize) -> &'static [Raum] {
    match (ebene, lage) {
        (OG2, 1) => &R_WEST[..6],
        (_, 1) => &R_WEST,
        (_, 2) => &R_MITTE,
        (EG, _) => &R_OST[..5],
        _ => &R_OST,
    }
}
/// „0.1“ für die westliche Wohnung im Erdgeschoss.
fn wohnungsnummer(ebene: usize, lage: usize) -> String {
    format!("{}.{lage}", ebene - EG)
}
fn raeume(p: &mut Plan) -> R<()> {
    let mut liste = Vec::new();
    let mut nenne = |ebene, (x, y), nummer: String, name: String, nutzung: String| {
        let mut a = Angabe::neu(ebene, Bezug::Punkt(Pt::new(x, y)));
        (a.nummer, a.name, a.nutzung) = (Some(nummer), Some(name), Some(nutzung));
        liste.push(a);
    };
    for (ebene, kurz) in [(KG, "U"), (EG, "0"), (OG1, "1"), (OG2, "2")] {
        // Neben der Treppe, damit der Punkt frei liegt.
        nenne(ebene, (12.5, 3.), format!("{kurz}.T"), "Treppenraum".into(), VERKEHR.into());
        nenne(ebene, (9.5, 7.1), format!("{kurz}.A"), "Aufzugsschacht".into(), "Schacht".into());
    }
    for (i, (x, y, name, nutzung)) in R_KELLER.into_iter().enumerate() {
        nenne(KG, (x, y), format!("U.{:02}", i + 1), name.into(), nutzung.into());
    }
    for (i, (x, wohnung)) in R_ZELLEN.into_iter().enumerate() {
        let name = format!("Abstellraum Wohnung {wohnung}");
        nenne(KG, (x, 9.), format!("U.{:02}", i + 6), name, LAGER.into());
    }
    for ebene in [EG, OG1, OG2] {
        for lage in 1..=3 {
            let nr = wohnungsnummer(ebene, lage);
            for (i, (x, y, name, nutzung)) in wohnung(ebene, lage).iter().enumerate() {
                nenne(
                    ebene,
                    (*x, *y),
                    format!("{nr}.{:02}", i + 1),
                    (*name).into(),
                    format!("{nutzung} · Wohnung {nr}"),
                );
            }
        }
    }
    Raumauftrag::Benennen { raeume: liste }.ausfuehren(p).map(|_| ())
}
/// Schlüssel aller Räume, deren Nummer passt.
fn schluessel(p: &Plan, passt: impl Fn(&str) -> bool) -> Vec<String> {
    brandschutz::raeume(&p.doc, &p.book)
        .into_iter()
        .filter(|r| passt(r.label.split(" · ").next().unwrap_or_default()))
        .map(|r| r.key)
        .collect()
}
fn angaben(p: &mut Plan) -> R<()> {
    // Nutzungseinheiten als Raumgruppen. Anforderungen und Feuerwiderstände
    // sind nicht eingetragen und bleiben im Modell ungeklärt.
    let mut gruppen = vec![
        ("Treppenraum".to_string(), schluessel(p, |n| n.ends_with(".T"))),
        ("Aufzugsschacht".to_string(), schluessel(p, |n| n.ends_with(".A"))),
        ("Keller".to_string(), schluessel(p, |n| n.starts_with("U.") && !n.ends_with(".T") && !n.ends_with(".A"))),
    ];
    for ebene in [EG, OG1, OG2] {
        for lage in 1..=3 {
            let nr = wohnungsnummer(ebene, lage);
            let vorn = format!("{nr}.");
            gruppen.push((format!("Wohnung {nr}"), schluessel(p, |n| n.starts_with(&vorn))));
        }
    }
    for (name, raeume) in gruppen {
        if raeume.is_empty() {
            return Err(format!("{name}: Die Räume fehlen."));
        }
        brandschutz::Auftrag::Anlegen { name, raeume }.ausfuehren(p)?;
    }
    // Ohne Quelle, damit das Maß als unbelegt erkennbar bleibt.
    for (name, x, y) in [
        ("Vor dem Aufzug", 9.5, 5.1),
        ("Flur Wohnung 0.3", 15.4, 5.1),
        ("Bad Wohnung 0.3", 16., 2.2),
        ("Schlafen Wohnung 0.3", 18.9, 2.2),
    ] {
        let angaben = barrierefrei::Angaben {
            name: name.into(),
            form: barrierefrei::Form::Rechteck { breite: 1.5, tiefe: 1.5 },
            bezug: barrierefrei::Bezug::Frei { mitte: Pt::new(x, y) },
            drehung: 0.,
            quelle: Default::default(),
        };
        barrierefrei::Auftrag::Anlegen { ebene: EG, angaben }.ausfuehren(p)?;
    }
    // Der Grundriss passt im Maßstab 1:50 erst auf A1.
    p.out.preview = Some(Meta {
        project: NAME.into(),
        code: "MFH-101".into(),
        uid: "KIONOV-REFERENZ-MFH".into(),
        format: 2,
        scale: 50,
        ..p.book.meta.clone()
    });
    p.approve_output()
}
