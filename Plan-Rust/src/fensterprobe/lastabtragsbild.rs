//! STR-09 · Umbauzustände im echten Fenster, am erfundenen Referenzumbau. Eine
//! tragende Wand weicht einem Träger, zuerst ohne und dann mit Abfangung.
use super::technikbild;
use crate::{
    app::Plan,
    kern::Pt,
    mitrechnung::{dienst::Dienst, leiste::Feld},
    referenzgebaeude::{ausfuehren, geschoss, leer, wand, R},
    referenzumbau::{BESTAND, GEBAEUDE, NAME},
    tragwerksumbau::Auftrag,
};
use std::time::Duration;

pub(super) const NAMEN: [&str; 4] = [
    "Lastabtrag-ohne-Abfangung",
    "Lastabtrag-Hinweise",
    "Lastabtrag-mit-Abfangung",
    "Lastabtrag-Grundriss",
];

fn umbau(abfangen: bool) -> R<Box<Plan>> {
    let mut q = leer(NAME);
    ausfuehren(&mut q, &BESTAND)?;
    geschoss(&mut q, 0)?;
    let a = wand(&q, (Pt::new(0., 5.), Pt::new(12., 5.)))?;
    let mitte = Pt::new(9.5, 5.);
    let tuer = q.doc.items.iter().find(|i| i.host == a && ((i.a + i.b) * 0.5).dist(mitte) < 1e-3);
    let id = tuer.map(|i| i.id).ok_or("Die Tür fehlt.")?;
    crate::oeffnung::Auftrag::Entfernen { id }.ausfuehren(&mut q)?;
    q.umbau_teilabbruch(a, 8.5, 11.5)?;
    crate::stuetze::Auftrag::Traeger {
        ebene: 0,
        typ: "T-HEB300".into(),
        a: Pt::new(8.5, 5.),
        b: Pt::new(11.5, 5.),
        unter_decke: 0.,
    }
    .ausfuehren(&mut q)?;
    if abfangen {
        Auftrag::Vorschlagen {}.ausfuehren(&mut q)?;
    }
    Ok(q)
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.show_reference(&GEBAEUDE, umbau(ix >= 2).expect(NAME));
    p.mitrechnung.dienst = Dienst::default();
    p.perspective = false;
    p.fit = true;
    p.mitrechnung.sichtbar = true;
    p.mitrechnung.offen = (ix == 1).then_some(Feld::Hinweise);
    p.kennzahlen_abwarten(Duration::from_secs(60));
    if ix % 2 == 0 {
        p.tragwerksumbau.open = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zum_lastabtrag_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..600 {
                let _ = c.run(Default::default(), |c| p.ui(c));
                if ix % 2 == 1 || p.tragwerksumbau.fertig() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(p.tragwerksumbau.open, ix % 2 == 0, "{name}");
            assert_eq!(p.tragwerksumbau.fertig(), ix % 2 == 0, "{name}");
        }
    }
}
