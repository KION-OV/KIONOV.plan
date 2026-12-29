//! PLN-13 · Abnahme des Ausführungsgrundrisses. Die Sollwerte stehen in
//! `Test/PLN-13/Handrechnung.md`. Der wichtigste Test zeichnet das Erdgeschoss
//! des Referenzwohnhauses allein aus den gedruckten Zahlen nach.
use super::*;
use crate::app::Plan;
use crate::ausfuehrung::mass::{lesen, Zahl};
use crate::kern::Item;
use crate::referenzgebaeude::{bauen, LISTE};
use eframe::egui::Context;

const EG: usize = 1;

fn blatt(doc: &Doc, book: &Book, ix: usize) -> Blatt {
    let objekt = crate::ausfuehrung::geschosse(doc, book, 50).into_iter().map(|a| a.objekt).find(|o| crate::ausfuehrung::ebene(book, o) == Ok(ix));
    let objekt = objekt.expect("Geschoss mit Wänden");
    zeichnen(&Vorlage { doc, book, objekt: &objekt, massstab: 50, meta: &book.meta, zahlen: 0 }).unwrap()
}
/// Gedruckte Texte einer Beschriftung mit ihrer Schriftgröße.
fn texte(d: &Drawing, schluessel: &str) -> Vec<(String, f32)> {
    let Some(n) = d.namen.iter().find(|n| n.schluessel == schluessel) else { return Vec::new() };
    let text = |m: &Mark| if let Mark::Text(_, t, g, ..) = m { Some((t.clone(), *g)) } else { None };
    d.marks[n.von..n.bis].iter().filter_map(text).collect()
}
/// Gedrucktes Maß in Millimetern, die hochgestellte Ziffer steht kleiner
/// dahinter.
fn gedruckt(d: &Drawing, schluessel: &str) -> Option<i64> {
    let t = texte(d, schluessel);
    let gross = t.iter().rposition(|x| x.1 >= ANGABE - 0.01)?;
    let hoch = t.get(gross + 1).map(|x| x.0.clone()).unwrap_or_default();
    lesen(&Zahl { text: t[gross].0.clone(), hoch }, Schreibweise::Baumass)
}

