//! Öffnung in der Dachplatte. Musterhaus mit einem Geschoss, die Platte liegt
//! auf den Wandachsen: 8 × 8 + 4 × 6 = 88 m², 200 mm dick. Darauf ein
//! Flachdach mit 2 % Gefälle, das Maß bergauf ist im Grundriss durch
//! √1,0004 = 1,00019998 geteilt.
//!
//! | Einbau | Rechnung | Öffnung m² |
//! |---|---|---|
//! | Lichtkuppel 1,20 × 1,20 m bei 6 / 4 | 1,44 / 1,00019998 | 1,439712 |
//! | Dachausstieg 0,70 × 1,20 m bei 3 / 4 | 0,84 / 1,00019998 | 0,839832 |
//! | Lüfter Ø 200 mm bei 9 / 4 | π · 0,01 | 0,031416 |
//! | Summe | | 2,310960 |
//!
//! Platte netto 88 − 2,310960 = 85,689040 m², Beton 17,137808 m³.
use super::*;
use crate::baukoerper::dach::wand;
use crate::dacheinbau::platte;
use serde_json::json;

const KUPPEL: f64 = 1.439_712;
const AUSSTIEG: f64 = 0.839_832;
const LUEFTER: f64 = 0.031_416;

/// Beton der Dachplatte in den mitlaufenden Mengen, Grundlage der Baukosten.
pub(crate) fn beton(p: &Plan) -> f64 {
    use crate::mitrechnung::{mengenliste, Modellstand};
    let m = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [1, 0] };
    mengenliste::liste(&m).iter().filter(|z| z.art == "dach/platte").map(|z| z.menge).sum()
}
/// Musterhaus mit Dachplatte und einem Flachdach darauf.
pub(crate) fn flach_auf_platte() -> Box<Plan> {
    let mut p = plan();
    p.create_building(None).unwrap();
    let h = p.book.house.as_ref().unwrap();
    near(crate::platte::flaeche(&h.roof.outline), 88., 1e-9);
    near(h.roof.slab, 0.2, 1e-12);
    let typ = TYPEN.iter().find(|t| t.key == "gruendach-platte").unwrap();
    let traufe = wand::auflager(&p.doc, &p.book, 0) + Dach::aufbauhoehe(typ, FLACH);
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, traufe, typ: typ.key.into(), ..flachdach() })).unwrap();
    p
}
/// BIM-47: Flachdach mit 2 % Gefälle auf der Dachplatte eines rechteckigen
/// Hauses ab 0 / 0, Traufe bei y = 0.
pub(crate) fn flachdach_ueber(p: &mut Plan, x: f64, y: f64) {
    let oben = p.book.house.as_ref().unwrap().levels.len() - 1;
    let typ = TYPEN.iter().find(|t| t.key == "gruendach-platte").unwrap();
    let traufe = wand::auflager(&p.doc, &p.book, oben) + Dach::aufbauhoehe(typ, FLACH);
    let level = p.book.identity.part("storey", oben);
    let d = flachdach();
    let ring = vec![pt(0., 0.), pt(x, 0.), pt(x, y), pt(0., y)];
    let teile = vec![Teil { ring: ring.clone(), ..d.teile[0].clone() }];
    p.dach_setzen(Aenderung::Neu(Dach { level, traufe, typ: typ.key.into(), umriss: ring, teile, ..d })).unwrap();
}
/// BIM-47: Lichtkuppel 1,20 × 1,20 m oder Lüfter Ø 200 mm in diesem Flachdach.
pub(crate) fn im_flachdach(art: Art, id: &str, name: &str, x: f64, y: f64) -> Vorgang {
    let e = if art == Art::Luefter { Einbau { dach: "flach".into(), ..luefter(x, y) } } else { kuppel(x, y) };
    setzen(Einbau { id: id.into(), name: name.into(), art, ..e })
}
pub(crate) fn drei() -> Vec<Vorgang> {
    let ausstieg = Einbau {
        id: "ausstieg".into(),
        name: "Dachausstieg 1".into(),
        art: Art::Dachausstieg,
        breite: 0.7,
        ..kuppel(3., 4.)
    };
    let rohr = Einbau { dach: "flach".into(), ..luefter(9., 4.) };
    [kuppel(6., 4.), ausstieg, rohr].map(setzen).to_vec()
}

#[test]
fn einbauten_oeffnen_die_dachplatte() {
    let mut p = flach_auf_platte();
    let vorher = p.book.clone();
    assert_eq!(platte::abzug(&p.book), 0.);
    p.dacheinbau_setzen(&drei()).unwrap();
    let l = platte::loecher(&p.book);
    assert_eq!(l.len(), 3);
    for (l, soll) in l.iter().zip([KUPPEL, AUSSTIEG, LUEFTER]) {
        near(l.flaeche, soll, 1e-6);
    }
    near(platte::abzug(&p.book), 2.310_960, 1e-6);
    let s = stand(&p.book, "kuppel");
    assert!(!s.offen.iter().any(|t| t.contains("Dachplatte")), "{:?}", s.offen);
    let h = p.book.house.as_ref().unwrap();
    let d = s.platte.unwrap();
    near(d.unten, h.levels[0].clear, 1e-9);
    near(d.oben - d.unten, 0.2, 1e-9);
    // Das Lüftungsrohr geht durch Aufbau und Platte.
    let rohr = koerper(&stand(&p.book, "luefter"));
    near(rohr[0].unten[0].1, h.levels[0].clear, 1e-9);

    // Speichern, Öffnen und Rücknahme.
    let text = serde_json::to_string(&p.book).unwrap();
    let neu: Book = serde_json::from_str(&text).unwrap();
    near(platte::abzug(&neu), 2.310_960, 1e-6);
    p.history(false);
    assert_eq!(p.book, vorher);
    assert_eq!(platte::abzug(&p.book), 0.);
}

