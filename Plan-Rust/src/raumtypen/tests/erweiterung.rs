//! BIM-35 · Kopien, Änderungen am Typ, gespiegelte Möbel und weitere Bauteile.
//! Die Sollwerte stehen im Prüfblatt `Test/BIM-35/Pruefblatt-Erweiterung.csv`
//! und sind vor der Umsetzung von Hand gerechnet.
use super::*;
use crate::{
    ausbau::auftrag::Auftrag as Ausbauauftrag,
    ifc_schema::Schema,
    moebel::{probe_kueche, probe_unsymmetrisch},
    netze::raumtyp::{probe_stand, probe_zimmer},
    stuetze::{Auftrag as Tragauftrag, Kante},
    technik::raumtyp::{probe_leuchte, probe_watt},
    treppe::{auftrag::Auftrag as Treppenauftrag, Kennung},
};

const BLATT: &str = include_str!("../../../Test/BIM-35/Pruefblatt-Erweiterung.csv");

#[test]
fn kopien_typaenderungen_und_weitere_bauteile_treffen_die_handrechnung() {
    let mut ist = pruefung::Masse::new();
    geschosskopie(&mut ist);
    gruppenkopie(&mut ist);
    ohne_typ(&mut ist);
    badwand(&mut ist);
    kuechenzeile(&mut ist);
    tragwerk_und_treppe(&mut ist);
    leitungen(&mut ist);
    ifc_gruppen(&mut ist);
    hundert(&mut ist);
    revisionsoeffnung(&mut ist);
    pruefung::vergleichen(BLATT, ist);
}

