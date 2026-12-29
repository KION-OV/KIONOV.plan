//! PLN-09 · Leistungsverzeichnis im echten Fenster am Neubau des
//! Referenzwohnhauses. Alle Preise sind erfunden.
use super::technikbild;
use crate::{
    app::Plan,
    kern::Pt,
    leistungsverzeichnis::{auftrag::Auftrag, fenster::Reiter, Gewerk},
    mitrechnung::{
        kosten::{auftrag as preise, typtitel, Ansatz, Preis},
        mengenliste::Einheit,
    },
    oeffnung,
    referenzgebaeude::{ausfuehren, geschoss, leer},
    referenzwohnhaus::{NAME, NEUBAU},
};

pub(super) const NAMEN: [&str; 3] = [
    "Leistungsverzeichnis-Holzwand",
    "Leistungsverzeichnis-Fenster",
    "Leistungsverzeichnis-Unterschiede",
];

/// Eigener Preis je m² für alle Typen einer Bauteilart.
fn eigener_preis(p: &mut Plan, art: &str, stoff: &str, leistung: &str, euro: f64) {
    for t in preise::typen(p).into_iter().filter(|t| t.starts_with(&format!("{art}|")) && typtitel(t).contains(stoff)) {
        let rate = crate::kosten::Rate {
            unit: Some(euro),
            currency: "EUR".into(),
            date: "2026-12-29".into(),
            source: "Erfundener Prüfpreis".into(),
            threshold: 0.,
        };
        let a = Ansatz {
            leistung: leistung.into(),
            preis: Preis::Eigen(rate),
            einheit: Einheit::Quadratmeter,
            aus: Einheit::Quadratmeter,
            faktor: Some(1.),
        };
        p.baukosten_aendern(&preise::Auftrag::Zuordnen { bauteiltyp: t, positionen: vec![a] }).expect("Preis");
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.sheets.open = false;
    p.costs.open = false;
    p.listen = Default::default();
    let mut q = leer(NAME);
    ausfuehren(&mut q, &NEUBAU).expect(NAME);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), NAME);
    eigener_preis(p, "wand/kern", "Brettsperrholz", "Holzwand liefern und montieren", 110.);
    eigener_preis(p, "oeffnung/fenster", "", "Fenster liefern und montieren", 480.);
    p.leistungen_oeffnen();
    let suche = if ix == 1 { "Fenster liefern" } else { "Holzwand liefern" };
    let position = |p: &Plan| {
        let v = p.leistungsverzeichnis();
        v.positionen.iter().find(|q| q.kurztext.contains(suche)).expect(suche).schluessel.clone()
    };
    let schluessel = position(p);
    if ix == 0 {
        let gewerk = Auftrag::Gewerk { position: schluessel.clone(), gewerk: Some(Gewerk::Holzbau) };
        // Der Vorschlag ist schon Holzbau. Als eigene Wahl zeigt das Bild den
        // Knopf zum Zurücksetzen.
        gewerk.ausfuehren(p).expect("Gewerk");
    }
    if ix == 2 {
        Auftrag::StandFesthalten { name: "Vorentwurf".into() }.ausfuehren(p).expect("Stand");
        geschoss(p, 2).expect("Obergeschoss");
        let mitte = Pt::new(1.8, 0.);
        let trifft = |i: &&crate::kern::Item| i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(mitte) < 1e-3;
        let id = p.doc.items.iter().find(trifft).expect("Fenster").id;
        let breiter = oeffnung::Auftrag::Masse {
            id,
            bezug: Default::default(),
            breite: Some(2.01),
            hoehe: None,
            bruestung: None,
        };
        breiter.ausfuehren(p).expect("Breite");
    }
    p.leistung_zeigen(&schluessel, None).expect("Position");
    let stand = (ix == 2).then_some("Vorentwurf");
    p.leistungen.zeigen(if ix == 2 { Reiter::Unterschiede } else { Reiter::Positionen }, stand);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_leistungsverzeichnisses_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.leistungen.fenster && p.leistungen.gewaehlt().is_some(), "{name}");
            assert!(p.leistungen.verzeichnis().netto > 0, "{name}");
        }
    }
}
