//! BIM-28 · Referenzhotel mit Gastronomie. Ein erfundenes Hotel mit
//! Restaurant, Küche und drei Zimmergeschossen, zwei Treppenhäusern, Aufzug
//! und Flachdach. Es entsteht aus dem leeren Blatt nur über die
//! Fachoperationen, die auch Zeichenwerkzeuge und KI-Agent senden. Entwurf
//! und Sollmaße stehen unter `Test/BIM-28`.
use crate::{
    app::Plan,
    barrierefrei,
    baukoerper::{
        dach::{daecher, vorgabe, Ablauf, Aenderung, Form as Dachform},
        gruendung::serie::Streifen,
    },
    brandschutz,
    dachsicherheit::{self, Bauteil, Lage, Ort},
    detail::material::System,
    ebenen,
    erschliessung::{self, Aufzug, Schachtangabe},
    flachdach::{self, Notweg, Wegart},
    gruendach::{self, Feld, Schichten},
    kern::Pt,
    oeffnung::reihe::{Abschnitt as Stueck, Reihe},
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::*,
    treppe::{
        self,
        form::{Art, Entwurf, Form, Gelaender, Nutzung, Seiten},
        Stair,
    },
    trinkwasser::block::Block,
};

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzhotel";
pub(crate) const GEBAEUDE: Gebaeude = Gebaeude {
    name: NAME,
    hinweis: "Restaurant, 42 Zimmer und Flachdach · mit Strg+Z bis zum leeren Blatt",
    neubau: &NEUBAU,
    umbau: &[],
    start: EG,
};

const EG: usize = 0;
const OG1: usize = 1;
const OG3: usize = 3;
/// Lichte Höhen im Erdgeschoss und in den Zimmergeschossen.
const HOEHE_EG: f64 = 3.17;
const HOEHE_OG: f64 = 2.77;

/// Waagerechte Achse auf `y` von West nach Ost.
const fn quer(y: f64, von: f64, bis: f64) -> Achse {
    (Pt::new(von, y), Pt::new(bis, y))
}
/// Senkrechte Achse auf `x` von Nord nach Süd.
const fn hoch(x: f64, von: f64, bis: f64) -> Achse {
    (Pt::new(x, von), Pt::new(x, bis))
}

/// Außenachsen im Uhrzeigersinn: Nord, Ost, Süd, West.
const AUSSEN: [Achse; 4] = [quer(0., 0., 36.), hoch(36., 0., 14.), quer(14., 36., 0.), hoch(0., 14., 0.)];
const NORD: Achse = AUSSEN[0];
const OST: Achse = AUSSEN[1];
const SUED: Achse = AUSSEN[2];
const WEST: Achse = AUSSEN[3];
/// Flurwände auf der Nord- und der Südseite.
const FLUR_N: Achse = quer(6., 0., 36.);
const FLUR_S: Achse = quer(8., 0., 36.);

const EG_TRAGEND: [Achse; 15] = [
    FLUR_N,
    FLUR_S,
    hoch(3., 0., 6.),
    hoch(7., 0., 6.),
    hoch(11., 0., 6.),
    hoch(15., 0., 6.),
    hoch(17., 0., 6.),
    hoch(21., 0., 6.),
    hoch(29., 0., 6.),
    hoch(33., 0., 6.),
    quer(3.8, 15., 17.),
    hoch(21., 6., 8.),
    hoch(6., 8., 14.),
    hoch(10., 8., 14.),
    hoch(18., 8., 14.),
];
const EG_LEICHT: [Achse; 3] = [hoch(5., 0., 6.), quer(3., 7., 11.), hoch(3., 8., 14.)];

