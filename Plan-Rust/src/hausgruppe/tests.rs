//! BIM-40 · Abnahme an der Reihe aus drei Häusern. Alle Sollwerte stehen in
//! Plan-Rust/Test/BIM-40/Handrechnung.md und sind vorher von Hand gerechnet.
use super::fenster::Formular;
use super::mengen::{haustrennwaende, summen, tabellen, Umfang};
use super::vorgang::{befunde, Muster};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::analyse::raumhuelle::{Nach, Raumhuelle};
use crate::app::Plan;
use crate::ausgabe::Meta;
use crate::ifc_schema::Schema;
use crate::kern::Kind;
use eframe::egui::Context;
use serde_json::{json, Value};

mod bedienung;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (d, b) = beispiel::haus().unwrap();
    p.load_project(d, b, "BIM-40");
    p
}
fn reihe() -> Box<Plan> {
    let mut p = plan();
    p.hausgruppe_setzen(&beispiel::reihe()).unwrap();
    p
}
fn meta() -> Meta {
    Meta { uid: "bim-40-pruefung".into(), ..Default::default() }
}
fn kennung(p: &Plan, n: usize) -> String {
    p.book.hausgruppe.haeuser[n - 1].kennung.clone()
}
fn wandvolumen(p: &Plan) -> [f64; 4] {
    let v = |u: Umfang| summen(&p.doc, &p.book, &u, 2).wandvolumen;
    let h = |n| v(Umfang::Haus(kennung(p, n)));
    [h(1), h(2), h(3), v(Umfang::Alle)]
}
fn wandvolumen_ist(p: &Plan, soll: [f64; 4]) {
    wandvolumen(p).into_iter().zip(soll).for_each(|(a, b)| near(a, b));
}
const WAENDE: [f64; 4] = [41.39055, 35.4363, 41.39055, 118.2174];
/// Ein Nachbarhaus neben einem beliebigen Projekt, für den Test der 3D-Ansicht.
pub(crate) fn nachbar(p: &mut Plan) {
    let v = Vorgang::Hinzufuegen {
        vorbild: None,
        gespiegelt: false,
        name: String::new(),
        lage: Pt::new(40., 0.),
        drehung: 0.,
        hoehe: 0.,
    };
    p.hausgruppe_setzen(&v).unwrap();
    let (d, b) = beispiel::haus().unwrap();
    p.book.hausgruppe.haeuser[1].inhalt = Some(Ruhend::neu(d, b));
}

#[test]
fn lage_und_mengen_je_haus_und_zusammen() {
    let p = reihe();
    let g = &p.book.hausgruppe;
    let lagen: Vec<_> = g.haeuser.iter().map(|h| (h.lage.x, h.lage.y, h.hoehe)).collect();
    assert_eq!(lagen, [(0., 0., 0.), (6.04, 0., 0.4), (12.08, 0., 0.)]);
    assert!(g.haeuser[1].vorbild.as_ref().unwrap().gespiegelt && !g.haeuser[2].vorbild.as_ref().unwrap().gespiegelt);
    wandvolumen_ist(&p, WAENDE);
    let s = |n: Option<usize>, tab| {
        let u = n.map_or(Umfang::Alle, |n| Umfang::Haus(kennung(&p, n)));
        summen(&p.doc, &p.book, &u, tab)
    };
    for (n, flaeche, volumen, raum) in [
        (Some(1), 167.68875, 35.7736, 102.544),
        (Some(2), 169.5075, 36.1616, 104.864),
        (Some(3), 167.68875, 35.7736, 102.544),
        (None, 504.885, 107.7088, 309.952),
    ] {
        near(s(n, 2).plattenflaeche, flaeche);
        near(s(n, 2).plattenvolumen, volumen);
        near(s(n, 1).raumflaeche, raum);
        let k = if n.is_some() { 1 } else { 3 };
        assert_eq!(s(n, 1).raeume, 4 * k);
        assert_eq!((s(n, 3).tueren, s(n, 3).fenster), (3 * k, 3 * k));
        near(s(n, 3).wandabzug, 13.16 * k as f64);
    }
}

