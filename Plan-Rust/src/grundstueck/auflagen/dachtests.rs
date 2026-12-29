//! LAND-14 · Abnahme nach `Test/LAND-14/Handrechnung.md`. Die Ortsregel ist
//! erfunden, ihre Zahlen gelten nirgends.
use super::haus::BESTAND;
use super::musterhaus::{ansatz, waende, KELLER};
use super::pruefung::{pruefen, Befund, Pruefung};
use super::*;
use crate::agent::fachauftraege::probe;
use crate::app::Plan;
use crate::baukoerper::dach::{Form, Formmasse};
use crate::gebaeude::House;
use crate::grundstueck::beispiel::xy;
use crate::wegsuche::grenzwert::{Angabe, Urteil};
use eframe::egui::Context;
use serde_json::json;

const FLAECHE: &str = "Abstandsfläche";

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p
}
fn haus(form: Form, neigung: f64) -> Box<Plan> {
    let mut p = leer();
    p.abstandsflaechen_beispiel(form, neigung).unwrap();
    p
}
fn muster() -> Box<Plan> {
    haus(Form::Sattel, 45.)
}
fn lage(p: &Plan) -> haus::Hauslage {
    haus::finden(&p.doc, &p.book, BESTAND).unwrap()
}
fn gerechnet(p: &Plan) -> Pruefung {
    pruefen(&p.book, &lage(p)).unwrap()
}
fn tu(p: &mut Plan, v: Vorgang) -> R<Vec<String>> {
    p.grundstueck_anwenden(None, vec![Schritt::Auflagen(v)])
}
fn stand(p: &Plan) -> Option<Grundstueck> {
    p.book.site.grundstueck.as_deref().cloned()
}
fn auflage(p: &Plan, name: &str) -> Auflage {
    stand(p).unwrap().auflagen.finden(name).unwrap().clone()
}
/// Ändert eine Auflage und prüft neu.
fn mit(p: &mut Plan, name: &str, aendern: impl FnOnce(&mut Auflage)) -> Pruefung {
    let mut a = auflage(p, name);
    aendern(&mut a);
    tu(p, Vorgang::Auflage(a)).unwrap();
    gerechnet(p)
}
fn mass(b: Option<&Befund>) -> f64 {
    b.unwrap().mass.unwrap()
}
fn offen(b: Option<&Befund>) -> String {
    match &b.unwrap().urteil {
        Urteil::Offen(t) => t.clone(),
        u => panic!("{u:?}"),
    }
}
/// Wand mit Blick nach West, Ost, Süd oder Nord.
fn wand(p: &Pruefung, blick: XY) -> &feld::Wand {
    p.waende.iter().find(|w| w.aussen()[0] * blick[0] + w.aussen()[1] * blick[1] > 0.99).unwrap()
}
const WEST: XY = [-1., 0.];
const OST: XY = [1., 0.];
const SUED: XY = [0., -1.];
const NORD: XY = [0., 1.];

/// Abnahme: Traufseite, Giebelseite und Gebäudeecke.
#[test]
fn traufe_giebel_und_ecke_nach_handrechnung() {
    let q = gerechnet(&muster());
    assert_eq!((q.waende.len(), q.ecken.len()), (4, 4));
    for blick in [SUED, NORD] {
        let w = wand(&q, blick);
        near(w.hoehe, 5.1, 1e-6);
        near(w.dach, 1.2, 1e-6);
        near(w.tiefe, 4.08, 1e-6);
        assert!(w.profil.iter().all(|p| (p[1] - 4.08).abs() < 1e-6), "{:?}", w.profil);
    }
    for (blick, rand, first) in [(WEST, 3.12, 4.72), (OST, 2.72, 4.32)] {
        let w = wand(&q, blick);
        near(w.tiefe_bei(0.), rand, 1e-6);
        near(w.tiefe_bei(8.), rand, 1e-6);
        near(w.tiefe_bei(4.), first, 1e-6);
        near(w.tiefe_bei(2.), (rand + first) * 0.5, 1e-6);
        near(w.tiefe, first, 1e-6);
    }
    for e in &q.ecken {
        near(e.radius, 4.08, 1e-6);
        near(e.drehung.to_degrees(), 90., 1e-6);
        let r: Vec<Pt> = e.feld().iter().map(|x| Pt::new(x[0] - e.ort[0], x[1] - e.ort[1])).collect();
        near(crate::platte::flaeche(&r), 13.074, 0.001);
    }
    let b = q.finden(FLAECHE).unwrap();
    near(b.mass.unwrap(), 2.268, 0.002);
    assert_eq!(b.urteil, Urteil::Abweichung("2,27 m² zu viel".into()));
}

