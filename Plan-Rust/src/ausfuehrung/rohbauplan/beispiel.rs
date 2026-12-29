//! Synthetisches Prüfhaus für Tests und Prüfbilder. Maße und Sollwerte stehen
//! in `Test/PLN-15/Handrechnung.md`.
use crate::{
    app::Plan,
    baukoerper::gruendung::{Base, Footing, Form, Step},
    detail::Book,
    durchbruch::{Mass, Vorgang},
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    netze::gesamt::{beispielsteig, beispielstrecke},
    stuetze::{Kante, Querschnitt, Stuetze, Traeger},
    teilgeschoss::{Art, Bereich},
};

const DATUM: &str = "2026-12-29";

fn modell() -> (Doc, Book) {
    let p = Pt::new;
    let wand = |(i, (a, b)): (usize, (Pt, Pt))| Item {
        id: i as u32 + 1,
        kind: Kind::Wall,
        a,
        b,
        thick: 0.24,
        height: 2.6,
        ..Item::default()
    };
    let achsen = [
        (p(0.12, 0.12), p(7.88, 0.12)),
        (p(7.88, 0.12), p(7.88, 5.88)),
        (p(7.88, 5.88), p(0.12, 5.88)),
        (p(0.12, 5.88), p(0.12, 0.12)),
        (p(5., 0.12), p(5., 5.88)),
    ];
    let doc = Doc { items: achsen.into_iter().enumerate().map(wand).collect() };
    let mut h = House::new(&doc).expect("Umriss");
    h.add(&doc, true).expect("Geschoss");
    h.levels[0].plate.slab = 0.25;
    h.levels[1].plate.slab = 0.2;
    // Ohne Wandaufbau gibt es keinen Randbeton. Die Platten reichen deshalb
    // selbst bis zur Außenkante.
    let aussen = vec![p(0., 0.), p(8., 0.), p(8., 6.), p(0., 6.)];
    h.levels.iter_mut().for_each(|f| f.plate.outline = aussen.clone());
    h.roof.outline = aussen;
    h.check(&doc).expect("Prüfhaus");
    let mut b = Book { house: Some(h), ..Default::default() };
    b.meta = crate::ausgabe::Meta::project("Prüfhaus Rohbau");
    b.tragwerk.traeger.insert(
        1,
        Traeger {
            id: 1,
            ebene: 0,
            a: p(0.24, 3.),
            b: p(4.88, 3.),
            querschnitt: Querschnitt::Rechteck { breite: 0.3, tiefe: 0.5 },
            unter_decke: 0.,
            stoff: "B".into(),
            typ: "T-STB30-50".into(),
            von: None,
            bis: None,
        },
    );
    b.tragwerk.stuetzen.insert(
        1,
        Stuetze {
            id: 1,
            ebene: 0,
            fuss: p(2.56, 3.),
            querschnitt: Querschnitt::Rechteck { breite: 0.3, tiefe: 0.3 },
            drehung: 0.,
            unten: Kante::GESCHOSS,
            oben: Kante::DECKE,
            stoff: "B".into(),
            typ: "S-STB30".into(),
        },
    );
    let kontur = vec![p(6., 1.), p(7., 1.), p(7., 3.4), p(6., 3.4)];
    b.teilebenen.bereiche.insert(1, Bereich { id: 1, art: Art::Luftraum, ebene: 0, bis: 1, kontur });
    (doc, b)
}

/// Tragfunktion der Wände, Fundamente und Höhe von ±0,00. Dauerhafte
/// Kennungen gibt es erst nach dem Laden.
fn belegen(b: &mut Book) {
    for id in 1..=5 {
        let angabe = crate::tragangaben::Angabe {
            tragend: true,
            quelle: "Prüfannahme".into(),
            stand: DATUM.into(),
        };
        b.tragangaben.liste.insert(crate::tragangaben::wand(b, id), angabe);
    }
    let base = Base::floor(b, 0);
    b.volumes.footings.bases.push(base.clone());
    let p = Pt::new;
    let streifen = [
        (p(-0.13, 0.12), p(8.13, 0.12)),
        (p(-0.13, 5.88), p(8.13, 5.88)),
        (p(0.12, 0.37), p(0.12, 5.63)),
        (p(7.88, 0.37), p(7.88, 5.63)),
    ];
    for (i, (von, bis)) in streifen.into_iter().enumerate() {
        let mut f = Footing::new(base.clone(), Form::Strip, von, bis, format!("SF {:02}", i + 1));
        (f.width, f.depth) = (0.5, 0.8);
        if i == 1 {
            f.steps.push(Step { at: 4., depth: 1.1 });
        }
        b.volumes.footings.items.push(f);
    }
    let mut f = Footing::new(base, Form::Pad, p(2.06, 3.), p(3.06, 3.), "EF 01".into());
    (f.width, f.depth) = (1., 0.5);
    b.volumes.footings.items.push(f);
    let mut site = serde_json::to_value(&b.site).expect("Standort");
    site["datum"] = serde_json::json!(412.3);
    b.site = serde_json::from_value(site).expect("Projektnull");
}

/// Leitung und Überschneidung mit einem Bauteil, noch ohne Anfrage. Liefert
/// die Kennung des Befunds.
fn leitungen(b: &mut Book) -> [String; 2] {
    let steig = beispielsteig(b, "supply", Pt::new(2., 1.5), 0, 1., [250., 150.]).expect("Steigleitung")[2];
    let achse = [Pt::new(4., 2.24), Pt::new(5.6, 2.24)];
    let kanal = beispielstrecke(b, "extract", 2, 0, achse, 2.3, [350., 200.]).expect("Kanal")[2];
    let befund = |strecke: u32, objekt: String| format!("ueberschneidung/{strecke}/{objekt}");
    [befund(steig, b.identity.key("slab/1")), befund(kanal, b.identity.key("item/5"))]
}

/// Lädt das Prüfhaus. `DB-01` liegt in der Decke, `DB-02` in Wand W-05. Mit
/// `fertig` hat das Tragwerk zugestimmt, und die Öffnungen sind im Modell.
pub(crate) fn laden(p: &mut Plan, fertig: bool) {
    let (doc, book) = modell();
    p.load_project(doc, book, "Prüfhaus Rohbau");
    p.entry.open = false;
    let mut b = p.book.clone();
    belegen(&mut b);
    let befunde = leitungen(&mut b);
    p.try_commit_all(p.doc.clone(), b, false).expect("Prüfhaus");
    for (i, befund) in befunde.into_iter().enumerate() {
        let anfrage = i as u32 + 1;
        let (breite, hoehe) = [(300., 200.), (400., 250.)][i];
        let (person, datum) = ("Prüfperson".to_owned(), DATUM.to_owned());
        let mut schritte = vec![Vorgang::Anfordern {
            befund,
            mass: Mass { breite, hoehe, ..Default::default() },
            grund: "Lüftung".into(),
            person: person.clone(),
            datum: datum.clone(),
        }];
        if fertig {
            schritte.push(Vorgang::Zustimmen {
                anfrage,
                mass: None,
                anmerkung: String::new(),
                person: person.clone(),
                datum: datum.clone(),
            });
            schritte.push(Vorgang::Uebernehmen { anfrage, person, datum });
        }
        for s in schritte {
            s.ausfuehren(p).expect("Durchbruch");
        }
    }
    p.notice = None;
}
