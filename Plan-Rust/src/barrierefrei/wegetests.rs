//! BAA-02 · Lichte Breiten und Höhen. Nur synthetische Maße und Grenzwerte.
//! Bericht: Plan-Rust/Test/BAA-02/Freie-Breiten.md
//!
//! Prüfflur, Achsmaße in m, Wände 0,20 m dick, lichte Höhe 3,00 m:
//!
//! ```text
//! 0   +-----------------------------+
//!    31        Flur   [S]           32  Türen 31 und 32: y 0,25 bis 1,25
//! 1,5 +-----------------------------+  Flur licht: y 0,10 bis 1,40
//!     |        Raum ohne Tür        |  Stütze S: 0,30 × 0,30 um (5 | 1,25)
//! 4   +-----------------------------+
//!     0                            10
//! ```
use super::breiten::{
    breitenstand, raumschritt, tuerschritt, Breitenstand, Raumbefund, Tuerbefund, VERFAHREN,
};
use super::wege::{Groesse, Wegauftrag};
use crate::app::Plan;
use crate::brandschutz::tisch::Tisch;
use crate::detail::Book;
use crate::kern::{Doc, Op, Pt};
use crate::rechnung::reproduziere;
use crate::stuetze::{Kante, Querschnitt, Stuetze};
use crate::wegsuche::grenzwert::Urteil;
use crate::wegsuche::tests::{angabe, nah, profil_waehlen, tuer, wand};
use eframe::egui::{Context, Key};

fn flur() -> Doc {
    Doc {
        items: vec![
            wand(1, (0., 0.), (10., 0.)),
            wand(2, (10., 0.), (10., 4.)),
            wand(3, (10., 4.), (0., 4.)),
            wand(4, (0., 4.), (0., 0.)),
            wand(5, (0., 1.5), (10., 1.5)),
            tuer(31, 4, (0., 0.25), (0., 1.25)),
            tuer(32, 2, (10., 0.25), (10., 1.25)),
        ],
    }
}
fn stuetze(book: &mut Book, y: f64) {
    let querschnitt = Querschnitt::Rechteck {
        breite: 0.3,
        tiefe: 0.3,
    };
    let s = Stuetze {
        id: 4,
        ebene: 0,
        fuss: Pt::new(5., y),
        querschnitt,
        drehung: 0.,
        unten: Kante::GESCHOSS,
        oben: Kante::DECKE,
        stoff: "Test".into(),
        typ: "Test".into(),
    };
    book.tragwerk.stuetzen.insert(4, s);
}
fn plan(mit_stuetze: bool) -> Box<Plan> {
    let mut book = Book::default();
    profil_waehlen(&mut book, "1");
    if mit_stuetze {
        stuetze(&mut book, 1.25);
    }
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(flur(), book, "BAA-02 Prüfflur");
    p
}
fn grenze(p: &mut Plan, groesse: Groesse, wert: f64) {
    let angabe = angabe(wert);
    let a = Wegauftrag::GrenzwertSetzen { groesse, angabe };
    a.ausfuehren(p).unwrap();
}
fn bauart(p: &mut Plan, id: u32, bauart: &str) {
    let bauart = bauart.to_string();
    crate::oeffnung::Auftrag::Bauart { id, bauart }
        .ausfuehren(p)
        .unwrap();
}
fn stand(p: &Plan) -> Breitenstand {
    breitenstand(&p.doc, &p.book).unwrap()
}
fn tuerbefund(s: &Breitenstand, id: u32) -> &Tuerbefund {
    s.tueren.iter().find(|t| t.id == id).unwrap()
}
/// Der Flur ist der einzige Raum mit zwei Türen.
fn flurbefund(s: &Breitenstand) -> &Raumbefund {
    s.raeume.iter().find(|r| r.breite.is_some()).unwrap()
}
fn abweichung(u: &Urteil) -> &str {
    match u {
        Urteil::Abweichung(t) => t,
        _ => panic!("Abweichung erwartet, ist {u:?}"),
    }
}
fn offen(u: &Urteil) -> &str {
    match u {
        Urteil::Offen(t) => t,
        _ => panic!("Offener Vergleich erwartet, ist {u:?}"),
    }
}

