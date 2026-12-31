//! KOD-05 · Sollwerte stehen in `Test/KOD-05/Kollisionen.md` und sind vor dem
//! ersten Lauf von Hand gerechnet.
use super::{
    beispiel::{ausnahme, filterzugang, projekt, quelle, stuetze, vorgaben, Fall},
    *,
};
use crate::{
    agent::fachauftraege::probe::{ablauf, operation, Fall as Agentenfall},
    kern::{Item, Kind},
    netze::gesamt::{beispielstrecke, groesse},
    referenzgebaeude::{alle, bauen, geschoss as gehe_zu},
};
use eframe::egui::Context;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Duration};

fn alles(p: &Plan) -> Ergebnis {
    pruefen(&p.doc, &p.book, Umfang::Alles, &AtomicBool::new(false)).unwrap()
}
/// Prüffall ohne Vorgaben.
fn roh() -> (Box<Plan>, Fall) {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (d, b, f) = projekt();
    p.load_project(d, b, "Technikraum");
    p.entry.open = false;
    p.konto.ohne_ki();
    (p, f)
}
fn mit_vorgaben() -> (Box<Plan>, Fall) {
    let (mut p, f) = roh();
    for v in vorgaben(f) {
        v.ausfuehren(&mut p).unwrap();
    }
    (p, f)
}
fn wand_schluessel(p: &Plan, id: u32) -> String {
    p.book.identity.key(&format!("item/{id}"))
}
fn finde<'a>(e: &'a Ergebnis, schluessel: &str) -> &'a Befund {
    let b = e.befunde.iter().find(|b| b.schluessel == schluessel);
    b.unwrap_or_else(|| panic!("{schluessel}: {:#?}", e.befunde))
}
fn durch_die_wand(p: &Plan, f: Fall) -> String {
    format!("ueberschneidung/{}/{}", f.kanal, wand_schluessel(p, 1))
}
fn neben_der_wand(p: &Plan, f: Fall) -> String {
    format!("abstand/{}/{}", f.kabel, wand_schluessel(p, 2))
}
const VOR_DEM_FILTER: &str = "wartung/1/stuetze/1";

/// Kanal in der Wand, verstellter Filter und knapper Abstand sind drei Arten.
#[test]
fn je_befundart_ein_handgerechneter_fall() {
    let (p, f) = mit_vorgaben();
    let e = alles(&p);
    assert_eq!(e.befunde.len(), 3, "{:#?}", e.befunde);
    assert_eq!(Art::ALLE.map(|a| e.zahl(a)), [1, 1, 1]);
    assert_eq!((e.strecken, e.bereiche, e.offen()), (2, 1, 3));

    // Der Kanal kreuzt die Wandachse bei X 2,00 und Y 0,00 in 2,40 m Höhe.
    let b = finde(&e, &durch_die_wand(&p, f));
    assert_eq!(b.art, Art::Ueberschneidung);
    assert!(b.p.dist(Pt::new(2., 0.)) < 1e-6 && (b.z - 2.4).abs() < 1e-6, "{b:?}");
    assert!(b.abstand.is_none());

    // Der Bereich reicht von X 2,40 bis 3,30 und Y 1,60 bis 2,40. Die Stütze
    // steht in X 2,85 bis 3,15 und Y 2,05 bis 2,35.
    let b = finde(&e, VOR_DEM_FILTER);
    assert_eq!(b.art, Art::Wartung);
    assert!(b.titel.starts_with("WB-01 Filter Zuluft · Stütze S-01"), "{}", b.titel);
    assert_eq!(b.text, "Zugang verstellt: Filter wechseln.");

    // 4,00 − 0,12 − 3,80 − 0,03 = 0,05 m.
    let b = finde(&e, &neben_der_wand(&p, f));
    assert_eq!(b.art, Art::Abstand);
    let [ist, soll] = b.abstand.unwrap();
    assert!((ist - 50.).abs() < 0.01 && soll == 100., "{ist} {soll}");
    assert!(b.text.starts_with("Abstand 50 mm, gefordert 100 mm."), "{}", b.text);
}

