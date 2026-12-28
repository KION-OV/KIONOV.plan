//! BIM-33 · Abnahme des Achsrasters. Alle Sollwerte sind vorab von Hand
//! gerechnet, siehe Plan-Rust/Test/BIM-33/Achsraster.md. Die Maße des
//! Prüfgebäudes sind frei gewählt.
use super::ansicht::{ansicht_zeichnen, flaechen, schnitt_zeichnen, stationen};
use super::bindung::Halt;
use super::werkzeug::{fang, felder_lesen, felder_text};
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::fensterprobe::achsenbild as probe;
use crate::ifc_schema::Schema;
use crate::kern::{Doc, Item, Kind};
use crate::stuetze::{Teil, STANDARD_STUETZE};
use eframe::egui::Context;
use serde_json::json;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn am(a: Pt, b: Pt) {
    assert!(a.dist(b) < 1e-6, "{a:?} != {b:?}");
}
fn gebaeude() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    probe::laden(&mut p);
    p
}
fn schieben(achse: &str, um: f64) -> Auftrag {
    Auftrag::Verschieben { achse: achse.into(), um, folgende: false }
}
fn nein(p: &mut Plan, a: &Auftrag) -> String {
    let (d, b) = (p.doc.clone(), p.book.clone());
    let e = a.ausfuehren(p).unwrap_err();
    assert!(e.ends_with("Keine Änderung."), "{e}");
    assert!(p.doc == d && p.book == b, "Eine Ablehnung ändert nichts");
    e
}
fn plan(p: &Plan, i: usize) -> &Doc {
    p.book.house.as_ref().unwrap().doc(&p.doc, i)
}
/// Außenwände eines Geschosses in der Reihenfolge A, 5, D, 1.
fn aussen(p: &Plan, i: usize) -> Vec<&Item> {
    plan(p, i).items.iter().filter(|w| w.kind == Kind::Wall && w.thick > 0.2).collect()
}
fn lagen(p: &Plan, s: Schar) -> Vec<f64> {
    p.book.achsen.raster[0].schar(s).iter().map(|a| a.lage).collect()
}
fn volumen(p: &Plan) -> f64 {
    let gebunden = |id: &u32| p.book.achsen.bindungen.contains_key(&Glied::Stuetze(*id));
    let mitte = p.book.tragwerk.stuetzen.iter().filter(|(id, _)| gebunden(id)).count() as f64;
    mitte * 0.3 * 0.3 * 3.
}
type Stand = (Doc, Option<crate::gebaeude::House>, crate::stuetze::Tragwerk, Achsraster, Vec<(Pt, Pt)>);
fn stand(p: &Plan) -> Stand {
    let b = &p.book;
    let f = b.volumes.footings.items.iter().map(|f| (f.a, f.b)).collect();
    (p.doc.clone(), b.house.clone(), b.tragwerk.clone(), b.achsen.clone(), f)
}

#[test]
fn raster_bindet_zwanzig_stuetzen_und_vier_waende_je_geschoss() {
    let p = gebaeude();
    assert_eq!(lagen(&p, Schar::Zahlen), probe::ZAHLEN);
    assert_eq!(lagen(&p, Schar::Buchstaben), probe::BUCHSTABEN);
    let namen: Vec<_> = p.book.achsen.alle().map(|x| x.2.name.as_str()).collect();
    assert_eq!(namen, ["1", "2", "3", "4", "5", "A", "B", "C", "D"]);
    let zahl = |f: fn(&Glied) -> bool| p.book.achsen.bindungen.keys().filter(|g| f(g)).count();
    assert_eq!(zahl(|g| matches!(g, Glied::Stuetze(_))), 60);
    assert_eq!(zahl(|g| matches!(g, Glied::Wand(_))), 12);
    assert_eq!(zahl(|g| matches!(g, Glied::Traeger(_))), 1);
    assert_eq!(zahl(|g| matches!(g, Glied::Fundament(_))), 1);
    nah(volumen(&p), 16.2);
    // Die freie Wand und die freie Stütze hängen an nichts.
    assert!(!p.book.achsen.bindungen.contains_key(&Glied::Wand(90)));
    assert_eq!(p.book.tragwerk.stuetzen.len(), 61);
}