/// Abnahme: Rohbaumaß, lichte Öffnung und Flügel sind drei Maße.
/// Von Hand für die Innentür mit 1 cm Fuge und 3 cm Zarge:
/// Breite 1,00 − 2 · 0,01 − 2 · 0,03 = 0,92, Höhe 2,10 − 0,01 − 0,03 = 2,06.
#[test]
fn abnahme_lichte_oeffnung_ist_weder_rohbau_noch_fluegel() {
    let mut p = plan(false);
    grenze(&mut p, Groesse::Tuerbreite, 0.95);
    // Ohne Ausstattung bleibt der Vergleich offen, obwohl der Rohbau reicht.
    let s = stand(&p);
    let t = tuerbefund(&s, 31);
    nah(t.rohbau[0], 1., "Rohbaubreite");
    assert_eq!(t.licht, None);
    assert!(offen(&t.breite).contains("lichtes Maß fehlt"));

    bauart(&mut p, 31, "tuer_innen");
    let s = stand(&p);
    let t = tuerbefund(&s, 31);
    let licht = t.licht.unwrap();
    nah(t.rohbau[0], 1., "Rohbaubreite bleibt");
    nah(licht[0], 0.92, "lichte Breite");
    nah(licht[1], 2.06, "lichte Höhe");
    // Der Rohbau hält 0,95 m ein, die lichte Öffnung nicht.
    assert!(abweichung(&t.breite).contains("0,920 m, mindestens 0,950 m"));
    let name = tuerschritt(31);
    let wert = |n: &str| s.rechnung.wert(&format!("{name}.{n}")).unwrap();
    nah(wert("abzug_breite"), 0.08, "Abzug für Fugen und Rahmen");
    nah(wert("reserve_breite"), -0.03, "Reserve");
    let lauf = s.rechnung.ergebnisse[&name].gueltig().unwrap();
    assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());

    // Zwei Flügel: 0,92 m nur mit beiden, einer hat 0,46 m.
    bauart(&mut p, 31, "tuer_2");
    grenze(&mut p, Groesse::Tuerbreite, 0.9);
    let s = stand(&p);
    let t = tuerbefund(&s, 31);
    assert_eq!(t.blaetter.len(), 2);
    nah(t.licht.unwrap()[0], 0.92, "beide Flügel offen");
    nah(t.groesstes.unwrap(), 0.46, "ein Flügel");
    assert!(offen(&t.breite).contains("0,460 m"));
}

#[test]
fn grenzfall_an_der_tuer_und_zu_kleiner_rohbau() {
    let mut p = plan(false);
    bauart(&mut p, 31, "tuer_innen");
    grenze(&mut p, Groesse::Tuerbreite, 0.92);
    grenze(&mut p, Groesse::Tuerhoehe, 2.06);
    let s = stand(&p);
    let t = tuerbefund(&s, 31);
    assert_eq!(t.breite, Urteil::Eingehalten);
    assert_eq!(t.hoehe, Urteil::Eingehalten);
    grenze(&mut p, Groesse::Tuerbreite, 0.921);
    grenze(&mut p, Groesse::Tuerhoehe, 2.061);
    let s = stand(&p);
    let t = tuerbefund(&s, 31);
    abweichung(&t.breite);
    abweichung(&t.hoehe);
    // Licht kann nie größer sein als der Rohbau: Hier steht das Ergebnis
    // auch ohne Ausstattung fest.
    grenze(&mut p, Groesse::Tuerbreite, 1.01);
    let s = stand(&p);
    assert!(abweichung(&tuerbefund(&s, 32).breite).starts_with("schon das Rohbaumaß"));
}