#[test]
fn raum_des_wartungsbereichs() {
    let (p, f) = mit_vorgaben();
    let w = filterzugang(f.filter);
    let (ix, q) = raum(&w, &p.book).unwrap();
    assert_eq!(ix, 0);
    let soll = [(2.4, 1.6), (3.3, 1.6), (3.3, 2.4), (2.4, 2.4)];
    for (x, y) in soll {
        assert!(q.ecken().iter().any(|e| e.dist(Pt::new(x, y)) < 1e-9), "{x} {y}: {q:?}");
    }
    // 90 Grad zeigt im Plan nach unten, also zu größerem Y.
    let (_, q) = raum(&Wartungsbereich { richtung: 90., ..w }, &p.book).unwrap();
    assert!(q.a.dist(Pt::new(2., 2.4)) < 1e-9 && q.b.dist(Pt::new(2., 3.3)) < 1e-9, "{q:?}");
}

/// Ohne Vorgabe wird kein Abstand angenommen, auch nicht null.
#[test]
fn fehlende_vorgaben_bleiben_offen() {
    let (p, f) = roh();
    let e = alles(&p);
    assert_eq!(e.befunde.len(), 1, "{:#?}", e.befunde);
    finde(&e, &durch_die_wand(&p, f));
    for text in ["Mindestabstand Elektro zu Bauteilen ist nicht festgelegt", "Mindestabstand Zuluft zu Bauteilen", "kein Wartungsbereich"] {
        assert!(e.luecken.iter().any(|l| l.contains(text)), "{text}: {:?}", e.luecken);
    }
    let null = Vorgang::AbstandSetzen { netz: "power".into(), gegen: Gegen::Bauteil, mm: 0., quelle: quelle("X") };
    assert!(null.anwenden(&p.doc, &p.book).is_err());
    let leer = Quelle::default();
    let ohne_quelle = Vorgang::AbstandSetzen { netz: "power".into(), gegen: Gegen::Bauteil, mm: 100., quelle: leer };
    assert!(ohne_quelle.anwenden(&p.doc, &p.book).unwrap_err().contains("Quelle"));
}

/// 2,40 − 2,00 − 0,125 − 0,03 = 0,245 m. Es gilt die größere Vorgabe.
#[test]
fn abstand_zwischen_zwei_leitungen() {
    let (mut p, f) = roh();
    let mut b = p.book.clone();
    let [_, _, zweites] =
        beispielstrecke(&mut b, "power", 2, 0, [Pt::new(2.4, -2.), Pt::new(2.4, -0.5)], 2.4, [60., 40.]).unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let setzen = |p: &mut Plan, netz: &str, mm: f64| {
        Vorgang::AbstandSetzen { netz: netz.into(), gegen: Gegen::Leitung, mm, quelle: quelle("Vorgabe") }.ausfuehren(p).unwrap()
    };
    setzen(&mut p, "supply", 200.);
    assert_eq!(alles(&p).zahl(Art::Abstand), 0);
    setzen(&mut p, "power", 300.);
    let e = alles(&p);
    assert_eq!(e.zahl(Art::Abstand), 1, "{:#?}", e.befunde);
    let [ist, soll] = finde(&e, &format!("abstand/{}/route/{zweites}", f.kanal)).abstand.unwrap();
    assert!((ist - 245.).abs() < 0.01 && soll == 300., "{ist} {soll}");
}