const OG_TRAGEND: [Achse; 19] = [
    FLUR_N,
    FLUR_S,
    hoch(3., 0., 6.),
    hoch(7., 0., 6.),
    hoch(11., 0., 6.),
    hoch(15., 0., 6.),
    hoch(17., 0., 6.),
    hoch(21., 0., 6.),
    hoch(25., 0., 6.),
    hoch(29., 0., 6.),
    hoch(33., 0., 6.),
    quer(3.8, 15., 17.),
    hoch(6., 8., 14.),
    hoch(10., 8., 14.),
    hoch(14., 8., 14.),
    hoch(18., 8., 14.),
    hoch(22., 8., 14.),
    hoch(26., 8., 14.),
    SUITE,
];
/// Trennwand zwischen den beiden Zimmern der Suite im 3. Obergeschoss.
const SUITE: Achse = hoch(30., 8., 14.);
/// Westachsen der Regelzimmer. Ihr Bad liegt in der Ecke zu Flur und Westwand.
const ZIMMER_N: [f64; 6] = [3., 7., 11., 21., 25., 29.];
const ZIMMER_S: [f64; 6] = [6., 10., 14., 18., 22., 26.];
/// Bäder der Eckzimmer im Westen und Osten, jeweils Wand mit Tür und Rückwand.
const ECKBAD_W: [Achse; 2] = [hoch(3.4, 8., 10.6), quer(10.6, 3.4, 6.)];
const ECKBAD_O: [Achse; 2] = [hoch(32.6, 8., 10.6), quer(10.6, 30., 32.6)];

/// Rückwand und Türwand des Bads in einem Regelzimmer.
fn bad_n(x: f64) -> [Achse; 2] {
    [quer(3.8, x, x + 2.), hoch(x + 2., 3.8, 6.)]
}
fn bad_s(x: f64) -> [Achse; 2] {
    [quer(10.2, x, x + 2.), hoch(x + 2., 8., 10.2)]
}
fn og_leicht() -> Vec<Achse> {
    let mut w: Vec<Achse> = ZIMMER_N.iter().flat_map(|x| bad_n(*x)).collect();
    w.extend(ZIMMER_S.iter().flat_map(|x| bad_s(*x)));
    w.extend(ECKBAD_W);
    w.extend(ECKBAD_O);
    w
}

const NEUBAU: [Abschnitt; 11] = [
    ab("Erdgeschoss", erdgeschoss),
    ab("Öffnungen im Erdgeschoss", oeffnungen_eg),
    ab("Erstes Zimmergeschoss", zimmergeschoss),
    ab("Öffnungen im Zimmergeschoss", oeffnungen_og),
    ab("Weitere Zimmergeschosse", weitere_geschosse),
    ab("Treppen, Aufzug und Schacht", erschliessen),
    ab("Dach", dach),
    ab("Gründung", gruendung),
    ab("Räume", raeume),
    ab("Brandabschnitte und Bewegungsflächen", flaechen),
    ab("Planblatt", planblatt),
];

// ---- Wände ----

fn waende_zeichnen(p: &mut Plan, hoehe: f64, tragend: &[Achse], leicht: &[Achse]) -> R<()> {
    zeichnen(p, hoehe, &AUSSEN.map(|w| (w, 0.40)))?;
    let innen: Vec<(Achse, f64)> =
        tragend.iter().map(|w| (*w, 0.20)).chain(leicht.iter().map(|w| (*w, 0.12))).collect();
    zeichnen(p, hoehe, &innen)?;
    let ids = alle(p, &AUSSEN)?;
    p.wandtyp_zuweisen("Außenwand Stahlbeton 40", &aussenwand([10., 180., 200., 10.], System::Reinforced), &ids)?;
    let ids = alle(p, tragend)?;
    p.wandtyp_zuweisen("Innenwand tragend 20", &innenwand(12.5, 175.), &ids)?;
    let ids = alle(p, leicht)?;
    p.wandtyp_zuweisen("Trennwand leicht 12", &innenwand(10., 100.), &ids)
}
fn erdgeschoss(p: &mut Plan) -> R<()> {
    waende_zeichnen(p, HOEHE_EG, &EG_TRAGEND, &EG_LEICHT)
}
/// Neues leeres Geschoss mit eigener lichter Höhe.
fn zimmergeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(false))?;
    let mut e = ebenen::Edit::from(p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?);
    e.height = HOEHE_OG;
    let v = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(v.doc, v.book, false)?;
    p.height = p.current_height();
    waende_zeichnen(p, HOEHE_OG, &OG_TRAGEND, &og_leicht())
}
/// Das 2. und 3. Obergeschoss sind Kopien. Nur die Suite weicht ab.
fn weitere_geschosse(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    p.create_building(Some(true))?;
    reihe(p, "tuer_innen", None, &[eine(SUITE, 12.)])
}

