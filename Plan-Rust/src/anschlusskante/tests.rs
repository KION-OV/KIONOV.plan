//! DET-02 · Abnahmefälle. Alle Beispiele sind synthetisch, die Sollmaße
//! sind in `Test/DET-02/Anschluss.md` von Hand nachgerechnet.
use super::*;
use crate::{
    app::Plan,
    baukoerper::wandform::{Profile, Splay},
    detail::{material::System, Draft},
    detailauftrag::{Befehl as Auftragsbefehl, Durch},
    kern::{Op, Pt},
    oeffnung::{vorlage, Ausstattung, Verschattung, Verschattungsart, Wandseite},
};
use eframe::egui::Context;

const ALLE: [Anschluss; 3] = [Anschluss::Fensterbank, Anschluss::Laibung, Anschluss::Sturz];

fn nah(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < 0.01, "{was}: {ist} statt {soll}");
}

/// Raum 6 × 4 m, 2,75 m hoch. Fenster 10 liegt mittig in Wand 1.
fn raum(dicke: f64, breite: f64, hoehe: f64, bruestung: f64) -> Doc {
    let ecken = [(0., 0.), (6., 0.), (6., 4.), (0., 4.)];
    let mut items: Vec<Item> = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(a.0, a.1),
                b: Pt::new(b.0, b.1),
                thick: dicke,
                height: 2.75,
                ..Item::default()
            }
        })
        .collect();
    let mut f =
        Item { id: 10, kind: Kind::Window, host: 1, thick: dicke, height: hoehe, sill: bruestung, ..Item::default() };
    f.set_opening_span(&items[0], 3., breite);
    items.push(f);
    let d = Doc { items };
    crate::kern::validate(&d).unwrap();
    d
}
/// Fenster 1,20 × 1,30 m, Brüstung 0,90 m, Wand 36 cm ohne eigene Angaben.
fn standard() -> Doc {
    raum(0.36, 1.2, 1.3, 0.9)
}

/// 10 Putz, 160 Mineralwolle, 175 Mauerwerk, 15 Putz. Rahmen 155 bis 237.
fn mauerwerk() -> Spec {
    Spec { outside: 10., insulation: 160., core: 175., inside: 15., frame: 82., recess: 155., ..Spec::default() }
}
/// 10 Putz, 180 Holzfaser, 120 Brettsperrholz, 15 innen. Rahmen 120 bis 202.
fn holz() -> Spec {
    let mut s = Spec {
        outside: 10.,
        insulation: 180.,
        core: 120.,
        inside: 15.,
        frame: 82.,
        recess: 120.,
        wood: true,
        ..Spec::default()
    };
    s.assign_material(System::Clt);
    s
}

/// Ein Abnahmefall: Eingaben und von Hand gerechnete Sollmaße.
struct Fall {
    /// Breite, Höhe, Brüstung.
    rohbau: [f64; 3],
    /// Fuge seitlich, oben, unten, Anschlag seitlich, oben.
    frei: [f64; 5],
    stock: [f64; 2],
    /// UK Stock, OK Stock, UK Sturz roh, UK Sturz außen und innen fertig.
    hoehen: [f64; 5],
    /// Äußere Laibung seitlich ab Rohbau.
    seitlich: f64,
    /// Außenbank am Rahmen, Innenbank.
    bank: [f64; 2],
}
const KLEIN: Fall = Fall {
    rohbau: [885., 760., 1500.],
    frei: [12., 15., 30., 25., 30.],
    stock: [861., 715.],
    hoehen: [1530., 2245., 2260., 2215., 2245.],
    seitlich: 37.,
    bank: [1544., 1548.],
};
const MITTEL: Fall = Fall {
    rohbau: [1260., 1385., 900.],
    frei: [15., 15., 35., 30., 35.],
    stock: [1230., 1335.],
    hoehen: [935., 2270., 2285., 2235., 2270.],
    seitlich: 45.,
    bank: [949., 953.],
};
const GROSS: Fall = Fall {
    rohbau: [2010., 1510., 750.],
    frei: [20., 25., 40., 20., 20.],
    stock: [1970., 1445.],
    hoehen: [790., 2235., 2260., 2215., 2245.],
    seitlich: 40.,
    bank: [804., 808.],
};