/// Flur 1,50 − 2 · 0,10 = 1,30 m. Neben der Stütze bleiben 1,10 − 0,10 = 1,00 m.
#[test]
fn flur_und_engstelle_an_einer_stuetze() {
    let s = stand(&plan(false));
    let f = flurbefund(&s);
    nah(f.engste.as_ref().unwrap().breite, 1.3, "Flurbreite");
    assert!(offen(f.breite.as_ref().unwrap()).contains("Grenzwert fehlt"));
    // Der Raum ohne Tür hat keine Durchgangsbreite, aber eine Höhe.
    let ohne = s.raeume.iter().find(|r| r.breite.is_none()).unwrap();
    nah(ohne.hoehe.frei(), 3., "Raumhöhe");

    let mut p = plan(true);
    grenze(&mut p, Groesse::Durchgangsbreite, 1.);
    let s = stand(&p);
    let f = flurbefund(&s);
    assert_eq!(f.breite, Some(Urteil::Eingehalten), "Grenzfall gleich");
    let e = f.engste.as_ref().unwrap();
    nah(e.breite, 1., "neben der Stütze");
    assert!((4.85..=5.15).contains(&e.mitte().x), "{e:?}");
    assert_eq!(f.zwischen, Some((31, 32)));
    let name = raumschritt(&f.key);
    nah(
        s.rechnung.wert(&format!("{name}.breite")).unwrap(),
        1.,
        "Breite aus den beiden Endpunkten",
    );

    grenze(&mut p, Groesse::Durchgangsbreite, 1.01);
    let s = stand(&p);
    let f = flurbefund(&s);
    assert!(abweichung(f.breite.as_ref().unwrap()).contains("1,000 m, mindestens 1,010 m"));
    let e = f.engste.as_ref().unwrap();
    assert!((4.85..=5.15).contains(&e.mitte().x), "{e:?}");
    let reserve = s.rechnung.wert(&format!("{name}.reserve_breite"));
    nah(reserve.unwrap(), -0.01, "Reserve");
}

/// Unabhängige Gegenprobe: Der Flur wird alle 5 cm quer abgetastet. Sie
/// kennt nur die Rohmaße aus der Skizze, nicht die Wegsuche.
#[test]
fn gegenprobe_durch_abtasten() {
    for unten in [0.9, 1.1] {
        let mut p = plan(false);
        stuetze(&mut p.book, unten + 0.15);
        let mut soll = f64::INFINITY;
        for i in 0..=194 {
            let x = 0.15 + f64::from(i) * 0.05;
            let neben = (4.85..=5.15).contains(&x);
            // Größter freier Abschnitt zwischen y = 0,10 und y = 1,40.
            let frei = if neben {
                (unten - 0.1).max(1.4 - (unten + 0.3))
            } else {
                1.3
            };
            soll = soll.min(frei);
        }
        let s = stand(&p);
        let e = flurbefund(&s).engste.clone().unwrap();
        nah(e.breite, soll, "engste Stelle");
    }
}

/// Quer im Flur stehende Stütze ohne Durchlass.
#[test]
fn versperrter_flur_ist_eine_abweichung_ohne_mass() {
    let mut p = plan(true);
    let s = p.book.tragwerk.stuetzen.get_mut(&4).unwrap();
    s.fuss = Pt::new(5., 0.75);
    s.querschnitt = Querschnitt::Rechteck {
        breite: 0.3,
        tiefe: 1.3,
    };
    let s = stand(&p);
    let f = flurbefund(&s);
    assert!(abweichung(f.breite.as_ref().unwrap()).contains("kein freier Weg"));
    assert_eq!(f.engste, None);
}

/// Abgehängte Decke nur in einem Bereich: 3,00 − 0,2125 = 2,7875 m.
#[test]
fn niedrigste_stelle_bestimmt_die_raumhoehe() {
    use crate::ausbau::{Auftrag, Ort};
    let mut p = plan(false);
    let ecken = [(8., 0.2), (9., 0.2), (9., 1.2), (8., 1.2)];
    let a = Auftrag::Anlegen {
        ebene: 0,
        typ: "DB-02".into(),
        ort: Ort::Bereich {
            kontur: ecken.map(|(x, y)| Pt::new(x, y)).to_vec(),
        },
        waende: vec![],
    };
    p.book.ausbau = a.anwenden(&p.doc, &p.book).unwrap().0;
    grenze(&mut p, Groesse::Raumhoehe, 2.7875);
    let s = stand(&p);
    let f = flurbefund(&s);
    nah(f.hoehe.frei(), 2.7875, "unter der Decke");
    assert!((8. ..=9.).contains(&f.niedrig.x) && (0.2..=1.2).contains(&f.niedrig.y));
    assert_eq!(f.raumhoehe, Urteil::Eingehalten);
    grenze(&mut p, Groesse::Raumhoehe, 2.8);
    let s = stand(&p);
    abweichung(&flurbefund(&s).raumhoehe);
}