/// Achse 5 um 0,60 m: Geometrie, Mengen und freie Bauteile in allen Geschossen.
#[test]
fn achse_5_rueckt_in_allen_geschossen() {
    let mut p = gebaeude();
    let schritte = p.back.len();
    let text = schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    assert!(text.contains("12 Stützen, 9 Wände, 1 Träger und 1 Fundament rücken in 3 Geschossen mit"), "{text}");
    assert_eq!(p.back.len(), schritte + 1, "Ein Schritt im Verlauf");
    assert_eq!(lagen(&p, Schar::Zahlen), [0., 6., 12., 16.5, 23.1]);
    let mut gesamt = 0.;
    for i in 0..3 {
        let w = aussen(&p, i);
        let laengen: Vec<f64> = w.iter().map(|w| w.a.dist(w.b)).collect();
        for (ist, soll) in laengen.iter().zip([23.1, 15., 23.1, 15.]) {
            nah(*ist, soll);
        }
        nah(laengen.iter().sum(), 76.2);
        gesamt += laengen.iter().sum::<f64>();
        am(w[1].a, pt(23.1, 0.));
        am(w[1].b, pt(23.1, 15.));
        let f: Vec<&Item> = plan(&p, i).items.iter().filter(|f| f.kind == Kind::Window).collect();
        am(f[0].a, pt(23.1, 2.));
        am(f[0].b, pt(23.1, 3.2));
        am(f[1].a, pt(2., 15.));
        am(f[1].b, pt(3.2, 15.));
        let h = p.book.house.as_ref().unwrap();
        nah(crate::platte::flaeche(&h.levels[i].plate.outline).abs(), 346.5);
        let auf = |x: f64| p.book.tragwerk.stuetzen.values().filter(|s| s.ebene == i && (s.fuss.x - x).abs() < 1e-6).count();
        assert_eq!((auf(23.1), auf(22.5), auf(16.5)), (4, 0, 4));
    }
    nah(gesamt, 228.6);
    nah(crate::platte::flaeche(&p.book.house.as_ref().unwrap().roof.outline).abs(), 346.5);
    nah(volumen(&p), 16.2);
    let t = &p.book.tragwerk.traeger[&1];
    am(t.a, pt(16.5, 5.));
    am(t.b, pt(23.1, 5.));
    let f = &p.book.volumes.footings.items[0];
    am((f.a + f.b) * 0.5, pt(23.1, 5.));
    // Freie Bauteile bleiben stehen.
    let frei = p.doc.items.iter().find(|w| w.id == 90).unwrap();
    assert_eq!((frei.a, frei.b), (pt(9., 2.), pt(9., 8.)));
    assert!(p.book.tragwerk.stuetzen.values().any(|s| s.fuss == pt(3., 2.5)));
}

