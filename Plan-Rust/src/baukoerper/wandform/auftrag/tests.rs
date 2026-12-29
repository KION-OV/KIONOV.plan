//! BIM-46 · Mengen, Schichten, Ansicht, Eingabe und Fachauftrag. Die Sollwerte
//! stehen in Plan-Rust/Test/BIM-46/Handrechnung.md und wurden vor dem ersten
//! Vergleich festgelegt.
use super::super::fachauftrag::FACHAUFTRAG;
use super::super::schichtung::{auf_achse, volumen, Schichtung};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::einstieg::Action;
use crate::erschliessung::tests::bedienung::{Tisch, GROSS, STRG};
use crate::fensterprobe::wandformbild::{self as probe, GEBOGEN, GENEIGT, GERADE};
use eframe::egui::{vec2, Context, Key};
use serde_json::{json, Value};

#[track_caller]
fn nah(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
}
fn plan(geformt: bool) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = if geformt { probe::geformt() } else { probe::modell() };
    p.load_project(doc, book, "BIM-46");
    p
}
fn holes(doc: &Doc, id: u32) -> Vec<&Item> {
    doc.items.iter().filter(|o| o.host == id && o.kind.is_opening()).collect()
}
fn wand(doc: &Doc, id: u32) -> &Item {
    doc.items.iter().find(|w| w.id == id).unwrap()
}
fn form(doc: &Doc, book: &Book, id: u32) -> Wall {
    schichtung::geformt(book, wand(doc, id), &holes(doc, id)).unwrap()
}

#[test]
fn mengen_wie_von_hand() {
    let (doc, book) = probe::geformt();
    let m = form(&doc, &book, GENEIGT).quantify();
    nah(m.gross_volume, 3., 1e-9);
    nah(m.volume, 2.532, 1e-9);
    nah(m.net[0], 8.482095, 1e-6);
    nah(m.net[1], 8.482095, 1e-6);
    let f = form(&doc, &book, GEBOGEN);
    nah(f.length(), 6.4350110879, 1e-9);
    let m = f.quantify();
    nah(m.gross_volume, 4.826258, 1e-6);
    nah(m.volume, 4.358258, 1e-6);
    nah(m.net[0], 14.091702, 1e-6);
    nah(m.net[1], 14.963354, 1e-6);
}

/// Die Schichten füllen den Körper, den die Mengen messen.
#[test]
fn schichten_ergeben_das_volumen() {
    let (doc, book) = probe::geformt();
    for (id, tol, soll, e) in [
        (GENEIGT, TOL, 2.532, 1e-7),
        (GEBOGEN, TOL, 4.358258, 1e-4),
        // Höchstens 1 mm Stich je Sehne: Bei r = 5 m fehlen bis zu 4 s / 3 r des
        // Volumens, also 0,0012 m³.
        (GEBOGEN, schichtung::BILD, 4.358258, 4. * schichtung::BILD / 15. * 4.358258),
    ] {
        let (w, h) = (wand(&doc, id), holes(&doc, id));
        let f = form(&doc, &book, id);
        let mut teile = crate::schichten::einzelwand(&doc, &book, w, &h).unwrap().teile;
        // Die Laibungsstreifen liegen in der Öffnung.
        teile.retain(|t| !t.laibung);
        let summe: f64 = Schichtung::neu(&f, w, &teile, [0.; 2]).alle(&teile, tol).iter().map(|k| k.volumen()).sum();
        nah(summe, soll, e);
    }
}

#[test]
fn aussparung_steht_je_seite_fuenf_millimeter_ueber() {
    let (doc, book) = probe::geformt();
    for id in [GENEIGT, GEBOGEN] {
        let f = form(&doc, &book, id);
        nah(volumen(&f.oeffnungskoerper(&f.holes[0], 0., TOL)), 0.468, 2e-5);
        nah(volumen(&f.oeffnungskoerper(&f.holes[0], 0.005, TOL)), 0.4836, 2e-5);
    }
}