/// Die Ausnahme hält den Stand beider Seiten fest. Jede Änderung hebt sie
/// auf, die Rücknahme stellt sie wieder her.
#[test]
fn ausnahme_verfaellt_mit_jedem_beteiligten() {
    let (mut p, f) = mit_vorgaben();
    let kanal = durch_die_wand(&p, f);
    let kabel = neben_der_wand(&p, f);
    for k in [kanal.as_str(), VOR_DEM_FILTER, kabel.as_str()] {
        ausnahme(k.into()).ausfuehren(&mut p).unwrap();
        assert_eq!(finde(&alles(&p), k).zustand, Zustand::Ausnahme, "{k}");
    }
    assert_eq!(alles(&p).offen(), 0);
    assert_eq!(p.book.kollisionen.ausnahmen[&kabel].teile.len(), 3);

    type Aenderung = fn(&mut Doc, &mut Book, Fall);
    let faelle: [(&str, &str, Aenderung); 7] = [
        ("Wand des Kanals", &kanal, |d, _, _| d.items[0].b.x = 7.),
        ("Größe des Kanals", &kanal, |_, b, f| groesse(b, f.kanal, [300., 150.])),
        ("Stütze", VOR_DEM_FILTER, |_, b, _| {
            b.tragwerk.stuetzen.insert(1, stuetze(Pt::new(3.05, 2.2)));
        }),
        ("Wartungsbereich", VOR_DEM_FILTER, |_, b, _| b.kollisionen.bereiche.get_mut(&1).unwrap().tiefe = 1.),
        ("Wand des Kabels", &kabel, |d, _, _| d.items[1].height = 3.),
        ("Kabel", &kabel, |_, b, f| groesse(b, f.kabel, [80., 40.])),
        ("Vorgabe", &kabel, |_, b, _| b.kollisionen.abstaende[0].mm = 120.),
    ];
    for (name, schluessel, aendern) in faelle {
        let (mut d, mut b) = (p.doc.clone(), p.book.clone());
        aendern(&mut d, &mut b, f);
        p.try_commit_all(d, b, false).unwrap();
        let e = alles(&p);
        let Zustand::Verfallen(wer) = &finde(&e, schluessel).zustand else {
            panic!("{name}: {:?}", finde(&e, schluessel).zustand);
        };
        assert_eq!(wer.len(), 1, "{name}: {wer:?}");
        // Die übrigen Ausnahmen gelten weiter.
        assert_eq!(e.offen(), 1, "{name}: {:#?}", e.befunde);
        p.history(false);
        assert_eq!(alles(&p).offen(), 0, "{name}: Rücknahme");
    }
    // Nach erneuter Prüfung gilt der neue Stand.
    let mut d = p.doc.clone();
    d.items[0].b.x = 7.;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    ausnahme(kanal.clone()).ausfuehren(&mut p).unwrap();
    assert_eq!(finde(&alles(&p), &kanal).zustand, Zustand::Ausnahme);
}

#[test]
fn ausnahme_braucht_befund_begruendung_und_beleg() {
    let (mut p, f) = mit_vorgaben();
    let k = durch_die_wand(&p, f);
    let e = ausnahme("ueberschneidung/999/x".into()).anwenden(&p.doc, &p.book).unwrap_err();
    assert!(e.contains("nicht mehr"), "{e}");
    assert!(ausnahme("unsinn".into()).anwenden(&p.doc, &p.book).is_err());
    let mit = |begruendung: &str, beleg: Quelle, person: &str, datum: &str| {
        let (begruendung, person, datum) = (begruendung.into(), person.into(), datum.into());
        Vorgang::AusnahmeEintragen { befund: k.clone(), begruendung, beleg, person, datum }
    };
    let gut = || quelle("Protokoll");
    for (v, fehlt) in [
        (mit(" ", gut(), "A", "2026-12-29"), "Begründung"),
        (mit("Abgestimmt", Quelle::default(), "A", "2026-12-29"), "Beleg"),
        (mit("Abgestimmt", gut(), "", "2026-12-29"), "Person"),
        (mit("Abgestimmt", gut(), "A", "29.12.2026"), "Datum"),
    ] {
        let e = v.anwenden(&p.doc, &p.book).unwrap_err();
        assert!(e.contains(fehlt), "{fehlt}: {e}");
    }

    // Verschwindet der Befund, bleibt die Ausnahme als erledigt sichtbar.
    ausnahme(k.clone()).ausfuehren(&mut p).unwrap();
    let mut d = p.doc.clone();
    d.items.retain(|i| i.id != 1);
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    assert_eq!(alles(&p).erledigt, [k.clone()]);
    Vorgang::AusnahmeEntfernen { befund: k }.ausfuehren(&mut p).unwrap();
    assert!(alles(&p).erledigt.is_empty());
}