// ---- Öffnungen ----

/// Gleichmäßig verteilte Öffnungen: Wand, Lage der ersten Mitte auf der
/// Achse in x oder y, Achsabstand und Anzahl.
type Lagen = (Achse, f64, f64, usize);
const fn eine(wand: Achse, ort: f64) -> Lagen {
    (wand, ort, 0., 1)
}
/// Setzt alle Öffnungen einer Bauart im aktiven Geschoss in einem Schritt.
/// `masse` überstimmt Breite und Höhe der Bauart.
fn reihe(p: &mut Plan, bauart: &str, masse: Option<(f64, f64)>, lagen: &[Lagen]) -> R<()> {
    let mut abschnitte = Vec::with_capacity(lagen.len());
    for &(achse, ort, abstand, anzahl) in lagen {
        let id = wand(p, achse)?;
        let w = p.doc.items.iter().find(|w| w.id == id).ok_or("Wand fehlt.")?;
        let d = w.b - w.a;
        // Alle Achsen liegen waagerecht oder senkrecht.
        let (anfang, richtung) = if d.y.abs() < 1e-9 { (w.a.x, d.x.signum()) } else { (w.a.y, d.y.signum()) };
        abschnitte.push(Stueck { wand: id, erste: (ort - anfang) * richtung, abstand: abstand * richtung, anzahl });
    }
    Reihe {
        bauart: Some(bauart.into()),
        breite: masse.map(|m| m.0),
        hoehe: masse.map(|m| m.1),
        abschnitte,
        ..Default::default()
    }
    .ausfuehren(p)
    .map(|_| ())
}
/// Lichte Rohbaumaße der breiten Türen und der Aufzugtüren.
const BREIT: (f64, f64) = (1.01, 2.10);
const AUFZUGTUER: (f64, f64) = (0.90, 2.10);

