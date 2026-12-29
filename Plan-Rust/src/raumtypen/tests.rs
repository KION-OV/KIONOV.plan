//! BIM-35 · Prüfungen der Raum- und Geschosstypen. Die Sollwerte stehen im
//! Prüfblatt `Test/BIM-35/Pruefblatt.csv` und sind vor der Umsetzung von Hand
//! gerechnet.
use super::mengen::eigenmenge;
use super::*;
use crate::{
    agent::fachauftraege::probe::{ablauf, Fall},
    app::Plan,
    detail,
    fensterprobe::raumtypbild::{
        anlegen, breite_tuer, einsetzen, neues_fenster, rohbau, vorbild, zwoelf, PUNKTE,
    },
    modellkern,
    referenzgebaeude::{geschoss, leer, pruefung},
};
use serde_json::json;

mod erweiterung;
mod glasraster; // BIM-47

const BLATT: &str = include_str!("../../Test/BIM-35/Pruefblatt.csv");

fn haus() -> Box<Plan> {
    let mut p = leer("Zimmerhaus");
    zwoelf(&mut p).expect("Prüfhaus");
    p
}
fn stand(p: &Plan) -> String {
    detail::encode(&p.doc, &p.book)
}
fn alle(p: &Plan) -> Vec<(usize, Item)> {
    (0..ebenen(&p.book)).flat_map(|ix| plan(&p.doc, &p.book, ix).items.iter().map(move |i| (ix, i.clone()))).collect()
}
fn kennungen(p: &Plan) -> BTreeSet<u32> {
    alle(p).into_iter().map(|(_, i)| i.id).collect()
}
fn art(p: &Plan, kind: Kind) -> Vec<Item> {
    alle(p).into_iter().filter(|(_, i)| i.kind == kind).map(|(_, i)| i).collect()
}
fn flaeche<'a>(o: impl Iterator<Item = &'a Item>) -> f64 {
    o.map(|i| i.a.dist(i.b) * i.height).sum()
}
/// Türen im Flur sind Zimmertüren, die übrigen gehören zu den Bädern.
fn am_flur(i: &Item) -> bool {
    (i.a.y - 6.).abs() < 1e-9 && (i.b.y - 6.).abs() < 1e-9
}
fn fenster(p: &Plan) -> Vec<Item> {
    art(p, Kind::Window)
}
fn achslaenge(p: &Plan, ix: usize, passt: impl Fn(&Item) -> bool) -> f64 {
    let doc = plan(&p.doc, &p.book, ix);
    doc.items.iter().filter(|i| i.kind == Kind::Wall && passt(i)).map(|i| i.a.dist(i.b)).sum()
}
/// Gemeinsamer Wert aller Elemente. Weicht eines ab, schlägt die Prüfung fehl.
fn gleich(werte: impl Iterator<Item = f64>) -> f64 {
    let werte: Vec<f64> = werte.collect();
    assert!(!werte.is_empty());
    assert!(werte.iter().all(|w| (w - werte[0]).abs() < 1e-9), "{werte:?}");
    werte[0]
}
fn typ_aendern(p: &mut Plan, werte: Teilwerte) {
    let teil = p.book.raumtypen.typen[&1].fenster().next().expect("Fenster").0;
    Auftrag::TeilAendern { typ: 1, teil, werte }.ausfuehren(p).expect("Typ");
}
fn nummer(p: &Plan, name: &str) -> u32 {
    *p.book.raumtypen.vorkommen.iter().find(|(_, v)| v.name == name).expect(name).0
}