#[test]
fn ein_ruecknahmeschritt_je_vorgang_und_feste_nummern() {
    let (mut p, f) = roh();
    let [abstand, bereich] = vorgaben(f);
    for v in [abstand.clone(), bereich.clone()] {
        let (vorher, schritte) = (p.book.clone(), p.back.len());
        v.ausfuehren(&mut p).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        let nachher = p.book.clone();
        p.history(false);
        assert!(p.book.kollisionen == vorher.kollisionen);
        p.history(true);
        assert!(p.book.kollisionen == nachher.kollisionen);
    }
    assert!(abstand.anwenden(&p.doc, &p.book).unwrap_err().contains("unverändert"));

    // Mit dem Bereich gehen seine Ausnahmen, seine Nummer kommt nicht wieder.
    ausnahme(VOR_DEM_FILTER.into()).ausfuehren(&mut p).unwrap();
    Vorgang::BereichEntfernen { bereich: 1 }.ausfuehren(&mut p).unwrap();
    assert!(p.book.kollisionen.ausnahmen.is_empty());
    bereich.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.kollisionen.bereiche.keys().collect::<Vec<_>>(), [&2]);
}

/// Der Bereich folgt seinem Anschluss. Fehlt dieser, ist er offen.
#[test]
fn bereich_ohne_anschluss_ist_nicht_geprueft() {
    let (mut p, _) = mit_vorgaben();
    let mut b = p.book.clone();
    b.network = Default::default();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let e = alles(&p);
    assert!(e.befunde.is_empty(), "{:#?}", e.befunde);
    assert!(e.luecken.iter().any(|l| l.contains("Nicht geprüft. Filter Zuluft")), "{:?}", e.luecken);
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    use crate::detail::{decode, encode};
    let leer = encode(&Doc::default(), &Book::default());
    assert!(!leer.contains("kollisionen"), "Ohne Angaben steht das Feld nicht in der Datei");
    assert!(decode(leer.as_bytes()).unwrap().1.kollisionen.leer());

    let (mut p, f) = mit_vorgaben();
    ausnahme(durch_die_wand(&p, f)).ausfuehren(&mut p).unwrap();
    let text = encode(&p.doc, &p.book);
    let (d, b) = decode(text.as_bytes()).unwrap();
    assert_eq!(b.kollisionen, p.book.kollisionen);
    let e = pruefen(&d, &b, Umfang::Alles, &AtomicBool::new(false)).unwrap();
    // Auch nach dem Öffnen gilt die Ausnahme, die Zahlen sind unverändert.
    assert_eq!(e, alles(&p));
    assert_eq!(e.offen(), 2);

    let mut kaputt = p.book.clone();
    kaputt.kollisionen.abstaende[0].mm = -1.;
    assert!(decode(encode(&p.doc, &kaputt).as_bytes()).is_err());
}

#[test]
fn die_pruefung_laeuft_im_hintergrund() {
    let (mut p, f) = mit_vorgaben();
    let c = Context::default();
    let schritte = p.back.len();
    p.kollision_takt(&c);
    let r = p.modellrevision();
    assert!(p.kollision.dienst.aktuell(r).is_none(), "Der Takt wartet nicht auf das Ergebnis");
    p.kollision_abwarten(Duration::from_secs(30));
    p.kollision_takt(&c);
    assert_eq!(p.kollision.dienst.aktuell(r), Some(&alles(&p)));

    // Eine Änderung macht das Ergebnis sofort alt. Der Verfall wird gemeldet.
    ausnahme(durch_die_wand(&p, f)).ausfuehren(&mut p).unwrap();
    assert!(p.kollision.dienst.aktuell(p.modellrevision()).is_none());
    p.kollision_abwarten(Duration::from_secs(30));
    p.kollision_takt(&c);
    let mut d = p.doc.clone();
    d.items[0].b.x = 7.;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    p.notice = None;
    p.kollision_abwarten(Duration::from_secs(30));
    p.kollision_takt(&c);
    assert!(p.notice.is_some(), "Der Verfall steht in einer Meldung");
    assert_eq!(p.back.len(), schritte + 2);

    // Der Abbruch gilt vor dem ersten Bauteil.
    assert!(pruefen(&p.doc, &p.book, Umfang::Alles, &AtomicBool::new(true)).is_none());
}