fn oeffnungen_eg(p: &mut Plan) -> R<()> {
    reihe(
        p,
        "fenster_dk",
        None,
        &[(NORD, 4., 2., 2), eine(NORD, 13.), eine(NORD, 31.), (SUED, 1.5, 3., 2), eine(OST, 7.), eine(WEST, 7.)],
    )?;
    reihe(p, "fenster_2", None, &[(NORD, 23., 4., 2), eine(SUED, 8.), eine(SUED, 11.6), eine(SUED, 16.4)])?;
    reihe(p, "tuer_haus", None, &[eine(NORD, 19.), eine(OST, 5.1), eine(WEST, 5.1)])?;
    // Haupteingang, Foyer, Restaurant und der Durchgang dazwischen.
    reihe(
        p,
        "tuer_2",
        None,
        &[eine(SUED, 14.), (FLUR_S, 12., 4., 2), (FLUR_S, 25., 8., 2), eine(hoch(18., 8., 14.), 11.)],
    )?;
    reihe(p, "hebeschiebe", None, &[(SUED, 21.5, 4., 4)])?;
    reihe(
        p,
        "tuer_innen",
        None,
        &[
            eine(FLUR_N, 1.5),
            (FLUR_N, 4., 2., 2),
            (FLUR_N, 13., 6., 4),
            eine(FLUR_N, 34.5),
            (FLUR_S, 1.5, 3., 2),
            eine(FLUR_S, 8.),
            eine(hoch(11., 0., 6.), 1.5),
            eine(hoch(17., 0., 6.), 1.9),
            eine(hoch(21., 0., 6.), 3.),
            eine(hoch(29., 0., 6.), 3.),
            eine(hoch(21., 6., 8.), 7.),
            eine(hoch(10., 8., 14.), 11.),
        ],
    )?;
    reihe(p, "tuer_innen", Some(BREIT), &[eine(FLUR_N, 9.)])?;
    reihe(p, "tuer_schiebe", Some(AUFZUGTUER), &[eine(FLUR_N, 16.)])
}
fn oeffnungen_og(p: &mut Plan) -> R<()> {
    reihe(p, "fenster_2", None, &[(NORD, 5., 4., 3), (NORD, 19., 4., 4), (SUED, 8., 4., 6)])?;
    reihe(p, "fenster_3", None, &[(SUED, 3., 30., 2)])?;
    reihe(p, "fenster_dk", None, &[(OST, 5.1, 1.9, 2), (WEST, 5.1, 1.9, 2)])?;
    let mut tueren = vec![
        eine(FLUR_N, 1.5),
        (FLUR_N, 6., 4., 3),
        eine(FLUR_N, 19.),
        (FLUR_N, 24., 4., 3),
        eine(FLUR_N, 34.5),
        eine(FLUR_S, 2.),
        (FLUR_S, 9., 4., 6),
        eine(hoch(17., 0., 6.), 1.9),
        eine(ECKBAD_W[0], 9.3),
    ];
    tueren.extend(ZIMMER_N.iter().map(|x| eine(bad_n(*x)[1], 4.9)));
    tueren.extend(ZIMMER_S.iter().map(|x| eine(bad_s(*x)[1], 9.1)));
    reihe(p, "tuer_innen", None, &tueren)?;
    reihe(p, "tuer_innen", Some(BREIT), &[eine(FLUR_S, 34.), eine(ECKBAD_O[0], 9.3)])?;
    reihe(p, "tuer_schiebe", Some(AUFZUGTUER), &[eine(FLUR_N, 16.)])
}

// ---- Treppen, Aufzug und Installationsschacht ----

/// Antritt der Treppen im westlichen und östlichen Treppenhaus.
const ANTRITT: [Pt; 2] = [Pt::new(0.875, 4.3), Pt::new(33.775, 4.3)];
const STEIGUNGEN: usize = 20;

fn erschliessen(p: &mut Plan) -> R<()> {
    for lower in EG..OG3 {
        for start in ANTRITT {
            let breite = 1.25;
            // Zwei Läufe mit je neun Auftritten, dazwischen das Podest.
            let entwurf = Entwurf {
                start,
                richtung: Pt::new(0., -1.),
                breite,
                treads: STEIGUNGEN - 1,
                auftritt: 0.29,
                nach_links: true,
                erster: None,
                auge: 0.10,
            };
            let (knicke, end) = entwurf.anlegen(Form::UPodest)?;
            let art = Art {
                form: Form::UPodest,
                knicke,
                // Das Treppenauge liegt aufwärts links.
                gelaender: Gelaender { seiten: Seiten::Links, hoehe: 1.1 },
                nutzung: Nutzung::Sonstige,
                ..Default::default()
            };
            let nr = p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?.freie_nr(lower);
            let treppe =
                Stair { lower, nr, start, end, width: breite, rises: STEIGUNGEN, covered: 0, margin: 0.02, art };
            treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p)?;
        }
    }
    let aufzug = Aufzug {
        kabine_breite: 1.1,
        kabine_tiefe: 1.4,
        // Südseite der Kontur zum Flur.
        tuerseite: 2,
        tuer_breite: AUFZUGTUER.0,
        tuer_hoehe: AUFZUGTUER.1,
        halte: (EG..=OG3).collect(),
        grube: 1.1,
        sohle: Some(0.25),
        grubenwand: Some(0.25),
        kopf: HOEHE_OG,
        vorplatz: 1.5,
        vorplatzhoehe: None,
    };
    schacht(p, "Personenaufzug", rechteck(15.1, 3.9, 16.9, 5.9), Some(aufzug))?;
    schacht(p, "Installation", rechteck(15.2, 0.3, 16., 0.9), None)
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}
/// Schacht über alle Geschosse. Die Wände stehen schon im Grundriss.
fn schacht(p: &mut Plan, name: &str, kontur: Vec<Pt>, aufzug: Option<Aufzug>) -> R<()> {
    let angabe = Schachtangabe { name: name.into(), von: EG, bis: OG3, kontur, wand: 0., aufzug };
    erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(p).map(|_| ())
}

