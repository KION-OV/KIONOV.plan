//! BIM-38 · Abnahmefall: Vordach über dem Eingang, Wintergarten an der
//! Südwand und Lichtband im Flachdach. Die Sollwerte stehen im Prüfblatt
//! Plan-Rust/Test/BIM-38/Pruefblatt.md und stammen aus der Handrechnung. Haus,
//! Maße und Kennwerte sind frei erfunden.
use super::mengen::{posten, Position, Stoff};
use super::*;
use crate::analyse::raumhuelle::{Art as Huellart, Aufbau, Nach, Raumhuelle, Zone};
use crate::app::Plan;
use crate::dacheinbau::{Beleg, Bezug, Einbau, Farbe};
use crate::referenzgebaeude::{leer, oeffnen, wand, zeichnen, Achse};

mod agent;
mod bedienung;
mod dachlage; // BIM-47

/// Toleranz aus dem Prüfblatt.
const TOL: f64 = 1e-5;
const NORD: Achse = (Pt { x: 0.2, y: 0.2 }, Pt { x: 9.8, y: 0.2 });
const SUED: Achse = (Pt { x: 0.2, y: 7.8 }, Pt { x: 9.8, y: 7.8 });

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
#[track_caller]
fn near(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < TOL, "{was}: {ist} statt {soll}");
}
fn beleg() -> Beleg {
    Beleg { quelle: "Synthetischer Prüfwert".into(), stand: "BIM-38".into() }
}
fn glas(felder: usize, reihen: usize, sprosse: f64, rand: f64) -> Verglasung {
    Verglasung { felder, reihen, sprosse, rand, lueftung: vec![], sonnenschutz: None }
}

