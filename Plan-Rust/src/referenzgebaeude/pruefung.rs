//! BIM-20 · Gemeinsame Prüfungen der Referenzgebäude. Die Sollwerte kommen
//! aus einem Prüfblatt, das vor dem ersten Vergleich von Hand gerechnet ist.
use super::*;
use crate::{
    baukoerper::dach::{daecher, innen},
    detail, modellkern,
    phasen::serie::{bilanz, Zustand},
    raeume,
};
use std::collections::BTreeMap;

struct Soll {
    kennung: &'static str,
    groesse: &'static str,
    wert: f64,
    toleranz: f64,
}
fn lesen(blatt: &'static str) -> Vec<Soll> {
    blatt
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split(';').collect();
            assert_eq!(f.len(), 6, "{l}");
            Soll {
                kennung: f[0],
                groesse: f[1],
                wert: f[2].parse().expect(l),
                toleranz: f[4].parse().expect(l),
            }
        })
        .collect()
}
pub(crate) type Masse = BTreeMap<&'static str, f64>;

pub(crate) fn plan(p: &Plan, ix: usize) -> &Doc {
    p.book.house.as_ref().expect("Gebäude").doc(&p.doc, ix)
}
pub(crate) fn waende(d: &Doc, achsen: &[Achse]) -> Vec<Item> {
    achsen
        .iter()
        .map(|(a, b)| {
            d.items
                .iter()
                .find(|w| w.kind == Kind::Wall && w.a.dist(*a) < 1e-9 && w.b.dist(*b) < 1e-9)
                .unwrap_or_else(|| panic!("Wand {a:?} bis {b:?}"))
                .clone()
        })
        .collect()
}
/// Lichte Fläche des Raums um den Punkt.
pub(crate) fn raum(d: &Doc, x: f64, y: f64) -> f64 {
    raeume::erkennen(d)
        .into_iter()
        .filter(|r| r.innen && innen(&r.punkte, Pt::new(x, y)))
        .map(|r| r.flaeche)
        .reduce(f64::min)
        .unwrap_or_else(|| panic!("Kein Raum bei {x} | {y}"))
}
pub(crate) fn oeffnungsflaeche(d: &Doc, w: &[Item]) -> f64 {
    d.items
        .iter()
        .filter(|i| i.kind.is_opening() && w.iter().any(|w| w.id == i.host))
        .map(|i| i.a.dist(i.b) * i.height)
        .sum()
}
/// Nettovolumen aus dem Umbauregister.
pub(crate) fn volumen(p: &Plan, ebene: usize, w: &[Item]) -> f64 {
    bilanz(&p.doc, &p.book)
        .iter()
        .filter(|z| z.zustand == Zustand::Bestand && z.ebene == ebene && w.iter().any(|w| w.id == z.id))
        .map(|z| z.volumen)
        .sum()
}

/// Vergleicht jede Zeile des Prüfblatts mit dem Messwert gleicher Kennung.
/// Fehlende und überzählige Messwerte sind Fehler.
pub(crate) fn vergleichen(blatt: &'static str, mut ist: Masse) {
    let mut fehler = Vec::new();
    println!("Kennung;Groesse;Soll;Modell;Abweichung");
    for s in lesen(blatt) {
        let wert = ist.remove(s.kennung).unwrap_or_else(|| panic!("{} wird nicht gemessen", s.kennung));
        println!("{};{};{};{:.6};{:.6}", s.kennung, s.groesse, s.wert, wert, wert - s.wert);
        if (wert - s.wert).abs() > s.toleranz + 1e-9 {
            fehler.push(format!("{} {}: Soll {}, Modell {wert:.6}", s.kennung, s.groesse, s.wert));
        }
    }
    assert!(ist.is_empty(), "Ohne Sollwert gemessen: {ist:?}");
    assert!(fehler.is_empty(), "\n{}", fehler.join("\n"));
}
/// Alle Schritte zurück bis zum leeren Blatt und wieder vor. Verlangt, dass
/// der Verlauf mit seinen 100 Schritten das ganze Gebäude fasst.
pub(crate) fn verlauf(g: &Gebaeude) {
    let mut p = bauen(g).unwrap();
    let n = p.back.len();
    println!("{n} Schritte");
    assert!((1..100).contains(&n), "{n} Schritte im Verlauf");
    let ende = detail::encode(&p.doc, &p.book);
    for i in 0..n {
        assert!(p.apply_step(false).unwrap_or_else(|e| panic!("Rücknahme {i}: {e}")));
    }
    assert!(p.doc.items.is_empty() && p.book.house.is_none() && p.book.walls.is_empty());
    assert!(p.book.volumes.bodies.is_empty() && daecher(&p.book).is_empty() && p.book.phases.is_empty());
    assert!(!p.apply_step(false).unwrap());
    for i in 0..n {
        assert!(p.apply_step(true).unwrap_or_else(|e| panic!("Wiederholung {i}: {e}")));
    }
    assert!(p.switch_floor(g.start));
    assert_eq!(detail::encode(&p.doc, &p.book), ende);
}
/// Speichert als Projektdatei, öffnet sie wieder und prüft das
/// Austauschformat. Ergebnis: gebauter und geöffneter Stand.
pub(crate) fn speichern(g: &Gebaeude) -> (Box<Plan>, Box<Plan>) {
    let p = bauen(g).unwrap();
    let ordner = std::env::temp_dir().join(format!("kionov-{}-{}", g.name, std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let pfad = ordner.join("Referenz.kplan");
    let r = modellkern::save(&pfad, &p.doc, &p.book, None).unwrap();
    let (d, b, revision) = modellkern::load(&pfad).unwrap();
    std::fs::remove_dir_all(&ordner).unwrap();
    assert_eq!(r.revision, revision);
    assert!((&d, &b) == (&p.doc, &p.book));
    let mut q = leer(g.name);
    q.load_project(d, b, g.name);
    let (d, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!((&d, &b) == (&p.doc, &p.book));
    (p, q)
}
/// Zwei Läufe ergeben dasselbe Gebäude.
pub(crate) fn gleichlauf(g: &Gebaeude) {
    let (p, q) = (bauen(g).unwrap(), bauen(g).unwrap());
    assert_eq!(p.back.len(), q.back.len());
    let (a, b) = (p.book.house.as_ref().unwrap(), q.book.house.as_ref().unwrap());
    assert_eq!(a.levels.len(), b.levels.len());
    for ix in 0..a.levels.len() {
        assert_eq!(plan(&p, ix), plan(&q, ix));
    }
    assert_eq!(p.book.walls, q.book.walls);
    assert_eq!(a.stairs, b.stairs);
}
/// Öffnet das Gebäude wie das Startfenster.
pub(crate) fn einstieg(ix: usize) -> Box<Plan> {
    let mut p = leer("Unbenannt");
    p.request_reference(ix);
    assert_eq!(p.title, LISTE[ix].name);
    assert!(!p.dirty() && p.perspective && !p.entry.open);
    assert!(!p.back.is_empty());
    p.history(false);
    assert!(p.dirty());
    p.history(true);
    assert!(!p.dirty());
    p
}
