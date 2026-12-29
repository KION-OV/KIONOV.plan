//! Haustechnik, Brandschutz, Wege und Anschlüsse im echten Fenster, mit
//! synthetischen Angaben. Jedes Bild beginnt mit dem neu geladenen Wohnhaus.
use super::fachbild;
use crate::{app::Plan, einstieg::Action, kern::Kind};

pub(super) const NAMEN: [&str; 22] = [
    "Kanalverlust",
    "Lueftungsgeraet",
    "Luftabgleich",
    "Warmwasser",
    "Zirkulation",
    "Schmutzwasser",
    "Elektrobemessung",
    "Heizlast",
    "Freie-Breiten",
    "Stufenloser-Weg",
    "Fluchtwege",
    "Abschottungen",
    "Anschluss-Abdichtung",
    "Anschluss-Befestigung",
    "Stromlaufplan",
    "Stromlaufplan-Lesbar",
    "Klemmenliste",
    "Strangschema",
    "Strangschema-Veraltet",
    "Strangschema-Schmutzwasser",
    "Heizflaechen",    // HEI-02
    "Schall-Luftnetz", // LUE-08
];

/// Schließt auch die Fenster, die `fachbild` nicht kennt.
fn wohnhaus(p: &mut Plan) {
    schliessen(p);
    fachbild::wohnhaus(p);
}
/// Gilt auch für die Bilder danach.
pub(super) fn schliessen(p: &mut Plan) {
    p.abwasser = Default::default();
    p.heizlast = Default::default();
    p.barrierefrei = Default::default();
    p.brandschutz = Default::default();
    p.anschlussdetail = Default::default();
    p.strangschema = Default::default(); // SAN-06
    p.papierplan = Default::default(); // ENT-04
}

/// SAN-06: Strangbeispiel mit einigen Nennweiten. `veraltet` ändert danach
/// das Leitungsnetz.
fn strangschema(p: &mut Plan, veraltet: bool) {
    let (d, mut b) = (p.doc.clone(), p.book.clone());
    b.network = crate::netze::trinkwasser::strangbeispiel(&b).expect("Strangbeispiel");
    p.try_commit_all(d, b, false).expect("Leitungsnetz");
    p.strangschema_beispiel(veraltet).expect("Angaben zum Schema");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    wohnhaus(p);
    match ix {
        0..=2 => {
            fachbild::kanaele(p);
            p.luft.kanalansicht_zeigen(ix + 1);
        }
        3 | 4 => {
            fachbild::trinkwassernetz(p);
            p.trinkwasser.warm_zeigen(ix == 4);
        }
        5 => p.run_entry_action(Action::Schmutzwasser),
        6 => {
            fachbild::stromkreise(p);
            p.elektro.bemessung_zeigen(1);
        }
        7 => p.run_entry_action(Action::Heizlast),
        8 | 9 => {
            p.run_entry_action(Action::Plan);
            p.run_entry_action(Action::Bewegungsflaechen);
            p.barrierefrei.wege_zeigen(ix == 9);
        }
        10 | 11 => {
            p.run_entry_action(Action::Plan);
            p.brandschutz.zeigen(ix == 11);
        }
        14..=16 => {
            fachbild::stromlaufplan(p); // ELT-09
            p.elektro.stromlauf_zeigen(2, ix - 14);
        }
        17 | 18 => strangschema(p, ix == 18),
        19 => {
            strangschema(p, false);
            p.strangschema_zeigen(54);
        }
        20 => p.heizflaechen_beispiel().expect("Heizflächen"), // HEI-02
        21 => {
            p.run_entry_action(Action::Luftkanaele);
            p.schall_beispiel().expect("Schall im Luftnetz"); // LUE-08
        }
        _ => {
            p.run_entry_action(Action::Plan);
            let fenster = p.doc.items.iter().find(|i| i.kind == Kind::Window);
            let id = fenster.expect("Fenster").id;
            p.anschlussdetail_oeffnen(id);
            p.anschlussdetail.paket_zeigen(ix == 13);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    /// Jedes Bild entsteht aus jedem anderen und öffnet genau sein Fenster.
    #[test]
    fn jedes_technikbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        let mut fehler = vec![];
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            let offen = [
                p.luft.pending() || p.luft.kanaele_offen(),
                p.trinkwasser.offen,
                p.abwasser.offen,
                p.elektro.open,
                p.heizlast.offen,
                p.barrierefrei.fenster,
                p.brandschutz.fenster,
                p.anschlussdetail.zeigt_etwas(),
                p.strangschema.open,
            ];
            let soll = [0, 0, 0, 1, 1, 2, 3, 4, 5, 5, 6, 6, 7, 7, 3, 3, 3, 8, 8, 8, 4, 0][ix];
            for (i, da) in offen.into_iter().enumerate() {
                if da != (i == soll) {
                    fehler.push(format!("{}: Fenster {i} offen {da}", NAMEN[ix]));
                }
            }
        }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
}
