//! Deckenwerkzeug: Kontur, Raum per Klick, Öffnung, Gefälle, Typwechsel,
//! Rücknahme, Speichern und Darstellung. Nur synthetische Beispiele.
use super::super::{ansicht, dialog, Auftrag, Decken, Rolle};
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}

/// Raum 6 × 4 m auf Wandachsen, Wände 0,30 m.
fn raum() -> Doc {
    let p = [Pt::new(2., 2.), Pt::new(8., 2.), Pt::new(8., 6.), Pt::new(2., 6.)];
    let mut d = Doc::default();
    for i in 0..4 {
        d.items.push(Item {
            id: i as u32 + 1,
            kind: Kind::Wall,
            a: p[i],
            b: p[(i + 1) % 4],
            thick: 0.3,
            height: 2.8,
            ..Default::default()
        });
    }
    d
}

fn plan() -> Plan {
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.replace(raum(), "Deckenprobe");
    p
}

#[test]
fn rechteck_mit_getippter_breite_und_tiefe() {
    let mut w = Werkzeug::default();
    assert!(w.setzen(Pt::new(1., 1.), 0.1).is_none());
    // Zeiger links unterhalb: das Rechteck wächst in diese Richtung.
    assert!(w.tippen("4"));
    assert!(w.tippen(";2,5"));
    assert!(!w.tippen("x"));
    let p = w.punkt(Pt::new(0., 0.)).unwrap();
    assert_eq!(p, Pt::new(-3., -1.5));
    let k = w.setzen(p, 0.1).unwrap();
    near(crate::platte::flaeche(&k), 10.);
    assert!(crate::platte::signed(&k) > 0.);
    assert!(w.punkte.is_empty() && w.eingabe.is_empty());
}

#[test]
fn polygon_schliesst_am_startpunkt_und_ist_gegen_den_uhrzeigersinn() {
    let mut w = Werkzeug {
        modus: Modus::Polygon,
        ..Default::default()
    };
    // Im Uhrzeigersinn gezeichnet.
    for q in [Pt::new(0., 0.), Pt::new(0., 3.), Pt::new(4., 3.), Pt::new(4., 0.)] {
        assert!(w.setzen(q, 0.05).is_none());
    }
    let k = w.setzen(Pt::new(0.02, 0.01), 0.05).unwrap();
    assert_eq!(k.len(), 4);
    assert!(crate::platte::signed(&k) > 0.);
    near(crate::platte::flaeche(&k), 12.);
    // Länge und Winkel vom letzten Punkt aus.
    w.setzen(Pt::new(0., 0.), 0.05);
    w.tippen("2<90");
    let p = w.punkt(Pt::new(5., 5.)).unwrap();
    near(p.x, 0.);
    near(p.y, 2.);
    // Zwei Punkte schließen kein Polygon.
    w.setzen(p, 0.05);
    assert!(w.schliessen().is_none());
}

#[test]
fn raum_per_klick_bis_innenseite_oder_wandachse() {
    let d = raum();
    let innen = raum_kontur(&d, Pt::new(5., 4.), false).unwrap();
    near(crate::platte::flaeche(&innen), 5.7 * 3.7);
    let achse = raum_kontur(&d, Pt::new(5., 4.), true).unwrap();
    near(crate::platte::flaeche(&achse), 24.);
    assert!(raum_kontur(&d, Pt::new(20., 20.), false).is_none());
}

