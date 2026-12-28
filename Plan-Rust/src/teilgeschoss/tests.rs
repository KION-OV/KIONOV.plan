//! BIM-11 · Abnahmefall Zwischenpodest in zwei Schnitten, Luftraum über zwei
//! Geschosse mit Flächen, Rücksprung, Rücknahme, Speichern und Laden, alter
//! Bestand und abgelehnte Eingaben.
use super::ansicht::{flaechen, podest_im_schnitt, schnitt, summe};
use super::{kontrolle, podesthoehe, Art, Auftrag, Hoehen, Teilebenen, Ziel};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Pt;
use crate::platte::decke;
use crate::treppe::form::{Entwurf, Form};
use crate::treppe::Stair;
use eframe::egui::Context;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}

/// Musterhaus mit `geschosse` Ebenen und je einer mehrschichtigen Decke auf
/// dem Umriss der Geschossplatte.
pub(super) fn haus(geschosse: usize) -> Plan {
    haus_in(&Context::default(), geschosse)
}
pub(super) fn haus_in(ctx: &Context, geschosse: usize) -> Plan {
    let mut p = Plan::new(ctx);
    p.sample_house();
    let mut book = p.book.clone();
    for _ in 2..geschosse {
        book.house.as_mut().unwrap().add(&p.doc, true).unwrap();
    }
    let doc = p.doc.clone();
    p.load_project(doc, book, "Split-Level");
    p.perspective = false;
    p.notice = None;
    for ebene in 0..geschosse {
        let h = p.book.house.as_ref().unwrap();
        let typ = decke::deckentyp(decke::werkzeug::STANDARDTYP).unwrap();
        decke::Auftrag::Anlegen {
            ebene,
            typ: typ.id.clone(),
            kontur: decke::werkzeug::ausrichten(h.levels[ebene].plate.outline.clone()),
            unterkante: h.z(ebene) - typ.dicke(),
        }
        .ausfuehren(&mut p)
        .unwrap();
    }
    p
}

/// U-Treppe mit Podest am Musterantritt, wie im Treppentest von BIM-16.
pub(super) fn u_treppe(p: &mut Plan) {
    let h = p.book.house.as_ref().unwrap();
    let base = Stair::sample();
    let hoehe = h.z(1) - h.z(0);
    let n = (hoehe / 0.175).round() as usize;
    let e = Entwurf {
        start: base.start,
        richtung: base.axis(),
        breite: 1.0,
        treads: n - 1,
        auftritt: 0.63 - 2. * hoehe / n as f64,
        nach_links: false,
        erster: None,
        auge: 0.10,
    };
    let (knicke, end) = e.anlegen(Form::UPodest).unwrap();
    let mut s = Stair { rises: n, width: 1.0, end, ..base };
    s.art.form = Form::UPodest;
    s.art.knicke = knicke;
    s.optimize(h, crate::treppe::oeffnung::KOPFHOEHE).unwrap();
    crate::treppe::auftrag::Auftrag::Setzen { treppe: s }.ausfuehren(p).unwrap();
}

fn oeffnungen(p: &Plan, ebene: usize) -> Vec<String> {
    p.book
        .decken
        .auf_ebene(ebene)
        .flat_map(|d| d.oeffnungen.iter().map(|o| o.name.clone()))
        .filter(|n| super::verwaltet(n))
        .collect()
}

