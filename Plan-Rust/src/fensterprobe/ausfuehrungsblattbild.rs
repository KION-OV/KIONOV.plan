//! PLN-18 · Blattaufbau und offene Punkte im echten Fenster. Alle Bilder
//! zeigen das synthetische Musterhaus.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 5] = [
    "Ausfuehrungsblatt-Vorabzug",
    "Ausfuehrungsblatt-Planliste",
    "Ausfuehrungsblatt-Plankopf",
    "Ausfuehrungsblatt-Abgleich",
    "Ausfuehrungsblatt-Freigegeben",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    p.ausfuehrung_muster(ix >= 2).expect("Ausführungspläne");
    match ix {
        0 | 2 => p.ausfuehrung_zeigen(false),
        1 => p.ausfuehrung_zeigen(true),
        3 => p.ausfuehrung_abgleich_zeigen(),
        _ => p.ausfuehrung_freigeben_probe().and_then(|_| p.ausfuehrung_zeigen(true)),
    }
    .expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_ausfuehrungsblaetter_laesst_sich_herstellen() {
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
