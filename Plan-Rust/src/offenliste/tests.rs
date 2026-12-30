//! KI-16 · Abnahme mit den Sollwerten aus `Test/KI-16/Handrechnung.md`.
use super::rechnen::{pruefung, Speicher};
use super::*;
use crate::app::Plan;
use crate::kern::{Item, Kind};
use crate::planbuch::{auftrag::Auftrag as Blattauftrag, offenliste::pruefstand};
use crate::raumdaten::auftrag::{Angabe as Raumangabe, Auftrag as Raumauftrag, Bezug};
use crate::{referenzgebaeude as rg, referenzhotel, referenzwohnhaus};
use eframe::egui::{vec2, Context, Pos2, RawInput, Rect, Shape, Vec2};
use std::time::{Duration, Instant};

fn wand(id: u32, a: [f64; 2], b: [f64; 2]) -> Item {
    Item { id, kind: Kind::Wall, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), thick: 0.36, ..Default::default() }
}
fn offen(id: u32, kind: Kind, host: u32, a: [f64; 2], b: [f64; 2]) -> Item {
    let (height, sill) = if kind == Kind::Window { (1.26, 0.875) } else { (2.1, 0.) };
    Item { id, kind, host, height, sill, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), ..Default::default() }
}
/// Vier Außenwände, zwei Fenster, eine Haustür und sonst nichts.
fn rohhaus() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.doc = Doc {
        items: vec![
            wand(1, [0., 6.], [8.24, 6.]),
            wand(2, [8.24, 6.], [8.24, 0.]),
            wand(3, [8.24, 0.], [0., 0.]),
            wand(4, [0., 0.], [0., 6.]),
            offen(11, Kind::Window, 1, [1.135, 6.], [2.145, 6.]),
            offen(12, Kind::Window, 1, [4.885, 6.], [6.895, 6.]),
            offen(13, Kind::Door, 3, [3., 0.], [2., 0.]),
        ],
    };
    p.book = Book::default();
    p.book.meta.project = "Rohhaus KI-16".into();
    p.sheets = Default::default();
    p
}
fn modell(p: &Plan) -> Arc<Modellstand> {
    Arc::new(Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [0; 2] })
}
fn liste(p: &Plan) -> Liste {
    ableiten(&p.doc, &p.book)
}
type Schluessel = BTreeSet<String>;
/// Offene Einträge ohne Kosten. Deren Schlüssel nennt den Bauteiltyp, und der
/// wechselt mit dem Aufbau.
fn offene(l: &Liste) -> Schluessel {
    l.eintraege.iter().map(|e| e.schluessel.clone()).filter(|k| !k.starts_with("kosten/")).collect()
}
fn unterschied(vor: &Liste, nach: &Liste) -> (Vec<String>, Vec<String>) {
    let (a, b) = (offene(vor), offene(nach));
    (a.difference(&b).cloned().collect(), b.difference(&a).cloned().collect())
}

#[test]
fn rohhaus_zaehlt_wie_von_hand() {
    let p = rohhaus();
    let alle = pruefung::angaben(&modell(&p));
    let zahl = |passt: &dyn Fn(&str) -> bool| {
        let da: Vec<_> = alle.iter().filter(|(k, _)| passt(k)).collect();
        [da.len(), da.iter().filter(|(_, l)| **l == Lage::Erledigt).count()]
    };
    let anschluss = |k: &str| k.starts_with("oeffnung/") && (k.contains("/abdichtung/") || k.contains("/befestigung/"));
    let raum = |k: &str| k.starts_with("raum/") && ["/boden", "/wand", "/decke"].iter().any(|t| k.ends_with(t));
    let soll: [(&str, [usize; 2], &dyn Fn(&str) -> bool); 9] = [
        ("Wandaufbau", [4, 0], &|k| k.starts_with("wand/") && k.ends_with("/aufbau")),
        ("Tragfunktion", [4, 0], &|k| k.starts_with("tragfunktion/")),
        ("Raumname", [1, 0], &|k| k.starts_with("raum/") && k.ends_with("/name")),
        ("Maße", [3, 3], &|k| k.starts_with("oeffnung/") && k.ends_with("/masse")),
        ("Anschlüsse", [18, 0], &|k| anschluss(k) && !k.ends_with("/freigabe")),
        ("Freigaben", [6, 0], &|k| anschluss(k) && k.ends_with("/freigabe")),
        ("Aufbau am Raum", [3, 0], &raum),
        ("Plankopf", [4, 1], &|k| k.starts_with("projekt/")),
        ("Brandabschnitte", [1, 0], &|k| k == "brandschutz/abschnitte"),
    ];
    let ist: Vec<_> = soll.iter().map(|(n, _, f)| (*n, zahl(*f))).collect();
    assert_eq!(ist, soll.iter().map(|(n, z, _)| (*n, *z)).collect::<Vec<_>>());
    let l = liste(&p);
    assert_eq!(l.stand.gesamt.noetig, alle.len());
    assert_eq!(l.eintraege.len(), alle.values().filter(|l| **l != Lage::Erledigt).count());
    let e = l.finden("brandschutz/abschnitte").unwrap();
    assert!(!e.pruefbar && e.entscheidung == Some(Entscheidung::Brandschutz));
}