/// Abnahmefall mit allen Mengen gegen die Handrechnung.
#[test]
fn zwoelf_zimmer_folgen_dem_typ_und_eines_behaelt_seine_tuer() {
    let mut ist = pruefung::Masse::new();
    let mut p = haus();
    let rt = &p.book.raumtypen;
    ist.insert("Z1", rt.vorkommen.len() as f64);
    ist.insert("Z2", rt.vorkommen.values().filter(|v| v.lage.gespiegelt).count() as f64);
    assert!(rt.vorkommen.values().all(|v| !v.abweichend()), "Ohne Handänderung gibt es keine Abweichung.");

    let trenn = |i: &Item| [4., 8., 12.].iter().any(|x| (i.a.x - x).abs() < 1e-9 && (i.b.x - x).abs() < 1e-9) && i.a.dist(i.b) > 5.;
    let aussen = |i: &Item| {
        let auf = |a: f64, b: f64, w: f64| (a - w).abs() < 1e-9 && (b - w).abs() < 1e-9;
        auf(i.a.y, i.b.y, 0.) || auf(i.a.y, i.b.y, 8.) || auf(i.a.x, i.b.x, 0.) || auf(i.a.x, i.b.x, 16.)
    };
    let je = |f: &dyn Fn(&Item) -> bool| gleich((0..3).map(|ix| achslaenge(&p, ix, f)));
    ist.insert("A1", je(&aussen));
    ist.insert("A2", je(&am_flur));
    ist.insert("A3", je(&trenn));
    ist.insert("A4", je(&|i| !aussen(i) && !am_flur(i) && !trenn(i)));
    ist.insert("A5", je(&|_| true));
    ist.insert("A6", rt.vorkommen.values().map(|v| eigenmenge(&p.doc, &p.book, v).waende).sum());

    let raum = |ix: usize, x: f64, y: f64| pruefung::raum(plan(&p.doc, &p.book, ix), x, y);
    ist.insert("R1", raum(0, 7., 2.));
    ist.insert("R2", raum(0, 5., 5.));
    ist.insert("R3", raum(0, 3., 2.));
    ist.insert("R4", raum(0, 1., 5.));
    ist.insert("R5", raum(2, 15., 2.));
    // Zimmer in der freien Hälfte, Bad in der Ecke zum Flur.
    let geschossflaeche = |ix: usize, gespiegelt: [bool; 4]| -> f64 {
        let je = gespiegelt.iter().enumerate().map(|(n, m)| {
            let x = 4. * n as f64;
            raum(ix, x + 2., 2.) + raum(ix, x + if *m { 3. } else { 1. }, 5.)
        });
        je.sum()
    };
    ist.insert("R6", gleich([0, 1].into_iter().map(|ix| geschossflaeche(ix, [false, false, true, true]))));
    ist.insert("R7", geschossflaeche(2, [false; 4]));

    ist.insert("F1", flaeche(fenster(&p).iter()));
    ist.insert("T1", flaeche(art(&p, Kind::Door).iter().filter(|i| am_flur(i))));

    // Eine Zimmertür im mittleren Geschoss breiter, von Hand wie im Programm.
    let tuer = breite_tuer(&mut p, 1, 7.).expect("Tür");
    let (vid, teil) = p.book.raumtypen.besitzer(tuer).expect("Vorkommen");
    assert_eq!(p.book.raumtypen.vorkommen[&vid].teile[&teil].eigen, [Feld::Breite].into());

    let (vorher, ids, schritte) = (stand(&p), kennungen(&p), p.back.len());
    let auftrag = neues_fenster(&p).expect("Auftrag");
    let vorschau = auftrag.anwenden(&p.doc, &p.book).expect("Vorschau");
    assert_eq!(stand(&p), vorher, "Die Vorschau ändert nichts.");
    assert_eq!((vorschau.folgen.len(), vorschau.abweichend.len()), (11, 1));
    assert!(vorschau.abweichend[0].contains("Breite"), "{:?}", vorschau.abweichend);
    auftrag.ausfuehren(&mut p).expect("Typ ändern");
    ist.insert("S1", (p.back.len() - schritte) as f64);

    assert_eq!(kennungen(&p), ids, "Alle Bauteile behalten ihre Kennung.");
    let f = fenster(&p);
    ist.insert("F2", flaeche(f.iter()));
    ist.insert("F3", gleich(f.iter().map(|i| i.a.dist(i.b))));
    ist.insert("F4", gleich(f.iter().map(|i| i.sill)));
    let t = art(&p, Kind::Door);
    ist.insert("T2", flaeche(t.iter().filter(|i| am_flur(i))));
    ist.insert("T3", flaeche(t.iter().filter(|i| !am_flur(i))));
    ist.insert("T4", t.iter().find(|i| i.id == tuer).map(|i| i.a.dist(i.b)).expect("Tür"));
    let ab = p.book.raumtypen.vorkommen.values().filter(|v| v.abweichend()).count();
    ist.insert("V1", (p.book.raumtypen.vorkommen.len() - ab) as f64);
    ist.insert("V2", ab as f64);

    // Ein Schritt zurück und wieder vor.
    let nachher = stand(&p);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(stand(&p), vorher);
    assert!(p.apply_step(true).unwrap());
    assert_eq!(stand(&p), nachher);

    // Speichern, öffnen und danach weiter am Typ ändern.
    let ordner = std::env::temp_dir().join(format!("kionov-raumtypen-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let pfad = ordner.join("Zimmerhaus.kplan");
    modellkern::save(&pfad, &p.doc, &p.book, None).unwrap();
    let (d, b, _) = modellkern::load(&pfad).unwrap();
    std::fs::remove_dir_all(&ordner).unwrap();
    assert!((&d, &b) == (&p.doc, &p.book));
    let mut q = leer("Zimmerhaus");
    q.load_project(d, b, "Zimmerhaus");
    typ_aendern(&mut q, Teilwerte { breite: Some(1.60), ..Default::default() });
    assert!(fenster(&q).iter().all(|i| (i.a.dist(i.b) - 1.60).abs() < 1e-9));
    assert_eq!(kennungen(&q), ids);
    let t = finde(q.book.plan(&q.doc, tuer), tuer).expect("Tür");
    assert!((t.a.dist(t.b) - 1.01).abs() < 1e-9, "Die breitere Tür bleibt auch nach dem Öffnen.");

    regelgeschoss(&mut ist);
    gedreht(&mut ist);
    pruefung::vergleichen(BLATT, ist);
}

/// Ein Geschoss mit vier Zimmern wird zur Vorlage für zwei weitere.
fn regelgeschoss(ist: &mut pruefung::Masse) {
    let mut p = leer("Regelgeschoss");
    rohbau(&mut p, 1).unwrap();
    vorbild(&mut p).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    einsetzen(&mut p, 0, &[(0., false), (8., true), (12., true)]).unwrap();
    Auftrag::Anlegen { name: "Regelgeschoss".into(), geschoss: Some(0), quelle: Quelle::Geschoss {} }.ausfuehren(&mut p).unwrap();
    let schritte = p.back.len();
    Auftrag::GeschossEinsetzen { typ: 2, geschosse: vec![], neue: 2 }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(ebenen(&p.book), 3);
    ist.insert("G1", gleich((0..3).map(|ix| achslaenge(&p, ix, |_| true))));
    let oeffnungen = |ix: usize| plan(&p.doc, &p.book, ix).items.iter().filter(|i| i.kind.is_opening()).count() as f64;
    ist.insert("G2", gleich((0..3).map(oeffnungen)));
    ist.insert("G3", p.book.raumtypen.von(1).count() as f64);
    assert_eq!(p.book.raumtypen.von(2).count(), 3);
    assert!(p.book.raumtypen.vorkommen.values().all(|v| !v.abweichend() && !v.geschoss.starts_with(NEU)));
    // Eine Änderung am Zimmer erreicht auch die Geschosse aus der Vorlage.
    typ_aendern(&mut p, Teilwerte { breite: Some(1.80), ..Default::default() });
    assert!(fenster(&p).iter().all(|i| (i.a.dist(i.b) - 1.80).abs() < 1e-9));
    assert!(p.book.raumtypen.vorkommen.values().all(|v| !v.abweichend()));
}

/// Ein Zimmer um 90° gedreht im freien Feld.
fn gedreht(ist: &mut pruefung::Masse) {
    let mut p = leer("Gedreht");
    rohbau(&mut p, 0).unwrap();
    vorbild(&mut p).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    let vorher = kennungen(&p);
    let lage = Lage { ursprung: Pt::new(30., 0.), winkel: 90., gespiegelt: false };
    Auftrag::Einsetzen { typ: 1, geschoss: None, lagen: vec![lage] }.ausfuehren(&mut p).unwrap();
    let neu: Vec<Item> = fenster(&p).into_iter().filter(|i| !vorher.contains(&i.id)).collect();
    assert_eq!(neu.len(), 1);
    ist.insert("D1", mitte(&neu[0]).x);
    ist.insert("D2", mitte(&neu[0]).y);
    // Der Typ bringt seine Wandstücke mit, das Zimmer ist auch im Freien
    // geschlossen: 3,80 × 5,75 − 1,95 × 1,95 = 18,0475 m².
    assert!((pruefung::raum(&p.doc, 27., 1.) - 18.0475).abs() < 5e-4);
}

#[test]
fn lage_laesst_sich_umkehren_und_verketten() {
    let p = Pt::new(1.25, -3.5);
    for winkel in [0., 90., 180., 270., 37.5] {
        for gespiegelt in [false, true] {
            let l = Lage { ursprung: Pt::new(12., 7.), winkel, gespiegelt };
            assert!(l.zurueck(l.punkt(p)).dist(p) < 1e-9);
            let w = l.moebelwinkel_zurueck(l.moebelwinkel(0.4));
            assert!((w - 0.4).abs() < 1e-12);
            for m in [false, true] {
                let innen = Lage { ursprung: Pt::new(-2., 4.), winkel: 90., gespiegelt: m };
                let aussen = l.nach(&innen);
                assert!(aussen.punkt(p).dist(l.punkt(innen.punkt(p))) < 1e-9);
                assert!(l.innen(&aussen).gleich(&innen));
            }
        }
    }
    // Von Hand: (2 | 1) gespiegelt (−2 | 1), um 90° gedreht (−1 | −2).
    let l = Lage { ursprung: Pt::new(10., 10.), winkel: 90., gespiegelt: true };
    assert_eq!(l.punkt(Pt::new(2., 1.)), Pt::new(9., 8.));
}

/// Gespiegelte Türen schlagen spiegelbildlich an, Fenster behalten ihre
/// Außenseite.
#[test]
fn gespiegelte_zimmer_sind_spiegelbilder() {
    let p = haus();
    let doc = plan(&p.doc, &p.book, 0);
    let tuer = |x: f64| doc.items.iter().find(|i| i.kind == Kind::Door && am_flur(i) && (mitte(i).x - x).abs() < 1e-9).unwrap();
    // Vorbild mit Tür bei 7, gespiegelt an x = 8 bei 9.
    let (a, b) = (tuer(7.), tuer(9.));
    let spiegel = |q: Pt| Pt::new(16. - q.x, q.y);
    assert!(spiegel(a.a).dist(b.a) < 1e-9 && spiegel(a.b).dist(b.b) < 1e-9);
    assert!(spiegel(a.leaf()).dist(b.leaf()) < 1e-9, "Der Flügel schlägt spiegelbildlich auf.");
    let aussen: BTreeSet<String> = doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Window)
        .map(|i| format!("{:?}", p.book.oeffnungen.zu(i.id).expect("Ausstattung").aussen))
        .collect();
    assert_eq!(aussen.len(), 1, "Alle Fenster zeigen nach außen.");
}

#[test]
fn raumnamen_gehen_mit_und_die_uebergabe_nennt_alle_raeume() {
    let p = haus();
    use crate::raumdaten::stelle::{eingetragene, stellen};
    let namen: Vec<String> = (0..3)
        .flat_map(|ix| stellen(&p.doc, &p.book, ix, &eingetragene(&p.doc, &p.book, ix)))
        .flatten()
        .map(|s| s.angaben.name)
        .collect();
    assert_eq!(namen.iter().filter(|n| *n == "Zimmer").count(), 12, "{namen:?}");
    assert_eq!(namen.iter().filter(|n| *n == "Bad").count(), 12, "{namen:?}");
    let u = raumvorkommen(&p.doc, &p.book);
    assert_eq!(u.len(), 12);
    assert!(u.iter().all(|v| v.raeume.len() == 2 && !v.abweichend), "{u:?}");
    let schluessel: BTreeSet<&String> = u.iter().flat_map(|v| v.raeume.iter().map(|r| &r.0)).collect();
    assert_eq!(schluessel.len(), 24);
}

#[test]
fn geloeste_vorkommen_bleiben_wie_sie_sind() {
    let mut p = haus();
    let id = nummer(&p, "Zimmer 5");
    let ids = kennungen(&p);
    Auftrag::Loesen { vorkommen: id }.ausfuehren(&mut p).unwrap();
    assert_eq!(kennungen(&p), ids);
    typ_aendern(&mut p, Teilwerte { breite: Some(1.80), ..Default::default() });
    let breit = fenster(&p).iter().filter(|i| (i.a.dist(i.b) - 1.80).abs() < 1e-9).count();
    assert_eq!(breit, 11);
    assert_eq!(p.book.raumtypen.vorkommen.len(), 11);
}

#[test]
fn abweichung_zuruecksetzen_oder_in_den_typ_uebernehmen() {
    let mut p = haus();
    let tuer = breite_tuer(&mut p, 1, 7.).unwrap();
    let (vorkommen, teil) = p.book.raumtypen.besitzer(tuer).unwrap();
    let breite = |p: &Plan, id: u32| {
        let i = finde(p.book.plan(&p.doc, id), id).unwrap();
        i.a.dist(i.b)
    };
    Auftrag::Zuruecksetzen { vorkommen, teil: Some(teil) }.ausfuehren(&mut p).unwrap();
    assert!((breite(&p, tuer) - 0.90).abs() < 1e-9);
    assert!(!p.book.raumtypen.vorkommen[&vorkommen].abweichend());
    assert!(p.apply_step(false).unwrap());
    assert!((breite(&p, tuer) - 1.01).abs() < 1e-9);

    Auftrag::Uebernehmen { vorkommen, dazu: None }.ausfuehren(&mut p).unwrap();
    let tueren: Vec<Item> = art(&p, Kind::Door).into_iter().filter(am_flur).collect();
    assert_eq!(tueren.len(), 12);
    assert!(tueren.iter().all(|i| (i.a.dist(i.b) - 1.01).abs() < 1e-9));
    assert!(p.book.raumtypen.vorkommen.values().all(|v| !v.abweichend()));
    assert!(Auftrag::Uebernehmen { vorkommen, dazu: None }.ausfuehren(&mut p).is_err());
}

/// Ein gelöschtes Fenster bleibt weg, auch wenn der Typ sein Fenster ändert.
#[test]
fn geloeschtes_bauteil_bleibt_als_abweichung_entfernt() {
    let mut p = haus();
    geschoss(&mut p, 2).unwrap();
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
    let (vorkommen, teil) = p.book.raumtypen.besitzer(id).unwrap();
    assert!(p.execute(&[crate::kern::Op::Delete { id }]));
    assert_eq!(p.book.raumtypen.vorkommen[&vorkommen].teile[&teil], Bindung::entfernt());
    typ_aendern(&mut p, Teilwerte { breite: Some(1.80), ..Default::default() });
    assert_eq!(fenster(&p).len(), 11);
    Auftrag::Zuruecksetzen { vorkommen, teil: None }.ausfuehren(&mut p).unwrap();
    let f = fenster(&p);
    assert_eq!(f.len(), 12);
    assert!(f.iter().all(|i| (i.a.dist(i.b) - 1.80).abs() < 1e-9));
}

/// Eine gemeinsame Wand bleibt stehen, wenn eines der beiden Zimmer entfällt.
#[test]
fn entfernen_laesst_dem_nachbarn_seine_wand() {
    let mut p = haus();
    let id = nummer(&p, "Zimmer 5");
    let vorher = art(&p, Kind::Wall).len();
    Auftrag::Entfernen { vorkommen: id }.ausfuehren(&mut p).unwrap();
    assert_eq!(art(&p, Kind::Wall).len(), vorher - 2, "Nur die zwei Badwände entfallen.");
    assert_eq!(fenster(&p).len(), 11);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.raumtypen.vorkommen.len(), 12);
}

