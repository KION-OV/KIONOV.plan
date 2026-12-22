//! BIM-04 Nachgang: Der Randbeton endet an OK Rohdecke. Davor steht der
//! Wandkern wie innerhalb der Platte auf der Rohdecke. Modell, Mengen und
//! Gebäudeschnitt zeigen dasselbe. Mit `BIM04_BILDER=<Ordner>` entstehen
//! SVG-Bilder des Ausschnitts für den Bericht.
use super::zellen::{Art, Zelle, LETZTE};
use super::*;
use crate::schichten::Lage;

const EPS: f32 = 0.02;

/// Haus am Hof mit kopiertem Obergeschoss, alle Außenwände mit WDVS.
fn haus() -> (Doc, Book) {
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
        b.walls.insert(id, Spec::for_wall(thick as f32 * 1000.));
    }
    (d, b)
}

/// Westwand des Obergeschosses.
fn westwand(d: &Doc, b: &Book) -> Item {
    let h = b.house.as_ref().unwrap();
    h.doc(d, 1)
        .items
        .iter()
        .find(|w| w.kind == Kind::Wall && w.a.x.abs() < 1e-6 && w.b.x.abs() < 1e-6)
        .unwrap()
        .clone()
}

fn flaeche(p: &[Pt; 4]) -> f64 {
    let [a, b, c, d] = *p;
    ((c.x - a.x) * (d.y - b.y) - (c.y - a.y) * (d.x - b.x)).abs() * 0.5
}

fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} ≠ {b}");
}

#[test]
fn randbeton_endet_an_ok_rohdecke_und_wandfuss_steht_davor() {
    let (d, b) = haus();
    let h = b.house.as_ref().unwrap();
    let plate = &h.levels[1].plate;
    let wand = westwand(&d, &b);
    let m = crate::schichten::modell(h.doc(&d, 1), &b);
    // Der Dachrand (BIM-21) liegt über der Wand und zählt hier nicht.
    let teile: Vec<_> = m[&wand.id].teile.iter().filter(|t| !(matches!(t.lage, Lage::Randbeton | Lage::Randdaemmung | Lage::Randputz) && t.unten > 1e-9)).copied().collect();
    let einzig = |lage| {
        let mut it = teile.iter().filter(move |t| t.lage == lage);
        let s = *it.next().unwrap();
        assert!(it.next().is_none(), "{lage:?} mehrfach");
        s
    };
    let beton = einzig(Lage::Randbeton);
    let fuss = einzig(Lage::Randfuss);
    nahe(beton.unten, -plate.depth());
    nahe(beton.oben, -plate.finish);
    nahe(fuss.unten, -plate.finish);
    nahe(fuss.oben, 0.);
    assert_eq!(beton.polygon, fuss.polygon, "Wandfuß und Randbeton gleich breit");
    // Dämmung und Putz laufen am Deckenrand weiter bis OK FFB durch.
    for lage in [Lage::Randdaemmung, Lage::Randputz] {
        let s = einzig(lage);
        nahe(s.unten, -plate.depth());
        nahe(s.oben, 0.);
    }
    // Kein Beton zwischen OK Rohdecke und OK FFB an diesem Rand.
    assert!(!teile
        .iter()
        .any(|t| t.lage == Lage::Randbeton && t.oben > -plate.finish + 1e-9));

    // Mengen: Plattenrand nur in Rohdeckendicke, der Wandfuß als eigene
    // Position mit dem Baustoff des Wandkerns. Die Summe bleibt gleich.
    let a = flaeche(&beton.polygon);
    assert!(a > 1e-4, "Randstreifen fehlt");
    let s = &b.walls[&wand.id];
    let liste = m[&wand.id].mengen(wand.id);
    let rand = liste.iter().find(|q| q.material == "Plattenrand").unwrap();
    let kern = liste
        .iter()
        .find(|q| q.edge_band && q.material == s.core_name())
        .unwrap();
    nahe(rand.volume, a * plate.slab);
    nahe(kern.volume, a * plate.finish);
    nahe(rand.mm, kern.mm);
    let rand_gesamt: f64 = liste
        .iter()
        .filter(|q| q.edge_band && (q.material == "Plattenrand" || q.material == s.core_name()))
        .map(|q| q.volume)
        .sum();
    nahe(rand_gesamt, a * plate.depth());
    // Die Wandkernmenge über OK FFB bleibt unverändert, der Fuß zählt dort nicht.
    let wandkern = liste.iter().find(|q| !q.edge_band && q.material == s.core_name()).unwrap();
    let ueber: f64 = teile.iter().filter(|t| t.lage == Lage::Kern).map(|t| t.volumen()).sum();
    nahe(wandkern.volume, ueber);
}