#[test]
fn decke_im_raum_oeffnung_gefaelle_typwechsel_und_ruecknahme() {
    let mut p = plan();
    let leer = p.book.clone();
    p.decke_starten();
    assert!(p.decke_aktiv());
    p.decke.modus = Modus::Raum;
    let k = raum_kontur(&p.doc, Pt::new(5., 4.), false).unwrap();
    p.decke_abschliessen(k).unwrap();
    let d = p.book.decken.get(1).unwrap().clone();
    assert_eq!(p.decke.gewaehlt, Some(1));
    // Ohne Gebäude liegt der Fertigfußboden auf 0.
    near(d.unterkante + d.typ.dicke(), 0.);
    assert_eq!(decke_bei(&p.book.decken, 0, Pt::new(5., 4.)), Some(1));
    let mit_decke = p.book.clone();

    // Öffnung nur im Bodenaufbau, als Rechteck mit getipptem Maß.
    let boden: Vec<usize> = (0..d.schichten())
        .filter(|&i| d.typ.schichten[i].rolle > Rolle::Tragschicht)
        .collect();
    p.decke_oeffnung_starten(1, Some(boden.clone()));
    p.decke.setzen(Pt::new(3., 3.), 0.05);
    p.decke.tippen("1;0,8");
    let q = p.decke.punkt(Pt::new(5., 5.)).unwrap();
    let o = p.decke.setzen(q, 0.05).unwrap();
    p.decke_abschliessen(o).unwrap();
    let d = p.book.decken.get(1).unwrap().clone();
    assert_eq!(d.oeffnungen.len(), 1);
    assert_eq!(d.oeffnungen[0].schichten.as_deref(), Some(&boden[..]));
    let trag = d.typ.finde(Rolle::Tragschicht, 0).unwrap();
    let estrich = d.typ.finde(Rolle::Estrich, 0).unwrap();
    let m = super::super::geometrie::mengen(&d).unwrap();
    near(m[trag].flaeche, 5.7 * 3.7);
    near(m[estrich].flaeche, 5.7 * 3.7 - 0.8);

    // Gefälle 1,5 % nach rechts steigend im Estrich.
    let g = dialog::gefaelle(&d, estrich, Pt::new(1., 0.), 1.5).unwrap();
    near(g.tiefpunkt.x, 2.15);
    Auftrag::Gefaelle { decke: 1, schicht: estrich, gefaelle: Some(g) }
        .ausfuehren(&mut p)
        .unwrap();
    let d = p.book.decken.get(1).unwrap().clone();
    let m = super::super::geometrie::mengen(&d).unwrap();
    near(m[estrich].dicke_max - m[estrich].dicke_min, 0.015 * 5.7);

    // Typwechsel behält Öffnung und Gefälle über die Rolle.
    let anderer = super::super::deckentypen().iter().find(|t| t.id != d.typ.id).unwrap();
    Auftrag::Typ { decke: 1, typ: anderer.id.clone() }.ausfuehren(&mut p).unwrap();
    let d2 = p.book.decken.get(1).unwrap();
    assert_eq!(d2.typ.id, anderer.id);
    assert_eq!(d2.oeffnungen.len(), 1);
    assert_eq!(d2.gefaelle.len(), 1);
    assert_eq!(d2.typ.schichten[d2.gefaelle[0].schicht].rolle, Rolle::Estrich);

    // Jeder Auftrag ist ein Schritt. Drei zurück ergibt die Decke ohne Öffnung.
    for _ in 0..3 {
        p.apply_step(false).unwrap();
    }
    assert_eq!(p.book.decken, mit_decke.decken);
    p.apply_step(false).unwrap();
    assert_eq!(p.book.decken, leer.decken);
    p.apply_step(true).unwrap();
    assert_eq!(p.book.decken, mit_decke.decken);
}