#[test]
fn ansicht_zeigt_neigung_und_bogen() {
    let (doc, book) = probe::geformt();
    let breite = |punkte: &[Point], ax: fn(Pt) -> f64| {
        punkte.iter().map(|p| ax(p.0)).fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)])
    };
    // Blick entlang der geneigten Wand: Die Stirnfläche steht vorn.
    let f = form(&doc, &book, GENEIGT);
    let flaechen = f.ansicht(|p| p.x);
    let vorn = flaechen.last().unwrap();
    assert!(vorn.oeffnung.is_none());
    let [a, b] = breite(&vorn.rand, |p| p.y);
    nah(a, -0.15, 1e-9);
    nah(b, 0.40, 1e-9);
    // Blick auf die Innenseite der Bogenwand, das Fenster liegt darauf.
    let f = form(&doc, &book, GEBOGEN);
    let flaechen = f.ansicht(|p| p.y);
    let fenster = flaechen.iter().rposition(|t| t.oeffnung == Some(Kind::Window)).unwrap();
    let [a, b] = breite(&flaechen[fenster - 1].rand, |p| p.x);
    nah(a, -0.09, 1e-9);
    nah(b, 6.09, 1e-9);
    assert_eq!(flaechen.iter().filter(|t| t.oeffnung.is_some()).count(), 2);
}

/// Ein Klick auf den Bogen trifft die Wand, deren Achse gerade gezeichnet ist.
#[test]
fn klick_auf_den_bogen_trifft_die_wand() {
    let (doc, book) = probe::geformt();
    let p = auf_achse(&book, &doc, Pt::new(3., 5.));
    nah(p.dist(Pt::new(3., 4.)), 0., 1e-9);
    for frei in [Pt::new(3., 4.2), Pt::new(2., 10.)] {
        assert!(auf_achse(&book, &doc, frei) == frei);
    }
}

#[test]
fn maske_und_ruecknahme() {
    let mut p = plan(false);
    let vorher = p.book.clone();
    let b = Bereich::bericht(&p.doc, &p.book);
    assert_eq!(b.bauteile.len(), 3);
    let mut m = b.bauteile.iter().find(|x| x.kennung == GENEIGT.to_string()).unwrap().aendern.clone().unwrap();
    m.setzen("neigung", "10");
    let a = Bereich::lesen(&m, &p.doc, &p.book).unwrap();
    assert_eq!(a, probe::auftrag(&probe::neigen()));
    let text = crate::werkbereich::ausfuehren::<Bereich>(&mut p, &a).unwrap();
    assert!(text.contains("netto 2,532 statt 2,532 m³"), "{text}");
    assert_eq!(p.book.volumes.forms.0[&GENEIGT].lean, 0.1);
    // Die Maske liest ihre eigenen Werte unverändert zurück.
    let b = Bereich::bericht(&p.doc, &p.book);
    let m = b.bauteile[0].aendern.clone().unwrap();
    assert_eq!(b.bauteile[0].kennung, GENEIGT.to_string());
    assert_eq!(Bereich::lesen(&m, &p.doc, &p.book).unwrap(), a);
    assert!(crate::werkbereich::ausfuehren::<Bereich>(&mut p, &a).unwrap_err().contains("unverändert"));
    p.history(false);
    assert!(p.book == vorher);
}

#[test]
fn alle_angaben_bleiben_beim_speichern() {
    let mut p = plan(false);
    let v = json!({"vorgang": "form", "wand": GERADE, "angabe": {"stich": -0.4, "neigung": 0.05, "enddicke": 0.36,
        "endhoehe": 3.0, "laibungen": [{"oeffnung": GERADE + 10, "anfang": 0.1, "ende": 0.05}]}});
    probe::tu(&mut p, &v);
    let Auftrag::Form { angabe, .. } = probe::auftrag(&v) else { unreachable!() };
    assert_eq!(Angabe::aus(&p.book.volumes.forms.0[&GERADE]), angabe);
    let t = crate::detail::encode(&p.doc, &p.book);
    let (_, book) = crate::detail::decode(t.as_bytes()).unwrap();
    assert!(book.volumes.forms == p.book.volumes.forms);
    probe::tu(&mut p, &json!({"vorgang": "gerade", "wand": GERADE}));
    assert!(p.book.volumes.forms.is_empty());
}

#[test]
fn unmoegliche_angaben_werden_benannt() {
    let (doc, book) = probe::modell();
    let nein = |v: Value| probe::auftrag(&v).anwenden(&doc, &book).unwrap_err();
    let form = |angabe: Value| json!({"vorgang": "form", "wand": GERADE, "angabe": angabe});
    let t = nein(form(json!({"endhoehe": 3.0, "dach": {"flaeche": "x"}})));
    assert!(t.contains("entweder"), "{t}");
    let t = nein(form(json!({"dach": {"flaeche": "x"}})));
    assert!(t.contains("Dachfläche fehlt"), "{t}");
    assert!(nein(form(json!({"neigung": 0.8}))).contains("ungültige Maße"));
    assert!(nein(json!({"vorgang": "gerade", "wand": 99})).contains("fehlt"));
    assert!(nein(json!({"vorgang": "gerade", "wand": GERADE})).contains("unverändert"));
}