#[test]
fn mengen_und_schnitt_enden_an_der_oeffnung() {
    let mut p = flach_auf_platte();
    near(beton(&p), 17.6, 1e-9);
    p.dacheinbau_setzen(&drei()).unwrap();
    near(beton(&p), 17.137_808, 1e-6);
    let t = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
    let zeile = t.iter().flat_map(|t| &t.rows).find(|r| r.iter().any(|z| z.starts_with("D-01 "))).unwrap();
    for soll in ["88,0000", "2,3110", "85,6890", "17,1378"] {
        assert!(zeile.iter().any(|z| z == soll), "{soll} fehlt in {zeile:?}");
    }
    // Schnitt bei y = 4 ab x = −1. Der Lüfter ist ein 24-Eck mit der Fläche
    // des Kreises, an der breitesten Stelle 2 · 0,1 · 1,00574 · cos 7,5°.
    let (a, e) = (pt(-1., 4.), pt(13., 4.));
    let ganz = crate::platte::strecken(&p.book.house.as_ref().unwrap().roof.outline, a, e);
    let s = platte::strecken(&p.book, ganz, a, e);
    let halb = 0.1 * 1.005_74 * 7.5f64.to_radians().cos();
    let soll = [(1., 3.65), (4.35, 6.4), (7.6, 10. - halb), (10. + halb, 13.)];
    assert_eq!(s.len(), soll.len(), "{s:?}");
    for (ist, soll) in s.iter().zip(soll) {
        near(ist.0, soll.0, 1e-5);
        near(ist.1, soll.1, 1e-5);
    }
}

/// Ein ungültiger Einbau schneidet nichts, eine Dachfläche über dem Raum statt
/// auf der Platte auch nicht.
#[test]
fn oeffnung_folgt_dem_einbau() {
    let mut p = flach_auf_platte();
    p.dacheinbau_setzen(&drei()).unwrap();
    p.dacheinbau_setzen(&[Vorgang::Versetzen { id: "kuppel".into(), ort: pt(6., 5.) }]).unwrap();
    let l = platte::loecher(&p.book);
    near(l[0].ring.iter().map(|q| q.y).sum::<f64>() / 4., 5., 1e-9);
    let ablauf = Ablauf { id: "ablauf-a".into(), name: "Ablauf 1".into(), ort: pt(6., 5.), durchmesser: None };
    p.dach_setzen(Aenderung::Ablauf { dach: "flach".into(), ablauf }).unwrap();
    assert!(!stand(&p.book, "kuppel").gueltig());
    near(platte::abzug(&p.book), AUSSTIEG + LUEFTER, 1e-6);
    p.history(false);
    near(platte::abzug(&p.book), KUPPEL + AUSSTIEG + LUEFTER, 1e-6);

    // Ein geneigtes Dach steht über der Platte.
    let mut p = plan();
    p.create_building(None).unwrap();
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, traufe: 4., ..satteldach() })).unwrap();
    p.dacheinbau_setzen(&[setzen(kamin(5., 6.))]).unwrap();
    assert!(stand(&p.book, "kamin").gueltig() && platte::loecher(&p.book).is_empty());
}

#[test]
fn ifc_oeffnet_aufbau_und_platte() {
    use crate::ifc_schema::Schema;
    let mut p = flach_auf_platte();
    let zaehlen = |p: &Plan| {
        Schema::ALLE.map(|s| {
            let t = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap().0;
            ["IFCOPENINGELEMENT(", "IFCRELVOIDSELEMENT(", "'P-kuppel'", "'O-kuppel'"].map(|k| t.matches(k).count())
        })
    };
    let ohne = zaehlen(&p);
    p.dacheinbau_setzen(&drei()).unwrap();
    for (o, m) in ohne.iter().zip(zaehlen(&p)) {
        // Je Einbau eine Öffnung im Dachaufbau und eine in der Dachplatte.
        assert_eq!((m[0] - o[0], m[1] - o[1]), (6, 6));
        assert!(m[2] >= 1 && m[3] >= 1);
    }
}

#[test]
fn agent_nennt_die_oeffnung_der_dachplatte() {
    let mut p = flach_auf_platte();
    // Einen neuen Einbau meldet der Agent mit „neu“, die Kennung vergibt das Programm.
    let auftrag = json!({"vorgang": "setzen", "einbau": {"id": "neu", "name": "Lichtkuppel 1", "art": "lichtkuppel",
        "dach": "flach", "ort": {"x": 6, "y": 4}, "breite": 1.2, "laenge": 1.2, "hoehe": 0.3}})
    .to_string();
    let v = (FACHAUFTRAG.vorschau)(&p, &auftrag).unwrap();
    let folge = v.aenderungen.iter().find(|z| z.titel == "Folge · Dachplatte · Öffnungen unter Dacheinbauten").unwrap();
    assert!(folge.nachher.as_deref().unwrap().starts_with("1,44"), "{folge:?}");
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag).unwrap();
    near(platte::abzug(&p.book), KUPPEL, 1e-6);
    p.history(false);
    assert_eq!(platte::abzug(&p.book), 0.);
}