/// Möbel und Innenausbau gehen gespiegelt mit.
#[test]
fn moebel_und_belag_gehoeren_zum_typ() {
    let mut p = leer("Möbel");
    rohbau(&mut p, 1).unwrap();
    vorbild(&mut p).unwrap();
    let mut book = p.book.clone();
    book.volumes.furniture.push(crate::moebel::probe_waschtisch(&book, 0, Pt::new(5., 5.)));
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let belag = crate::ausbau::auftrag::Auftrag::Anlegen {
        ebene: 0,
        typ: "FB-01".into(),
        ort: Ort::Raum { punkt: PUNKTE[0] },
        waende: vec![],
    };
    belag.ausfuehren(&mut p).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    einsetzen(&mut p, 0, &[(8., true)]).unwrap();
    let orte: Vec<Pt> = p.book.volumes.furniture.iter().map(|m| m.mitte()).collect();
    assert_eq!(orte.len(), 2);
    // Von Hand: 1,00 m neben der Trennwand x = 4, gespiegelt neben x = 12.
    assert!(orte[1].dist(Pt::new(11., 5.)) < 1e-9, "{orte:?}");
    let kennungen: BTreeSet<&String> = p.book.volumes.furniture.iter().map(|m| &m.id).collect();
    assert_eq!(kennungen.len(), 2);
    assert_eq!(p.book.ausbau.liste.len(), 2);
    assert!(p.book.raumtypen.vorkommen.values().all(|v| !v.abweichend()));
}