#[test]
fn eine_angabe_schliesst_genau_ihre_eintraege() {
    let mut p = rohhaus();
    let aufbau = |p: &Plan, id: u32| schluessel::wandaufbau(&p.book, id);
    let raeume = crate::raeume::im_projekt(&p.doc, &p.book, 0);
    let raum = crate::raumdaten::stamps(&p.book, 0, &raeume)[0].key.clone();
    let l0 = liste(&p);
    let leer: Vec<String> = Vec::new();
    // Auch die Sätze der Zeichner zu Wänden ohne Aufbau sind keine zweite Meldung.
    let doppelt: Vec<_> = l0.eintraege.iter().filter(|e| e.schluessel.contains("angabe/") && e.was.contains("ufbau") && e.was.contains("Wand")).collect();
    assert!(doppelt.is_empty(), "{doppelt:?}");

    // Anders als von Hand erwartet: Mit dem ersten Aufbau gibt es etwas für das
    // Blatt „Aufbauten“ zu zeichnen. Der Bericht nennt den Grund.
    let blatt: Vec<String> = ["anlegen", "freigabe"].iter().map(|t| format!("blatt/aufbauten/{t}")).collect();
    let start = p.book.clone();
    p.book.walls.insert(1, Default::default());
    let l1 = liste(&p);
    assert_eq!(unterschied(&l0, &l1), (vec![aufbau(&p, 1)], blatt));
    // Zurücknehmen stellt genau die vorige Liste her.
    let mit = std::mem::replace(&mut p.book, start);
    assert_eq!(liste(&p), l0);
    p.book = mit;

    for id in 2..=4 {
        p.book.walls.insert(id, Default::default());
    }
    let l2 = liste(&p);
    let mut soll: Vec<String> = (2..=4).map(|id| aufbau(&p, id)).collect();
    soll.push(schluessel::raum(&raum, "wand"));
    soll.sort();
    assert_eq!(unterschied(&l1, &l2), (soll, leer.clone()));

    let a = Raumangabe { name: Some("Wohnen".into()), ..Raumangabe::neu(0, Bezug::Punkt(raeume[0].mitte)) };
    let a = Raumauftrag::Benennen { raeume: vec![a] };
    p.book.rooms = a.anwenden(&p.doc, &p.book).unwrap().0;
    let l3 = liste(&p);
    assert_eq!(unterschied(&l2, &l3), (vec![schluessel::raum(&raum, "name")], leer.clone()));

    let kopf = Blattauftrag::Plankopf { bauherrschaft: Some("Familie Beispiel".into()), gezeichnet: None, hinweise: None };
    p.book = kopf.anwenden(&p.doc, &p.book).unwrap().0;
    let l4 = liste(&p);
    assert_eq!(unterschied(&l3, &l4), (vec!["projekt/bauherrschaft".into()], leer.clone()));

    p.book.analysis = crate::analyse::Settings::example();
    let l5 = liste(&p);
    assert_eq!(unterschied(&l4, &l5), (vec!["projekt/nordrichtung".into()], leer));
    assert!(l5.stand.gesamt.erledigt > l0.stand.gesamt.erledigt);
}