#[test]
fn erdgeschoss_laesst_sich_aus_den_gedruckten_massen_nachzeichnen() {
    let _ = Plan::new(&Context::default());
    let p = bauen(&LISTE[0]).unwrap();
    let b = blatt(&p.doc, &p.book, EG);
    let d = &b.zeichnung.bild;

    // Bekannte Kanten in Millimetern je Richtung. Den Anfang macht die Ecke
    // des Rohbaus oben links.
    let mut kanten: [Vec<f64>; 2] = [vec![-75.], vec![-75.]];
    let nur_waende = |k: &&(Kettenplan, Geschrieben)| k.0.zweck != Zweck::Bauteil;
    let mut offen: Vec<_> = b.ketten.iter().filter(nur_waende).map(|x| &x.0).collect();
    assert!(offen.len() >= 12, "{}", offen.len());
    loop {
        let vorher = offen.len();
        offen.retain(|k| {
            let achse = usize::from(k.r.y.abs() > k.r.x.abs());
            let sinn = k.r.x + k.r.y;
            let mut weg = vec![0.];
            for i in 0..k.stationen.len() - 1 {
                let n = gedruckt(d, &format!("{}:{i}", k.schluessel)).unwrap_or_else(|| panic!("{} ohne Zahl {i}", k.name));
                weg.push(weg[i] + n as f64);
            }
            // Eine Hilfslinie an einer bekannten Kante verankert die Kette.
            let anker = k.stationen.iter().zip(&weg).find_map(|(s, w)| {
                let auf_papier = s.bei * sinn * 1000.;
                kanten[achse].iter().find(|x| (**x - auf_papier).abs() < 1.).map(|x| x - w * sinn)
            });
            let Some(null) = anker else { return true };
            kanten[achse].extend(weg.iter().map(|w| null + w * sinn));
            false
        });
        if offen.len() == vorher {
            break;
        }
    }
    assert!(offen.is_empty(), "nicht einzumessen: {:?}", offen.iter().map(|k| &k.name).collect::<Vec<_>>());

    let soll: [&[f64]; 2] = [
        &[
            // Wände
            -75., 165., 3950., 4050., 5000., 5950., 6050., 8000., 9835., 10075., 13870., 13970.,
            // Öffnungen Nord, Süd, Anbau Süd, A, B
            1045., 2555., 3545., 5055., 7245., 8755., 1245., 2755., 5745., 8255., 11495., 12505., 1057.5, 1942.5, 8357.5, 9242.5, 1557.5,
            2442.5, 8457.5, 9342.5,
        ],
        &[
            -75., 165., 3395., 3605., 4530., 4630., 5850., 5950., 8370., 8470., 8835., 9075.,
            // Öffnungen West, Ost, Anbau Ost
            1295., 2305., 4332.5, 5467.5, 6895., 7905., 6120., 7880., 5245., 7755.,
        ],
    ];
    for (achse, soll) in soll.iter().enumerate() {
        for s in *soll {
            let ab = kanten[achse].iter().map(|k| (k - s).abs()).fold(f64::INFINITY, f64::min);
            assert!(ab <= 1.001, "Kante {s} in {} fehlt, nächste {ab} daneben", ["x", "y"][achse]);
        }
        // Umgekehrt steht keine Kante auf dem Blatt, die es nicht gibt.
        for k in &kanten[achse] {
            assert!(soll.iter().any(|s| (k - s).abs() <= 1.001), "Kante {k} in {} ist erfunden", ["x", "y"][achse]);
        }
    }
}

#[test]
fn aussenketten_ergeben_das_gesamtmass() {
    let _ = Plan::new(&Context::default());
    let p = bauen(&LISTE[0]).unwrap();
    let b = blatt(&p.doc, &p.book, EG);
    let zahlen = |ort: &str, z: Zweck| -> Vec<i64> {
        let key = format!("aussen:{ort}:{}", z as u8);
        (0..).map_while(|i| gedruckt(&b.zeichnung.bild, &format!("{key}:{i}"))).collect()
    };
    for (ort, zweck, soll) in [
        ("oben", Zweck::Oeffnungen, &[1120., 1510., 990., 1510., 2190., 1510., 1320., 3895.][..]),
        ("oben", Zweck::Anschluesse, &[240., 5785., 100., 3785., 240., 3795., 100.]),
        ("unten", Zweck::Oeffnungen, &[1320., 1510., 2990., 2510., 1820., 1420., 1010., 1465.]),
        ("unten", Zweck::Anschluesse, &[240., 3785., 100., 5785., 240., 3795., 100.]),
        ("links", Zweck::Oeffnungen, &[1370., 1010., 2027.5, 1135., 1427.5, 1010., 1170.]),
        ("links", Zweck::Anschluesse, &[240., 3230., 210., 2245., 100., 2885., 240.]),
        ("rechts", Zweck::Oeffnungen, &[1370., 1010., 2225., 715., 2510., 715., 605.]),
        ("rechts", Zweck::Anschluesse, &[240., 3230., 1135., 100., 3740., 100., 605.]),
    ] {
        let ist = zahlen(ort, zweck);
        assert_eq!(ist.len(), soll.len(), "{ort} {zweck:?}: {ist:?}");
        assert!(ist.iter().zip(soll).all(|(a, b)| (*a as f64 - b).abs() <= 1.), "{ort} {zweck:?}: {ist:?}");
        let gesamt = zahlen(ort, Zweck::Gesamt);
        assert_eq!(gesamt, [if matches!(ort, "oben" | "unten") { 14045 } else { 9150 }], "{ort}");
        assert_eq!(ist.iter().sum::<i64>(), gesamt[0], "{ort} {zweck:?}");
    }
    assert!(b.ketten.iter().all(|k| ketten::summe_stimmt(&k.0)));
}

