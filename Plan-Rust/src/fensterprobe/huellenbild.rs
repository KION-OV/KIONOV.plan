//! ENE-02, ENE-03 · Hüllflächen und Wärmebrücken im echten Fenster. Die Bilder
//! zeigen die Abnahmefälle aus `Test/ENE-02` und `Test/ENE-03`.
use super::technikbild;
use crate::{app::Plan, gebaeudehuelle::anschluesse::Anschlussart, zonen::pruefhaus};
use std::time::Duration;

pub(super) const NAMEN: [&str; 4] =
    ["Huelle-Flaechen", "Huelle-Anschluesse", "Huelle-Kennwert-Sockel", "Huelle-Offene-Punkte"];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.gebaeudehuelle = Default::default();
    p.entry.open = false;
    p.section.open = false;
    let (haus, name) = match ix {
        2 => (pruefhaus::zwei_raeume(), pruefhaus::ZWEI),
        _ => (pruefhaus::wohnhaus_mit_keller(), pruefhaus::WOHNHAUS),
    };
    let mut q = haus.expect(name);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), name);
    p.perspective = false;
    p.ng.stamps = true;
    p.ng.agenda = false;
    p.fit = true;
    if ix != 2 {
        assert!(p.switch_floor(1));
    }
    let bereich = [0, 1, 1, 2][ix];
    p.gebaeudehuelle.zeigen(bereich, None);
    p.huelle_abwarten(Duration::from_secs(60));
    if ix == 2 {
        let stand = p.gebaeudehuelle.stand().expect("Hülle");
        let sockel = stand.typen.iter().find(|t| t.art == Anschlussart::Sockel).expect("Sockel");
        p.gebaeudehuelle.zeigen(bereich, Some(sockel.kennung.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_huelle_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.gebaeudehuelle.fenster && p.gebaeudehuelle.stand().is_some(), "{}", NAMEN[ix]);
        }
    }
}
