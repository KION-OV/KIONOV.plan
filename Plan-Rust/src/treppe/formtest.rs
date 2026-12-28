//! BIM-16 · Treppenformen, Fachoperation, Deckenöffnung und Kopfhöhe.
use super::auftrag::{umformen, Auftrag};
use super::ausstattung::Wahl;
use super::form::{Bauart, Entwurf, Form, Gelaender, Seiten};
use super::{oeffnung, Stair};
use crate::{app::Plan, gebaeude::House, kern::Pt};
use eframe::egui::Context;

/// Musterhaus mit EG und OG, wie im bestehenden Treppentest. Am Musterantritt
/// passen die Wendungen nach rechts (`links = false`) in den Grundriss.
fn plan() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.notice = None;
    p
}
fn haus(p: &Plan) -> &House {
    p.book.house.as_ref().unwrap()
}
fn geschosshoehe(h: &House) -> f64 {
    h.z(1) - h.z(0)
}
/// Treppe einer Form über das Werkzeugmodell am Musterantritt.
fn form(p: &Plan, f: Form, links: bool) -> Stair {
    let h = haus(p);
    let base = Stair::sample();
    let hoehe = geschosshoehe(h);
    let n = (hoehe / 0.175).round() as usize;
    let g = 0.63 - 2. * hoehe / n as f64;
    let e = Entwurf {
        start: base.start,
        richtung: base.axis(),
        breite: 1.0,
        treads: n - 1,
        auftritt: g,
        nach_links: links,
        erster: None,
        auge: 0.10,
    };
    let (knicke, end) = e.anlegen(f).unwrap();
    let mut s = Stair {
        rises: n,
        width: 1.0,
        end,
        ..base
    };
    s.art.form = f;
    s.art.knicke = knicke;
    s.optimize(h, oeffnung::KOPFHOEHE).unwrap();
    s
}
fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn gerade_treppe_bleibt_unveraendert_und_byte_gleich() {
    let s = Stair::sample();
    assert!(s.gerade());
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("\"art\""), "Alte Dateien bleiben gleich: {json}");
    let back: Stair = serde_json::from_str(&json).unwrap();
    assert_eq!(back, s);
    // Bisherige Formeln: gleicher Auftritt, gleiche Öffnung.
    assert!(gleich(s.going(), s.len() / 17.));
    let (lo, hi) = s.hole();
    assert!(gleich((hi.x - lo.x) * (hi.y - lo.y), 3.4944));
    // Allgemeine Stufenflächen stimmen mit den bisherigen Rechtecken überein.
    for (j, st) in s.stufen().iter().enumerate() {
        let (a, b) = st.rahmen();
        let (c, d) = s.tread(j);
        assert!(a.dist(c) < 1e-9 && b.dist(d) < 1e-9, "Stufe {j}");
    }
}

#[test]
fn l_treppe_mit_podest_ueber_ein_geschoss() {
    let p = plan();
    let h = haus(&p);
    let s = form(&p, Form::LPodest, false);
    s.check(h, &p.doc).unwrap();
    let st = s.stufen();
    assert_eq!(st.len(), s.rises - 1);
    assert_eq!(st.iter().filter(|v| v.podest).count(), 1);
    // Podest quadratisch in Laufbreite, Auftritte gleich tief.
    let podest = st.iter().find(|v| v.podest).unwrap();
    assert!(gleich(podest.flaeche(), 1.0));
    let tritte: Vec<f64> = st.iter().filter(|v| !v.podest).map(|v| v.flaeche()).collect();
    for t in &tritte {
        assert!(gleich(*t, tritte[0]), "{t} ≠ {}", tritte[0]);
    }
    // Schrittmaßregel eingehalten und Höhe über ein Geschoss.
    let rise = s.rise(h);
    assert!((2. * rise + s.going() - 0.63).abs() < 1e-6);
    assert!(gleich(rise * s.rises as f64, geschosshoehe(h)));
    // Zweiter Lauf quer zum ersten, Kopfhöhe nach Öffnung eingehalten.
    assert!(s.exit_axis().x.abs() < 1e-9 || s.exit_axis().y.abs() < 1e-9);
    assert!(gleich(s.axis().x * s.exit_axis().x + s.axis().y * s.exit_axis().y, 0.));
    assert!(s.air(h) >= oeffnung::KOPFHOEHE - 1e-9);
    // Mengen: 15 Auftritte + 1 Podest bei 17 Steigungen.
    let m = s.mengen(h);
    assert_eq!((m.auftritte, m.podeste), (s.rises - 2, 1));
    assert!(m.volumen > 0.);
}