#[test]
fn jede_oeffnung_nennt_breite_hoehe_und_bruestung() {
    let _ = Plan::new(&Context::default());
    let p = bauen(&LISTE[0]).unwrap();
    let b = blatt(&p.doc, &p.book, EG);
    let d = &b.zeichnung.bild;
    // Mitte, Breite, Höhe und bei Fenstern die Brüstung ab Rohdecke.
    let soll = [
        ([1.8, 0.], 1510, 1385, Some(1010)),
        ([4.3, 0.], 1510, 1385, Some(1010)),
        ([8., 0.], 1510, 1385, Some(1010)),
        ([2., 9.], 1510, 1385, Some(1010)),
        ([7., 9.], 2510, 2260, Some(110)),
        ([12., 8.5], 1010, 2260, Some(110)),
        ([1.5, 3.5], 885, 2010, None),
        ([8.8, 3.5], 885, 2010, None),
        ([2., 5.9], 885, 2010, None),
        ([8.9, 5.9], 885, 2010, None),
        ([0., 1.8], 1010, 1385, Some(1010)),
        ([0., 4.9], 1135, 2260, None),
        ([0., 7.4], 1010, 1385, Some(1010)),
        ([10., 1.8], 1010, 1385, Some(1010)),
        ([10., 7.], 1760, 2135, None),
        ([14., 6.5], 2510, 1385, Some(1010)),
    ];
    let plan = p.book.house.as_ref().unwrap().doc(&p.doc, EG);
    let alle = oeffnung::alle(plan, &p.book, EG);
    assert_eq!(alle.len(), soll.len());
    for ([x, y], breite, hoehe, bruestung) in soll {
        let o = alle.iter().find(|o| o.mitte().dist(Pt::new(x, y)) < 0.001).unwrap_or_else(|| panic!("Öffnung bei {x} {y}"));
        let hier: Vec<_> = b
            .ketten
            .iter()
            .flat_map(|(k, _)| k.hoehen.iter().filter(move |h| h.id == o.id).map(move |h| (k, h)))
            .collect();
        assert_eq!(hier.len(), 1, "{} steht in {} Ketten", o.nummer, hier.len());
        let (k, h) = hier[0];
        let i = k.stationen.iter().position(|s| (s.bei - h.von).abs() < 0.001).unwrap();
        let b = gedruckt(d, &format!("{}:{i}", k.schluessel)).unwrap();
        assert!((b - breite).abs() <= 1, "{} Breite {b}", o.nummer);
        assert_eq!(gedruckt(d, &format!("{}:{i}:hoehe", k.schluessel)), Some(hoehe), "{} Höhe", o.nummer);
        assert_eq!(texte(d, &format!("oeffnung:{}:nummer", o.id))[0].0, o.nummer);
        assert_eq!(gedruckt(d, &format!("oeffnung:{}:bruestung:roh", o.id)), bruestung, "{} Brüstung", o.nummer);
        if bruestung.is_none() {
            assert_eq!(gedruckt(d, &format!("oeffnung:{}:sturz", o.id)), Some(hoehe + 110), "{} Sturz", o.nummer);
        }
    }
}

#[test]
fn raum_treppe_und_umbau_stehen_auf_dem_blatt() {
    let _ = Plan::new(&Context::default());
    let p = bauen(&LISTE[0]).unwrap();
    let b = blatt(&p.doc, &p.book, EG);
    let alle: Vec<&str> = b.zeichnung.bild.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect();
    let steht = |t: &str| alle.iter().any(|x| x.contains(t));
    for t in ["18,43 m²", "U 17,92 m", "LH 2,73 m", "±0,000", "-0,110", "17 Stg 18,0 / 27,0", "BRH roh", "AW 0", "IW 0", "Boden BO 0", "Decke DE 0"] {
        assert!(steht(t), "{t} fehlt");
    }
    let a = &b.zeichnung.angaben;
    let legende: Vec<&str> = a.legende.iter().map(|l| l.schluessel.as_str()).collect();
    for l in ["umbau-0", "umbau-2", "BRH", "LH", "hoehe-roh"] {
        assert!(legende.contains(&l), "{l} fehlt in {legende:?}");
    }
    assert_eq!(a.oeffnungen.len(), 16);
    assert!(a.oeffnungen.iter().all(|o| o.breite.is_some() && o.hoehe.is_some()));
}