/// Rechnet einen Fall über die Fachoperation und vergleicht alle Sollmaße.
fn pruefe(fall: &Fall, s: Spec, tropfkante: f64, rahmen_in: [(&str, f64); 2]) {
    let [breite, hoehe, bruestung] = fall.rohbau;
    let dicke = s.total() as f64;
    let doc = raum(dicke / 1000., breite / 1000., hoehe / 1000., bruestung / 1000.);
    let mut book = Book::default();
    book.walls.insert(1, s.clone());
    let [seitlich, oben, unten, a_seitlich, a_oben] = fall.frei;
    let freiraum = Freiraum {
        fuge_seitlich: Some(seitlich),
        fuge_oben: Some(oben),
        fuge_unten: Some(unten),
        anschlag_seitlich: Some(a_seitlich),
        anschlag_oben: Some(a_oben),
        quelle: "Synthetischer Abnahmefall".into(),
    };
    let (book, d, _) = Befehl::Setzen { teil: 10, freiraum }.anwenden(&doc, &book).unwrap();
    assert_eq!(d, ableiten(&doc, &book, 10).unwrap(), "Vorschau und Modell sind gleich");

    nah(d.stock[0], fall.stock[0], "Stockbreite");
    nah(d.stock[1], fall.stock[1], "Stockhöhe");
    let (r, f) = (s.recess as f64, (s.recess + s.frame) as f64);

    // Sohlbank
    let t = d.schnitt(Anschluss::Fensterbank).unwrap();
    nah(t.hoehe(Hoehenart::BruestungRoh).unwrap(), bruestung, "Brüstung");
    nah(t.hoehe(Hoehenart::StockUnten).unwrap(), fall.hoehen[0], "UK Stock");
    nah(t.hoehe(Hoehenart::BankAussenAnschluss).unwrap(), fall.bank[0], "Außenbank am Rahmen");
    nah(t.hoehe(Hoehenart::BankAussenTropfkante).unwrap(), tropfkante, "Außenbank vorn");
    nah(t.hoehe(Hoehenart::BankInnen).unwrap(), fall.bank[1], "Innenbank");
    assert_eq!(t.kante(Kantenart::Stock, None).unwrap().von, [r, fall.hoehen[0]]);
    assert_eq!(t.kante(Kantenart::Stock, None).unwrap().bis, [f, fall.hoehen[0]]);
    assert_eq!(t.kante(Kantenart::BankAussen, None).unwrap().von[0], -45.);
    assert!(t.kante(Kantenart::BankAussen, None).unwrap().annahme);

    // Laibung, links und rechts gleich
    let t = d.schnitt(Anschluss::Laibung).unwrap();
    assert_eq!(t.laenge, hoehe);
    for seite in [Seite::Links, Seite::Rechts] {
        let k = |art| *t.kante(art, Some(seite)).unwrap();
        assert_eq!((k(Kantenart::Rohbau).von, k(Kantenart::Rohbau).bis), ([0., 0.], [dicke, 0.]));
        assert_eq!((k(Kantenart::Stock).von, k(Kantenart::Stock).bis), ([r, seitlich], [f, seitlich]));
        assert_eq!((k(Kantenart::FugeAussen).von, k(Kantenart::FugeAussen).bis), ([r, 0.], [r, seitlich]));
        assert_eq!((k(Kantenart::FugeInnen).von, k(Kantenart::FugeInnen).bis), ([f, 0.], [f, seitlich]));
        assert_eq!(k(Kantenart::LaibungAussen).bis, [r, fall.seitlich]);
        assert_eq!(k(Kantenart::LaibungInnen).bis, [dicke, 15.]);
    }

    // Sturz
    let t = d.schnitt(Anschluss::Sturz).unwrap();
    for (art, soll) in [
        (Hoehenart::StockOben, fall.hoehen[1]),
        (Hoehenart::SturzRoh, fall.hoehen[2]),
        (Hoehenart::LaibungAussenOben, fall.hoehen[3]),
        (Hoehenart::LaibungInnenOben, fall.hoehen[4]),
    ] {
        nah(t.hoehe(art).unwrap(), soll, art.titel());
    }

    // Wandaufbau und Rahmenlage
    assert_eq!(d.schichten.len(), 4);
    assert_eq!(d.schichten.last().unwrap().bis, dicke);
    for (schicht, (name, mm)) in d.schichten[1..3].iter().zip(rahmen_in) {
        assert_eq!(schicht.name, name);
        nah(schicht.rahmen, mm, name);
    }
    for t in &d.schnitte {
        assert!(t.befunde.iter().all(|f| f.art != Befundart::Konflikt), "{:?}", t.befunde);
        assert!(t.befunde.iter().all(|f| !f.text.contains("ohne")), "{:?}", t.befunde);
    }
}