#[test]
fn agent_nutzt_dieselben_operationen() {
    fn merkmal(p: &Plan) -> Pruefangaben {
        p.book.kollisionen.clone()
    }
    let q = json!({"titel": "Synthetische Vorgabe", "stand": "2026-12-29"});
    let abstand = |netz: &str| json!({"vorgang": "abstand_setzen", "netz": netz, "gegen": "leitung", "mm": 80.0, "quelle": q});
    let (mut p, f) = mit_vorgaben();
    let fall = Agentenfall { fach: &FACHAUFTRAG, gut: abstand("supply"), unbekannt: abstand("unbekannt"), stand: merkmal };
    let v = ablauf(&mut p, &fall);
    assert_eq!(v.betroffen, ["Mindestabstand Zuluft zu anderen Leitungen"]);

    let ausnahme = |person: &str| {
        json!({"vorgang": "ausnahme_eintragen", "befund": durch_die_wand(&p, f), "begruendung": "Abgestimmt",
            "beleg": q, "person": person, "datum": "2026-12-29"})
    };
    let (gut, ohne) = (ausnahme("Prüfperson A"), ausnahme(""));
    let v = operation(&mut p, &FACHAUFTRAG, &gut, Some((ohne, "prüfenden Person")), merkmal);
    assert_eq!(v.betroffen.len(), 2, "{v:#?}");
    assert!(v.unsicher.iter().any(|t| t.contains("verfällt")));

    // Reine Auskunft, erst nach der Prüfung und ohne Übernahme.
    let frage = json!({"vorgang": "befunde"}).to_string();
    p.kollision_abwarten(Duration::from_secs(30));
    let v = (FACHAUFTRAG.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft && v.betroffen.len() == 3, "{v:#?}");
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &frage).is_err());
    // Namen prüfender Personen verlassen den Rechner nicht.
    beispiel::ausnahme(durch_die_wand(&p, f)).ausfuehren(&mut p).unwrap();
    assert!(!(FACHAUFTRAG.auszug)(&p).unwrap().to_string().contains("Prüfperson"));
}

/// Referenzhotel mit synthetischem Netz: Kanal durch beide Flurwände im
/// Erdgeschoss, Kabel vor der Flurwand und Wartungsbereich im Flur.
#[test]
fn referenzhotel() {
    let mut p = bauen(&crate::referenzhotel::GEBAEUDE).unwrap();
    gehe_zu(&mut p, 0).unwrap();
    let flur = |y: f64| (Pt::new(0., y), Pt::new(36., y));
    let eg = alle(&p, &[flur(6.), flur(8.)]).unwrap().into_iter().map(|id| wand_schluessel(&p, id)).collect::<Vec<_>>();
    gehe_zu(&mut p, 1).unwrap();
    let wand_og1 = alle(&p, &[flur(6.)]).unwrap()[0];
    let og1 = wand_schluessel(&p, wand_og1);
    gehe_zu(&mut p, 2).unwrap();
    let og2 = wand_schluessel(&p, alle(&p, &[flur(6.)]).unwrap()[0]);

    let mut b = p.book.clone();
    let x = 13.;
    let [_, _, kanal] =
        beispielstrecke(&mut b, "supply", 1, 0, [Pt::new(x, 5.), Pt::new(x, 9.)], 2.8, [250., 150.]).unwrap();
    // Wandfläche bei 6,10. Kabelachse 6,18, halbe Breite 0,03: 50 mm.
    let [_, _, kabel] =
        beispielstrecke(&mut b, "power", 1, 1, [Pt::new(12., 6.18), Pt::new(14., 6.18)], 2.5, [60., 40.]).unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let [abstand, _] = vorgaben(Fall { kanal, filter: 0, kabel });
    abstand.ausfuehren(&mut p).unwrap();
    // Y 6,00 bis 6,80 reicht 100 mm in die Flurwand.
    let geschoss = p.book.identity.key("storey/2");
    let ort = Ort::Frei { geschoss, p: Pt::new(12., 6.4) };
    let angabe = Wartungsbereich { ort, versatz: 0., ..filterzugang(0) };
    Vorgang::BereichSetzen { bereich: None, angabe }.ausfuehren(&mut p).unwrap();

    let e = alles(&p);
    let mut soll = vec![
        format!("ueberschneidung/{kanal}/{}", eg[0]),
        format!("ueberschneidung/{kanal}/{}", eg[1]),
        format!("abstand/{kabel}/{og1}"),
        format!("wartung/1/{og2}"),
    ];
    let mut ist: Vec<String> = e.befunde.iter().map(|b| b.schluessel.clone()).collect();
    soll.sort();
    ist.sort();
    assert_eq!(ist, soll, "{:#?}", e.befunde);
    let [mm, _] = finde(&e, &soll[0]).abstand.unwrap();
    assert!((mm - 50.).abs() < 0.01, "{mm}");

    // Das Hotel hat eigene Grundrisswände am Aufzug (Schachtwand 0).
    // Die lichte Fläche des Aufzugs bleibt geschützt, die Installation frei.
    for (ort, aufzug) in [(Pt::new(16., 4.9), true), (Pt::new(15.6, 0.6), false)] {
        let mut probe = p.book.clone();
        let [_, _, id] = crate::netze::gesamt::beispielsteig(&mut probe, "supply", ort, 1, 1., [100., 100.]).unwrap();
        let e = pruefen(&p.doc, &probe, Umfang::Strecke(id), &AtomicBool::new(false)).unwrap();
        let platte = probe.identity.key("slab/2");
        assert!(!e.befunde.iter().any(|f| f.teile[1].0 == platte));
        assert_eq!(e.befunde.iter().filter(|f| f.teile[1].0.starts_with("schacht/")).count(), usize::from(aufzug));
    }

    // Das gezeigte Geschoss ändert nichts.
    gehe_zu(&mut p, 0).unwrap();
    assert_eq!(alles(&p), e);

    // Eine Änderung im 1. Obergeschoss hebt nur die Ausnahme dort auf.
    for k in &soll {
        ausnahme(k.clone()).ausfuehren(&mut p).unwrap();
    }
    assert_eq!(alles(&p).offen(), 0);
    gehe_zu(&mut p, 1).unwrap();
    let mut d = p.doc.clone();
    let host = d.items.iter().position(|i: &Item| i.kind.is_opening() && i.host == wand_og1).expect("Zimmertür");
    d.items[host].height -= 0.01;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    gehe_zu(&mut p, 3).unwrap();
    let e = alles(&p);
    let offen: Vec<&str> = e.befunde.iter().filter(|b| b.zustand.offen()).map(|b| b.schluessel.as_str()).collect();
    assert_eq!(offen, [soll[0].as_str()]);
}