/// Alle Geschosse aller Referenzgebäude: jede Öffnung genau einmal bemaßt.
#[test]
fn keine_oeffnung_ohne_mass_in_den_referenzgebaeuden() {
    let _ = Plan::new(&Context::default());
    let mut fehler = Vec::new();
    for g in LISTE {
        let p = bauen(g).unwrap();
        let ebenen = p.book.house.as_ref().map_or(1, |h| h.levels.len());
        for ix in 0..ebenen {
            let b = blatt(&p.doc, &p.book, ix);
            let plan = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix));
            let alle = oeffnung::alle(plan, &p.book, ix);
            let gezeichnet: Vec<Kettenplan> = b.ketten.iter().map(|k| k.0.clone()).collect();
            let wo = format!("{} Geschoss {ix}", g.name);
            fehler.extend(ketten::fehlzaehlung(&gezeichnet, &alle).into_iter().map(|(id, n)| format!("{wo}: Öffnung {id} in {n} Ketten")));
            fehler.extend(gezeichnet.iter().filter(|k| !ketten::summe_stimmt(k)).map(|k| format!("{wo}: Summe {}", k.name)));
            fehler.extend(b.zeichnung.angaben.oeffnungen.iter().filter(|o| o.breite.is_none() || o.hoehe.is_none()).map(|o| format!("{wo}: {} ohne Zahl", o.id)));
        }
    }
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
}

fn wand(id: u32, a: [f64; 2], b: [f64; 2]) -> Item {
    Item { id, kind: Kind::Wall, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), thick: 0.3, height: 2.73, ..Default::default() }
}
fn zahlen_der_wand(b: &Blatt, id: u32) -> Vec<i64> {
    let k = b.ketten.iter().find(|k| k.0.schluessel == format!("wand:{id}")).expect("Kette entlang der Wand");
    (0..k.0.stationen.len() - 1).map(|i| gedruckt(&b.zeichnung.bild, &format!("wand:{id}:{i}")).unwrap()).collect()
}

#[test]
fn schraege_wand_entlang_ihrer_achse() {
    let _ = Plan::new(&Context::default());
    let mitte = |x: f64| [6. + 0.6 * x, 0.8 * x];
    let [a, b] = [mitte(2.), mitte(3.)];
    let fenster = Item { id: 11, kind: Kind::Window, host: 2, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), height: 1.26, sill: 0.9, ..Default::default() };
    let doc = Doc { items: vec![wand(1, [0., 0.], [6., 0.]), wand(2, [6., 0.], [9., 4.]), wand(3, [9., 4.], [0., 4.]), wand(4, [0., 4.], [0., 0.]), fenster] };
    let blatt = blatt(&doc, &Book::default(), 0);
    assert_eq!(zahlen_der_wand(&blatt, 2), [2075, 1000, 2300]);
    assert_eq!(texte(&blatt.zeichnung.bild, "wand:2:form")[0].0, "∠ 36,87°");
    // Ohne Aufbau gibt es keine erfundene Schraffur, dafür einen Hinweis.
    assert!(blatt.zeichnung.offen.iter().any(|t| t.starts_with("Wand 02: Der Aufbau ist nicht festgelegt")));
    assert!(blatt.zeichnung.angaben.legende.iter().all(|l| l.schluessel != "mauerwerk" && l.schluessel != "stahlbeton"));
}

