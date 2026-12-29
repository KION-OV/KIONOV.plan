//! ENT-04 · Sollwerte und zulässige Abweichungen stehen in
//! `Test/ENT-04/Handrechnung.md` und sind vor dem ersten Lauf von Hand
//! festgelegt. Hier stehen sie noch einmal als Zahlen und nicht aus dem Modell
//! abgeleitet.
use super::{
    bild::Grau,
    entzerren::{bildecken, blattecken, Entzerrung, Format},
    erkennung::Wandbild,
    lesung::{self, Angaben, Bildblatt, Vorlage},
    pdf::Pdf,
    pruefung::{hinweise, kettensummen, kontrollen, masszahlen, raeume_ohne_zugang, vergleichen, wandabstand},
    pruefvorlage::{auf_blatt, beschriftung, erdgeschoss, foto, pdf, sauber, scan, Eingriffe, ECKEN},
    *,
};
use crate::{
    agent::fachauftraege::probe::{ablauf, operation, Fall},
    detail::{decode, encode},
    referenzgebaeude::leer,
};
use serde_json::json;
use std::sync::{Arc, OnceLock};

/// Anfang, Ende und Dicke in Metern.
const WAENDE: [([f64; 4], f64); 8] = [
    ([0., 0., 10., 0.], 0.36),
    ([10., 0., 10., 9.], 0.36),
    ([10., 9., 0., 9.], 0.36),
    ([0., 9., 0., 0.], 0.36),
    ([0., 3.5, 10., 3.5], 0.24),
    ([0., 5.9, 10., 5.9], 0.12),
    ([6., 0., 6., 3.5], 0.12),
    ([4., 5.9, 4., 9.], 0.12),
];
/// Mitte, Breite und Tür.
const OEFFNUNGEN: [(f64, f64, f64, bool); 13] = [
    (1.8, 0., 1.51, false),
    (4.3, 0., 1.51, false),
    (8., 0., 1.51, false),
    (10., 1.8, 1.01, false),
    (2., 9., 1.51, false),
    (7., 9., 2.51, false),
    (0., 1.8, 1.01, false),
    (0., 7.4, 1.01, false),
    (0., 4.9, 1.135, true),
    (1.5, 3.5, 0.885, true),
    (8.8, 3.5, 0.885, true),
    (2., 5.9, 0.885, true),
    (8.9, 5.9, 0.885, true),
];
/// Innenflächen in m² mit einem Punkt im Raum.
const RAEUME: [(f64, f64, f64); 5] =
    [(3., 1.7, 18.432), (8., 1.7, 12.032), (2., 4.7, 21.401), (2., 7.5, 10.754), (7., 7.5, 16.474)];

/// Zulässige Abweichungen in Metern.
#[derive(Clone, Copy)]
struct Grenzen {
    achse: f64,
    dicke: f64,
    mitte: f64,
    breite: f64,
    kontrolle: f64,
}
const SAUBER: Grenzen = Grenzen { achse: 0.01, dicke: 0.02, mitte: 0.02, breite: 0.03, kontrolle: 0.02 };
const SCAN: Grenzen = Grenzen { achse: 0.02, dicke: 0.03, mitte: 0.03, breite: 0.04, kontrolle: 0.04 };
const FOTO: Grenzen = Grenzen { achse: 0.03, dicke: 0.03, mitte: 0.04, breite: 0.05, kontrolle: 0.05 };

