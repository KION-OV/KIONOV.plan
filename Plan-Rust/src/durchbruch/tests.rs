//! KOD-06 · Sollwerte stehen in `Test/KOD-06/Durchbrueche.md` und sind vor dem
//! ersten Lauf von Hand gerechnet.
use super::{
    beispiel::{anfordern, mass, projekt, traeger_absenken, uebernehmen, wand, zustimmen},
    *,
};
use crate::{
    agent::fachauftraege::probe::{ablauf, operation, Fall},
    fensterprobe::erschliessungsbild as haus,
    kern::{Item, Kind},
    kollision::{pruefen, Ergebnis, Umfang, Zustand},
    netze::gesamt::{beispielsteig, beispielstrecke, groesse},
    stuetze::Hoehen,
};
use eframe::egui::Context;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Duration};

fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
fn laden(d: Doc, b: Book) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d, b, "Technikraum");
    p.entry.open = false;
    p.konto.ohne_ki();
    p
}
fn fall() -> (Box<Plan>, u32, String) {
    let (d, b, kanal) = projekt();
    (laden(d, b), kanal, format!("ueberschneidung/{kanal}/traeger/1"))
}
fn alles(p: &Plan) -> Ergebnis {
    pruefen(&p.doc, &p.book, Umfang::Alles, &AtomicBool::new(false)).unwrap()
}
fn schluessel(p: &Plan) -> Vec<String> {
    alles(p).befunde.iter().map(|b| b.schluessel.clone()).collect()
}
fn zustand(p: &Plan) -> Stand {
    stand(1, &p.doc, &p.book).unwrap()
}
fn tu(p: &mut Plan, v: Vorgang) {
    v.ausfuehren(p).unwrap();
}
fn nein(p: &Plan, v: Vorgang) -> String {
    v.anwenden(&p.doc, &p.book).unwrap_err()
}
/// Anfrage, Korrektur und Übernahme am Träger.
fn hergestellt() -> (Box<Plan>, u32, String) {
    let (mut p, kanal, befund) = fall();
    tu(&mut p, anfordern(&befund, mass(350., 250.)));
    tu(&mut p, zustimmen(1, Some(mass(300., 200.))));
    tu(&mut p, uebernehmen(1));
    (p, kanal, befund)
}
/// Stellt eine angefragte Öffnung ohne Korrektur her.
fn herstellen(p: &mut Plan, befund: &str, m: Mass) -> u32 {
    tu(p, anfordern(befund, m));
    let id = p.book.durchbruchsanfragen.zaehler;
    tu(p, zustimmen(id, None));
    tu(p, uebernehmen(id));
    id
}
/// Für die Prüfung der 3D-Ansicht: Öffnung in der ersten geraden Wand.
pub(crate) fn wand_oeffnen(p: &mut Plan) {
    let offen = |i: &&Item| p.book.glaswaende.zu(i.id).is_none() && !p.book.volumes.forms.0.contains_key(&i.id);
    let w = p.doc.items.iter().filter(|i| i.kind == Kind::Wall).find(offen).expect("Wand").clone();
    let u = geometrie::richtung(w.a, w.b);
    let lage = Lage { p: w.a + u * 0.5, z: 0.3, breite: 0.2, hoehe: 0.2 };
    let uebernommen = Vermerk { person: "Prüfperson".into(), datum: "2026-12-29".into() };
    p.book.durchbrueche.0.insert(1, Durchbruch { bauteil: Bauteil::Wand(w.id), lage, uebernommen });
}

