//! PLN-08 · Listen und Raumbuch im echten Fenster. Die Bilder zeigen den
//! Referenzumbau und ein Zimmer im Referenzhotel.
use super::technikbild;
use crate::{
    app::Plan,
    listen::{auftrag::Auftrag, zeilen, Art, Blattliste, Sicht, Vorgang},
    referenzgebaeude::bauen,
    referenzhotel, referenzumbau,
};

pub(super) const NAMEN: [&str; 7] = [
    "Listen-Raumbuch-Hotel",
    "Listen-Tueren-Endstand",
    "Listen-Tueren-Rueckbau",
    "Listen-Fenster-Neubau",
    "Listen-Bauteile",
    "Listen-Planblatt-Tueren",
    "Listen-Planblatt-Raumbuch",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.sheets.open = false;
    p.listen = Default::default();
    let g = if ix == 0 { &referenzhotel::GEBAEUDE } else { &referenzumbau::GEBAEUDE };
    let mut q = bauen(g).expect(g.name);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), g.name);
    p.perspective = false;
    p.fit = true;
    assert!(p.switch_floor(usize::from(ix == 0)));
    let (art, sicht) = match ix {
        0 | 6 => (Art::Raum, Sicht::Endstand),
        2 => (Art::Tuer, Sicht::Rueckbau),
        3 => (Art::Fenster, Sicht::Neubau),
        4 => (Art::Bauteil, Sicht::Endstand),
        _ => (Art::Tuer, Sicht::Endstand),
    };
    if ix >= 5 {
        Auftrag::AufBlaetter { liste: art, sicht, geschoss: None }.ausfuehren(p).expect("Liste auf Blatt");
        p.listenblatt_zeigen(Blattliste { art, sicht, geschoss: None, teil: 0 });
        return;
    }
    let liste = zeilen(&p.doc, &p.book, art);
    let zeile = match ix {
        0 => liste.iter().find(|z| z.nummer == "101"),
        1 => liste.iter().find(|z| z.vorgang == Vorgang::Ersetzt && z.objekt.is_some()),
        2 => liste.iter().find(|z| z.vorgang == Vorgang::Entfaellt),
        3 => liste.iter().find(|z| z.vorgang == Vorgang::Neu),
        _ => liste.iter().find(|z| z.objekt.is_some()),
    }
    .expect("Zeile")
    .clone();
    p.listen.zeigen(art, sicht);
    p.listen_zeigen(&zeile);
    p.listen.markieren(&zeile);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_listen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.sheets.open, ix >= 5, "{}", NAMEN[ix]);
            assert_eq!(p.listen.gewaehlt().is_some(), ix < 5, "{}", NAMEN[ix]);
        }
    }
}