const IM_MAUERWERK: [(&str, f64); 2] = [("Mineralwolle", 15.), ("Mauerwerk", 67.)];
const IM_HOLZ: [(&str, f64); 2] = [("Holzfaser", 70.), ("Brettsperrholz", 12.)];

#[test]
fn abnahme_mauerwerk_885_mal_760() {
    pruefe(&KLEIN, mauerwerk(), 1526.502, IM_MAUERWERK);
}
#[test]
fn abnahme_mauerwerk_1260_mal_1385() {
    pruefe(&MITTEL, mauerwerk(), 931.502, IM_MAUERWERK);
}
#[test]
fn abnahme_mauerwerk_2010_mal_1510() {
    pruefe(&GROSS, mauerwerk(), 786.502, IM_MAUERWERK);
}
#[test]
fn abnahme_holz_885_mal_760() {
    pruefe(&KLEIN, holz(), 1529.564, IM_HOLZ);
}
#[test]
fn abnahme_holz_1260_mal_1385() {
    pruefe(&MITTEL, holz(), 934.564, IM_HOLZ);
}
#[test]
fn abnahme_holz_2010_mal_1510() {
    pruefe(&GROSS, holz(), 789.564, IM_HOLZ);
}

fn texte(d: &Fensteranschluss, a: Anschluss, art: Befundart) -> Vec<&str> {
    let t = d.schnitt(a).unwrap();
    t.befunde.iter().filter(|f| f.art == art).map(|f| f.text.as_str()).collect()
}
fn typ() -> Ausstattung {
    let mut a = vorlage("fenster_dk").unwrap().ausstattung();
    a.aussen = Wandseite::Minus;
    a
}

#[test]
fn eingabe_geht_vor_fenstertyp_und_dieser_vor_dem_aufbau() {
    let doc = standard();
    let mut book = Book::default();
    let d = ableiten(&doc, &book, 10).unwrap();
    assert_eq!(d.einbau.fuge_seitlich, Wert { mm: 12., herkunft: Herkunft::Vorlage });
    assert_eq!(d.stock, [1176., 1276.]);

    book.oeffnungen.0.insert(10, typ());
    let d = ableiten(&doc, &book, 10).unwrap();
    assert_eq!(d.einbau.fuge_seitlich, Wert { mm: 15., herkunft: Herkunft::Fenstertyp });
    assert_eq!(d.einbau.fuge_unten, Wert { mm: 30., herkunft: Herkunft::Fenstertyp });
    assert_eq!(d.einbau.rahmentiefe, Wert { mm: 80., herkunft: Herkunft::Fenstertyp });
    assert_eq!(d.stock, [1170., 1255.]);
    // Bis zur Eingabe bleibt die Fuge offen. Die Zeichnung zeigt sie schon (DET-05).
    assert!(texte(&d, Anschluss::Laibung, Befundart::Ungeklaert).iter().any(|t| t.starts_with("Fuge seitlich")));
    assert!(ALLE.iter().all(|a| texte(&d, *a, Befundart::Hinweis).iter().all(|t| !t.contains("Detailzeichnung"))));
    let b = Basis::read(&doc, 10).unwrap();
    let (s, _) = gezeichnet(crate::detail::Cut::Jamb, &book.spec(&b), &b, &book);
    assert_eq!((s.gap, s.frame), (15., 80.));

    let freiraum = Freiraum { fuge_seitlich: Some(20.), ..Freiraum::default() };
    let (_, d, _) = Befehl::Setzen { teil: 10, freiraum }.anwenden(&doc, &book).unwrap();
    assert_eq!(d.einbau.fuge_seitlich, Wert { mm: 20., herkunft: Herkunft::Eingabe });
    assert_eq!(d.einbau.fuge_oben.herkunft, Herkunft::Fenstertyp);
    assert_eq!(d.stock, [1160., 1255.]);
    // Eine Eingabe ohne Quelle bleibt erkennbar ungeklärt.
    let offen = texte(&d, Anschluss::Laibung, Befundart::Ungeklaert);
    assert!(offen.contains(&"Fuge seitlich 20 mm ohne Quelle."), "{offen:?}");
}