/// Haus 10 × 8 m mit Eingang im Norden und Flachdach ohne Überstand.
fn haus() -> Box<Plan> {
    let mut p = leer("BIM-38");
    let (west, ost) = ((pt(0.2, 0.2), pt(0.2, 7.8)), (pt(9.8, 0.2), pt(9.8, 7.8)));
    zeichnen(&mut p, 2.8, &[(NORD, 0.4), (ost, 0.4), (SUED, 0.4), (west, 0.4)]).unwrap();
    oeffnen(&mut p, NORD, pt(5., 0.2), "tuer_haus").unwrap();
    p.create_building(None).unwrap();
    let mut v = crate::baukoerper::dach::vorgabe(&p, crate::baukoerper::dach::Form::Flach);
    v.ueberstand = 0.;
    p.dach_aus_gebaeude(pt(5., 4.), &v).unwrap();
    p
}
/// Außenseite nach der Lage der Hausmitte.
fn aussen(p: &Plan, id: u32) -> Wandseite {
    let w = p.doc.items.iter().find(|i| i.id == id).unwrap();
    let (u, m) = (w.b - w.a, pt(5., 4.) - w.a);
    if u.x * m.y - u.y * m.x < 0. {
        Wandseite::Plus
    } else {
        Wandseite::Minus
    }
}
fn mitte(p: &Plan, id: u32) -> f64 {
    let w = p.doc.items.iter().find(|i| i.id == id).unwrap();
    w.a.dist(pt(5., w.a.y))
}
fn vordach(p: &Plan) -> Vordach {
    let wand = wand(p, NORD).unwrap();
    Vordach {
        id: "vordach-1".into(),
        name: "Vordach Eingang".into(),
        wand,
        seite: aussen(p, wand),
        mitte: mitte(p, wand),
        breite: 2.4,
        ausladung: 1.2,
        anschluss: 2.4,
        neigung: 5.,
        dicke: 0.08,
        eindeckung: Eindeckung::Glas,
        verglasung: Some(glas(3, 1, 0.05, 0.05)),
        tragart: Tragart::Auskragend {},
        entwaesserung: Some(Entwaesserung { art: Traufart::Rinne, fallrohr: Some(Ende::Ende) }),
        eigenlast: None,
    }
}
fn angabe(p: &Plan) -> Wintergartenangabe {
    let wand = wand(p, SUED).unwrap();
    Wintergartenangabe {
        id: "garten-1".into(),
        name: "Wintergarten Süd".into(),
        wand,
        seite: aussen(p, wand),
        mitte: mitte(p, wand),
        breite: 4.,
        tiefe: 3.,
        traufe: 2.2,
        anschluss: 2.65,
        wanddicke: 0.1,
        plattendicke: 0.2,
        dicke: 0.1,
        dach: glas(4, 2, 0.06, 0.08),
        giebelrand: 0.05,
        beheizt: Some(false),
        entwaesserung: None,
        produkt: None,
        eigenlast: None,
    }
}
fn vor(v: Vordach) -> Vorgang {
    Vorgang::VordachSetzen { vordach: v }
}
fn garten(w: Wintergartenangabe) -> Vorgang {
    Vorgang::WintergartenSetzen { wintergarten: w }
}
fn lichtband(p: &Plan) -> crate::dacheinbau::Vorgang {
    crate::dacheinbau::Vorgang::Setzen {
        einbau: Einbau {
            id: "lichtband-1".into(),
            name: "Lichtband 1".into(),
            art: crate::dacheinbau::Art::Lichtband,
            dach: crate::baukoerper::dach::daecher(&p.book)[0].id.clone(),
            flaeche: Bezug::default(),
            ort: pt(5., 4.),
            breite: 1.2,
            laenge: 4.8,
            rund: false,
            hoehe: 0.3,
            oeffnung: None,
            abstand: None,
            produkt: None,
            verglasung: Some(glas(1, 4, 0.06, 0.06)),
        },
    }
}
/// Vordach, Wintergarten und Lichtband, jedes in einem eigenen Schritt.
fn abnahme() -> Box<Plan> {
    let mut p = haus();
    let v = vor(vordach(&p));
    p.vorbau_setzen(&[v]).unwrap();
    let w = garten(angabe(&p));
    p.vorbau_setzen(&[w]).unwrap();
    let l = lichtband(&p);
    p.dacheinbau_setzen(&[l]).unwrap();
    p
}
/// Setzt ein kleines Vordach an die erste Wand, an der eines Platz hat. Auch
/// für den Test der 3D-Ansicht.
pub(crate) fn vordach_ansetzen(p: &mut Plan) {
    let waende: Vec<Item> = p.doc.items.iter().filter(|i| i.kind == Kind::Wall).cloned().collect();
    for w in &waende {
        for seite in [Wandseite::Plus, Wandseite::Minus] {
            let v = Vordach {
                id: "probe-vordach".into(),
                name: "Vordach 1".into(),
                wand: w.id,
                seite,
                mitte: w.a.dist(w.b) * 0.5,
                breite: 0.6,
                ausladung: 0.5,
                anschluss: 2.2,
                neigung: 3.,
                dicke: 0.05,
                eindeckung: Eindeckung::Blech,
                verglasung: None,
                tragart: Tragart::Auskragend {},
                entwaesserung: None,
                eigenlast: None,
            };
            if p.vorbau_setzen(&[vor(v)]).is_ok() {
                return;
            }
        }
    }
    panic!("An keiner Wand ist Platz für ein Vordach");
}

fn stand(p: &Plan, id: &str) -> Stand {
    auswerten(&p.doc, &p.book).into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} fehlt"))
}
fn werte(p: &Plan, id: &str) -> Werte {
    let s = stand(p, id);
    assert!(s.gueltig(), "{:?}", s.gruende);
    s.werte.unwrap()
}
#[track_caller]
fn garten_im_ausgang(p: &Plan) {
    let w = werte(p, "garten-1");
    let (g, r) = (w.glas.unwrap(), w.raum.unwrap());
    for (ist, soll, was) in [
        (w.laenge, 3.033562, "W1"),
        (w.dach, 12.134249, "W2"),
        (g.glas, 10.297638, "W3"),
        (g.rahmen, 1.836611, "W4"),
        (r.giebel, 0.675, "W5"),
        (r.giebelglas, 0.389745, "W6"),
        (r.flaeche, 11.02, "W7"),
        (r.hoehe, 2.4325, "W8"),
        (r.volumen, 26.80615, "W9"),
        (r.platte, 12., "W10"),
        (r.wandglas, 16.926, "W11"),
        (r.wandrahmen, 5.074, "W12"),
    ] {
        near(ist, soll, was);
    }
}
fn zone(p: &Plan, name: &str) -> Zone {
    let h = Raumhuelle::lesen(&p.doc, &p.book);
    h.zonen.iter().find(|z| z.name.contains(name)).unwrap_or_else(|| panic!("{name} fehlt")).clone()
}
fn hausraum(p: &Plan) -> Zone {
    let h = Raumhuelle::lesen(&p.doc, &p.book);
    h.zonen.into_iter().max_by(|a, b| a.flaeche.total_cmp(&b.flaeche)).unwrap()
}
fn flaeche(z: &Zone, art: Huellart, nach: fn(Nach) -> bool) -> f64 {
    z.teile.iter().filter(|t| t.art == art && nach(t.nach)).map(|t| t.flaeche).sum()
}
fn platte(p: &Plan) -> Option<f64> {
    let w = p.book.vorbauten.wintergaerten.first()?;
    p.book.volumes.bodies.iter().find(|b| b.id == w.platte).map(|b| b.net())
}

