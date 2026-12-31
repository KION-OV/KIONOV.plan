//! KOD-04 bis KOD-06 · Modellstände, Kollisionen, Wartungsräume und
//! Durchbrüche im echten Fenster, mit den synthetischen Prüffällen aus den Handrechnungen.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 13] = [
    "Staende-Alle-Befunde",
    "Staende-Ersetzt",
    "Staende-Geaendert",
    "Kollisionen-Befunde",
    "Kollisionen-Grundriss",
    "Kollisionen-Ausnahme",
    "Kollisionen-Ausnahme-verfallen",
    "Kollisionen-Wartungsbereich",
    "Durchbruch-Anfrage",
    "Durchbruch-Tragwerk",
    "Durchbruch-Hergestellt",
    "Durchbruch-Neue-Pruefung",
    "Durchbruch-Grundriss",
];
/// Bilder zu KOD-04.
const STAENDE: usize = 3;
/// Erstes Bild zu KOD-06.
const DURCHBRUCH: usize = 8;

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.staende = Default::default();
    p.kollision = Default::default();
    if ix < STAENDE {
        p.staende_zeigen(ix);
    } else if ix >= DURCHBRUCH {
        p.durchbruch_zeigen(ix - DURCHBRUCH);
    } else {
        p.kollision_zeigen(ix - STAENDE);
    }
}

pub(super) const AUFZUG: [&str; 3] = [
    "Hotel-Aufzug-Kollision",
    "Hotel-Aufzug-Lage",
    "Hotel-Aufzug-Nebenraum",
];

/// BIM-28. Der Aufzug reicht von X 15,10 bis 16,90 und von Y 3,90 bis
/// 5,90 m. Dieselbe Leitung liegt zuerst mittig im Schacht, dann 3 m
/// weiter westlich im Technikraum. Nur die horizontale Lage ändert sich.
pub(super) fn hotel(p: &mut Plan, ix: usize, _breite: u32, dir: &std::path::Path) {
    use crate::{kern::Pt, kollision::Art, netze::gesamt::beispielstrecke};
    use std::time::Duration;

    fn stand(p: &mut Plan, belegt: bool, ort: &std::path::Path, tag: &str) -> Option<String> {
        p.kollision_abwarten(Duration::from_secs(30));
        let e = p.kollision.befunde(p.modellrevision()).expect("Aktuelle Kollisionsprüfung");
        assert_eq!(e.strecken, 1, "Ein Kabelweg");
        let mut treffer = e.befunde.iter().filter(|b| b.art == Art::Ueberschneidung);
        let gewaehlt = if belegt {
            let b = treffer.next().expect("Kabelweg im Personenaufzug");
            assert!(b.teile[1].0.starts_with("schacht/") && b.zustand.offen());
            assert_eq!(b.ix, 0);
            assert!((b.p.x - 16.).abs() < 1e-6 && (b.z - 1.20).abs() < 1e-6);
            Some(b.schluessel.clone())
        } else {
            None
        };
        assert!(treffer.next().is_none(), "Unzutreffende oder doppelte Überschneidung");
        // Bericht mit offenen Mindestabständen. Eine freie Führung ist
        // keine Bestätigung der Anforderungen an Abstände.
        let bericht = e.bericht(&p.book);
        assert!(!e.luecken.is_empty());
        assert!(e.text().contains("Nicht vollständig geprüft"));
        if matches!(tag, "Schacht" | "Technikraum") {
            if let Some(dir) = std::env::var_os("PLAN_TEST_KOLL_AUSGABE") {
                let pfad = std::path::Path::new(&dir).join(format!("{tag}.kplan"));
                assert!(!pfad.exists(), "Leeres Prüfverzeichnis für die Hotelfälle wählen");
                let gespeichert = crate::modellkern::save(&pfad, &p.doc, &p.book, None).unwrap();
                let (d, buch, stand) = crate::modellkern::load(&pfad).unwrap();
                assert_eq!(gespeichert.revision, stand);
                let erneut = crate::kollision::pruefen(&d,&buch,crate::kollision::Umfang::Alles,
                    &std::sync::atomic::AtomicBool::new(false)).unwrap();
                assert_eq!(erneut.bericht(&buch),bericht);
                println!("{tag} · Bericht nach Wiederöffnen des Hotels identisch");
            }
        }
        std::fs::write(ort.join(format!("{tag}.txt")), bericht).unwrap();
        gewaehlt
    }

    if ix == 1 {
        p.kollision_zur_fundstelle().expect("Aus dem gewählten Befund zum Grundriss");
        assert!(!p.kollision.open && !p.perspective);
        p.notice = None;
        return;
    }
    if ix == 2 {
        assert!(p.center.dist(Pt::new(16., 4.9)) < 1e-6 && p.scale > 0., "Fundstelle im Zentrum");
        p.kollision_oeffnen(None);
        assert!(p.kollision.open);
        p.kollision.open = false;
    }
    if ix == 0 {
        technikbild::schliessen(p);
        p.kollision = Default::default();
        super::hotelbild::screen(p, 3);
        p.single_plan();
        assert!(crate::netze::gesamt::strecken(&p.book).0.is_empty());
    }
    let mut b = p.book.clone();
    b.network = Default::default();
    let x = if ix == 0 { 16. } else { 13. };
    let punkte = [Pt::new(x, 4.2), Pt::new(x, 5.6)];
    beispielstrecke(&mut b, "power", 1, 0, punkte, 1.2, [60., 40.])
        .expect("Prüfleitung im Referenzhotel");
    p.try_commit_all(p.doc.clone(), b, false).expect("Leitung übernehmen");
    assert!(p.kollision.befunde(p.modellrevision()).is_none());
    let wahl = if ix == 0 {
        stand(p, true, dir, "Schacht")
    } else {
        stand(p, false, dir, "Technikraum");
        p.history(false);
        stand(p, true, dir, "Ruecknahme");
        p.history(true);
        stand(p, false, dir, "Wiederholen")
    };
    p.kollision_oeffnen(wahl);
    assert!(p.kollision.open);
    p.notice = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            // Bild 4 und 12 zeigen den Grundriss ohne geöffneten Bereich.
            assert_eq!(p.staende.open, ix < STAENDE, "{}", NAMEN[ix]);
            assert_eq!(p.kollision.open, ix >= STAENDE && ix != 4 && ix != 12, "{}", NAMEN[ix]);
        }
    }
}
