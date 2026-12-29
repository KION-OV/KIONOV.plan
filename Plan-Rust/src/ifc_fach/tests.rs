//! Sollwerte aus Test/IFC-10/Handrechnung.md, vor dem ersten Lauf gerechnet.
use super::auftrag::{Anlagenwahl, Folge, Profilwahl, Stoffwahl};
use super::einsetzen::Ergebnis;
use super::uebersicht::{Stand, Teil};
use super::*;
use crate::app::Plan;
use crate::ifc_schema::Schema;
use crate::stuetze::{self, Profilreihe, Querschnitt};
use serde_json::json;

const DATEI: &str = include_str!("../../Test/IFC-10/Fachbauteile-mm.ifc");
/// Alle Bauteile, die der Leser anbietet, ohne Öffnung und Fenster.
const ALLE: [u32; 11] = [110, 210, 260, 280, 310, 330, 360, 380, 410, 430, 450];

fn g(n: u32) -> String {
    format!("{n:022}")
}
fn quelle() -> Quelle {
    Quelle::lesen(DATEI.as_bytes().to_vec(), "IFC4", 0.001, &"a".repeat(64)).unwrap()
}
fn plan_leer() -> Box<Plan> {
    Box::new(Plan::new(&Default::default()))
}
fn folge(p: &Plan, q: &Quelle, nr: &[u32], zuordnung: Zuordnung) -> R<Folge> {
    let a = Auftrag::Uebernehmen { bauteile: nr.iter().map(|n| g(*n)).collect(), zuordnung };
    a.anwenden(&p.doc, &p.book, Some((q, &Ausrichtung::default())))
}
/// Übernimmt die Bauteile als einen Schritt.
fn uebernehmen(p: &mut Plan, q: &Quelle, nr: &[u32]) -> Folge {
    let f = folge(p, q, nr, Zuordnung::default()).unwrap();
    p.try_commit_all(f.doc.clone(), f.book.clone(), false).unwrap();
    f
}
fn plan_mit(nr: &[u32]) -> Box<Plan> {
    let mut p = plan_leer();
    uebernehmen(&mut p, &quelle(), nr);
    p
}
fn schluessel_von(p: &Plan, nr: u32) -> String {
    let f = &p.book.fachbauteile;
    f.herkunft.iter().find(|(_, h)| h.teil.guid == g(nr)).map(|(k, _)| k.clone()).unwrap_or_else(|| panic!("{nr} fehlt"))
}
fn nummer(p: &Plan, nr: u32) -> u32 {
    schluessel(&schluessel_von(p, nr)).unwrap().1
}
/// Eigener Export, geprüft und mit dem Leser wieder geöffnet.
fn austausch(p: &Plan, s: Schema) -> (String, Quelle) {
    let (text, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap();
    let q = Quelle::lesen(text.clone().into_bytes(), s.kennung(), 1., &"b".repeat(64)).unwrap();
    (text, q)
}
fn teil(q: &Quelle, nr: u32) -> Rohteil {
    q.rohteil(&g(nr), &Ausrichtung::default()).unwrap()
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}
fn ort(a: Pt, x: f64, y: f64) {
    assert!(a.dist(Pt::new(x, y)) < 1e-6, "{a:?} statt ({x}, {y})");
}
fn raum(k: &Koerper) -> f64 {
    let pi = std::f64::consts::PI;
    let flaeche = match k.profil {
        Profil::Rechteck { x, y } => x * y,
        Profil::Kreis { d } => pi * d * d / 4.,
        Profil::Rohr { d, wand } => pi * ((d / 2.).powi(2) - (d / 2. - wand).powi(2)),
        Profil::DoppelT { breite, hoehe, steg, flansch, .. } => 2. * breite * flansch + (hoehe - 2. * flansch) * steg,
    };
    flaeche * k.laenge
}
/// Nettovolumen der übernommenen Wand 110. Ein neues Projekt enthält schon
/// das Beispielhaus, dessen Wände und Öffnungen zählen hier nicht.
fn wandraum(p: &Plan) -> f64 {
    let w = bauteil(&p.doc, &p.book, nummer(p, 110)).unwrap();
    let eigene = p.doc.items.iter().filter(|i| i.kind.is_opening() && i.host == w.id);
    let loch: f64 = eigene.map(|o| o.a.dist(o.b) * o.height).sum();
    (w.a.dist(w.b) * w.height - loch) * w.thick
}

#[test]
fn bauteile_stimmen_mit_der_handrechnung() {
    let p = plan_mit(&ALLE);
    let wand = bauteil(&p.doc, &p.book, nummer(&p, 110)).unwrap();
    ort(wand.a, 1., -1.82);
    ort(wand.b, 6., -1.82);
    nah(wand.thick, 0.36);
    nah(wand.height, 2.8);
    let s = &p.book.walls[&wand.id];
    assert_eq!([s.outside, s.insulation, s.core, s.inside], [10., 160., 175., 15.]);
    assert!(!s.wood && !s.partition());
    let f = bauteil(&p.doc, &p.book, nummer(&p, 140)).unwrap();
    assert_eq!((f.kind, f.host), (Kind::Window, wand.id));
    ort(f.a, 2., -1.82);
    ort(f.b, 3.2, -1.82);
    nah(f.sill, 0.9);
    nah(f.height, 1.4);
    nah(wandraum(&p), 4.4352);

    let h = Hoehen::aus(&p.book);
    let s1 = &p.book.tragwerk.stuetzen[&nummer(&p, 210)];
    ort(s1.fuss, 3., -5.);
    nah(s1.drehung, 330.);
    assert_eq!((&s1.querschnitt, s1.stoff.as_str()), (&Querschnitt::Rechteck { breite: 0.3, tiefe: 0.4 }, "B"));
    nah(s1.querschnitt.flaeche() * s1.laenge(&h), 0.312);
    let s2 = &p.book.tragwerk.stuetzen[&nummer(&p, 260)];
    ort(s2.fuss, 7., -5.);
    assert_eq!((&s2.querschnitt, s2.stoff.as_str()), (&Querschnitt::Profil { reihe: Profilreihe::Heb, nenn: 200 }, "ST"));
    nah(s2.querschnitt.flaeche() * s2.laenge(&h), 0.018825);
    let t = &p.book.tragwerk.traeger[&nummer(&p, 310)];
    ort(t.a, 3., -7.);
    ort(t.b, 7., -7.);
    nah(t.unter_decke, 0.1);
    assert_eq!((t.querschnitt.breite(), t.querschnitt.tiefe(), t.stoff.as_str()), (0.16, 0.32, "T"));
    nah(t.volumen(), 0.2048);

    // Drei Rohrpunkte, davon einer gemeinsam, dazu Kanalanfang und Auslass.
    assert_eq!(p.book.network.fremd_zahl(), [5, 3]);
    assert_eq!(p.book.fachbauteile.hilfspunkte.len(), 4);
    for (nr, soll) in [(330, [0.028, 0.028, 3.]), (360, [0.028, 0.028, 1.5]), (380, [0.25, 0.15, 2.])] {
        let m = masse(&p.doc, &p.book, &schluessel_von(&p, nr)).unwrap();
        m.iter().zip(soll).for_each(|(a, b)| nah(*a, b));
    }
    assert_eq!(p.book.network.fremd_strang(nummer(&p, 410)).unwrap(), "Zuluft 01");
    assert_eq!(p.book.network.fremd_strang(nummer(&p, 330)), p.book.network.fremd_strang(nummer(&p, 360)));
    nah(raum(teil(&quelle(), 330).form.as_ref().unwrap()), 0.000374635);
}

#[test]
fn unklares_bleibt_offen_und_nennt_den_grund() {
    let mut p = plan_leer();
    let f = uebernehmen(&mut p, &quelle(), &ALLE);
    assert_eq!(f.zahlen(), [8, 3, 0], "{:?}", f.zeilen);
    let grund = |n: u32| p.book.fachbauteile.offen[&g(n)].gruende.join(" ");
    assert!(grund(280).contains("IPE 200") && grund(280).contains("S355"), "{}", grund(280));
    assert!(grund(430).contains("RLT 1"), "{}", grund(430));
    assert!(grund(450).contains("Pumpe"), "{}", grund(450));

    // Mit einer ausdrücklichen Zuordnung werden zwei davon eigene Bauteile.
    let zuordnung = Zuordnung {
        stoffe: vec![Stoffwahl { name: "S355".into(), schluessel: "ST".into() }],
        anlagen: vec![Anlagenwahl { name: "RLT 1".into(), art: "extract".into() }],
        profile: vec![Profilwahl { name: "IPE 200".into(), querschnitt: Querschnitt::Profil { reihe: Profilreihe::Hea, nenn: 200 } }],
    };
    let a = Auftrag::Zuordnen { bauteile: vec![g(280), g(430)], zuordnung };
    let schritte = p.back.len();
    a.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(p.book.fachbauteile.offen.len(), 1);
    assert_eq!(p.book.network.fremd_strang(nummer(&p, 430)).unwrap(), "Abluft 01");
    assert_eq!(p.book.tragwerk.stuetzen[&nummer(&p, 280)].stoff, "ST");
    p.history(false);
    assert_eq!(p.book.fachbauteile.offen.len(), 3);
}

#[test]
fn aendern_schreiben_und_erneut_lesen() {
    for schema in Schema::ALLE {
        let mut p = plan_mit(&ALLE);
        // Wand höher
        let (mut d, b) = (p.doc.clone(), p.book.clone());
        let wand = nummer(&p, 110);
        d.items.iter_mut().find(|i| i.id == wand).unwrap().height = 3.;
        p.try_commit_all(d, b, false).unwrap();
        let (text, q) = austausch(&p, schema);
        assert!(text.contains("4.7952"), "Nettovolumen der Wand");
        let mut zwei = plan_leer();
        uebernehmen(&mut zwei, &q, &[110]);
        nah(wandraum(&zwei), 4.7952);

        // Kern dicker, Stütze breiter, Rohr größer
        let (mut d, mut b) = (p.doc.clone(), p.book.clone());
        b.walls.get_mut(&wand).unwrap().core = 200.;
        for i in d.items.iter_mut().filter(|i| i.id == wand || i.host == wand) {
            i.thick = 0.385;
        }
        let rohr = nummer(&p, 330);
        b.network.fremd_querschnitt(rohr, [35., 35.]);
        p.try_commit_all(d, b, false).unwrap();
        let teil_nr = nummer(&p, 210);
        let breiter = Querschnitt::Rechteck { breite: 0.35, tiefe: 0.4 };
        stuetze::Auftrag::Querschnitt { teil: stuetze::Teil::Stuetze(teil_nr), querschnitt: breiter }.ausfuehren(&mut p).unwrap();

        let (_, q) = austausch(&p, schema);
        let mut zwei = plan_leer();
        let f = uebernehmen(&mut zwei, &q, &ALLE);
        assert_eq!(f.zahlen(), [8, 3, 0], "{schema:?} {:?}", f.zeilen);
        assert!((wandraum(&zwei) - 5.1282).abs() < 1e-5, "{}", wandraum(&zwei));
        nah(raum(teil(&q, 210).form.as_ref().unwrap()), 0.364);
        let r = teil(&q, 330).form.unwrap();
        assert!(matches!(r.profil, Profil::Kreis { .. }), "{r:?}");
        assert!((raum(&r) - 0.002886338).abs() < 1e-9, "{}", raum(&r));
        // Rohr 2 blieb unberührt und behält seine Wandstärke.
        assert!(matches!(teil(&q, 360).form.unwrap().profil, Profil::Rohr { wand, .. } if (wand - 0.0015).abs() < 1e-9));

        // Mengen der Datei gelten für die geänderte Stütze nicht mehr.
        let s = teil(&q, 210);
        assert!(s.saetze.iter().all(|s| !s.mengen));
        assert!(s.saetze.iter().any(|s| s.name == "Pset_Pruefung"));
        // Wand und Fenster liegen im zweiten Projekt genau wie im ersten.
        let lage = |p: &Plan, nr: u32| bauteil(&p.doc, &p.book, nummer(p, nr)).map(|i| (i.a, i.b)).unwrap();
        for nr in [110, 140] {
            let (a, b) = (lage(&p, nr), lage(&zwei, nr));
            assert!(a.0.dist(b.0) < 1e-6 && a.1.dist(b.1) < 1e-6, "{nr}: {a:?} {b:?}");
        }
    }
}

/// Ohne Änderung kommt jede externe Angabe mit gleichem Inhalt zurück.
#[test]
fn externe_angaben_gehen_unveraendert_hinaus() {
    let alt = quelle();
    let p = plan_mit(&ALLE);
    for schema in Schema::ALLE {
        let (text, neu) = austausch(&p, schema);
        for nr in ALLE.into_iter().chain([139, 140]) {
            assert_eq!(text.matches(&g(nr)).count(), 1, "GlobalId {nr} genau einmal");
        }
        for nr in ALLE {
            let (a, b) = (teil(&alt, nr), teil(&neu, nr));
            assert_eq!((&a.klasse, &a.name, &a.beschreibung, &a.objekttyp), (&b.klasse, &b.name, &b.beschreibung, &b.objekttyp), "{nr}");
            assert_eq!((&a.tag, &a.predefined), (&b.tag, &b.predefined), "{nr}");
            let saetze = |t: &Rohteil| {
                let mut v: Vec<_> = t.saetze.iter().map(|s| (s.name.clone(), s.werte.clone())).collect();
                v.sort();
                v
            };
            assert_eq!(saetze(&a), saetze(&b), "{nr}");
            assert_eq!(a.typ.as_ref().map(|t| (&t.guid, &t.name)), b.typ.as_ref().map(|t| (&t.guid, &t.name)), "{nr}");
            let bezuege = |t: &Rohteil| t.bezuege.iter().map(|b| (b.art.clone(), b.text.clone())).collect::<Vec<_>>();
            assert_eq!(bezuege(&a), bezuege(&b), "{nr}");
            let namen = |t: &Rohteil| t.stoffe.iter().map(|s| (s.name.clone(), s.beschreibung.clone(), s.schicht.clone())).collect::<Vec<_>>();
            assert_eq!(namen(&a), namen(&b), "{nr}");
            assert_eq!(a.anlagen, b.anlagen, "{nr}");
            // Lage und Körper in Metern, auch bei Pumpe und IPE 200.
            let (x, y) = (a.form.as_ref().unwrap(), b.form.as_ref().unwrap());
            nah(raum(x), raum(y));
            let mitte = |k: &Koerper| weiter(k.lage.o, k.lage.z, k.laenge / 2.);
            assert!(abstand(mitte(x), mitte(y)) < 1e-6, "{nr}: {:?} {:?}", mitte(x), mitte(y));
        }
        // 35 mm Betondeckung bleiben 35 mm, obwohl der Export Meter nennt.
        let s = teil(&neu, 210);
        let werte: Vec<_> = s.saetze.iter().flat_map(|s| &s.werte).collect();
        assert!(werte.contains(&&("Betondeckung".to_owned(), "35 mm".to_owned())), "{werte:?}");
        assert!(text.contains("IFCISHAPEPROFILEDEF") && text.contains("IFCCIRCLEHOLLOWPROFILEDEF"));
    }
}

fn stand(t: &Teil, eigenschaft: &str) -> Stand {
    let a = t.angaben.iter().find(|a| a.eigenschaft == eigenschaft);
    a.unwrap_or_else(|| panic!("{eigenschaft} fehlt: {:#?}", t.angaben)).stand
}
#[test]
fn uebersicht_nennt_jede_eigenschaft() {
    use Stand::*;
    let mut p = plan_mit(&ALLE);
    let hole = |p: &Plan, nr: u32| uebersicht::teil(&p.doc, &p.book, &schluessel_von(p, nr)).unwrap();
    let pruefe = |t: &Teil, soll: &[(&str, Stand)]| {
        soll.iter().for_each(|(e, s)| assert_eq!(stand(t, e), *s, "{}: {e}", t.titel));
    };
    let w = hole(&p, 110);
    pruefe(&w, &[
        ("GlobalId", Uebernommen), ("Lage und Länge", Uebernommen), ("Dicke", Uebernommen), ("Höhe", Uebernommen),
        ("Schicht 1", Uebernommen), ("Schicht 4", Uebernommen), ("Schicht 1, Name", Extern), ("Name", Extern),
        ("Beschreibung", Extern), ("Objekttyp", Extern), ("Kennzeichen", Extern), ("Vordefinierter Typ", Extern),
        ("Pset_WallCommon · FireRating", Extern), ("Klassifikation", Extern),
    ]);
    assert_eq!(w.anzahl(Verloren), 0, "{:#?}", w.angaben);
    pruefe(&hole(&p, 140), &[("Breite", Uebernommen), ("Höhe", Uebernommen), ("Name", Extern), ("Objekttyp", Extern), ("PartitioningType", Verloren)]);
    let s = hole(&p, 210);
    pruefe(&s, &[
        ("Querschnitt", Uebernommen), ("Baustoff", Uebernommen), ("Pset_Pruefung · Betondeckung", Extern),
        ("Bauteiltyp", Extern), ("Qto_ColumnBaseQuantities · NetVolume", Extern), ("Farbe und Oberfläche", Verloren),
    ]);
    let r = hole(&p, 330);
    pruefe(&r, &[
        ("Verlauf und Länge", Uebernommen), ("Außendurchmesser", Uebernommen), ("Anlage", Uebernommen), ("Baustoff", Extern),
        ("Leitungsangaben · Isolierung", Extern), ("Anlagenname der Datei", Extern), ("Wandstärke", Extern),
        ("Fließrichtung", Offen), ("Anschlüsse", Verloren),
    ]);
    let alle = uebersicht::alle(&p.doc, &p.book);
    // Acht Bauteile, Öffnung und Fenster, drei offene.
    assert_eq!(alle.len(), 13);
    let csv = uebersicht::csv(&alle);
    assert!(csv.contains(&format!("\"{}\";\"Stütze „Stütze A1“\";\"Farbe und Oberfläche\";\"\";\"verloren\"", g(210))), "{csv}");

    // Nach der Änderung gelten Mengen, Profilname und Wandstärke nicht mehr.
    let (rohr, stuetze) = (nummer(&p, 330), nummer(&p, 210));
    let mut b = p.book.clone();
    b.network.fremd_querschnitt(rohr, [35., 35.]);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let q = Querschnitt::Rechteck { breite: 0.35, tiefe: 0.4 };
    stuetze::Auftrag::Querschnitt { teil: stuetze::Teil::Stuetze(stuetze), querschnitt: q }.ausfuehren(&mut p).unwrap();
    pruefe(&hole(&p, 330), &[("Wandstärke", Verloren), ("Leitungsangaben · Isolierung", Extern)]);
    pruefe(&hole(&p, 210), &[("Qto_ColumnBaseQuantities · NetVolume", Verloren), ("Pset_Pruefung · Betondeckung", Extern)]);
}

#[test]
fn geloeschte_und_doppelte_bauteile() {
    let q = quelle();
    let mut p = plan_mit(&[210, 260]);
    let e = folge(&p, &q, &[210], Zuordnung::default()).unwrap_err();
    assert!(e.contains("bereits im Projekt"), "{e}");
    let teil = stuetze::Teil::Stuetze(nummer(&p, 210));
    stuetze::Auftrag::Entfernen { teil }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.fachbauteile.herkunft.len(), 1);
    assert!(!austausch(&p, Schema::Ifc4).0.contains(&g(210)));
    // Danach lässt sich die Stütze wieder übernehmen.
    uebernehmen(&mut p, &q, &[210]);
    assert_eq!(p.book.fachbauteile.herkunft.len(), 2);
    let e = folge(&p, &q, &[999], Zuordnung::default()).unwrap_err();
    assert!(e.contains("gibt es in der geöffneten Datei nicht"), "{e}");
}

