//! BIM-13 · Wandanschluss, Auflager und Attika. Die Sollwerte sind von Hand
//! oder über ein unabhängiges Raster gerechnet.
use super::flaechen::{hoehe, innen};
use super::vorgang::Vorgabe;
use super::wand::{dreiecke, koepfe, Wandkopf};
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind as ItemKind};

pub(super) fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
pub(super) fn plan(doc: Doc, haus: bool) -> Plan {
    let mut p = Plan::new(&Default::default());
    p.replace(doc, "Haus");
    if haus {
        p.book.house = Some(crate::gebaeude::House::new(&p.doc).unwrap());
    }
    p
}
/// Rechteckhaus 10 × 6 m in den Wandachsen, 36 cm Außenwand.
pub(super) fn rechteck() -> Doc {
    let e = [Pt::new(0., 0.), Pt::new(10., 0.), Pt::new(10., 6.), Pt::new(0., 6.)];
    let mut d = Doc::default();
    for i in 0..4 {
        d.items.push(Item {
            id: i as u32 + 1,
            kind: ItemKind::Wall,
            a: e[i],
            b: e[(i + 1) % 4],
            thick: 0.36,
            ..Item::default()
        });
    }
    d
}
pub(super) fn dach(p: &mut Plan, punkt: Pt, form: Form, typ: &str) -> Dach {
    let neigung = if form == Form::Flach { FLACH } else { 35. };
    let traufe = p.dach_auflage(p.book.index(), Dachtyp::finden(typ).unwrap(), neigung);
    let v = Vorgabe { form, traufe, typ: typ.into(), ..Default::default() };
    p.dach_aus_gebaeude(punkt, &v).unwrap();
    daecher(&p.book).last().unwrap().clone()
}
/// Jede Kante kommt in beiden Richtungen gleich oft vor, kein Dreieck ist
/// ohne Fläche.
pub(super) fn geschlossen(k: &Wandkopf) -> bool {
    let key = |(p, z): (Pt, f64)| [p.x, p.y, z].map(|v| (v * 1e5).round() as i64);
    let mut m = std::collections::BTreeMap::new();
    for f in dreiecke(&k.huelle, 0., [0; 3]) {
        let [a, b, c] = f.points.map(key);
        if a == b || b == c || a == c {
            println!("Dreieck ohne Fläche: {:?}", f.points);
            return false;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *m.entry((p.min(q), p.max(q))).or_insert(0i32) += if p < q { 1 } else { -1 };
        }
    }
    let offen: Vec<_> = m.iter().filter(|(_, n)| **n != 0).collect();
    if !offen.is_empty() {
        println!("Wand {} offen: {offen:?}\n{:?}", k.wand, k.huelle);
    }
    !m.is_empty() && offen.is_empty()
}

#[test]
fn satteldach_fuehrt_giebel_und_traufwaende_auf_gehrung() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Pt::new(5., 3.), Form::Sattel, TYPEN[0].key);
    assert!(d.waende, "Neue Dächer führen die Außenwände");
    let k = koepfe(&p.doc, &p.book);
    assert_eq!(k.len(), 4);
    // Außen 10,36 × 6,36 m. Die Höhe über dem Auflager ist tan 35° mal
    // Abstand von der Traufe. Inhalt außen minus Inhalt innen.
    let t = 35f64.to_radians().tan();
    let (l, b, w) = (10.36, 6.36, 0.36);
    let soll = t * (l * b * b / 4. - (l - 2. * w) * (b * b / 4. - w * w));
    let ist: f64 = k.iter().map(Wandkopf::volumen).sum();
    // Die Traufhöhe ist auf Millimeter gerundet, die Wandfläche 11,5 m².
    near(ist, soll, 0.0005 * 11.6 + 1e-3);
    // Der Giebel reicht bis zum First, die Traufwand nur 36 cm · tan 35°.
    let auflager = wand::auflager(&p.doc, &p.book, 0);
    let hoch = |id: u32| k.iter().find(|k| k.wand == id).unwrap().hoechste() - auflager;
    near(hoch(2), 3.18 * t, 1e-3);
    near(hoch(4), 3.18 * t, 1e-3);
    near(hoch(1), 0.36 * t, 1e-3);
    for k in &k {
        let schichten: f64 = k.teile.iter().map(|t| t.volumen()).sum();
        near(schichten, k.volumen(), 1e-6);
        assert!(geschlossen(k), "Wand {}", k.wand);
    }
}