#[test]
fn vordach_nach_handrechnung() {
    let p = abnahme();
    let w = werte(&p, "vordach-1");
    let g = w.glas.unwrap();
    for (ist, soll, was) in [
        (w.laenge, 1.204584, "V1"),
        (w.dach, 2.891001, "V2"),
        (g.glas, 2.430084, "V3"),
        (g.rahmen, 0.460917, "V4"),
        (g.sprossen, 2.209168, "V5"),
        (w.vorn, 2.295014, "V6"),
        (w.regen, 2.88, "V7"),
    ] {
        near(ist, soll, was);
    }
    // Das Vordach liegt vor der Nordwand.
    assert!(stand(&p, "vordach-1").umriss.iter().all(|q| q.y < 1e-9 && q.y > -1.2 - 1e-9));
}

#[test]
fn wintergarten_nach_handrechnung() {
    let p = abnahme();
    garten_im_ausgang(&p);
    near(platte(&p).unwrap(), 12., "W10 im Baukörper");
    let ring = &stand(&p, "garten-1").umriss;
    assert!(ring.iter().all(|q| q.y > 8. - 1e-9 && q.y < 11. + 1e-9 && q.x > 3. - 1e-9 && q.x < 7. + 1e-9), "{ring:?}");
}

#[test]
fn lichtband_nach_handrechnung() {
    let p = abnahme();
    let s = &crate::dacheinbau::auswerten(&p.book)[0];
    assert!(s.gueltig(), "{:?}", s.gruende);
    let g = s.glas().unwrap();
    near(g.flaeche, 5.76, "L1");
    near(g.glas, 4.86, "L2");
    near(g.rahmen, 0.9, "L3");
    // Das Dach hat 2 % Gefälle, seine Fläche gilt in der Dachebene.
    let d = &crate::baukoerper::dach::daecher(&p.book)[0];
    let netto: f64 = p.book.volumes.bodies.iter().filter(|v| d.flaechen.contains(&v.id)).map(|v| v.net()).sum();
    near(s.neigung.to_radians().tan(), 0.02, "Gefälle");
    near(netto, 74.255998, "L5");
}

#[test]
fn verbreitern_zuruecknehmen_und_erneut_oeffnen() {
    let mut p = abnahme();
    let vorher = (p.doc.clone(), p.book.clone());
    let breiter = Wintergartenangabe { breite: 5., ..p.book.vorbauten.wintergaerten[0].angabe(&p.doc, &p.book).unwrap() };
    let schritte = p.back.len();
    p.vorbau_setzen(&[garten(breiter)]).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Ein Rücknahmeschritt");
    let w = werte(&p, "garten-1");
    let (g, r) = (w.glas.unwrap(), w.raum.unwrap());
    for (ist, soll, was) in [
        (w.dach, 15.167811, "B1"),
        (g.glas, 13.1112, "B2"),
        (g.rahmen, 2.056611, "B3"),
        (r.flaeche, 13.92, "B4"),
        (r.volumen, 33.8604, "B5"),
        (r.platte, 15., "B6"),
        (r.wandglas, 18.876, "B7"),
        (r.giebel, 0.675, "B8"),
        (platte(&p).unwrap(), 15., "B6 im Baukörper"),
    ] {
        near(ist, soll, was);
    }
    // Raum, Name und Kennungen bleiben.
    assert_eq!(p.book.vorbauten.wintergaerten[0].waende, vorher.1.vorbauten.wintergaerten[0].waende);
    near(zone(&p, "Wintergarten Süd").flaeche, 13.92, "B4 in der Raumhülle");
    p.history(false);
    assert_eq!(p.doc, vorher.0);
    assert_eq!(p.book.vorbauten, vorher.1.vorbauten);
    garten_im_ausgang(&p);
    // Speichern und erneut öffnen.
    let (doc, book) = (serde_json::to_string(&p.doc).unwrap(), serde_json::to_string(&p.book).unwrap());
    let mut q = leer("Leer");
    q.load_project(serde_json::from_str(&doc).unwrap(), serde_json::from_str(&book).unwrap(), "BIM-38");
    assert_eq!(q.book.vorbauten, p.book.vorbauten);
    garten_im_ausgang(&q);
    near(werte(&q, "vordach-1").dach, 2.891001, "V2");
}