#[test]
fn abnahme_zwischenpodest_in_zwei_schnitten() {
    let mut p = haus(2);
    u_treppe(&mut p);
    let h = Hoehen::aus(&p.book);
    let podest = super::podestflaeche(&p.book, 0).expect("U-Treppe hat ein Podest");
    let (lo, hi) = crate::treppe::form::rahmen(&podest);
    let ph = podesthoehe(&p.book, 0).unwrap();
    assert!(ph > 1.0 && ph < h.z(1) - h.z(0) - 1.0, "Podest etwa auf halber Höhe: {ph}");

    // Halbebene als Winkel: westlich neben dem Podest und in der Flucht des
    // ersten Laufs dahinter. So trifft jeder der beiden Schnitte Podest und
    // Halbebene.
    let kontur = vec![
        Pt::new(lo.x - 3., lo.y - 1.2),
        Pt::new(hi.x, lo.y - 1.2),
        Pt::new(hi.x, lo.y),
        Pt::new(lo.x, lo.y),
        Pt::new(lo.x, hi.y),
        Pt::new(lo.x - 3., hi.y),
    ];
    let vorher = p.book.clone();
    Auftrag::Teilgeschoss { ebene: 0, kontur, versatz: 1.0, name: "Wohnebene".into(), typ: decke::werkzeug::STANDARDTYP.into() }
        .ausfuehren(&mut p)
        .unwrap();
    // Ein Schritt: Halbebene, Boden und Ausschnitt der EG-Decke.
    let t = p.book.teilebenen.teile[&1].clone();
    let boden = p.book.decken.get(t.decke.unwrap()).unwrap().clone();
    nah(boden.unterkante + boden.typ.dicke(), h.z(0) + 1.0);
    assert_eq!(oeffnungen(&p, 0), vec!["Teilgeschoss TG-01".to_string()]);
    assert!(boden.oeffnungen.is_empty(), "der eigene Boden bleibt geschlossen");

    // Noch nicht auf dem Podest: die Kontrolle bleibt still, bis gebunden wird.
    Auftrag::Podest { teil: 1, treppe: Some(0), nr: 0 }.ausfuehren(&mut p).unwrap();
    let t = p.book.teilebenen.teile[&1].clone();
    nah(t.versatz, ph);
    assert_eq!(t.podest, Some(0));
    let befunde = kontrolle(&p.book);
    assert!(befunde.iter().any(|b| !b.offen && b.ziel == Ziel::Teil(1)), "{befunde:?}");
    assert!(befunde.iter().all(|b| !b.offen), "{befunde:?}");
    nah(t.licht(&h), h.decke_unten(0) - h.z(0) - ph);

    // Schnitt 1 quer durch Podest und Halbebene (West–Ost).
    let y = (lo.y + hi.y) / 2.;
    let (a, b) = (Pt::new(lo.x - 3.5, y), Pt::new(hi.x + 0.5, y));
    let (pv, pb, pz) = podest_im_schnitt(&p.book, 0, a, b).expect("Schnitt 1 trifft das Podest");
    let s1 = schnitt(&p.book, a, b);
    assert_eq!(s1.len(), 1);
    let (id, tv, tb, tz) = s1[0];
    assert_eq!(id, 1);
    nah(tz, pz);
    nah(pz, h.z(0) + ph);
    nah(tv, 0.5);
    nah(tb, pv);
    nah(pb - pv, hi.x - lo.x);

    // Schnitt 2 längs durch den ersten Lauf, das Podest und die Halbebene
    // dahinter (Süd–Nord).
    let x = lo.x + 0.5;
    let (a, b) = (Pt::new(x, hi.y + 2.), Pt::new(x, lo.y - 1.7));
    let (pv, pb, pz2) = podest_im_schnitt(&p.book, 0, a, b).expect("Schnitt 2 trifft das Podest");
    let s2 = schnitt(&p.book, a, b);
    let (_, tv, tb, tz2) = s2[0];
    nah(pz2, pz);
    nah(tz2, pz);
    nah(pv, 2.);
    nah(pb, tv);
    nah(tb - tv, 1.2);
    // Der Boden steht auch in der gezeichneten Schnittansicht auf dieser Höhe.
    let gezeichnet = decke::ansicht::schnitt(&p.book, a, b);
    assert!(gezeichnet.iter().any(|(q, _)| (q[2][1] - pz).abs() < 1e-6), "Decke der Halbebene im Schnittbild");

    // Die Kontrolle meldet eine Halbebene, die neben dem Podest liegt.
    let mut schief = p.book.clone();
    schief.teilebenen.teile.get_mut(&1).unwrap().versatz += 0.1;
    assert!(kontrolle(&schief).iter().any(|b| b.offen && b.text.contains("neben dem Podest")));

    // Freie Höhe löst die Bindung, der Boden folgt.
    Auftrag::Versatz { teil: 1, versatz: -0.9 }.ausfuehren(&mut p).unwrap();
    let t = &p.book.teilebenen.teile[&1];
    assert_eq!(t.podest, None);
    let boden = p.book.decken.get(t.decke.unwrap()).unwrap();
    nah(boden.unterkante + boden.typ.dicke(), h.z(0) - 0.9);

    // Drei Schritte zurück: alles wie vor der Halbebene.
    for _ in 0..3 {
        p.history(false);
    }
    assert_eq!(p.book.teilebenen, vorher.teilebenen);
    assert_eq!(p.book.decken, vorher.decken);
    // Und wieder vor.
    for _ in 0..3 {
        p.history(true);
    }
    assert_eq!(p.book.teilebenen.teile[&1].versatz, -0.9);
}