/// Abnahme: Der Keller fällt auf, obwohl das Erdgeschoss den Abstand einhält.
#[test]
fn keller_ueber_der_grenze_faellt_auf() {
    let p = muster();
    let q = gerechnet(&p);
    let haus = q.finden("Grenzabstand").unwrap();
    near(haus.mass.unwrap(), 4., 1e-6);
    assert_eq!(haus.urteil, Urteil::Eingehalten);
    assert!(haus.ist.contains("mit Dachüberstand 3,50 m"), "{}", haus.ist);
    let keller = q.finden_unten("Grenzabstand").unwrap();
    near(keller.mass.unwrap(), -1.5, 1e-6);
    assert_eq!(keller.urteil, Urteil::Abweichung("es fehlen 2,50 m".into()));
    for (name, oben, unten) in [("Baugrenze", 0., 27.), ("Schutzstreifen Leitung", 5., 1.)] {
        near(mass(q.finden(name)), oben, 1e-3);
        assert_eq!(q.finden(name).unwrap().urteil, Urteil::Eingehalten, "{name}");
        near(mass(q.finden_unten(name)), unten, 1e-3);
        assert_eq!(q.finden_unten(name).unwrap().urteil.rang(), 2, "{name}");
    }
    for (name, soll) in [("Gebäudehöhe", 7.65), ("Grundflächenzahl", (80. + 28.5) / 1596.), ("Geschossflächenzahl", (80. + 46.8) / 1596.)] {
        near(mass(q.finden(name)), soll, 1e-6);
        assert_eq!(q.finden(name).unwrap().urteil, Urteil::Eingehalten, "{name}");
        assert!(q.finden_unten(name).is_none());
    }
    assert_eq!(q.zahlen(), (4, 0), "{:?}", q.befunde);
    assert_eq!(q.ueberbau, [format!("{KELLER}: 9,00 m² außerhalb des Baugrundstücks, bis 1,50 m über die Grenze")]);
    let s = freigabe::sperren(&p.book, &q);
    assert!(s.iter().any(|t| t.starts_with("Grenzabstand · Untergeschosse: Abweichung")), "{s:?}");
    assert!(s.iter().any(|t| t.starts_with(KELLER)), "{s:?}");
}

#[test]
fn schnitt_zeigt_first_und_keller() {
    let p = muster();
    let q = gerechnet(&p);
    let s = schnitt::schneiden(&p.book, &lage(&p), &q).unwrap();
    near(s.ort[0], xy(0., 8.)[0], 1e-4);
    near(s.ort[1], xy(0., 8.)[1], 1e-4);
    near(s.richtung[0], -1., 1e-6);
    assert_eq!((s.haus.len(), s.unten.len()), (1, 1));
    near(s.haus[0].von, -14., 1e-4);
    near(s.haus[0].bis, -4., 1e-4);
    near(s.unten[0].von, -18., 1e-4);
    near(s.unten[0].bis, 1.5, 1e-4);
    near(s.unten[0].oben, 99.6, 1e-6);
    near(s.hauskante(), -4., 1e-4);
    near(s.abstand_unten.unwrap(), -1., 1e-9);
    near(s.abstandsflaeche.unwrap()[1], 0.72, 1e-3);
    // Der Schnitt läuft genau unter dem First.
    let first = s.dach.iter().flatten().map(|x| x[1]).fold(f64::MIN, f64::max);
    near(first, 108.1, 1e-3);
}

