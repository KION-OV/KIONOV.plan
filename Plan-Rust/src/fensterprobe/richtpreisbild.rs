//! KOS-01 · Richtpreise im echten Fenster: erster Start ohne Katalog, Suche
//! und Auswahl für ein Bauteil. Der gezeigte Katalog ist frei erfunden.
use crate::{
    app::Plan,
    mitrechnung::mengenliste::Einheit,
    richtpreise::{probe, Auswahl, Frage},
};
use eframe::egui::Context;

pub(super) const NAMEN: [&str; 3] = ["Richtpreise-Start", "Richtpreise-Suche", "Richtpreise-Auswahl"];

pub(super) fn screen(p: &mut Plan, c: &Context, bild: usize) {
    *p = Plan::new(c);
    super::startzustand(p);
    if bild == 0 {
        return p.open_richtpreise();
    }
    probe::geladen();
    if bild == 1 {
        return p.open_richtpreise();
    }
    p.richtpreise.waehlen(Auswahl {
        zweck: "probe".into(),
        titel: "Außenwand 1 · 25 cm".into(),
        frage: Frage {
            text: "Musterwand".into(),
            fuer: Some((Einheit::Quadratmeter, Some(0.25))),
            ..Default::default()
        },
    });
}