#[test]
fn gemeinsame_listen_nennen_das_haus() {
    let p = reihe();
    let m = meta();
    let alle = tabellen(&p.doc, &p.book, &m, &Umfang::Alle);
    let einzeln: Vec<_> = (1..=3).map(|n| tabellen(&p.doc, &p.book, &m, &Umfang::Haus(kennung(&p, n)))).collect();
    for i in 0..3 {
        let summe: usize = einzeln.iter().map(|t| t[i].rows.len()).sum();
        // In den Mengen stehen zusätzlich die beiden Fugen.
        assert_eq!(alle[i].rows.len(), summe + if i == 1 { 2 } else { 0 }, "{}", alle[i].title);
        assert_eq!(alle[i].columns[0], "Haus");
        assert!(alle[i].rows.iter().all(|r| r.len() == alle[i].columns.len()));
        assert_eq!(alle[i].rows[0][0], "Haus 1");
    }
    // Acht Schalenwände (je Haus und Geschoss) und zwei Fugen.
    let t = haustrennwaende(&p.doc, &p.book, &m).unwrap();
    assert_eq!(t.rows.len(), 10);
    assert_eq!(t.rows.iter().filter(|r| r[4] == "Mineralwolle").count(), 2);
    let ids: BTreeSet<_> = t.rows.iter().map(|r| &r[0]).collect();
    assert_eq!(ids.len(), 10);
    // Ein Projekt mit einem Haus behält seine Listen.
    let p = plan();
    let ohne = tabellen(&p.doc, &p.book, &m, &Umfang::Alle);
    assert_eq!(ohne.len(), crate::mengen::tables(&p.doc, &p.book, &m).len());
    assert_ne!(ohne[0].columns[0], "Haus");
}

#[test]
fn fuge_geht_vom_fundament_bis_zum_dach() {
    let p = reihe();
    let mut summe = [0.; 2];
    for f in &p.book.hausgruppe.fugen {
        let m = fuge::messen(&p.doc, &p.book, f);
        assert_eq!(m.laeufe.len(), 1);
        let l = &m.laeufe[0];
        near(l.breite, 0.04);
        near(l.laenge(), 10.);
        near(l.hoehen()[0], 0.07);
        near(l.hoehen()[1], 5.63);
        near(m.flaeche(), 55.6);
        near(m.volumen(f.art), 2.224);
        // Unten steht das tiefere, oben das höhere Haus allein.
        l.allein.iter().for_each(|t| near(fuge::flaeche(t), 4.));
        assert_eq!(l.schalen.each_ref().map(Vec::len), [2, 2]);
        summe = [summe[0] + m.flaeche(), summe[1] + m.volumen(f.art)];
    }
    near(summe[0], 111.2);
    near(summe[1], 4.448);
    let b = befunde(&p.doc, &p.book);
    assert_eq!(b.len(), 4, "{b:?}");
    assert!(b.iter().all(|t| t.starts_with("Auf 4,00 m² steht nur")), "{b:?}");
    // Haus 2 steht an beiden Fugen allein, das sind zwei Befunde.
    for (allein, nachbar) in [(1, 2), (2, 1), (2, 3), (3, 2)] {
        let paar = format!("Haus {allein} und nicht Haus {nachbar}.");
        assert!(b.iter().any(|t| t.contains(&paar)), "{paar}: {b:?}");
    }
}

#[test]
fn gelaende_und_aussenleitungen_bleiben_beim_bezugshaus() {
    let mut p = plan();
    p.sample_site();
    crate::aussenleitungen::tests::kanal_setzen(&mut p);
    let w = p.hausgruppe_pruefen(&beispiel::reihe()).unwrap();
    let fehlt = |t: &String| t.contains("Gelände") && t.contains("Leitungen im Außenbereich");
    assert!(w.hinweise.iter().any(fehlt), "{:?}", w.hinweise);
    p.hausgruppe_uebernehmen(w).unwrap();
    let (gelaende, leitungen) = (p.book.site.clone(), p.book.aussenleitungen.clone());
    assert!(!gelaende.is_empty() && !leitungen.is_empty());
    // Die Ausgabe der Richtpreise gilt dagegen für alle Häuser.
    p.book.richtpreise.preisstand = "2026-01-01".into();
    let preise = p.book.richtpreise.clone();
    for n in [2, 3] {
        let k = kennung(&p, n);
        assert!(p.haus_wechseln(&k));
        assert!(p.book.site.is_empty() && p.book.aussenleitungen.is_empty());
        assert!(p.book.richtpreise == preise);
        let bezug = p.book.hausgruppe.haeuser[0].inhalt.as_ref().unwrap().book();
        assert!(bezug.site == gelaende && bezug.aussenleitungen == leitungen);
    }
    assert!(p.haus_wechseln("haus-1"));
    assert!(p.book.site == gelaende && p.book.aussenleitungen == leitungen && p.book.richtpreise == preise);
}