/// „Geschoss kopieren“ nimmt die Vorkommen mit.
#[test]
fn kopiertes_geschoss_folgt_dem_typ() {
    let mut p = leer("Kopie");
    rohbau(&mut p, 1).unwrap();
    vorbild(&mut p).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    p.create_building(Some(true)).unwrap();
    assert_eq!(p.book.raumtypen.vorkommen.len(), 2);
    assert!(p.book.raumtypen.vorkommen.values().all(|v| !v.abweichend() && ebene(&p.book, &v.geschoss).is_some()));
    typ_aendern(&mut p, Teilwerte { breite: Some(1.80), ..Default::default() });
    assert!(fenster(&p).iter().all(|i| (i.a.dist(i.b) - 1.80).abs() < 1e-9));
}

#[test]
fn unpassende_auftraege_aendern_nichts() {
    let mut p = haus();
    let vorher = stand(&p);
    let schraeg = Lage { ursprung: Pt::new(1., 0.), winkel: 0., gespiegelt: false };
    for a in [
        // Die Zimmer stehen schon da, ein weiteres liegt quer darüber.
        Auftrag::Einsetzen { typ: 1, geschoss: Some(0), lagen: vec![schraeg] },
        Auftrag::Einsetzen { typ: 9, geschoss: None, lagen: vec![Lage::default()] },
        Auftrag::Einsetzen { typ: 1, geschoss: Some(7), lagen: vec![Lage::default()] },
        Auftrag::Anlegen { name: "Zimmer".into(), geschoss: Some(1), quelle: Quelle::Raeume { punkte: PUNKTE.to_vec() } },
        Auftrag::TeilAendern { typ: 1, teil: 1, werte: Teilwerte::default() },
        Auftrag::Zuruecksetzen { vorkommen: 1, teil: None },
        Auftrag::GeschossEinsetzen { typ: 1, geschosse: vec![], neue: 1 },
    ] {
        let e = a.ausfuehren(&mut p).unwrap_err();
        assert!(!e.is_empty());
        assert_eq!(stand(&p), vorher, "{a:?}");
    }
}

