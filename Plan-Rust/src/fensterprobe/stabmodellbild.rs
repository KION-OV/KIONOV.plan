//! STR-02, STR-05 · Stabmodell im echten Fenster, am erfundenen Referenzbüro
//! mit einem Unterzug zwischen zwei Stützen.
use super::technikbild;
use crate::{
    app::Plan,
    kern::Pt,
    referenzbuero::GEBAEUDE,
    referenzgebaeude::{bauen, R},
    stabmodell::Auftrag,
};

pub(super) const NAMEN: [&str; 3] = ["Stabmodell-Traeger", "Stabmodell-Stuetze", "Stabmodell-beweglich"];

fn buero(gehalten: bool) -> R<Box<Plan>> {
    let mut p = bauen(&GEBAEUDE)?;
    crate::stuetze::Auftrag::Traeger {
        ebene: 0,
        typ: "T-STB30-50".into(),
        a: Pt::new(24., 7.5),
        b: Pt::new(30., 7.5),
        unter_decke: 0.,
    }
    .ausfuehren(&mut p)?;
    Auftrag::Last {
        name: "Klimagerät".into(),
        bauteil: "T-01".into(),
        stelle: 3.,
        kraft_x: 0.,
        kraft_y: 0.,
        kraft_unten: 40.,
        veraenderlich: true,
        quelle: "Datenblatt".into(),
    }
    .ausfuehren(&mut p)?;
    if !gehalten {
        Auftrag::Halterung { ebene: 0, x: false, y: false }.ausfuehren(&mut p)?;
    }
    Ok(p)
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.show_reference(&GEBAEUDE, buero(ix < 2).expect("Referenzbüro mit Unterzug"));
    p.perspective = false;
    p.fit = true;
    p.stabmodell_vorfuehren(["traeger/1", "stuetze/1", "traeger/1"][ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zum_stabmodell_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            let _ = c.run(Default::default(), |c| p.ui(c));
            assert!(p.stabmodell.open, "{name}");
        }
    }
}