#[test]
fn fremde_schemata_und_geschosse_bleiben_referenz() {
    let e = Quelle::lesen(DATEI.as_bytes().to_vec(), "IFC2X3", 0.001, &"a".repeat(64)).unwrap_err();
    assert!(e.contains("IFC2X3"), "{e}");
    // Eine Stütze, deren Geschoss 3 m höher liegt, findet keine Ebene.
    let q = quelle();
    let p = plan_leer();
    let a = Auftrag::Uebernehmen { bauteile: vec![g(210)], zuordnung: Zuordnung::default() };
    let hoch = Ausrichtung { o: [0., 0., 3.], grad: 0. };
    let e = a.anwenden(&p.doc, &p.book, Some((&q, &hoch))).unwrap_err();
    assert!(e.contains("Kein Geschoss"), "{e}");
    // Drehung um 90° und Verschiebung: (3 / 5) wird zu (−5 + 10 / 3 + 20).
    let gedreht = Ausrichtung { o: [10., 20., 0.], grad: 90. };
    let f = a.anwenden(&p.doc, &p.book, Some((&q, &gedreht))).unwrap();
    let Some(Ergebnis::Bauteil(k)) = &f.zeilen[0].ergebnis else { panic!("{:?}", f.zeilen) };
    let s = &f.book.tragwerk.stuetzen[&schluessel(k).unwrap().1];
    ort(s.fuss, 5., -23.);
    nah(s.drehung, 240.);
}