#[test]
fn gebogene_wand_mit_radius_stich_und_laenge() {
    let _ = Plan::new(&Context::default());
    let doc = Doc { items: vec![wand(1, [0., 0.], [4., 0.])] };
    let mut book = Book::default();
    book.volumes.forms.0.insert(1, crate::baukoerper::wandform::Profile { bow: 0.6, ..Default::default() });
    let blatt = blatt(&doc, &book, 0);
    assert_eq!(texte(&blatt.zeichnung.bild, "wand:1:form")[0].0, "Wandachse: R 3,633 m · Stich 60 cm · Bogen 4,236 m");
    assert_eq!(zahlen_der_wand(&blatt, 1), [4000]);
}

#[test]
fn schreibweise_ist_ein_schritt_und_gilt_auf_dem_blatt() {
    let _ = Plan::new(&Context::default());
    let mut p = bauen(&LISTE[0]).unwrap();
    let vorher = (p.back.len(), p.book.ausfuehrung);
    crate::ausfuehrung::auftrag::Auftrag::aus_json(r#"{"auftrag":"vorgaben","schreibweise":"millimeter"}"#).unwrap().ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), (vorher.0 + 1).min(100));
    let b = blatt(&p.doc, &p.book, EG);
    let key = format!("aussen:oben:{}:0", Zweck::Oeffnungen as u8);
    assert_eq!(texte(&b.zeichnung.bild, &key)[0].0, "1120");
    p.history(false);
    assert_eq!(p.book.ausfuehrung, vorher.1);
}

/// Grundriss und Aussparungsplan zeigen dieselben Aussparungen an derselben
/// Stelle. Ohne Zustimmung sind sie gestrichelt und als offen gemeldet.
#[test]
fn aussparungen_stehen_wie_im_aussparungsplan() {
    use crate::ausfuehrung::rohbauplan::{aussparungen, beispiel, AUSSPARUNGSPLAN};
    for fertig in [true, false] {
        let mut p = Plan::new(&Context::default());
        beispiel::laden(&mut p, fertig);
        let b = blatt(&p.doc, &p.book, 0);
        let objekt = (AUSSPARUNGSPLAN.angebot)(&p.doc, &p.book).remove(0).objekt;
        let v = Vorlage { doc: &p.doc, book: &p.book, objekt: &objekt, massstab: 50, meta: &p.book.meta, zahlen: 0 };
        let plan = (AUSSPARUNGSPLAN.zeichnen)(&v).unwrap();
        let liste = aussparungen(&p.doc, &p.book);
        let hier: Vec<_> = liste.im_geschoss(0).collect();
        assert_eq!(hier.iter().map(|a| a.nr.as_str()).collect::<Vec<_>>(), ["DB-01", "DB-02"]);
        let null = b.zeichnung.angaben.grundriss.as_ref().unwrap().abbildung.null;
        for a in hier {
            let key = format!("aussparung:{}", a.nr);
            assert!(texte(&b.zeichnung.bild, &key)[0].0.starts_with(&a.nr), "{key}");
            assert!(!texte(&plan.bild, &key).is_empty(), "{key} im Aussparungsplan");
            let ecke = |q: &Pt| null + vec2(q.x as f32, q.y as f32) * 20.;
            let steht = |q: &Pt| b.zeichnung.bild.marks.iter().any(|m| matches!(m, Mark::Path(k, ..) if k.iter().any(|x| x.distance(ecke(q)) < 0.01)));
            assert!(a.umriss.iter().all(steht), "{key}: Umriss");
            assert_eq!(b.zeichnung.offen.iter().any(|t| t.starts_with(&a.nr)), !fertig, "{key}");
        }
        let legende = |s: &str| b.zeichnung.angaben.legende.iter().any(|l| l.schluessel == s);
        assert_eq!((legende("aussparung"), legende("aussparung-offen")), (fertig, !fertig));
    }
}