#[test]
fn raumhuelle_fuehrt_wintergarten_und_streifen() {
    let mut p = abnahme();
    let z = zone(&p, "Wintergarten Süd");
    assert!(z.unklar.is_empty(), "{:?}", z.unklar);
    near(z.volumen, 26.80615, "W9");
    near(z.hoehe, 2.4325, "W8");
    let aussen: fn(Nach) -> bool = |n| n == Nach::Aussen;
    let innen: fn(Nach) -> bool = |n| matches!(n, Nach::Zone(_));
    near(flaeche(&z, Huellart::Glasdach, aussen), 11.143285, "H1");
    near(flaeche(&z, Huellart::Giebel, aussen), 1.35, "2 × W5");
    near(flaeche(&z, Huellart::Dach, |_| true), 0., "keine flache Decke");
    near(flaeche(&z, Huellart::Innenwand, innen), 10.335, "H2");
    let h = hausraum(&p);
    near(flaeche(&h, Huellart::Innenwand, innen), 10.335, "H2 vom Haus aus");
    // Südwand neben dem Wintergarten 5,70 · 2,80 und der Streifen H3.
    let sued = format!("W-{}", p.book.vorbauten.wintergaerten[0].wand);
    let ist: f64 = h.teile.iter().filter(|t| t.key == sued && t.nach == Nach::Aussen).map(|t| t.flaeche).sum();
    near(ist, 15.96 + 0.585, "H3");
    // Das Lichtband steht als eigene Fläche neben der Decke.
    near(flaeche(&h, Huellart::Lichtband, aussen), 5.76, "L1 in der Raumhülle");
    // Ohne Quelle bleibt der U-Wert offen, mit Quelle gilt der belegte.
    assert!(z.teile.iter().find(|t| t.art == Huellart::Glasdach).unwrap().aufbau.is_none());
    let produkt = Produkt {
        hersteller: "Probehersteller".into(),
        bezeichnung: "Dachglas".into(),
        u_wert: Some(1.2),
        beleg: beleg(),
        ..Default::default()
    };
    let a = p.book.vorbauten.wintergaerten[0].angabe(&p.doc, &p.book).unwrap();
    p.vorbau_setzen(&[garten(Wintergartenangabe { produkt: Some(produkt), ..a })]).unwrap();
    let z = zone(&p, "Wintergarten Süd");
    let t = z.teile.iter().find(|t| t.art == Huellart::Glasdach).unwrap();
    assert!(matches!(&t.aufbau, Some(Aufbau::U { wert, .. }) if *wert == 1.2), "{:?}", t.aufbau);
}

/// Die Angabe beheizt oder unbeheizt ist an allen Stellen dieselbe.
#[test]
fn beheizung_gilt_fuer_raum_heizlast_und_analyse() {
    let mut p = abnahme();
    let key = zone(&p, "Wintergarten Süd").key;
    let ist = |p: &Plan| (p.book.vorbauten.wintergaerten[0].beheizt, p.book.heizung.unbeheizt(&key), p.book.analysis.unbeheizt(&key));
    assert_eq!(ist(&p), (Some(false), true, true));
    let a = p.book.vorbauten.wintergaerten[0].angabe(&p.doc, &p.book).unwrap();
    p.vorbau_setzen(&[garten(Wintergartenangabe { beheizt: Some(true), ..a })]).unwrap();
    assert_eq!(ist(&p), (Some(true), false, false));
    // Eine Änderung in der Heizlast wirkt zurück auf den Wintergarten.
    let mut b = p.book.clone();
    b.heizung.unbeheizt_setzen(&key, "Wintergarten Süd", true);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    assert_eq!(ist(&p), (Some(false), true, true));
    p.history(false);
    assert_eq!(ist(&p), (Some(true), false, false));
}