/// Technik fordert an, Tragwerk korrigiert, Architektur übernimmt. Danach
/// ändert sich der Träger. Jeder Schritt lässt sich zurücknehmen.
#[test]
fn abnahme_traeger() {
    let (mut p, _, befund) = fall();
    assert_eq!(schluessel(&p), [befund.clone()]);
    // Der Kanal ist 250 × 150 mm groß und quert rechtwinklig.
    assert_eq!(vorschlag(&befund, &p.doc, &p.book).unwrap(), mass(250., 150.));
    let h = Hoehen::aus(&p.book);
    let abzug = |p: &Plan| traegerabzug(&p.book, &p.book.tragwerk.traeger[&1], &h);

    let schritte = p.back.len();
    tu(&mut p, anfordern(&befund, mass(350., 250.)));
    assert_eq!((zustand(&p), p.back.len()), (Stand::Angefragt, schritte + 1));
    let a = p.book.durchbruchsanfragen.liste[&1].clone();
    let lage = a.lage(1, &a.mass, &p.doc, &p.book).unwrap();
    assert_eq!(a.gewerk(&p.book), Some("Zuluft"));
    assert_eq!(a.gewerk(&Book::default()), None);
    // 2,125 bis 2,375 m.
    nah(lage.z - lage.hoehe / 2., 2.125);
    nah(lage.z + lage.hoehe / 2., 2.375);
    assert!(p.book.durchbrueche.leer() && abzug(&p) == 0., "Eine Anfrage ändert das Modell nicht");

    tu(&mut p, zustimmen(1, Some(mass(300., 200.))));
    assert_eq!((zustand(&p), p.back.len()), (Stand::Zugestimmt, schritte + 2));
    let a = p.book.durchbruchsanfragen.liste[&1].clone();
    assert_eq!((a.mass, a.gilt()), (mass(350., 250.), mass(300., 200.)));
    assert!(p.book.durchbrueche.leer() && abzug(&p) == 0., "Auch die Zustimmung ändert das Modell nicht");
    assert_eq!(schluessel(&p), [befund.clone()]);

    tu(&mut p, uebernehmen(1));
    assert_eq!((zustand(&p), p.back.len()), (Stand::Hergestellt, schritte + 3));
    let x = p.book.durchbrueche.0[&1].clone();
    assert!(x.lage.p.dist(Pt::new(2., 2.)) < 1e-6, "{x:?}");
    nah(x.lage.z - x.lage.hoehe / 2., 2.15);
    nah(x.lage.z + x.lage.hoehe / 2., 2.35);
    let teil = Teil::neu(&x.bauteil, &p.doc, &p.book).unwrap();
    let (flaeche, volumen) = teil.abzug(&x.lage);
    nah(flaeche, 0.06);
    nah(volumen, 0.018);
    let angaben = teil.angaben(&x.lage);
    assert_eq!((angaben[0].1.as_str(), angaben[1].1.as_str()), ("150 mm", "150 mm"));
    nah(p.book.tragwerk.traeger[&1].volumen() - abzug(&p), 0.882);
    // Dieselbe Menge steckt im 3D-Körper.
    let stuecke = traegerstuecke(&p.book, &p.book.tragwerk.traeger[&1], &h).unwrap();
    nah(stuecke.iter().map(|([v, b], q)| (b - v) * crate::platte::flaeche(q)).sum(), 0.882);
    assert!(schluessel(&p).is_empty(), "Der hergestellte Durchbruch ist keine Überschneidung mehr");

    traeger_absenken(&mut p).unwrap();
    let Stand::NeuPruefen(wer) = zustand(&p) else { panic!("{:?}", zustand(&p)) };
    assert!(wer.len() == 1 && wer[0].contains("T-01") && wer[0].ends_with("geändert"), "{wer:?}");
    assert_eq!(schluessel(&p), [befund.clone()], "Die Stelle steht wieder in der Prüfung");
    assert!(alles(&p).befunde[0].zustand.offen());
    assert!(nein(&p, uebernehmen(1)).contains("erneut zustimmen"));

    // Rücknahme in umgekehrter Reihenfolge.
    let mut jeder = |soll: Option<Stand>, offen: bool| {
        p.history(false);
        assert_eq!(stand(1, &p.doc, &p.book), soll);
        assert_eq!(p.book.durchbrueche.leer(), !offen);
    };
    jeder(Some(Stand::Hergestellt), true);
    jeder(Some(Stand::Zugestimmt), false);
    jeder(Some(Stand::Angefragt), false);
    jeder(None, false);
    for _ in 0..3 {
        p.history(true);
    }
    assert_eq!(zustand(&p), Stand::Hergestellt);
}

/// Nach der Änderung entscheidet das Tragwerk erneut.
#[test]
fn erneute_zustimmung_und_uebernahme() {
    let (mut p, _, _) = hergestellt();
    traeger_absenken(&mut p).unwrap();
    tu(&mut p, zustimmen(1, None));
    // Die Lage gilt jetzt für die angefragte Größe, das Modell hat noch die alte.
    assert_eq!(zustand(&p), Stand::Zugestimmt);
    tu(&mut p, uebernehmen(1));
    assert_eq!(zustand(&p), Stand::Hergestellt);
    nah(p.book.durchbrueche.0[&1].lage.breite, 0.35);
}