fn doc() -> &'static Doc {
    static DOC: OnceLock<Doc> = OnceLock::new();
    DOC.get_or_init(|| erdgeschoss().unwrap())
}
fn vorlage(bild: Grau) -> Vorlage {
    Vorlage { datei: "Plan.png".into(), summe: "a".repeat(64), seite: 0, seiten: 1, bild: Arc::new(bild), hinweis: None }
}
fn lesen(name: &str, bild: Grau, ecken: Option<[Pt; 4]>) -> (Blatt, Bildblatt) {
    let format = if ecken.is_some() { Format::DinQuer } else { Format::WieImBild };
    let e = Entzerrung::neu(ecken.unwrap_or_else(|| bildecken(&bild)), format).unwrap().ausrichten(&bild).unwrap();
    // Das Blatt misst 17,82 m. Den Maßstab setzt K1 mit 10,36 m.
    let k = e.b / 17.82;
    let p = |x: f64| auf_blatt(Pt::new(x, -1.9)) * k;
    let a = Angaben {
        name: name.into(),
        strecke: (p(-0.18), p(10.18)),
        laenge: 10.36,
        geschoss: 0,
        hoehe: Some(2.73),
        wandbild: Wandbild::Selbst,
    };
    lesung::blatt(&vorlage(bild), &e, &a).unwrap()
}
fn rein() -> &'static (Blatt, Bildblatt) {
    static B: OnceLock<(Blatt, Bildblatt)> = OnceLock::new();
    B.get_or_init(|| lesen("Sauber", sauber(doc(), &Eingriffe::default()), None))
}
fn aus_scan() -> &'static (Blatt, Bildblatt) {
    static B: OnceLock<(Blatt, Bildblatt)> = OnceLock::new();
    B.get_or_init(|| lesen("Scan", scan(&sauber(doc(), &Eingriffe::default())), None))
}
fn aus_foto() -> &'static (Blatt, Bildblatt) {
    static B: OnceLock<(Blatt, Bildblatt)> = OnceLock::new();
    B.get_or_init(|| lesen("Foto", foto(&sauber(doc(), &Eingriffe::default())).unwrap(), Some(ECKEN)))
}
fn zahl(b: &Blatt, f: fn(&Was) -> bool) -> usize {
    b.teile.iter().filter(|t| f(&t.was)).count()
}
fn wand_bei(b: &Blatt, [x0, y0, x1, y1]: [f64; 4]) -> (&Teil, f64) {
    let soll = (auf_blatt(Pt::new(x0, y0)), auf_blatt(Pt::new(x1, y1)));
    b.teile
        .iter()
        .filter_map(|t| match &t.was {
            Was::Wand { a, b, .. } => wandabstand(soll, (*a, *b)).map(|d| (t, d)),
            _ => None,
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_else(|| panic!("Wand bei {x0}|{y0} fehlt"))
}
fn oeffnung_bei(b: &Blatt, x: f64, y: f64) -> (&Teil, f64) {
    let soll = auf_blatt(Pt::new(x, y));
    b.teile
        .iter()
        .filter(|t| matches!(t.was, Was::Oeffnung { .. }))
        .map(|t| (t, t.was.ort().dist(soll)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

/// Vergleicht ein ungestörtes Blatt mit allen Sollwerten.
fn vollstaendig(b: &Blatt, g: Grenzen) {
    assert_eq!(zahl(b, |w| matches!(w, Was::Wand { .. })), 8, "{}", b.name);
    assert_eq!(zahl(b, |w| matches!(w, Was::Oeffnung { .. })), 13, "{}", b.name);
    assert_eq!(zahl(b, |w| matches!(w, Was::Raum { .. })), 5, "{}", b.name);
    for (lage, dicke) in WAENDE {
        let (t, d) = wand_bei(b, lage);
        assert!(d <= g.achse, "{}: {} liegt {d:.3} m neben {lage:?}", b.name, t.name());
        let Was::Wand { dicke: ist, .. } = t.was else { unreachable!() };
        assert!((ist - dicke).abs() <= g.dicke, "{}: {} ist {ist:.3} m dick", b.name, t.name());
        assert_eq!(t.unsicher, None, "{}: {}", b.name, t.name());
    }
    for (x, y, soll, tuer) in OEFFNUNGEN {
        let (t, d) = oeffnung_bei(b, x, y);
        assert!(d <= g.mitte, "{}: {} liegt {d:.3} m neben {x}|{y}", b.name, t.name());
        let Was::Oeffnung { breite, typ, anschlag, .. } = &t.was else { unreachable!() };
        assert!((breite - soll).abs() <= g.breite, "{}: {} ist {breite:.3} m breit", b.name, t.name());
        assert_eq!(*typ, if tuer { Typ::Tuer } else { Typ::Fenster }, "{}: {}", b.name, t.name());
        assert_eq!(anschlag.is_some(), tuer);
    }
    // Ein Grundriss ohne Pfeil sagt nicht, wo oben ist.
    let t = b.teile.iter().find(|t| matches!(t.was, Was::Treppe { .. })).expect("Treppe");
    let Was::Treppe { linien, aufwaerts, breite, start, ende } = &t.was else { unreachable!() };
    assert_eq!((*linien, *aufwaerts), (17, None), "{}", b.name);
    assert!((breite - 1.).abs() <= g.breite && (start.dist(*ende) - 4.32).abs() <= g.breite, "{}: {:?}", b.name, t.was);
    assert!(t.unsicher.is_some() && annehmbar(b, t).is_err());
    // Die Gegenprobe steht quer zum Maß, das den Maßstab setzt.
    let (oben, unten) = (wand_bei(b, WAENDE[4].0).0, wand_bei(b, WAENDE[5].0).0);
    let (Was::Wand { a, dicke: d1, .. }, Was::Wand { a: c, dicke: d2, .. }) = (&oben.was, &unten.was) else {
        unreachable!()
    };
    let flur = (c.y - a.y).abs() - d1 / 2. - d2 / 2.;
    assert!((flur - 2.22).abs() <= g.kontrolle, "{}: Flurbreite {flur:.3} m", b.name);
    let texte = beschriftung(&b.teile);
    assert_eq!(texte.len(), 13, "{}: Maßstrecken", b.name);
    let k3: f64 = texte[6..]
        .iter()
        .map(|l| match &b.teil(l.teil).unwrap().was {
            Was::Mass { a, b, .. } => a.dist(*b),
            _ => 0.,
        })
        .sum();
    assert!((k3 - 9.36).abs() <= g.kontrolle, "{}: K3 gemessen {k3:.3} m", b.name);
    // Alles beginnt als unbestätigter Vorschlag.
    assert!(b.teile.iter().all(|t| t.stand == Stand::Vorschlag && t.geprueft.is_none()));
}

#[test]
fn sauberes_blatt_haelt_die_grenzen() {
    vollstaendig(&rein().0, SAUBER);
}
#[test]
fn verrauschter_scan_haelt_die_grenzen() {
    let b = &aus_scan().0;
    vollstaendig(b, SCAN);
    // Der Scan liegt 1,2 Grad schief, 0,1 Grad sind auf 10 m schon 17 mm.
    assert!((b.herkunft.drehung.to_degrees().abs() - 1.2).abs() < 0.1, "{}", b.herkunft.drehung.to_degrees());
}
#[test]
fn schraeges_foto_haelt_die_grenzen() {
    vollstaendig(&aus_foto().0, FOTO);
}

/// Die vorgeschlagenen Ecken reichen, um alles zu finden. Genau setzt sie die
/// Person.
#[test]
fn blattrand_im_foto_wird_vorgeschlagen() {
    let bild = foto(&sauber(doc(), &Eingriffe::default())).unwrap();
    let ecken = blattecken(&bild).expect("Blattrand");
    for (ist, soll) in ecken.iter().zip(ECKEN) {
        assert!(ist.dist(soll) < 8., "{ist:?} statt {soll:?}");
    }
    let (b, _) = lesen("Foto mit Vorschlag", bild, Some(ecken));
    assert_eq!(zahl(&b, |w| matches!(w, Was::Wand { .. })), 8);
    assert_eq!(zahl(&b, |w| matches!(w, Was::Oeffnung { .. })), 13);
    // Ein Scan ohne Tisch darum hat keinen eigenen Rand.
    assert_eq!(blattecken(&sauber(doc(), &Eingriffe::default())), None);
}

#[test]
fn scan_und_foto_liegen_uebereinander() {
    let v = vergleichen(&aus_scan().0, &aus_foto().0);
    assert_eq!((v.waende.len(), v.oeffnungen.len()), (8, 13), "{v:#?}");
    assert!(v.nur_erstes.is_empty() && v.nur_zweites.is_empty() && v.andere_art.is_empty(), "{v:#?}");
    // Das ist dasselbe Blatt, deshalb zählt auch die Lage auf dem Papier.
    for (a, b, _) in &v.waende {
        let was = |b: &Blatt, nr: u32| match b.teil(nr).unwrap().was {
            Was::Wand { a, b, .. } => (a, b),
            _ => unreachable!(),
        };
        let d = wandabstand(was(&aus_scan().0, *a), was(&aus_foto().0, *b)).unwrap();
        assert!(d <= 0.05, "W{a} und W{b}: {d:.3} m");
    }
}

fn gestoert() -> Blatt {
    let e = Eingriffe {
        ohne_symbol: vec![Pt::new(1.5, 3.5)],
        zugezeichnet: vec![Pt::new(2., 5.9)],
        verdeckt: Some((Pt::new(5.7, 1.), Pt::new(6.3, 2.))),
        fehlerfrei: true,
    };
    lesen("Gestört", sauber(doc(), &e), None).0
}

/// Verdeckte und fehlende Teile bleiben offen, nichts wird dazu erfunden.
#[test]
fn verdeckte_und_fehlende_teile_bleiben_offen() {
    let b = gestoert();
    let (t, d) = oeffnung_bei(&b, 1.5, 3.5);
    assert!(d <= 0.02 && matches!(t.was, Was::Oeffnung { typ: Typ::Offen, anschlag: None, .. }), "{:?}", t.was);
    assert!(t.unsicher.is_some() && annehmbar(&b, t).is_err());

    // Die Wand C ist auf einem Meter überdeckt.
    let (t, d) = oeffnung_bei(&b, 6., 1.5);
    let Was::Oeffnung { breite, typ, .. } = &t.was else { unreachable!() };
    assert!(d <= 0.02 && (breite - 1.).abs() <= 0.03 && *typ == Typ::Offen, "{:?}", t.was);

    // 13 Öffnungen, eine zugezeichnet, eine überdeckte Stelle dazu.
    assert_eq!(zahl(&b, |w| matches!(w, Was::Oeffnung { .. })), 13);
    assert!(oeffnung_bei(&b, 2., 5.9).1 > 0.5, "Die zugezeichnete Tür wird nicht behauptet");
    let ohne = raeume_ohne_zugang(&b);
    assert_eq!(ohne.len(), 1, "{ohne:?}");
    assert!(ohne[0].dist(auf_blatt(Pt::new(2., 7.44))) < 0.6, "{ohne:?}");
    let h = hinweise(&b);
    assert!(h.iter().any(|h| h.text.contains("Raum ohne Tür")));
    assert_eq!(h.iter().filter(|h| h.schwer).count(), 2, "{h:#?}");
}

/// Ein Projekt mit einem eingelesenen Blatt.
fn projekt(b: &Blatt) -> (Box<Plan>, u32) {
    let mut p = leer("Papierplan");
    p.konto.ohne_ki();
    Vorgang::Einlesen { akte: Box::new(b.clone()), ersetzt: None }.ausfuehren(&mut p).unwrap();
    let nr = p.book.papierplaene.zaehler;
    (p, nr)
}
fn akte(p: &Plan, nr: u32) -> &Blatt {
    p.book.papierplaene.blatt(nr).unwrap()
}
fn tun(p: &mut Plan, v: Vorgang) -> R<String> {
    v.ausfuehren(p)
}

#[test]
fn masszahlen_in_ueblichen_schreibweisen() {
    for (text, gemessen, soll) in [
        ("5,76", 5.7, 5.76),
        ("36", 0.35, 0.36),
        ("36⁵", 0.35, 0.365),
        ("1,01⁵", 1., 1.015),
        ("36^5", 0.35, 0.365),
        ("3760", 3.7, 3.76),
        ("376 cm", 3.7, 3.76),
        ("2.22", 2.2, 2.22),
        ("36,5", 0.37, 0.365),
        ("2,5", 2.4, 2.5),
    ] {
        let ist = masse::deuten(text, gemessen).unwrap();
        assert!((ist - soll).abs() < 1e-9, "{text}: {ist}");
    }
    for text in ["", "abc", "3,6,7", "1O,36", "-5", "3,6789", "½"] {
        assert!(masse::lesarten(text).is_err(), "{text}");
    }
    // Die Messung wählt nur die Einheit. Eine falsche Zahl bleibt falsch.
    assert_eq!(masse::deuten("3,67", 3.76).unwrap(), 3.67);
}

#[test]
fn lesefehler_faellt_in_maszahl_und_summe_auf() {
    let (mut p, nr) = projekt(&rein().0);
    let lesarten = beschriftung(&akte(&p, nr).teile);
    tun(&mut p, Vorgang::Texte { blatt: nr, lesarten }).unwrap();
    let b = akte(&p, nr);
    let falsch: Vec<_> = masszahlen(b).into_iter().filter(|p| !p.stimmt()).collect();
    assert_eq!(falsch.len(), 1, "{falsch:#?}");
    assert_eq!(falsch[0].soll, 3.67);
    // −0,09 m, die Messung selbst darf um die Öffnungsbreite des Strichs streuen.
    assert!((falsch[0].abweichung() + 0.09).abs() <= 0.02, "{}", falsch[0].text());
    let summe = kettensummen(b);
    assert_eq!(summe.len(), 1, "{summe:#?}");
    assert!((summe[0].soll - 10.27).abs() < 1e-9 && (summe[0].gemessen - 10.36).abs() < 1e-9);
    assert!(!summe[0].stimmt());
    assert_eq!(hinweise(b).iter().filter(|h| h.schwer).count(), 2);

    // Richtig abgelesen verschwinden beide Hinweise.
    let teil = falsch[0].teile[0];
    tun(&mut p, Vorgang::Texte { blatt: nr, lesarten: vec![Lesart { teil, text: "3,76".into() }] }).unwrap();
    assert_eq!(hinweise(akte(&p, nr)).iter().filter(|h| h.schwer).count(), 0);
    // Gelesenes bleibt unsicher, bis jemand es am Papier vergleicht.
    assert!(akte(&p, nr).teil(teil).unwrap().unsicher.is_some());
}

/// Quer zum Maßstab gemessen: außen von Nord nach Süd 9,36 m.
#[test]
fn falscher_massstab_faellt_am_kontrollmass_auf() {
    let (mut p, nr) = projekt(&aus_scan().0);
    let ort = |y: f64| auf_blatt(Pt::new(-1.2, y));
    let mass = Kontrollmass { name: "Hauslänge".into(), a: ort(-0.18), b: ort(9.18), soll: 9.36 };
    tun(&mut p, Vorgang::KontrolleSetzen { blatt: nr, mass: mass.clone() }).unwrap();
    assert!(kontrollen(akte(&p, nr))[0].stimmt());
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    tun(&mut p, Vorgang::KontrolleSetzen { blatt: nr, mass: Kontrollmass { soll: 9.86, ..mass } }).unwrap();
    // 9,36 statt 9,86 m sind fünf Prozent. So entsteht keine Wand.
    let fehler = tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap_err();
    assert!(fehler.contains("Maßstab"), "{fehler}");
    assert!(p.doc.items.is_empty());
}

#[test]
fn bestand_entsteht_in_einem_schritt() {
    let (mut p, nr) = projekt(&rein().0);
    assert!(tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).is_err(), "Noch nichts angenommen");
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    // Die Hebeschiebetür ist im Plan nur verglast. Die Art ändert eine Person.
    let (breit, wand) = {
        let t = oeffnung_bei(akte(&p, nr), 7., 9.).0;
        (t.nr, t.was.clone())
    };
    let Was::Oeffnung { wand, mitte, breite, .. } = wand else { unreachable!() };
    let was = Was::Oeffnung { wand, mitte, breite, typ: Typ::Tuer, anschlag: None };
    tun(&mut p, Vorgang::Aendern { blatt: nr, teil: breit, was }).unwrap();
    // Ein Raumname, von Hand gelesen und einzeln angenommen.
    let flur = {
        let mitte = auf_blatt(Pt::new(5., 4.7));
        let raum = |t: &&Teil| matches!(t.was, Was::Raum { .. });
        akte(&p, nr).teile.iter().filter(raum).min_by(|a, b| a.was.ort().dist(mitte).total_cmp(&b.was.ort().dist(mitte))).unwrap().nr
    };
    tun(&mut p, Vorgang::Texte { blatt: nr, lesarten: vec![Lesart { teil: flur, text: "Flur".into() }] }).unwrap();
    tun(&mut p, Vorgang::Annehmen { blatt: nr, teile: vec![flur] }).unwrap();

    let (doc_vorher, akte_vorher, schritte) = (p.doc.clone(), p.book.papierplaene.clone(), p.back.len());
    tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let art = |k: Kind| p.doc.items.iter().filter(|i| i.kind == k).count();
    assert_eq!((art(Kind::Wall), art(Kind::Window), art(Kind::Door)), (8, 7, 6));
    // Die Ecke oben links liegt im Nullpunkt, damit gelten die Sollwerte im Modell.
    for ([x0, y0, x1, y1], dicke) in WAENDE {
        let soll = (Pt::new(x0, y0), Pt::new(x1, y1));
        let w = p.doc.items.iter().filter(|i| i.kind == Kind::Wall);
        let d = w.filter_map(|w| wandabstand(soll, (w.a, w.b)).map(|d| (d, w.thick, w.height)));
        let (d, t, h) = d.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        // Ein Bildpunkt für die Achse und einer für den Bezugspunkt.
        assert!(d <= 0.02 && (t - dicke).abs() <= SAUBER.dicke && h == 2.73, "{x0}|{y0}: {d} {t} {h}");
    }
    let raeume = raeume::erkennen(&p.doc);
    assert_eq!(raeume.len(), 5);
    for (x, y, soll) in RAEUME {
        let r = raeume.iter().find(|r| crate::gelaende::contains_path(&r.punkte, &[Pt::new(x, y)]));
        let ist = r.unwrap_or_else(|| panic!("Raum bei {x}|{y} fehlt")).flaeche;
        assert!((ist - soll).abs() <= 0.25, "Raum bei {x}|{y}: {ist:.3} statt {soll} m²");
    }
    assert!(p.book.rooms.records.iter().any(|r| r.info.name == "Flur"));
    // Türen schlagen auf dieselbe Seite auf wie auf dem Papier.
    for o in doc().items.iter().filter(|i| i.kind == Kind::Door && i.a.dist(i.b) < 2.) {
        let nah = p.doc.items.iter().filter(|i| i.kind == Kind::Door).map(|i| i.leaf().dist(o.leaf()));
        assert!(nah.fold(f64::INFINITY, f64::min) < 0.1, "Flügel bei {:?}", o.leaf());
    }
    // Es ist Bestand und kein Neubau.
    assert_eq!(p.book.phases.umfang(), [21]);
    // Übernommen heißt nicht bestätigt.
    let b = akte(&p, nr);
    let drin: Vec<&Teil> = b.teile.iter().filter(|t| t.stand.uebernommen()).collect();
    assert_eq!(drin.len(), 22, "8 Wände, 13 Öffnungen, 1 Raum");
    assert!(drin.iter().all(|t| t.geprueft.is_none()));
    assert!(tun(&mut p, Vorgang::Einstellen { blatt: nr, geschoss: Some(1), hoehe: None }).is_err());

    p.history(false);
    assert_eq!(p.doc, doc_vorher);
    assert_eq!(p.book.papierplaene, akte_vorher);
    assert!(p.book.phases.is_empty());
    p.history(true);
    assert_eq!(p.doc.items.len(), 21);
}

#[test]
fn offenes_haelt_die_uebernahme_auf() {
    let (mut p, nr) = projekt(&gestoert());
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    let (tuer, loch) = {
        let b = akte(&p, nr);
        (oeffnung_bei(b, 1.5, 3.5).0.clone(), oeffnung_bei(b, 6., 1.5).0.clone())
    };
    let fehler = tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap_err();
    assert!(fehler.contains(&tuer.name()) && fehler.contains(&loch.name()), "{fehler}");
    assert!(tun(&mut p, Vorgang::Annehmen { blatt: nr, teile: vec![loch.nr] }).is_err(), "Die Art ist offen");

    // Die eine Lücke wird eine Tür, an der überdeckten Stelle bleibt die Wand offen.
    let mit = |t: &Teil, neu: Typ| match t.was.clone() {
        Was::Oeffnung { wand, mitte, breite, .. } => Was::Oeffnung { wand, mitte, breite, typ: neu, anschlag: None },
        w => w,
    };
    for (t, typ) in [(&tuer, Typ::Tuer), (&loch, Typ::Luecke)] {
        tun(&mut p, Vorgang::Aendern { blatt: nr, teil: t.nr, was: mit(t, typ) }).unwrap();
        let neu = akte(&p, nr).teil(t.nr).unwrap();
        assert_eq!((neu.gelesen.as_ref(), &neu.unsicher), (Some(&t.was), &None), "Die erste Lesart bleibt");
        tun(&mut p, Vorgang::Annehmen { blatt: nr, teile: vec![t.nr] }).unwrap();
    }
    tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap();
    // Sieben ganze Wände und zwei Stücke der Wand C.
    let c: Vec<&Item> = p.doc.items.iter().filter(|i| i.kind == Kind::Wall && (i.a.x - 6.).abs() < 0.03 && (i.b.x - 6.).abs() < 0.03).collect();
    assert_eq!(c.len(), 2);
    assert_eq!(p.doc.items.iter().filter(|i| i.kind == Kind::Wall).count(), 9);
    assert_eq!(p.doc.items.iter().filter(|i| i.kind.is_opening()).count(), 12);
}

#[test]
fn fehlende_hoehe_und_doppelte_waende_werden_genannt() {
    let mut b = rein().0.clone();
    b.hoehe = None;
    let (mut p, nr) = projekt(&b);
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    let fehler = tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap_err();
    assert!(fehler.contains("lichte Höhe"), "{fehler}");
    tun(&mut p, Vorgang::Einstellen { blatt: nr, geschoss: None, hoehe: Some(2.73) }).unwrap();
    tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap();

    // Derselbe Plan als Foto darf keine zweiten Wände erzeugen.
    let foto = Box::new(aus_foto().0.clone());
    tun(&mut p, Vorgang::Einlesen { akte: foto, ersetzt: None }).unwrap();
    let zwei = p.book.papierplaene.zaehler;
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: zwei }).unwrap();
    let fehler = tun(&mut p, Vorgang::Uebernehmen { blatt: zwei }).unwrap_err();
    assert!(fehler.contains("ausrichten"), "{fehler}");
    let punkte = [(0., 0.), (10., 0.), (10., 9.)].map(|(x, y)| Pt::new(x, y));
    let punkte = punkte.map(|modell| Passpunkt { blatt: auf_blatt(modell), modell }).to_vec();
    tun(&mut p, Vorgang::Ausrichten { blatt: zwei, punkte }).unwrap();
    let vorher = p.doc.clone();
    let fehler = tun(&mut p, Vorgang::Uebernehmen { blatt: zwei }).unwrap_err();
    assert!(fehler.contains("vorhandenen Wand"), "{fehler}");
    assert_eq!(p.doc, vorher);
}

/// Zahlen aus der Handrechnung.
#[test]
fn ausrichten_ueber_gemeinsame_punkte() {
    let pp = |a: (f64, f64), b: (f64, f64)| Passpunkt { blatt: Pt::new(a.0, a.1), modell: Pt::new(b.0, b.1) };
    let zwei = [pp((1., 1.), (2., 3.)), pp((9., 1.), (2., 11.))];
    let a = lage::ausgleich(&zwei).unwrap();
    assert_eq!(a.lage.grad, 90.);
    assert!(a.lage.versatz.dist(Pt::new(3., 2.)) < 1e-9 && a.groesster() < 1e-9);
    assert!(a.lage.punkt(Pt::new(9., 7.)).dist(Pt::new(-4., 11.)) < 1e-9);
    assert!(a.lage.zurueck(Pt::new(-4., 11.)).dist(Pt::new(9., 7.)) < 1e-9);

    // Der dritte Punkt liegt 5 cm daneben.
    let a = lage::ausgleich(&[zwei[0], zwei[1], pp((9., 7.), (-4.05, 11.))]).unwrap();
    assert_eq!(a.lage.grad, 90.);
    for (ist, soll) in a.rest.iter().zip([0.05 / 3., 0.05 / 3., 0.1 / 3.]) {
        assert!((ist - soll).abs() < 1e-9, "{:?}", a.rest);
    }
    assert!(a.text().contains("0,033 m"), "{}", a.text());

    assert!(lage::ausgleich(&zwei[..1]).is_err());
    assert!(lage::ausgleich(&[zwei[0], zwei[0]]).is_err());
    // 8 m auf dem Blatt und 4 m im Modell sind ein anderer Maßstab.
    assert!(lage::ausgleich(&[zwei[0], pp((9., 1.), (2., 7.))]).is_err());
}

#[test]
fn zweites_geschoss_liegt_auf_dem_ersten() {
    let (mut p, unten) = projekt(&rein().0);
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: unten }).unwrap();
    tun(&mut p, Vorgang::Uebernehmen { blatt: unten }).unwrap();
    let eg = p.doc.clone();
    // Der Scan dient hier als Plan des Obergeschosses.
    let mut b = aus_scan().0.clone();
    (b.geschoss, b.hoehe) = (1, Some(2.5));
    tun(&mut p, Vorgang::Einlesen { akte: Box::new(b), ersetzt: None }).unwrap();
    let nr = p.book.papierplaene.zaehler;
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    let punkte = [(0., 0.), (10., 0.), (10., 9.)].map(|(x, y)| Pt::new(x, y));
    let punkte = punkte.map(|modell| Passpunkt { blatt: auf_blatt(modell), modell }).to_vec();
    tun(&mut p, Vorgang::Ausrichten { blatt: nr, punkte }).unwrap();
    let schritte = p.back.len();
    tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap();
    assert_eq!(p.back.len(), schritte + 1);

    let h = p.book.house.as_ref().expect("Gebäude");
    assert_eq!((h.levels.len(), h.levels[1].clear), (2, 2.5));
    assert_eq!(*h.doc(&p.doc, 0), eg, "Das Erdgeschoss bleibt");
    let og = h.doc(&p.doc, 1);
    assert_eq!(og.items.iter().filter(|i| i.kind == Kind::Wall).count(), 8);
    for ([x0, y0, x1, y1], _) in WAENDE {
        let soll = (Pt::new(x0, y0), Pt::new(x1, y1));
        let w = og.items.iter().filter(|i| i.kind == Kind::Wall).filter_map(|w| wandabstand(soll, (w.a, w.b)));
        assert!(w.fold(f64::INFINITY, f64::min) <= SCAN.achse, "{x0}|{y0}");
    }
    assert_eq!(p.book.phases.umfang(), [21, 21]);

    // Die Treppe braucht erst die Laufrichtung, dann geht sie ins Modell.
    let t = akte(&p, unten).teile.iter().find(|t| matches!(t.was, Was::Treppe { .. })).unwrap().clone();
    let Was::Treppe { start, ende, breite, linien, .. } = t.was else { unreachable!() };
    let was = Was::Treppe { start, ende, breite, linien, aufwaerts: Some(true) };
    tun(&mut p, Vorgang::Aendern { blatt: unten, teil: t.nr, was }).unwrap();
    tun(&mut p, Vorgang::Annehmen { blatt: unten, teile: vec![t.nr] }).unwrap();
    tun(&mut p, Vorgang::Uebernehmen { blatt: unten }).unwrap();
    assert!(akte(&p, unten).teil(t.nr).unwrap().stand.uebernommen());
}