/// Wer eine Wand des Wintergartens verschiebt, ändert Dach und Platte mit.
#[test]
fn wand_verschieben_fuehrt_dach_und_platte_nach() {
    let mut p = abnahme();
    let [a, b, c] = p.book.vorbauten.wintergaerten[0].waende;
    let mut d = p.doc.clone();
    for i in d.items.iter_mut() {
        // Vorderwand 0,50 m weiter hinaus, die Seitenwände folgen ihrer Ecke.
        let schub = |q: Pt| if (q.y - 10.95).abs() < 1e-6 { pt(q.x, q.y + 0.5) } else { q };
        if [a, b, c].contains(&i.id) {
            (i.a, i.b) = (schub(i.a), schub(i.b));
        } else if i.host == b && i.kind.is_opening() {
            (i.a, i.b) = (i.a + pt(0., 0.5), i.b + pt(0., 0.5));
        }
    }
    let book = p.book.clone();
    p.try_commit_all(d, book, false).unwrap();
    let w = werte(&p, "garten-1");
    near(w.tiefe, 3.5, "Tiefe");
    near(platte(&p).unwrap(), 14., "Bodenplatte");
    // Beim Löschen aller drei Wände geht der Wintergarten mit.
    let mut d = p.doc.clone();
    d.items.retain(|i| ![a, b, c].contains(&i.id) && ![a, b, c].contains(&i.host));
    let mut book = p.book.clone();
    book.sync(&d);
    p.try_commit_all(d, book, false).unwrap();
    assert!(p.book.vorbauten.wintergaerten.is_empty() && platte(&p).is_none());
    assert_eq!(p.book.vorbauten.vordaecher.len(), 1);
    assert_eq!(p.book.rooms.pending(), 0, "Der Raum wartet nicht auf eine Zuordnung");
}

/// Der Raum heißt wie sein Wintergarten, bis ihn jemand anders benennt.
#[test]
fn raumname_folgt_dem_wintergarten() {
    let mut p = abnahme();
    assert_eq!(p.book.rooms.pending(), 0);
    let key = zone(&p, "Wintergarten Süd").key;
    fn umbenennen(p: &mut Plan, name: &str) {
        let a = p.book.vorbauten.wintergaerten[0].angabe(&p.doc, &p.book).unwrap();
        p.vorbau_setzen(&[garten(Wintergartenangabe { name: name.into(), ..a })]).unwrap();
    }
    umbenennen(&mut p, "Gartenzimmer");
    assert_eq!(zone(&p, "Gartenzimmer").key, key);
    use crate::raumdaten::auftrag::{Angabe, Auftrag, Bezug};
    let eigener = Angabe { name: Some("Atelier".into()), ..Angabe::neu(0, Bezug::Schluessel(key.clone())) };
    Auftrag::Benennen { raeume: vec![eigener] }.ausfuehren(&mut p).unwrap();
    umbenennen(&mut p, "Glashaus");
    assert_eq!(zone(&p, "Atelier").key, key);
}

#[test]
fn entfernen_raeumt_auf() {
    let mut p = haus();
    let leer = (p.doc.clone(), p.book.volumes.bodies.len());
    let w = garten(angabe(&p));
    p.vorbau_setzen(&[w]).unwrap();
    p.vorbau_setzen(&[Vorgang::Entfernen { id: "garten-1".into() }]).unwrap();
    assert_eq!(p.doc, leer.0);
    assert_eq!(p.book.volumes.bodies.len(), leer.1);
    assert!(p.book.vorbauten.is_empty() && p.book.heizung.raeume.is_empty());
    let h = Raumhuelle::lesen(&p.doc, &p.book);
    assert!(h.zonen.iter().all(|z| z.unklar.is_empty() && !z.name.contains("Wintergarten")));
}