#[test]
fn zustimmung_verfaellt_mit_leitung_und_bauteil() {
    type Aenderung = fn(&mut Doc, &mut Book, u32);
    let faelle: [(&str, Aenderung); 5] = [
        ("Größe des Kanals", |_, b, k| groesse(b, k, [200., 150.])),
        ("Kanal fehlt", |_, b, _| b.network = Default::default()),
        ("Querschnitt", |_, b, _| {
            b.tragwerk.traeger.get_mut(&1).unwrap().querschnitt = crate::stuetze::Querschnitt::Rechteck { breite: 0.3, tiefe: 0.6 }
        }),
        ("Baustoff", |_, b, _| b.tragwerk.traeger.get_mut(&1).unwrap().stoff = crate::stuetze::STAHL.into()),
        ("Träger fehlt", |_, b, _| b.tragwerk.traeger.clear()),
    ];
    let (mut p, kanal, _) = hergestellt();
    for (name, aendern) in faelle {
        let (mut d, mut b) = (p.doc.clone(), p.book.clone());
        aendern(&mut d, &mut b, kanal);
        p.try_commit_all(d, b, false).unwrap();
        assert!(matches!(zustand(&p), Stand::NeuPruefen(_)), "{name}: {:?}", zustand(&p));
        assert_eq!(verfallen(&p.doc, &p.book).len(), 1, "{name}");
        p.history(false);
        assert_eq!(zustand(&p), Stand::Hergestellt, "{name}: Rücknahme");
    }
    // Eine Wand daneben ist nicht beteiligt.
    let mut d = p.doc.clone();
    d.items[0].thick = 0.3;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    assert_eq!(zustand(&p), Stand::Hergestellt);
}

#[test]
fn reihenfolge_ablehnung_und_nummern() {
    let (mut p, _, befund) = fall();
    tu(&mut p, anfordern(&befund, mass(350., 250.)));
    assert!(nein(&p, uebernehmen(1)).contains("fehlt die Zustimmung"));
    assert!(nein(&p, anfordern(&befund, mass(300., 200.))).contains("schon DB-01"));
    let ablehnen = |grund: &str| Vorgang::Ablehnen {
        anfrage: 1,
        grund: grund.into(),
        person: "Prüfperson Tragwerk".into(),
        datum: "2026-12-29".into(),
    };
    assert!(nein(&p, ablehnen(" ")).contains("Grund der Ablehnung"));
    tu(&mut p, ablehnen("Zu nah am Auflager"));
    assert_eq!(zustand(&p), Stand::Abgelehnt);
    assert!(nein(&p, uebernehmen(1)).contains("abgelehnt"));
    // Eine geänderte Anfrage beginnt ohne Antwort.
    let aendern = Vorgang::Aendern {
        anfrage: 1,
        mass: mass(300., 200.),
        grund: "Kleinerer Kanal".into(),
        person: "Prüfperson Technik".into(),
        datum: "2026-12-29".into(),
    };
    tu(&mut p, aendern);
    assert_eq!(zustand(&p), Stand::Angefragt);
    tu(&mut p, zustimmen(1, None));
    tu(&mut p, uebernehmen(1));
    assert!(nein(&p, uebernehmen(1)).contains("schon im Modell"));
    // Erst schließen, dann zurückziehen. Die Nummer kommt nicht wieder.
    assert!(nein(&p, Vorgang::Zurueckziehen { anfrage: 1 }).contains("Zuerst die Öffnung schließen"));
    tu(&mut p, Vorgang::Schliessen { anfrage: 1 });
    assert_eq!(zustand(&p), Stand::Zugestimmt);
    tu(&mut p, Vorgang::Zurueckziehen { anfrage: 1 });
    tu(&mut p, anfordern(&befund, mass(350., 250.)));
    assert_eq!(p.book.durchbruchsanfragen.liste.keys().collect::<Vec<_>>(), [&2]);
}