#[test]
fn aufsatzkasten_und_fenstersturz_bestimmen_die_hoehen_am_sturz() {
    let doc = standard();
    let mut book = Book::default();
    let mut a = typ();
    // Kasten 220 mm hoch auf dem Stock.
    a.verschattung = Some(Verschattung::vorgabe(Verschattungsart::Rollladen));
    book.oeffnungen.0.insert(10, a);
    let mut s = mauerwerk();
    s.set_door_lintel(10, Some([240, 175]));
    book.walls.insert(1, s.clone());
    let d = ableiten(&doc, &book, 10).unwrap();
    let t = d.schnitt(Anschluss::Sturz).unwrap();
    for (art, soll) in [
        (Hoehenart::SturzRoh, 2200.),
        (Hoehenart::StockOben, 1965.),
        (Hoehenart::KastenUnten, 1965.),
        (Hoehenart::KastenOben, 2185.),
        (Hoehenart::SturzOben, 2440.),
    ] {
        nah(t.hoehe(art).unwrap(), soll, art.titel());
    }
    let k = t.kante(Kantenart::SturzOben, None).unwrap();
    assert_eq!((k.von, k.bis), ([170., 2440.], [345., 2440.]));
    assert_eq!(d.sturz, Some([240., 175.]));
    assert!(texte(&d, Anschluss::Sturz, Befundart::Konflikt).is_empty());

    // Grenzfall: 2200 + 560 ragt 10 mm über die 2750 mm hohe Wand.
    s.set_door_lintel(10, Some([560, 175]));
    book.walls.insert(1, s);
    let d = ableiten(&doc, &book, 10).unwrap();
    assert_eq!(texte(&d, Anschluss::Sturz, Befundart::Konflikt), ["Der Sturz ragt 10 mm über die Wand."]);
}

#[test]
fn konflikte_werden_benannt_und_unmoegliche_eingaben_abgewiesen() {
    let doc = standard();
    let mut book = Book::default();
    let mut a = typ();
    a.aussen = Wandseite::Plus;
    book.oeffnungen.0.insert(10, a);
    // Der Rahmen des Fenstertyps ist 80 mm breit in der Ansicht.
    let freiraum = Freiraum { anschlag_seitlich: Some(80.), quelle: "Probe".into(), ..Freiraum::default() };
    let (_, d, _) = Befehl::Setzen { teil: 10, freiraum }.anwenden(&doc, &book).unwrap();
    let k = texte(&d, Anschluss::Laibung, Befundart::Konflikt);
    assert!(k.iter().any(|t| t.contains("andere Wandseite")), "{k:?}");
    assert!(k.contains(&"Anschlag seitlich 80 mm verdeckt den ganzen Rahmen."), "{k:?}");

    // Der gespeicherte Aufbau passt nicht zur Wanddicke.
    book.walls.insert(1, holz());
    let d = ableiten(&doc, &book, 10).unwrap();
    let k = texte(&d, Anschluss::Sturz, Befundart::Konflikt);
    assert!(k.contains(&"Der Aufbau ergibt 325 mm, die Wand ist 360 mm dick."), "{k:?}");

    let setzen = |teil, freiraum| Befehl::Setzen { teil, freiraum };
    let zu_gross = Freiraum { fuge_oben: Some(51.), ..Freiraum::default() };
    assert!(setzen(10, zu_gross).anwenden(&doc, &book).unwrap_err().contains("Fuge oben"));
    assert!(setzen(10, Freiraum::default()).anwenden(&doc, &book).is_err());
    let gut = Freiraum { fuge_oben: Some(20.), ..Freiraum::default() };
    assert!(setzen(1, gut).anwenden(&doc, &book).unwrap_err().contains("kein Fenster"));
    // 400 mm breit: 2 × 50 Fuge und 2 × 150 Anschlag lassen genau nichts frei.
    let schmal = raum(0.36, 0.4, 1.3, 0.9);
    let zu = Freiraum { fuge_seitlich: Some(50.), anschlag_seitlich: Some(150.), ..Freiraum::default() };
    let e = setzen(10, zu).anwenden(&schmal, &Book::default()).unwrap_err();
    assert!(e.contains("keine Öffnung"), "{e}");
}