#[test]
fn stuetzen_und_zugstangen() {
    let mut p = haus();
    let auf_stuetzen = Tragart::Stuetzen { anzahl: 2, typ: crate::stuetze::STANDARD_STUETZE.into(), ids: vec![] };
    let v = Vordach { tragart: auf_stuetzen, ..vordach(&p) };
    p.vorbau_setzen(&[vor(v.clone())]).unwrap();
    let ids = p.book.vorbauten.vordaecher[0].tragart.stuetzen().to_vec();
    assert_eq!(ids.len(), 2);
    let s: Vec<_> = ids.iter().map(|i| &p.book.tragwerk.stuetzen[i]).collect();
    // Beide Stützen schließen vorn und seitlich mit dem Vordach ab.
    let q = &s[0].querschnitt;
    near(s[0].fuss.dist(s[1].fuss), 2.4 - q.breite(), "Stützenabstand");
    for s in &s {
        near(s.fuss.y, -(1.2 - q.tiefe() * 0.5), "Vorderkante");
        near(s.oben.versatz, 2.295014, "V6 als Oberkante");
    }
    // Ein breiteres Vordach nimmt dieselben Stützen mit.
    p.vorbau_setzen(&[vor(Vordach { breite: 3., ..v.clone() })]).unwrap();
    assert_eq!(p.book.vorbauten.vordaecher[0].tragart.stuetzen(), ids);
    near(p.book.tragwerk.stuetzen[&ids[0]].fuss.dist(p.book.tragwerk.stuetzen[&ids[1]].fuss), 3. - 0.3, "Breiter");
    // Abgehängt braucht keine Stützen mehr, dafür Zugstangen.
    let haengt = Vordach { tragart: Tragart::Abgehaengt { stangen: 2, hoehe: 2.7 }, ..v };
    p.vorbau_setzen(&[vor(haengt)]).unwrap();
    assert!(p.book.tragwerk.stuetzen.is_empty());
    let stangen = posten(&p.doc, &p.book).into_iter().find(|x| x.position == Position::Zugstangen).unwrap();
    assert_eq!(stangen.menge, 2.);
}

#[test]
fn was_nicht_passt_wird_mit_abhilfe_abgelehnt() {
    let mut p = haus();
    let v = vordach(&p);
    let w = angabe(&p);
    let faelle = [
        vor(Vordach { wand: 9999, ..v.clone() }),
        vor(Vordach { breite: 12., ..v.clone() }),
        vor(Vordach { anschluss: 3.5, ..v.clone() }),
        vor(Vordach { neigung: 60., ..v.clone() }),
        vor(Vordach { eindeckung: Eindeckung::Blech, ..v.clone() }),
        garten(Wintergartenangabe { anschluss: 2.1, ..w.clone() }),
        garten(Wintergartenangabe { breite: 12., ..w.clone() }),
        garten(Wintergartenangabe { seite: w.seite.andere(), ..w.clone() }),
        vor(Vordach { seite: v.seite.andere(), ..v.clone() }),
        Vorgang::Entfernen { id: "fehlt".into() },
    ];
    let vorher = (p.doc.clone(), p.book.clone());
    for f in faelle {
        let e = p.vorbau_setzen(std::slice::from_ref(&f)).expect_err(&format!("{f:?}"));
        assert!(e.len() > 10, "{e}");
        assert!(p.doc == vorher.0 && p.book == vorher.1);
    }
    // Zweimal dasselbe ist keine Änderung.
    p.vorbau_setzen(&[vor(v.clone())]).unwrap();
    assert!(p.vorbau_setzen(&[vor(v.clone())]).unwrap_err().contains("unverändert"));
    // Zwei Vordächer an derselben Stelle überschneiden sich.
    assert!(p.vorbau_setzen(&[vor(Vordach { id: "vordach-2".into(), ..v })]).is_err());
}