/// BIM-47: Am zweiten Haus lässt sich kein Außenbereich eintragen.
#[test]
fn aussenbereich_entsteht_nur_im_bezugshaus() {
    let mut p = reihe();
    let zwei = kennung(&p, 2);
    assert!(p.haus_wechseln(&zwei));
    let mut quelle = plan();
    quelle.sample_site();
    crate::aussenleitungen::tests::kanal_setzen(&mut quelle);
    let gelaende = |p: &Plan| Book { site: quelle.book.site.clone(), ..p.book.clone() };
    let leitung = |p: &Plan| Book { aussenleitungen: quelle.book.aussenleitungen.clone(), ..p.book.clone() };

    let (vorher, schritte) = (p.book.clone(), p.back.len());
    for (book, was) in [(gelaende(&p), "Gelände und Grundstück"), (leitung(&p), "Leitungen im Außenbereich")] {
        let e = p.try_commit_all(p.doc.clone(), book, false).unwrap_err();
        assert!(e.starts_with(was) && e.ends_with("Zuerst zu Haus 1 wechseln."), "{e}");
    }
    assert!(p.book == vorher && p.back.len() == schritte);
    // Bedienung und KI-Agent erfahren es vor der ersten Eingabe.
    p.open_site();
    assert!(!p.site.open);
    assert!(fachauftrag_frei(&p.book, "aussenleitungen").unwrap_err().contains("Haus 1"));
    assert!(fachauftrag_frei(&p.book, "vorbauten").is_ok());

    // Im Bezugshaus geht beides, ein Schritt je Eintrag.
    assert!(p.haus_wechseln("haus-1"));
    assert!(fachauftrag_frei(&p.book, "aussenleitungen").is_ok());
    let b = gelaende(&p);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let b = leitung(&p);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    assert_eq!(p.back.len(), schritte + 2);
    let (d, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!(b.site == p.book.site && b.aussenleitungen == p.book.aussenleitungen);
    p.history(false);
    p.history(false);
    assert!(p.book.site.is_empty() && p.book.aussenleitungen.is_empty());

    // Ein älteres Projekt mit Gelände am zweiten Haus bleibt lesbar und
    // änderbar. Die Prüfung nennt die Stelle.
    let mut alt = plan();
    alt.load_project(d, b, "älter");
    let bezug = std::mem::take(&mut alt.book.site);
    assert!(alt.haus_wechseln(&zwei));
    alt.book.site = bezug;
    let (d, b) = detail::decode(detail::encode(&alt.doc, &alt.book).as_bytes()).unwrap();
    assert!(befunde(&d, &b).iter().any(|t| t.starts_with("Gelände und Grundstück stehen bei Haus 2")));
    assert!(aussenbereich_frei(&b).is_ok());
    assert!(aussenbereich_pruefen(&b, &b).is_ok());
}

#[test]
fn gespiegelt_wird_ganz_oder_gar_nicht() {
    use crate::fassade::Ausrichtung;
    let mut p = plan();
    let glas = crate::glaswand::Glaswand { ausrichtung: Ausrichtung::Anfang, ..Default::default() };
    p.book.glaswaende.0.insert(5, glas);
    let k = kopie::gespiegelt(&p.doc, &p.book).unwrap();
    assert!(!k.fehlend.contains(&"Glastrennwände"));
    assert_eq!(k.book.glaswaende.zu(5).unwrap().ausrichtung, Ausrichtung::Ende);
    let mengen = |d: &Doc, b: &Book| {
        let w = d.items.iter().find(|i| i.id == 5).unwrap();
        crate::glaswand::raster(d, b, w).unwrap().mengen()
    };
    let (vor, nach) = (mengen(&p.doc, &p.book), mengen(&k.doc, &k.book));
    assert_eq!(vor.felder, nach.felder);
    near(vor.glas, nach.glas);
    near(vor.profil, nach.profil);
    // Stützen und Binder der Halle stehen im Tragwerk. Ohne Hülle wäre sie halb.
    let mut p = plan();
    crate::halle::tests::halle_setzen(&mut p);
    let e = p.hausgruppe_pruefen(&beispiel::reihe()).unwrap_err();
    assert!(e.contains("Hallen und Tiefgaragen mit Stützen"), "{e}");
    let k = kopie::gleich(&p.doc, &p.book).unwrap();
    assert!(k.book.hallenbau == p.book.hallenbau && k.book.tragwerk == p.book.tragwerk);
}

/// Alle Flächen zum Nachbarhaus je Raum, dazu der Rest derselben Wände.
fn nachbarflaechen(p: &Plan, n: usize) -> (Vec<f64>, Vec<f64>) {
    let (d, b) = sicht(&p.doc, &p.book, &kennung(p, n)).unwrap();
    let h = Raumhuelle::lesen(&d, &b);
    assert_eq!(h.zonen.len(), 4);
    let (mut warm, mut kalt) = (Vec::new(), Vec::new());
    for z in &h.zonen {
        let nachbar: Vec<_> = z.teile.iter().filter(|t| t.nach == Nach::Nachbarhaus).collect();
        warm.push(nachbar.iter().map(|t| t.flaeche).sum());
        let rest = z.teile.iter().filter(|t| t.nach == Nach::Aussen && nachbar.iter().any(|n| n.key == t.key));
        kalt.push(rest.map(|t| t.flaeche).sum());
    }
    warm.sort_by(f64::total_cmp);
    kalt.sort_by(f64::total_cmp);
    (warm, kalt)
}

#[test]
fn beheizter_nachbar_ist_keine_aussenluft() {
    let mut p = reihe();
    let pruefen = |ist: (Vec<f64>, Vec<f64>), warm: [f64; 4], kalt: [f64; 4]| {
        ist.0.iter().zip(warm).chain(ist.1.iter().zip(kalt)).for_each(|(a, b)| near(*a, b));
    };
    // Haus 1 und 3: EG 10,67 und 1,94 m², OG ganz.
    for n in [1, 3] {
        pruefen(nachbarflaechen(&p, n), [10.67, 10.67, 12.125, 12.125], [0., 0., 1.94, 1.94]);
    }
    // Haus 2 hat je Raum zwei Trennwände: EG ganz, OG 2 × 10,185 m².
    pruefen(nachbarflaechen(&p, 2), [20.37, 20.37, 25.22, 25.22], [0., 0., 3.88, 3.88]);
    let kalt = Vorgang::Setzen {
        haus: kennung(&p, 2),
        name: None,
        lage: None,
        drehung: None,
        hoehe: None,
        beheizt: Some(false),
    };
    p.hausgruppe_setzen(&kalt).unwrap();
    assert_eq!(nachbarflaechen(&p, 1).0, [0.; 4]);
    pruefen(nachbarflaechen(&p, 2), [20.37, 20.37, 25.22, 25.22], [0., 0., 3.88, 3.88]);
}

#[test]
fn ein_haus_aendern_zuruecknehmen_und_erneut_oeffnen() {
    let mut p = reihe();
    let (stand, schritte) = (p.revision.current(), p.back.len());
    let zwei = kennung(&p, 2);
    // Der Wechsel ist keine Änderung.
    assert!(p.haus_wechseln(&zwei));
    assert_eq!((p.revision.current(), p.back.len()), (stand, schritte));
    wandvolumen_ist(&p, WAENDE);
    let mut d = p.doc.clone();
    let tuer = d.items.iter_mut().find(|i| i.kind == Kind::Door && i.a.y > 9.).unwrap();
    let u = (tuer.b - tuer.a) * tuer.a.dist(tuer.b).recip();
    (tuer.a, tuer.b) = (tuer.a - u * 0.05, tuer.b + u * 0.05);
    let b = p.book.clone();
    p.try_commit_all(d, b, false).unwrap();
    let neu = [41.39055, 35.3733, 41.39055, 118.1544];
    wandvolumen_ist(&p, neu);
    let bytes = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(bytes.as_bytes()).unwrap();
    let mut q = plan();
    q.load_project(d, b, "erneut");
    wandvolumen_ist(&q, neu);
    assert_eq!(q.book.hausgruppe, p.book.hausgruppe);
    // Zurück geht es auch, wenn inzwischen ein anderes Haus offen ist.
    assert!(p.haus_wechseln("haus-1"));
    p.history(false);
    assert_eq!(aktives(&p.book), Some(zwei.as_str()));
    wandvolumen_ist(&p, WAENDE);
    p.history(true);
    wandvolumen_ist(&p, neu);
    p.history(false);
    let bytes = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(bytes.as_bytes()).unwrap();
    q.load_project(d, b, "erneut");
    wandvolumen_ist(&q, WAENDE);
    // Ganz zurück ist es wieder das eine Haus vom Anfang.
    p.history(false);
    let anfang = plan();
    assert!(p.book.hausgruppe.is_empty() && p.doc == anfang.doc);
}

#[test]
fn projekt_mit_einem_haus_bleibt_wie_es_war() {
    let p = plan();
    let text = detail::encode(&p.doc, &p.book);
    assert!(!text.contains("hausgruppe"));
    let (d, b) = detail::decode(text.as_bytes()).unwrap();
    assert_eq!(detail::encode(&d, &b), text);
    let ifc = crate::ifc::write_schema(&p.doc, &p.book, &meta(), Schema::Ifc4).unwrap();
    assert_eq!((zahl(&ifc, "BUILDING"), zahl(&ifc, "BUILDINGELEMENTPROXY")), (1, 0));
    assert!(fremde_waende(&p.doc, &p.book).is_empty() && fuge::warme_nachbarn(&p.doc, &p.book).is_empty());
}

fn zahl(ifc: &str, art: &str) -> usize {
    ifc.matches(&format!("=IFC{art}(")).count()
}
#[test]
fn ifc_hat_ein_gebaeude_je_haus() {
    let p = reihe();
    let m = meta();
    for schema in [Schema::Ifc4, Schema::Ifc4x3] {
        let ifc = crate::ifc::write_schema(&p.doc, &p.book, &m, schema).unwrap();
        let ist = ["PROJECT", "SITE", "BUILDING", "BUILDINGSTOREY", "WALL", "OPENINGELEMENT", "BUILDINGELEMENTPROXY"]
            .map(|a| zahl(&ifc, a));
        assert_eq!(ist, [1, 1, 3, 6, 30, 18, 2]);
        for ort in ["((6.04,0.,0.4))", "((12.08,0.,0.))"] {
            assert!(ifc.contains(&format!("IFCCARTESIANPOINT{ort}")), "{ort}");
        }
        crate::ifc_check::read(ifc.as_bytes()).unwrap();
    }
    // Ein Haus für sich steht an derselben Stelle und behält seine Kennungen.
    let alle = crate::ifc::write_schema(&p.doc, &p.book, &m, Schema::Ifc4).unwrap();
    let alle = crate::ifc_check::read(alle.as_bytes()).unwrap();
    for n in 1..=3 {
        let ifc = crate::ifc::write_house(&p.doc, &p.book, &m, Schema::Ifc4, &kennung(&p, n)).unwrap();
        assert_eq!(["BUILDING", "BUILDINGSTOREY", "WALL", "BUILDINGELEMENTPROXY"].map(|a| zahl(&ifc, a)), [1, 2, 10, 0]);
        let eines = crate::ifc_check::read(ifc.as_bytes()).unwrap();
        assert!(eines.objects.keys().all(|k| alle.objects.contains_key(k)));
    }
    assert!(crate::ifc::write_house(&p.doc, &p.book, &m, Schema::Ifc4, "haus-99").is_err());
    let dateien = mengen::dateien(&p.doc, &p.book, &m).unwrap();
    let namen: BTreeSet<_> = dateien.iter().map(|f| &f.0).collect();
    assert_eq!((dateien.len(), namen.len()), (13, 13));
}

#[test]
fn die_ansicht_zeigt_nachbarn_und_fugen_an_ihrer_stelle() {
    let mut p = reihe();
    let mut x = [f64::MAX, f64::MIN];
    ansicht::flaechen(&p.doc, &p.book, 0., true, |t, _| {
        for (q, _) in t {
            x = [x[0].min(q.x), x[1].max(q.x)];
        }
    });
    near(x[0], 6.);
    near(x[1], 18.08);
    // Schnitt aus der Sicht des mittleren Hauses: Nullpunkt 0,40 m höher.
    let zwei = kennung(&p, 2);
    assert!(p.haus_wechseln(&zwei));
    let s = ansicht::schnitt(&p.doc, &p.book, Pt::new(-8., 3.), Pt::new(14., 3.));
    let [r, g, b] = ansicht::FUGE;
    let farbe = u32::from_be_bytes([0, r, g, b]);
    let mut fugen: Vec<_> = s.iter().filter(|f| f.1 == farbe).map(|f| (f.0[0], f.0[2])).collect();
    fugen.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    assert_eq!(fugen.len(), 2);
    for ((unten, oben), x) in fugen.into_iter().zip([7.96, 14.]) {
        near(unten[0], x);
        near(oben[0], x + 0.04);
        near(unten[1], -0.33);
        near(oben[1], 5.23);
    }
}

#[test]
fn einschalige_wand_zaehlt_nur_einmal() {
    let mut p = plan();
    let v = Vorgang::Reihe {
        anzahl: 2,
        muster: Muster::Gespiegelt,
        art: Art::Einschalig,
        fuge: 0.,
        schale: Some(0.24),
        hoehen: vec![],
        stoff: String::new(),
    };
    p.hausgruppe_setzen(&v).unwrap();
    near(p.book.hausgruppe.haeuser[1].lage.x, 5.76);
    let volumen = |k: &str| summen(&p.doc, &p.book, &Umfang::Haus(k.into()), 2).wandvolumen;
    // Achse × Höhe × Dicke der gemeinsamen Wand, 9,70 × (2,60 + 2,50) × 0,24.
    near(volumen("haus-1") - volumen("haus-2"), 11.8728);
    let ifc = crate::ifc::write_schema(&p.doc, &p.book, &meta(), Schema::Ifc4).unwrap();
    assert_eq!((zahl(&ifc, "WALL"), zahl(&ifc, "BUILDINGELEMENTPROXY")), (18, 0));
    assert!(befunde(&p.doc, &p.book).is_empty(), "{:?}", befunde(&p.doc, &p.book));
}

#[test]
fn unpassende_vorgaben_werden_benannt() {
    let mut p = plan();
    let fehler = |p: &Plan, v: Vorgang| p.hausgruppe_pruefen(&v).unwrap_err();
    let Vorgang::Reihe { anzahl, muster, schale, hoehen, .. } = beispiel::reihe() else { unreachable!() };
    let einschalig =
        Vorgang::Reihe { anzahl, muster, art: Art::Einschalig, fuge: 0., schale, hoehen, stoff: String::new() };
    assert!(fehler(&p, einschalig).contains("gleich hoch"));
    // Ein Fenster in der künftigen Trennwand hält die Reihe auf.
    let mut d = p.doc.clone();
    let mut f = crate::kern::opening(&d, 2, Pt::new(5.85, 3.), Kind::Window, 1.).unwrap();
    f.id = 90;
    d.items.push(f);
    let b = p.book.clone();
    p.try_commit_all(d, b, false).unwrap();
    assert!(fehler(&p, beispiel::reihe()).contains("Fenster 90 liegt in der künftigen Haustrennwand"));
    let mut p = reihe();
    let entfernen = |n: usize| Vorgang::Entfernen { haus: kennung(&reihe(), n) };
    assert!(fehler(&p, entfernen(1)).contains("Bezugshaus"));
    assert!(fehler(&p, beispiel::reihe()).contains("schon mehrere Häuser"));
    // Das letzte Haus nimmt seine Fuge mit, die Kennungen bleiben vergeben.
    p.hausgruppe_setzen(&entfernen(3)).unwrap();
    assert_eq!((p.book.hausgruppe.haeuser.len(), p.book.hausgruppe.fugen.len()), (2, 1));
    p.history(false);
    wandvolumen_ist(&p, WAENDE);
}

#[test]
fn freies_haus_dreht_sich_und_die_fuge_schliesst() {
    let mut p = reihe();
    let drei = kennung(&p, 3);
    let setzen = |lage: Pt, drehung: f64| Vorgang::Setzen {
        haus: kennung(&reihe(), 3),
        name: Some("Endhaus".into()),
        lage: Some(lage),
        drehung: Some(drehung),
        hoehe: None,
        beheizt: None,
    };
    p.hausgruppe_setzen(&setzen(Pt::new(12.2, 0.), 0.)).unwrap();
    assert!(befunde(&p.doc, &p.book).iter().any(|t| t.contains("160 statt 40 mm")));
    let f = p.book.hausgruppe.fugen[1].clone();
    p.hausgruppe_setzen(&Vorgang::Fuge { a: f.a, b: f.b, art: f.art, breite: f.breite, stoff: f.stoff }).unwrap();
    near(p.book.hausgruppe.haus(&drei).unwrap().lage.x, 12.08);
    // Eine Vierteldrehung bleibt genau und ändert keine Menge.
    p.hausgruppe_setzen(&setzen(Pt::new(30., 20.), 90.)).unwrap();
    let h = p.book.hausgruppe.haus(&drei).unwrap();
    assert_eq!(h.projekt(Pt::new(1., 0.)), Pt::new(30., 19.));
    assert_eq!(h.lokal(h.projekt(Pt::new(2., 3.))), Pt::new(2., 3.));
    wandvolumen_ist(&p, WAENDE);
}

#[test]
fn eingaben_im_fenster_ergeben_denselben_vorgang() {
    let f = Formular::Reihe {
        anzahl: 3,
        muster: Muster::Gespiegelt,
        art: Art::Zweischalig,
        fuge: "40".into(),
        schale: "175".into(),
        hoehen: "0,40; 0".into(),
        stoff: "Mineralwolle".into(),
    };
    assert_eq!(f.gelesen(), Ok(beispiel::reihe()));
    // Die Breite der Fuge ist nicht vorbelegt.
    assert!(Formular::reihe().gelesen().unwrap_err().contains("Breite der Gebäudefuge"));
}

fn gruppe(p: &Plan) -> Hausgruppe {
    p.book.hausgruppe.clone()
}
fn auftrag() -> Value {
    json!({"vorgang": "reihe", "anzahl": 3, "muster": "gespiegelt", "art": "zweischalig",
        "fuge": 0.04, "schale": 0.175, "hoehen": [0.4, 0.0], "stoff": "Mineralwolle"})
}
#[test]
fn fachauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let unbekannt = json!({"vorgang": "entfernen", "haus": "haus-9"});
    let fall = Fall { fach: &FACHAUFTRAG, gut: auftrag(), unbekannt, stand: gruppe };
    let v = ablauf(&mut plan(), &fall);
    assert!(v.betroffen.iter().any(|t| t == "Haus 2"), "{v:?}");
    let mut ohne = auftrag();
    ohne.as_object_mut().unwrap().remove("fuge");
    operation(&mut plan(), &FACHAUFTRAG, &auftrag(), Some((ohne, "Breite der Gebäudefuge")), gruppe);
    // Handbedienung und KI-Agent führen zum selben Ergebnis. Beide beginnen
    // mit demselben Projekt, denn jedes neue vergibt eigene Bauteilkennungen.
    let (mut p, mut hand) = (plan(), plan());
    (hand.doc, hand.book) = (p.doc.clone(), p.book.clone());
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag().to_string()).unwrap();
    hand.hausgruppe_setzen(&beispiel::reihe()).unwrap();
    assert!(p.book.hausgruppe == hand.book.hausgruppe);
    let k = kennung(&p, 2);
    let hoeher = json!({"vorgang": "setzen", "haus": k, "hoehe": 0.6});
    let ohne = json!({"vorgang": "setzen", "hoehe": 0.6});
    operation(&mut p, &FACHAUFTRAG, &hoeher, Some((ohne, "Haus")), gruppe);
}