#[test]
fn giebelfirst_ueber_die_ganze_breite() {
    let mut p = muster();
    let q = mit(&mut p, FLAECHE, |a| a.giebelform = Some(Giebelform::Voll));
    let w = wand(&q, WEST);
    assert!(w.profil.iter().all(|x| (x[1] - 4.72).abs() < 1e-6), "{:?}", w.profil);
    near(mass(q.finden(FLAECHE)), 10.578, 0.005);
}

/// Ein fehlender Ansatz bleibt offen, solange keine Abweichung feststeht.
#[test]
fn fehlende_ansaetze_bleiben_offen() {
    let p = &mut *muster();
    let voll = auflage(p, FLAECHE);
    let ohne = |weg: &[Posten]| {
        let weg = weg.to_vec();
        move |a: &mut Auflage| a.ansaetze.retain(|k, _| !weg.contains(k))
    };
    // Eine untere Schranke reicht für eine Abweichung.
    for (fehlt, soll) in [(Posten::Traufe, 1.296), (Posten::Giebel, 0.972)] {
        let q = mit(p, FLAECHE, ohne(&[fehlt]));
        near(mass(q.finden(FLAECHE)), soll, 0.002);
        assert_eq!(q.finden(FLAECHE).unwrap().urteil.rang(), 2, "{fehlt:?}");
        tu(p, Vorgang::Auflage(voll.clone())).unwrap();
    }
    let q = mit(p, FLAECHE, ohne(&[Posten::Traufe, Posten::Giebel]));
    near(mass(q.finden(FLAECHE)), 0., 1e-6);
    let t = offen(q.finden(FLAECHE));
    assert!(t.contains("Dachhöhe an der Traufseite") && t.contains("Giebelhöhe"), "{t}");
    assert!(!t.contains("Eckbögen"), "{t}");
    let q = mit(p, FLAECHE, ohne(&[Posten::Ecken]));
    assert!(offen(q.finden(FLAECHE)).contains("Eckbögen"));
    assert!(q.ecken.is_empty());
    tu(p, Vorgang::Auflage(voll.clone())).unwrap();
    // Die Anteile gelten nur bis 40°, das Dach hat 45°.
    let grenze = ansatz(&p.book.regelwerk, 40.).unwrap();
    let q = mit(p, FLAECHE, |a| {
        a.ansaetze.insert(Posten::Neigung, grenze);
    });
    let t = offen(q.finden(FLAECHE));
    assert!(t.contains("40,0°") && t.contains("45,0°"), "{t}");
    // Ein geändertes Regelprofil entwertet auch die Ansätze.
    p.book.regelwerk.profile[0].titel = "Anderer Titel".into();
    assert!(offen(gerechnet(p).finden_unten("Grenzabstand")).contains("geändert"));
}

#[test]
fn walm_und_zelt_sind_ringsum_traufe_und_pultdach_bleibt_offen() {
    for form in [Form::Walm, Form::Zelt] {
        let q = gerechnet(&haus(form, 45.));
        for (blick, tiefe) in [(SUED, 4.08), (NORD, 4.08), (WEST, 4.08), (OST, 3.68)] {
            let w = wand(&q, blick);
            near(w.tiefe, tiefe, 1e-6);
            near(w.dach, 1.2, 1e-6);
        }
    }
    let q = halber_faktor(&mut haus(Form::Pult, 10.));
    let t = offen(q.finden(FLAECHE));
    assert!(t.contains("Dach 1") && t.contains("nicht unterstützt"), "{t}");
}

