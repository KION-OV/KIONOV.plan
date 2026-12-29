//! PLN-06 · Abnahme mit den Sollwerten aus `Test/PLN-06/Handrechnung.md`.
//! Nur synthetische Werte.
use super::biegeliste::{form, Form};
use super::fachstand::lesen;
use super::muster::{balkendecke, decke_bewehren, stuetze, traeger};
use super::stahl::{je_durchmesser, zeilen};
use super::stueck::{folge, positionen, stuecke, Art, Bereich, Position, Werkstoff};
use super::{bewehrung, biegeliste, montage};
use crate::{
    app::Plan,
    kern::{Kind, Pt},
    planblatt::{width, Mark},
    planbuch::blattarten::{Blattart, Vorlage, Zeichnung},
};
use ::tragwerk::bewehrung::bild::Lage;
use eframe::egui::Context;

/// Geschoss unter der Prüfdecke `slab/1`.
const UNTEN: &str = "slab/1";

/// Referenzhaus aus STR-10. `Plan::new` richtet zugleich die Schriften ein.
pub(crate) fn haus() -> Box<Plan> {
    let (doc, book) = crate::tragwerkslauf::tests::referenzhaus();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "PLN-06 Prüfhaus");
    p
}
pub(crate) fn mit_decke(bestaetigt: bool) -> (Box<Plan>, String) {
    let mut p = haus();
    let key = p.book.identity.key(UNTEN);
    decke_bewehren(&mut p, &key, [1., 2., 0.], bestaetigt).unwrap();
    (p, key)
}
fn blatt(p: &Plan, art: &Blattart, objekt: &str, massstab: u32) -> Result<Zeichnung, String> {
    let v = Vorlage { doc: &p.doc, book: &p.book, objekt, massstab, meta: &p.book.meta, zahlen: 0 };
    (art.zeichnen)(&v)
}
fn texte(z: &Zeichnung) -> Vec<&str> {
    z.bild.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
fn hat(z: &Zeichnung, t: &str) -> bool {
    texte(z).contains(&t)
}
fn nahe(ist: f64, soll: f64, toleranz: f64) {
    assert!((ist - soll).abs() <= toleranz, "{ist} statt {soll}");
}
fn pos(p: &Plan, w: Werkstoff, b: Bereich) -> Vec<Position> {
    positionen(stuecke(&p.book, &lesen(&p.doc, &p.book), w, b), w, b)
}

#[test]
fn decke_stimmt_mit_der_handrechnung() {
    let (p, key) = mit_decke(true);
    let l = lesen(&p.doc, &p.book);
    assert!(l.fehler.is_none(), "{:?}", l.fehler);
    let b = l.auszug.as_ref().unwrap().bewehrung.as_ref().unwrap();
    let z = zeilen(b, &key);
    assert_eq!(z.len(), 4, "{:?}", b.hinweise);
    // Stückzahl, Durchmesser, Länge, Abstand, Masse.
    for (lage, n, d, laenge, abstand, masse) in [
        (Lage::MinusX, 28, 10., 4920., 145.19, 84.934),
        (Lage::MinusY, 34, 10., 3920., 149.09, 82.172),
        (Lage::PlusX, 21, 8., 4922., 196.10, 40.785),
        (Lage::PlusY, 26, 8., 3922., 196.88, 40.237),
    ] {
        let z = z.iter().find(|z| z.lage() == Some(lage)).unwrap();
        assert_eq!((z.position.anzahl, z.position.d_mm), (n, d));
        assert_eq!(z.staebe.len(), n);
        nahe(z.position.laenge_mm.unwrap(), laenge, 0.01);
        nahe(z.position.masse_kg.unwrap(), masse, 0.001);
        let (von, bis) = z.gemessener_abstand().unwrap();
        nahe(von, abstand, 0.01);
        nahe(bis, abstand, 0.01);
    }
    let m = je_durchmesser(z.iter().map(|z| &z.position));
    assert_eq!(m.iter().map(|m| (m.d_mm, m.stueck)).collect::<Vec<_>>(), [(8., 47), (10., 62)]);
    nahe(m[0].laenge_m.unwrap(), 205.334, 0.001);
    nahe(m[0].masse_kg.unwrap(), 81.022, 0.001);
    nahe(m[1].laenge_m.unwrap(), 271.040, 0.001);
    nahe(m[1].masse_kg.unwrap(), 167.106, 0.001);
}

/// Plan, Biegeliste und Stahlmenge zeigen dieselben Zahlen wie der Stand.
#[test]
fn blaetter_der_decke_zeigen_die_werte_des_stands() {
    let (p, key) = mit_decke(true);
    let unten = blatt(&p, &bewehrung::BLATTART, &format!("{key}|unten"), 50).unwrap();
    for t in ["28 Ø 10, Abstand 14,5 cm", "34 Ø 10, Abstand 14,9 cm", "Länge 4,92 m, unten, längs x", "167,1"] {
        assert!(hat(&unten, t), "{t}: {:?}", texte(&unten));
    }
    let oben = blatt(&p, &bewehrung::BLATTART, &format!("{key}|oben"), 50).unwrap();
    for t in ["21 Ø 8, Abstand 19,6 cm", "26 Ø 8, Abstand 19,7 cm", "Länge 4,922 m, oben, längs x", "81,0"] {
        assert!(hat(&oben, t), "{t}: {:?}", texte(&oben));
    }
    // Keine Lage steht auf dem Blatt der anderen.
    assert!(!texte(&unten).iter().any(|t| t.contains("Ø 8")));
    assert!(!texte(&oben).iter().any(|t| t.contains("Ø 10")));
    for z in [&unten, &oben] {
        assert!(!hat(z, "Kein Bewehrungsplan"));
        // Die Eingaben der Prüfdecke hat niemand bestätigt.
        assert!(hat(z, "Vorabzug, nicht für die Baustelle") && !z.angaben.befunde.is_empty());
        assert!(!z.angaben.ketten.is_empty() && !z.angaben.legende.is_empty());
        assert!(z.angaben.ketten.iter().all(|k| k.masse.iter().all(Option::is_some)));
    }
    let liste = blatt(&p, &biegeliste::BLATTART, &format!("{key}#0"), 1).unwrap();
    for t in ["28", "34", "21", "26", "84,9", "82,2", "40,8", "40,2", "81,0", "167,1", "248,1"] {
        assert!(hat(&liste, t), "{t}: {:?}", texte(&liste));
    }
    let projekt = blatt(&p, &biegeliste::BLATTART, "", 1).unwrap();
    assert!(hat(&projekt, "248,1") && hat(&projekt, "47") && hat(&projekt, "62"));
    assert!(blatt(&p, &biegeliste::BLATTART, &format!("{key}#1"), 1).is_err());

    let angebot = (bewehrung::BLATTART.angebot)(&p.doc, &p.book);
    let satz: Vec<_> = angebot.iter().filter(|a| a.im_satz).map(|a| a.objekt.clone()).collect();
    assert_eq!(satz, [format!("{key}|unten"), format!("{key}|oben")]);
}

/// Ohne Stand und ohne Bestätigung entsteht kein Stab, das Blatt sagt warum.
#[test]
fn ohne_gueltige_bewehrung_ist_es_kein_bewehrungsplan() {
    let p = haus();
    let key = p.book.identity.key(UNTEN);
    let angebot = (bewehrung::BLATTART.angebot)(&p.doc, &p.book);
    assert!(angebot.iter().any(|a| a.objekt == key) && angebot.iter().all(|a| !a.im_satz));
    assert!((biegeliste::BLATTART.angebot)(&p.doc, &p.book).is_empty());
    let (q, _) = mit_decke(false);
    for (p, objekt) in [(&p, key.clone()), (&q, format!("{key}|unten"))] {
        let z = blatt(p, &bewehrung::BLATTART, &objekt, 50).unwrap();
        assert!(hat(&z, "Kein Bewehrungsplan"), "{:?}", texte(&z));
        assert!(!texte(&z).iter().any(|t| t.contains('Ø')), "{:?}", texte(&z));
        assert!(!z.angaben.befunde.is_empty());
    }
}

/// Zum geänderten Modell gehört die alte Bewehrung nicht mehr.
#[test]
fn geaenderte_wand_entwertet_die_bewehrung() {
    let (mut p, key) = mit_decke(true);
    p.doc.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap().thick += 0.05;
    let l = lesen(&p.doc, &p.book);
    let a = l.auszug.as_ref().unwrap();
    assert!(a.veraltet.is_some() && a.bewehrung.is_none());
    let z = blatt(&p, &bewehrung::BLATTART, &format!("{key}|unten"), 50).unwrap();
    assert!(hat(&z, "Kein Bewehrungsplan"), "{:?}", texte(&z));
    assert!(blatt(&p, &biegeliste::BLATTART, &format!("{key}#0"), 1).is_err());
}

#[test]
fn holzbalkendecke_stimmt_mit_der_handrechnung() {
    let mut p = haus();
    let e = p.book.house.as_ref().unwrap().levels.len() - 1;
    let rand = [[0., 0.], [5., 0.], [5., 4.], [0., 4.]].map(|[x, y]| Pt::new(x, y));
    balkendecke(&mut p, e, Some(rand.to_vec()));
    let l = pos(&p, Werkstoff::Holz, Bereich::Geschoss(e));
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].nr.clone(), l[0].stuecke.len()), (format!("H{}.1", e + 1), 6));
    let s = l[0].erstes();
    assert_eq!((s.art, s.querschnitt.as_deref()), (Art::Balken, Some("10/20 cm")));
    nahe(l[0].stuecke.iter().map(|s| s.laenge).sum(), 30., 1e-6);
    nahe(l[0].volumen().unwrap(), 0.6, 1e-9);
    assert!(l[0].masse().is_none());
    let mut y: Vec<f64> = l[0].stuecke.iter().map(|s| s.achse[0].y).collect();
    y.sort_by(f64::total_cmp);
    nahe(y[0], 0.625, 1e-9);
    nahe(y[5], 3.75, 1e-9);

    let z = blatt(&p, &montage::HOLZ, &format!("e{e}"), 50).unwrap();
    assert!(hat(&z, "0,600") && hat(&z, "offen"), "{:?}", texte(&z));
    // An jedem Balken, in der Stückliste und in der Montagefolge.
    let nr = l[0].nr.as_str();
    assert_eq!(texte(&z).iter().filter(|t| **t == nr).count(), 8);
    assert!(z.offen.iter().any(|t| t.contains("Rohdichte") && t.contains(nr)), "{:?}", z.offen);
}