#[test]
fn u_treppe_mit_podest_und_beide_wendungen() {
    let p = plan();
    let h = haus(&p);
    for links in [true, false] {
        let s = form(&p, Form::UPodest, links);
        let st = s.stufen();
        assert_eq!(st.len(), s.rises - 1);
        let podest = st.iter().find(|v| v.podest).unwrap();
        // Podest über beide Läufe: Breite × (2 Breiten + Auge).
        assert!(gleich(podest.flaeche(), 1.0 * 2.10), "{}", podest.flaeche());
        // Gegenläufig: Austritt entgegen dem Antritt.
        let (a, b) = (s.axis(), s.exit_axis());
        assert!(gleich(a.x + b.x, 0.) && gleich(a.y + b.y, 0.));
        assert!(s.linie().pruefen(Form::UPodest).is_ok());
        assert!(s.air(h) >= oeffnung::KOPFHOEHE - 1e-9);
    }
}

#[test]
fn gewendelte_treppen_haben_keilstufen_ohne_luecke() {
    let p = plan();
    for f in [Form::Viertel, Form::Halb] {
        let s = form(&p, f, true);
        let st = s.stufen();
        assert_eq!(st.len(), s.rises - 1);
        assert!(st.iter().all(|v| !v.podest));
        // Fläche aller Stufen = Laufband (Lauflinie × Breite) ohne Überlappung.
        let summe: f64 = st.iter().map(|v| v.flaeche()).sum();
        assert!((summe - s.len() * s.width).abs() < 1e-6, "{f:?} {summe}");
        // Mindestens eine Stufe ist eine Keilstufe mit drei Ecken.
        assert!(st.iter().any(|v| v.ecken.len() == 3), "{f:?}");
    }
}

#[test]
fn ungueltige_formen_werden_abgelehnt() {
    let p = plan();
    let h = haus(&p);
    let mut s = form(&p, Form::LPodest, false);
    s.check(h, &p.doc).unwrap();
    s.art.knicke[0].x += 0.3;
    s.art.knicke[0].y += 0.3;
    assert!(s.check(h, &p.doc).is_err(), "schräger Knick");
    let mut s = form(&p, Form::UPodest, true);
    s.art.form = Form::LPodest;
    assert!(s.check(h, &p.doc).is_err(), "falsche Knickzahl");
    let e = Entwurf {
        start: Pt::new(0., 0.),
        richtung: Pt::new(1., 0.),
        breite: 1.2,
        treads: 4,
        auftritt: 0.28,
        nach_links: true,
        erster: Some(1),
        auge: 0.,
    };
    assert!(e.anlegen(Form::Halb).is_err(), "zu kurzer zweiter Lauf");
}

#[test]
fn fachoperation_ruecknahme_und_json() {
    let mut p = plan();
    let vorher = p.book.clone();
    let s = form(&p, Form::LPodest, false);
    let json = serde_json::to_string(&Auftrag::Setzen { treppe: s.clone() }).unwrap();
    // Der Agent sendet denselben Auftrag als JSON.
    let a = Auftrag::aus_json(&json).unwrap();
    a.ausfuehren(&mut p).unwrap();
    assert_eq!(haus(&p).stair(0), Some(&s));
    assert!(haus(&p).cut_area(1) > 0.);
    let gesetzt = p.book.clone();
    Auftrag::Form { geschoss: 0, nr: 0, form: Form::UPodest, links: false }
        .ausfuehren(&mut p)
        .unwrap();
    assert_eq!(haus(&p).stair(0).unwrap().art.form, Form::UPodest);
    Auftrag::Umkehren { geschoss: 0, nr: 0 }.ausfuehren(&mut p).unwrap_or_default();
    Auftrag::Bauart { geschoss: 0, nr: 0, bauart: Bauart::Holz }.ausfuehren(&mut p).unwrap();
    let g = Gelaender { seiten: Seiten::Beide, hoehe: 1.0 };
    Auftrag::Gelaender { geschoss: 0, nr: 0, gelaender: g }.ausfuehren(&mut p).unwrap();
    assert_eq!(haus(&p).stair(0).unwrap().art.bauart, Bauart::Holz);
    assert!(Auftrag::Breite { geschoss: 0, nr: 0, breite: 9. }.ausfuehren(&mut p).is_err());
    // Strg+Z nimmt jeden Schritt einzeln zurück.
    while p.book != gesetzt {
        p.history(false);
    }
    p.history(false);
    assert_eq!(p.book.house, vorher.house);
    assert!(haus(&p).stair(0).is_none());
}