#[test]
fn mengen_folgen_der_achse() {
    let mut p = gebaeude();
    let zahl = |t: &str| t.replace(',', ".").parse::<f64>().unwrap();
    // Bruttofläche der Außenwände, Fläche der Platte über Gelände, Trägerlänge und -volumen.
    let lesen = |p: &Plan| {
        let t = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
        let waende: f64 = t[1].rows.iter().filter(|r| r[1].starts_with("W-") && r[3] == "300").map(|r| zahl(&r[4])).sum();
        let platte = t[1].rows.iter().find(|r| r[1].starts_with("P-02")).map(|r| zahl(&r[4])).unwrap();
        let s = t.iter().find(|t| t.title == "Stützen und Träger").unwrap();
        let r = s.rows.iter().find(|r| r[1].starts_with("Träger")).unwrap();
        (waende, platte, zahl(&r[4]), zahl(&r[5]))
    };
    let (w, f, l, v) = lesen(&p);
    for (a, b) in [(w, 675.), (f, 337.5), (l, 6.), (v, 0.9)] {
        nah(a, b);
    }
    schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    let (w, f, l, v) = lesen(&p);
    for (a, b) in [(w, 685.8), (f, 346.5), (l, 6.6), (v, 0.99)] {
        nah(a, b);
    }
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    let zeile = |n: &str| t.rows.iter().find(|r| r[1] == n).unwrap().clone();
    assert_eq!(zeile("5")[2..], ["23,10", "", "9", "12", "1", "1"].map(String::from));
    assert_eq!(zeile("4")[3], "6,60");
}

#[test]
fn ruecknahme_wiederholen_und_erneut_oeffnen() {
    let mut p = gebaeude();
    let vorher = stand(&p);
    schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    let nachher = stand(&p);
    assert!(vorher != nachher);
    p.history(false);
    assert!(stand(&p) == vorher, "Ein Schritt stellt alles wieder her");
    p.history(true);
    assert!(stand(&p) == nachher);

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    let mut q = Box::new(Plan::new(&Context::default()));
    q.load_project(doc, book, "Achsraster");
    assert!(stand(&q) == nachher, "Achsen und Bindungen überstehen das Speichern");
    schieben("5", -0.6).ausfuehren(&mut q).unwrap();
    for (a, b) in aussen(&q, 2).iter().zip([22.5, 15., 22.5, 15.]) {
        nah(a.a.dist(a.b), b);
    }
}

#[test]
fn innere_achse_bewegt_nur_ihre_stuetzen() {
    let mut p = gebaeude();
    let (doc, haus) = (p.doc.clone(), p.book.house.clone());
    let e = schieben("3", 0.6).anwenden(&p.doc, &p.book).unwrap();
    assert_eq!((e.folgen.stuetzen, e.folgen.waende, e.folgen.platten), (12, 0, 0));
    schieben("3", 0.6).ausfuehren(&mut p).unwrap();
    let r = &p.book.achsen.raster[0];
    let felder: Vec<f64> = r.felder(Schar::Zahlen, true).iter().map(|f| f.2).collect();
    [6., 6.6, 3.9, 6.].iter().zip(&felder).for_each(|(a, b)| nah(*a, *b));
    assert_eq!(r.spanne(Schar::Zahlen), (0., 22.5));
    assert!(p.doc == doc && p.book.house == haus);
}

#[test]
fn folgende_achsen_behalten_ihre_felder() {
    let mut p = gebaeude();
    Auftrag::Verschieben { achse: "4".into(), um: 0.6, folgende: true }.ausfuehren(&mut p).unwrap();
    let felder: Vec<f64> = p.book.achsen.raster[0].felder(Schar::Zahlen, true).iter().map(|f| f.2).collect();
    [6., 6., 5.1, 6.].iter().zip(&felder).for_each(|(a, b)| nah(*a, *b));
    nah(p.book.achsen.achse("5").unwrap().2.lage, 23.1);
}