// ---- Dach ----

/// Abläufe in der Mitte ihrer vier gleich großen Felder.
const ABLAUF_X: [f64; 4] = [4.65, 13.55, 22.45, 31.35];
const ANSCHLAG_X: [f64; 5] = [2., 10., 18., 26., 34.];
const ATTIKA: f64 = 0.5;

fn dach(p: &mut Plan) -> R<()> {
    geschoss(p, OG3)?;
    let mut v = vorgabe(p, Dachform::Flach);
    v.ueberstand = 0.;
    p.dach_aus_gebaeude(Pt::new(18., 7.), &v)?;
    let id = daecher(&p.book).first().ok_or("Das Dach fehlt.")?.id.clone();
    p.dach_attika(&id, Some(ATTIKA))?;
    for (n, x) in ABLAUF_X.into_iter().enumerate() {
        let ablauf = Ablauf {
            id: format!("hotel-ablauf-{}", n + 1),
            name: format!("Ablauf {}", n + 1),
            ort: Pt::new(x, 7.),
            durchmesser: None,
        };
        p.dach_setzen(Aenderung::Ablauf { dach: id.clone(), ablauf })?;
    }
    p.flachdach_setzen(&flachdach::Vorgang::Gefaelle {
        dach: id.clone(),
        gefaelle: 2.,
        mindestdicke: 60.,
        angaben: Block::default(),
    })?;
    // Je Ablauf ein Überlauf in der Südattika. Die Leistung bleibt offen.
    for (n, x) in ABLAUF_X.into_iter().enumerate() {
        let notweg = Notweg {
            id: format!("hotel-notweg-{}", n + 1),
            name: format!("Notüberlauf {}", n + 1),
            art: Wegart::Ueberlauf,
            ort: Pt::new(x, 13.8),
            breite: 400.,
            hoehe: 100.,
            ueber: 30.,
            angaben: Block::default(),
        };
        p.flachdach_setzen(&flachdach::Vorgang::Notweg { dach: id.clone(), notweg })?;
    }
    for (n, name, y) in [(1, "Gründach Nord", 1.), (2, "Gründach Süd", 8.)] {
        let feld = Feld {
            id: format!("hotel-gruen-{n}"),
            name: name.into(),
            art: gruendach::Art::Extensiv,
            umriss: rechteck(1., y, 17., y + 5.),
            schichten: Schichten { substrat: 80., draen: 25., schutz: 5., ..Default::default() },
            schwellen: None,
            angaben: Block::default(),
        };
        p.gruendach_setzen(&gruendach::Vorgang::Feld {
            dach: id.clone(),
            feld,
            dachtyp: Some("gruendach-platte".into()),
        })?;
    }
    let punkt = |n: usize| format!("hotel-anschlag-{}", n + 1);
    let bauteil = |id_teil: String, name: String, lage: Lage| dachsicherheit::Vorgang::Bauteil {
        bauteil: Bauteil { id: id_teil, name, dach: id.clone(), lage },
    };
    let mut vorgaenge: Vec<_> = ANSCHLAG_X
        .into_iter()
        .enumerate()
        .map(|(n, x)| {
            let lage = Lage::Anschlagpunkt { ort: Ort::neu((0, 0), Pt::new(x, 7.)) };
            bauteil(punkt(n), format!("Anschlagpunkt {}", n + 1), lage)
        })
        .collect();
    let punkte = (0..ANSCHLAG_X.len()).map(punkt).collect();
    vorgaenge.push(bauteil("hotel-seil-1".into(), "Seilsystem Dachmitte".into(), Lage::Seilsystem { punkte }));
    p.dachsicherheit_setzen(&vorgaenge).map(|_| ())
}