#[test]
fn korrigieren_verwerfen_und_bestaetigen() {
    let (mut p, nr) = projekt(&rein().0);
    let w = wand_bei(akte(&p, nr), WAENDE[7].0).0.clone();
    let Was::Wand { a, b, .. } = w.was else { unreachable!() };
    let geprueft = |teile| Vorgang::Bestaetigen { blatt: nr, teile, person: "Prüfperson".into(), datum: "2026-12-29".into() };
    assert!(tun(&mut p, geprueft(vec![w.nr])).is_err(), "Erst annehmen");
    tun(&mut p, Vorgang::Annehmen { blatt: nr, teile: vec![w.nr] }).unwrap();
    tun(&mut p, geprueft(vec![w.nr])).unwrap();
    assert!(akte(&p, nr).teil(w.nr).unwrap().geprueft.is_some());
    // Eine Korrektur hebt die Prüfung auf und merkt sich die erste Lesart.
    tun(&mut p, Vorgang::Aendern { blatt: nr, teil: w.nr, was: Was::Wand { a, b, dicke: 0.115 } }).unwrap();
    let t = akte(&p, nr).teil(w.nr).unwrap();
    assert!(t.geprueft.is_none() && t.gelesen.as_ref() == Some(&w.was));
    // Eine Wand wird nicht zur Öffnung.
    let falsch = Was::Raum { punkt: a, name: "Bad".into() };
    assert!(tun(&mut p, Vorgang::Aendern { blatt: nr, teil: w.nr, was: falsch }).is_err());

    // Mit der Wand A entfallen ihre zwei Türen.
    let wand = wand_bei(akte(&p, nr), WAENDE[4].0).0.nr;
    tun(&mut p, Vorgang::Verwerfen { blatt: nr, teile: vec![wand] }).unwrap();
    assert_eq!(akte(&p, nr).teile.iter().filter(|t| !t.gilt()).count(), 3);
    p.history(false);
    assert_eq!(akte(&p, nr).teile.iter().filter(|t| !t.gilt()).count(), 0);

    // Eine Öffnung bleibt auf ihrer Wand.
    let weit = Was::Oeffnung { wand, mitte: auf_blatt(Pt::new(9.9, 3.5)), breite: 1., typ: Typ::Tuer, anschlag: None };
    assert!(tun(&mut p, Vorgang::Ergaenzen { blatt: nr, was: weit }).is_err());
    let neben = Was::Oeffnung { wand, mitte: auf_blatt(Pt::new(5., 3.9)), breite: 1., typ: Typ::Tuer, anschlag: None };
    tun(&mut p, Vorgang::Ergaenzen { blatt: nr, was: neben }).unwrap();
    let t = akte(&p, nr).teile.last().unwrap();
    assert!(t.ergaenzt && (t.was.ort().y - auf_blatt(Pt::new(0., 3.5)).y).abs() <= SAUBER.achse);
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    let ohne = encode(&Doc::default(), &Book::default());
    assert!(!ohne.contains("papierplaene"), "Ohne Papierplan steht das Feld nicht in der Datei");
    assert!(decode(ohne.as_bytes()).unwrap().1.papierplaene.is_empty());

    let (mut p, nr) = projekt(&rein().0);
    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    tun(&mut p, Vorgang::Uebernehmen { blatt: nr }).unwrap();
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!((d, &b.papierplaene), (p.doc.clone(), &p.book.papierplaene));

    let mut kaputt = p.book.clone();
    kaputt.papierplaene.blaetter[0].teile[0].nr = 0;
    assert!(decode(encode(&p.doc, &kaputt).as_bytes()).is_err());
    // Ein Pfad gehört nicht ins Projekt.
    let mut kaputt = p.book.clone();
    kaputt.papierplaene.blaetter[0].herkunft.datei = "Ordner/Plan.png".into();
    assert!(decode(encode(&p.doc, &kaputt).as_bytes()).is_err());
}