#[test]
fn traeger_aus_holz_und_stahl_stimmen_mit_der_handrechnung() {
    let mut p = haus();
    traeger(&mut p, 1, "T-BSH16-32", 1, Pt::new(2., 4.), Pt::new(6., 4.));
    traeger(&mut p, 2, "T-HEA240", 1, Pt::new(2., 6.), Pt::new(6., 6.));
    stuetze(&mut p, 1, "S-BSH16", 1, Pt::new(2., 4.));
    let holz = pos(&p, Werkstoff::Holz, Bereich::Geschoss(1));
    // Die Stütze steht vor dem Träger, der auf ihr liegt.
    let schritte: Vec<Art> = folge(&holz).into_iter().map(|(a, _)| a).collect();
    assert_eq!(schritte, [Art::Stuetze, Art::Traeger]);
    nahe(holz[1].volumen().unwrap(), 0.2048, 1e-9);
    nahe(holz[1].masse().unwrap(), 95.232, 1e-6);
    let stahl = pos(&p, Werkstoff::Stahl, Bereich::Geschoss(1));
    assert_eq!((stahl.len(), stahl[0].nr.as_str()), (1, "S2.1"));
    nahe(stahl[0].masse().unwrap(), 229.377, 0.001);

    let z = blatt(&p, &montage::STAHL, "e1", 50).unwrap();
    for t in ["S2.1", "T-02", "4,00 m", "229,4", "offen"] {
        assert!(hat(&z, t), "{t}: {:?}", texte(&z));
    }
    assert!(z.offen.iter().any(|t| t.starts_with("Verbindungen")), "{:?}", z.offen);
    let z = blatt(&p, &montage::HOLZ, "e1", 50).unwrap();
    assert!(hat(&z, "95,2") && hat(&z, "0,205"), "{:?}", texte(&z));
    // Ein Geschoss ohne Bauteile hat kein Blatt.
    assert!(blatt(&p, &montage::STAHL, "e0", 50).is_err());
    let objekte: Vec<_> = (montage::STAHL.angebot)(&p.doc, &p.book).into_iter().map(|a| a.objekt).collect();
    assert_eq!(objekte, ["e1"]);
    assert!((montage::LISTE.angebot)(&p.doc, &p.book).is_empty());
}