#[test]
fn schluessel_ueberstehen_neue_masse_und_blattnummern() {
    let mut p = rohhaus();
    let vor = offene(&liste(&p));
    p.doc.items[0].thick = 0.42;
    p.doc.items[4].height = 1.385;
    p.doc.items[4].b.x += 0.25;
    assert_eq!(offene(&liste(&p)), vor);
    p.book = Blattauftrag::Ausfuehrungssatz.anwenden(&p.doc, &p.book).unwrap().0;
    let vor = offene(&liste(&p));
    // Neue Fenstermaße ergeben kein zweites Blatt, nur eines zum Nachführen.
    p.doc.items[4].height = 1.26;
    let neu: Vec<String> = offene(&liste(&p)).difference(&vor).cloned().collect();
    assert!(!neu.is_empty() && neu.iter().all(|k| k.ends_with("/nachfuehren")), "{neu:?}");
    let satz = Blattauftrag::Ausfuehrungssatz.anwenden(&p.doc, &p.book).map(|x| x.1);
    println!("Plansatz nach neuen Fenstermaßen: {satz:?}");
    p.doc.items[4].height = 1.385;
    crate::planbuch::offenliste::umnummerieren(&mut p.book);
    assert_eq!(offene(&liste(&p)), vor);
}

/// Die Liste widerspricht der Prüfung vor der Ausgabe nicht.
fn abgleich(p: &Plan, wo: &str) -> usize {
    let l = liste(p);
    let mut gesperrt = 0;
    for (nr, punkte, veraltet) in pruefstand(&p.doc, &p.book) {
        let eintraege = l.eintraege.iter().filter(|e| e.sperrt_blatt.contains(&nr)).count();
        assert_eq!(eintraege > 0, punkte > 0 || veraltet, "{wo}: {nr} hat {punkte} Punkte, veraltet {veraltet}, {eintraege} Einträge");
        let a = l.stand.je_blatt[&nr];
        assert_eq!(a.prozent() == Some(100), eintraege == 0, "{wo}: {nr}");
        gesperrt += usize::from(eintraege > 0);
    }
    gesperrt
}
#[test]
fn liste_und_pruefung_vor_der_ausgabe_stimmen_ueberein() {
    let mut p = rohhaus();
    p.book = Blattauftrag::Ausfuehrungssatz.anwenden(&p.doc, &p.book).unwrap().0;
    assert!(abgleich(&p, "Satz am Rohhaus") > 0);
    for id in 1..=4 {
        p.book.walls.insert(id, Default::default());
    }
    abgleich(&p, "Aufbau ergänzt, Blätter alt");
    // Der Aufbau ist erledigt, dem Blatt fehlt nur noch das Nachführen.
    let l = liste(&p);
    assert!(l.finden(&schluessel::wandaufbau(&p.book, 1)).is_none());
    assert!(l.eintraege.iter().any(|e| e.schluessel.ends_with("/nachfuehren") && e.rolle == Rolle::Plaene));
    p.book = Blattauftrag::Nachfuehren { blaetter: Vec::new() }.anwenden(&p.doc, &p.book).unwrap().0;
    abgleich(&p, "nachgeführt");
    assert!(!liste(&p).eintraege.iter().any(|e| e.schluessel.ends_with("/nachfuehren")));
    p.doc.items[4].b.x += 0.25;
    abgleich(&p, "Fenster breiter");
    p.doc.items[4].height = 0.;
    abgleich(&p, "Fenster ohne Höhe");
}