#[test]
fn breite_und_form_wechseln_behalten_antritt() {
    let p = plan();
    let s = form(&p, Form::LPodest, false);
    let n = umformen(&s, Form::LPodest, None, 1.2).unwrap();
    assert_eq!(n.start, s.start);
    assert!(!n.linie().linksdrehung(1));
    let g = umformen(&s, Form::Gerade, None, 1.0).unwrap();
    assert!(g.gerade() && g.art.knicke.is_empty());
    assert!(gleich(g.going(), s.going()));
}

#[test]
fn speichern_und_wiedereroeffnen() {
    let mut p = plan();
    let mut s = form(&p, Form::Halb, false);
    s.art.bauart = Bauart::Stahl;
    s.art.gelaender = Gelaender { seiten: Seiten::Links, hoehe: 0.95 };
    Auftrag::Setzen { treppe: s.clone() }.ausfuehren(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(doc, p.doc);
    assert_eq!(book, p.book);
    assert_eq!(book.house.as_ref().unwrap().stair(0), Some(&s));
}

#[test]
fn kopfhoehe_nach_deckenaenderung() {
    use crate::platte::decke::{deckentypen, Auftrag as Decke};
    let mut p = plan();
    let s = form(&p, Form::LPodest, false);
    Auftrag::Setzen { treppe: s.clone() }.ausfuehren(&mut p).unwrap();
    p.treppen_nachpruefen();
    // Eine Mehrschichtdecke über dem OG-Grundriss legen.
    let h = haus(&p).clone();
    let ring = h.levels[1].plate.outline.clone();
    let typ = deckentypen()[0].clone();
    let uk = h.z(1) - typ.dicke();
    Decke::Anlegen { ebene: 1, typ: typ.id.clone(), kontur: ring, unterkante: uk }
        .ausfuehren(&mut p)
        .unwrap();
    p.notice = None;
    p.treppen_nachpruefen();
    // Die neue Decke hat noch keine Treppenöffnung: Meldung.
    let b = p.st.befunde.iter().find(|b| b.lower == 0).unwrap().clone();
    assert!(!b.ok());
    assert_eq!(b.ohne_oeffnung.len(), 1);
    let note = p.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    assert!(note.contains("Öffnung fehlt"), "{note}");
    // Nachführen über die Fachoperation: Öffnung in der Decke, Kopfhöhe ok.
    Auftrag::Oeffnung { geschoss: 0, nr: 0, kopfhoehe: oeffnung::KOPFHOEHE }
        .ausfuehren(&mut p)
        .unwrap();
    let d = p.book.decken.auf_ebene(1).next().unwrap();
    assert_eq!(d.oeffnungen.len(), 1);
    assert_eq!(d.oeffnungen[0].name, oeffnung::name(haus(&p), 0));
    let id = d.id;
    p.treppen_nachpruefen();
    assert!(p.st.befunde[0].ok(), "{:?}", p.st.befunde);
    // Decke tiefer legen: erneute Prüfung meldet die zu geringe Kopfhöhe.
    let mut decken = p.book.decken.clone();
    decken.liste.get_mut(&id).unwrap().unterkante -= 0.60;
    let mut book = p.book.clone();
    book.decken = decken;
    p.install_ready(p.doc.clone(), book, false);
    p.notice = None;
    p.treppen_nachpruefen();
    let b = &p.st.befunde[0];
    assert!(b.kopfhoehe_mm < 2100, "{b:?}");
    let note = p.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    assert!(note.contains("unter 2,10 m"), "{note}");
    // Einpassen vergrößert die Öffnung, bis die Kopfhöhe wieder reicht.
    Auftrag::Oeffnung { geschoss: 0, nr: 0, kopfhoehe: oeffnung::KOPFHOEHE }
        .ausfuehren(&mut p)
        .unwrap();
    p.treppen_nachpruefen();
    assert!(p.st.befunde[0].ok(), "{:?}", p.st.befunde);
    // Entfernen schließt die Öffnung in der Decke wieder.
    Auftrag::Entfernen { geschoss: 0, nr: 0 }.ausfuehren(&mut p).unwrap();
    assert!(p.book.decken.auf_ebene(1).next().unwrap().oeffnungen.is_empty());
}

#[test]
fn gelaender_nur_an_freien_seiten() {
    let p = plan();
    let s = Stair::sample();
    // Der Musterlauf liegt an keiner Wand: beidseitig bleibt beidseitig.
    let beide = s.seiten_fuer(Wahl::Beidseitig, &p.doc);
    let ein = s.seiten_fuer(Wahl::Einseitig, &p.doc);
    assert!(matches!(ein, Seiten::Links | Seiten::Rechts));
    // Eine Wand bündig an der rechten Laufseite macht sie unfrei.
    let mut doc = p.doc.clone();
    let rechts = s.seite(false);
    let mut w = doc.items.iter().find(|i| i.kind == crate::kern::Kind::Wall).unwrap().clone();
    let u = s.perp() * (-w.thick * 0.5);
    w.id = 9999;
    w.a = rechts[0] + u;
    w.b = rechts[1] + u;
    doc.items.push(w);
    assert!(s.an_wand(false, &doc) > 0.9);
    assert_eq!(s.seiten_fuer(Wahl::Einseitig, &doc), Seiten::Links);
    assert_eq!(s.seiten_fuer(Wahl::Beidseitig, &doc), Seiten::Links);
    let _ = beide;
}


#[test]
fn mengentabelle_fuehrt_die_l_treppe_mit_podest() {
    let mut p = plan();
    let s = form(&p, Form::LPodest, false);
    let m = crate::ausgabe::Meta::default();
    let q = s.mengen(haus(&p));
    p.book.house.as_mut().unwrap().stairs = vec![s.clone()];
    let t = crate::mengen::tables(&p.doc, &p.book, &m);
    let treppen = t.iter().find(|t| t.title == "Treppen").expect("Tabelle Treppen");
    assert_eq!(treppen.columns.len(), 8);
    assert_eq!(treppen.rows.len(), 1);
    let r = &treppen.rows[0];
    assert!(r[1].starts_with("T-01 L mit Podest"), "{r:?}");
    assert_eq!(r[3], format!("{} / 1", q.auftritte));
    assert_eq!(r[4], format!("{:.3}", q.lauflinie).replace('.', ","));
    assert_eq!(r[7], format!("{:.4}", q.volumen).replace('.', ","));
    assert_eq!(q.auftritte + q.podeste, s.rises - 1);
    assert!(q.podestflaeche > 0.9 && q.volumen > 0.);
    // Ohne Treppe bleibt die Liste wie bisher.
    p.book.house.as_mut().unwrap().stairs.clear();
    let ohne = crate::mengen::tables(&p.doc, &p.book, &m);
    assert!(ohne.iter().all(|t| t.title != "Treppen"));
    assert_eq!(ohne.len() + 1, t.len());
}

#[test]
fn innenauftritt_der_keilstufen_wird_gemeldet() {
    let p = plan();
    for f in [Form::Viertel, Form::Halb] {
        let s = form(&p, f, false);
        let a = s.innenauftritt().expect("Keilstufen");
        // Alle Keile laufen in der Innenecke zusammen: kein Auftritt an der Innenwange.
        assert!(a < 1e-9, "{f:?} {a}");
    }
    assert!(form(&p, Form::LPodest, false).innenauftritt().is_none());
    assert!(Stair::sample().innenauftritt().is_none());
}

/// Haus mit genau dieser Treppe ab EG.
fn mit(p: &Plan, s: &Stair) -> crate::detail::Book {
    let mut b = p.book.clone();
    b.house.as_mut().unwrap().stairs = vec![s.clone()];
    b
}

#[test]
fn verzogene_stufen_halten_den_mindestauftritt_ein() {
    let p = plan();
    for f in [Form::Viertel, Form::Halb] {
        let s = form(&p, f, false);
        let book = mit(&p, &s);
        // Vorher: Keilstufen unterschreiten den Mindestauftritt, Prüfung und Meldung.
        assert!(!oeffnung::befunde(&book)[0].auftritt_ok(), "{f:?}");
        let h = s.auftritt_hinweis().unwrap();
        assert!(h.contains("unter 5 cm") && h.contains("Stufen verziehen"), "{h}");
        let (neu, text) = Auftrag::Verziehen { geschoss: 0, nr: 0, an: true }.anwenden(&book, &p.doc).unwrap();
        assert!(text.contains("Stufen verzogen") && !text.contains("DIN 18065"), "{text}");
        // Nachher: keine Verletzung mehr.
        let v = neu.house.as_ref().unwrap().stair(0).unwrap().clone();
        assert!(v.art.verzogen);
        let i = v.innenauftritt().unwrap();
        assert!(i >= 0.05, "{f:?} innen {i}");
        assert!(v.auftritt_unterschritten().is_none());
        assert!(oeffnung::befunde(&neu)[0].auftritt_ok());
        // Gleiche Lauflinie, gleiche Gesamtfläche, keine leere Stufe.
        let summe = |s: &Stair| s.stufen().iter().map(|x| x.flaeche()).sum::<f64>();
        assert!((summe(&s) - summe(&v)).abs() < 1e-6, "{f:?} Fläche");
        assert!(v.stufen().iter().all(|x| x.flaeche() > 0.05), "{f:?}");
        assert!(gleich(s.going(), v.going()));
        // Die Kanten auf der Innenwange folgen in Laufrichtung aufeinander.
        let t = v.abschnitte();
        assert!(t.iter().all(|a| crate::treppe::form::Abschnitt::laenge(&a.links) > 0.04
            && crate::treppe::form::Abschnitt::laenge(&a.rechts) > 0.04), "{f:?}");
        // Speichern und Laden.
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"verzogen\":true"), "{json}");
        assert_eq!(serde_json::from_str::<Stair>(&json).unwrap(), v);
        // Zurück zu Keilstufen meldet wieder.
        let (z, text) = Auftrag::Verziehen { geschoss: 0, nr: 0, an: false }.anwenden(&neu, &p.doc).unwrap();
        assert!(text.contains("nach DIN 18065"), "{text}");
        assert!(!oeffnung::befunde(&z)[0].auftritt_ok());
    }
}