#[test]
fn gedrehtes_teilraster_nimmt_seine_stuetze_mit() {
    let mut p = gebaeude();
    probe::teilraster().ausfuehren(&mut p).unwrap();
    let a = &p.book.achsen;
    let namen: Vec<_> = a.raster[1].linien().map(|x| x.1.name.clone()).collect();
    assert_eq!(namen, ["6", "7", "E", "F"]);
    let linien = |a: &Achsraster, n: &str| a.alle().find(|x| x.2.name == n).unwrap().3;
    let kreuz = |a: &Achsraster, m: &str, n: &str| linien(a, m).schnitt(&linien(a, n)).unwrap();
    am(kreuz(a, "7", "E"), pt(34.330127, 2.5));
    am(kreuz(a, "6", "F"), pt(28., 3.464102));
    let ort = kreuz(a, "7", "F");
    am(ort, pt(32.330127, 5.964102));
    crate::stuetze::Auftrag::Stuetzen { ebene: 1, typ: STANDARD_STUETZE.into(), punkte: vec![ort], drehung: 30. }
        .ausfuehren(&mut p)
        .unwrap();
    let id = *p.book.tragwerk.stuetzen.keys().last().unwrap();
    let b = p.book.achsen.bindungen[&Glied::Stuetze(id)].text(&p.book.achsen);
    assert_eq!(b, "7 · F", "Neue Bauteile auf einem Achskreuz werden gebunden");
    schieben("7", 0.6).ausfuehren(&mut p).unwrap();
    am(p.book.tragwerk.stuetzen[&id].fuss, pt(32.849742, 6.264102));
    // Das gerade Raster ist davon nicht betroffen.
    nah(aussen(&p, 0)[0].b.x, 22.5);
}

#[test]
fn zwischenachsen_namen_und_abgelehnte_eingaben() {
    let mut p = gebaeude();
    let neu = |lage: f64| Auftrag::Achse { raster: 1, schar: Schar::Zahlen, lage, zwischen: None, name: None };
    neu(9.).ausfuehren(&mut p).unwrap();
    neu(10.).ausfuehren(&mut p).unwrap();
    let namen = |p: &Plan| p.book.achsen.raster[0].zahlen.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
    assert_eq!(namen(&p), ["1", "2", "2.1", "2.2", "3", "4", "5"]);
    // Die Hauptmaße zählen Zwischenachsen nicht mit.
    assert_eq!(p.book.achsen.raster[0].felder(Schar::Zahlen, true).len(), 4);
    neu(28.).ausfuehren(&mut p).unwrap();
    assert_eq!(namen(&p).last().unwrap(), "6");
    Auftrag::Nummerieren { raster: 1, schar: Schar::Zahlen, ab: "11".into() }.ausfuehren(&mut p).unwrap();
    assert_eq!(namen(&p), ["11", "12", "12.1", "12.2", "13", "14", "15", "16"]);
    Auftrag::Umbenennen { achse: "11".into(), name: "X1".into() }.ausfuehren(&mut p).unwrap();
    for (a, warum) in [
        (Auftrag::Umbenennen { achse: "12".into(), name: "x1".into() }, "schon vergeben"),
        (schieben("12", 20.), "darüber hinaus"),
        (schieben("99", 1.), "gibt es nicht"),
        (schieben("12", 0.), "mindestens 1 mm"),
        (neu(6.02), "weniger als 10 cm"),
        (Auftrag::Loesen { bauteile: vec![Glied::Wand(90)] }, "hängt an keiner Achse"),
        (Auftrag::Binden { bauteile: vec![Glied::Wand(4711)], bis: 1. }, "gibt es nicht"),
    ] {
        let e = nein(&mut p, &a);
        assert!(e.contains(warum), "{a:?}: {e}");
    }
    // Buchstaben lassen I und O aus.
    assert_eq!([7, 8, 12, 13, 23, 24].map(buchstabe), ["H", "J", "N", "P", "Z", "AA"]);
}