#[test]
fn referenzwohnhaus_ist_weiter_als_das_rohhaus() {
    let _ = Plan::new(&Context::default());
    let mut p = rg::bauen(&referenzwohnhaus::GEBAEUDE).unwrap();
    let (l, roh) = (liste(&p), liste(&rohhaus()));
    let anteil = |l: &Liste| {
        let a = l.stand.je_rolle[&Rolle::Konstruktion];
        a.erledigt * 1000 / a.noetig
    };
    println!("Rohhaus {:?}\nWohnhaus {:?}", roh.stand.gesamt, l.stand);
    let aufbau: Vec<_> = l.eintraege.iter().filter(|e| e.schluessel.starts_with("wand/")).map(|e| &e.was).collect();
    assert!(aufbau.is_empty(), "{aufbau:?}");
    assert!(anteil(&l) > anteil(&roh), "{} statt über {}", anteil(&l), anteil(&roh));
    assert!(l.eintraege.iter().any(|e| e.schluessel.starts_with("tragfunktion/")));
    // Jede Außenöffnung hat ihre sechs Anschlüsse, Innentüren haben keine.
    let abbruch = Abbruch::default();
    let k = quellen::Kontext::neu(&p.doc, &p.book, &abbruch);
    let mut aussen = 0;
    for ix in 0..k.ebenen() {
        for o in k.plan(ix).items.iter().filter(|i| i.kind.is_opening()) {
            let vorn = format!("oeffnung/{}/", schluessel::bauteil(&p.book, o.id));
            let n = l.eintraege.iter().filter(|e| e.schluessel.starts_with(&vorn) && e.schluessel.ends_with("/freigabe")).count();
            let innen = p.book.walls.get(&o.host).is_some_and(|w| w.partition());
            assert_eq!(n, if innen { 0 } else { 2 }, "Öffnung {}", o.id);
            aussen += usize::from(!innen);
        }
    }
    assert!(aussen > 0);
    // Jeder Satz eines Zeichners hat einen eigenen Schlüssel, keiner zählt durch.
    let gezaehlt: Vec<_> = l.eintraege.iter().filter(|e| e.schluessel.contains('#')).map(|e| (&e.schluessel, &e.was)).collect();
    assert!(gezaehlt.is_empty(), "{gezaehlt:?}");
    ordnung_pruefen(&l);
    Blattauftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    abgleich(&p, "Wohnhaus mit Plansatz");
}

fn ordnung_pruefen(l: &Liste) {
    let platz: BTreeMap<&str, usize> = l.eintraege.iter().enumerate().map(|(i, e)| (e.schluessel.as_str(), i)).collect();
    assert_eq!(platz.len(), l.eintraege.len());
    for (i, e) in l.eintraege.iter().enumerate() {
        for k in &e.abhaengig_von {
            assert!(platz[k.as_str()] < i, "{} steht vor {k}", e.schluessel);
        }
    }
}
fn a(schluessel: &str, lage: Lage) -> Angabe {
    Angabe::neu(schluessel, Rolle::Konstruktion, Ziel::Projekt, schluessel, lage)
}
#[test]
fn gleiche_angaben_werden_ein_eintrag() {
    let l = Liste::aus(
        [a("x", Lage::Erledigt).auf("A"), a("x", Lage::NichtPruefbar).auf("B"), a("x", Lage::Offen).auf("C").auf("A")],
        Vec::new(),
    );
    assert_eq!(l.eintraege.len(), 1);
    assert_eq!(l.eintraege[0].sperrt_blatt, ["A", "B", "C"]);
    assert!(l.eintraege[0].pruefbar);
    assert_eq!(l.stand.gesamt, Anteil { erledigt: 0, noetig: 1 });
}
#[test]
fn anteil_zaehlt_nicht_pruefbares_nie_als_erledigt() {
    let l = Liste::aus([a("1", Lage::Erledigt), a("2", Lage::NichtPruefbar), a("3", Lage::Offen), a("4", Lage::Offen)], Vec::new());
    assert_eq!(l.stand.gesamt.prozent(), Some(25));
    assert_eq!(Anteil { erledigt: 199, noetig: 200 }.prozent(), Some(99));
    assert_eq!(Anteil::default().prozent(), None);
}
#[test]
fn ein_ring_verliert_genau_eine_abhaengigkeit() {
    let mit = |k: &str, b: &str| a(k, Lage::Offen).braucht([b.to_owned()]);
    let l = Liste::aus([mit("a", "b"), mit("b", "c"), mit("c", "a"), mit("d", "a"), mit("e", "e"), mit("f", "fehlt")], Vec::new());
    assert_eq!(l.eintraege.len(), 6);
    let im_ring = l.eintraege.iter().filter(|e| ["a", "b", "c"].contains(&e.schluessel.as_str()));
    assert_eq!(im_ring.map(|e| e.abhaengig_von.len()).sum::<usize>(), 2);
    assert_eq!(l.finden("d").unwrap().abhaengig_von, ["a"]);
    assert!(l.finden("e").unwrap().abhaengig_von.is_empty() && l.finden("f").unwrap().abhaengig_von.is_empty());
    ordnung_pruefen(&l);
}