#[test]
fn mengen_je_bauteil_mit_kennung() {
    let p = abnahme();
    let liste = posten(&p.doc, &p.book);
    let menge = |id: &str, was: Position| {
        liste.iter().find(|x| x.id == id && x.position == was).unwrap_or_else(|| panic!("{id} {was:?}")).menge
    };
    near(menge("vordach-1", Position::Dachflaeche), 2.891001, "V2");
    near(menge("vordach-1", Position::Glas), 2.430084, "V3");
    near(menge("vordach-1", Position::Rinne), 2.4, "Rinne");
    near(menge("garten-1", Position::Glas), 10.297638, "W3");
    near(menge("garten-1", Position::Giebelglas), 2. * 0.389745, "W6");
    near(menge("garten-1", Position::Wandglas), 16.926, "W11");
    near(menge("garten-1", Position::Plattenbeton), 12. * 0.2, "Beton");
    near(menge("lichtband-1", Position::Rahmen), 0.9, "L3");
    // Glas ist bekannt, das Rahmenmaterial bleibt offen.
    assert!(liste.iter().filter(|x| x.position == Position::Glas).all(|x| x.stoff == Stoff::Bekannt(Eindeckung::Glas)));
    assert!(liste.iter().filter(|x| x.position == Position::Rahmen).all(|x| x.stoff == Stoff::Offen));
    let mut m = p.book.meta.clone();
    for lang in 0..4 {
        m.lang = lang;
        let t = tabelle(&p.doc, &p.book, &m).unwrap();
        assert_eq!(t.rows.len(), liste.len());
        assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    }
    assert!(tabelle(&haus().doc, &haus().book, &p.book.meta).is_none());
}

#[test]
fn tragwerk_erhaelt_lage_und_belegte_last() {
    let mut p = haus();
    let v = vor(vordach(&p));
    p.vorbau_setzen(&[v]).unwrap();
    let [t] = &lasten(&p.doc, &p.book)[..] else { panic!("Ein Eintrag") };
    assert!(t.contains("Eigenlast noch offen") && t.contains("Anschluss 2,40 m"), "{t}");
    let v = Vordach { eigenlast: Some(Wert { wert: 0.5, beleg: beleg() }), ..vordach(&p) };
    p.vorbau_setzen(&[vor(v)]).unwrap();
    // 0,5 kN/m² · 2,891 m².
    let t = &lasten(&p.doc, &p.book)[0];
    assert!(t.contains("zusammen 1,45 kN") && t.contains("Synthetischer Prüfwert"), "{t}");
}