#[test]
fn bodentiefes_fenster_hat_keine_fensterbank() {
    let d = ableiten(&raum(0.36, 1.2, 2.2, 0.), &Book::default(), 10).unwrap();
    let t = d.schnitt(Anschluss::Fensterbank).unwrap();
    assert!(t.kante(Kantenart::BankAussen, None).is_none() && t.hoehe(Hoehenart::BankInnen).is_none());
    assert_eq!(t.hoehe(Hoehenart::StockUnten), Some(12.));
    assert!(texte(&d, Anschluss::Fensterbank, Befundart::Ungeklaert).iter().any(|t| t.starts_with("Bodentief")));
}

#[test]
fn schraege_laibung_weitet_die_rohbaukante_nach_aussen() {
    let doc = standard();
    let mut book = Book::default();
    let mut form = Profile { key: "Probe".into(), ..Profile::default() };
    form.openings.insert(10, Splay { start: 0.15, end: 0.1 });
    book.volumes.forms.0.insert(1, form);
    let d = ableiten(&doc, &book, 10).unwrap();
    let t = d.schnitt(Anschluss::Laibung).unwrap();
    for (seite, weit) in [(Seite::Links, 150.), (Seite::Rechts, 100.)] {
        let roh = t.kante(Kantenart::Rohbau, Some(seite)).unwrap();
        assert_eq!((roh.von, roh.bis), ([0., -weit], [360., 0.]));
        // Fuge 12 und Anschlag 28 mm am Rahmen.
        let aussen = t.kante(Kantenart::LaibungAussen, Some(seite)).unwrap();
        assert_eq!((aussen.von, aussen.bis), ([0., 40. - weit], [155., 40.]));
        assert!(aussen.annahme);
    }
    // Links und rechts wie in der Bestellliste aus BIM-14.
    let (item, wand) = (&doc.items[4], &doc.items[0]);
    assert_eq!(crate::oeffnung::wandform::laibung(&book, item, wand, &typ()), [0.15, 0.1]);
}

#[test]
fn hoehen_lassen_sich_auf_rohdecke_und_projektnull_beziehen() {
    let doc = standard();
    let mut h = crate::gebaeude::House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let oben = h.levels[1].plan.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
    let mut book = Book::default();
    book.house = Some(h);
    for (id, ffb) in [(10, 0.), (oben, 3.08)] {
        let d = ableiten(&doc, &book, id).unwrap();
        let b = Basis::read(book.plan(&doc, id), id).unwrap();
        let lage = Hoehenlage::neu(&book, id, &book.spec(&b));
        let sturz = d.schnitt(Anschluss::Sturz).unwrap().hoehe(Hoehenart::SturzRoh).unwrap();
        // Lichte Höhe 2,75 m, Platte 0,22 m, Aufbau 0,11 m.
        assert!((lage.projekt(sturz) - (ffb + 2.2)).abs() < 1e-6, "{lage:?}");
        nah(lage.ueber_rohdecke(900.), 1010., "Brüstung über Rohdecke");
    }
}

