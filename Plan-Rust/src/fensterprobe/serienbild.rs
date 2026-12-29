//! DET-06 · Teilfreigabe einer Detailserie und versetzte Texte im Detail.
//! Beispielhaus mit zwölf Fenstern, alle Angaben sind synthetisch.
use super::technikbild;
use crate::{
    anschlussdetail::{gruppenlagen, Gruppe, Wahl},
    app::Plan,
    kern::Pt,
    text::{
        schild::{Ansicht, Handlage},
        Auftrag,
    },
};

pub(super) const NAMEN: [&str; 5] = [
    "Detailserie-Gruppen",
    "Detailserie-Lage-uebernommen",
    "Detailserie-Abhaengigkeit",
    "Detailserie-Angaben",
    "Detail-Texte-versetzt",
];
const FENSTER: u32 = 21;

fn waehlen(p: &mut Plan, g: Gruppe, wahl: Wahl) {
    let c = &p.campaign;
    let lagen = gruppenlagen(&c.gruppen.entscheide, &c.gruppen.vorschlaege(&p.ng.drafts, &c.chosen));
    let l = lagen.into_iter().find(|l| l.gruppe == g).expect("Gruppe der Serie");
    p.campaign.gruppen.entscheiden(&l, wahl);
    let e = p.campaign.gruppen.entscheide.entry(g).or_default();
    match wahl {
        Wahl::Uebernehmen => e.quelle = "Synthetisches Einbaublatt 7".into(),
        Wahl::Zurueckweisen => e.grund = "Falzmaß nicht belegt".into(),
        Wahl::Offen => {}
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.ng.open = false;
    p.anschlussdetail = Default::default();
    p.replace(crate::beispiel::haus(), "Haus am Hof");
    p.sample_connections();
    p.perspective = false;
    p.campaign.gruppen.name = "Probe Person".into();
    match ix {
        0 => {}
        1 => {
            waehlen(p, Gruppe::Lage, Wahl::Uebernehmen);
            waehlen(p, Gruppe::Daemmanschluss, Wahl::Zurueckweisen);
        }
        2 => {
            waehlen(p, Gruppe::Lage, Wahl::Zurueckweisen);
            waehlen(p, Gruppe::Daemmanschluss, Wahl::Uebernehmen);
            waehlen(p, Gruppe::Fensterbank, Wahl::Uebernehmen);
        }
        3 => p.serienangaben_oeffnen(FENSTER),
        _ => {
            p.campaign.open = false;
            versetzt(p);
            p.anschlussdetail_oeffnen(FENSTER);
        }
    }
}

/// Zwei Beschriftungen der Laibung im Maßstab 1:5 stehen 60 mm versetzt.
fn versetzt(p: &mut Plan) {
    let ansicht = Ansicht::Detail { fenster: FENSTER, schnitt: 1, massstab: 5 };
    for schluessel in ["detail:seite:innen", "detail:text:Rahmentiefe"] {
        let blatt = crate::planbuch::detailblatt(&p.doc, &p.book, FENSTER, 1, 5, 0).expect("Detail");
        let s = blatt.schilder.iter().find(|s| s.schluessel.as_deref() == Some(schluessel)).expect("Beschriftung");
        let ort = Pt::new(s.ort.x + 0.06, s.ort.y + 0.06);
        let lage = Handlage { ansicht, schild: schluessel.into(), anker: s.anker, ort };
        Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(p).expect("Handlage");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_serienbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.campaign.open, ix < 3, "{}", NAMEN[ix]);
            assert_eq!(p.anschlussdetail.zeigt_etwas(), ix >= 3, "{}", NAMEN[ix]);
            assert_eq!(p.book.texte.lagen.len(), if ix == 4 { 2 } else { 0 }, "{}", NAMEN[ix]);
        }
    }
}