/// Faktor 0,50: Keine Fläche reicht über die Grenze, damit zeigt sich, was
/// noch offen ist.
fn halber_faktor(p: &mut Plan) -> Pruefung {
    let faktor = Angabe { wert: 0.5, fundstelle: "Erfundene Ortsregel".into(), stand: "2026".into(), profil: "muster-ortsregel".into() }.binden(&p.book.regelwerk).unwrap();
    mit(p, FLAECHE, |a| a.wert = Some(faktor))
}

#[test]
fn mansarddach_folgt_der_geknickten_giebellinie() {
    let grad = |steigung: f64| steigung.atan().to_degrees();
    let mut p = leer();
    let masse = Formmasse { hoehe: Some(2.), oben: Some(grad(2. / 3.)), ..Default::default() };
    p.abstandsflaechen_beispiel_mit(Form::Mansard, grad(2.), masse).unwrap();
    // Die Anteile gelten nur bis 50°.
    let q = gerechnet(&p);
    near(mass(q.finden(FLAECHE)), 0., 1e-6);
    assert!(offen(q.finden(FLAECHE)).contains("63,4°"));
    let grenze = ansatz(&p.book.regelwerk, 70.).unwrap();
    let q = mit(&mut p, FLAECHE, |a| {
        a.ansaetze.insert(Posten::Neigung, grenze);
    });
    for blick in [SUED, NORD] {
        near(wand(&q, blick).tiefe, 4.08, 1e-6);
    }
    let w = wand(&q, WEST);
    for (s, soll) in [(0., 3.12), (1., 3.92), (4., 4.72), (7., 3.92), (8., 3.12)] {
        near(w.tiefe_bei(s), soll, 1e-6);
    }
    near(mass(q.finden(FLAECHE)), 2.916, 0.002);
    assert_eq!(q.finden(FLAECHE).unwrap().urteil.rang(), 2);
}

#[test]
fn tonnendach_und_sheddach_bleiben_benannt_offen() {
    let q = gerechnet(&haus(Form::Tonne, 0.8_f64.asin().to_degrees()));
    let t = offen(q.finden(FLAECHE));
    assert!(t.contains("Dach 1") && t.contains("gewölbt"), "{t}");
    // Der fast waagerechte Scheitel zählt nicht als Wand.
    for (blick, tiefe) in [(SUED, 3.12), (WEST, 3.12), (OST, 2.72)] {
        near(wand(&q, blick).tiefe, tiefe, 1e-6);
    }
    let q = halber_faktor(&mut haus(Form::Shed, 0.4_f64.atan().to_degrees()));
    let t = offen(q.finden(FLAECHE));
    assert!(t.contains("Dach 1") && t.contains("nicht unterstützt"), "{t}");
}

/// Balkon im Westen oder Osten in Metern nach Osten und Norden.
fn balkon(art: crate::balkon::Art, ost: [f64; 2], nord: [f64; 2]) -> crate::balkon::Balkon {
    let umriss = [(0, 1), (1, 1), (1, 0), (0, 0)].map(|(i, j)| Pt::new(ost[i], -nord[j])).to_vec();
    let angabe = crate::balkon::Angabe {
        name: "Balkon".into(),
        art,
        ebene: 0,
        umriss,
        oberkante: 0.,
        dicke: 0.2,
        gefaelle: None,
        abdichtung: None,
        belag: None,
        gelaender: None,
        lagerung: None,
        trennung: None,
        entwaesserung: None,
        lasten: None,
    };
    crate::balkon::Balkon { id: 1, angabe }
}