#[test]
fn abgelehnte_eingaben() {
    let (p, kanal, befund) = fall();
    for (m, text) in [
        (mass(240., 150.), "umschließt die Leitung nicht"),
        (mass(250., 500.), "stehen bleiben"),
        (Mass { laengs: 100., ..mass(300., 200.) }, "umschließt die Leitung nicht"),
        (mass(5., 200.), "zwischen 10 und 10000"),
        (mass(f64::NAN, 200.), "zwischen 10 und 10000"),
    ] {
        let e = nein(&p, anfordern(&befund, m));
        assert!(e.contains(text), "{m:?}: {e}");
    }
    for (person, datum, grund, text) in [
        ("", "2026-12-29", "Zuluft", "Name"),
        ("Prüfperson", "29.12.2026", "Zuluft", "Datum"),
        ("Prüfperson", "2026-12-29", " ", "Grund"),
    ] {
        let v = Vorgang::Anfordern {
            befund: befund.clone(),
            mass: mass(350., 250.),
            grund: grund.into(),
            person: person.into(),
            datum: datum.into(),
        };
        let e = nein(&p, v);
        assert!(e.contains(text), "{text}: {e}");
    }
    for k in ["unsinn".to_owned(), format!("ueberschneidung/{kanal}/stuetze/1")] {
        assert!(anfordern(&k, mass(350., 250.)).anwenden(&p.doc, &p.book).is_err(), "{k}");
    }
    // Am Balkenende ragt die Öffnung hinaus.
    let (d, mut b, _) = projekt();
    let achse = [Pt::new(0.15, 0.5), Pt::new(0.15, 3.5)];
    let [_, _, rand] = beispielstrecke(&mut b, "supply", 2, 0, achse, 2.25, [250., 150.]).unwrap();
    let e = anfordern(&format!("ueberschneidung/{rand}/traeger/1"), mass(350., 200.)).anwenden(&d, &b).unwrap_err();
    assert!(e.contains("hinaus"), "{e}");
}

/// Eine Wand mit Kanal quer durch bei X 2,00. Liefert den Befund.
fn wandfall(z: f64, tuer: bool) -> (Box<Plan>, String) {
    let mut d = Doc { items: vec![wand(1, 0.)] };
    if tuer {
        let (a, b) = (Pt::new(1.5, 0.), Pt::new(2.5, 0.));
        d.items.push(Item { id: 2, kind: Kind::Door, host: 1, a, b, thick: 0.24, height: 2.1, ..Item::default() });
    }
    let mut b = Book::default();
    let achse = [Pt::new(2., -2.), Pt::new(2., 2.)];
    let [_, _, kanal] = beispielstrecke(&mut b, "supply", 1, 0, achse, z, [250., 150.]).unwrap();
    let p = laden(d, b);
    let befund = format!("ueberschneidung/{kanal}/{}", p.book.identity.key("item/1"));
    (p, befund)
}
/// Volumen aller Schichtstücke der Wand 1 in m³.
fn wandvolumen(p: &Plan) -> f64 {
    let offen: Vec<&Item> = p.doc.items.iter().filter(|i| i.kind.is_opening()).collect();
    let w = crate::schichten::einzelwand(&p.doc, &p.book, &p.doc.items[0], &offen).unwrap();
    w.teile.iter().map(|s| s.volumen()).sum()
}

#[test]
fn oeffnung_in_der_wand() {
    let (mut p, befund) = wandfall(2.4, false);
    nah(wandvolumen(&p), 4.032);
    herstellen(&mut p, &befund, mass(350., 250.));
    nah(wandflaeche(&p.book, &p.doc.items[0], &[]), 0.0875);
    nah(wandvolumen(&p), 4.011);
    assert!(schluessel(&p).is_empty());
    // Die Fläche steht auch in der Wandliste.
    let zeilen = crate::mengen::tables(&p.doc, &p.book, &Default::default());
    let text: String = zeilen.iter().flat_map(|t| t.rows.iter().flatten()).map(|s| format!("{s} ")).collect();
    assert!(text.contains("16,71"), "{text}");
}

