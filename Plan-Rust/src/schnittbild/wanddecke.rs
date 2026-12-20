//! BIM-21: Wand und Decke im Gebäudeschnitt. Abnahmefälle als Geometrie-
//! tests über die gezeichneten Zellen. Mit `BIM21_BILDER=<Ordner>` entstehen
//! zusätzlich SVG-Bilder für den Bericht.
use super::zellen::{Art, Zelle, LETZTE};
use super::*;
use crate::detail::material::System;
use crate::papier::Mark;
use crate::schichten::Lage;

const EPS: f32 = 0.02;

/// Haus am Hof mit zweitem, kopiertem Geschoss. Alle Außenwände tragen den
/// angegebenen Aufbau, auch die Kopien im Obergeschoss.
fn zwei_geschosse(aufbau: impl Fn(f32) -> Spec) -> (Doc, Book) {
    let d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let mut b = Book { house: Some(h), ..Default::default() };
    let h = b.house.as_ref().unwrap();
    let walls: Vec<_> = (0..h.levels.len())
        .flat_map(|i| h.doc(&d, i).items.clone())
        .filter(|w| w.kind == Kind::Wall && w.thick > 0.3)
        .map(|w| (w.id, w.thick))
        .collect();
    for (id, thick) in walls {
        b.walls.insert(id, aufbau(thick as f32 * 1000.));
    }
    (d, b)
}

fn wdvs(t: f32) -> Spec {
    Spec::for_wall(t)
}
fn holzrahmen(t: f32) -> Spec {
    let mut s = Spec::for_wall(t);
    s.wood = true;
    s.system = Some(System::TimberComposite);
    s
}

/// Schnitt im Arbeitsfenster und als Druck. Liefert die Zellen des Drucks.
fn schnitt(d: &Doc, b: &Book, a: Pt, e: Pt, name: &str, ausschnitt: [f32; 4]) -> (Bild, Vec<Zelle>) {
    let p = crate::schnitt::berechne(d, a, e);
    let (arbeit, _, _) = arbeitsansicht::working(d, b, &p, None, true, None);
    let arbeit_zellen = LETZTE.with(|l| l.borrow().clone());
    let (druck, _) = zeichne(d, b, &p, None);
    let zellen = LETZTE.with(|l| l.borrow().clone());
    assert!(!zellen.is_empty());
    for z in [&arbeit_zellen, &zellen] {
        ohne_ueberlappung(z);
    }
    ablegen(&format!("{name}-druck"), &druck, [0., 0., 1000., 520.], 2.);
    ablegen(&format!("{name}-arbeit"), &arbeit, [0., 0., 1000., 520.], 2.);
    ablegen(&format!("{name}-detail"), &druck, ausschnitt, 8.);
    (druck, zellen)
}

fn ablegen(name: &str, b: &Bild, view: [f32; 4], scale: f32) {
    let Ok(dir) = std::env::var("BIM21_BILDER") else { return };
    let [x, y, w, h] = view;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{}" height="{}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="white"/>{}</svg>"#,
        w * scale,
        h * scale,
        b.svg_body()
    );
    std::fs::write(std::path::Path::new(&dir).join(format!("{name}.svg")), svg).unwrap();
}

/// Keine zwei Schichten belegen dieselbe Fläche.
fn ohne_ueberlappung(z: &[Zelle]) {
    for (i, a) in z.iter().enumerate() {
        for c in &z[i + 1..] {
            let w = a.r.min(c.r) - a.l.max(c.l);
            let h = a.u.min(c.u) - a.t.max(c.t);
            assert!(w <= EPS || h <= EPS, "Überlappung {a:?} / {c:?}");
        }
    }
}

/// Vereinigung der Höhenintervalle aller Zellen einer Art in einem Streifen.
fn streifen(z: &[Zelle], l: f32, r: f32, art: impl Fn(Art) -> bool) -> Vec<(f32, f32)> {
    let mut iv: Vec<_> = z
        .iter()
        .filter(|q| art(q.art) && (q.l - l).abs() < EPS && (q.r - r).abs() < EPS)
        .map(|q| (q.t, q.u))
        .collect();
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for (t, u) in iv {
        match out.last_mut() {
            Some(last) if t <= last.1 + EPS => last.1 = last.1.max(u),
            _ => out.push((t, u)),
        }
    }
    out
}