/// Von Hand verschobene Bauteile bleiben gebunden, gelöste bleiben stehen.
#[test]
fn bindung_folgt_der_zeichnung() {
    let mut p = gebaeude();
    let id = p.book.tragwerk.stuetze_an(0, pt(22.5, 10.), 0.01).unwrap().id;
    let g = Glied::Stuetze(id);
    crate::stuetze::Auftrag::Verschieben { teil: Teil::Stuetze(id), dx: 0.2, dy: 0. }.ausfuehren(&mut p).unwrap();
    let fuenf = p.book.achsen.achse("5").unwrap().2.id;
    let halt = |p: &Plan| -> Halt { *p.book.achsen.bindungen[&g].punkte[0].iter().find(|h| h.achse == fuenf).unwrap() };
    nah(halt(&p).abstand, 0.2);
    schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    am(p.book.tragwerk.stuetzen[&id].fuss, pt(23.3, 10.));
    Auftrag::Loesen { bauteile: vec![g.clone()] }.ausfuehren(&mut p).unwrap();
    schieben("5", 0.4).ausfuehren(&mut p).unwrap();
    am(p.book.tragwerk.stuetzen[&id].fuss, pt(23.3, 10.));
    crate::stuetze::Auftrag::Entfernen { teil: Teil::Stuetze(id) }.ausfuehren(&mut p).unwrap();
    assert!(!p.book.achsen.bindungen.contains_key(&g));
    // Eine entfernte Achse gibt ihre Bauteile frei, die andere Richtung bleibt.
    Auftrag::AchseEntfernen { achse: "3".into() }.ausfuehren(&mut p).unwrap();
    let id = p.book.tragwerk.stuetze_an(1, pt(12., 5.), 0.01).unwrap().id;
    assert_eq!(p.book.achsen.bindungen[&Glied::Stuetze(id)].text(&p.book.achsen), "B");
}

#[test]
fn eingabe_der_feldweiten_und_fang() {
    assert_eq!(felder_lesen("4 x 6,00").unwrap(), [6.; 4]);
    assert_eq!(felder_lesen("2x6; 4,5; 6").unwrap(), [6., 6., 4.5, 6.]);
    assert_eq!(felder_lesen("6 m; 450 cm").unwrap(), [6., 4.5]);
    assert!(felder_lesen("").unwrap().is_empty());
    assert!(felder_lesen("a x 6").is_err() && felder_lesen("0,05").is_err());
    assert_eq!(felder_text(&[6., 6., 4.5, 6.]), "2 x 6,00; 4,50; 6,00");

    let p = gebaeude();
    let a = &p.book.achsen;
    let roh = pt(12.04, 5.03);
    assert_eq!(fang(a, roh, (pt(12., 5.), "Raster"), 0.1), (pt(12., 5.), "Achskreuz"));
    let roh = pt(12.04, 7.31);
    assert_eq!(fang(a, roh, (pt(12.1, 7.3), "Raster"), 0.1), (pt(12., 7.3), "Rasterachse"));
    // Ein Wandende bleibt näher als die Achse daneben.
    let ende = (pt(12.05, 7.3), "Endpunkt");
    assert_eq!(fang(a, roh, ende, 0.1), ende);
    assert_eq!(fang(a, pt(13., 7.3), (pt(13., 7.3), "Frei"), 0.1).1, "Frei");
}

fn texte(d: &crate::planblatt::Drawing) -> Vec<String> {
    let text = |m: &crate::planblatt::Mark| match m {
        crate::planblatt::Mark::Text(_, t, ..) => Some(t.clone()),
        _ => None,
    };
    d.marks.iter().filter_map(text).collect()
}