#[test]
fn pdf_mit_bild_und_mit_linien() {
    let bild = sauber(doc(), &Eingriffe::default());
    let daten = pdf(&bild);
    let v = lesung::oeffnen("Plan.pdf", &daten, 1).unwrap();
    assert_eq!((v.seite, v.seiten, v.summe.len()), (1, 1, 64));
    // Bei 300 Punkten je Zoll ist ein Bildpunkt wieder ein Bildpunkt, dazu
    // kommt der Rand von 10 Punkten.
    let rand = 10. * 300. / 72.;
    assert!((v.bild.b as f64 - 1782. - 2. * rand).abs() <= 2., "{}", v.bild.b);
    let e = Entzerrung::neu(bildecken(&v.bild), Format::WieImBild).unwrap();
    let ort = |x: f64| auf_blatt(Pt::new(x, -1.9)) * 100. + Pt::new(rand, rand);
    let a = Angaben {
        name: "PDF".into(),
        strecke: (ort(-0.18), ort(10.18)),
        laenge: 10.36,
        geschoss: 0,
        hoehe: None,
        wandbild: Wandbild::Selbst,
    };
    let (b, _) = lesung::blatt(&v, &e, &a).unwrap();
    assert_eq!(zahl(&b, |w| matches!(w, Was::Wand { .. })), 8);
    assert_eq!(zahl(&b, |w| matches!(w, Was::Oeffnung { .. })), 13);

    // Gezeichnet: gefülltes Rechteck von 200 × 100 Punkten und eine Linie.
    let zeichnung = |inhalt: &str| {
        format!(
            "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /MediaBox [0 0 720 720] >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R >> endobj\n4 0 obj << /Length {} >> stream\n{inhalt}\nendstream endobj\n",
            inhalt.len()
        )
    };
    let p = Pdf::lesen(zeichnung("0 g 100 500 200 100 re f 2 w 100 100 m 400 100 l S").as_bytes()).unwrap();
    let (g, hinweis) = p.seite(0).unwrap();
    // 720 Punkte sind 10 Zoll, also 3000 Bildpunkte. Y zählt von unten.
    assert_eq!((g.b, g.h, hinweis), (3000, 3000, None));
    let an = |x: f64, y: f64| g.an((x * 300. / 72.) as usize, ((720. - y) * 300. / 72.) as usize);
    assert_eq!([an(200., 550.), an(90., 550.), an(200., 620.), an(300., 100.), an(300., 110.)], [0, 255, 255, 0, 255]);
    let p = Pdf::lesen(zeichnung("0 0 10 10 re f BT (5,76) Tj ET").as_bytes()).unwrap();
    assert!(p.seite(0).unwrap().1.unwrap().contains("Schrift"));

    assert!(Pdf::lesen(b"%PDF-1.4\ntrailer << /Encrypt 5 0 R >>").err().unwrap().contains("geschützt"));
    assert!(Pdf::lesen(b"%PDF-1.4\nkaputt").is_err());
    assert!(lesung::oeffnen("x.png", b"kein Bild", 0).is_err());
}

