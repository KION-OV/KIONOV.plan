//! KOD-05 · Synthetischer Prüffall mit je einem Befund der drei Arten.
//! Die Handrechnung steht in `Test/KOD-05/Kollisionen.md`.
use super::*;
use crate::{
    kern::{Item, Kind},
    netze::gesamt::beispielstrecke,
    stuetze::{Kante, Querschnitt, Stuetze},
};

pub(super) fn quelle(titel: &str) -> Quelle {
    Quelle { titel: titel.into(), stand: "2026-12-29".into(), fundstelle: String::new() }
}
/// Nummern der Strecken und Anschlüsse des Prüffalls.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fall {
    pub kanal: u32,
    pub filter: u32,
    pub kabel: u32,
}
/// Filterzugang 0,80 × 0,90 × 2,00 m, 0,40 m rechts vom Anschluss.
pub(super) fn filterzugang(anschluss: u32) -> Wartungsbereich {
    Wartungsbereich {
        name: "Filter Zuluft".into(),
        zweck: "Filter wechseln".into(),
        ort: Ort::Anschluss(anschluss),
        richtung: 0.,
        versatz: 0.4,
        breite: 0.8,
        tiefe: 0.9,
        hoehe: 2.,
        unterkante: 0.,
        quelle: quelle("Synthetisches Datenblatt"),
    }
}

/// Zwei Wände, ein Kanal quer durch die erste, ein Kabelweg neben der zweiten
/// und eine Stütze vor dem Filter. Noch ohne Vorgaben.
pub(super) fn projekt() -> (Doc, Book, Fall) {
    let wand = |id: u32, y: f64| Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(0., y),
        b: Pt::new(6., y),
        thick: 0.24,
        height: 2.8,
        ..Item::default()
    };
    let doc = Doc { items: vec![wand(1, 0.), wand(2, 4.)] };
    let mut b = Book::default();
    b.meta = crate::ausgabe::Meta::project("Technikraum");
    let p = Pt::new;
    let [_, filter, kanal] =
        beispielstrecke(&mut b, "supply", 1, 0, [p(2., -2.), p(2., 2.)], 2.4, [250., 150.]).expect("Prüffall");
    let [_, _, kabel] =
        beispielstrecke(&mut b, "power", 1, 0, [p(1., 3.8), p(5., 3.8)], 2.4, [60., 40.]).expect("Prüffall");
    b.tragwerk.stuetzen.insert(1, stuetze(p(3., 2.2)));
    (doc, b, Fall { kanal, filter, kabel })
}
pub(super) fn stuetze(fuss: Pt) -> Stuetze {
    Stuetze {
        id: 1,
        ebene: 0,
        fuss,
        querschnitt: Querschnitt::Rechteck { breite: 0.3, tiefe: 0.3 },
        drehung: 0.,
        unten: Kante::GESCHOSS,
        oben: Kante::DECKE,
        stoff: "stahlbeton".into(),
        typ: "S-STB30".into(),
    }
}

/// Vorgaben des Prüffalls als einzelne Vorgänge.
pub(super) fn vorgaben(f: Fall) -> [Vorgang; 2] {
    [
        Vorgang::AbstandSetzen {
            netz: "power".into(),
            gegen: Gegen::Bauteil,
            mm: 100.,
            quelle: quelle("Synthetische Projektvorgabe"),
        },
        Vorgang::BereichSetzen { bereich: None, angabe: filterzugang(f.filter) },
    ]
}
pub(super) fn ausnahme(befund: String) -> Vorgang {
    Vorgang::AusnahmeEintragen {
        befund,
        begruendung: "Durchbruch mit der Tragwerksplanung abgestimmt".into(),
        beleg: quelle("Synthetisches Protokoll 7"),
        person: "Prüfperson A".into(),
        datum: "2026-12-29".into(),
    }
}

impl Plan {
    /// Prüfbilder: Befunde, Wartungsbereich im Plan, geprüfte Ausnahme,
    /// verfallene Ausnahme und Eingabe.
    pub(crate) fn kollision_zeigen(&mut self, ix: usize) {
        let (doc, book, f) = projekt();
        self.load_project(doc, book, "Technikraum");
        self.entry.open = false;
        for v in vorgaben(f) {
            v.ausfuehren(self).expect("Prüffall");
        }
        let schluessel = format!("{}/{}/{}", Art::Ueberschneidung.kennung(), f.kanal, self.book.identity.key("item/1"));
        if ix >= 2 {
            ausnahme(schluessel.clone()).ausfuehren(self).expect("Prüffall");
        }
        if ix == 3 {
            let mut doc = self.doc.clone();
            doc.items[0].b.x = 7.;
            self.try_commit_all(doc, self.book.clone(), false).expect("Prüffall");
        }
        self.kollision_oeffnen(Some(schluessel));
        self.kollision_abwarten(std::time::Duration::from_secs(20));
        self.notice = None;
        match ix {
            1 => self.kollision.open = false,
            4 => self.kollision.bereich_bearbeiten(1, &self.book),
            _ => {}
        }
    }
}
