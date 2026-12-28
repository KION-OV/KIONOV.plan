use super::*;
use crate::{
    ausgabe,
    kern::{Doc, Item, Kind},
    modellkern, platte, raeume as raumerkennung,
    referenzgebaeude::pruefung::{self, *},
    teilgeschoss,
};
use std::collections::{BTreeMap, BTreeSet};

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/BIM-29`.
const PRUEFBLATT: &str = include_str!("../../Test/BIM-29/Pruefblatt.csv");
const OG1: usize = 1;

fn anzahl(d: &Doc, art: Kind) -> f64 {
    d.items.iter().filter(|i| i.kind == art).count() as f64
}
fn laenge(w: &[Item]) -> f64 {
    w.iter().map(|w| w.a.dist(w.b)).sum()
}
/// Alle Räume eines Geschosses. Jeder hat lichte Kanten.
fn raumliste(d: &Doc) -> Vec<raumerkennung::Raum> {
    let r = raumerkennung::erkennen(d);
    assert!(!r.is_empty() && r.iter().all(|r| r.innen), "Raum ohne lichte Kanten");
    r
}
fn raumsumme(d: &Doc) -> f64 {
    raumliste(d).iter().map(|r| r.flaeche).sum()
}
/// Außenmaß aus Achse und Wanddicke, unabhängig von der Geschossplatte.
fn aussenmass(w: &[Item], f: fn(&Pt) -> f64) -> f64 {
    let enden: Vec<(f64, f64)> = w.iter().flat_map(|w| [(f(&w.a), w.thick / 2.), (f(&w.b), w.thick / 2.)]).collect();
    enden.iter().map(|(x, d)| x + d).fold(f64::MIN, f64::max) - enden.iter().map(|(x, d)| x - d).fold(f64::MAX, f64::min)
}
fn kernwaende() -> Vec<Achse> {
    KERNRING.iter().chain(&KERN_INNEN).chain(&TREPPENHAUS2).copied().collect()
}
/// Prüft, dass alle Werte gleich sind, und liefert den ersten.
fn gleich(werte: &[f64], was: &str) -> f64 {
    let erster = *werte.first().unwrap_or_else(|| panic!("{was} fehlt"));
    assert!(werte.iter().all(|v| (v - erster).abs() < 1e-6), "{was}: {werte:?}");
    erster
}

fn messen(p: &Plan) -> Masse {
    let mut ist = grundriss_messen(p);
    ist.extend(decken_messen(p));
    ist.extend(dach_messen(p));
    ist.insert("P1", blaetter(p));
    ist
}
fn grundriss_messen(p: &Plan) -> Masse {
    let h = p.book.house.as_ref().expect("Gebäude");
    let (eg, og) = (plan(p, EG), plan(p, OG1));
    let aussen = waende(eg, &AUSSEN);
    let (bx, by) = (aussenmass(&aussen, |p| p.x), aussenmass(&aussen, |p| p.y));
    // Die drei Obergeschosse sind gleich.
    let raeume_og: Vec<f64> = (OG1..GESCHOSSE).map(|ix| raumliste(plan(p, ix)).len() as f64).collect();
    let summe_og: Vec<f64> = (OG1..GESCHOSSE).map(|ix| raumsumme(plan(p, ix))).collect();
    let fenster_og: Vec<f64> = (OG1..GESCHOSSE).map(|ix| anzahl(plan(p, ix), Kind::Window)).collect();
    let tueren_og: Vec<f64> = (OG1..GESCHOSSE).map(|ix| anzahl(plan(p, ix), Kind::Door)).collect();
    let hoehen: Vec<f64> = (OG1..GESCHOSSE).map(|ix| h.z(ix) - h.z(ix - 1)).collect();
    let benannt = p.book.rooms.linked_labels().filter(|(_, _, info)| !info.name.is_empty()).count();
    BTreeMap::from([
        ("G1", laenge(&aussen[..1])),
        ("G2", laenge(&aussen[3..])),
        ("G3", bx),
        ("G4", by),
        ("G5", laenge(&aussen)),
        ("G6", h.levels.len() as f64),
        ("G7", gleich(&hoehen, "Geschosshöhe")),
        ("G8", h.z(OG3)),
        ("G9", h.top()),
        ("G10", platte::flaeche(&h.levels[OG1].plate.outline)),
        ("G11", bx * by),
        ("R1", raum(og, 1.5, 2.5)),
        ("R2", raum(og, 4.5, 2.5)),
        ("R3", raum(og, 21., 2.5)),
        ("R4", raum(eg, 3., 2.5)),
        ("R5", raum(og, 18., 6.)),
        ("R6", raum(og, 3., 15.)),
        ("R7", raum(eg, 3., 15.)),
        ("R8", raum(eg, 28., 15.)),
        ("R9", raum(eg, 7.5, 7.8)),
        ("R10", raum(eg, 10.5, 8.5)),
        ("R11", raum(eg, 13.5, 8.5)),
        ("R12", raum(eg, 16.5, 8.5)),
        ("R13", raum(eg, 12.5, 11.2)),
        ("R14", raum(eg, 14., 11.2)),
        ("R15", raum(eg, 16.5, 11.2)),
        ("R16", raum(eg, 34.5, 7.8)),
        ("R17", raumliste(eg).len() as f64),
        ("R18", gleich(&raeume_og, "Räume je Obergeschoss")),
        ("R19", raumsumme(eg)),
        ("R20", gleich(&summe_og, "Raumflächen je Obergeschoss")),
        ("R21", benannt as f64),
        ("O1", anzahl(eg, Kind::Window)),
        ("O2", gleich(&fenster_og, "Fenster je Obergeschoss")),
        ("O3", anzahl(eg, Kind::Door)),
        ("O4", gleich(&tueren_og, "Türen je Obergeschoss")),
        ("O5", oeffnungsflaeche(eg, &aussen)),
        ("O6", oeffnungsflaeche(og, &waende(og, &AUSSEN))),
    ])
}
fn decken_messen(p: &Plan) -> Masse {
    let h = p.book.house.as_ref().expect("Gebäude");
    let treppen = |f: &dyn Fn(&Stair) -> f64, was| gleich(&h.stairs.iter().map(f).collect::<Vec<_>>(), was);
    // Öffnung eines Schachts in den Decken, aus dem geführten Bereich.
    let schacht = |aufzug: bool| {
        let mut s = p.book.erschliessung.schaechte.values().filter(|s| s.angabe.aufzug.is_some() == aufzug);
        let (s, None) = (s.next().expect("Schacht"), s.next()) else { panic!("Zu viele Schächte") };
        (s.clone(), platte::flaeche(&p.book.teilebenen.bereiche[&s.bereich].kontur))
    };
    let (aufzug, aufzug_loch) = schacht(true);
    let netto: Vec<f64> = (OG1..GESCHOSSE)
        .map(|ix| {
            let loecher = teilgeschoss::platte::loecher(&p.book, ix);
            assert_eq!(loecher.len(), 2, "Öffnungen in Geschoss {ix}");
            let schaechte: f64 = loecher.iter().map(|l| platte::flaeche(l)).sum();
            platte::flaeche(&h.levels[ix].plate.outline) - h.cut_area(ix) - schaechte
        })
        .collect();
    let netto = gleich(&netto, "Geschossdecke netto");
    let dicken: Vec<f64> = h.levels.iter().map(|l| l.plate.slab).collect();
    let hoehen = stuetze::Hoehen::aus(&p.book);
    let stuetzen: Vec<_> = p.book.tragwerk.stuetzen.values().collect();
    let je_geschoss: Vec<f64> =
        (0..GESCHOSSE).map(|ix| stuetzen.iter().filter(|s| s.ebene == ix).count() as f64).collect();
    let fuss = &p.book.volumes.footings.items;
    let (einzeln, streifen): (Vec<_>, Vec<_>) = fuss.iter().partition(|f| f.form == gruendung::Form::Pad);
    assert_eq!((einzeln.len(), streifen.len()), (4, 11));
    let sohlen: Vec<f64> = fuss.iter().map(|f| f.top(&p.book).unwrap() - f.depth).collect();
    let volumen = |ix: usize, achsen: &[Achse]| pruefung::volumen(p, ix, &waende(plan(p, ix), achsen));
    BTreeMap::from([
        ("T1", h.stairs.len() as f64),
        ("T2", treppen(&|s| s.rise(h), "Steigung")),
        ("T3", treppen(&|s| s.going(), "Auftritt")),
        ("T4", treppen(&|s| s.len(), "Lauflinie")),
        ("T5", treppen(&|s| s.area(), "Deckenöffnung")),
        ("E1", aufzug_loch),
        ("E2", schacht(false).1),
        ("E3", aufzug.angabe.aufzug.expect("Aufzug").halte.len() as f64),
        ("E4", netto),
        ("E5", netto * gleich(&dicken, "Rohdecke")),
        ("K1", gleich(&je_geschoss, "Stützen je Geschoss")),
        ("K2", stuetzen.len() as f64),
        ("K3", stuetzen.iter().map(|s| s.volumen(&hoehen)).sum()),
        ("K4", volumen(EG, &AUSSEN)),
        ("K5", volumen(OG1, &AUSSEN)),
        ("K6", volumen(EG, &kernwaende())),
        ("K7", streifen.iter().map(|f| f.length()).sum()),
        ("K8", streifen.iter().map(|f| f.volume()).sum()),
        ("K9", einzeln.iter().map(|f| f.volume()).sum()),
        ("K10", gleich(&sohlen, "Sohle")),
    ])
}
fn dach_messen(p: &Plan) -> Masse {
    assert_eq!(p.book.flachdach.daecher.len(), 1);
    let e = flachdach::auswerten(&p.book, &p.book.flachdach.daecher[0]).unwrap();
    let (keil, stau) = (&e.stand.keil, &e.stand.stau);
    assert!(stau.wege.iter().all(|w| w.fehler.is_none()), "{:?}", stau.wege);
    assert_eq!(stau.becken.len(), 2, "Jede Dachhälfte hat ihren eigenen Notablauf");
    let becken = |f: fn(&(f64, f64, f64)) -> f64, was| {
        let werte: Vec<_> = stau.becken.iter().map(|b| f(&(b.anstau, b.wasserflaeche, b.volumen))).collect();
        gleich(&werte, was)
    };
    let solar = solar::auswerten(&p.book);
    assert_eq!((solar.felder.len(), solar.ungueltig()), (1, 0));
    let feld = &solar.felder[0];
    BTreeMap::from([
        ("D1", keil.grund),
        ("D2", keil.kleinste),
        ("D3", keil.groesste),
        ("D4", keil.volumen),
        ("D5", gleich(&[keil.einzug(0), keil.einzug(1)], "Einzugsfläche")),
        ("D6", becken(|b| b.0, "Wassertiefe")),
        ("D7", becken(|b| b.1, "Benetzte Fläche")),
        ("D8", becken(|b| b.2, "Wasser bis zum Notablauf")),
        ("D9", feld.anzahl as f64),
        ("D10", feld.leistung.expect("Nennleistung")),
        ("D11", feld.reihen.as_ref().expect("Doppelreihen").abstand),
    ])
}
fn blaetter(p: &Plan) -> f64 {
    let dateien = ausgabe::package(&p.doc, &p.book).unwrap();
    let name = format!("{}.pdf", p.book.meta.stem());
    let pdf = &dateien.iter().find(|(n, _)| *n == name).expect("Grundrisse").1;
    String::from_utf8_lossy(pdf).matches("/Type /Page ").count() as f64
}
/// Das Haus mit einem Bestand, damit das Register die Wandmengen liefert.
fn mit_register() -> Box<Plan> {
    let mut p = bauen(&GEBAEUDE).unwrap();
    p.umbau_bestand("Bestand").unwrap();
    p
}

#[test]
fn alle_pflichtmasse_stimmen_mit_dem_pruefblatt() {
    vergleichen(PRUEFBLATT, messen(&mit_register()));
}

#[test]
fn baustoffe_folgen_den_wandtypen() {
    let p = bauen(&GEBAEUDE).unwrap();
    for ix in 0..GESCHOSSE {
        let mut leicht = LEICHT_ALLE.to_vec();
        if ix == EG {
            leicht.push(KONFERENZWAND);
        } else {
            leicht.extend(ZELLEN);
        }
        let gruppen = [(AUSSEN.to_vec(), 400., false), (kernwaende(), 240., true), (leicht, 120., true)];
        let wandzahl: usize = gruppen.iter().map(|g| g.0.len()).sum();
        assert_eq!(anzahl(plan(&p, ix), Kind::Wall), wandzahl as f64, "Geschoss {ix}");
        for (achsen, dicke, innen) in gruppen {
            for w in waende(plan(&p, ix), &achsen) {
                let s = &p.book.walls[&w.id];
                assert_eq!((s.total(), s.partition()), (dicke, innen), "Geschoss {ix}, Wand {}", w.id);
                assert!((w.thick * 1000. - dicke as f64).abs() < 1e-3);
                assert_eq!(s.material() == System::Reinforced, dicke > 120.);
                let (_, _, lokal) = p.book.types.typed_wall(w.id).expect("Wandtyp");
                assert!(!lokal, "Wand {}", w.id);
            }
        }
    }
}

/// Fläche, die zwei Rechtecke (x0, y0, x1, y1) gemeinsam haben.
fn schnittflaeche(a: [f64; 4], b: [f64; 4]) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).max(0.) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.)
}
/// Rechteck um eine Achse mit der halben Breite `s` quer dazu.
fn kasten(a: Pt, b: Pt, s: f64) -> [f64; 4] {
    let (dx, dy) = if (a.x - b.x).abs() < 1e-9 { (s, 0.) } else { (0., s) };
    [a.x.min(b.x) - dx, a.y.min(b.y) - dy, a.x.max(b.x) + dx, a.y.max(b.y) + dy]
}
fn paarweise_getrennt(k: &[[f64; 4]], was: &str) {
    for (i, a) in k.iter().enumerate() {
        for (j, b) in k.iter().enumerate().skip(i + 1) {
            assert!(schnittflaeche(*a, *b) < 1e-9, "{was} {i} und {j}: {a:?}, {b:?}");
        }
    }
}
#[test]
fn kein_bauteil_liegt_in_einem_anderen() {
    let p = bauen(&GEBAEUDE).unwrap();
    let h = p.book.house.as_ref().unwrap();
    let mut ids = BTreeSet::new();
    for ix in 0..GESCHOSSE {
        let d = plan(&p, ix);
        assert!(d.items.iter().all(|i| ids.insert(i.id)), "Kennung doppelt in Geschoss {ix}");
        let (laengs, quer): (Vec<&Item>, Vec<&Item>) =
            d.items.iter().filter(|i| i.kind == Kind::Wall).partition(|w| (w.a.x - w.b.x).abs() < 1e-9);
        let kaesten = |w: &[&Item]| w.iter().map(|w| kasten(w.a, w.b, w.thick / 2.)).collect::<Vec<_>>();
        // Querende Wände teilen sich die Ecke, parallele nie eine Fläche.
        paarweise_getrennt(&kaesten(&laengs), "Wände in Nord-Süd-Richtung");
        paarweise_getrennt(&kaesten(&quer), "Wände in Ost-West-Richtung");
        // Wände stehen weder in Stützen noch in Treppen oder Deckenöffnungen.
        let mut frei: Vec<(&str, [f64; 4])> = Vec::new();
        for s in p.book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
            frei.push(("Stütze", [s.fuss.x - 0.15, s.fuss.y - 0.15, s.fuss.x + 0.15, s.fuss.y + 0.15]));
        }
        let rahmen = |(a, b): (Pt, Pt)| [a.x, a.y, b.x, b.y];
        frei.extend(h.laeufe(ix).map(|s| ("Treppe", rahmen(s.bounds()))));
        frei.extend(h.treppen_in(ix).map(|s| ("Treppenöffnung", rahmen(s.hole()))));
        for w in kaesten(&laengs).into_iter().chain(kaesten(&quer)) {
            for (was, k) in &frei {
                assert!(schnittflaeche(w, *k) < 1e-9, "Geschoss {ix}: {was} {k:?} in Wand {w:?}");
            }
        }
    }
    let fuss: Vec<_> = p.book.volumes.footings.items.iter().map(|f| kasten(f.a, f.b, f.width / 2.)).collect();
    paarweise_getrennt(&fuss, "Fundamente");
    let befunde = erschliessung::befunde(&p.doc, &p.book);
    assert!(befunde.is_empty(), "{befunde:?}");
}

#[test]
fn jeder_raum_hat_nummer_name_und_nutzung() {
    let p = bauen(&GEBAEUDE).unwrap();
    let mut nummern = BTreeSet::new();
    let mut je_geschoss = [0; GESCHOSSE];
    for (ix, _, info) in p.book.rooms.linked_labels() {
        je_geschoss[ix] += 1;
        assert!(nummern.insert(info.number.clone()), "Nummer {} doppelt", info.number);
        assert!(!info.name.is_empty() && !info.usage.is_empty(), "{info:?}");
    }
    for (ix, n) in je_geschoss.into_iter().enumerate() {
        assert_eq!(n, raumliste(plan(&p, ix)).len(), "Geschoss {ix}");
    }
}

#[test]
fn jeder_schritt_laesst_sich_zuruecknehmen_und_wiederholen() {
    pruefung::verlauf(&GEBAEUDE);
}

#[test]
fn speichern_und_oeffnen_erhalten_alle_masse() {
    let (mut p, mut q) = pruefung::speichern(&GEBAEUDE);
    for p in [&mut p, &mut q] {
        p.umbau_bestand("Bestand").unwrap();
    }
    assert_eq!(messen(&q), messen(&p));
}

#[test]
fn vom_leeren_blatt_bis_zu_den_plaenen() {
    let mut p = leer(NAME);
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
    for a in &NEUBAU {
        let vorher = p.back.len();
        ausfuehren(&mut p, std::slice::from_ref(a)).unwrap();
        assert!(p.back.len() > vorher, "{}", a.titel);
        modellkern::BuildingModel::new(&p.doc, &p.book).unwrap_or_else(|e| panic!("{}: {e}", a.titel));
    }
    let m = &p.book.meta;
    assert_eq!((m.project.as_str(), ausgabe::SIZES[m.format], m.scale), (NAME, "A2", 100));
    let dateien = ausgabe::package(&p.doc, &p.book).unwrap();
    let namen: Vec<_> = dateien.iter().map(|f| f.0.as_str()).collect();
    println!("{namen:?}");
    assert!(dateien.iter().all(|(_, inhalt)| !inhalt.is_empty()));
    for ende in [".pdf", ".ifc", "-Rooms.csv", "-Quantities.csv", "-Openings.csv", "-Foundations.pdf"] {
        assert!(namen.contains(&format!("{}{ende}", m.stem()).as_str()), "{ende} fehlt");
    }
    // Die Raumliste nennt die Räume mit ihren Namen.
    let raumliste = dateien.iter().find(|(n, _)| n.ends_with("-Rooms.csv")).unwrap();
    let raumliste = String::from_utf8_lossy(&raumliste.1);
    for name in ["Foyer", "Großraumbüro", "Büro 10", "Teeküche"] {
        assert!(raumliste.contains(name), "{name} fehlt in der Raumliste");
    }
}

#[test]
fn zwei_laeufe_ergeben_dasselbe_haus() {
    pruefung::gleichlauf(&GEBAEUDE);
}

#[test]
fn einstieg_oeffnet_das_haus_ungeaendert_mit_verlauf() {
    let ix = LISTE.iter().position(|g| g.name == NAME).expect("Eintrag in LISTE");
    let p = pruefung::einstieg(ix);
    assert_eq!(p.title, NAME);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), GESCHOSSE);
}