#[test]
fn stoss_einer_geneigten_wand_steht_als_hinweis() {
    let (mut doc, _) = probe::modell();
    let (_, book) = probe::geformt();
    // Seit BIM-48 liegt eine Wand im Winkel an der Neigung an.
    doc.items.push(Item { id: 40, a: Pt::new(4., 0.), b: Pt::new(4., 3.), ..wand(&doc, GERADE).clone() });
    assert!(Bereich::bericht(&doc, &book).befunde.is_empty());
    // In derselben Flucht bleibt der Stoß offen.
    doc.items.last_mut().unwrap().b = Pt::new(7., 0.);
    let b = Bereich::bericht(&doc, &book).befunde;
    assert_eq!(b.len(), 1, "{b:?}");
    assert!(b[0].text.contains("Wand 40 am Ende"), "{}", b[0].text);
    assert!(b[0].hilfe.contains("25,0 cm"), "{}", b[0].hilfe);
}

fn formen(p: &Plan) -> Profiles {
    p.book.volumes.forms.clone()
}

#[test]
fn agent_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = plan(false);
    let unbekannt = json!({"vorgang": "form", "wand": 99, "angabe": {"stich": 1.0}});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: probe::biegen(), unbekannt, stand: formen });
    assert_eq!(v.betroffen, ["Wand 2"]);
    assert!(v.aenderungen.iter().any(|z| z.titel.contains("Wandfläche innen")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = plan(true);
    let faelle = [
        json!({"vorgang": "form", "wand": GEBOGEN, "angabe": {"stich": 0.8}}),
        json!({"vorgang": "gerade", "wand": GEBOGEN}),
    ];
    for gut in faelle {
        let mut luecke = gut.clone();
        luecke.as_object_mut().unwrap().remove("wand");
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, "`wand`")), formen);
    }
}

/// Der Agent nennt nur, was sich ändert. Der Rest der Form bleibt.
#[test]
fn agent_ergaenzt_die_vorhandene_form() {
    let mut p = plan(true);
    let teil = |angabe: Value| json!({"vorgang": "form", "wand": GEBOGEN, "angabe": angabe}).to_string();
    (FACHAUFTRAG.ausfuehren)(&mut p, &teil(json!({"endhoehe": 3.0}))).unwrap();
    let f = p.book.volumes.forms.0[&GEBOGEN].clone();
    assert_eq!((f.bow, f.end_height), (1., Some(3.)));
    (FACHAUFTRAG.ausfuehren)(&mut p, &teil(json!({"endhoehe": null}))).unwrap();
    assert!(p.book.volumes.forms == probe::geformt().1.volumes.forms);
    let t = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    for text in ["\"stich\":1.0", "\"neigung\":0.1", "Fenster 12"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

fn offen(groesse: eframe::egui::Vec2, geformt: bool) -> Tisch {
    let mut t = Tisch::decken(groesse, plan(geformt));
    t.p.run_entry_action(Action::Wandformen);
    assert!(t.p.wandformen.open);
    t.ruhe();
    t
}

#[test]
fn form_loesen_mit_der_maus() {
    let mut t = offen(GROSS, true);
    t.finden("2 Wände mit eigener Form");
    // Der Klick trifft den untersten sichtbaren Knopf, also die gebogene Wand.
    t.klick("Entfernen …");
    t.finden("Form der Wand 2 entfernen");
    assert_eq!(t.p.book.volumes.forms.0.len(), 2, "Die Vorschau ändert das Projekt nicht");
    t.klick("Entfernen");
    assert!(!t.p.book.volumes.forms.0.contains_key(&GEBOGEN));
    t.taste(Key::Z, STRG);
    assert_eq!(t.p.book.volumes.forms.0.len(), 2);
    assert!(t.p.wandformen.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = offen(groesse, false);
        t.finden("Alle Wände gerade");
        t.p.wandformen = Default::default();
        t.p.wandform_oeffnen(GEBOGEN);
        t.ruhe();
        for text in ["Form der Wand 2", "Stich des Bogens in m, nach innen positiv", "Fenster 12 am Anfang"] {
            t.finden(text);
        }
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.wandformen.open);
    }
}
