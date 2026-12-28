use super::*;
use crate::{
    kern::{Doc, Item},
    modellkern, planblatt, platte, raeume as raumsuche,
    referenzgebaeude::pruefung::{self, *},
    teilgeschoss,
};
use std::collections::BTreeMap;

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/BIM-28`.
const PRUEFBLATT: &str = include_str!("../../Test/BIM-28/Pruefblatt.csv");

/// Alle Werte sind gleich. Liefert den gemeinsamen Wert.
fn einheitlich(name: &str, werte: impl IntoIterator<Item = f64>) -> f64 {
    let werte: Vec<f64> = werte.into_iter().collect();
    let erster = *werte.first().unwrap_or_else(|| panic!("{name} fehlt"));
    assert!(werte.iter().all(|w| (w - erster).abs() < 1e-6), "{name}: {werte:?}");
    erster
}
fn raumflaechen(d: &Doc) -> Vec<f64> {
    raumsuche::erkennen(d).into_iter().filter(|r| r.innen).map(|r| r.flaeche).collect()
}

fn messen(p: &Plan) -> Masse {
    let h = p.book.house.as_ref().expect("Gebäude");
    let [eg, og1, og2, og3] = [0, 1, 2, 3].map(|ix| plan(p, ix));
    let leicht = og_leicht();
    let laenge = |w: &[Item]| w.iter().map(|w| w.a.dist(w.b)).sum::<f64>();
    let anzahl = |d: &Doc| d.items.iter().filter(|i| i.kind.is_opening()).count() as f64;
    let raeume = |d: &Doc| raumflaechen(d).len() as f64;
    let summe = |d: &Doc| raumflaechen(d).iter().sum::<f64>();

    let aussen = waende(eg, &AUSSEN);
    let [nord, ost, sued, west] = [0, 1, 2, 3].map(|i| &aussen[i]);
    let treppen = |unten: usize| h.stairs.iter().filter(move |s| s.lower == unten);
    let schacht = |name: &str| {
        let s = p.book.erschliessung.schaechte.values().find(|s| s.angabe.name == name).expect(name);
        p.book.teilebenen.bereiche[&s.bereich].flaeche()
    };
    let decke = |ix: usize| {
        let umriss = &h.levels[ix].plate.outline;
        platte::flaeche(umriss) - h.cut_area(ix) - teilgeschoss::platte::abzug(&p.book, ix, umriss)
    };

    let [dach] = daecher(&p.book) else { panic!("Genau ein Dach erwartet") };
    let flach = flachdach::auswerten(&p.book, flachdach::finden(&p.book, &dach.id).expect("Gefälledämmung")).unwrap();
    let keil = &flach.stand.keil;
    let gruen = gruendach::auswerten(&p.book, gruendach::finden(&p.book, &dach.id).expect("Gründach")).unwrap();
    let sicher = dachsicherheit::auswerten(&p.doc, &p.book);
    let [seil] = &sicher.dach(&dach.id).expect("Dachsicherheit").seile[..] else { panic!("Genau ein Seilsystem") };

    let streifen = |achsen: &[Achse]| {
        let w = waende(eg, achsen);
        let teile = p.book.volumes.footings.items.iter();
        teile
            .filter(|f| f.tie.as_ref().is_some_and(|t| w.iter().any(|w| w.id == t.number)))
            .map(|f| f.volume())
            .sum::<f64>()
    };
    let wandvolumen = |ix: usize, achsen: &[Achse]| volumen(p, ix, &waende(plan(p, ix), achsen));
    let offen = |d: &Doc, achsen: &[Achse]| oeffnungsflaeche(d, &waende(d, achsen));

    BTreeMap::from([
        ("A1", laenge(&aussen[..1])),
        ("A2", laenge(&aussen[3..])),
        ("A3", ost.a.x - west.a.x + (ost.thick + west.thick) * 0.5),
        ("A4", sued.a.y - nord.a.y + (sued.thick + nord.thick) * 0.5),
        ("A5", laenge(&aussen)),
        ("A6", laenge(&waende(eg, &EG_TRAGEND))),
        ("A7", laenge(&waende(eg, &EG_LEICHT))),
        ("A8", einheitlich("A8", [og1, og2, og3].map(|d| laenge(&waende(d, &OG_TRAGEND))))),
        ("A9", einheitlich("A9", [og1, og2, og3].map(|d| laenge(&waende(d, &leicht))))),
        ("N1", raeume(eg)),
        ("N2", raeume(og1)),
        ("N3", raeume(og2)),
        ("N4", raeume(og3)),
        ("R1", raum(eg, 1.5, 3.)),
        ("R2", raum(eg, 4., 3.)),
        ("R3", raum(eg, 9., 4.5)),
        ("R4", raum(eg, 9., 1.5)),
        ("R5", raum(eg, 13., 3.)),
        ("R6", raum(eg, 16., 4.9)),
        ("R7", raum(eg, 16., 1.9)),
        ("R8", raum(eg, 25., 3.)),
        ("R9", raum(eg, 10., 7.)),
        ("R10", raum(eg, 28., 7.)),
        ("R11", raum(eg, 1.5, 11.)),
        ("R12", raum(eg, 4.5, 11.)),
        ("R13", raum(eg, 8., 11.)),
        ("R14", raum(eg, 14., 11.)),
        ("R15", raum(eg, 27., 11.)),
        ("R16", summe(eg)),
        ("R17", raum(og1, 18., 7.)),
        ("R18", raum(og1, 5., 1.9)),
        ("R19", raum(og1, 4., 4.9)),
        ("R20", raum(og1, 28., 12.)),
        ("R21", raum(og1, 34., 12.)),
        ("R22", raum(og1, 31.3, 9.3)),
        ("R23", raum(og1, 19., 3.)),
        ("R24", summe(og2)),
        ("R25", summe(og3)),
        ("H1", h.z(0)),
        ("H2", h.z(1)),
        ("H3", h.z(2)),
        ("H4", h.z(3)),
        ("H5", h.top()),
        ("H6", h.z(0) - h.levels[0].plate.depth()),
        ("T1", einheitlich("T1", treppen(EG).map(|s| s.rise(h)))),
        ("T2", einheitlich("T2", treppen(1).chain(treppen(2)).map(|s| s.rise(h)))),
        ("T3", einheitlich("T3", h.stairs.iter().map(|s| s.going()))),
        ("T4", einheitlich("T4", h.stairs.iter().map(|s| s.area()))),
        ("T5", h.stairs.len() as f64),
        ("S1", schacht("Personenaufzug")),
        ("S2", schacht("Installation")),
        ("O1", anzahl(eg)),
        ("O2", anzahl(og1)),
        ("O3", anzahl(og2)),
        ("O4", anzahl(og3)),
        ("O5", offen(eg, &AUSSEN)),
        ("O6", einheitlich("O6", [og1, og2, og3].map(|d| offen(d, &AUSSEN)))),
        ("O7", offen(eg, &EG_TRAGEND)),
        ("O8", offen(og1, &OG_TRAGEND)),
        ("O9", offen(og1, &leicht)),
        ("D1", dach.mengen().unwrap().grund),
        ("D2", keil.volumen),
        ("D3", keil.groesste),
        ("D4", keil.kleinste),
        ("D5", gruen.gruen),
        ("D6", seil.laenge),
        ("M1", wandvolumen(EG, &AUSSEN)),
        // Im 3. Obergeschoss läuft die Außenwand als Attika weiter.
        ("M2", einheitlich("M2", [1, 2].map(|ix| wandvolumen(ix, &AUSSEN)))),
        ("M3", wandvolumen(EG, &EG_TRAGEND)),
        ("M4", wandvolumen(EG, &EG_LEICHT)),
        ("M5", einheitlich("M5", [1, 2].map(|ix| wandvolumen(ix, &OG_TRAGEND)))),
        ("M6", einheitlich("M6", [1, 2, 3].map(|ix| wandvolumen(ix, &leicht)))),
        ("M7", wandvolumen(OG3, &OG_TRAGEND)),
        ("M8", platte::flaeche(&h.levels[EG].plate.outline)),
        ("M9", einheitlich("M9", [1, 2, 3].map(decke))),
        ("M10", streifen(&AUSSEN)),
        ("M11", streifen(&[FLUR_N, FLUR_S])),
    ])
}

#[test]
fn alle_pflichtmasse_stimmen_mit_dem_pruefblatt() {
    let mut p = bauen(&GEBAEUDE).unwrap();
    // Die Wandvolumen stehen im Umbauregister. Dafür gilt das Hotel als Bestand.
    p.umbau_bestand("Prüfung").unwrap();
    vergleichen(PRUEFBLATT, messen(&p));
}

#[test]
fn jeder_schritt_laesst_sich_zuruecknehmen_und_wiederholen() {
    pruefung::verlauf(&GEBAEUDE);
}

#[test]
fn speichern_und_oeffnen_erhalten_das_hotel() {
    let (mut p, mut q) = pruefung::speichern(&GEBAEUDE);
    for p in [&mut p, &mut q] {
        p.umbau_bestand("Prüfung").unwrap();
    }
    assert_eq!(messen(&q), messen(&p));
}

#[test]
fn zwei_laeufe_ergeben_dasselbe_hotel() {
    pruefung::gleichlauf(&GEBAEUDE);
}

/// Nach jedem Bauabschnitt steht ein gültiges Modell, am Ende stehen die
/// Pläne aller Geschosse.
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
    let mut meta = p.book.meta.clone();
    assert_eq!((meta.project.as_str(), meta.format, meta.scale), (NAME, 1, 100));
    for lang in 0..3 {
        meta.lang = lang;
        let pdf = planblatt::pdf_all(&p.doc, &p.book, &meta).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        // Für die Sichtprüfung der Blätter.
        if let Some(ordner) = std::env::var_os("KIONOV_PRUEFBILDER") {
            let name = format!("Referenzhotel-Grundrisse-{}.pdf", ["de", "it", "en"][lang]);
            std::fs::write(std::path::Path::new(&ordner).join(name), &pdf).unwrap();
        }
    }
}

#[test]
fn jeder_raum_hat_nummer_name_und_nutzung() {
    let p = bauen(&GEBAEUDE).unwrap();
    let raeume: Vec<_> = p.book.rooms.linked_labels().collect();
    assert_eq!(raeume.len(), 19 + 3 * 34);
    assert_eq!(p.book.rooms.pending(), 0);
    for (ix, _, r) in &raeume {
        assert!(!r.name.is_empty() && !r.usage.is_empty(), "{ix} {}", r.number);
        let erwartet = if *ix == EG { "E.".to_owned() } else { ix.to_string() };
        assert!(r.number.starts_with(&erwartet), "{ix} {}", r.number);
    }
    let zimmer = raeume.iter().filter(|r| r.2.usage == "Gästezimmer").count();
    let baeder = raeume.iter().filter(|r| r.2.usage == "Bad").count();
    assert_eq!((zimmer, baeder), (42, 42));
    let name = |nummer: &str| raeume.iter().find(|r| r.2.number == nummer).expect(nummer).2.name.as_str();
    assert_eq!(name("101"), "Zimmer");
    assert_eq!(name("114"), "Zimmer barrierefrei");
    assert_eq!(name("214"), "Familienzimmer");
    assert_eq!((name("313"), name("314")), ("Suite Wohnraum", "Suite Schlafraum"));
}

#[test]
fn treppenhaeuser_und_aufzug_verbinden_alle_geschosse() {
    let p = bauen(&GEBAEUDE).unwrap();
    let h = p.book.house.as_ref().unwrap();
    for unten in EG..OG3 {
        let mut nr: Vec<u32> = h.stairs.iter().filter(|s| s.lower == unten).map(|s| s.nr).collect();
        nr.sort_unstable();
        assert_eq!(nr, [0, 1], "ab Geschoss {unten}");
    }
    let stand = erschliessung::uebersicht(&p.book);
    assert_eq!(stand.len(), 4);
    for s in &stand {
        assert_eq!(s.halte.len(), 1, "Geschoss {}", s.ebene);
        assert!(s.erreichbar && s.stufenlos, "Geschoss {}", s.ebene);
    }
    // Bekannte Grenze: Die Kontrolle kennt den Schacht zwischen Wänden des
    // Grundrisses und meldet je Halt die Flurwand vor der Aufzugtür. Alles
    // andere wäre ein Fehler im Entwurf.
    for b in erschliessung::befunde(&p.doc, &p.book) {
        assert!(b.text.contains("vor der Aufzugtür"), "{}", b.text);
    }
}

#[test]
fn brandabschnitte_erfassen_jeden_raum_genau_einmal() {
    let p = bauen(&GEBAEUDE).unwrap();
    let raeume = brandschutz::raeume(&p.doc, &p.book);
    assert_eq!(raeume.len(), 19 + 3 * 34);
    assert!(raeume.iter().all(|r| r.abschnitt.is_some()));
    let abschnitte: Vec<_> =
        p.book.brandschutz.abschnitte.values().map(|a| (a.name.as_str(), a.raeume.len())).collect();
    assert_eq!(
        abschnitte,
        [
            ("Treppenhaus West", 4),
            ("Treppenhaus Ost", 4),
            ("Aufzug und Installation", 8),
            ("Erdgeschoss", 15),
            ("1. Obergeschoss", 30),
            ("2. Obergeschoss", 30),
            ("3. Obergeschoss", 30),
        ]
    );
    // Der Entwurf behauptet keine Nachweise.
    assert!(p.book.brandschutz.angaben.is_empty());
    assert_eq!(p.book.barrierefrei.liste.len(), 4);
}

/// Setzt den Eintrag in `referenzgebaeude::LISTE` voraus.
#[test]
fn einstieg_oeffnet_das_hotel_ungeaendert_mit_verlauf() {
    let ix = LISTE.iter().position(|g| g.name == NAME).expect("Eintrag in der Liste");
    let p = pruefung::einstieg(ix);
    assert_eq!(p.title, NAME);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 4);
}
