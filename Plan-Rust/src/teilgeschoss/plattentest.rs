//! BIM-11 · Die Geschossplatte ist unter Luftraum und Rücksprung offen, auch
//! ohne mehrschichtige Decke: Mengen und Schnitt. Das 3D-Bild prüft
//! `raum::luftraum`. Dazu das Treppenziel für BIM-16.
use super::platte;
use super::{treppenziel, Art, Auftrag};
use crate::app::Plan;
use crate::kern::Pt;
use eframe::egui::Context;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}
/// Musterhaus mit zwei Geschossen und ohne mehrschichtige Decken.
pub(crate) fn haus_ohne_decken() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    let (doc, book) = (p.doc.clone(), p.book.clone());
    p.load_project(doc, book, "Luftraum");
    p.notice = None;
    assert!(p.book.decken.liste.is_empty());
    p
}

#[test]
fn geschossplatte_ist_in_mengen_und_schnitt_offen() {
    let mut p = haus_ohne_decken();
    let umriss = p.book.house.as_ref().unwrap().levels[1].plate.outline.clone();
    let meta = Default::default();
    let vorher = crate::mengen::totals(&p.doc, &p.book, &meta, 2);
    let (a, b) = (Pt::new(-1., 1.5), Pt::new(12., 1.5));
    let profil = crate::schnitt::berechne(&p.doc, a, b);
    let bild_vorher = crate::schnittbild::canvas(&p.doc, &p.book, &profil, None).0.marks.len();
    nah(platte::abzug(&p.book, 1, &umriss), 0.);

    Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: rechteck(0.5, 0.5, 4., 2.5) }
        .ausfuehren(&mut p)
        .unwrap();
    assert!(super::kontrolle(&p.book).iter().all(|b| !b.offen), "keine Warnung mehr ohne Mehrschichtdecke");
    // Mengen: 7 m² weniger Platte im Obergeschoss, das Erdgeschoss bleibt.
    nah(platte::abzug(&p.book, 1, &umriss), 7.);
    nah(platte::abzug(&p.book, 0, &umriss), 0.);
    let nachher = crate::mengen::totals(&p.doc, &p.book, &meta, 2);
    assert_ne!(vorher, nachher, "Plattenfläche und Volumen ohne den Luftraum");
    let zeile = crate::mengen::tables(&p.doc, &p.book, &meta)
        .iter()
        .flat_map(|t| t.rows.clone())
        .any(|r| r.iter().any(|z| z.starts_with("7,0000") || z.starts_with("7.0000")));
    assert!(zeile, "Abzug in der Plattenzeile");
    // Schnitt: Die Platte endet am Luftraum und beginnt dahinter wieder.
    let ganz = crate::platte::strecken(&umriss, a, b);
    let offen = platte::strecken(&p.book, 1, ganz.clone(), a, b);
    assert_eq!((ganz.len(), offen.len()), (1, 2));
    nah(offen[0].1, 1.5);
    nah(offen[1].0, 5.);
    assert_eq!(platte::strecken(&p.book, 0, ganz.clone(), a, b), ganz);
    let bild = crate::schnittbild::canvas(&p.doc, &p.book, &profil, None).0.marks.len();
    assert_ne!(bild, bild_vorher, "der Gebäudeschnitt zeichnet die Platte in zwei Teilen");

    // Rücksprung über den Rand: Nur der Teil innerhalb der Platte zählt.
    Auftrag::Bereich { art: Art::Ruecksprung, ebene: 0, bis: None, kontur: rechteck(-1., 6., 3., 9.) }
        .ausfuehren(&mut p)
        .unwrap();
    let ab = platte::abzug(&p.book, 1, &umriss);
    assert!(ab > 7.5 && ab < 7. + 12., "{ab}");
    let teile = platte::ringe(&umriss, None, &platte::loecher(&p.book, 1));
    assert_eq!(teile.len(), 1);
    assert_eq!(teile[0].len(), 2, "Außenrand mit Rücksprung und ein Loch für den Luftraum");
    assert!(teile[0][0].len() > umriss.len());
    // Strg+Z schließt die Platte wieder.
    p.history(false);
    p.history(false);
    nah(platte::abzug(&p.book, 1, &umriss), 0.);
    assert_eq!(crate::mengen::totals(&p.doc, &p.book, &meta, 2), vorher);
}