#[test]
fn grundriss_schnitt_ansicht_und_3d_zeigen_dieselben_masse() {
    let p = abnahme();
    let s = stand(&p, "garten-1");
    // Schnitt in der Mitte von Norden nach Süden trifft beide Dächer.
    let figuren = schnitt(&p.doc, &p.book, pt(5.3, -2.), pt(5.3, 12.));
    let boden = p.book.house.as_ref().unwrap().z(0);
    // Die tiefste Kante eines Dachs ist seine Unterkante vorn. Rinne und
    // Fallrohr sind aus Metall und hängen tiefer.
    let vorn = |von: f64, bis: f64| {
        let dach = figuren.iter().filter(|q| q.1 != Farbe::Metall.zahl()).flat_map(|q| &q.0);
        let dach = dach.filter(|q| q[0] > von && q[0] < bis).copied();
        dach.min_by(|a, b| a[1].total_cmp(&b[1])).unwrap()
    };
    let (v, g) = (vorn(0., 3.), vorn(9., 14.));
    near(v[0], 2. - 1.2, "Vorderkante Vordach");
    near(v[1] - boden, 2.295014, "V6 im Schnitt");
    near(g[0], 2. + 11., "Vorderkante Wintergarten");
    near(g[1] - boden, 2.2, "Traufe im Schnitt");
    // Die Rinne ist 10 cm tief und hängt vor der Vorderkante.
    let rinne = figuren.iter().flat_map(|q| &q.0).map(|q| q[0]).reduce(f64::min).unwrap();
    near(rinne, 2. - 1.2 - 0.1, "Rinne im Schnitt");
    // 3D: dieselben Kanten, und das Glasdach beginnt am Anschluss.
    let mut punkte = Vec::new();
    flaechen(&p.doc, &p.book, 0., None, true, |t, _| punkte.extend(t));
    let am_haus = punkte.iter().filter(|q| q.0.y > 7.99 && (q.0.y - 8.).abs() < 1e-6).map(|q| q.1);
    near(am_haus.fold(f64::NEG_INFINITY, f64::max) - boden, 2.65, "Anschluss in 3D");
    let y = |f: fn(f64, f64) -> f64| punkte.iter().map(|q| q.0.y).reduce(f).unwrap();
    near(y(f64::min), -1.2 - 0.1, "Rinne in 3D");
    // Die 10 cm hohen Profile stehen senkrecht zum Glas. Oben ragen sie um
    // 0,10 · 0,45 / 3,033562 weiter vor als unten.
    near(y(f64::max), 11. + 0.1 * 0.45 / 3.033562, "Vorderkante in 3D");
    // Ohne Deckel bleibt nur das Vordach stehen.
    let mut offen = Vec::new();
    flaechen(&p.doc, &p.book, 0., None, false, |t, _| offen.extend(t));
    assert!(!offen.is_empty() && offen.iter().all(|q| q.0.y < TOL));
    // Südansicht: volle Breite des Wintergartens, das Vordach ist verdeckt.
    let sued = ansicht(&p.doc, &p.book, |q| (q.x, q.y));
    let x = |f: fn(f64, f64) -> f64| sued.iter().flat_map(|q| &q.0).map(|q| q[0]).reduce(f).unwrap();
    near(x(f64::min), 3., "links");
    near(x(f64::max), 7., "rechts");
    let nord = ansicht(&p.doc, &p.book, |q| (-q.x, -q.y));
    assert!(!nord.is_empty() && nord.iter().flat_map(|q| &q.0).all(|q| q[0] > -6.2 - TOL && q[0] < -3.8 + TOL));
    assert!(s.koerper.iter().any(|k| k.farbe == Farbe::Glas));
    // Planblatt und Fassadenblatt lassen sich zeichnen.
    crate::planblatt::grundriss(&p.doc, &p.book, &p.book.meta, 0).unwrap();
}

#[test]
fn ifc_schreibt_beide_daecher() {
    let (mit, ohne) = (abnahme(), haus());
    for schema in crate::ifc_schema::Schema::ALLE {
        let zaehlen = |p: &Plan| {
            let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap();
            (t.matches("=IFCROOF(").count(), t.contains("RoomHeated"), t.contains("canopy") || t.contains("Vordach Eingang"))
        };
        let (vorher, nachher) = (zaehlen(&ohne), zaehlen(&mit));
        assert_eq!(nachher.0, vorher.0 + 2, "{schema:?}");
        assert!(nachher.1 && nachher.2 && !vorher.1);
    }
}

/// Projekte ohne Vorbauten bleiben byteweise, wie sie waren.
#[test]
fn alte_projekte_bleiben_lesbar() {
    let p = haus();
    let text = serde_json::to_string(&p.book).unwrap();
    assert!(!text.contains("vorbauten"));
    let b: Book = serde_json::from_str(&text).unwrap();
    assert!(b.vorbauten.is_empty());
    assert!(auswerten(&p.doc, &b).is_empty() && raumformen(&p.doc, &b).is_empty());
    // Fremde Felder fallen auf, statt still verloren zu gehen.
    assert!(serde_json::from_str::<Vorbauten>(r#"{"unsinn":1}"#).is_err());
}

#[test]
fn lueftung_und_sonnenschutz_gehoeren_zur_verglasung() {
    let mut p = haus();
    let mut a = angabe(&p);
    a.dach.lueftung = vec![[2, 1], [3, 1]];
    a.dach.sonnenschutz = Some(glas::Sonnenschutz::Aussen);
    p.vorbau_setzen(&[garten(a.clone())]).unwrap();
    let g = werte(&p, "garten-1").glas.unwrap();
    assert_eq!(g.fluegel, 2);
    // Ein Feld: (4,00 − 0,16 − 0,18)/4 = 0,915 m breit.
    near(g.fluegelflaeche, 2. * 0.915 * (3.033562 - 0.16 - 0.06) / 2., "Flügelfläche");
    assert!(g.behang > 0.);
    a.dach.lueftung = vec![[5, 1]];
    assert!(p.vorbau_setzen(&[garten(a)]).is_err(), "Das Feld gibt es nicht");
}