#[test]
fn randstreifen_an_waenden_als_ein_schritt() {
    let mut p = plan();
    let k = raum_kontur(&p.doc, Pt::new(5., 4.), false).unwrap();
    p.decke_abschliessen(k).unwrap();
    let d = p.book.decken.get(1).unwrap().clone();
    let liste = dialog::raender_an_waenden(&d, &p.doc, 0.01);
    // Vier Kanten an Wänden, je Estrich und Trittschalldämmung.
    let schichten = d
        .typ
        .schichten
        .iter()
        .filter(|s| matches!(s.rolle, Rolle::Estrich | Rolle::Trittschall))
        .count();
    assert_eq!(liste.len(), 4 * schichten);
    let schritte = p.back.len();
    Auftrag::ausfuehren_alle(&liste, &mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let d = p.book.decken.get(1).unwrap();
    assert!(d.raender.iter().all(|r| r.wand.is_some()));
    let m = super::super::geometrie::mengen(d).unwrap();
    let estrich = d.typ.finde(Rolle::Estrich, 0).unwrap();
    near(m[estrich].flaeche, 5.68 * 3.68);
    assert!(m[estrich].randstreifen > 18.);
    // Ein ungültiger Auftrag in der Liste ändert nichts.
    let vorher = p.book.clone();
    let falsch = vec![
        liste[0].clone(),
        Auftrag::Rand {
            decke: 1,
            rand: Rand { kante: 99, schicht: 0, art: Randart::Randstreifen { dicke: 0.01 }, wand: None },
        },
    ];
    assert!(Auftrag::ausfuehren_alle(&falsch, &mut p).is_err());
    assert_eq!(p.book, vorher);
}

use super::super::{Rand, Randart};

#[test]
fn speichern_und_wieder_oeffnen() {
    let mut p = plan();
    let k = raum_kontur(&p.doc, Pt::new(5., 4.), true).unwrap();
    p.decke_abschliessen(k).unwrap();
    let (doc, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(doc, p.doc);
    assert_eq!(book.decken, p.book.decken);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.decken, p.book.decken);
    // Eine beschädigte Decke wird beim Öffnen abgelehnt.
    let mut kaputt = p.book.clone();
    kaputt.decken.liste.get_mut(&1).unwrap().kontur.truncate(2);
    assert!(crate::detail::decode(crate::detail::encode(&p.doc, &kaputt).as_bytes()).is_err());
}

#[test]
fn darstellung_in_3d_schnitt_und_mengenauszug() {
    let mut p = plan();
    let k = raum_kontur(&p.doc, Pt::new(5., 4.), false).unwrap();
    p.decke_abschliessen(k).unwrap();
    let d = p.book.decken.get(1).unwrap().clone();
    let mut dreiecke = 0;
    let mut zmin = f64::INFINITY;
    ansicht::flaechen(&p.book, 0., None, |t, _| {
        dreiecke += 1;
        zmin = zmin.min(t.iter().map(|q| q.1).fold(f64::INFINITY, f64::min));
    });
    // Je Schicht oben und unten zwei Dreiecke, vier Seiten mit je zwei.
    assert_eq!(dreiecke, d.schichten() * (2 + 2 + 8));
    near(zmin, d.unterkante + ansicht::ANZEIGE_VERSATZ);
    let mut andere = 0;
    ansicht::flaechen(&p.book, 0., Some(1), |_, _| andere += 1);
    assert_eq!(andere, 0);
    let s = ansicht::schnitt(&p.book, Pt::new(0., 4.), Pt::new(10., 4.));
    assert_eq!(s.len(), d.schichten());
    near(s[0].0[0][0], 2.15);
    near(s[0].0[1][0], 7.85);
    let z = ansicht::mengenzeilen(&p.book);
    assert_eq!(z.len(), d.schichten());
    let summe: f64 = z.iter().map(|z| (z.brutto - z.abzug) * z.dicke).sum();
    near(summe, 5.7 * 3.7 * d.typ.dicke());
    // Der Mengenauszug enthält die Zeilen.
    let t = crate::mengen::tables(&p.doc, &p.book, &crate::ausgabe::Meta::default());
    let text = format!("{:?}", t[1].rows);
    assert!(text.contains("D-01 Estrich"), "{text}");
}

#[test]
fn geschossplatte_abbilden_ohne_bestehendes_zu_aendern() {
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.sample_house();
    let haus = p.book.house.clone();
    let ebene = p.book.index();
    p.decke_aus_geschossplatte().unwrap();
    assert_eq!(p.book.house, haus);
    let d = p.book.decken.liste.values().next().unwrap();
    assert_eq!(d.ebene, ebene);
    let h = haus.unwrap();
    near(d.unterkante + d.typ.dicke(), h.z(ebene));
    near(crate::platte::flaeche(&d.kontur), crate::platte::flaeche(&h.levels[ebene].plate.outline));
    assert_eq!(Decken::default().pruefe(1), Ok(()));
}