#[test]
fn luftraum_ueber_zwei_geschosse_zaehlt_nur_am_boden() {
    let mut p = haus(3);
    let leer = flaechen(&p.doc, &p.book);
    assert_eq!(leer.len(), 3);
    let vorher = p.book.clone();
    let gesamt = summe(&p.doc, &p.book);
    assert!(crate::mengen::tables(&p.doc, &p.book, &Default::default()).iter().all(|t| t.title != "Ebenen und Lufträume"));

    // Luftraum 3,5 × 2 m im Arbeitszimmer, offen durch beide Decken darüber.
    // Der Agent sendet denselben Auftrag als JSON.
    let auftrag = Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: Some(2), kontur: rechteck(0.5, 0.5, 4., 2.5) };
    let json = serde_json::to_string(&auftrag).unwrap();
    assert!(json.contains("\"auftrag\":\"bereich\""), "{json}");
    let text = Auftrag::aus_json(&json).unwrap().ausfuehren(&mut p).unwrap();
    assert!(text.contains("L-01") && text.contains("2 Decken nachgeführt"), "{text}");
    assert!(oeffnungen(&p, 0).is_empty(), "der Boden im EG bleibt");
    assert_eq!(oeffnungen(&p, 1), vec!["Luftraum L-01".to_string()]);
    assert_eq!(oeffnungen(&p, 2), vec!["Luftraum L-01".to_string()]);

    let z = flaechen(&p.doc, &p.book);
    nah(z[0].abzug, 0.);
    nah(z[1].abzug, 7.);
    nah(z[2].abzug, 7.);
    nah(z[0].flaeche, leer[0].flaeche);
    nah(summe(&p.doc, &p.book), gesamt - 14.);
    // Raumstempel und Raumtabelle rechnen mit derselben Fläche.
    let h = p.book.house.as_ref().unwrap();
    let og: f64 = super::raeume(h.doc(&p.doc, 1), &p.book, 1).iter().map(|r| r.flaeche).sum();
    nah(og, z[1].zaehlt());
    let tabellen = crate::mengen::tables(&p.doc, &p.book, &Default::default());
    let eigene = tabellen.iter().find(|t| t.title == "Ebenen und Lufträume").expect("Flächentabelle");
    assert_eq!(eigene.rows.len(), 4);
    assert!(eigene.rows[1][5] == "7,00" && eigene.rows[0][5] == "0,00", "{:?}", eigene.rows);
    assert!(eigene.rows[3][1].contains("L-01"));
    let abzuege: Vec<&str> = tabellen[0].rows.iter().map(|r| r[5].as_str()).filter(|v| *v == "7,0000").collect();
    assert_eq!(abzuege.len(), 2, "Raumtabelle zieht den Luftraum in OG und 2. OG ab");
    // Die Deckenmengen kennen den Ausschnitt.
    let d1 = p.book.decken.auf_ebene(1).next().unwrap();
    let m = decke::geometrie::mengen(d1).unwrap();
    nah(m[0].flaeche, crate::platte::flaeche(&d1.kontur) - 7.);

    // Nur noch ein Geschoss hoch: die Decke im 2. OG schließt sich.
    Auftrag::Bis { bereich: 1, bis: 1 }.ausfuehren(&mut p).unwrap();
    assert!(oeffnungen(&p, 2).is_empty());
    nah(summe(&p.doc, &p.book), gesamt - 7.);
    p.history(false);
    assert_eq!(oeffnungen(&p, 2).len(), 1);

    // Eine neue Decke über dem Luftraum wird beim Anlegen ausgeschnitten.
    // Eine eigene Öffnung des Nutzers bleibt unberührt.
    let typ = decke::deckentyp(decke::werkzeug::STANDARDTYP).unwrap();
    decke::Auftrag::Anlegen { ebene: 1, typ: typ.id.clone(), kontur: rechteck(0.3, 0.3, 5., 3.), unterkante: 5. }
        .ausfuehren(&mut p)
        .unwrap();
    let neu = p.book.decken.liste.values().next_back().unwrap().clone();
    assert_eq!(neu.oeffnungen.len(), 1);
    assert_eq!(neu.oeffnungen[0].name, "Luftraum L-01");
    decke::Auftrag::Oeffnung {
        decke: neu.id,
        oeffnung: decke::Oeffnung { id: 0, name: "Schacht".into(), kontur: rechteck(4.2, 0.5, 4.8, 1.), schichten: None },
    }
    .ausfuehren(&mut p)
    .unwrap();
    decke::Auftrag::Entfernen { decke: neu.id }.ausfuehren(&mut p).unwrap();
    p.history(false);
    assert_eq!(p.book.decken.get(neu.id).unwrap().oeffnungen.len(), 2);
    p.history(false);
    p.history(false);

    // Speichern und Wiederöffnen.
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.teilebenen, p.book.teilebenen);
    assert_eq!(book.decken, p.book.decken);

    // Schließen und Strg+Z.
    Auftrag::Entfernen { ziel: Ziel::Bereich(1) }.ausfuehren(&mut p).unwrap();
    assert!(p.book.teilebenen.is_empty());
    assert_eq!(p.book.decken, vorher.decken);
    nah(summe(&p.doc, &p.book), gesamt);
    p.history(false);
    p.history(false);
    assert_eq!(p.book.teilebenen, vorher.teilebenen);
    assert_eq!(p.book.decken, vorher.decken);
}

