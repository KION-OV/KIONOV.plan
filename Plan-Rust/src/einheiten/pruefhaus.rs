//! Erfundenes Haus für Abnahme und Prüfbilder: drei Wohnungen im Erdgeschoss,
//! eine davon über zwei Ebenen mit Dachschräge und Balkon. Maße und
//! Handrechnung stehen in `Test/BIM-34/Pruefblatt.md`. Alles entsteht über die
//! Fachoperationen, die auch die Zeichenwerkzeuge senden.
use super::{Auftrag, Freiart, Nutzung, Raumbezug};
use crate::{
    app::Plan,
    baukoerper::{
        dach::{vorgabe, Dach, Dachtyp, Form},
        plattenserie::Platte,
    },
    ebenen,
    kern::{Op, Pt},
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::{geschoss, leer, wand, zeichnen, Achse, R},
    treppe::{self, Stair},
};

pub(crate) const NAME: &str = "Drei Wohnungen · Flächenprüfung";
const LICHT_EG: f64 = 2.67;
const LICHT_DG: f64 = 2.5;
/// Oberkante der Traufwände in der Wandachse, Dachunterseite außen 0,50.
const KNIESTOCK: f64 = 0.7;

const fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
const NORD: Achse = (pt(0., 0.), pt(15., 0.));
const OST: Achse = (pt(15., 0.), pt(15., 10.));
const SUED: Achse = (pt(15., 10.), pt(0., 10.));
const WEST: Achse = (pt(0., 10.), pt(0., 0.));
const FLURWAND: Achse = (pt(0., 2.), pt(10., 2.));
const TECHNIKWAND: Achse = (pt(8., 0.), pt(8., 2.));
/// Trennwand zwischen Wohnung A und B.
pub(crate) const TRENNWAND: Achse = (pt(5., 2.), pt(5., 10.));
const WAND_C: Achse = (pt(10., 0.), pt(10., 10.));

fn erdgeschoss(p: &mut Plan) -> R<()> {
    zeichnen(p, LICHT_EG, &[NORD, OST, SUED, WEST].map(|w| (w, 0.4)))?;
    zeichnen(p, LICHT_EG, &[(WAND_C, 0.24), (FLURWAND, 0.2), (TECHNIKWAND, 0.1), (TRENNWAND, 0.24)])
}
fn dachgeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(false))?;
    let mut e = ebenen::Edit::from(p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?);
    e.height = LICHT_DG;
    e.cap = vec![pt(0.2, 1.8), pt(14.8, 1.8), pt(14.8, 8.2), pt(0.2, 8.2)];
    let v = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(v.doc, v.book, false)?;
    p.height = p.current_height();
    zeichnen(p, KNIESTOCK, &[(NORD, 0.4), (SUED, 0.4)])?;
    zeichnen(p, LICHT_DG, &[(OST, 0.4), (WEST, 0.4), (WAND_C, 0.24)])
}
fn treppe(p: &mut Plan) -> R<()> {
    let treppe = Stair {
        lower: 0,
        nr: 0,
        start: pt(14.2, 2.5),
        end: pt(14.2, 6.7),
        width: 0.9,
        rises: 16,
        covered: 5,
        margin: 0.05,
        art: Default::default(),
    };
    treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p).map(|_| ())
}
fn dach(p: &mut Plan) -> R<()> {
    let mut v = vorgabe(p, Form::Sattel);
    v.typ = "ziegel-sparren-200".into();
    v.neigung = 45.;
    v.ueberstand = 0.5;
    v.traufe = 0.5 + Dach::aufbauhoehe(Dachtyp::finden(&v.typ).ok_or("Der Dachtyp fehlt.")?, v.neigung);
    p.dach_aus_umriss(vec![pt(-0.2, -0.2), pt(15.2, -0.2), pt(15.2, 10.2), pt(-0.2, 10.2)], &v).map(|_| ())
}
fn balkon(p: &mut Plan) -> R<()> {
    p.platten_setzen(&[Platte {
        name: "Balkon Ost".into(),
        ebene: 1,
        umriss: vec![pt(15.2, 3.), pt(16.7, 3.), pt(16.7, 7.), pt(15.2, 7.)],
        oberkante: -0.02,
        dicke: 0.2,
    }])
}
fn raumnamen(p: &mut Plan) -> R<()> {
    let raum = |ebene: usize, x: f64, y: f64, nummer: &str, name: &str| {
        let mut a = Angabe::neu(ebene, Bezug::Punkt(pt(x, y)));
        a.nummer = Some(nummer.into());
        a.name = Some(name.into());
        a
    };
    let raeume = vec![
        raum(0, 2., 1., "0.1", "Flur"),
        raum(0, 9., 1., "0.2", "Technik"),
        raum(0, 2.5, 6., "0.3", "Wohnen West"),
        raum(0, 7.5, 6., "0.4", "Wohnen Mitte"),
        raum(0, 12.5, 5., "0.5", "Wohnen Ost"),
        raum(1, 5., 5., "1.1", "Dachboden"),
        raum(1, 12.5, 5., "1.2", "Galerie"),
    ];
    Raumauftrag::Benennen { raeume }.ausfuehren(p).map(|_| ())
}
fn einheiten(p: &mut Plan) -> R<()> {
    let nr = |geschoss: usize, n: &str| Raumbezug { geschoss, raum: Bezug::Nummer(n.into()) };
    for (nummer, name, nutzung, raeume) in [
        ("A", "Wohnung West", Nutzung::Wohnen, vec![nr(0, "0.3")]),
        ("B", "Wohnung Mitte", Nutzung::Wohnen, vec![nr(0, "0.4")]),
        ("C", "Wohnung Ost", Nutzung::Wohnen, vec![nr(0, "0.5"), nr(1, "1.2")]),
        ("G", "Gemeinschaft", Nutzung::Gemeinschaft, vec![nr(0, "0.1"), nr(0, "0.2"), nr(1, "1.1")]),
    ] {
        Auftrag::Anlegen { nummer: nummer.into(), name: name.into(), nutzung, lage: String::new(), raeume }
            .ausfuehren(p)?;
    }
    let flaeche = p.einheiten_stand().freie.first().ok_or("Der Balkon fehlt.")?.key.clone();
    Auftrag::Freiflaeche { einheit: 3, flaeche, art: Freiart::Balkon, anteil: None }.ausfuehren(p).map(|_| ())
}

/// Haus mit benannten Räumen, noch ohne Einheiten.
pub(crate) fn rohbau() -> R<Box<Plan>> {
    let mut p = leer(NAME);
    for schritt in [erdgeschoss, dachgeschoss, treppe, dach, balkon, raumnamen] {
        schritt(&mut p)?;
    }
    geschoss(&mut p, 0)?;
    Ok(p)
}
/// Fertiger Abnahmefall. Aktiv ist das Erdgeschoss.
pub(crate) fn haus() -> R<Box<Plan>> {
    let mut p = rohbau()?;
    einheiten(&mut p)?;
    Ok(p)
}
/// Versetzt die Trennwand zwischen A und B um einen halben Meter nach Osten.
pub(crate) fn trennwand_versetzen(p: &mut Plan) -> R<()> {
    let id = wand(p, TRENNWAND)?;
    let d = crate::anschluss::apply(&p.doc, &[Op::Move { id, dx: 0.5, dy: 0. }], p.linked)?;
    p.commit_drawing(d)
}