/// Die Tür zählt nicht doppelt. Eine Öffnung quer in die Tür ist nicht möglich.
#[test]
fn oeffnung_ueber_der_tuer() {
    let (mut p, befund) = wandfall(2.45, true);
    nah(wandvolumen(&p), (16.8 - 2.1) * 0.24);
    let e = nein(&p, anfordern(&befund, mass(350., 800.)));
    assert!(e.contains("hinaus") || e.contains("Tür 2"), "{e}");
    assert!(nein(&p, anfordern(&befund, Mass { hoch: -250., ..mass(350., 700.) })).contains("Tür 2"));
    herstellen(&mut p, &befund, mass(350., 250.));
    nah(wandvolumen(&p), 3.507);
}

/// Keller bis Dachgeschoss, 3,00 m Geschosshöhe.
fn mehrgeschoss() -> Box<Plan> {
    let (d, b) = haus::modell();
    laden(d, b)
}
/// Steigleitung 100 × 100 mm von 1,00 m im Geschoss `ix` bis 1,00 m darüber.
fn steigen(p: &mut Plan, ix: usize, ort: Pt) -> u32 {
    let mut b = p.book.clone();
    let [_, _, id] = beispielsteig(&mut b, "supply", ort, ix, 1., [100., 100.]).unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    id
}

#[test]
fn oeffnung_in_der_geschossplatte() {
    let mut p = mehrgeschoss();
    nah(p.book.house.as_ref().unwrap().levels[1].plate.slab, 0.2);
    let id = steigen(&mut p, 0, Pt::new(18., 9.));
    let befund = format!("ueberschneidung/{id}/{}", p.book.identity.key("slab/1"));
    assert_eq!(schluessel(&p), [befund.clone()]);
    assert_eq!(vorschlag(&befund, &p.doc, &p.book).unwrap(), mass(100., 100.));
    herstellen(&mut p, &befund, mass(200., 200.));
    let x = &p.book.durchbrueche.0[&1];
    let (flaeche, volumen) = Teil::neu(&x.bauteil, &p.doc, &p.book).unwrap().abzug(&x.lage);
    nah(flaeche, 0.04);
    nah(volumen, 0.008);
    let umriss = p.book.house.as_ref().unwrap().levels[1].plate.outline.clone();
    nah(crate::teilgeschoss::platte::abzug(&p.book, 1, &umriss), 0.04);
    assert!(schluessel(&p).is_empty());
    // Dieselbe Stelle lässt sich nicht noch einmal öffnen.
    let teil = Teil::neu(&x.bauteil, &p.doc, &p.book).unwrap();
    assert!(teil.passt(&x.lage, 2, &x.bauteil, &p.doc, &p.book).unwrap_err().contains("DB-01"));
    // Die Zustimmung gehört nur der ersten Leitung. Für sie bleiben 50 mm frei.
    let rohr = gesamt::strecken(&p.book).0[0].rohr();
    let objekt = x.bauteil.objekt(&p.book);
    nah(frei(&objekt, Some(id), &rohr, &p.doc, &p.book).unwrap(), 0.05);
    assert!(frei(&objekt, None, &rohr, &p.doc, &p.book).is_none());
    let zweite = steigen(&mut p, 0, Pt::new(18.02, 9.));
    let fremd = format!("ueberschneidung/{zweite}/{objekt}");
    assert!(schluessel(&p).contains(&fremd));
    assert!(anfordern(&fremd, mass(120.,120.)).anwenden(&p.doc, &p.book).is_err());
}