#[test]
fn balkon_haelt_nur_offen_was_von_ihm_abhaengt() {
    use crate::balkon::Art::{Balkon, Loggia};
    let mut p = muster();
    p.book.balkone.liste.insert(1, balkon(Balkon, [2.5, 4.], [7., 9.]));
    let q = gerechnet(&p);
    for (name, ist) in [("Grenzabstand", "mit Vorbauten 2,50 m"), ("Baugrenze", "mit Vorbauten 1,00 m²")] {
        let b = q.finden(name).unwrap();
        assert!(b.ist.contains(ist), "{}", b.ist);
        assert!(offen(Some(b)).contains("BK-01 · Balkon"), "{name}");
    }
    near(mass(q.finden("Grenzabstand")), 4., 1e-6);
    let b = q.finden("Grundflächenzahl").unwrap();
    near(b.mass.unwrap(), 108.5 / 1596., 1e-6);
    assert_eq!(b.urteil, Urteil::Eingehalten);
    assert!(offen(halber_faktor(&mut p).finden(FLAECHE)).contains("BK-01 · Balkon"));

    p.book.balkone.liste.insert(1, balkon(Balkon, [14., 15.5], [7., 9.]));
    let q = gerechnet(&p);
    for name in ["Grenzabstand", "Baugrenze", "Schutzstreifen Leitung", "Grundflächenzahl"] {
        assert_eq!(q.finden(name).unwrap().urteil, Urteil::Eingehalten, "{name}");
    }

    p.book.balkone.liste.insert(1, balkon(Balkon, [-0.5, 4.], [7., 9.]));
    let q = gerechnet(&p);
    let zeile = "BK-01 · Balkon: 1,00 m² außerhalb des Baugrundstücks, bis 0,50 m über die Grenze";
    assert!(q.ueberbau.iter().any(|t| t == zeile), "{:?}", q.ueberbau);
    assert!(freigabe::sperren(&p.book, &q).iter().any(|t| t.starts_with("BK-01")));

    p.book.balkone.liste.insert(1, balkon(Loggia, [5., 8.], [4., 6.]));
    assert!(lage(&p).vorbauten.is_empty());
}

/// Die Wände des Wintergartens gehören nicht zur Außenflucht des Hauses.
#[test]
fn wintergarten_zaehlt_getrennt_vom_haus() {
    let mut p = muster();
    let angabe = crate::vorbau::Wintergartenangabe {
        id: "garten-1".into(),
        name: "Wintergarten Süd".into(),
        // Südwand von Ost nach West, außen liegt rechts davon.
        wand: 3,
        seite: crate::oeffnung::Wandseite::Minus,
        mitte: 4.82,
        breite: 4.,
        tiefe: 2.,
        traufe: 2.2,
        anschluss: 2.65,
        wanddicke: 0.1,
        plattendicke: 0.2,
        dicke: 0.1,
        dach: crate::vorbau::glas::Verglasung { felder: 4, reihen: 2, sprosse: 0.06, rand: 0.08, lueftung: vec![], sonnenschutz: None },
        giebelrand: 0.05,
        beheizt: Some(false),
        entwaesserung: None,
        produkt: None,
        eigenlast: None,
    };
    let (doc, book, _) = crate::vorbau::Vorgang::WintergartenSetzen { wintergarten: angabe }.anwenden(&p.doc, &p.book).unwrap();
    (p.doc, p.book) = (doc, book);
    let l = lage(&p);
    assert_eq!((l.koerper.len(), l.vorbauten.len()), (1, 1));
    near(crate::platte::flaeche(&l.koerper[0].ring), 80., 1e-6);
    near(crate::platte::flaeche(&l.vorbauten[0].ring), 8., 1e-6);
    let q = gerechnet(&p);
    let b = q.finden("Grenzabstand").unwrap();
    near(b.mass.unwrap(), 4., 1e-6);
    assert!(b.ist.contains("mit Vorbauten 2,00 m"), "{}", b.ist);
    assert!(offen(Some(b)).contains("Wintergarten Süd"));
    near(mass(q.finden("Geschossflächenzahl")), (80. + 46.8) / 1596., 1e-6);
    assert!(offen(q.finden("Geschossflächenzahl")).contains("Wintergarten Süd"));
    assert_eq!(q.finden("Gebäudehöhe").unwrap().urteil, Urteil::Eingehalten);
}