#[test]
fn bild_laesst_sich_nur_aus_derselben_datei_wiederherstellen() {
    let daten = sauber(doc(), &Eingriffe::default()).png().unwrap();
    let v = lesung::oeffnen("Plan.png", &daten, 0).unwrap();
    let e = Entzerrung::neu(bildecken(&v.bild), Format::WieImBild).unwrap();
    let ort = |x: f64| auf_blatt(Pt::new(x, -1.9)) * 100.;
    let a = Angaben {
        name: "Plan".into(),
        strecke: (ort(-0.18), ort(10.18)),
        laenge: 10.36,
        geschoss: 0,
        hoehe: None,
        wandbild: Wandbild::Selbst,
    };
    let (b, bild) = lesung::blatt(&v, &e, &a).unwrap();
    assert_eq!(*lesung::wiederherstellen(&b, "Plan.png", &daten).unwrap().bild, *bild.bild);
    let andere = sauber(doc(), &Eingriffe { fehlerfrei: true, ..Default::default() }).png().unwrap();
    assert!(lesung::wiederherstellen(&b, "Plan.png", &andere).is_err());
}

/// Das Lesen kommt ohne Konto aus. Ohne geprüftes Konto lässt sich nichts zur
/// Übertragung vorbereiten, und eine Antwort trägt nur Gefragtes ein.
#[test]
fn nichts_verlaesst_das_geraet_ohne_freigabe() {
    let (blatt, bild) = rein();
    let (mut p, nr) = projekt(blatt);
    let b = akte(&p, nr).clone();
    let a = lesung::anfrage(&b, bild).unwrap();
    assert!(a.auftrag.len() <= 1600 && a.bild.starts_with(b"\x89PNG") && a.rest == 0);
    assert_eq!(a.teile.len(), 13 + 5);
    // Der Auftrag nennt weder Datei noch Projekt.
    assert!(!a.auftrag.contains("Plan.png") && !a.auftrag.contains("Papierplan"));
    assert!(p.konto.stage_image(lesung::REGELN, a.auftrag.clone(), a.bild.clone()).is_err());

    let mass = beschriftung(&b.teile)[1].teil;
    let raum = b.teile.iter().find(|t| matches!(t.was, Was::Raum { .. })).unwrap().nr;
    let wand = b.teile.iter().find(|t| matches!(t.was, Was::Wand { .. })).unwrap().nr;
    let text = json!({
        "masse": [{"nr": mass, "text": "36"}, {"nr": wand, "text": "5,76"}, {"nr": 9999, "text": "12"}],
        "raeume": [{"nr": raum, "text": "  Küche "}, {"nr": mass, "text": "Bad"}],
    });
    let (lesarten, weg) = lesung::antwort(&text.to_string(), &b, &a.teile).unwrap();
    assert_eq!((lesarten.len(), weg), (2, 3));
    tun(&mut p, Vorgang::Texte { blatt: nr, lesarten }).unwrap();
    let t = akte(&p, nr).teil(raum).unwrap();
    assert!(matches!(&t.was, Was::Raum { name, .. } if name == "Küche"));
    assert!(t.unsicher.is_some() && t.stand == Stand::Vorschlag);
    assert!(lesung::antwort("Ich habe alles gelesen.", &b, &a.teile).is_err());
    assert!(lesung::antwort("{\"masse\":[],\"raeume\":[]}", &b, &a.teile).is_err());
}