/// Eine Tür in der Wand hebt die Überschneidung nicht auf. Ob der Kanal durch
/// die Öffnung darf, entscheidet eine Ausnahme oder später KOD-06.
#[test]
fn oeffnung_in_der_wand_bleibt_ein_befund() {
    let (mut p, f) = roh();
    let mut d = p.doc.clone();
    d.items.push(Item {
        id: 3,
        kind: Kind::Window,
        host: 1,
        a: Pt::new(1.5, 0.),
        b: Pt::new(2.5, 0.),
        thick: 0.24,
        sill: 2.1,
        height: 0.6,
        ..Item::default()
    });
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    let e = alles(&p);
    assert!(finde(&e, &durch_die_wand(&p, f)).titel.contains('3'), "{:#?}", e.befunde);
}

/// Wand außen bei y = 6,80 m. Kabel bis 6,75 m, also 50 mm frei.
/// Nur die geführte Öffnung ändern, die Schachtangabe bleibt gleich.
#[test]
fn schachtbezug_abstand_wartung_und_ruecknahme() {
    use crate::fensterprobe::erschliessungsbild as haus;
    let (d, b) = haus::modell();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d,b,"Aufzug");
    p.entry.open = false;
    p.konto.ohne_ki();
    haus::auftrag(&haus::aufzug()).ausfuehren(&mut p).unwrap();
    let mut b = p.book.clone();
    let [_,_,kabel] = beispielstrecke(&mut b,"power",1,2,
        [Pt::new(9.4,6.70),Pt::new(10.,6.70)],1.,[100.,100.]).unwrap();
    p.try_commit_all(p.doc.clone(),b,false).unwrap();
    let [abstand,_] = vorgaben(Fall { kanal: 0, filter: 0, kabel });
    abstand.ausfuehren(&mut p).unwrap();
    let ort = Ort::Frei { geschoss: p.book.identity.key("storey/1"), p: Pt::new(9.4,7.9) };
    let angabe = Wartungsbereich { ort, versatz: 0., ..filterzugang(0) };
    Vorgang::BereichSetzen { bereich: None, angabe }.ausfuehren(&mut p).unwrap();
    let key = format!("abstand/{kabel}/schacht/1");
    let e = alles(&p);
    let f = finde(&e,&key);
    assert_eq!(f.ix,2);
    let [ist,soll] = f.abstand.unwrap();
    assert!((ist-50.).abs()<0.01 && soll==100.);
    assert_eq!(finde(&e,"wartung/1/schacht/1").ix,1);
    ausnahme(key.clone()).ausfuehren(&mut p).unwrap();
    let gueltig = alles(&p);
    assert_eq!(finde(&gueltig,&key).zustand,Zustand::Ausnahme);
    let mut b = p.book.clone();
    let id = b.erschliessung.schaechte[&1].bereich;
    b.teilebenen.bereiche.get_mut(&id).unwrap().kontur[0].x += 0.01;
    p.try_commit_all(p.doc.clone(),b,false).unwrap();
    let neu = alles(&p);
    assert!(matches!(finde(&neu,&key).zustand,Zustand::Verfallen(_)));
    assert!(neu.luecken.len()>gueltig.luecken.len());
    let (d,b) = crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes()).unwrap();
    assert_eq!(pruefen(&d,&b,Umfang::Alles,&AtomicBool::new(false)).unwrap(),neu);
    p.history(false);
    assert_eq!(alles(&p),gueltig);
    assert!(pruefen(&p.doc,&p.book,Umfang::Alles,&AtomicBool::new(true)).is_none());
}