#[test]
fn weitere_haeuser_halten_jede_auflage_offen() {
    use crate::hausgruppe::{Haus, Ruhend};
    let mut p = muster();
    let neu = |nr: u32, inhalt: Option<Ruhend>| Haus {
        kennung: format!("haus-{nr}"),
        name: format!("Haus {nr}"),
        lage: Pt::new(if nr == 1 { 0. } else { 14. }, 0.),
        drehung: 0.,
        hoehe: 0.,
        beheizt: true,
        vorbild: None,
        inhalt,
    };
    let zweites = Ruhend::neu(waende(), Default::default());
    p.book.hausgruppe.haeuser = vec![neu(1, None), neu(2, Some(zweites))];
    let q = gerechnet(&p);
    // Was schon für das erste Haus nicht stimmt, bleibt eine Abweichung.
    assert_eq!(q.finden(FLAECHE).unwrap().urteil.rang(), 2);
    for b in q.befunde.iter().filter(|b| !b.unten && b.auflage != FLAECHE) {
        assert!(offen(Some(b)).contains("Haus 2"), "{}", b.auflage);
    }
}

#[test]
fn dachueberstand_zaehlt_nur_nach_ansatz() {
    let mut p = muster();
    let q = mit(&mut p, "Grenzabstand", |a| a.wert.as_mut().unwrap().wert = 3.75);
    assert!(offen(q.finden("Grenzabstand")).contains("Dachüberstand"));
    for (bis, soll, urteil) in [(0.6, 4., Urteil::Eingehalten), (0.4, 3.5, Urteil::Abweichung("es fehlen 0,25 m".into()))] {
        let x = ansatz(&p.book.regelwerk, bis).unwrap();
        let q = mit(&mut p, "Grenzabstand", |a| {
            a.ansaetze.insert(Posten::Ueberstand, x);
        });
        near(mass(q.finden("Grenzabstand")), soll, 1e-6);
        assert_eq!(q.finden("Grenzabstand").unwrap().urteil, urteil);
    }
}

#[test]
fn keller_ohne_ansatz_bleibt_offen() {
    let mut p = muster();
    for n in ["Grenzabstand", "Baugrenze", "Schutzstreifen Leitung"] {
        let q = mit(&mut p, n, |a| a.ansaetze.clear());
        assert!(offen(q.finden_unten(n)).contains("Untergeschosse"), "{n}");
        assert_eq!(q.finden(n).unwrap().urteil, Urteil::Eingehalten, "{n}");
    }
    let q = mit(&mut p, "Geschossflächenzahl", |a| a.ansaetze.clear());
    near(mass(q.finden("Geschossflächenzahl")), 80. / 1596., 1e-6);
    assert!(offen(q.finden("Geschossflächenzahl")).contains("Untergeschosse"));
}