// ---- Gründung ----

fn gruendung(p: &mut Plan) -> R<()> {
    // Halbe Streifenbreite: Die Streifen stoßen an den Ecken stumpf an.
    const HALB: f64 = 0.325;
    geschoss(p, EG)?;
    let mut streifen = Vec::new();
    // Nord und Süd laufen durch, alle anderen enden an der Streifenkante.
    for (achse, s) in [(NORD, -HALB), (OST, HALB), (SUED, -HALB), (WEST, HALB), (FLUR_N, HALB), (FLUR_S, HALB)] {
        streifen.push(Streifen { wand: wand(p, achse)?, anfang: s, ende: s });
    }
    p.gruendung_anlegen(EG, None, &streifen)
}

// ---- Räume ----

/// Ein Raum mit einem Punkt darin, Nummer, Name und Nutzung.
type Raumname = (f64, f64, String, String, &'static str);

fn raeume_eg() -> Vec<Raumname> {
    [
        (1.5, 3., "Treppenhaus West", "Treppenraum"),
        (4., 3., "WC Damen", "Sanitärraum"),
        (6., 3., "WC Herren", "Sanitärraum"),
        (9., 4.5, "WC barrierefrei", "Sanitärraum"),
        (9., 1.5, "Putzmittel", "Lagerraum"),
        (13., 3., "Technikzentrale", "Technikraum"),
        (16., 4.9, "Aufzug", "Aufzugschacht"),
        (16., 1.9, "Installationsraum", "Technikraum"),
        (19., 3., "Lager", "Lagerraum"),
        (25., 3., "Küche", "Küche"),
        (31., 3., "Spülküche", "Küche"),
        (34.5, 3., "Treppenhaus Ost", "Treppenraum"),
        (10., 7., "Flur West", "Flur"),
        (28., 7., "Flur Ost", "Flur"),
        (1.5, 11., "Umkleide", "Personalraum"),
        (4.5, 11., "Personalraum", "Personalraum"),
        (8., 11., "Rezeption", "Empfang"),
        (14., 11., "Foyer", "Empfang"),
        (27., 11., "Restaurant", "Gastraum"),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (x, y, name, nutzung))| (x, y, format!("E.{:02}", n + 1), name.to_owned(), nutzung))
    .collect()
}
/// Name des Zimmers `nr` im Obergeschoss `og`.
fn zimmername(og: usize, nr: usize) -> &'static str {
    match (og, nr) {
        (1, 14) => "Zimmer barrierefrei",
        (3, 13) => "Suite Wohnraum",
        (3, 14) => "Suite Schlafraum",
        (_, 7 | 14) => "Familienzimmer",
        _ => "Zimmer",
    }
}
fn raeume_og(og: usize) -> Vec<Raumname> {
    let mut out: Vec<Raumname> = [
        (1.5, 3., "T1", "Treppenhaus West", "Treppenraum"),
        (34.5, 3., "T2", "Treppenhaus Ost", "Treppenraum"),
        (16., 4.9, "A1", "Aufzug", "Aufzugschacht"),
        (16., 1.9, "I1", "Installationsraum", "Technikraum"),
        (19., 3., "L1", "Etagenlager", "Lagerraum"),
        (18., 7., "F1", "Flur", "Flur"),
    ]
    .into_iter()
    .map(|(x, y, kurz, name, nutzung)| (x, y, format!("{og}.{kurz}"), name.to_owned(), nutzung))
    .collect();
    // Punkt im Zimmer und Punkt im Bad.
    let mut zimmer: Vec<[(f64, f64); 2]> = ZIMMER_N.iter().map(|x| [(x + 2., 1.9), (x + 1., 4.9)]).collect();
    zimmer.push([(2., 12.), (4.7, 9.3)]);
    zimmer.extend(ZIMMER_S.iter().map(|x| [(x + 2., 12.), (x + 1., 9.1)]));
    zimmer.push([(34., 12.), (31.3, 9.3)]);
    for (i, [raum, bad]) in zimmer.into_iter().enumerate() {
        let nummer = format!("{og}{:02}", i + 1);
        out.push((raum.0, raum.1, nummer.clone(), zimmername(og, i + 1).into(), "Gästezimmer"));
        out.push((bad.0, bad.1, format!("{nummer}.B"), format!("Bad {nummer}"), "Bad"));
    }
    out
}
/// Alle Raumnamen des Gebäudes in einem Schritt.
fn raeume(p: &mut Plan) -> R<()> {
    let ebenen = std::iter::once((EG, raeume_eg())).chain((OG1..=OG3).map(|og| (og, raeume_og(og))));
    let raeume = ebenen
        .flat_map(|(ix, liste)| liste.into_iter().map(move |r| (ix, r)))
        .map(|(ix, (x, y, nummer, name, nutzung))| Angabe {
            nummer: Some(nummer),
            name: Some(name),
            nutzung: Some(nutzung.into()),
            ..Angabe::neu(ix, Bezug::Punkt(Pt::new(x, y)))
        })
        .collect();
    Raumauftrag::Benennen { raeume }.ausfuehren(p).map(|_| ())
}