#[test]
fn modell_und_profilaenderung_lassen_nichts_veraltetes_stehen() {
    let mut p = plan(false);
    grenze(&mut p, Groesse::Tuerbreite, 0.9);
    let vorher = p.breiten_stand().unwrap();
    nah(tuerbefund(&vorher, 32).rohbau[0], 1., "vorher");
    let schmal = tuer(32, 2, (10., 0.25), (10., 1.05));
    assert!(p.execute(&[Op::Set { item: schmal }]));
    let nachher = p.breiten_stand().unwrap();
    nah(tuerbefund(&nachher, 32).rohbau[0], 0.8, "nachher");
    abweichung(&tuerbefund(&nachher, 32).breite);
    // Eine andere Fassung des Regelprofils öffnet den Vergleich wieder.
    profil_waehlen(&mut p.book, "2");
    let s = stand(&p);
    offen(&tuerbefund(&s, 32).breite);
}

#[test]
fn auftrag_speichern_und_alte_projekte() {
    let mut p = plan(false);
    let text = r#"{"auftrag":"grenzwert_setzen","groesse":"tuerbreite","angabe":{
        "wert":0.9,"fundstelle":"Synthetisches Konzept","stand":"Fassung A","profil":"muster-wege"}}"#;
    let a = Wegauftrag::aus_json(text).unwrap();
    a.ausfuehren(&mut p).unwrap();
    assert!(a.anwenden(&p.doc, &p.book).unwrap_err().contains("nichts"));
    assert!(Wegauftrag::aus_json(r#"{"auftrag":"unbekannt"}"#).is_err());
    let fremd = Wegauftrag::GrenzwertEntfernen {
        groesse: Groesse::Raumhoehe,
    };
    assert!(fremd.anwenden(&p.doc, &p.book).is_err());

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.unwrap().1.barrierefrei, p.book.barrierefrei);
    // Bewegungsflächen ohne das neue Feld lesen und unverändert schreiben.
    let alt = serde_json::json!({ "liste": {} });
    let b: super::Bewegungsflaechen = serde_json::from_value(alt.clone()).unwrap();
    assert!(b.is_empty());
    assert_eq!(serde_json::to_value(&b).unwrap(), alt);

    p.history(false);
    assert!(p.book.barrierefrei.is_empty());
}

/// Tür wählen, Grenzwert mit Quelle eintragen, Befund lesen, zurücknehmen.
#[test]
fn bedienung_tuer_grenzwert_und_ruecknahme() {
    let mut t = Tisch::neu(|c| {
        let mut book = Book::default();
        profil_waehlen(&mut book, "1");
        let mut p = Box::new(Plan::new(c));
        p.load_project(flur(), book, "BAA-02 Bedientest");
        p
    });
    t.p.run_entry_action(crate::einstieg::Action::Bewegungsflaechen);
    t.klick("Breiten und Höhen");
    t.anker("Räume und Flure");
    t.rollen("Tür #31");
    t.klick("Tür #31");
    t.rollen("lichte Öffnung offen, Ausstattung fehlt");
    // Die Marke im Grundriss nennt die Art des Maßes.
    assert!(t.sieht("Rohbau 1,00 m"));
    t.tippen("Zahl aus dem Regelwerk", "1,05");
    t.tippen("Dokument und Abschnitt", "Synthetisches Konzept");
    t.tippen("Ausgabe oder Datum", "Fassung A");
    t.waehle("Grenzwert eintragen");
    let g = &t.p.book.barrierefrei.wege.grenzwerte[&Groesse::Tuerbreite];
    assert_eq!((g.wert, g.profil.as_str()), (1.05, "muster-wege"));
    t.rollen("schon das Rohbaumaß 1,000 m, mindestens 1,050 m");
    t.taste(Key::Z, true);
    assert!(t.p.book.barrierefrei.wege.is_empty());
}