#[test]
fn jede_dachform_schliesst_die_aussenwaende_des_l_hauses() {
    // Zelt, Tonne und Shed lehnen das L ab, das Mansarddach hat zwei Neigungen.
    // Sie stehen in `formtest.rs`.
    let formen = [Form::Flach, Form::Pult, Form::Sattel, Form::Walm, Form::Kombiniert, Form::Krueppelwalm];
    for (form, haus) in formen.into_iter().flat_map(|f| [(f, false), (f, true)]) {
        let mut p = plan(crate::beispiel::haus(), haus);
        let typ = if form == Form::Flach { AUF_PLATTE } else { TYPEN[0].key };
        let d = dach(&mut p, Pt::new(4., 4.), form, typ);
        let k = koepfe(&p.doc, &p.book);
        // Ein Raster mit 2 cm rechnet denselben Inhalt ohne Schnittflächen.
        // Die ungleichen Startwerte halten es von Grat und Kehle fern.
        let aussen = umriss::aus_waenden(&p.doc).unwrap();
        let kern = umriss::versatz(&aussen, &vec![-0.36; aussen.len()]).unwrap();
        let f = d.flaechen().unwrap();
        let dicke = d.dachtyp().dicke() / d.neigung().to_radians().cos();
        let start = wand::auflager(&p.doc, &p.book, 0);
        let mut soll = 0.;
        for i in 0..618 {
            for j in 0..418 {
                let q = Pt::new(-0.17 + i as f64 * 0.02, -0.1737 + j as f64 * 0.02);
                if innen(&aussen, q) && !innen(&kern, q) {
                    let h = hoehe(&f, q).unwrap_or_else(|| panic!("{form:?} {haus}: Lücke im Dach bei {q:?}")) - dicke - start;
                    soll += h.max(0.) * 0.02 * 0.02;
                }
            }
        }
        let ist: f64 = k.iter().map(Wandkopf::volumen).sum();
        near(ist, soll, 0.01 * soll.max(0.5));
        for k in &k {
            assert!((1..=6).contains(&k.wand), "{form:?}: Innenwand {}", k.wand);
            assert!(geschlossen(k), "{form:?} {haus} Wand {}", k.wand);
            let schichten: f64 = k.teile.iter().map(|t| t.volumen()).sum();
            near(schichten, k.volumen(), 1e-5);
        }
        if form == Form::Sattel {
            assert_eq!(k.len(), 6, "Auch Wände unter First und Kehle");
        }
    }
}

#[test]
fn attika_steht_auf_der_dachplatte_und_begrenzt_das_dach() {
    let mut p = plan(crate::beispiel::haus(), true);
    let d = dach(&mut p, Pt::new(4., 4.), Form::Flach, AUF_PLATTE);
    p.dach_attika(&d.id, Some(0.25)).unwrap();
    let d = daecher(&p.book)[0].clone();
    assert_eq!(d.attika, Some(Attika { hoehe: 0.25, breite: 0.36, abdeckung: None }));
    // Dachfläche innerhalb der Wände: 7,64 · 2 + 11,64 · 5,64 m².
    let f = d.flaechen().unwrap();
    near(f.iter().map(|x| x.grundflaeche()).sum(), 80.9296, 1e-6);
    // Außenmaß 95,3296 m², also 14,40 m² Wandquerschnitt.
    let start = wand::auflager(&p.doc, &p.book, 0);
    let oben = d.attika_oben().unwrap();
    let hoch = f.iter().flat_map(|x| x.ring.iter().map(|&q| x.ebene.at(q))).fold(f64::MIN, f64::max);
    near(oben, hoch + 0.25, 1e-9);
    let k = koepfe(&p.doc, &p.book);
    assert_eq!(k.len(), 6);
    near(k.iter().map(Wandkopf::volumen).sum(), 14.4 * (oben - start), 1e-3);
    assert!(k.iter().all(geschlossen));
    // Am geneigten Dach gibt es keine Attika.
    let e = p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 20. }).unwrap_err();
    assert!(e.contains("Attika"), "{e}");
    p.dach_attika(&d.id, None).unwrap();
    assert_eq!(daecher(&p.book)[0].attika, None);
}