// ---- Brandabschnitte und Bewegungsflächen ----

/// Senkrechte Abschnitte über alle Geschosse. Der Rest eines Geschosses
/// bildet jeweils einen eigenen Abschnitt.
fn senkrecht(m: Pt) -> Option<&'static str> {
    if m.y > 6. {
        None
    } else if m.x < 3. {
        Some("Treppenhaus West")
    } else if m.x > 33. {
        Some("Treppenhaus Ost")
    } else if (15.0..17.0).contains(&m.x) {
        Some("Aufzug und Installation")
    } else {
        None
    }
}
/// Die Abschnitte zeigen nur die Absicht. Anforderungen und Nachweise fehlen.
fn flaechen(p: &mut Plan) -> R<()> {
    let teile = brandschutz::raeume(&p.doc, &p.book);
    let mut abschnitt = |name: &str, wahl: &dyn Fn(usize, Pt) -> bool| -> R<()> {
        let raeume = teile.iter().filter(|r| wahl(r.ebene, r.mitte)).map(|r| r.key.clone()).collect();
        brandschutz::Auftrag::Anlegen { name: name.into(), raeume }.ausfuehren(p).map(|_| ())
    };
    for name in ["Treppenhaus West", "Treppenhaus Ost", "Aufzug und Installation"] {
        abschnitt(name, &|_, m| senkrecht(m) == Some(name))?;
    }
    for (ix, name) in ["Erdgeschoss", "1. Obergeschoss", "2. Obergeschoss", "3. Obergeschoss"].into_iter().enumerate() {
        abschnitt(name, &|ebene, m| ebene == ix && senkrecht(m).is_none())?;
    }
    for (ebene, name, x, y) in [
        (EG, "WC barrierefrei", 9., 4.5),
        (EG, "Vor dem Aufzug", 16., 7.),
        (OG1, "Zimmer 114", 34., 12.),
        (OG1, "Bad 114", 31.3, 9.3),
    ] {
        let angaben = barrierefrei::Angaben {
            name: name.into(),
            form: barrierefrei::Form::Rechteck { breite: 1.5, tiefe: 1.5 },
            bezug: barrierefrei::Bezug::Frei { mitte: Pt::new(x, y) },
            drehung: 0.,
            quelle: barrierefrei::Quelle {
                beleg: "Entwurfsannahme BIM-28, kein Normbezug".into(),
                stand: "2026-12-28".into(),
            },
        };
        barrierefrei::Auftrag::Anlegen { ebene, angaben }.ausfuehren(p)?;
    }
    Ok(())
}

// ---- Planblatt ----

/// Blatt A2 im Maßstab 1:100. Darauf passt jeder Grundriss mit Maßketten.
fn planblatt(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    let mut book = p.book.clone();
    (book.meta.format, book.meta.scale) = (1, 100);
    p.try_commit_all(p.doc.clone(), book, false)
}
