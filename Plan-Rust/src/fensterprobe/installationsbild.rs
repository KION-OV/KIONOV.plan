//! PLN-19 · Installationspläne im echten Fenster. Alle Bilder zeigen das
//! Referenzwohnhaus mit dem Beispielnetz aus `Test/PLN-19/Handrechnung.md`.
use super::technikbild;
use crate::{
    app::Plan,
    ausfuehrung::installation::{beispiel, kennung, ELEKTRO, HEIZUNG, LUEFTUNG, SANITAER},
    planbuch::Auftrag,
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 4] =
    ["Installation-Elektro", "Installation-Sanitaer", "Installation-Heizung", "Installation-Lueftung"];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    p.show_reference(&GEBAEUDE, bauen(&GEBAEUDE).expect(NAME));
    p.perspective = false;
    let book = beispiel::angaben(&p.doc, &p.book).expect("Beispielnetz");
    p.try_commit_all(p.doc.clone(), book, false).expect("Leitungsnetz");
    let objekt = kennung(&p.book, 1);
    let art = [&ELEKTRO, &SANITAER, &HEIZUNG, &LUEFTUNG][ix];
    let blatt = Auftrag::Ausfuehrungsblatt { zeichnung: art.name.into(), gegenstand: objekt };
    blatt.ausfuehren(p).expect(NAMEN[ix]);
    p.blatt_oeffnen(&format!("{}-01", art.kuerzel)).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_installationsbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.sheets.open, "{name}");
        }
    }
}