#[test]
fn treppenziel_nennt_hoehe_und_deckendurchgang() {
    let mut p = super::tests::haus(2);
    let typ = crate::platte::decke::werkzeug::STANDARDTYP.to_string();
    Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 1.4, name: String::new(), typ: typ.clone() }
        .ausfuehren(&mut p)
        .unwrap();
    Auftrag::Teilgeschoss { ebene: 1, kontur: rechteck(0.5, 0.5, 4., 2.5), versatz: -0.7, name: String::new(), typ }
        .ausfuehren(&mut p)
        .unwrap();
    let h = super::Hoehen::aus(&p.book);
    let z = treppenziel(&p.book, 0, 1).unwrap();
    nah(z.hoehe, 1.4);
    assert_eq!((z.ebene, z.durch_decke), (0, false));
    let z = treppenziel(&p.book, 0, 2).unwrap();
    nah(z.hoehe, h.z(1) - h.z(0) - 0.7);
    assert_eq!((z.ebene, z.durch_decke), (1, true));
    assert!(treppenziel(&p.book, 0, 9).unwrap_err().contains("gibt es nicht"));
    assert!(treppenziel(&p.book, 1, 1).unwrap_err().contains("erreicht es nicht"));
    assert!(treppenziel(&p.book, 1, 2).unwrap_err().contains("mindestens"));
}

#[test]
fn kontur_folgt_der_verschobenen_wand_und_kote_im_schnitt() {
    use crate::kern::Kind;
    let mut p = super::tests::haus(2);
    // Luftraum auf der Kontur des Raums bei (2,5 | 1,5).
    let raum = crate::raeume::erkennen(&p.doc)
        .into_iter()
        .find(|r| super::innen(&r.punkte, Pt::new(2.5, 1.5)))
        .expect("Raum im Musterhaus")
        .punkte;
    Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: raum.clone() }
        .ausfuehren(&mut p)
        .unwrap();
    let vorher = p.book.teilebenen.bereiche[&1].flaeche();
    // Die Wand rechts vom Raum wandert samt allen Anschlüssen 30 cm nach rechts.
    let rand = raum.iter().map(|q| q.x).fold(f64::MIN, f64::max);
    let achse = p
        .doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall && (i.a.x - i.b.x).abs() < 1e-9 && i.a.x > rand)
        .map(|i| i.a.x)
        .fold(f64::MAX, f64::min);
    assert!(achse - rand < 0.5, "Wandachse neben dem Raum: {achse} / {rand}");
    let mut neu = p.doc.clone();
    for i in &mut neu.items {
        for q in [&mut i.a, &mut i.b] {
            if (q.x - achse).abs() < 1e-6 {
                q.x += 0.3;
            }
        }
    }
    let mut book = p.book.clone();
    assert_eq!(super::folgen::nachfuehren(&p.doc, &neu, &mut book, 0), 1);
    let b = &book.teilebenen.bereiche[&1];
    assert!(b.flaeche() > vorher + 0.5, "{} > {vorher}", b.flaeche());
    let og = book.decken.auf_ebene(1).flat_map(|d| d.oeffnungen.iter()).next().unwrap();
    nah(crate::platte::flaeche(&og.kontur), b.flaeche());
    // Eine frei gezeichnete Kontur bleibt stehen, ebenso ein anderes Geschoss.
    let mut frei = p.book.clone();
    frei.teilebenen.bereiche.get_mut(&1).unwrap().kontur = rechteck(0.5, 0.5, 4., 2.5);
    assert_eq!(super::folgen::nachfuehren(&p.doc, &neu, &mut frei, 0), 0);
    assert_eq!(super::folgen::nachfuehren(&p.doc, &neu, &mut p.book.clone(), 1), 0);
    // Über die Zeichnung: ein Schritt, Strg+Z stellt Wand und Luftraum zurück.
    p.commit(neu);
    assert!(p.book.teilebenen.bereiche[&1].flaeche() > vorher + 0.5, "{:?}", p.notice);
    p.history(false);
    nah(p.book.teilebenen.bereiche[&1].flaeche(), vorher);

    // Höhenkote der Halbebene im Schnitt.
    Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 1.4, name: String::new(), typ: crate::platte::decke::werkzeug::STANDARDTYP.into() }
        .ausfuehren(&mut p)
        .unwrap();
    let (a, b) = (Pt::new(5., 6.), Pt::new(10., 6.));
    let koten = super::ansicht::schnittkoten(&p.book, a, b);
    assert_eq!(koten.len(), 1);
    nah(koten[0].0, 2.5);
    nah(koten[0].1, super::Hoehen::aus(&p.book).z(0) + 1.4);
    assert!(koten[0].2.starts_with("TG-01"), "{}", koten[0].2);
    let profil = crate::schnitt::berechne(&p.doc, a, b);
    let bild = crate::schnittbild::canvas(&p.doc, &p.book, &profil, None).0;
    assert!(bild.marks.iter().any(|m| matches!(m, crate::papier::Mark::Text(_, t, ..) if t.starts_with("TG-01"))));
}