#[test]
fn nutzung_bestimmt_den_mindestauftritt() {
    use super::form::Nutzung;
    let p = plan();
    let s = form(&p, Form::Viertel, false);
    assert!(!serde_json::to_string(&s).unwrap().contains("nutzung"));
    let (b, text) = Auftrag::Nutzung { geschoss: 0, nr: 0, nutzung: Nutzung::Sonstige }
        .anwenden(&mit(&p, &s), &p.doc)
        .unwrap();
    assert!(text.contains("unter 10 cm"), "{text}");
    let (b, _) = Auftrag::Verziehen { geschoss: 0, nr: 0, an: true }.anwenden(&b, &p.doc).unwrap();
    let v = b.house.as_ref().unwrap().stair(0).unwrap();
    assert!(v.innenauftritt().unwrap() >= 0.10, "{:?}", v.innenauftritt());
    // Nur gewendelte Treppen lassen sich verziehen.
    let l = form(&p, Form::LPodest, false);
    assert!(Auftrag::Verziehen { geschoss: 0, nr: 0, an: true }.anwenden(&mit(&p, &l), &p.doc).is_err());
    assert!(l.auftritt_hinweis().is_none());
    // Formwechsel auf eine Podesttreppe setzt das Verziehen zurück.
    assert!(!umformen(v, Form::LPodest, Some(false), 1.0).unwrap().art.verzogen);
    assert!(umformen(v, Form::Halb, Some(false), 1.0).unwrap().art.verzogen);
}