fn plan() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.ng.auto = false;
    p.linked = false;
    p.replace(standard(), "DET-02");
    p
}
fn daten(p: &Plan) -> Fensteranschluss {
    ableiten(&p.doc, &p.book, 10).unwrap()
}
fn offen(p: &Plan) -> Vec<Anschluss> {
    p.book.detailauftraege.fuer(10).map(|o| o.anschluss).collect()
}
fn fuge_oben(mm: f64) -> Befehl {
    Befehl::Setzen {
        teil: 10,
        freiraum: Freiraum { fuge_oben: Some(mm), quelle: "Aufmaß".into(), ..Freiraum::default() },
    }
}

/// DET-05: Die Kopie eines Fensters behält die Freiräume, auch ohne
/// Ausstattung, und das Rückgängigmachen nimmt beides zusammen zurück.
#[test]
fn duplizieren_nimmt_die_freiraeume_mit() {
    let mut p = plan();
    p.freiraum(&fuge_oben(20.)).unwrap();
    let mut kopie = p.doc.items[4].clone();
    kopie.id = 0;
    kopie.set_opening_span(&p.doc.items[0].clone(), 5., 1.);
    assert!(p.oeffnung_duplizieren(10, kopie), "{:?}", p.notice);
    let neu = p.doc.items.iter().find(|i| i.kind == Kind::Window && i.id != 10).unwrap().id;
    assert_eq!(p.book.freiraeume.zu(neu), p.book.freiraeume.zu(10));
    assert_eq!(ableiten(&p.doc, &p.book, neu).unwrap().einbau.fuge_oben.mm, 20.);
    p.history(false);
    assert!(p.book.freiraeume.zu(neu).is_none() && p.book.freiraeume.zu(10).is_some());
}

#[test]
fn geaendertes_fenster_oder_wand_macht_die_anschlussdaten_veraltet() {
    let mut p = plan();
    let vorher = daten(&p);
    assert!(vorher.veraltet(&p.doc, &p.book).is_empty());

    // Verschieben entlang der Wand ändert keinen Schnitt.
    assert!(p.execute(&[Op::Move { id: 10, dx: 0.5, dy: 0. }]), "{:?}", p.notice);
    assert!(vorher.veraltet(&p.doc, &p.book).is_empty());

    // Breite: Sohlbank und Sturz. Dieselben Anschlüsse stehen im Register.
    let mut f = p.doc.items[4].clone();
    f.set_opening_span(&p.doc.items[0].clone(), 3.5, 1.4);
    assert!(p.execute(&[Op::Set { item: f }]), "{:?}", p.notice);
    assert_eq!(vorher.veraltet(&p.doc, &p.book), [Anschluss::Fensterbank, Anschluss::Sturz]);
    assert_eq!(offen(&p), [Anschluss::Fensterbank, Anschluss::Sturz]);
    assert_eq!(daten(&p).stock[0], 1376.);
    // Der Laibungsschnitt gilt unverändert weiter.
    assert_eq!(vorher.schnitt(Anschluss::Laibung), daten(&p).schnitt(Anschluss::Laibung));

    // Wandaufbau: alle drei.
    let neu = daten(&p);
    let mut book = p.book.clone();
    let b = Basis::read(&p.doc, 1).unwrap();
    let mut s = book.spec(&b);
    s.insulation += 20.;
    s.core -= 20.;
    book.store(&b, &s);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    assert_eq!(neu.veraltet(&p.doc, &p.book), ALLE);

    // Rückgängig macht den Stand wieder gültig, Löschen nie.
    p.history(false);
    assert!(neu.veraltet(&p.doc, &p.book).is_empty());
    assert!(p.execute(&[Op::Delete { id: 10 }]));
    assert_eq!(neu.veraltet(&p.doc, &p.book), ALLE);
}

