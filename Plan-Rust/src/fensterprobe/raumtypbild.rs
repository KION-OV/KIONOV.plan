//! BIM-35 · Raum- und Geschosstypen im echten Fenster. Das Prüfhaus ist
//! erfunden: drei Geschosse mit 16 × 8 m Achsmaß und je vier Zimmern an einem
//! Flur. Dieselben Schritte laufen in den Tests des Fachmoduls.
use super::technikbild;
use crate::{
    app::{Plan, Tool},
    detail::material::System,
    kern::{Kind, Pt},
    oeffnung::{
        self,
        reihe::{Abschnitt, Reihe},
    },
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    raumtypen::{Auftrag, Formular, Lage, Quelle, Teilwerte},
    referenzgebaeude::{alle, aussenwand, geschoss, innenwand, leer, wand, zeichnen, Achse},
};

pub(super) const NAMEN: [&str; 8] = [
    "Raumtypen-Uebersicht",
    "Raumtypen-Anlegen",
    "Raumtypen-Einsetzen",
    "Raumtypen-Vorschau",
    "Raumtypen-Abweichung",
    "Raumtypen-Grundriss",
    "Raumtypen-Geschosstyp",
    "Raumtypen-Wand",
];
type R<T> = Result<T, String>;

const HOEHE: f64 = 2.60;
const fn hoch(x: f64, von: f64, bis: f64) -> Achse {
    (Pt { x, y: von }, Pt { x, y: bis })
}
const fn quer(y: f64, von: f64, bis: f64) -> Achse {
    (Pt { x: von, y }, Pt { x: bis, y })
}
const AUSSEN: [Achse; 4] = [quer(0., 0., 16.), hoch(16., 0., 8.), quer(8., 16., 0.), hoch(0., 8., 0.)];
const FLUR: Achse = quer(6., 0., 16.);
/// Wände des ersten Zimmers: zwei Trennwände, Rückwand und Türwand des Bads.
const TRENN: [Achse; 2] = [hoch(4., 0., 6.), hoch(8., 0., 6.)];
const BAD: [Achse; 2] = [quer(4., 4., 6.), hoch(6., 4., 6.)];
/// Je ein Punkt in Zimmer und Bad des Vorbilds.
pub(crate) const PUNKTE: [Pt; 2] = [Pt { x: 7., y: 2. }, Pt { x: 5., y: 5. }];

