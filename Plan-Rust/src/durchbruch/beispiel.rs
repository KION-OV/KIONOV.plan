//! KOD-06 · Synthetischer Prüffall: Ein Kanal quert einen Träger. Die
//! Handrechnung steht in `Test/KOD-06/Durchbrueche.md`.
use super::{fenster::Schritt, *};
use crate::{
    kern::{Item, Kind},
    netze::gesamt::beispielstrecke,
    stuetze::{Querschnitt, Traeger},
};

const DATUM: &str = "2026-12-29";

/// Wand 6,00 × 2,80 × 0,24 m auf der Höhe `y`.
pub(super) fn wand(id: u32, y: f64) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(0., y),
        b: Pt::new(6., y),
        thick: 0.24,
        height: 2.8,
        ..Item::default()
    }
}
/// Zwei Wände, dazwischen ein Träger 0,30 × 0,50 m mit der Unterkante auf
/// 2,00 m. Ein Kanal 250 × 150 mm quert ihn bei X 2,00 auf 2,25 m Höhe.
pub(super) fn projekt() -> (Doc, Book, u32) {
    let doc = Doc { items: vec![wand(1, 0.), wand(2, 4.)] };
    let mut b = Book::default();
    b.meta = crate::ausgabe::Meta::project("Technikraum");
    let traeger = Traeger {
        id: 1,
        ebene: 0,
        a: Pt::new(0., 2.),
        b: Pt::new(6., 2.),
        querschnitt: Querschnitt::Rechteck { breite: 0.3, tiefe: 0.5 },
        unter_decke: 0.,
        stoff: "B".into(),
        typ: "T-STB30-50".into(),
        von: None,
        bis: None,
    };
    b.tragwerk.traeger.insert(1, traeger);
    let achse = [Pt::new(2., 0.5), Pt::new(2., 3.5)];
    let [_, _, kanal] = beispielstrecke(&mut b, "supply", 1, 0, achse, 2.25, [250., 150.]).expect("Prüffall");
    (doc, b, kanal)
}
pub(super) fn mass(breite: f64, hoehe: f64) -> Mass {
    Mass { breite, hoehe, ..Default::default() }
}
pub(super) fn anfordern(befund: &str, mass: Mass) -> Vorgang {
    Vorgang::Anfordern {
        befund: befund.into(),
        mass,
        grund: "Zuluft für den Technikraum".into(),
        person: "Prüfperson Technik".into(),
        datum: DATUM.into(),
    }
}
pub(super) fn zustimmen(anfrage: u32, mass: Option<Mass>) -> Vorgang {
    let (person, datum) = ("Prüfperson Tragwerk".into(), DATUM.into());
    Vorgang::Zustimmen { anfrage, mass, anmerkung: String::new(), person, datum }
}
pub(super) fn uebernehmen(anfrage: u32) -> Vorgang {
    Vorgang::Uebernehmen { anfrage, person: "Prüfperson Architektur".into(), datum: DATUM.into() }
}
/// Ein Träger, der 50 mm tiefer liegt.
pub(super) fn traeger_absenken(p: &mut Plan) -> R<()> {
    let mut b = p.book.clone();
    b.tragwerk.traeger.get_mut(&1).ok_or("Träger fehlt")?.unter_decke = 0.05;
    p.try_commit_all(p.doc.clone(), b, false)
}

impl Plan {
    /// Prüfbilder: neue Anfrage, Antwort des Tragwerks, hergestellte Öffnung,
    /// neue Prüfung nach einer Änderung und der Grundriss dazu.
    pub(crate) fn durchbruch_zeigen(&mut self, ix: usize) {
        let (doc, book, kanal) = projekt();
        self.load_project(doc, book, "Technikraum");
        self.entry.open = false;
        let befund = format!("ueberschneidung/{kanal}/traeger/1");
        let schritte = [anfordern(&befund, mass(350., 250.)), zustimmen(1, Some(mass(300., 200.))), uebernehmen(1)];
        let fertig = [0, 1, 3, 3, 3][ix.min(4)];
        for v in &schritte[..fertig] {
            v.ausfuehren(self).expect("Prüffall");
        }
        if ix == 3 {
            traeger_absenken(self).expect("Prüffall");
        }
        self.kollision_oeffnen(Some(befund.clone()));
        self.kollision_abwarten(std::time::Duration::from_secs(20));
        self.notice = None;
        let seite = &mut self.kollision.durchbruch;
        match ix {
            0 => seite.anfordern(&befund, &self.doc, &self.book).expect("Prüffall"),
            1 => seite.schritt(1, Schritt::Zustimmen, &self.book),
            2 | 3 => seite.zeigen(1),
            _ => {
                seite.zeigen(1);
                self.kollision.open = false;
            }
        }
    }
}