#[test]
fn nach_jedem_schritt_gleich_wie_von_vorn() {
    let mut p = rg::leer(referenzwohnhaus::NAME);
    let mut s = Speicher::default();
    let g = &referenzwohnhaus::GEBAEUDE;
    let mut pruefen = |p: &Plan, wo: &str| {
        let ist = s.liste(&modell(p), &Abbruch::default()).unwrap();
        let soll = liste(p);
        assert_eq!(unterschied(&soll, &ist), Default::default(), "{wo}");
        assert!(ist == soll, "{wo}");
    };
    for x in g.neubau.iter().chain(g.umbau) {
        (x.tun)(&mut p).unwrap();
        pruefen(&p, x.titel);
    }
    // Einzelne Schritte zurück und wieder vor.
    for (redo, n) in [(false, 5), (true, 3)] {
        for i in 0..n {
            assert!(p.apply_step(redo).unwrap());
            pruefen(&p, &format!("Verlauf {redo} {i}"));
        }
    }
}

#[test]
fn nur_betroffenes_rechnet_neu() {
    let _ = Plan::new(&Context::default());
    let p = rg::bauen(&referenzwohnhaus::GEBAEUDE).unwrap();
    let vor = modell(&p);
    let mut b = p.book.clone();
    let (&id, _) = b.walls.iter().next().unwrap();
    b.walls.get_mut(&id).unwrap().insulation += 20.;
    let nach = |book: Book| Arc::new(Modellstand { doc: p.doc.clone(), book, revision: [1; 2] });
    let r = pruefung::betroffen(&vor, &nach(b));
    assert_eq!(r.get("Wandaufbauten"), Some(&1), "{r:?}");
    assert_eq!(r.get("Raumbuch"), Some(&1), "{r:?}");
    // Eine Angabe zum Anschluss betrifft weder Wände noch Räume.
    assert!(pruefung::betroffen(&vor, &nach(p.book.clone())).is_empty());
    let mut b = p.book.clone();
    b.meta.author = "Mara Beispiel".into();
    assert!(pruefung::betroffen(&vor, &nach(b)).is_empty());
}

#[test]
fn abgebrochener_lauf_verliert_nichts() {
    let mut p = rohhaus();
    let mut s = Speicher::default();
    let halt = Abbruch::default();
    halt.setzen();
    assert!(s.liste(&modell(&p), &halt).is_none());
    assert_eq!(s.liste(&modell(&p), &Abbruch::default()).unwrap(), liste(&p));
    p.book.walls.insert(1, Default::default());
    assert!(s.liste(&modell(&p), &halt).is_none());
    p.book.walls.insert(2, Default::default());
    assert_eq!(s.liste(&modell(&p), &Abbruch::default()).unwrap(), liste(&p));
}