fn oeffnung(p: &mut Plan, achse: Achse, mitte: f64, bauart: &str, masse: [f64; 3]) -> R<()> {
    let [breite, hoehe, bruestung] = masse;
    let id = wand(p, achse)?;
    let abschnitte = vec![Abschnitt { wand: id, erste: mitte, abstand: 0., anzahl: 1 }];
    let bruestung = (bruestung > 0.).then_some(bruestung);
    let r = Reihe { bauart: Some(bauart.into()), breite: Some(breite), hoehe: Some(hoehe), bruestung, abschnitte, ..Default::default() };
    r.ausfuehren(p).map(|_| ())
}
/// Außenwände und Flurwand in drei Geschossen.
pub(crate) fn rohbau(p: &mut Plan, geschosse: usize) -> R<()> {
    zeichnen(p, HOEHE, &AUSSEN.map(|w| (w, 0.30)))?;
    zeichnen(p, HOEHE, &[(FLUR, 0.20)])?;
    let ids = alle(p, &AUSSEN)?;
    p.wandtyp_zuweisen("Außenwand 30", &aussenwand([10., 100., 180., 10.], System::Reinforced), &ids)?;
    let ids = alle(p, &[FLUR])?;
    p.wandtyp_zuweisen("Innenwand 20", &innenwand(12.5, 175.), &ids)?;
    if geschosse > 0 {
        p.create_building(None)?;
        for _ in 1..geschosse {
            p.create_building(Some(true))?;
        }
        geschoss(p, 0)?;
    }
    Ok(())
}
/// Zeichnet das Vorbild: ein Zimmer mit Bad, Fenster und zwei Türen.
pub(crate) fn vorbild(p: &mut Plan) -> R<()> {
    let waende: Vec<(Achse, f64)> = TRENN.iter().map(|w| (*w, 0.20)).chain(BAD.iter().map(|w| (*w, 0.10))).collect();
    zeichnen(p, HOEHE, &waende)?;
    let ids = alle(p, &TRENN)?;
    p.wandtyp_zuweisen("Innenwand 20", &innenwand(12.5, 175.), &ids)?;
    // Die 10 cm dicken Badwände bleiben ohne Schichten. Ein Wandtyp beginnt bei
    // 10 cm Tragschicht zuzüglich Putz.
    oeffnung(p, AUSSEN[0], 6., "fenster_dk", [1.40, 1.40, 0.90])?;
    oeffnung(p, FLUR, 7., "tuer_innen", [0.90, 2.10, 0.])?;
    oeffnung(p, BAD[1], 1., "tuer_innen", [0.80, 2.00, 0.])?;
    let angabe = |punkt: Pt, name: &str, belag: &str| {
        let mut a = Angabe::neu(0, Bezug::Punkt(punkt));
        (a.name, a.nutzung, a.bodenbelag) = (Some(name.into()), Some("Hotel".into()), Some(belag.into()));
        a
    };
    let raeume = vec![angabe(PUNKTE[0], "Zimmer", "Teppich"), angabe(PUNKTE[1], "Bad", "Fliesen")];
    Raumauftrag::Benennen { raeume }.ausfuehren(p).map(|_| ())
}
pub(crate) fn anlegen() -> Auftrag {
    Auftrag::Anlegen { name: "Zimmer".into(), geschoss: Some(0), quelle: Quelle::Raeume { punkte: PUNKTE.to_vec() } }
}
/// Zimmer ab den Westachsen. `true` steht für gespiegelt.
pub(crate) fn einsetzen(p: &mut Plan, ix: usize, zimmer: &[(f64, bool)]) -> R<()> {
    let typ = p.book.raumtypen.typen.get(&1).ok_or("Der Typ fehlt.")?;
    let lagen = zimmer.iter().map(|(x, m)| Lage::an_ecke(typ, Pt::new(*x, 0.), 0., *m)).collect();
    Auftrag::Einsetzen { typ: 1, geschoss: Some(ix), lagen }.ausfuehren(p).map(|_| ())
}
/// Zwölf Zimmer auf drei Geschossen, vier davon gespiegelt.
pub(crate) fn zwoelf(p: &mut Plan) -> R<()> {
    rohbau(p, 3)?;
    vorbild(p)?;
    anlegen().ausfuehren(p)?;
    einsetzen(p, 0, &[(0., false), (8., true), (12., true)])?;
    einsetzen(p, 1, &[(0., false), (4., false), (8., true), (12., true)])?;
    einsetzen(p, 2, &[(0., false), (4., false), (8., false), (12., false)])
}
/// Verbreitert die Zimmertür mit der Mitte bei `x` am Flur des Geschosses.
pub(crate) fn breite_tuer(p: &mut Plan, ix: usize, x: f64) -> R<u32> {
    geschoss(p, ix)?;
    let am_flur = |i: &&crate::kern::Item| i.kind == Kind::Door && ((i.a + i.b) * 0.5).dist(Pt::new(x, 6.)) < 1e-6;
    let id = p.doc.items.iter().find(am_flur).ok_or("Die Zimmertür fehlt.")?.id;
    let masse = oeffnung::Auftrag::Masse { id, bezug: oeffnung::Bezug::Rohbau, breite: Some(1.01), hoehe: None, bruestung: None };
    masse.ausfuehren(p)?;
    Ok(id)
}
/// Neues Fenster am Typ: 1,80 × 1,50 m mit 0,80 m Brüstung.
pub(crate) fn neues_fenster(p: &Plan) -> R<Auftrag> {
    let typ = p.book.raumtypen.typen.get(&1).ok_or("Der Typ fehlt.")?;
    let (teil, _) = typ.fenster().next().ok_or("Das Fenster fehlt.")?;
    let werte = Teilwerte { breite: Some(1.80), hoehe: Some(1.50), bruestung: Some(0.80), ..Teilwerte::default() };
    Ok(Auftrag::TeilAendern { typ: 1, teil, werte })
}

fn haus(p: &mut Plan) {
    technikbild::schliessen(p);
    p.entry.open = false;
    let mut q = leer("Zimmerhaus");
    zwoelf(&mut q).expect("Prüfhaus");
    breite_tuer(&mut q, 1, 7.).expect("Zimmertür");
    let (doc, mut book) = (q.doc.clone(), q.book.clone());
    book.meta = crate::ausgabe::Meta::project("Zimmerhaus");
    p.load_project(doc, book, "Zimmerhaus");
    p.ng.agenda = false;
    p.section.open = false;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.raumtypen = Default::default();
    haus(p);
    let start = if matches!(ix, 3..=5) { 1 } else { 0 };
    geschoss(p, start).expect("Geschoss");
    match ix {
        0 => p.raumtypen_oeffnen(None),
        1 => p.raumtypen_oeffnen(Some(Formular::anlegen(Some(PUNKTE[0])))),
        2 => p.raumtypen_oeffnen(Some(Formular::einsetzen(&p.book.raumtypen, 1))),
        3 => {
            let a = neues_fenster(p).expect("Auftrag");
            p.raumtypen_oeffnen(Some(Formular::Fest(a)));
        }
        4 => {
            let id = p.book.raumtypen.vorkommen.iter().find(|(_, v)| v.abweichend()).map(|(id, _)| *id);
            p.raumtypen_oeffnen(None);
            p.raumtypen_waehlen(id);
        }
        5 => {}
        7 => {
            let typ = &p.book.raumtypen.typen[&1];
            let badwand = |t: &crate::raumtypen::Teil| t.item().is_some_and(|i| i.kind == Kind::Wall && i.thick < 0.15);
            let teil = typ.teile.iter().find(|(_, t)| badwand(t)).map(|(nr, _)| *nr);
            let f = teil.and_then(|nr| Formular::teil(&p.book.raumtypen, 1, nr));
            p.raumtypen_oeffnen(f);
        }
        _ => {
            let a = Auftrag::Anlegen { name: "Regelgeschoss".into(), geschoss: Some(0), quelle: Quelle::Geschoss {} };
            p.raumtypen_oeffnen(Some(Formular::Fest(a)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_raumtypen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.raumtypen.open, ix != 5, "{name}");
        }
    }
}