#[test]
fn lange_stueckliste_steht_auf_eigenen_blaettern() {
    let mut p = haus();
    for i in 0..40 {
        let y = 1. + 0.1 * f64::from(i);
        traeger(&mut p, i + 1, "T-HEA240", 1, Pt::new(1., y), Pt::new(3. + 0.05 * f64::from(i), y));
    }
    let objekte: Vec<_> = (montage::LISTE.angebot)(&p.doc, &p.book).into_iter().map(|a| a.objekt).collect();
    assert_eq!(objekte, ["stahl:e1#0", "stahl:e1#1"]);
    let alle = [0, 1].map(|i| blatt(&p, &montage::LISTE, &objekte[i], 1).unwrap());
    let zahl = |nr: &str| alle.iter().map(|z| texte(z).iter().filter(|t| **t == nr).count()).sum::<usize>();
    for i in 1..=40 {
        assert_eq!(zahl(&format!("S2.{i}")), 1, "S2.{i}");
    }
    assert!(!hat(&alle[0], "Summe") && hat(&alle[1], "Summe"));
    let plan = blatt(&p, &montage::STAHL, "e1", 50).unwrap();
    assert!(!hat(&plan, "Summe"));
}

#[test]
fn biegeform_aus_der_stabachse() {
    let (p, key) = mit_decke(true);
    let l = lesen(&p.doc, &p.book);
    let b = l.auszug.as_ref().unwrap().bewehrung.as_ref().unwrap();
    let mut s = b.staebe.iter().find(|s| s.bauteil == key && s.d_mm == 10.).unwrap().clone();
    assert_eq!(form(&s), Form::Gerade);
    // Winkel 1,00 × 0,30 m in der Achse, außen je einen Durchmesser mehr.
    s.achsen_m = vec![vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 0.3]]];
    let Form::Eben(_, mass) = form(&s) else { panic!("keine ebene Form") };
    nahe(mass[0], 1010., 1e-6);
    nahe(mass[1], 310., 1e-6);
    s.achsen_m[0].push([1., 0.5, 0.3]);
    assert_eq!(form(&s), Form::Raum);
    s.achsen_m.clear();
    assert_eq!(form(&s), Form::Unbekannt);
}

#[test]
fn tabellentext_wird_nie_gekuerzt() {
    let _schrift = Plan::new(&Context::default());
    let t = "Bewehrungsanschluss an der Außenwand Donaudampfschifffahrtsgesellschaft";
    let zeilen = super::tabelle::umbruch(t, 24., false);
    let ohne = |t: &str| t.replace(' ', "");
    assert_eq!(ohne(&zeilen.concat()), ohne(t));
    assert!(zeilen.len() > 2 && zeilen.iter().all(|z| width(z, 2.5, false) <= 24.), "{zeilen:?}");
}