#[test]
fn aeltere_projekte_und_speichern() {
    let leer = serde_json::to_string(&Fachbauteile::default()).unwrap();
    assert_eq!(leer, "{}");
    let alt = serde_json::to_value(plan_leer().book.clone()).unwrap();
    assert!(alt.get("fachbauteile").is_none(), "Projekte ohne IFC-Bauteile bleiben unverändert");
    let b: Book = serde_json::from_value(alt).unwrap();
    assert!(b.fachbauteile.is_empty());
    let p = plan_mit(&ALLE);
    let text = serde_json::to_string(&p.book).unwrap();
    let b: Book = serde_json::from_str(&text).unwrap();
    assert!(b.fachbauteile == p.book.fachbauteile);
    b.fachbauteile.pruefe().unwrap();
}

#[test]
fn agent_ordnet_offene_bauteile_zu() {
    use crate::agent::fachauftraege::probe::{ablauf, Fall};
    let mut p = plan_mit(&[430, 450]);
    let auftrag = |nr: u32| {
        json!({"vorgang": "zuordnen", "bauteile": [g(nr)], "zuordnung": {"anlagen": [{"name": "RLT 1", "art": "supply"}]}})
    };
    let fall = Fall {
        fach: &fachauftrag::FACHAUFTRAG,
        gut: auftrag(430),
        unbekannt: auftrag(999),
        stand: |p: &Plan| p.book.fachbauteile.clone(),
    };
    let v = ablauf(&mut p, &fall);
    assert_eq!(v.betroffen, ["Kanal „Kanal 2“"]);
    assert!(v.unsicher.iter().any(|t| t.contains("Fließrichtung")), "{:?}", v.unsicher);
}
#[test]
fn agent_bekommt_die_uebersicht_als_auskunft() {
    let mut p = plan_mit(&[210]);
    let f = &fachauftrag::FACHAUFTRAG;
    let text = json!({"vorgang": "uebersicht"}).to_string();
    let v = (f.vorschau)(&p, &text).unwrap();
    assert!(v.auskunft && v.aenderungen.len() == 1);
    assert!(format!("{:?}", v.aenderungen).contains("Farbe und Oberfläche"));
    assert!((f.ausfuehren)(&mut p, &text).is_err());
    let a = (f.auszug)(&p).unwrap();
    assert_eq!(a["datei_geoeffnet"], json!(false));
    assert!(a.to_string().len() < 8192);
}
