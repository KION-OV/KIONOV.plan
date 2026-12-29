//! PLN-10 · Kostenfortschreibung im echten Fenster am Neubau des
//! Referenzwohnhauses. Alle Preise, Kurse und Budgets sind erfunden. Denselben
//! Ablauf rechnet `Test/PLN-10/Pruefblatt.csv` von Hand nach.
use super::technikbild;
use crate::{
    app::Plan,
    kern::{Kind, Pt},
    kostenfortschreibung::{auftrag::Auftrag, fenster::Reiter},
    mitrechnung::{
        kosten::{auftrag as preise, typtitel, Ansatz, Preis},
        mengenliste::Einheit,
    },
    oeffnung,
    referenzgebaeude::{ausfuehren, geschoss, leer},
    referenzwohnhaus::{NAME, NEUBAU},
};

pub(super) const NAMEN: [&str; 5] = [
    "Kostenfortschreibung-Vergleich",
    "Kostenfortschreibung-Entfallen",
    "Kostenfortschreibung-Staende",
    "Kostenfortschreibung-Budget",
    "Kostenfortschreibung-Budget-ueberschritten",
];

/// Name des früheren Stands.
pub(crate) const FRUEHER: &str = "Vorentwurf";
pub(crate) const HOLZWAND: &str = "Holzwand liefern und montieren";
pub(crate) const FENSTER: &str = "Fenster liefern und montieren";
/// Holzwände des Obergeschosses. Der Anbau hat 100 mm und bleibt ohne Preis.
const HOLZ: &str = "Brettsperrholz · 120 mm";
const OG: usize = 2;

/// Eigene Preise je m² für alle Typen einer Bauteilart: Leistung, Preis und
/// Währung.
pub(crate) fn eigene_preise(p: &mut Plan, art: &str, stoff: &str, liste: &[(&str, f64, &str)]) {
    let ansatz = |(leistung, preis, waehrung): &(&str, f64, &str)| Ansatz {
        leistung: (*leistung).into(),
        preis: Preis::Eigen(crate::kosten::Rate {
            unit: Some(*preis),
            currency: (*waehrung).into(),
            date: "2026-12-29".into(),
            source: "Erfundener Prüfpreis".into(),
            threshold: 0.,
        }),
        einheit: Einheit::Quadratmeter,
        aus: Einheit::Quadratmeter,
        faktor: Some(1.),
    };
    for t in preise::typen(p).into_iter().filter(|t| t.starts_with(&format!("{art}|")) && typtitel(t).contains(stoff)) {
        let positionen = liste.iter().map(ansatz).collect();
        p.baukosten_aendern(&preise::Auftrag::Zuordnen { bauteiltyp: t, positionen }).expect("Preis");
    }
}
/// Nordfenster im Obergeschoss bei x 1,80.
pub(crate) fn nordfenster(p: &mut Plan) -> u32 {
    geschoss(p, OG).expect("Obergeschoss");
    let mitte = Pt::new(1.8, 0.);
    let trifft = |i: &&crate::kern::Item| i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(mitte) < 1e-3;
    p.doc.items.iter().find(trifft).expect("Fenster").id
}
/// Früherer Stand: Fenster 480, Holzwand 110 und Schutzfolie 3 EUR je m².
pub(crate) fn frueher(p: &mut Plan) {
    eigene_preise(p, "oeffnung/fenster", "", &[(FENSTER, 480., "EUR")]);
    eigene_preise(p, "wand/kern", HOLZ, &[(HOLZWAND, 110., "EUR"), ("Schutzfolie auf der Baustelle", 3., "EUR")]);
}
/// Heute: Nordfenster 2,01 statt 1,51 m breit, Fenster 490 EUR, Anstrich mit
/// 12 EUR neu, Schutzfolie entfallen.
pub(crate) fn spaeter(p: &mut Plan) {
    let id = nordfenster(p);
    let breiter = oeffnung::Auftrag::Masse {
        id,
        bezug: Default::default(),
        breite: Some(2.01),
        hoehe: None,
        bruestung: None,
    };
    breiter.ausfuehren(p).expect("Breite");
    eigene_preise(p, "oeffnung/fenster", "", &[(FENSTER, 490., "EUR")]);
    eigene_preise(p, "wand/kern", HOLZ, &[(HOLZWAND, 110., "EUR"), ("Anstrich der Holzwand", 12., "EUR")]);
}
pub(crate) fn festhalten(p: &mut Plan, name: &str) {
    Auftrag::StandFesthalten { name: name.into(), variante: None }.ausfuehren(p).expect("Stand");
}
/// Entfernt das Nordfenster ganz.
pub(crate) fn ohne_nordfenster(p: &mut Plan) {
    let id = nordfenster(p);
    let mut d = p.doc.clone();
    d.items.retain(|i| i.id != id || i.kind == Kind::Wall);
    let b = p.book.clone();
    p.try_commit_all(d, b, false).expect("Fenster entfernen");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.sheets.open = false;
    p.costs.open = false;
    p.listen = Default::default();
    p.leistungen = Default::default();
    let mut q = leer(NAME);
    ausfuehren(&mut q, &NEUBAU).expect(NAME);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), NAME);
    frueher(p);
    let auf = |nebenkosten| preise::Auftrag::Aufschlaege { nebenkosten: Some(nebenkosten), mehrwertsteuer: Some(10.) };
    p.baukosten_aendern(&auf(8.)).expect("Aufschläge");
    festhalten(p, FRUEHER);
    if ix == 1 {
        ohne_nordfenster(p);
    } else {
        spaeter(p);
        p.baukosten_aendern(&auf(10.)).expect("Aufschläge");
    }
    let budget = |betrag| Auftrag::Budget { betrag: Some(betrag), mit_aufschlaegen: true };
    match ix {
        2 => festhalten(p, "Entwurf"),
        3 => {
            eigene_preise(p, "wand/kern", HOLZ, &[(HOLZWAND, 110., "CHF")]);
            budget(40_000.).ausfuehren(p).expect("Budget");
        }
        4 => {
            budget(30_000.).ausfuehren(p).expect("Budget");
        }
        _ => {}
    }
    p.fortschreibung_oeffnen();
    p.fortschreibung.reiter = match ix {
        2 => Reiter::Staende,
        3 | 4 => Reiter::Budget,
        _ => Reiter::Vergleich,
    };
    if ix < 2 {
        aenderung_zeigen(p, FENSTER);
    }
}
/// Klickt auf das Bauteil mit dem größten Unterschied. Eine Leistung kann in
/// mehreren Positionen stehen, etwa je Fensterart.
pub(crate) fn aenderung_zeigen(p: &mut Plan, position: &str) {
    let lv = p.leistungen_rechnen(false);
    let v = p.fortschreibung.vergleichen(&lv, &p.book).expect("Vergleich");
    let v = (*v).as_ref().expect("Vergleich");
    let hier = v.posten.iter().filter(|q| q.kurztext.contains(position));
    let teile = hier.flat_map(|q| q.teile.iter().map(move |t| (q, t)));
    let (q, t) = teile.max_by_key(|(_, t)| t.anteile.summe().abs()).expect(position);
    p.kostenaenderung_zeigen(q, t).expect("Bauteil");
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_kostenfortschreibung_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.fortschreibung.fenster, "{name}");
            assert_eq!(p.fortschreibung.frueher.is_some(), ix == 1, "{name}");
        }
    }
}