#[test]
fn freiraum_ist_ein_schritt_und_meldet_nur_seinen_anschluss() {
    let mut p = plan();
    let vorher = daten(&p);
    p.freiraum(&fuge_oben(20.)).unwrap();
    assert_eq!(offen(&p), [Anschluss::Sturz]);
    assert_eq!(vorher.veraltet(&p.doc, &p.book), [Anschluss::Sturz]);
    let gruende = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().gruende();
    assert_eq!(gruende, ["Fuge oben 20 mm (Eingabe)", "Quelle der Freiräume Aufmaß"]);
    // 2200 − 20
    assert_eq!(daten(&p).schnitt(Anschluss::Sturz).unwrap().hoehe(Hoehenart::StockOben), Some(2180.));

    p.history(false);
    assert!(p.book.freiraeume.is_empty() && offen(&p).is_empty());
    assert!(vorher.veraltet(&p.doc, &p.book).is_empty());
    p.history(true);
    assert_eq!(offen(&p), [Anschluss::Sturz]);

    // Nach dem Prüfen meldet das Zurücksetzen den Anschluss erneut.
    p.detailauftrag(&Auftragsbefehl::BauteilErledigt { teil: 10, durch: Durch::Hand }).unwrap();
    p.freiraum(&Befehl::Zuruecksetzen { teil: 10 }).unwrap();
    assert!(p.book.freiraeume.is_empty());
    let gruende = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().gruende();
    assert_eq!(gruende[0], "Fuge oben 20 mm (Eingabe) → entfällt");
    assert!(p.freiraum(&Befehl::Zuruecksetzen { teil: 10 }).is_err());

    // Löschen des Fensters räumt die Eingabe mit ab.
    p.freiraum(&fuge_oben(20.)).unwrap();
    assert!(p.execute(&[Op::Delete { id: 10 }]));
    assert!(p.book.freiraeume.is_empty());
}

#[test]
fn neuer_fenstertyp_und_schraege_laibung_melden_die_anschluesse() {
    let mut p = plan();
    let vorher = daten(&p);
    let mut book = p.book.clone();
    book.oeffnungen.0.insert(10, typ());
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    assert_eq!(offen(&p), ALLE);
    assert_eq!(vorher.veraltet(&p.doc, &p.book), ALLE);

    // Nur die Laibung kennt die Aufweitung außen.
    let vorher = daten(&p);
    let mut book = p.book.clone();
    let mut form = Profile { key: "Probe".into(), ..Profile::default() };
    form.openings.insert(10, Splay { start: 0.1, end: 0.1 });
    book.volumes.forms.0.insert(1, form);
    assert_eq!(vorher.veraltet(&p.doc, &book), [Anschluss::Laibung]);
}

#[test]
fn agent_verwendet_denselben_befehl_und_sieht_neue_freiraeume() {
    let json = r#"{"befehl":"setzen","teil":10,"freiraum":{"fuge_oben":20,"quelle":"Aufmaß"}}"#;
    assert_eq!(Befehl::aus_json(json).unwrap(), fuge_oben(20.));
    assert!(Befehl::aus_json(r#"{"befehl":"setzen","teil":10,"freiraum":{"spalt":20}}"#).is_err());

    // Ein Entwurf aus der Zeit vor der Eingabe ist nicht mehr aktuell.
    let mut p = plan();
    let entwurf = Draft::new(&p.book, Basis::read(&p.doc, 10).unwrap());
    assert!(entwurf.fresh(&p.doc, &p.book));
    p.freiraum(&Befehl::aus_json(json).unwrap()).unwrap();
    assert!(!entwurf.fresh(&p.doc, &p.book));
}

#[test]
fn freiraeume_werden_gespeichert_und_alte_projekte_bleiben_lesbar() {
    let mut p = plan();
    p.freiraum(&fuge_oben(17.5)).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (doc, book) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(book.freiraeume, p.book.freiraeume);
    assert_eq!(ableiten(&doc, &book, 10).unwrap(), daten(&p));
    // Ohne Eingabe steht nichts in der Datei, so sehen auch alte Projekte aus.
    let p = plan();
    let leer = crate::detail::encode(&p.doc, &p.book);
    assert!(!leer.contains("freiraeume"));
    assert!(crate::detail::decode(leer.as_bytes()).unwrap().1.freiraeume.is_empty());
}
