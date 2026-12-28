use super::*;
use crate::{
    baukoerper::{dach::Linienart, plattenserie::Platte},
    kern::Item,
    modellkern, platte,
    referenzgebaeude::pruefung::{self, *},
};
use std::collections::BTreeMap;

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/BIM-30`.
const PRUEFBLATT: &str = include_str!("../../Test/BIM-30/Pruefblatt.csv");
const WOHNGESCHOSSE: [usize; 3] = [EG, OG1, OG2];

fn haus() -> Box<Plan> {
    bauen(&GEBAEUDE).unwrap()
}
/// Derselbe Wert in allen Geschossen, sonst ein Fehler.
fn gleich(was: &str, werte: impl IntoIterator<Item = f64>) -> f64 {
    let werte: Vec<f64> = werte.into_iter().collect();
    assert!(werte.iter().all(|v| (v - werte[0]).abs() < 1e-6), "{was}: {werte:?}");
    werte[0]
}
/// Raumfläche über Nummern wie „1.2.“ für die Wohnung 1.2.
fn wohnflaeche(p: &Plan, nummer: &str) -> f64 {
    let vorn = format!("{nummer}.");
    let raeume = brandschutz::raeume(&p.doc, &p.book);
    let summe: f64 = raeume.iter().filter(|r| r.label.starts_with(&vorn)).map(|r| r.flaeche).sum();
    assert!(summe > 0., "Wohnung {nummer} fehlt");
    summe
}
/// Alle leichten Wände eines Wohngeschosses.
fn leichte(ebene: usize) -> Vec<Achse> {
    let west = if ebene == OG2 { &W_WEST[..3] } else { &W_WEST[..] };
    let ost = if ebene == EG { std::slice::from_ref(&W_OST_EG) } else { &W_OST_OG[..] };
    [&FLUR[..], west, &W_MITTE, &[W_OST], ost].concat()
}

/// Die Bilanz kennt Nettovolumen nur zu einem festgehaltenen Bestand. Er wird
/// hier nur zum Messen angelegt und gehört nicht zum Gebäude.
fn messen(p: &mut Plan) -> Masse {
    p.umbau_bestand("Nur zum Messen").unwrap();
    let p = &*p;
    let h = p.book.house.as_ref().expect("Gebäude");
    let geschosse: Vec<_> = (KG..=OG2).map(|i| plan(p, i)).collect();
    let [kg, eg, og1, og2] = geschosse[..] else { panic!("Vier Geschosse erwartet") };
    let aussen = [kg, eg, og1, og2].map(|d| waende(d, &AUSSEN));
    let laenge = |w: &[Item]| w.iter().map(|w| w.a.dist(w.b)).sum::<f64>();
    let anzahl = |i: usize| geschosse[i].items.iter().filter(|i| i.kind.is_opening()).count() as f64;
    let zellen = |ost: bool| R_ZELLEN.iter().filter(|z| (z.0 > 14.) == ost).map(|z| raum(kg, z.0, 9.)).sum::<f64>();
    let je_geschoss =
        |was: &str, achsen: &[Achse]| gleich(was, (KG..=OG2).map(|i| volumen(p, i, &waende(geschosse[i], achsen))));
    let leicht = |i: usize| volumen(p, i, &waende(geschosse[i], &leichte(i)));

    let [nord, ost, sued, west] = [0, 1, 2, 3].map(|i| &aussen[EG][i]);
    let treppen: Vec<_> = [KG, EG, OG1].map(|i| h.stair(i).expect("Treppe")).to_vec();
    let treppe = |was: &str, wert: &dyn Fn(&Stair) -> f64| gleich(was, treppen.iter().map(|t| wert(t)));

    let schaechte: Vec<_> = p.book.erschliessung.schaechte.values().collect();
    let [aufzug] = schaechte[..] else { panic!("Ein Aufzug erwartet") };
    let oeffnung = &p.book.teilebenen.bereiche[&aufzug.bereich];
    assert_eq!((oeffnung.ebene, oeffnung.bis), (KG, OG2));
    let schacht = platte::flaeche(&oeffnung.kontur);
    let halte = aufzug.angabe.aufzug.as_ref().expect("Aufzug").halte.len() as f64;

    // Grundfläche, Beton der Platte, Geländer, Wandanschluss und Beton in der
    // Fassade aller Balkone einer Art.
    let platten = |art: balkon::Art| {
        let mut summe = [0.; 5];
        for b in p.book.balkone.liste.values().filter(|b| b.angabe.art == art) {
            let (a, an) = (&b.angabe, balkon::strecken(&p.doc, &p.book, &b.angabe));
            let koerper = balkon::bauteil(&p.doc, &p.book, b);
            let beton = |t| koerper.iter().filter(|k| k.teil == t).map(|k| k.volumen()).sum::<f64>();
            let werte = [
                a.flaeche(),
                beton(balkon::Teil::Platte),
                a.gelaenderlaenge(&an),
                a.anschlusslaenge(&an),
                beton(balkon::Teil::Anschluss),
            ];
            summe.iter_mut().zip(werte).for_each(|(s, w)| *s += w);
        }
        summe
    };
    let (balkone, terrassen) = (platten(balkon::Art::Balkon), platten(balkon::Art::Terrasse));

    let [dach] = dach::daecher(&p.book) else { panic!("Ein Dach erwartet") };
    let mengen = dach.mengen().unwrap();
    let first = dach
        .flaechen()
        .unwrap()
        .iter()
        .flat_map(|f| f.ring.iter().map(|q| f.ebene.at(*q)).collect::<Vec<_>>())
        .fold(f64::MIN, f64::max);
    // Nur Traufen mit Rinne. Beide Rinnen laufen über die ganze Traufe.
    let traufen = mengen.linien.iter().filter(|l| l.0 == Linienart::Traufe).map(|l| l.1).sum::<f64>();
    assert_eq!(p.book.regenwasser.rinnen.iter().map(|r| r.traufen.len()).sum::<usize>(), 2);

    let sonne = solar::auswerten(&p.book);
    for f in &sonne.felder {
        assert_eq!(f.fehler, None);
    }
    println!("Ungültige Modulplätze: {}", sonne.ungueltig());

    let streifen = |achsen: &[Achse]| {
        let w = waende(kg, achsen);
        let f = p.book.volumes.footings.items.iter();
        f.filter(|f| f.tie.as_ref().is_some_and(|t| w.iter().any(|w| w.id == t.number)))
            .map(|f| f.volume())
            .sum::<f64>()
    };
    let ohne_loecher = |i: usize| platte::flaeche(&h.levels[i].plate.outline) - h.cut_area(i) - schacht;
    let wohnungen = [
        ("F1", "0.1"),
        ("F2", "0.2"),
        ("F3", "0.3"),
        ("F4", "1.1"),
        ("F5", "1.2"),
        ("F6", "1.3"),
        ("F7", "2.1"),
        ("F8", "2.2"),
        ("F9", "2.3"),
    ]
    .map(|(kennung, nummer)| (kennung, wohnflaeche(p, nummer)));
    let benannt = brandschutz::raeume(&p.doc, &p.book)
        .iter()
        .filter(|r| ["U.", "0.", "1.", "2."].iter().any(|v| r.label.starts_with(v)))
        .count();

    let mut ist = BTreeMap::from([
        ("A1", laenge(&aussen[EG][..1])),
        ("A2", laenge(&aussen[EG][3..])),
        ("A3", ost.a.x - west.a.x + (ost.thick + west.thick) * 0.5),
        ("A4", sued.a.y - nord.a.y + (sued.thick + nord.thick) * 0.5),
        ("A5", gleich("Achslänge", aussen.iter().map(|w| laenge(w)))),
        ("K1", raum(kg, 4., 2.)),
        ("K2", raum(kg, 18., 2.)),
        ("K3", raum(kg, 3., 5.1)),
        ("K4", raum(kg, 16., 5.1)),
        ("K5", zellen(false)),
        ("K6", zellen(true)),
        ("K7", raum(kg, 11., 10.)),
        ("K8", gleich("Treppenraum", geschosse.iter().map(|d| raum(d, 12.5, 3.)))),
        ("K9", gleich("Schacht", geschosse.iter().map(|d| raum(d, 9.5, 7.1)))),
        ("R1", gleich("West Schlafen", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 1.8, 2.)))),
        ("R2", gleich("West Kind 1", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 4.9, 2.)))),
        ("R3", gleich("West Bad", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 7.3, 2.)))),
        ("R4", gleich("West Abstellraum", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 1., 5.1)))),
        ("R5", gleich("West Flur", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 7., 5.1)))),
        ("R6", gleich("West Wohnen", [eg, og1].map(|d| raum(d, 2., 8.5)))),
        ("R7", gleich("West Kind 2", [eg, og1].map(|d| raum(d, 7., 8.5)))),
        ("R8", gleich("Mitte Flur", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 11.2, 7.1)))),
        ("R9", gleich("Mitte Bad", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 13., 7.1)))),
        ("R10", gleich("Mitte Wohnen", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 11., 10.)))),
        ("R11", gleich("Ost Bad", [og1, og2].map(|d| raum(d, 15.2, 2.)))),
        ("R12", gleich("Ost Schlafen", [og1, og2].map(|d| raum(d, 19., 2.)))),
        ("R13", gleich("Ost Flur", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 15., 5.1)))),
        ("R14", gleich("Ost Abstellraum", WOHNGESCHOSSE.map(|i| raum(geschosse[i], 20.3, 5.1)))),
        ("R15", gleich("Ost Wohnen", [og1, og2].map(|d| raum(d, 15.5, 9.)))),
        ("R16", gleich("Ost Kind", [og1, og2].map(|d| raum(d, 19.6, 9.)))),
        ("R17", raum(eg, 15.2, 2.)),
        ("R18", raum(eg, 19., 2.)),
        ("R19", raum(eg, 15.5, 9.)),
        ("R20", raum(og2, 2., 8.5)),
        ("F10", wohnungen.iter().map(|w| w.1).sum()),
        ("F11", benannt as f64),
        ("H1", h.z(KG)),
        ("H2", h.z(EG)),
        ("H3", h.z(OG1)),
        ("H4", h.z(OG2)),
        ("H5", h.z(KG) - h.levels[KG].plate.depth()),
        ("H6", h.top()),
        ("H7", h.z(OG2) + first),
        ("T1", treppe("Steigung", &|t| t.rise(h))),
        ("T2", treppe("Auftritt", &|t| t.going())),
        ("T3", treppe("Öffnung", &|t| t.area())),
        ("T4", treppe("Durchgang", &|t| t.air(h))),
        ("T5", treppe("Ende", &|t| t.end.y)),
        ("T6", schacht),
        ("T7", halte),
        ("O1", anzahl(KG)),
        ("O2", anzahl(EG)),
        ("O3", anzahl(OG1)),
        ("O4", anzahl(OG2)),
        ("O5", oeffnungsflaeche(eg, &aussen[EG])),
        ("O6", gleich("Öffnungen", [OG1, OG2].map(|i| oeffnungsflaeche(geschosse[i], &aussen[i])))),
        ("B1", balkone[0]),
        ("B2", balkone[1]),
        ("B3", terrassen[0]),
        ("B4", terrassen[1]),
        ("B5", balkone[2] + terrassen[2]),
        ("B6", balkone[3] + terrassen[3]),
        ("B7", balkone[4] + terrassen[4]),
        ("D1", mengen.grund),
        ("D2", mengen.dach),
        ("D3", traufen),
        ("D4", p.book.regenwasser.fallrohre.len() as f64),
        ("D5", dacheinbau::abzug(&p.book, &dach.id)),
        ("D6", sonne.module(solar::Art::Photovoltaik) as f64),
        ("D7", sonne.modulflaeche()),
        // Das Programm führt die Leistung in kW.
        ("D8", sonne.leistung().expect("Leistung") * 1000.),
        ("M1", volumen(p, KG, &aussen[KG])),
        ("M2", volumen(p, EG, &aussen[EG])),
        ("M3", volumen(p, OG1, &aussen[OG1])),
        ("M4", volumen(p, OG2, &aussen[OG2])),
        ("M5", je_geschoss("Treppenraumwände", &TREPPENRAUM)),
        ("M6", je_geschoss("Schachtwände", &SCHACHT)),
        ("M7", je_geschoss("Trennwände", &TRENNWAND)),
        ("M8", leicht(EG)),
        ("M9", leicht(OG1)),
        ("M10", leicht(OG2)),
        ("M11", gleich("Platte", h.levels.iter().map(|l| platte::flaeche(&l.plate.outline)))),
        ("M12", gleich("Platte ohne Öffnungen", WOHNGESCHOSSE.map(ohne_loecher))),
        ("M13", streifen(&AUSSEN)),
        ("M14", streifen(&[&TREPPENRAUM[..], &TRENNWAND].concat())),
    ]);
    ist.extend(wohnungen);
    ist
}

#[test]
fn alle_pflichtmasse_stimmen_mit_dem_pruefblatt() {
    let mut p = haus();
    let ist = messen(&mut p);
    vergleichen(PRUEFBLATT, ist);
}

#[test]
fn baustoffe_folgen_den_wandtypen() {
    let p = haus();
    let stoff = |ix, achsen: &[Achse]| {
        let w = waende(plan(&p, ix), achsen);
        // Jede Wand braucht einen eigenen Schichtaufbau, nicht nur eine Dicke.
        let aufbau = |w: &Item| {
            p.book.walls.get(&w.id).unwrap_or_else(|| panic!("Geschoss {ix}, {:?} bis {:?} ohne Schichten", w.a, w.b))
        };
        let s = aufbau(&w[0]);
        for w in &w {
            assert_eq!(aufbau(w).material(), s.material());
            assert!((w.thick * 1000. - aufbau(w).total() as f64).abs() < 1e-3);
            let (_, _, lokal) = p.book.types.typed_wall(w.id).expect("Wandtyp");
            assert!(!lokal, "Wand {}", w.id);
        }
        s.material()
    };
    assert_eq!(stoff(KG, &AUSSEN), System::Reinforced);
    for ix in KG..=OG2 {
        assert_eq!(stoff(ix, &[&TREPPENRAUM[..], &SCHACHT].concat()), System::Reinforced);
        assert_eq!(stoff(ix, &TRENNWAND), System::Masonry);
    }
    for ix in WOHNGESCHOSSE {
        assert_eq!(stoff(ix, &AUSSEN), System::Masonry);
        assert!(!leichte(ix).is_empty());
        assert_eq!(stoff(ix, &leichte(ix)), System::Masonry);
    }
    assert_eq!(stoff(KG, &[&FLUR[..], &ZELLEN].concat()), System::Masonry);
}

/// Raumgruppen und Bewegungsflächen sind Angaben. Nichts davon darf als
/// Nachweis oder belegter Grenzwert im Modell stehen.
#[test]
fn angaben_bleiben_ohne_behauptete_nachweise() {
    let p = haus();
    let b = &p.book.brandschutz;
    assert_eq!(b.abschnitte.len(), 12);
    assert!(b.angaben.is_empty() && b.eigenschaften.is_empty() && b.schotts.is_empty());
    let raeume = brandschutz::raeume(&p.doc, &p.book);
    for r in &raeume {
        assert!(r.abschnitt.is_some(), "{} gehört zu keiner Gruppe", r.label);
    }
    assert_eq!(p.book.barrierefrei.liste.len(), 4);
    for b in erschliessung::befunde(&p.doc, &p.book) {
        println!("{b:?}");
        assert!(!b.text.contains("vor der Aufzugtür") && !b.text.contains("offen"), "{b:?}");
    }
}

/// Jeder Balkon liegt an der Wand, hat eine Tür, trifft die Rohdecke und
/// führt kein Wasser zum Haus.
#[test]
fn balkone_sind_angeschlossen_und_erreichbar() {
    let p = haus();
    assert_eq!(p.book.balkone.liste.len(), 9);
    let befunde = balkon::befunde(&p.doc, &p.book);
    assert!(befunde.is_empty(), "{befunde:?}");
    assert!(p.book.volumes.bodies.iter().all(|b| !b.label.contains("Wohnung")), "Keine freie Platte bleibt übrig");
}

#[test]
fn jeder_schritt_laesst_sich_zuruecknehmen_und_wiederholen() {
    pruefung::verlauf(&GEBAEUDE);
}

#[test]
fn speichern_und_oeffnen_erhalten_das_haus() {
    let (mut p, mut q) = pruefung::speichern(&GEBAEUDE);
    assert_eq!(messen(&mut p), messen(&mut q));
}

#[test]
fn vom_leeren_blatt_bis_zu_den_plaenen() {
    let mut p = leer(NAME);
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
    for a in &NEUBAU {
        let vorher = p.back.len();
        ausfuehren(&mut p, std::slice::from_ref(a)).unwrap();
        println!("{}: {} Schritte", a.titel, p.back.len() - vorher);
        assert!(p.back.len() > vorher, "{}", a.titel);
        modellkern::BuildingModel::new(&p.doc, &p.book).unwrap_or_else(|e| panic!("{}: {e}", a.titel));
    }
    assert_eq!((p.book.meta.format, p.book.meta.scale), (2, 50));
    let dateien = crate::ausgabe::package(&p.doc, &p.book).unwrap();
    let namen: Vec<_> = dateien.iter().map(|f| f.0.as_str()).collect();
    println!("{namen:?}");
    assert!(dateien.iter().all(|(_, inhalt)| !inhalt.is_empty()));
    for ende in [".pdf", ".ifc", "-Rooms.csv", "-Quantities.csv", "-Openings.csv", "-Foundations.pdf"] {
        assert!(namen.iter().any(|n| n.ends_with(ende)), "{ende} fehlt");
    }
    let raeume = &dateien.iter().find(|f| f.0.ends_with("-Rooms.csv")).unwrap().1;
    let raeume = String::from_utf8_lossy(raeume);
    for nummer in ["U.01", "0.1.01", "1.2.03", "2.3.06"] {
        assert!(raeume.contains(nummer), "Raum {nummer} fehlt im Raumbuch");
    }
    // Zum Ansehen der Pläne: Ordner in `KIONOV_MFH_PLAENE` nennen.
    if let Some(ordner) = std::env::var_os("KIONOV_MFH_PLAENE") {
        for (name, inhalt) in &dateien {
            std::fs::write(std::path::Path::new(&ordner).join(name), inhalt).unwrap();
        }
    }
}

#[test]
fn zwei_laeufe_ergeben_dasselbe_haus() {
    pruefung::gleichlauf(&GEBAEUDE);
}

#[test]
fn mehrere_platten_sind_ein_schritt_und_eine_falsche_verwirft_alle() {
    let mut p = haus();
    let (vorher, schritte) = (p.book.volumes.bodies.len(), p.back.len());
    let gut =
        Platte { name: "Podest".into(), ebene: EG, umriss: rechteck(24., 0., 26., 2.), oberkante: 0., dicke: 0.2 };
    let falsch = Platte { ebene: 9, ..gut.clone() };
    assert!(p.platten_setzen(&[gut.clone(), falsch]).is_err());
    assert!(p.platten_setzen(&[]).is_err());
    assert_eq!((p.book.volumes.bodies.len(), p.back.len()), (vorher, schritte));
    p.platten_setzen(&[gut.clone(), Platte { umriss: rechteck(27., 0., 29., 2.), ..gut }]).unwrap();
    assert_eq!((p.book.volumes.bodies.len(), p.back.len()), (vorher + 2, schritte + 1));
}

#[test]
fn einstieg_oeffnet_das_haus_ungeaendert_mit_verlauf() {
    let ix = LISTE.iter().position(|g| g.name == NAME).expect("Eintrag in `referenzgebaeude::LISTE`");
    let p = pruefung::einstieg(ix);
    assert_eq!(p.title, NAME);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 4);
}