/// Kabelkanal 100 × 100 mm in der Mitte des Vorplatzes. Bei 2,249 m
/// Achshöhe ragt er 1 mm hinein. Bei 2,250 m berührt er nur die Grenze.
/// Der freizuhaltende Bereich enthält das Schutzmaß schon.
#[test]
fn vorplatz_an_den_halten_ohne_zweite_zugabe() {
    use crate::fensterprobe::erschliessungsbild as haus;
    let (d, b) = haus::modell();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d, b, "Vorplatz");
    p.entry.open = false;
    p.konto.ohne_ki();
    let mut lift = haus::aufzug();
    lift["angabe"]["aufzug"]["halte"] = json!([0,2,3]);
    lift["angabe"]["aufzug"]["vorplatzhoehe"] = json!({
        "hoehe": 2.2, "quelle": "Vorgabe zur Vorplatzhöhe", "stand": "Revision A"
    });
    haus::auftrag(&lift).ausfuehren(&mut p).unwrap();
    let [abstand, _] = vorgaben(Fall { kanal: 0, filter: 0, kabel: 0 });
    abstand.ausfuehren(&mut p).unwrap();
    for (ix, z, treffer) in [(0, 1.8, true), (1, 1.8, false), (2, 2.249, true),
                              (2, 2.250, false), (2, 2.260, false), (3, 1.8, true)] {
        let mut b = p.book.clone();
        let [_,_,kabel] = beispielstrecke(&mut b,"power",1,ix,
            [Pt::new(9.4,9.6),Pt::new(10.,9.6)],z,[100.,100.]).unwrap();
        let e = pruefen(&p.doc, &b, Umfang::Alles, &AtomicBool::new(false)).unwrap();
        let bericht = e.bericht(&b);
        assert!(bericht.contains("Vorgabe zur Vorplatzhöhe · Revision A"), "{bericht}");
        assert!(!e.luecken.iter().any(|t| t.contains("nur die Grundfläche")), "{bericht}");
        let k = format!("/{kabel}/schacht/1");
        let funde: Vec<_> = e.befunde.iter().filter(|f| f.schluessel.ends_with(&k)).collect();
        assert_eq!(funde.len(), usize::from(treffer), "Halt {ix}, z {z}, {bericht}");
        if let Some(f) = funde.first() {
            assert_eq!(f.ix, ix);
            assert_eq!(f.art, Art::Ueberschneidung);
            assert!(f.titel.contains("Vorplatz freihalten") && !f.titel.contains("Revision A"));
            assert!(f.abstand.is_none());
        }
    }
}