/// Die Höhenkote steht je Halbebene genau einmal im Schnitt, gleich wie viele
/// Stützen der Schnitt trifft. Jede Stütze wird einmal gezeichnet.
#[test]
fn hoehenkote_und_stuetzen_stehen_je_einmal_im_schnitt() {
    use crate::papier::Mark;
    let mut p = super::tests::haus(2);
    Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 1.4, name: String::new(), typ: crate::platte::decke::werkzeug::STANDARDTYP.into() }
        .ausfuehren(&mut p)
        .unwrap();
    let (a, b) = (Pt::new(0.5, 6.), Pt::new(10., 6.));
    let profil = crate::schnitt::berechne(&p.doc, a, b);
    let doc = p.doc.clone();
    let zaehlen = |book: &crate::detail::Book| {
        let bild = crate::schnittbild::canvas(&doc, book, &profil, None).0;
        let koten = bild.marks.iter().filter(|m| matches!(m, Mark::Text(_, t, ..) if t.starts_with("TG-01"))).count();
        let flaechen = bild.marks.iter().filter(|m| matches!(m, Mark::Poly(..))).count();
        (koten, flaechen)
    };
    let ohne = zaehlen(&p.book);
    assert_eq!(ohne.0, 1, "Kote auch ohne Stützen");
    // Zwei Stützen in der Schnittlinie.
    crate::stuetze::Auftrag::aus_json(
        r#"{"auftrag":"raster","ebene":0,"typ":"S-STB30","ursprung":{"x":2,"y":6},"nx":2,"ny":1,"dx":2,"dy":2}"#,
    )
    .unwrap()
    .ausfuehren(&mut p)
    .unwrap();
    let stuetzen = crate::stuetze::ansicht::schnitt(&p.book, a, b).len();
    assert!(stuetzen >= 2, "{stuetzen}");
    let mit = zaehlen(&p.book);
    assert_eq!(mit.0, 1, "Kote nicht je Stütze wiederholt");
    assert_eq!(mit.1 - ohne.1, stuetzen, "jede Stütze einmal");
    // Derselbe Aufbau ohne Gebäude: der einfache Schnitt.
    let mut flach = p.book.clone();
    flach.house = None;
    if !super::ansicht::schnittkoten(&flach, a, b).is_empty() {
        let mut leer = flach.clone();
        leer.tragwerk = Default::default();
        let (m, o) = (zaehlen(&flach), zaehlen(&leer));
        assert_eq!((m.0, o.0), (1, 1));
        assert_eq!(m.1 - o.1, crate::stuetze::ansicht::schnitt(&flach, a, b).len());
    }
}

/// Der Raumstempel im Schnitt nennt die Fläche mit Boden, wie der Grundriss.
#[test]
fn raumflaeche_im_schnitt_ohne_luftraum() {
    use crate::papier::Mark;
    let mut p = haus_ohne_decken();
    let profil = crate::schnitt::berechne(&p.doc, Pt::new(-1., 1.5), Pt::new(12., 1.5));
    let flaeche = |p: &Plan| {
        let h = p.book.house.as_ref().unwrap();
        let rooms = super::raeume(h.doc(&p.doc, 1), &p.book, 1);
        rooms.into_iter().find(|r| super::innen(&r.punkte, Pt::new(2.5, 1.5))).unwrap().flaeche
    };
    let zaehlen = |p: &Plan, a: f64| {
        let text = format!("{a:.2} m²").replace('.', ",");
        let bild = crate::schnittbild::canvas(&p.doc, &p.book, &profil, None).0;
        bild.marks.iter().filter(|m| matches!(m, Mark::Text(_, t, ..) if *t == text)).count()
    };
    let alt = flaeche(&p);
    let vorher = zaehlen(&p, alt);
    assert!(vorher > 0, "{alt}");
    Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: rechteck(2., 1., 3., 1.4) }
        .ausfuehren(&mut p)
        .unwrap();
    let neu = flaeche(&p);
    nah(neu, alt - 0.4);
    assert_eq!((zaehlen(&p, alt), zaehlen(&p, neu)), (vorher - 1, 1));
}