#[test]
fn ruecksprung_am_rand_und_teilgeschoss_mit_eigener_flaeche() {
    let mut p = haus(2);
    let gesamt = summe(&p.doc, &p.book);
    // Rücksprung über die Südwestecke: Das Obergeschoss endet dort.
    Auftrag::Bereich { art: Art::Ruecksprung, ebene: 0, bis: None, kontur: rechteck(-1., 6., 3., 9.) }
        .ausfuehren(&mut p)
        .unwrap();
    assert_eq!(oeffnungen(&p, 1), vec!["Rücksprung R-01".to_string()]);
    let z = flaechen(&p.doc, &p.book);
    assert!(z[1].abzug > 4. && z[1].abzug < 6., "Raumfläche innerhalb der Wände: {}", z[1].abzug);
    nah(summe(&p.doc, &p.book), gesamt - z[1].abzug);
    let d = p.book.decken.auf_ebene(1).next().unwrap();
    nah(decke::geometrie::mengen(d).unwrap()[0].flaeche, crate::platte::flaeche(&d.kontur) - 6.);

    // Halbebene im Arbeitszimmer des EG: Der Raum zählt zur Halbebene.
    let plan_vorher = p.doc.clone();
    Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(0., 0., 5.6, 3.25), versatz: 0.7, name: String::new(), typ: decke::werkzeug::STANDARDTYP.into() }
        .ausfuehren(&mut p)
        .unwrap();
    let z2 = flaechen(&p.doc, &p.book);
    assert_eq!(z2.len(), 3);
    let (eg, tg) = (&z2[0], &z2[1]);
    assert_eq!((tg.teil, tg.raeume, tg.aus_kontur), (Some(1), 1, false));
    nah(eg.flaeche + tg.flaeche, z[0].flaeche);
    assert_eq!(eg.raeume + 1, z[0].raeume);
    let h = Hoehen::aus(&p.book);
    nah(tg.okff, h.z(0) + 0.7);
    nah(tg.licht, h.decke_unten(0) - h.z(0) - 0.7);
    nah(summe(&p.doc, &p.book), gesamt - z[1].abzug);
    // Wände bleiben im Geschoss und laufen durch die Halbebene.
    assert_eq!(p.doc, plan_vorher);

    // Entfernen nimmt den Boden mit und schließt die EG-Decke wieder.
    let boden = p.book.teilebenen.teile[&1].decke.unwrap();
    Auftrag::Entfernen { ziel: Ziel::Teil(1) }.ausfuehren(&mut p).unwrap();
    assert!(p.book.decken.get(boden).is_none());
    assert!(oeffnungen(&p, 0).is_empty());
}

#[test]
fn ungueltige_auftraege_aendern_nichts() {
    let mut p = haus(2);
    Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: rechteck(0.5, 0.5, 4., 2.5) }
        .ausfuehren(&mut p)
        .unwrap();
    let stand = p.book.clone();
    let typ = || decke::werkzeug::STANDARDTYP.to_string();
    for (a, teil) in [
        (Auftrag::Bereich { art: Art::Luftraum, ebene: 1, bis: None, kontur: rechteck(1., 1., 2., 2.) }, "Geschoss über"),
        (Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: rechteck(3., 1., 5., 2.) }, "überdeckt"),
        (Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: vec![Pt::new(0., 0.), Pt::new(1., 1.)] }, ""),
        (Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 0., name: String::new(), typ: typ() }, "Höhenversatz"),
        (Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 2.7, name: String::new(), typ: typ() }, "bleiben nur"),
        (Auftrag::Teilgeschoss { ebene: 5, kontur: rechteck(6., 5., 9., 7.), versatz: 1., name: String::new(), typ: typ() }, "gibt es nicht"),
        (Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 1., name: String::new(), typ: "XX".into() }, "unbekannt"),
        (Auftrag::Versatz { teil: 9, versatz: 1. }, "gibt es nicht"),
        (Auftrag::Podest { teil: 9, treppe: Some(0), nr: 0 }, "gibt es nicht"),
        (Auftrag::Bis { bereich: 1, bis: 4 }, "Geschoss über"),
        (Auftrag::Entfernen { ziel: Ziel::Bereich(7) }, "gibt es nicht"),
    ] {
        let e = a.ausfuehren(&mut p).expect_err(&format!("{a:?}"));
        assert!(e.contains(teil), "{a:?}: {e}");
        assert_eq!(p.book, stand, "{a:?}");
    }
    // Zwei Halbebenen dürfen sich nicht überdecken, ein Podest braucht eine Treppe.
    Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(6., 5., 9., 7.), versatz: 1., name: String::new(), typ: typ() }
        .ausfuehren(&mut p)
        .unwrap();
    let e = Auftrag::Teilgeschoss { ebene: 0, kontur: rechteck(8., 6., 10., 7.5), versatz: 0.5, name: String::new(), typ: typ() }
        .ausfuehren(&mut p)
        .unwrap_err();
    assert!(e.contains("überdeckt"), "{e}");
    let e = Auftrag::Podest { teil: 1, treppe: Some(0), nr: 0 }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("kein Podest"), "{e}");
    assert!(Auftrag::aus_json("{\"auftrag\":\"bereich\",\"ebene\":0,\"kontur\":[],\"fremd\":1}").is_err());
}