#[test]
fn dienst_rechnet_nur_auf_wunsch_und_die_ansicht_springt() {
    let mut p = rohhaus();
    let c = Context::default();
    // Der Programmstart richtet Schriften und Stil des Fensters ein.
    drop(Box::new(Plan::new(&c)));
    let warten = |p: &mut Plan| {
        let ende = Instant::now() + Duration::from_secs(120);
        while p.offenliste.liste(p.modellrevision()).is_none() && Instant::now() < ende {
            p.offenliste_takt(None);
            std::thread::sleep(Duration::from_millis(5));
        }
        p.offenliste.liste(p.modellrevision()).cloned()
    };
    p.offenliste_takt(None);
    std::thread::sleep(Duration::from_millis(50));
    p.offenliste_takt(None);
    assert!(p.offenliste.letzte().is_none());
    p.offenliste_oeffnen();
    let l = warten(&mut p).expect("Liste");
    assert_eq!(l, liste(&p));
    // Die Ansicht nennt in jedem Fenster Anteil, Rollen und Einträge.
    let titel = format!("{} % bis zum Werkplan", l.stand.gesamt.prozent().unwrap());
    for groesse in [vec2(1440., 900.), vec2(900., 640.)] {
        let t = texte(&mut p, &c, groesse);
        for soll in ["Offenliste", titel.as_str(), "Tragwerk", "Zeigen", "Wand 01: Aufbau festlegen."] {
            assert!(t.iter().any(|t| t.contains(soll)), "{groesse:?}: „{soll}“ fehlt in {t:?}");
        }
    }
    p.offenliste.auswahl = fenster::Auswahl { rolle: Some(Rolle::Tragwerk), entscheidung: true, blatt: None };
    let t = texte(&mut p, &c, vec2(1440., 900.));
    assert!(!t.iter().any(|t| t.contains("Aufbau festlegen.")) && t.iter().any(|t| t.contains("Standsicherheit")), "{t:?}");
    let e = l.finden(&schluessel::wandaufbau(&p.book, 2)).unwrap();
    p.offenliste_zeigen(e).unwrap();
    assert!(p.sel == Some(2) && !p.offenliste.open);
    p.offenliste.beobachten(true);
    p.offenliste.zuruecksetzen();
    assert!(p.offenliste.letzte().is_none());
    assert!(warten(&mut p).is_some());
}
fn texte(p: &mut Plan, c: &Context, groesse: Vec2) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..6 {
        let ein = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse)), focused: true, ..Default::default() };
        out = c.run(ein, |c| p.ui(c)).shapes;
    }
    let text = |s: eframe::egui::epaint::ClippedShape| match s.shape {
        Shape::Text(t) => Some(t.galley.text().to_owned()),
        _ => None,
    };
    out.into_iter().filter_map(text).collect()
}

/// Zeiten für den Bericht: `messung_wohnhaus_und_hotel --ignored --nocapture`.
#[test]
#[ignore = "Messlauf"]
fn messung_wohnhaus_und_hotel() {
    let _ = Plan::new(&Context::default());
    for (name, g) in [("Wohnhaus", &referenzwohnhaus::GEBAEUDE), ("Hotel", &referenzhotel::GEBAEUDE)] {
        let mut p = rg::bauen(g).unwrap();
        for satz in ["ohne Plansatz", "mit Plansatz"] {
            if satz == "mit Plansatz" {
                Blattauftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
            }
            let mut s = Speicher::default();
            let mut messen = |p: &Plan, was: &str| {
                let kopie = Instant::now();
                let (m, halt) = (modell(p), Abbruch::default());
                let kopie = kopie.elapsed();
                let t = Instant::now();
                s.modellteil(&m, &halt).unwrap();
                let teil = t.elapsed();
                let l = s.mit_blaettern(&m, &halt).unwrap();
                let (neu, gleich) = s.blattzahl();
                println!(
                    "MESSUNG {name} {satz} · {was}: Kopie {:.1} ms, Modell {:.0} ms ({} neu, {} gleich), gesamt {:.0} ms ({neu} Blätter neu, {gleich} gleich), {} Einträge, {:?}",
                    kopie.as_secs_f64() * 1e3, teil.as_secs_f64() * 1e3, s.neu, s.gleich, t.elapsed().as_secs_f64() * 1e3, l.eintraege.len(), l.stand.gesamt
                );
            };
            messen(&p, "von vorn");
            messen(&p, "ohne Änderung");
            let book = p.book.clone();
            let (&id, _) = book.walls.iter().next().unwrap();
            p.book.walls.get_mut(&id).unwrap().insulation += 20.;
            messen(&p, "ein Wandaufbau");
            p.book = book.clone();
            p.book.meta.author = "Mara Beispiel".into();
            messen(&p, "Plankopf");
            p.book = book;
        }
        let l = liste(&p);
        println!("STAND {name}: {:?}", l.stand.je_rolle);
        let mut arten: BTreeMap<String, usize> = BTreeMap::new();
        for e in &l.eintraege {
            let teile: Vec<&str> = e.schluessel.split('/').collect();
            *arten.entry(format!("{}/…/{}", teile[0], if teile.len() > 2 { teile[teile.len() - 1] } else { "" })).or_default() += 1;
        }
        for e in l.eintraege.iter().filter(|e| e.schluessel.contains('#') || e.schluessel.contains("angabe/")) {
            println!("SATZ {name}: {} | {}", e.schluessel, e.was);
        }
        arten.retain(|_, n| *n > 2);
        println!("ARTEN {name}: {arten:?}");
    }
}
