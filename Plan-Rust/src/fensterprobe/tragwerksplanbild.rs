//! PLN-06 · Bewehrungs- und Montagepläne im echten Fenster. Alle Bilder zeigen
//! das Referenzwohnhaus mit synthetischen Bauteilen und einer Prüfdecke.
use super::technikbild;
use crate::{
    app::Plan,
    ausfuehrung::tragwerk::muster,
    kern::Pt,
    planbuch::Auftrag,
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 7] = [
    "Bewehrungsplan-Decke-unten",
    "Bewehrungsplan-Decke-oben",
    "Biegeliste-Decke",
    "Bewehrungsplan-ohne-Bewehrung",
    "Montageplan-Holz",
    "Montageplan-Stahl",
    "Bewehrungsplan-veraltet",
];
/// Erdgeschoss über dem Keller.
const EG: usize = 1;

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    p.show_reference(&GEBAEUDE, bauen(&GEBAEUDE).expect(NAME));
    p.perspective = false;
    let key = p.book.identity.key(&format!("slab/{EG}"));
    if matches!(ix, 0..=2 | 6) {
        muster::decke_bewehren(p, &key, [0.5, 0.5, 0.], true).expect("Prüfdecke");
    }
    if ix == 4 {
        muster::balkendecke(p, EG, None);
        muster::stuetze(p, 91, "S-BSH16", EG, Pt::new(1.5, 4.));
        muster::stuetze(p, 92, "S-BSH16", EG, Pt::new(5.5, 4.));
        muster::traeger(p, 91, "T-BSH16-32", EG, Pt::new(1.5, 4.), Pt::new(5.5, 4.));
    }
    if ix == 5 {
        muster::stuetze(p, 91, "S-HEA160", EG, Pt::new(1.5, 4.));
        muster::stuetze(p, 92, "S-HEA160", EG, Pt::new(5.5, 4.));
        muster::traeger(p, 91, "T-HEA240", EG, Pt::new(1.5, 4.), Pt::new(5.5, 4.));
    }
    let (zeichnung, gegenstand, nr) = match ix {
        0 | 6 => ("bewehrungsplan", format!("{key}|unten"), "BW-01"),
        1 => ("bewehrungsplan", format!("{key}|oben"), "BW-01"),
        2 => ("biegeliste", format!("{key}#0"), "BL-01"),
        3 => ("bewehrungsplan", key, "BW-01"),
        4 => ("montageplan_holz", format!("e{EG}"), "MH-01"),
        _ => ("montageplan_stahl", format!("e{EG}"), "MS-01"),
    };
    Auftrag::Ausfuehrungsblatt { zeichnung: zeichnung.into(), gegenstand }.ausfuehren(p).expect(NAMEN[ix]);
    if ix == 6 {
        let mut d = p.doc.clone();
        let wand = d.items.iter_mut().find(|i| i.kind == crate::kern::Kind::Wall).expect("Wand");
        wand.thick += 0.05;
        p.try_commit_all(d, p.book.clone(), false).expect("Wand");
    }
    p.blatt_oeffnen(nr).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_tragwerksplaene_laesst_sich_herstellen() {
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