#[test]
fn agent_und_hand_gehen_denselben_weg() {
    fn stand(p: &Plan) -> (Register, Vec<u32>) {
        (p.book.papierplaene.clone(), p.doc.items.iter().filter(|i| i.a.x < 50.).map(|i| i.id).collect())
    }
    let (mut p, nr) = projekt(&rein().0);
    let fall = Fall {
        fach: &FACHAUFTRAG,
        gut: json!({"vorgang": "sichere_annehmen", "blatt": nr}),
        unbekannt: json!({"vorgang": "sichere_annehmen", "blatt": 99}),
        stand,
    };
    let v = ablauf(&mut p, &fall);
    assert_eq!(v.aenderungen.len(), 21);

    tun(&mut p, Vorgang::SichereAnnehmen { blatt: nr }).unwrap();
    let uebernehmen = json!({"vorgang": "uebernehmen", "blatt": nr});
    operation(&mut p, &FACHAUFTRAG, &uebernehmen, Some((json!({"vorgang": "uebernehmen", "blatt": 99}), "99")), stand);
    let hand = Vorgang::Uebernehmen { blatt: nr }.anwenden(&p.doc, &p.book).unwrap();
    (FACHAUFTRAG.ausfuehren)(&mut p, &uebernehmen.to_string()).unwrap();
    assert_eq!(hand.doc, p.doc);
    // Neue Bauteile erhalten bei jeder Übernahme eigene Kennungen. Teil,
    // Bauteilart und Zahl der Bauteile sind dieselben.
    let herkunft = |b: &Book| -> Vec<(u32, Was, Option<usize>)> {
        let zahl = |s: &Stand| if let Stand::Uebernommen(k) = s { Some(k.len()) } else { None };
        b.papierplaene.blatt(nr).unwrap().teile.iter().map(|t| (t.nr, t.was.clone(), zahl(&t.stand))).collect()
    };
    assert_eq!(herkunft(&hand.book), herkunft(&p.book));

    // Bestätigen und Einlesen bleiben bei der Person.
    let teil = akte(&p, nr).teile[0].nr;
    let v = json!({"vorgang": "bestaetigen", "blatt": nr, "teile": [teil], "person": "Agent", "datum": "2026-12-29"});
    assert!((FACHAUFTRAG.vorschau)(&p, &v.to_string()).unwrap_err().contains("nur eine Person"));
    tun(&mut p, Vorgang::Bestaetigen { blatt: nr, teile: vec![teil], person: "Prüfperson".into(), datum: "2026-12-29".into() }).unwrap();
    // Dateiname und Prüfperson bleiben auf dem Rechner.
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(!auszug.contains("Prüfperson") && !auszug.contains("Plan.png"));
    let frage = json!({"vorgang": "blaetter"}).to_string();
    assert!((FACHAUFTRAG.vorschau)(&p, &frage).unwrap().auskunft);
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &frage).is_err());
}