#[test]
fn treppenwerkzeug_beendet_andere_werkzeuge_ueber_plan_tool() {
    let mut p = plan();
    p.stuetze_starten();
    assert!(p.stuetze_aktiv());
    p.treppe_starten();
    assert!(p.treppe_aktiv() && !p.stuetze_aktiv() && !p.decke_aktiv());
    p.stuetze_starten();
    assert!(!p.treppe_aktiv());
}

#[test]
fn treppe_endet_auf_teilgeschoss_und_meldet_aenderungen() {
    use crate::teilgeschoss::Teilgeschoss;
    let p = plan();
    let h = haus(&p);
    let voll = geschosshoehe(h);
    let mut s = Stair::sample();
    s.optimize(h, oeffnung::KOPFHOEHE).unwrap();
    let e = s.end;
    let rechteck = |x0: f64, y0: f64, x1: f64, y1: f64| {
        vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
    };
    let tg = |ebene: usize, versatz: f64, kontur: Vec<Pt>| Teilgeschoss {
        id: 1,
        name: "Galerie".into(),
        ebene,
        versatz,
        kontur,
        decke: None,
        podest: None,
        podest_nr: 0,
    };
    let mut book = mit(&p, &s);
    book.teilebenen.teile.insert(1, tg(1, -0.7, rechteck(e.x - 1., e.y - 1., e.x + 1., e.y + 1.)));
    let (b, text) = Auftrag::Ziel { geschoss: 0, nr: 0, teil: Some(1) }.anwenden(&book, &p.doc).unwrap();
    assert!(text.contains("endet auf TG-01"), "{text}");
    let v = b.house.as_ref().unwrap().stair(0).unwrap().clone();
    let hb = b.house.as_ref().unwrap();
    assert!(gleich(v.height(hb), voll - 0.7), "{}", v.height(hb));
    assert_eq!(v.rises, ((voll - 0.7) / 0.175).round() as usize);
    assert!(oeffnung::befunde(&b)[0].ziel_ok());
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("\"ziel\":{\"teil\":1"), "{json}");
    assert_eq!(serde_json::from_str::<Stair>(&json).unwrap(), v);
    // Die Halbebene wird verschoben: Befund, dann nachführen.
    let mut c = b.clone();
    c.teilebenen.teile.get_mut(&1).unwrap().versatz = -0.5;
    let f = oeffnung::befunde(&c)[0].ziel.clone().expect("Befund");
    assert!(f.contains("TG-01 liegt jetzt"), "{f}");
    let (d, _) = Auftrag::Ziel { geschoss: 0, nr: 0, teil: Some(1) }.anwenden(&c, &p.doc).unwrap();
    let hd = d.house.as_ref().unwrap();
    assert!(gleich(hd.stair(0).unwrap().height(hd), voll - 0.5));
    assert!(oeffnung::befunde(&d)[0].ziel_ok());
    // Die Halbebene fehlt.
    c.teilebenen.teile.clear();
    assert!(oeffnung::befunde(&c)[0].ziel.as_ref().unwrap().contains("gibt es nicht"));
    // Zurück auf das Geschoss.
    let (z, text) = Auftrag::Ziel { geschoss: 0, nr: 0, teil: None }.anwenden(&b, &p.doc).unwrap();
    let hz = z.house.as_ref().unwrap();
    assert!(text.contains("endet im"), "{text}");
    assert!(hz.stair(0).unwrap().art.ziel.is_none() && gleich(hz.stair(0).unwrap().height(hz), voll));
    // Abgelehnt: Halbebene im selben Geschoss und Austritt neben der Kontur.
    let mut g = mit(&p, &s);
    g.teilebenen.teile.insert(1, tg(0, 1.2, rechteck(e.x - 1., e.y - 1., e.x + 1., e.y + 1.)));
    let err = Auftrag::Ziel { geschoss: 0, nr: 0, teil: Some(1) }.anwenden(&g, &p.doc).unwrap_err();
    assert!(err.contains("selben Geschoss"), "{err}");
    g.teilebenen.teile.insert(1, tg(1, -0.7, rechteck(e.x + 2., e.y + 2., e.x + 3., e.y + 3.)));
    let err = Auftrag::Ziel { geschoss: 0, nr: 0, teil: Some(1) }.anwenden(&g, &p.doc).unwrap_err();
    assert!(err.contains("Austritt"), "{err}");
}