/// Offener Punkt aus KOD-05: Nicht die Platte steht im Weg, sondern das
/// Bauteil, das ihre Öffnung füllt.
#[test]
fn schornstein_aufzug_und_rampe_haben_eigene_koerper() {
    let mut p = mehrgeschoss();
    for v in [haus::rampe(), haus::aufzug(), haus::schacht()] {
        haus::auftrag(&v).ausfuehren(&mut p).unwrap();
    }
    let mut zug = crate::fensterprobe::schornsteinbild::zug();
    zug["angabe"]["ort"] = json!({"x": 17.0, "y": 9.0});
    crate::fensterprobe::schornsteinbild::tu(&mut p, &zug);
    for (ort, soll) in [
        (Pt::new(9.8, 7.9), Some("schacht/1")),
        (Pt::new(4., 5.), Some("rampe/1")),
        (Pt::new(17., 9.), Some("schornstein/1")),
        // Der Installationsschacht bleibt frei.
        (Pt::new(14.4, 7.3), None),
    ] {
        let id = steigen(&mut p, 0, ort);
        let ist = schluessel(&p);
        let soll: Vec<String> = soll.iter().map(|k| format!("ueberschneidung/{id}/{k}")).collect();
        assert_eq!(ist, soll, "{ort:?}");
        // Für diese Körper gibt es keinen Durchbruch, der Text sagt warum.
        for k in &soll {
            assert!(nein(&p, anfordern(k, mass(200., 200.))).contains("umlegen"));
        }
        p.history(false);
    }
    // Neben dem Schornstein ist die Platte weiter ein Hindernis.
    let id = steigen(&mut p, 0, Pt::new(18., 9.));
    assert_eq!(schluessel(&p), [format!("ueberschneidung/{id}/{}", p.book.identity.key("slab/1"))]);
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    use crate::detail::{decode, encode};
    let leer = encode(&Doc::default(), &Book::default());
    assert!(!leer.contains("durchbr"), "Ohne Angaben steht kein Feld in der Datei");
    let alt = decode(leer.as_bytes()).unwrap().1;
    assert!(alt.durchbrueche.leer() && alt.durchbruchsanfragen.leer());

    let (p, _, _) = hergestellt();
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!(b.durchbrueche == p.book.durchbrueche && b.durchbruchsanfragen == p.book.durchbruchsanfragen);
    assert_eq!(stand(1, &d, &b), Some(Stand::Hergestellt), "Die Zustimmung gilt auch nach dem Öffnen");

    let mut kaputt = p.book.clone();
    kaputt.durchbrueche.0.get_mut(&1).unwrap().lage.breite = -1.;
    assert!(decode(encode(&p.doc, &kaputt).as_bytes()).is_err());
}

#[test]
fn kollisionspruefung_nennt_die_anfrage() {
    let (mut p, _, befund) = fall();
    assert!(alles(&p).befunde[0].zustand.offen());
    tu(&mut p, anfordern(&befund, mass(350., 250.)));
    let e = alles(&p);
    assert_eq!(e.befunde[0].zustand, Zustand::Durchbruch(1, Stand::Angefragt));
    assert_eq!((e.befunde[0].zustand.titel().as_str(), e.offen()), ("DB-01 · Angefragt", 0));

    // Der Verfall steht einmal in einer Meldung.
    tu(&mut p, zustimmen(1, None));
    tu(&mut p, uebernehmen(1));
    let c = Context::default();
    let takt = |p: &mut Plan| {
        p.kollision_abwarten(Duration::from_secs(30));
        p.kollision_takt(&c);
    };
    takt(&mut p);
    traeger_absenken(&mut p).unwrap();
    p.notice = None;
    takt(&mut p);
    assert!(p.notice.is_some());
}

#[test]
fn agent_nutzt_dieselben_operationen() {
    fn merkmal(p: &Plan) -> (Anfragen, Durchbrueche) {
        (p.book.durchbruchsanfragen.clone(), p.book.durchbrueche.clone())
    }
    let (mut p, _, befund) = fall();
    let auftrag = |k: &str| {
        json!({"vorgang": "anfordern", "befund": k, "mass": {"breite": 350.0, "hoehe": 250.0},
            "grund": "Zuluft", "person": "Prüfperson Technik", "datum": "2026-12-29"})
    };
    let fall = Fall { fach: &FACHAUFTRAG, gut: auftrag(&befund), unbekannt: auftrag("ueberschneidung/999/x"), stand: merkmal };
    let v = ablauf(&mut p, &fall);
    assert_eq!(v.betroffen[0], "DB-01");

    if p.book.durchbruchsanfragen.liste.is_empty() {
        tu(&mut p, anfordern(&befund, mass(350., 250.)));
    }
    let zusage = |person: &str| {
        json!({"vorgang": "zustimmen", "anfrage": 1, "mass": {"breite": 300.0, "hoehe": 200.0},
            "person": person, "datum": "2026-12-29"})
    };
    let v = operation(&mut p, &FACHAUFTRAG, &zusage("Prüfperson Tragwerk"), Some((zusage(""), "Name")), merkmal);
    assert!(v.unsicher.iter().any(|t| t.contains("prüft die Statik nicht")), "{v:#?}");
    // Namen verlassen den Rechner nicht.
    assert!(!(FACHAUFTRAG.auszug)(&p).unwrap().to_string().contains("Prüfperson"));
}