/// Zimmer mit Waschtisch im Bad und Bodenaufbau im Zimmer.
fn eingerichtet(geschosse: usize) -> Box<Plan> {
    let mut p = leer("Zimmer");
    rohbau(&mut p, geschosse).unwrap();
    vorbild(&mut p).unwrap();
    let mut book = p.book.clone();
    let tisch = crate::moebel::probe_waschtisch(&book, 0, Pt::new(5., 5.));
    book.volumes.furniture.push(tisch);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let ort = Ort::Raum { punkt: PUNKTE[0] };
    Ausbauauftrag::Anlegen { ebene: 0, typ: "FB-01".into(), ort, waende: vec![] }.ausfuehren(&mut p).unwrap();
    p
}
fn moebel_x(p: &Plan) -> Vec<f64> {
    let mut x: Vec<f64> = p.book.volumes.furniture.iter().map(|m| m.mitte().x).collect();
    x.sort_by(f64::total_cmp);
    x
}
/// Speichern und Öffnen ergibt denselben Stand.
fn dauerhaft(p: &Plan, name: &str) {
    let ordner = std::env::temp_dir().join(format!("kionov-raumtypen-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let pfad = ordner.join("Zimmer.kplan");
    modellkern::save(&pfad, &p.doc, &p.book, None).unwrap();
    let (d, b, _) = modellkern::load(&pfad).unwrap();
    std::fs::remove_dir_all(&ordner).unwrap();
    assert!((&d, &b) == (&p.doc, &p.book), "{name}");
}
/// Teil des Typs 1, das die Bedingung erfüllt.
fn teil(p: &Plan, passt: impl Fn(&Teil) -> bool) -> u32 {
    *p.book.raumtypen.typen[&1].teile.iter().find(|(_, t)| passt(t)).expect("Teil").0
}
fn ohne_abweichung(p: &Plan) {
    for (id, v) in &p.book.raumtypen.vorkommen {
        assert!(!v.abweichend(), "{}: {:?}", v.name, p.book.raumtypen.abweichungen(*id));
    }
}

fn geschosskopie(ist: &mut pruefung::Masse) {
    let mut p = eingerichtet(1);
    anlegen().ausfuehren(&mut p).unwrap();
    let vorher = stand(&p);
    p.create_building(Some(true)).unwrap();
    assert_eq!(ebenen(&p.book), 2);
    let rt = &p.book.raumtypen;
    ist.insert("K1", rt.von(1).count() as f64);
    ist.insert("K2", p.book.volumes.furniture.len() as f64);
    ist.insert("K3", p.book.ausbau.liste.len() as f64);
    let oben = p.book.identity.part("storey", 1);
    let kopie = p.book.volumes.furniture.iter().find(|m| m.level == oben).expect("Waschtisch oben");
    ist.insert("K4", kopie.mitte().x);
    assert!(rt.vorkommen.values().any(|v| v.geschoss == oben));
    ohne_abweichung(&p);
    // Kein Bauteil gehört zu zwei Vorkommen.
    let eigene: Vec<Ziel> = rt.vorkommen.values().flat_map(|v| v.teile.values()).filter(|b| !b.anschluss).map(|b| b.ziel.clone()).collect();
    assert_eq!(eigene.iter().collect::<BTreeSet<_>>().len(), eigene.len());
    dauerhaft(&p, "Geschosskopie");
    // Der Typ erreicht auch das kopierte Zimmer.
    typ_aendern(&mut p, Teilwerte { breite: Some(1.60), ..Default::default() });
    let breit = fenster(&p).iter().filter(|i| (i.a.dist(i.b) - 1.60).abs() < 1e-9).count();
    assert_eq!(breit, 2);
    assert!(p.apply_step(false).unwrap() && p.apply_step(false).unwrap());
    assert_eq!(stand(&p), vorher, "Die Kopie ist ein Schritt.");
}

fn gruppenkopie(ist: &mut pruefung::Masse) {
    let mut p = eingerichtet(0);
    anlegen().ausfuehren(&mut p).unwrap();
    let lagen = vec![Lage::an(Pt::new(30., 0.))];
    Auftrag::Einsetzen { typ: 1, geschoss: None, lagen }.ausfuehren(&mut p).unwrap();
    let zwei = *p.book.raumtypen.vorkommen.keys().next_back().unwrap();
    let ziele = p.book.raumtypen.vorkommen[&zwei].teile.values().filter(|b| !b.anschluss);
    let ids: Vec<u32> = ziele.filter_map(|b| if let Ziel::Bauteil(id) = b.ziel { Some(id) } else { None }).collect();
    let schritte = p.back.len();
    p.start_group(&ids);
    p.preview_group(true, Pt::new(10., 0.));
    p.finish_group();
    assert_eq!(p.back.len(), schritte + 1);
    let rt = &p.book.raumtypen;
    ist.insert("K6", rt.von(1).count() as f64);
    let drei = rt.vorkommen.values().next_back().unwrap();
    ist.insert("K5", drei.lage.ursprung.x);
    assert_ne!(drei.name, rt.vorkommen[&zwei].name);
    ist.insert("K7", *moebel_x(&p).last().unwrap());
    ist.insert("K8", p.book.ausbau.liste.len() as f64);
    ohne_abweichung(&p);
    typ_aendern(&mut p, Teilwerte { breite: Some(1.60), ..Default::default() });
    assert!(fenster(&p).iter().all(|i| (i.a.dist(i.b) - 1.60).abs() < 1e-9));
}

/// Zwei Stützen und ein Träger dazwischen, beide 0,80 m von der Außenachse.
fn stuetzen(p: &mut Plan) {
    let raster = Tragauftrag::Raster {
        ebene: 0,
        typ: crate::stuetze::STANDARD_STUETZE.into(),
        ursprung: Pt::new(5., 0.8),
        nx: 2,
        ny: 1,
        dx: 2.,
        dy: 1.,
        drehung: 0.,
    };
    raster.ausfuehren(p).unwrap();
    let (a, b) = (Pt::new(5., 0.8), Pt::new(7., 0.8));
    let typ = crate::stuetze::STANDARD_TRAEGER.into();
    Tragauftrag::Traeger { ebene: 0, typ, a, b, unter_decke: 0. }.ausfuehren(p).unwrap();
}

fn ohne_typ(ist: &mut pruefung::Masse) {
    let mut p = leer("Stützen");
    rohbau(&mut p, 1).unwrap();
    stuetzen(&mut p);
    p.create_building(Some(true)).unwrap();
    let t = &p.book.tragwerk;
    ist.insert("K9", t.stuetzen.len() as f64);
    ist.insert("K10", t.traeger.len() as f64);
    let oben = t.traeger.values().find(|t| t.ebene == 1).expect("Träger oben");
    for id in [oben.von, oben.bis] {
        assert_eq!(t.stuetzen[&id.expect("Stütze")].ebene, 1, "Der Träger liegt auf den kopierten Stützen.");
    }
}

/// Die Badwand rückt am Typ um 40 cm, danach wird sie stattdessen dicker.
fn badwand(ist: &mut pruefung::Masse) {
    let mut p = eingerichtet(0);
    anlegen().ausfuehren(&mut p).unwrap();
    einsetzen(&mut p, 0, &[(8., true)]).unwrap();
    // Ursprung (4 | 0): Die Wand x = 6 von y = 4 bis 6 steht im Typ bei x = 2.
    let wand = teil(&p, |t| t.wand() && t.item().is_some_and(|i| (i.a.x - 2.).abs() < 1e-9 && (i.b.x - 2.).abs() < 1e-9));
    let i = p.book.raumtypen.typen[&1].teile[&wand].item().unwrap().clone();
    let ids = kennungen(&p);
    let (von, bis) = (Some(Pt::new(2.4, i.a.y)), Some(Pt::new(2.4, i.b.y)));
    let werte = Teilwerte { von, bis, ..Default::default() };
    let schritte = p.back.len();
    Auftrag::TeilAendern { typ: 1, teil: wand, werte }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(kennungen(&p), ids);
    let raum = |p: &Plan, x: f64, y: f64| pruefung::raum(&p.doc, x, y);
    // Das gespiegelte Zimmer liegt an x = 8, also bei 16 − x.
    ist.insert("W1", gleich([5., 11.].into_iter().map(|x| raum(&p, x, 5.))));
    ist.insert("W2", gleich([7., 9.].into_iter().map(|x| raum(&p, x, 2.))));
    ohne_abweichung(&p);
    dauerhaft(&p, "Badwand");
    assert!(p.apply_step(false).unwrap());

    let werte = Teilwerte { dicke: Some(0.20), ..Default::default() };
    Auftrag::TeilAendern { typ: 1, teil: wand, werte }.ausfuehren(&mut p).unwrap();
    ist.insert("W3", gleich([5., 11.].into_iter().map(|x| raum(&p, x, 5.))));
    ist.insert("W4", gleich([7., 9.].into_iter().map(|x| raum(&p, x, 2.))));
    let tuer = art(&p, Kind::Door).into_iter().filter(|i| !am_flur(i)).map(|i| i.thick);
    assert!((gleich(tuer) - 0.20).abs() < 1e-9, "Die Badtür sitzt in der dickeren Wand.");
    // Ein Wandtyp des Projekts bringt Dicke und Schichten mit.
    assert!(p.apply_step(false).unwrap());
    let (nr, _, dicke) = p.book.types.wandtypen().into_iter().find(|(_, n, _)| n == "Innenwand 20").unwrap();
    assert!((dicke - 0.20).abs() < 1e-9);
    let werte = Teilwerte { wandtyp: Some(nr), ..Default::default() };
    Auftrag::TeilAendern { typ: 1, teil: wand, werte }.ausfuehren(&mut p).unwrap();
    let eigene = |v: &Vorkommen| match v.teile[&wand] {
        Bindung { ziel: Ziel::Bauteil(id), anschluss: false, .. } => Some(id),
        _ => None,
    };
    let ziele: Vec<u32> = p.book.raumtypen.vorkommen.values().filter_map(eigene).collect();
    assert_eq!(ziele.len(), 2);
    for id in ziele {
        assert!((finde(&p.doc, id).unwrap().thick - dicke).abs() < 1e-9);
        assert_eq!(p.book.types.zuordnung(id).map(|(n, _)| n), Some(nr));
        assert!(p.book.walls.contains_key(&id), "Der Wandtyp bringt seine Schichten mit.");
    }

    let tisch = teil(&p, |t| matches!(t, Teil::Moebel(_)));
    let werte = Teilwerte { ort: Some(Pt::new(1.2, 5.)), ..Default::default() };
    Auftrag::TeilAendern { typ: 1, teil: tisch, werte }.ausfuehren(&mut p).unwrap();
    ist.insert("W5", moebel_x(&p)[1]);
    ohne_abweichung(&p);
}

fn kuechenzeile(ist: &mut pruefung::Masse) {
    let p = leer("Küche");
    let zeile = probe_kueche(&p.book, 0, Pt::new(2., 1.));
    let gespiegelt = zeile.gespiegelt();
    ist.insert("S1", zeile.probe_spuele());
    ist.insert("S2", gespiegelt.probe_spuele());
    assert!(gespiegelt.gespiegelt() == zeile);
    for m in probe_unsymmetrisch(&p.book) {
        let n = m.gespiegelt();
        assert!(!n.gleiche_ausfuehrung(&m), "Die Spiegelung ändert das Stück.");
        assert!(n.gespiegelt() == m, "Zweimal gespiegelt ist wieder das Ausgangsstück.");
        assert_eq!((n.mitte(), n.winkel()), (m.mitte(), m.winkel()));
    }
}

/// Ein Zimmer mit Stützen, Träger, Maß, Schacht und Treppe, daneben gespiegelt.
fn tragwerk_und_treppe(ist: &mut pruefung::Masse) {
    let mut p = leer("Zimmer");
    rohbau(&mut p, 2).unwrap();
    vorbild(&mut p).unwrap();
    stuetzen(&mut p);
    let mut doc = p.doc.clone();
    let id = kennungen(&p).into_iter().max().unwrap() + 1;
    doc.items.push(Item {
        id,
        kind: Kind::Dim,
        a: Pt::new(4.10, 1.1),
        b: Pt::new(7.90, 1.1),
        thick: 0.,
        height: 0.,
        sill: 0.,
        host: 0,
        back_swing: false,
    });
    p.try_commit_all(doc, p.book.clone(), false).unwrap();
    let kontur = [(4.4, 3.2), (4.8, 3.2), (4.8, 3.6), (4.4, 3.6)].map(|(x, y)| Pt::new(x, y)).to_vec();
    let angabe = Schachtangabe { name: String::new(), von: 0, bis: 1, kontur, wand: 0.1, aufzug: None };
    crate::erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(&mut p).unwrap();
    let treppe = Stair { start: Pt::new(7.3, 1.4), end: Pt::new(7.3, 5.48), covered: 3, ..Stair::sample() };
    Treppenauftrag::Setzen { treppe }.ausfuehren(&mut p).unwrap();

    anlegen().ausfuehren(&mut p).unwrap();
    let schritte = p.back.len();
    einsetzen(&mut p, 0, &[(8., true)]).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let t = &p.book.tragwerk;
    ist.insert("T1", t.stuetzen.len() as f64);
    let x = t.stuetzen.values().map(|s| s.fuss.x).filter(|x| *x > 8.).fold(f64::MAX, f64::min);
    ist.insert("T2", x);
    ist.insert("T3", t.traeger.values().map(|t| t.a.dist(t.b)).sum());
    for t in t.traeger.values() {
        let auf = |id: Option<u32>, q: Pt| id.is_some_and(|id| p.book.tragwerk.stuetzen[&id].fuss.dist(q) < 1e-6);
        assert!(auf(t.von, t.a) && auf(t.bis, t.b), "Der Träger liegt auf den Stützen seines Zimmers.");
    }
    ist.insert("T4", art(&p, Kind::Dim).iter().map(|i| i.a.dist(i.b)).sum());
    let flaeche = |k: &[Pt]| {
        let n = k.len();
        (0..n).map(|i| k[i].x * k[(i + 1) % n].y - k[(i + 1) % n].x * k[i].y).sum::<f64>().abs() * 0.5
    };
    ist.insert("T5", p.book.erschliessung.schaechte.values().map(|s| flaeche(&s.angabe.kontur)).sum());
    let h = p.book.house.as_ref().unwrap();
    ist.insert("T6", h.stairs.len() as f64);
    ist.insert("T7", h.treppe(Kennung { lower: 0, nr: 1 }).expect("Treppe").start.x);
    ohne_abweichung(&p);
    dauerhaft(&p, "Tragwerk");

    // Eine Handänderung ist sichtbar und überlebt die nächste Typänderung.
    let (id, s) = p.book.tragwerk.stuetzen.iter().next_back().unwrap();
    let hoehe = Tragauftrag::Hoehe { stuetze: *id, unten: Kante { versatz: 0.05, ..s.unten }, oben: s.oben };
    hoehe.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.raumtypen.vorkommen.values().filter(|v| v.abweichend()).count(), 1);

    // Ohne Geschoss darüber bleiben Treppe und Schacht offen, der Rest entsteht.
    let e = Auftrag::Einsetzen { typ: 1, geschoss: Some(1), lagen: vec![Lage::an(Pt::new(30., 0.))] };
    let e = e.anwenden(&p.doc, &p.book).unwrap();
    assert!(e.hinweise.iter().any(|h| h.contains("Geschoss darüber")), "{:?}", e.hinweise);
    assert_eq!(e.book.house.as_ref().unwrap().stairs.len(), 2);
    assert!(e.book.raumtypen.vorkommen.values().next_back().is_some_and(|v| !v.abweichend()));
}

/// Leuchte, Schalter und Steckdose im Zimmer, Zentrale im Flur.
fn leitungen(ist: &mut pruefung::Masse) {
    let mut p = leer("Zimmer");
    rohbau(&mut p, 0).unwrap();
    vorbild(&mut p).unwrap();
    let (mut doc, mut book) = (p.doc.clone(), p.book.clone());
    let id = kennungen(&p).into_iter().max().unwrap() + 1;
    let ort = Pt::new(5., 2.);
    doc.items.push(Item { id, kind: Kind::Light, a: ort, b: ort, thick: 0., height: 0., sill: 2.4, host: 0, back_swing: false });
    probe_leuchte(&mut book.tech, id, 24.);
    p.try_commit_all(doc, book, false).unwrap();
    let mut book = p.book.clone();
    probe_zimmer(&p.doc, &mut book, id, [ort, Pt::new(4.10, 3.), Pt::new(4.10, 1.), Pt::new(2., 7.)]);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    einsetzen(&mut p, 0, &[(8., true)]).unwrap();
    let (punkte, laenge, dosen) = probe_stand(&p.book);
    ist.insert("N1", punkte as f64);
    ist.insert("N2", laenge);
    ist.insert("N3", dosen.into_iter().fold(0., f64::max));
    ist.insert("N4", probe_watt(&p.book.tech));
    ohne_abweichung(&p);
    dauerhaft(&p, "Leitungen");
    // Entfernen nimmt Punkte und Leitungen wieder mit.
    let zwei = *p.book.raumtypen.vorkommen.keys().next_back().unwrap();
    Auftrag::Entfernen { vorkommen: zwei }.ausfuehren(&mut p).unwrap();
    assert_eq!(probe_stand(&p.book).0, 4);
}

fn ifc_gruppen(ist: &mut pruefung::Masse) {
    let p = haus();
    for s in Schema::ALLE {
        let (text, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap();
        let zeilen = |k: &str| text.lines().filter(|z| z.contains(k)).count();
        ist.insert("I1", zeilen("=IFCGROUP(") as f64);
        // Je Gruppe eine Zuordnung, jede Tür und jedes Fenster genau einmal.
        assert_eq!(zeilen("=IFCRELASSIGNSTOGROUP("), 13);
        let elemente: Vec<&str> =
            text.lines().filter(|z| z.contains("=IFCWINDOW(") || z.contains("=IFCDOOR(")).filter_map(|z| z.split('=').next()).collect();
        assert_eq!(elemente.len(), 36);
        let gruppen: Vec<Vec<&str>> = text
            .lines()
            .filter(|z| z.contains("=IFCRELASSIGNSTOGROUP("))
            .map(|z| z.split(['(', ')', ',', ';']).filter(|t| t.starts_with('#') && !t.contains('=')).collect())
            .collect();
        for e in elemente {
            assert_eq!(gruppen.iter().filter(|g| g.contains(&e)).count(), 1, "{e}");
        }
    }
}

/// Hundert Zimmer im freien Feld, fünf Reihen mit zwanzig Zimmern.
fn hundert(ist: &mut pruefung::Masse) {
    let mut p = leer("Hundert");
    rohbau(&mut p, 0).unwrap();
    vorbild(&mut p).unwrap();
    anlegen().ausfuehren(&mut p).unwrap();
    let lagen = (0..100).map(|n| Lage::an(Pt::new(30. + 6. * f64::from(n % 20), 10. * f64::from(n / 20)))).collect();
    Auftrag::Einsetzen { typ: 1, geschoss: None, lagen }.ausfuehren(&mut p).unwrap();
    ist.insert("Z1", p.book.raumtypen.von(1).count() as f64);
    let auftrag = neues_fenster(&p).unwrap();
    let e = auftrag.anwenden(&p.doc, &p.book).unwrap();
    assert_eq!(e.folgen.len(), 101);
    auftrag.ausfuehren(&mut p).unwrap();
    // Beim Übernehmen merkt PLAN zusätzlich die betroffenen Anschlussdetails vor.
    let mut book = e.book.clone();
    book.detailauftraege = p.book.detailauftraege.clone();
    let felder = |b: &Book| serde_json::to_value(b).unwrap().as_object().unwrap().clone();
    let (soll, haben) = (felder(&book), felder(&p.book));
    let anders: Vec<&String> = haben.keys().filter(|k| soll.get(*k) != haben.get(*k)).collect();
    assert!(e.doc == p.doc && book == p.book, "Die Vorschau entspricht dem Ergebnis nicht: {anders:?}");
    ist.insert("Z2", flaeche(fenster(&p).iter()));
}

/// Rasterdecke mit Revisionsöffnung: gespiegelt, gedreht, kopiert und bewusst
/// abweichend. Feld und Größe richten sich nach der längsten Raumkante und
/// bleiben gleich, nur der Punkt wandert mit.
fn revisionsoeffnung(ist: &mut pruefung::Masse) {
    use crate::ausbau::{geometrie::pruefe_revision, Revision};
    let mut p = leer("Decke");
    rohbau(&mut p, 0).unwrap();
    vorbild(&mut p).unwrap();
    let ort = Ort::Raum { punkt: PUNKTE[0] };
    let luke = Revision { punkt: Pt::new(7., 1.7), mass: [0.4, 0.6] };
    for a in [
        Ausbauauftrag::Anlegen { ebene: 0, typ: "DB-04".into(), ort, waende: vec![] },
        Ausbauauftrag::Hoehe { ausbau: 1, hoehe: Some(2.3) },
        Ausbauauftrag::Revision { ausbau: 1, oeffnungen: vec![luke.clone()] },
    ] {
        a.ausfuehren(&mut p).unwrap();
    }
    anlegen().ausfuehren(&mut p).unwrap();
    einsetzen(&mut p, 0, &[(8., true)]).unwrap();
    let lage = Lage { ursprung: Pt::new(30., 0.), winkel: 90., gespiegelt: false };
    Auftrag::Einsetzen { typ: 1, geschoss: None, lagen: vec![lage] }.ausfuehren(&mut p).unwrap();
    let gedreht = p.book.raumtypen.vorkommen.values().next_back().unwrap();
    let eigene = gedreht.teile.values().filter(|b| !b.anschluss);
    let ids: Vec<u32> = eigene.filter_map(|b| if let Ziel::Bauteil(id) = b.ziel { Some(id) } else { None }).collect();
    p.start_group(&ids);
    p.preview_group(true, Pt::new(10., 0.));
    p.finish_group();
    let decken = &p.book.ausbau.liste;
    assert_eq!(decken.len(), 4);
    for a in decken.values() {
        assert_eq!((a.feld, a.revision.len(), a.revision[0].mass), (Some([0.625, 0.625]), 1, luke.mass));
        pruefe_revision(&p.doc, &p.book, 0, a.id).unwrap();
    }
    ist.insert("E1", decken[&2].revision[0].punkt.x);
    ist.insert("E2", decken[&3].revision[0].punkt.x);
    ist.insert("E3", decken[&3].revision[0].punkt.y);
    ist.insert("E4", decken[&4].revision[0].punkt.x);
    ist.insert("E5", gleich(decken.values().map(|a| a.hoehe.unwrap())));
    ohne_abweichung(&p);
    dauerhaft(&p, "Decke");
    // Jede Decke steht im IFC in genau einer Gruppe.
    let (text, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, Schema::ALLE[0]).unwrap();
    let nummern: Vec<&str> = text.lines().filter(|z| z.contains("=IFCCOVERING(")).filter_map(|z| z.split('=').next()).collect();
    assert_eq!(nummern.len(), 4);
    for n in nummern {
        let nennt = |z: &&str| z.contains("=IFCRELASSIGNSTOGROUP(") && z.split(['(', ')', ',', ';']).any(|t| t == n);
        assert_eq!(text.lines().filter(nennt).count(), 1, "{n}");
    }

    // Eine Handänderung bleibt nach der nächsten Typänderung erhalten.
    Ausbauauftrag::Revision { ausbau: 2, oeffnungen: vec![] }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.raumtypen.vorkommen.values().filter(|v| v.abweichend()).count(), 1);
    typ_aendern(&mut p, Teilwerte { breite: Some(1.60), ..Default::default() });
    assert!(p.book.ausbau.get(2).unwrap().revision.is_empty());
    assert!([1, 3, 4].iter().all(|id| p.book.ausbau.get(*id).unwrap().revision.len() == 1));

    // Hat der Raum schon eine Decke ohne Öffnung, gehört sie dazu und weicht ab.
    let id = nummer(&p, "Zimmer 2");
    Auftrag::Loesen { vorkommen: id }.ausfuehren(&mut p).unwrap();
    let typ = &p.book.raumtypen.typen[&1];
    let wieder = Auftrag::Einsetzen { typ: 1, geschoss: None, lagen: vec![Lage::an_ecke(typ, Pt::new(8., 0.), 0., true)] };
    let e = wieder.anwenden(&p.doc, &p.book).unwrap();
    assert_eq!((e.book.ausbau.liste.len(), e.abweichend.len()), (4, 1), "{:?}", e.abweichend);
    wieder.ausfuehren(&mut p).unwrap();
    assert!(e.book.raumtypen == p.book.raumtypen, "Die Vorschau nennt dieselben Abweichungen.");
}

#[test]
fn unpassende_werte_und_zu_kurze_waende_aendern_nichts() {
    let mut p = eingerichtet(0);
    anlegen().ausfuehren(&mut p).unwrap();
    let vorher = stand(&p);
    let tisch = teil(&p, |t| matches!(t, Teil::Moebel(_)));
    let wand = teil(&p, |t| t.wand() && t.item().is_some_and(|i| (i.a.x - 2.).abs() < 1e-9 && (i.b.x - 2.).abs() < 1e-9));
    let i = p.book.raumtypen.typen[&1].teile[&wand].item().unwrap().clone();
    let faelle = [
        (tisch, Teilwerte { breite: Some(1.), ..Default::default() }),
        (wand, Teilwerte { ort: Some(Pt::new(1., 1.)), ..Default::default() }),
        (wand, Teilwerte { dicke: Some(0.2), wandtyp: Some(1), ..Default::default() }),
        (wand, Teilwerte { wandtyp: Some(999), ..Default::default() }),
        (wand, Teilwerte { bis: Some(i.a), ..Default::default() }),
        // Die Badtür fände in 50 cm Wand keinen Platz.
        (wand, Teilwerte { bis: Some(i.a + richtung(&i) * 0.5), ..Default::default() }),
        (wand, Teilwerte { von: Some(Pt::new(f64::NAN, 0.)), ..Default::default() }),
    ];
    for (teil, werte) in faelle {
        assert!(Auftrag::TeilAendern { typ: 1, teil, werte }.ausfuehren(&mut p).is_err());
        assert_eq!(stand(&p), vorher);
    }
}

/// Der KI-Agent ändert Wand und Möbel mit demselben Auftrag wie das Fenster.
#[test]
fn der_agent_aendert_wand_und_moebel_am_typ() {
    let mut p = eingerichtet(0);
    anlegen().ausfuehren(&mut p).unwrap();
    let tisch = teil(&p, |t| matches!(t, Teil::Moebel(_)));
    let text = json!({"auftrag": "teil_aendern", "typ": 1, "teil": tisch, "werte": {"ort": {"x": 1.2, "y": 5.}, "winkel": 90.}});
    let a = Auftrag::aus_json(&text.to_string()).unwrap();
    a.ausfuehren(&mut p).unwrap();
    assert!((moebel_x(&p)[0] - 5.2).abs() < 1e-9);
    let auszug = (fachauftrag::FACHAUFTRAG.auszug)(&p).unwrap();
    assert!(auszug["wandtypen"].to_string().contains("Innenwand 20"));
}