/// Bestehende Projekte ohne Typen laden unverändert und bekommen kein Feld.
#[test]
fn projekte_ohne_raumtypen_bleiben_wie_bisher() {
    let mut p = leer("Bestand");
    rohbau(&mut p, 1).unwrap();
    let text = stand(&p);
    assert!(!text.contains("raumtypen"));
    let (d, b) = detail::decode(text.as_bytes()).unwrap();
    assert!((&d, &b) == (&p.doc, &p.book) && b.raumtypen.is_empty());
    let q = haus();
    let (d, b) = detail::decode(stand(&q).as_bytes()).unwrap();
    assert!((&d, &b) == (&q.doc, &q.book));
}

#[test]
fn fachauftrag_des_agenten_aendert_den_typ() {
    let mut p = haus();
    let teil = p.book.raumtypen.typen[&1].fenster().next().unwrap().0;
    let werte = json!({"breite": 1.8, "hoehe": 1.5, "bruestung": 0.8});
    let v = ablauf(
        &mut p,
        &Fall {
            fach: &FACHAUFTRAG,
            gut: json!({"auftrag": "teil_aendern", "typ": 1, "teil": teil, "werte": werte}),
            unbekannt: json!({"auftrag": "teil_aendern", "typ": 99, "teil": teil, "werte": werte}),
            stand: |p| (p.book.raumtypen.clone(), p.book.oeffnungen.clone()),
        },
    );
    assert_eq!(v.betroffen.len(), 12);
}