#[test]
fn ausnahme_fuer_den_keller_braucht_beleg_und_hilft_nicht_ueber_die_grenze() {
    let mut p = muster();
    let neu = |auflage: &str, wert: f64, beleg: &str| Ausnahme {
        auflage: auflage.into(),
        hauslage: BESTAND.into(),
        unten: true,
        wert: Some(wert),
        angaben: regelwerk::Ausnahme { gegenstand: "Erfundener Testfall".into(), begruendung: "Erfundene Begründung".into(), beleg: beleg.into() },
        flurstuecke: vec![],
        entscheidung: super::tests::entschieden(beleg), // EUR-08
    };
    tu(&mut p, Vorgang::Ausnahme(neu("Schutzstreifen Leitung", 1., ""))).unwrap();
    let q = gerechnet(&p);
    // Die Ausnahme gehört zum Keller, nicht zum Haus.
    assert_eq!(q.finden("Schutzstreifen Leitung").unwrap().ausnahme, None);
    let b = q.finden_unten("Schutzstreifen Leitung").unwrap();
    assert_eq!((b.ausnahme, b.urteil.rang()), (Some(false), 2));
    let s = freigabe::sperren(&p.book, &q);
    assert!(s.iter().any(|t| t.starts_with("Unbelegte Ausnahme von Schutzstreifen Leitung · Untergeschosse")), "{s:?}");

    for (n, w) in [("Schutzstreifen Leitung", 1.), ("Baugrenze", 27.), ("Grenzabstand", 0.)] {
        tu(&mut p, Vorgang::Ausnahme(neu(n, w, "Erfundener Bescheid"))).unwrap();
    }
    assert_eq!(stand(&p).unwrap().auflagen.ausnahmen.len(), 3);
    let q = gerechnet(&p);
    assert_eq!(q.finden_unten("Schutzstreifen Leitung").unwrap().urteil, Urteil::Eingehalten);
    assert_eq!(q.finden_unten("Baugrenze").unwrap().urteil, Urteil::Eingehalten);
    // Jenseits der Grenze reicht keine Ausnahme.
    assert_eq!(q.finden_unten("Grenzabstand").unwrap().urteil.rang(), 2);
    assert!(freigabe::sperren(&p.book, &q).iter().any(|t| t.starts_with(KELLER)));
    let weg = Vorgang::AusnahmeEntfernen { auflage: "Baugrenze".into(), hauslage: BESTAND.into(), unten: false, flurstuecke: vec!["201/1".into(), "201/2".into()] };
    assert!(tu(&mut p, weg).is_err(), "Für das Haus selbst gibt es keine Ausnahme");
}

#[test]
fn untergeschoss_als_ebene_des_hauses() {
    let mut p = muster();
    let doc = waende();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    h.datum.ground = 1;
    p.book.volumes = Default::default();
    p.book.house = Some(h);
    let l = lage(&p);
    assert_eq!((l.koerper.len(), l.untergeschosse.len()), (1, 1));
    assert_eq!(l.untergeschosse[0].name, "1. UG");
    near(l.koerper[0].unten, 100.5, 1e-9);
    near(l.untergeschosse[0].oben, 100.5, 1e-9);
    let q = mit(&mut p, "Grenzabstand", |a| a.ansaetze.clear());
    // Genau unter dem Haus gibt es ohne eigenen Ansatz nichts zu melden.
    assert!(q.finden_unten("Grenzabstand").is_none());
    near(mass(q.finden("Geschossflächenzahl")), (80. + 0.4 * 80.) / 1596., 1e-6);
    near(mass(q.finden("Grenzabstand")), 4., 1e-6);
}

#[test]
fn ansaetze_werden_geprueft_gespeichert_und_zurueckgenommen() {
    let mut p = muster();
    let vorher = stand(&p);
    let schritte = p.back.len();
    let r = p.book.regelwerk.clone();
    for (name, posten, wert) in [("Grenzabstand", Posten::Giebel, 0.5), (FLAECHE, Posten::Ecken, 1.2), (FLAECHE, Posten::Traufe, -0.1), ("Baugrenze", Posten::Unten, 2.)] {
        let mut a = auflage(&p, name);
        a.ansaetze.insert(posten, ansatz(&r, wert).unwrap());
        assert!(tu(&mut p, Vorgang::Auflage(a)).is_err(), "{name} {posten:?}");
    }
    let mut a = auflage(&p, "Grundflächenzahl");
    a.giebelform = Some(Giebelform::Voll);
    assert!(tu(&mut p, Vorgang::Auflage(a)).is_err());
    assert_eq!((stand(&p), p.back.len()), (vorher.clone(), schritte));

    mit(&mut p, FLAECHE, |a| {
        a.ansaetze.insert(Posten::Ecken, ansatz(&r, 0.).unwrap());
        a.giebelform = Some(Giebelform::Voll);
    });
    assert_eq!(p.back.len(), schritte + 1);
    let geaendert = stand(&p);
    let text = serde_json::to_string(&p.book).unwrap();
    let gelesen: crate::detail::Book = serde_json::from_str(&text).unwrap();
    // Sitzungsangaben wie das zuletzt gewählte Bauteil stehen nicht in der Datei.
    assert!(gelesen.site == p.book.site);
    assert_eq!(serde_json::to_string(&gelesen).unwrap(), text);
    p.history(false);
    assert_eq!(stand(&p), vorher);
    p.history(true);
    assert_eq!(stand(&p), geaendert);
}