/// Zellen der Arbeitsansicht und des Drucks.
fn zellen(d: &Doc, b: &Book, a: Pt, e: Pt) -> [(Bild, Vec<Zelle>); 2] {
    let p = crate::schnitt::berechne(d, a, e);
    let (arbeit, _, _) = arbeitsansicht::working(d, b, &p, None, true, None);
    let arbeit_zellen = LETZTE.with(|l| l.borrow().clone());
    let (druck, _) = zeichne(d, b, &p, None);
    let druck_zellen = LETZTE.with(|l| l.borrow().clone());
    [(arbeit, arbeit_zellen), (druck, druck_zellen)]
}

fn ablegen(name: &str, b: &Bild, view: [f32; 4], scale: f32) {
    let Ok(dir) = std::env::var("BIM04_BILDER") else { return };
    let [x, y, w, h] = view;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{}" height="{}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="white"/>{}</svg>"#,
        w * scale,
        h * scale,
        b.svg_body()
    );
    std::fs::write(std::path::Path::new(&dir).join(format!("{name}.svg")), svg).unwrap();
}

#[test]
fn schnitt_ohne_betonsteg_unter_dem_wandkern() {
    let (d, b) = haus();
    let wand = westwand(&d, &b);
    let (a, e) = (Pt::new(-1.5, 0.3), Pt::new(2.5, 0.3));
    let [arbeit, druck] = zellen(&d, &b, a, e);
    ablegen("randfuss-arbeit", &arbeit.0, [395., 150., 90., 120.], 8.);
    ablegen("randfuss-druck", &druck.0, [395., 150., 90., 120.], 8.);
    for (_, z) in [&arbeit, &druck] {
        let eigen = || z.iter().filter(|q| q.wand == Some(wand.id));
        // Wandfuß: tiefste Unterkante der Wandzellen des Obergeschosses.
        let fuss = eigen().map(|q| q.u).fold(f32::MIN, f32::max);
        let kern_l = eigen()
            .filter(|q| q.art == Art::Kern(0))
            .map(|q| q.l)
            .fold(f32::MAX, f32::min);
        let innen = eigen().map(|q| q.r).fold(f32::MIN, f32::max);
        assert!(innen > kern_l + 1.);
        // Kein Beton der Decke unter der Wand ragt über OK Rohdecke in den
        // Bereich von Wandkern und Innenputz. Die Dachplatte bleibt außen vor.
        for q in z.iter().filter(|q| q.art == Art::Beton && q.u > fuss + EPS) {
            let quer = q.l < innen - EPS && q.r > kern_l + EPS;
            assert!(!quer || q.t >= fuss - EPS, "Betonsteg {q:?} über OK Rohdecke {fuss}");
        }
        // Der Wandfuß deckt Kern und Innenputz lückenlos bis auf die Rohdecke.
        let mut unten: Vec<_> = eigen()
            .filter(|q| (q.u - fuss).abs() < EPS && q.r > kern_l + EPS)
            .map(|q| (q.l, q.r))
            .collect();
        unten.sort_by(|p, q| p.0.total_cmp(&q.0));
        assert!((unten[0].0 - kern_l).abs() < EPS, "Fuß beginnt bei {}, Kern bei {kern_l}", unten[0].0);
        for w in unten.windows(2) {
            assert!(w[1].0 <= w[0].1 + EPS, "Lücke im Wandfuß {w:?}");
        }
        assert!((unten.last().unwrap().1 - innen).abs() < EPS);
        // Unter der Außenkante des Kerns liegt der Randbeton ab OK Rohdecke.
        assert!(z.iter().any(|q| q.art == Art::Beton
            && (q.t - fuss).abs() < EPS
            && (q.l - kern_l).abs() < EPS));
        // Der Wandkern läuft als ein Baustoff ohne Zwischenzelle aus Beton
        // durch: Am Kernrand reichen Wandzellen von der Wand bis zur Rohdecke.
        // Der Dachrand (BIM-21) über dem Wandkopf zählt hier nicht.
        let kopf = eigen().map(|q| q.t).fold(f32::MAX, f32::min);
        let spalte = streifen(z, kern_l + 0.01);
        assert!(spalte.iter().all(|q| q.art != Art::Beton || q.t >= fuss - EPS || q.u <= kopf + EPS));
    }
}

/// Zellen, die die senkrechte Linie bei x schneiden.
fn streifen(z: &[Zelle], x: f32) -> Vec<Zelle> {
    z.iter().filter(|q| q.l < x && x < q.r).copied().collect()
}