/// Breite der Dämmschicht der Wand im Modell entlang der Schnittlinie.
fn modellbreite(d: &Doc, b: &Book, ebene: usize, wand: u32, a: Pt, e: Pt, lage: Lage) -> f64 {
    let h = b.house.as_ref().unwrap();
    let m = crate::schichten::modell(h.doc(d, ebene), b);
    m[&wand]
        .teile
        .iter()
        .filter(|s| s.lage == lage)
        .flat_map(|s| crate::platte::strecken(&s.polygon, a, e))
        .map(|(x, y)| y - x)
        .fold(0., f64::max)
}

fn gemeinsame_pruefung(d: &Doc, b: &Book, bild: &Bild, z: &[Zelle], daemmung: Art, a: Pt, e: Pt) {
    // Wanddämmung beider Geschosse und Randdämmung vor der Decke bilden
    // einen durchgehenden Streifen gleicher Lage.
    let d0 = z
        .iter()
        .filter(|q| q.art == daemmung && q.wand.is_some())
        .min_by(|p, q| p.t.total_cmp(&q.t))
        .copied()
        .unwrap();
    let durch = streifen(z, d0.l, d0.r, |x| x == daemmung);
    // Von der Wandkrone im Obergeschoss bis OK FFB im Erdgeschoss. Darunter
    // folgt die Perimeterdämmung des Sockels mit eigener Dicke.
    let wand = z.iter().filter(|q| q.wand.is_some() && q.art == daemmung);
    let (oben, unten) = wand.fold((f32::MAX, f32::MIN), |(o, u), q| (o.min(q.t), u.max(q.u)));
    assert_eq!(durch.len(), 1, "Dämmung unterbrochen: {durch:?}");
    assert!(durch[0].0 <= oben + EPS && durch[0].1 >= unten - EPS, "{durch:?} {oben} {unten}");
    // Rand- und Wanddämmung haben die Breite des Modells.
    let k = bild.units_per_mm * 1000.;
    let h = b.house.as_ref().unwrap();
    let og = h.doc(d, 1);
    let upper = og.items.iter().find(|w| w.kind == Kind::Wall && w.a.x.abs() < 1e-6 && w.b.x.abs() < 1e-6).unwrap();
    let soll = modellbreite(d, b, 1, upper.id, a, e, Lage::Daemmung);
    let rand = modellbreite(d, b, 1, upper.id, a, e, Lage::Randdaemmung);
    assert!(soll > 0.05 && (soll - rand).abs() < 1e-6, "{soll} {rand}");
    assert!(((d0.r - d0.l) as f64 / k as f64 - soll).abs() < 2e-3, "{} {soll}", (d0.r - d0.l) / k);
    // Der Fußbodenaufbau endet an der Innenseite der Wand des Obergeschosses.
    let innen = z
        .iter()
        .filter(|q| q.wand == Some(upper.id))
        .map(|q| q.r)
        .fold(f32::MIN, f32::max);
    for art in [Art::Estrich, Art::Trittschall] {
        let links = z
            .iter()
            .filter(|q| q.art == art && q.t > durch[0].0 + 10. && q.u < durch[0].1 - 10.)
            .map(|q| q.l)
            .fold(f32::MAX, f32::min);
        assert!((links - innen).abs() < EPS, "{art:?} beginnt bei {links}, Wand innen {innen}");
    }
    // Die Wand des Obergeschosses steht auf der Rohdecke: ihr Fuß reicht
    // bis an die Oberkante der Betonplatte.
    let fuss = z.iter().filter(|q| q.wand == Some(upper.id)).map(|q| q.u).fold(f32::MIN, f32::max);
    assert!(
        z.iter().any(|q| q.art == Art::Beton && (q.t - fuss).abs() < EPS && q.l < innen && q.r > innen),
        "Wandfuß {fuss} erreicht die Rohdecke nicht"
    );
    // Keine Zuschlagsymbole oder fremde Kreise im geschnittenen Bauteil.
    for m in &bild.marks {
        if let Mark::Circle([x, y], ..) = m {
            assert!(
                !z.iter().any(|q| q.l < *x && *x < q.r && q.t < *y && *y < q.u),
                "Kreis bei {x},{y} im Schnitt"
            );
        }
    }
}