#[test]
fn aufliegendes_dach_folgt_neigung_und_typ() {
    let mut p = plan(crate::beispiel::haus(), true);
    let d = dach(&mut p, Pt::new(4., 4.), Form::Sattel, TYPEN[0].key);
    let h = p.book.house.as_ref().unwrap();
    // Decke, Dachplatte und 415 mm Ziegeldach, senkrecht gemessen.
    near(d.traufe, h.levels[0].clear + h.roof.depth() + 0.415 / 35f64.to_radians().cos(), 6e-4);
    let luft = |p: &Plan| p.dach_luft(&daecher(&p.book)[0]).unwrap();
    near(luft(&p), 0., 1e-9);
    p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 45. }).unwrap();
    near(luft(&p), 0., 1e-9);
    p.dach_setzen(Aenderung::Typ { dach: d.id.clone(), typ: TYPEN[1].key.into() }).unwrap();
    near(luft(&p), 0., 1e-9);
    p.history(false);
    p.history(false);
    assert_eq!(daecher(&p.book)[0], d, "Neigung und Traufe sind ein Schritt");
    // Eine eigene Traufhöhe bleibt stehen. Zu tief gibt es einen Hinweis.
    let s = p.dach_setzen(Aenderung::Traufe { dach: d.id.clone(), hoehe: d.traufe - 0.1 }).unwrap();
    assert!(s.contains("schneidet 10 cm"), "{s}");
    p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 30. }).unwrap();
    near(daecher(&p.book)[0].traufe, d.traufe - 0.1, 1e-9);
    p.dach_auflegen(&d.id).unwrap();
    near(luft(&p), 0., 1e-9);
}

/// Der Dachkörper hat senkrecht zur Fläche die Dicke des Dachtyps.
#[test]
fn dachdicke_gilt_senkrecht_zur_flaeche() {
    let mut p = plan(rechteck(), false);
    dach(&mut p, Pt::new(5., 3.), Form::Sattel, TYPEN[0].key);
    let v = &p.book.volumes.bodies[0];
    let s = v.sections(0., Pt::new(5., -1.), Pt::new(5., 7.));
    let lot = s[0].z0 - s[0].underside(s[0].z0);
    near(lot * 35f64.to_radians().cos(), 0.415, 1e-9);
}

#[test]
fn koerper_stehen_in_3d_mengen_und_ifc() {
    let mut p = plan(crate::beispiel::haus(), true);
    let d = dach(&mut p, Pt::new(4., 4.), Form::Kombiniert, TYPEN[0].key);
    let k = koepfe(&p.doc, &p.book);
    let volumen: f64 = k.iter().map(Wandkopf::volumen).sum();
    let mut ohne = p.book.clone();
    vorgang::anwenden(&mut ohne, Aenderung::Waende { dach: d.id.clone(), an: false }).unwrap();
    assert!(koepfe(&p.doc, &ohne).is_empty());
    // Materialauszug: Die Schichten wachsen genau um die Wandköpfe.
    let summe = |b: &Book| crate::schichten::mengen(&p.doc, b).iter().map(|m| m.volume).sum::<f64>();
    near(summe(&p.book) - summe(&ohne), volumen, 1e-5);
    // Mengenliste und IFC nennen jede geführte Wand einmal.
    let zeilen = |b: &Book| {
        let t = crate::mengen::tables(&p.doc, b, &b.meta);
        t.iter().flat_map(|t| &t.rows).filter(|r| r.iter().any(|c| c.contains("Wand bis Dach"))).count()
    };
    assert_eq!((zeilen(&p.book), zeilen(&ohne)), (k.len(), 0));
    let ifc = |b: &Book| crate::ifc::write(&p.doc, b, &b.meta).unwrap().matches(" bis Dach'").count();
    assert_eq!((ifc(&p.book), ifc(&ohne)), (k.len(), 0));
    // 3D: Mit Dach ist die Wand darunter zu sehen, ohne Dach entfällt sie.
    let bild = |b: &Book, cap: bool| crate::raum::gebaeude(&p.doc, b, None, 0.6, 0.3, 320, 240, 0., cap).pixels;
    assert_ne!(bild(&p.book, true), bild(&ohne, true));
    assert_eq!(bild(&p.book, false), bild(&ohne, false));
}

#[test]
fn alte_projekte_und_untere_geschosse_bleiben_unveraendert() {
    let mut p = plan(crate::beispiel::haus(), true);
    dach(&mut p, Pt::new(4., 4.), Form::Sattel, TYPEN[0].key);
    let mut alt = daecher(&p.book)[0].clone();
    alt.waende = false;
    let text = serde_json::to_string(&alt).unwrap();
    assert!(!text.contains("waende") && !text.contains("attika"), "{text}");
    assert_eq!(serde_json::from_str::<Dach>(&text).unwrap(), alt);
    // Steht auf allen Wänden ein weiteres Geschoss, endet dort kein Dach.
    let mut h = crate::gebaeude::House::new(&p.doc).unwrap();
    h.add(&p.doc, true).unwrap();
    p.book.house = Some(h);
    assert!(koepfe(&p.doc, &p.book).is_empty());
}