/// Auflagen und Ausnahmen aus LAND-04 kennen die neuen Angaben nicht.
#[test]
fn aeltere_projekte_bleiben_lesbar() {
    let a: Auflage = serde_json::from_value(json!({"name": "Alt", "art": "abstandsflaeche", "bezug": "tiefster_punkt"})).unwrap();
    assert!(a.ansaetze.is_empty() && a.giebelform.is_none());
    let x: Ausnahme = serde_json::from_value(json!({"auflage": "Alt", "hauslage": BESTAND, "wert": 1., "angaben": {"gegenstand": "", "begruendung": "", "beleg": ""}})).unwrap();
    assert!(!x.unten);
    // Ohne neue Angaben bleibt auch das gespeicherte Bild gleich.
    let text = serde_json::to_string(&(a, x)).unwrap();
    assert!(!text.contains("ansaetze") && !text.contains("giebelform") && !text.contains("unten"), "{text}");
    assert!(!text.contains("flurstuecke") && !text.contains("entscheidung") && !text.contains("grundlage"), "{text}"); // EUR-08
}

#[test]
fn agent_traegt_ansaetze_mit_quelle_ein() {
    let fach = &crate::grundstueck::fachauftrag::AUFLAGEN;
    let mut p = muster();
    let gut = json!({
        "vorgang": "auflage_setzen", "name": FLAECHE, "art": "abstandsflaeche", "wert": 0.8, "mindest": 2.5, "bezug": "tiefster_punkt",
        "ansaetze": {"traufe": 0.3, "giebel": 0.5, "ecken": 0.}, "giebelform": "voll",
        "fundstelle": "Erfundene Ortsregel, Abschnitt 9", "stand": "2026", "profil": "muster-ortsregel",
    });
    let mut unbekannt = gut.clone();
    unbekannt["profil"] = json!("fehlt");
    let v = probe::ablauf(&mut p, &probe::Fall { fach, gut: gut.clone(), unbekannt, stand });
    // Die Vorschau nennt jeden Ansatz mit Bedeutung und Quelle.
    let zeile = v.aenderungen.iter().find(|z| z.nachher.as_deref().is_some_and(|t| t.contains("Dachhöhe an der Traufseite"))).expect("Zeile zum Ansatz");
    assert!(zeile.nachher.as_deref().unwrap().contains("Abschnitt 9"), "{zeile:?}");
    let mut ohne = gut;
    ohne.as_object_mut().unwrap().remove("fundstelle");
    let vormerken = json!({"vorgang": "ausnahme_vormerken", "auflage": "Baugrenze", "hauslage": BESTAND, "untergeschoss": true, "gegenstand": "Keller", "begruendung": "Zufahrt"});
    probe::operation(&mut p, fach, &vormerken, Some((ohne, "Fundstelle")), stand);
    (fach.ausfuehren)(&mut p, &vormerken.to_string()).unwrap();
    let x = stand(&p).unwrap().auflagen.ausnahmen[0].clone();
    assert!(x.unten && !x.belegt());

    let frage = json!({"vorgang": "pruefen", "hauslage": BESTAND}).to_string();
    let v = (fach.vorschau)(&p, &frage).unwrap();
    assert!(v.aenderungen.iter().any(|z| z.titel == "Grenzabstand · Untergeschosse"), "{v:?}");
    assert!(v.aenderungen.iter().any(|z| z.titel == "Außerhalb des Baugrundstücks"), "{v:?}");
}