#[test]
fn aussenwand_wdvs_ueber_zwei_geschosse_mit_stahlbetondecke() {
    let (d, b) = zwei_geschosse(wdvs);
    // Westwand neben dem Fenster des Arbeitszimmers.
    let (a, e) = (Pt::new(-1.5, 0.3), Pt::new(2.5, 0.3));
    let (bild, z) = schnitt(&d, &b, a, e, "wdvs", [395., 150., 90., 120.]);
    gemeinsame_pruefung(&d, &b, &bild, &z, Art::Daemmung, a, e);
    assert!(z.iter().any(|q| q.art == Art::Kern(0)));
    // Ausgangsbild des Nutzers: Schnitt durch die Fenster des Arbeitszimmers.
    let (a, e) = (Pt::new(-1.5, 1.6), Pt::new(2.5, 1.6));
    let (_, z) = schnitt(&d, &b, a, e, "fenster", [420., 130., 60., 140.]);
    let rand = z.iter().filter(|q| q.art == Art::Daemmung && q.wand.is_none()).count();
    assert!(rand >= 1);
}

#[test]
fn holzrahmenwand_mit_holzdaemmung() {
    let (d, b) = zwei_geschosse(holzrahmen);
    let (a, e) = (Pt::new(-1.5, 0.3), Pt::new(2.5, 0.3));
    let (bild, z) = schnitt(&d, &b, a, e, "holz", [395., 150., 90., 120.]);
    gemeinsame_pruefung(&d, &b, &bild, &z, Art::Holzfaser, a, e);
    assert!(z.iter().any(|q| q.art == Art::Kern(4)));
    assert!(!z.iter().any(|q| q.art == Art::Daemmung));
}

#[test]
fn innenwand_unter_decke() {
    let (d, b) = zwei_geschosse(wdvs);
    // Quer durch die Innenwand 9 (x = 5,60 m, 12 cm) beider Geschosse.
    let (a, e) = (Pt::new(4.6, 1.6), Pt::new(6.6, 1.6));
    let (_, z) = schnitt(&d, &b, a, e, "innenwand", [440., 150., 120., 140.]);
    let mut waende: Vec<_> = z.iter().filter(|q| q.wand.is_some()).copied().collect();
    waende.sort_by(|p, q| p.t.total_cmp(&q.t));
    let unten = *waende.last().unwrap();
    let decke = z
        .iter()
        .filter(|q| q.art == Art::Beton && q.l < unten.l && q.r > unten.r && q.u <= unten.t + EPS)
        .max_by(|p, q| p.u.total_cmp(&q.u))
        .copied()
        .unwrap();
    // Die Wand des Erdgeschosses endet ohne Spalt unter der Decke.
    let kopf = waende
        .iter()
        .filter(|q| q.wand == unten.wand)
        .map(|q| q.t)
        .fold(f32::MAX, f32::min);
    assert!((kopf - decke.u).abs() < EPS, "Wandkopf {kopf}, Deckenunterseite {}", decke.u);
    // Die Wand des Obergeschosses steht auf der Rohdecke, der Estrich endet
    // beidseits an ihren Flächen.
    let oben = waende.first().unwrap().wand;
    let fuss = waende.iter().filter(|q| q.wand == oben).map(|q| q.u).fold(f32::MIN, f32::max);
    assert!((fuss - decke.t).abs() < EPS, "Wandfuß {fuss}, Rohdecke {}", decke.t);
    let (l, r) = waende
        .iter()
        .filter(|q| q.wand == oben)
        .fold((f32::MAX, f32::MIN), |(l, r), q| (l.min(q.l), r.max(q.r)));
    let estrich: Vec<_> = z.iter().filter(|q| q.art == Art::Estrich && q.u <= decke.t + EPS).collect();
    assert!(estrich.iter().any(|q| (q.r - l).abs() < EPS));
    assert!(estrich.iter().any(|q| (q.l - r).abs() < EPS));
    assert!(!estrich.iter().any(|q| q.l < r - EPS && q.r > l + EPS));
}
