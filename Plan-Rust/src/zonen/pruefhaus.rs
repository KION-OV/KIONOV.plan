//! Erfundene Fälle für Abnahme und Prüfbilder: zwei Räume mit gemeinsamer Wand
//! und Tür sowie das Referenzwohnhaus mit Keller. Maße und Handrechnung stehen
//! in `Test/ENE-01`.
use super::{Auftrag, Konditionierung};
use crate::{
    app::Plan,
    einheiten::Raumbezug,
    heizlast::{Kennwert, Luft, Quelle, Raumwerte},
    kern::Pt,
    lueftung,
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::{ausfuehren, leer, oeffnen, zeichnen, Achse, R},
    referenzwohnhaus::NEUBAU,
};

pub(crate) const ZWEI: &str = "Zwei Räume · Zonenprüfung";
pub(crate) const WOHNHAUS: &str = "Referenzwohnhaus · Zonenprüfung";

const fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
const AUSSEN: [Achse; 4] =
    [(pt(0., 0.), pt(8., 0.)), (pt(8., 0.), pt(8., 5.)), (pt(8., 5.), pt(0., 5.)), (pt(0., 5.), pt(0., 0.))];
const TRENNWAND: Achse = (pt(4., 0.), pt(4., 5.));
pub(crate) const RAUM_A: Pt = pt(2., 2.5);
pub(crate) const RAUM_B: Pt = pt(6., 2.5);

pub(crate) fn quelle() -> Quelle {
    Quelle { titel: "Beispielvorgabe".into(), stand: "Index A".into() }
}
pub(crate) fn bei(geschoss: usize, punkt: Pt) -> Raumbezug {
    Raumbezug { geschoss, raum: Bezug::Punkt(punkt) }
}

/// Wohnen und Bad nebeneinander, mit Tür in der Trennwand. Ohne Zonen.
pub(crate) fn zwei_raeume() -> R<Box<Plan>> {
    let mut p = leer(ZWEI);
    zeichnen(&mut p, 2.5, &AUSSEN.map(|w| (w, 0.3)))?;
    zeichnen(&mut p, 2.5, &[(TRENNWAND, 0.2)])?;
    oeffnen(&mut p, TRENNWAND, pt(4., 2.5), "tuer_innen")?;
    let raum = |punkt, nummer: &str, name: &str| {
        let mut a = Angabe::neu(0, Bezug::Punkt(punkt));
        a.nummer = Some(nummer.into());
        a.name = Some(name.into());
        a
    };
    let raeume = vec![raum(RAUM_A, "1", "Wohnen"), raum(RAUM_B, "2", "Bad")];
    let (rooms, _) = Raumauftrag::Benennen { raeume }.anwenden(&p.doc, &p.book)?;
    let mut b = p.book.clone();
    b.rooms = rooms;
    p.try_commit_all(p.doc.clone(), b, false)?;
    Ok(p)
}
/// Raumschlüssel an dieser Stelle.
pub(crate) fn raum(p: &Plan, geschoss: usize, punkt: Pt) -> R<String> {
    let orte = crate::einheiten::orte(&p.doc, &mut p.book.clone(), &[bei(geschoss, punkt)])?;
    Ok(orte.into_iter().next().ok_or("Raum fehlt.")?.key)
}
/// Zwei beheizte Zonen mit inneren Lasten, Zuluft im Wohnraum, Abluft im Bad
/// und Überströmung durch die Tür.
pub(crate) fn zwei_zonen() -> R<Box<Plan>> {
    let mut p = zwei_raeume()?;
    let (a, b) = (raum(&p, 0, RAUM_A)?, raum(&p, 0, RAUM_B)?);
    let menge = |wert| {
        let quelle = lueftung::Quelle { titel: "Beispielvorgabe".into(), stand: "Index A".into() };
        Some(lueftung::Sollwert { wert, quelle, eingabe: 1, flaeche: None })
    };
    let mut book = p.book.clone();
    let l = &mut book.lueftung;
    l.eingabe = 1;
    l.raeume.insert(a.clone(), lueftung::Raumluft { name: "Wohnen".into(), zuluft: menge(60.), abluft: None });
    l.raeume.insert(b.clone(), lueftung::Raumluft { name: "Bad".into(), zuluft: None, abluft: menge(60.) });
    // Die Überströmung ist vorgegeben. Aus den Raumwerten folgt sie nicht, weil
    // die Abluft im Wohnraum und die Zuluft im Bad offen sind.
    let (von, name) = (a.clone(), "Türspalt".into());
    let weg = lueftung::Weg { id: 1, von, nach: b, tuer: None, name, menge: menge(60.) };
    l.wege.insert(1, weg);
    book.heizung.eingabe = 1;
    let luft = Some(Luft::Luftwechsel { wert: Kennwert { wert: 0.5, quelle: quelle(), eingabe: 1 } });
    book.heizung.raeume.insert(a, Raumwerte { name: "Wohnen".into(), luft, ..Default::default() });
    p.try_commit_all(p.doc.clone(), book, false)?;
    for (name, punkt, last) in [("Wohnen", RAUM_A, 120.), ("Bad", RAUM_B, 80.)] {
        let raeume = vec![bei(0, punkt)];
        Auftrag::Anlegen { name: name.into(), konditionierung: Konditionierung::Beheizt, raeume }.ausfuehren(&mut p)?;
        Auftrag::InnereLast { raum: bei(0, punkt), wert: last, quelle: quelle() }.ausfuehren(&mut p)?;
    }
    Ok(p)
}

/// Neubau des Referenzwohnhauses ohne Zonen. Die Räume sind unbenannt.
pub(crate) fn wohnhaus() -> R<Box<Plan>> {
    let mut p = leer(WOHNHAUS);
    ausfuehren(&mut p, &NEUBAU)?;
    Ok(p)
}
/// Die drei Kellerräume im Untergeschoss.
pub(crate) const KELLER: [Pt; 3] = [pt(1.5, 1.8), pt(1.5, 4.7), pt(1.5, 7.5)];
/// Wohnhaus mit einer beheizten Zone und dem Keller als unbeheizter Zone.
pub(crate) fn wohnhaus_mit_keller() -> R<Box<Plan>> {
    let mut p = wohnhaus()?;
    Auftrag::VorschlagUebernehmen.ausfuehren(&mut p)?;
    let raeume = KELLER.map(|k| bei(0, k)).to_vec();
    Auftrag::Anlegen { name: "Keller".into(), konditionierung: Konditionierung::Unbeheizt, raeume }
        .ausfuehren(&mut p)?;
    Ok(p)
}
/// Ebenes Gelände 1,00 m unter dem Fußboden im Erdgeschoss.
#[cfg(test)]
pub(crate) fn gelaende() -> R<crate::gelaende::Site> {
    let punkte = [(-20., -20.), (40., -20.), (40., 40.), (-20., 40.)].map(|(x, y)| (pt(x, y), -1.));
    crate::gelaende::Site::aus_hoehen(&punkte, "Synthetische Aufnahme")
}
