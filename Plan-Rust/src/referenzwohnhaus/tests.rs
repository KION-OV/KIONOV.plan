use super::*;
use crate::{
    baukoerper::dach::daecher as dachliste,
    kern::{Doc, Item},
    modellkern,
    phasen::serie::{bilanz, umbauplaene, Zustand},
    platte, raeume,
    referenzgebaeude::pruefung::{self, *},
};
use std::collections::BTreeMap;

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/BIM-20`.
const PRUEFBLATT: &str = include_str!("../../Test/BIM-20/Pruefblatt.csv");

fn bestand_messen(p: &Plan) -> Masse {
    let h = p.book.house.as_ref().expect("Gebäude");
    let [ug, eg, og] = [plan(p, UG), plan(p, EG), plan(p, OG)];
    let aussen = [waende(ug, &AUSSEN), waende(eg, &AUSSEN), waende(og, &AUSSEN)];
    let anbau_waende = waende(eg, &ANBAU);
    let laenge = |w: &[Item]| w.iter().map(|w| w.a.dist(w.b)).sum::<f64>();
    let umriss = &h.levels[EG].plate.outline;
    // Außenmaß an den Wänden: Achse und halbe Wanddicke auf beiden Seiten.
    let [nord, ost, sued, west] = [0, 1, 2, 3].map(|i| &aussen[1][i]);
    let anzahl = |d: &Doc| d.items.iter().filter(|i| i.kind.is_opening()).count() as f64;
    let dach = |form: Form| dachliste(&p.book).iter().find(|d| d.form == form).expect("Dach");
    let (sattel, pult) = (dach(Form::Sattel), dach(Form::Pult));
    let (sm, pm) = (sattel.mengen().unwrap(), pult.mengen().unwrap());
    let first = sattel
        .flaechen()
        .unwrap()
        .iter()
        .flat_map(|f| f.ring.iter().map(|q| f.ebene.at(*q)).collect::<Vec<_>>())
        .fold(f64::MIN, f64::max);
    let [unten, oben] = [UG, EG].map(|i| h.stair(i).expect("Treppe"));
    assert_eq!((unten.start, unten.end, unten.width), (oben.start, oben.end, oben.width));
    assert!((unten.rise(h) - oben.rise(h)).abs() < 1e-9 && (unten.area() - oben.area()).abs() < 1e-9);
    let streifen = |w: &[Item]| {
        p.book
            .volumes
            .footings
            .items
            .iter()
            .filter(|f| f.tie.as_ref().is_some_and(|t| w.iter().any(|w| w.id == t.number)))
            .map(|f| f.volume())
            .sum::<f64>()
    };
    let platte_anbau = p.book.volumes.bodies.iter().find(|b| b.label == "Bodenplatte 01").expect("Bodenplatte");
    let belag = ausbau::ansicht::mengenzeilen(&p.doc, &p.book);
    BTreeMap::from([
        ("A1", laenge(&aussen[1][..1])),
        ("A2", laenge(&aussen[1][3..])),
        ("A3", ost.a.x - west.a.x + (ost.thick + west.thick) * 0.5),
        ("A4", sued.a.y - nord.a.y + (sued.thick + nord.thick) * 0.5),
        ("A5", laenge(&aussen[1])),
        ("A6", laenge(&anbau_waende)),
        ("R1", raum(ug, 5., 1.)),
        ("R2", raum(ug, 1., 5.)),
        ("R3", raum(ug, 5., 7.5)),
        ("R4", raum(eg, 2., 1.)),
        ("R5", raum(eg, 8., 1.)),
        ("R6", raum(eg, 1., 5.)),
        ("R7", raum(eg, 2., 7.5)),
        ("R8", raum(eg, 7., 7.5)),
        ("R9", raum(eg, 12., 6.)),
        ("R10", raeume::erkennen(og).iter().map(|r| r.flaeche).sum()),
        ("H1", h.z(UG)),
        ("H2", h.z(EG)),
        ("H3", h.z(OG)),
        ("H4", h.z(UG) - h.levels[UG].plate.depth()),
        ("H5", h.top()),
        ("H6", h.z(OG) + first),
        ("T1", oben.rise(h)),
        ("T2", oben.going()),
        ("T3", oben.area()),
        ("O1", anzahl(ug)),
        ("O2", anzahl(eg)),
        ("O3", anzahl(og)),
        ("O4", oeffnungsflaeche(eg, &aussen[1])),
        ("O5", oeffnungsflaeche(og, &aussen[2])),
        ("O6", oeffnungsflaeche(eg, &anbau_waende)),
        ("D1", sm.grund),
        ("D2", sm.dach),
        ("D3", pm.grund),
        ("D4", pm.dach),
        ("M1", volumen(p, UG, &aussen[0])),
        ("M2", volumen(p, EG, &aussen[1])),
        ("M3", volumen(p, OG, &aussen[2])),
        ("M4", volumen(p, EG, &anbau_waende)),
        ("M5", volumen(p, EG, &waende(eg, &[A]))),
        ("M6", volumen(p, EG, &waende(eg, &[B, C, D]))),
        ("M7", platte::flaeche(umriss)),
        ("M8", platte::flaeche(&h.levels[OG].plate.outline) - h.cut_area(OG)),
        ("M9", platte_anbau.net() * platte_anbau.depth),
        ("M10", streifen(&aussen[0])),
        ("M11", streifen(&anbau_waende)),
        ("M12", belag.first().expect("Parkett").flaeche),
    ])
}
fn umbau_messen(p: &Plan) -> Masse {
    let zeilen = bilanz(&p.doc, &p.book);
    let summe = |z: Zustand, ebene| {
        zeilen.iter().filter(|r| r.zustand == z && r.ebene == ebene).map(|r| r.volumen).sum::<f64>()
    };
    // Was nicht im Entwurf steht, darf auch nicht in der Bilanz stehen.
    assert_eq!(summe(Zustand::Neubau, EG), 0.);
    assert_eq!(summe(Zustand::Rueckbau, UG) + summe(Zustand::Neubau, UG), 0.);
    BTreeMap::from([
        ("U1", summe(Zustand::Rueckbau, EG)),
        ("U2", summe(Zustand::Rueckbau, OG)),
        ("U3", summe(Zustand::Neubau, OG)),
        ("U4", raum(plan(p, EG), 1., 5.)),
        ("U5", raum(plan(p, OG), 4.5, 1.)),
        ("U6", raum(plan(p, OG), 1.5, 1.)),
    ])
}
fn neubau() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, &NEUBAU).unwrap();
    p
}

#[test]
fn alle_pflichtmasse_stimmen_mit_dem_pruefblatt() {
    let mut p = neubau();
    ausfuehren(&mut p, &UMBAU[..1]).unwrap();
    let mut ist = bestand_messen(&p);
    ausfuehren(&mut p, &UMBAU[1..]).unwrap();
    ist.extend(umbau_messen(&p));
    vergleichen(PRUEFBLATT, ist);
}

#[test]
fn baustoffe_sind_gemischt_und_folgen_den_wandtypen() {
    let p = neubau();
    let stoff = |ix, achsen: &[(Pt, Pt)]| {
        let w = waende(plan(&p, ix), achsen);
        let s = &p.book.walls[&w[0].id];
        for w in &w {
            assert_eq!(p.book.walls[&w.id].material(), s.material());
            assert!((w.thick * 1000. - s.total() as f64).abs() < 1e-3);
            let (_, _, lokal) = p.book.types.typed_wall(w.id).expect("Wandtyp");
            assert!(!lokal, "Wand {}", w.id);
        }
        (s.material(), s.wood)
    };
    assert_eq!(stoff(UG, &AUSSEN), (System::Reinforced, false));
    assert_eq!(stoff(EG, &AUSSEN), (System::Masonry, false));
    assert_eq!(stoff(OG, &AUSSEN), (System::Clt, true));
    assert_eq!(stoff(EG, &ANBAU), (System::Clt, true));
    assert_eq!(stoff(EG, &[A]).0, System::Masonry);
    assert_eq!(stoff(OG, &[B, C, D]).0, System::Masonry);
}

#[test]
fn jeder_schritt_laesst_sich_zuruecknehmen_und_wiederholen() {
    pruefung::verlauf(&GEBAEUDE);
}

#[test]
fn speichern_und_oeffnen_erhalten_beide_bauzustaende() {
    let (p, q) = pruefung::speichern(&GEBAEUDE);
    assert_eq!(umbau_messen(&q), umbau_messen(&p));
}

#[test]
fn vom_leeren_blatt_bis_zu_den_umbauplaenen() {
    let mut p = leer(NAME);
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
    for a in NEUBAU.iter().chain(&UMBAU) {
        let vorher = p.back.len();
        ausfuehren(&mut p, std::slice::from_ref(a)).unwrap();
        assert!(p.back.len() > vorher, "{}", a.titel);
        modellkern::BuildingModel::new(&p.doc, &p.book).unwrap_or_else(|e| panic!("{}: {e}", a.titel));
    }
    let plaene = umbauplaene(&p, 1, 2).unwrap();
    let namen: Vec<_> = plaene.iter().map(|f| f.0.as_str()).collect();
    println!("{namen:?}");
    assert!(plaene.iter().all(|(_, inhalt)| !inhalt.is_empty()));
    assert!(namen.iter().any(|n| n.ends_with(".pdf")) && namen.iter().any(|n| n.ends_with(".csv")));
    // Je Geschoss Bestand, Rückbau, Neubau, Vergleich und Endzustand.
    let blaetter = crate::phasen::export(&p.doc, &p.book);
    assert!(blaetter.iter().filter(|(n, _)| n.ends_with(".svg")).count() >= 15);
    let csv = blaetter.iter().find(|(n, _)| n == "Phasen.csv").expect("Phasen.csv");
    let csv = String::from_utf8_lossy(&csv.1);
    // Der Teilabbruch steht als entferntes Wandstück mit dem Volumen aus U1, der Durchbruch als Wandarbeit.
    let zeile = |teile: &[&str]| csv.lines().any(|z| teile.iter().all(|t| z.contains(t)));
    assert!(zeile(&["Rückbau;\"EG\"", ";Wand;entfernt;", ";0,982800;"]), "{csv}");
    assert!(zeile(&["Rückbau;\"1. OG\"", ";Durchbruch;", ";0,503586;"]), "{csv}");
}

#[test]
fn zwei_laeufe_ergeben_dasselbe_haus() {
    pruefung::gleichlauf(&GEBAEUDE);
}

#[test]
fn einstieg_oeffnet_das_haus_ungeaendert_mit_verlauf() {
    let p = pruefung::einstieg(0);
    assert_eq!(p.title, NAME);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 3);
}