#[test]
fn alter_bestand_bleibt_unveraendert() {
    // Ohne Halbebenen und Lufträume steht nichts in der Datei.
    assert!(!serde_json::to_string(&Book::default()).unwrap().contains("teilebenen"));
    let (doc, book) = crate::wohnhaus::project().unwrap();
    let json = serde_json::to_string(&book).unwrap();
    assert!(!json.contains("teilebenen"));
    let wieder: Book = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&wieder).unwrap(), json);
    assert!(book.teilebenen.is_empty());
    assert_eq!(Teilebenen::default().pruefe(&Hoehen::aus(&book)), Ok(()));
    assert!(super::ansicht::tabelle(&doc, &book, &Default::default()).is_none());
    assert!(kontrolle(&book).is_empty());
    // Die Raumflächen stimmen mit der bisherigen Rechnung überein.
    let h = book.house.as_ref().unwrap();
    for ebene in 0..h.levels.len() {
        let alt = crate::raeume::mit_oeffnung(h.doc(&doc, ebene), Some(h), ebene);
        let neu = super::raeume(h.doc(&doc, ebene), &book, ebene);
        assert_eq!(alt.len(), neu.len());
        for (a, n) in alt.iter().zip(&neu) {
            assert_eq!(a.flaeche, n.flaeche);
        }
    }
    // Ein leeres Modell ändert keine Decke.
    let mut decken = book.decken.clone();
    assert_eq!(book.teilebenen.abgleichen(&mut decken), Ok(0));
    assert_eq!(decken, book.decken);
}

/// BIM-27: Eine Halbebene bindet an das Podest genau einer Treppe.
#[test]
fn podest_der_zweiten_treppe() {
    let mut p = haus(2);
    u_treppe(&mut p);
    let mut book = p.book.clone();
    book.house.as_mut().unwrap().stairs[0].nr = 1;
    let doc = p.doc.clone();
    p.load_project(doc, book, "Zweite Treppe");
    let k = crate::treppe::Kennung { lower: 0, nr: 1 };
    assert_eq!(podesthoehe(&p.book, 0), None);
    let ph = podesthoehe(&p.book, k).unwrap();
    let (lo, hi) = crate::treppe::form::rahmen(&super::podestflaeche(&p.book, k).unwrap());
    let kontur = rechteck(lo.x - 3., lo.y, lo.x, hi.y);
    Auftrag::Teilgeschoss { ebene: 0, kontur, versatz: 1.0, name: String::new(), typ: decke::werkzeug::STANDARDTYP.into() }
        .ausfuehren(&mut p)
        .unwrap();
    let e = Auftrag::Podest { teil: 1, treppe: Some(0), nr: 0 }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("Podest"), "{e}");
    Auftrag::Podest { teil: 1, treppe: Some(0), nr: 1 }.ausfuehren(&mut p).unwrap();
    let t = p.book.teilebenen.teile[&1].clone();
    assert_eq!(t.podesttreppe(), Some(k));
    nah(t.versatz, ph);
    // Die Nummer steht nur bei weiteren Treppen in der Datei.
    let mut erste = t.clone();
    erste.podest_nr = 0;
    assert!(serde_json::to_string(&t).unwrap().contains("podest_nr"));
    assert!(!serde_json::to_string(&erste).unwrap().contains("podest_nr"));
}