/// Grundriss, Schnitt, Ansicht und 3D zeigen dieselben Maße.
#[test]
fn darstellungen_zeigen_dieselben_achsmasse() {
    let mut p = gebaeude();
    schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    let (doc, book) = (&p.doc, &p.book);
    for i in 0..3 {
        let t = texte(&crate::planblatt::grundriss(doc, book, &book.meta, i).unwrap());
        for soll in ["1", "5", "A", "D", "4,50", "6,60", "23,10", "15,00"] {
            assert!(t.iter().any(|x| x == soll), "Geschoss {i}: {soll} fehlt in {t:?}");
        }
    }
    // Schnitt von x = −1,50 m aus.
    let achse = [pt(-1.5, 7.5), pt(24., 7.5)];
    let st = stationen(book, achse[0], achse[1]);
    let wege: Vec<f64> = st.iter().map(|s| s.weg).collect();
    assert_eq!(wege.len(), 5);
    [1.5, 7.5, 13.5, 18., 24.6].iter().zip(&wege).for_each(|(a, b)| nah(*a, *b));
    let mut b = crate::papier::Bild::default();
    schnitt_zeichnen(&mut b, book, achse, |s| s as f32 * 40., 0., 400.);
    let t: Vec<&str> = b
        .marks
        .iter()
        .filter_map(|m| match m {
            crate::papier::Mark::Text(_, t, ..) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(["1", "5", "4,50", "6,60"].iter().all(|s| t.contains(s)), "{t:?}");
    // Ansicht von Süden: nur die Achsen 1 bis 5 laufen in Blickrichtung.
    let mut d = crate::planblatt::Drawing::default();
    d.line(eframe::egui::pos2(0., 0.), eframe::egui::pos2(231., 90.), 0.1, 0);
    ansicht_zeichnen(&mut d, book, |p| (p.x, p.y), |x| x as f32 * 10., true);
    let t = texte(&d);
    assert!(["1", "5", "4.50", "6.60"].iter().all(|s| t.iter().any(|x| x == s)), "{t:?}");
    assert!(!t.iter().any(|x| x == "A"));
    // 3D: Streifen am Boden genau auf Achse 5.
    let (mut neu, mut alt) = (0, 0);
    flaechen(book, 0., None, |tri, _| {
        let auf = |x: f64| tri.iter().all(|(p, _)| (p.x - x).abs() < 0.02);
        neu += usize::from(auf(23.1));
        alt += usize::from(auf(22.5));
    });
    assert!(neu > 0 && alt == 0, "{neu} {alt}");
}

/// Endpunkte einer Achse in der IFC-Datei.
fn ifc_achse(ifc: &str, name: &str) -> [[f64; 2]; 2] {
    let satz = |id: &str| ifc.lines().find(|l| l.starts_with(&format!("#{id}="))).unwrap();
    let innen = |l: &str| l[l.rfind('(').unwrap() + 1..l.find(')').unwrap()].to_owned();
    let l = ifc.lines().find(|l| l.contains(&format!("IFCGRIDAXIS('{name}',"))).unwrap_or_else(|| panic!("Achse {name}"));
    let linie = l.split('#').nth(2).unwrap().split(',').next().unwrap();
    let ends: Vec<[f64; 2]> = innen(satz(linie))
        .split(',')
        .map(|p| {
            let v: Vec<f64> = innen(satz(p.trim_start_matches('#'))).split(',').map(|x| x.parse().unwrap()).collect();
            [v[0], v[1]]
        })
        .collect();
    [ends[0], ends[1]]
}

#[test]
fn ifc_enthaelt_die_achsen_beider_schemata() {
    let mut p = gebaeude();
    let export = |p: &Plan, s: Schema| crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap().0;
    let pruefe = |ifc: &str, name: &str, soll: [[f64; 2]; 2]| {
        for (a, b) in ifc_achse(ifc, name).iter().flatten().zip(soll.iter().flatten()) {
            nah(*a, *b);
        }
    };
    let guid = |ifc: &str| {
        let l = ifc.lines().find(|l| l.contains("=IFCGRID(")).unwrap();
        l.split('\'').nth(1).unwrap().to_owned()
    };
    for s in Schema::ALLE {
        let vor = export(&p, s);
        pruefe(&vor, "5", [[22.5, 2.], [22.5, -17.]]);
        pruefe(&vor, "D", [[-2., -15.], [24.5, -15.]]);
        schieben("5", 0.6).ausfuehren(&mut p).unwrap();
        let nach = export(&p, s);
        pruefe(&nach, "5", [[23.1, 2.], [23.1, -17.]]);
        pruefe(&nach, "D", [[-2., -15.], [25.1, -15.]]);
        assert_eq!(guid(&vor), guid(&nach), "Die Kennung bleibt");
        assert_eq!(nach.matches("=IFCGRIDAXIS(").count(), 9);
        assert_eq!(nach.matches("=IFCGRID(").count(), 1);
        p.history(false);
    }
    probe::teilraster().ausfuehren(&mut p).unwrap();
    let ifc = export(&p, Schema::Ifc4);
    assert_eq!(ifc.matches("=IFCGRID(").count(), 2);
    // Achse 6 läuft durch (30 | 0), die Richtung ist um 30° gedreht.
    let [a, b] = ifc_achse(&ifc, "6");
    nah((b[0] - a[0]).atan2(b[1] - a[1]).to_degrees().abs(), 150.);
}

/// Projekte ohne Raster bleiben unverändert und schreiben kein neues Feld.
#[test]
fn projekte_ohne_achsen_bleiben_gleich() {
    let (doc, book) = probe::modell();
    let text = serde_json::to_string(&book).unwrap();
    assert!(!text.contains("\"achsen\""));
    let alt: Book = serde_json::from_str(&text).unwrap();
    assert!(alt.achsen.is_empty() && tabelle(&doc, &alt, &alt.meta).is_none());
    let ifc = crate::ifc::write_schema(&doc, &alt, &crate::ausgabe::Meta::project("Ohne Achsen"), Schema::Ifc4).unwrap();
    assert!(!ifc.contains("IFCGRID"));
}

#[test]
fn hand_und_agent_liefern_denselben_stand() {
    use crate::agent::fachauftraege::probe::{ablauf, Fall};
    let auftrag = json!({"auftrag": "verschieben", "achse": "5", "um": 0.6});
    let mut p = gebaeude();
    let v = ablauf(
        &mut p,
        &Fall {
            fach: &FACHAUFTRAG,
            gut: auftrag.clone(),
            unbekannt: json!({"auftrag": "verschieben", "achse": "Z9", "um": 0.6}),
            stand: |p| (p.book.achsen.clone(), p.book.tragwerk.clone()),
        },
    );
    assert!(v.aenderungen.iter().any(|z| z.nachher.as_deref().is_some_and(|t| t.contains("6,60"))), "{v:?}");
    let (mut hand, mut agent) = (gebaeude(), gebaeude());
    schieben("5", 0.6).ausfuehren(&mut hand).unwrap();
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    assert!(stand(&hand) == stand(&agent));
}

/// Der Rechtsklick findet das Fundament unter Stütze und Decke. Gelöst bleibt
/// es stehen, gebunden rückt es mit.
#[test]
fn fundament_unter_dem_zeiger_binden_und_loesen() {
    let mut p = gebaeude();
    let g = Glied::Fundament(probe::FUNDAMENT.into());
    let bei = |p: &Plan, x: f64, y: f64| super::bindung::fundament_bei(&p.book, 0, pt(x, y));
    // 1,20 × 1,20 m um (22,50 | 5,00).
    assert_eq!(bei(&p, 22., 5.5), Some(g.clone()));
    assert_eq!(bei(&p, 21.8, 5.), None);
    assert_eq!(super::bindung::fundament_bei(&p.book, 1, pt(22.5, 5.)), None);
    Auftrag::Loesen { bauteile: vec![g.clone()] }.ausfuehren(&mut p).unwrap();
    schieben("5", 0.6).ausfuehren(&mut p).unwrap();
    assert_eq!(bei(&p, 22., 5.5), Some(g.clone()), "Frei bleibt es stehen");
    Auftrag::Binden { bauteile: vec![g.clone()], bis: 1. }.ausfuehren(&mut p).unwrap();
    schieben("5", 0.4).ausfuehren(&mut p).unwrap();
    // Der Abstand von 0,60 m zur Achse bleibt, die Mitte liegt bei 22,90 m.
    let f = &p.book.volumes.footings.items[0];
    am((f.a + f.b) * 0.5, pt(22.9, 5.));
}
