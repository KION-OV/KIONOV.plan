//! BIM-04: Holzbalkendecke im Schnitt.
//!
//! Quer zu den Balken sind die Balken geschnitten, dazwischen liegt der
//! Einschub, darüber der Hohlraum. Längs zu den Balken ist das Gefach
//! geschnitten und der nächste Balken dahinter in Ansicht zu sehen.
//! Über einer Wand des Geschosses darunter reicht deren Schicht bis UK Balken
//! (Auflager), die Balkenlage liegt dort als Randbalken auf. Das entspricht
//! dem Randkörper vor der Plattenkante (`Lage::Randholz`).
use super::*;
use crate::platte::balken::Balkenlage;

/// Ab diesem Anteil quer zur Balkenrichtung gilt der Schnitt als Querschnitt.
const QUER: f64 = 0.17;
pub(super) const ANSICHT: u32 = 0xf3e2c3;

/// Schnittlinie mit den Aussparungen der geschnittenen Platte.
pub(super) struct Linie {
    pub a: Pt,
    pub b: Pt,
    pub loecher: Vec<Vec<Pt>>,
}

impl Linie {
    /// Schnitt durch die Geschossplatte `ix` mit Treppenloch und Lufträumen.
    pub(super) fn geschoss(house: &crate::gebaeude::House, book: &Book, ix: usize, p: &crate::schnitt::Profil) -> Self {
        Self { a: p.a, b: p.b, loecher: crate::platte::balken::im_geschoss(house, book, ix) }
    }

    /// Die Dachplatte ist keine Holzbalkendecke.
    pub(super) fn dach(p: &crate::schnitt::Profil) -> Self {
        Self { a: p.a, b: p.b, loecher: Vec::new() }
    }
}

/// Geschnittene Balken und Wechsel entlang der Schnittlinie, in Metern ab `a`.
pub(super) fn balken(h: &Balkenlage, outline: &[Pt], line: &Linie) -> Vec<(f64, f64)> {
    let half = h.breite * 0.5;
    let mut out = Vec::new();
    for &(p, q) in h.verlegen(outline, &line.loecher).alle() {
        let len = p.dist(q);
        if len <= 1e-9 {
            continue;
        }
        let d = (q - p) * len.recip();
        let s = Pt::new(-d.y, d.x) * half;
        let holz = [p - s, q - s, q + s, p + s];
        out.extend(crate::platte::strecken(&holz, line.a, line.b));
    }
    out
}

pub(super) fn laengs(h: &Balkenlage, a: Pt, b: Pt) -> bool {
    let len = a.dist(b).max(1e-9);
    let (_, n) = h.achsen();
    (((b.x - a.x) * n.x + (b.y - a.y) * n.y) / len).abs() < QUER
}

/// Rohdecke einer Holzbalkendecke über dem Abschnitt `[a, c]` der Schnittlinie.
pub(super) fn rohdecke(
    b: &mut Bild,
    z: &mut Zellen,
    v: &Page,
    p: &Plate,
    h: &Balkenlage,
    line: &Linie,
    (a, c): (f64, f64),
) {
    let [(_, unten, uk), (_, _, ok), (_, _, fuellung), (_, _, oben)] = h.hoehen(p.finish);
    let (y_unten, y_uk, y_ok, y_fuellung, y_oben) =
        (v.y(unten), v.y(uk), v.y(ok), v.y(fuellung), v.y(oben));
    // Auflager: Wände des Geschosses darunter enden an UK Rohdecke.
    let mut auflager: Vec<(f32, f32, Art, Option<u32>)> = z
        .liste
        .iter()
        .filter(|q| q.wand.is_some() && (q.t - y_unten).abs() < 0.1)
        .filter(|q| q.r > v.x(a) && q.l < v.x(c))
        .map(|q| (q.l.max(v.x(a)), q.r.min(v.x(c)), q.art, q.wand))
        .collect();
    auflager.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (l, r) = (v.x(a), v.x(c));
    // Untersicht und Auflager.
    let mut x = l;
    for &(x0, x1, art, wand) in &auflager {
        if x0 > x {
            z.add(b, x, x0, y_uk, y_unten, Art::Platte, None);
        }
        z.add(b, x0, x1, y_uk, y_unten, art, wand);
        x = x.max(x1);
    }
    if r > x {
        z.add(b, x, r, y_uk, y_unten, Art::Platte, None);
    }
    // Beplankung über die ganze Länge.
    z.add(b, l, r, y_oben, y_ok, Art::Holzwerkstoff, None);
    // Balkenlage: geschnittene Balken und Randbalken über dem Auflager sind Holz.
    let mut holz: Vec<(f32, f32)> = balken(h, &p.outline, line)
        .into_iter()
        .filter_map(|(t0, t1)| {
            let (x0, x1) = (v.x(t0.max(a)), v.x(t1.min(c)));
            (x1 > x0 + 0.01).then_some((x0, x1))
        })
        .chain(auflager.iter().map(|q| (q.0, q.1)))
        .collect();
    holz.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut x = l;
    let mut gefache = Vec::new();
    for (x0, x1) in holz {
        if x0 > x {
            gefache.push((x, x0));
        }
        if x1 > x0.max(x) {
            z.add(b, x0.max(x), x1, y_ok, y_uk, Art::Holz, None);
        }
        x = x.max(x1);
    }
    if r > x {
        gefache.push((x, r));
    }
    let ansicht = laengs(h, line.a, line.b);
    for (x0, x1) in gefache {
        if x1 - x0 < 0.01 {
            continue;
        }
        if h.fuellung > 1e-6 {
            z.add(b, x0, x1, y_fuellung, y_uk, Art::Daemmung, None);
        }
        // Längs: Der nächste Balken steht dahinter in Ansicht.
        if ansicht && y_fuellung - y_ok > 0.2 {
            b.rect(x0, y_ok, x1 - x0, y_fuellung - y_ok, ANSICHT, FINE, 0.35);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Mit `BIM04_BILDER=<Ordner>` entstehen SVG-Bilder für den Bericht.
    use super::super::zellen::{Art, Zelle, LETZTE};
    use super::*;

    const EPS: f32 = 0.05;

    /// Beispielhaus mit Obergeschoss, dessen Decke eine Holzbalkendecke ist.
    fn haus() -> (Doc, Book, Balkenlage) {
        haus_mit(None)
    }

    fn haus_mit(treppe: Option<crate::treppe::Stair>) -> (Doc, Book, Balkenlage) {
        let d = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        h.stairs.extend(treppe);
        let holz = Balkenlage::default();
        h.levels[1].plate.holzbalken(Some(holz));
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
        (d, b, holz)
    }

    fn zellen(d: &Doc, b: &Book, a: Pt, e: Pt) -> [(Bild, Vec<Zelle>); 2] {
        let p = crate::schnitt::berechne(d, a, e);
        let (arbeit, _, _) = arbeitsansicht::working(d, b, &p, None, true, None);
        let arbeit_zellen = LETZTE.with(|l| l.borrow().clone());
        let (druck, _) = zeichne(d, b, &p, None);
        let druck_zellen = LETZTE.with(|l| l.borrow().clone());
        [(arbeit, arbeit_zellen), (druck, druck_zellen)]
    }

    /// Ausschnitt um die Holzbalkendecke, rund 3,6 × 1,8 m ab Anfang der Beplankung.
    fn ablegen(name: &str, b: &Bild, z: &[Zelle], holz: &Balkenlage) {
        let Ok(dir) = std::env::var("BIM04_BILDER") else { return };
        let k = massstab(z, holz);
        let q = z.iter().find(|q| q.art == Art::Holzwerkstoff).unwrap();
        let (x, y, w, h) = (q.l - 0.6 * k, q.t - 0.8 * k, 3.6 * k, 1.8 * k);
        let s = 1200. / w;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{}" height="{}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="white"/>{}</svg>"#,
            w * s,
            h * s,
            b.svg_body()
        );
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.svg")), svg).unwrap();
    }

    /// Maßstab aus der Beplankung: Zeichnungseinheiten je Meter.
    fn massstab(z: &[Zelle], holz: &Balkenlage) -> f32 {
        let q = z.iter().find(|q| q.art == Art::Holzwerkstoff).expect("Beplankung fehlt");
        (q.u - q.t) / holz.beplankung as f32
    }

    #[test]
    fn quer_zu_den_balken_sind_sie_geschnitten_und_liegen_auf_der_wand_auf() {
        let (d, b, holz) = haus();
        // Senkrecht zur Nordwand, die Balken laufen in x.
        let [arbeit, druck] = zellen(&d, &b, Pt::new(2.0, -1.5), Pt::new(2.0, 2.9));
        ablegen("holzdecke-quer-arbeit", &arbeit.0, &arbeit.1, &holz);
        ablegen("holzdecke-quer-druck", &druck.0, &druck.1, &holz);
        for (_, z) in [&arbeit, &druck] {
            let k = massstab(z, &holz);
            let breite = holz.breite as f32 * k;
            let hoehe = holz.hoehe as f32 * k;
            let einzeln: Vec<_> = z
                .iter()
                .filter(|q| q.art == Art::Holz && ((q.r - q.l) - breite).abs() < EPS * k)
                .collect();
            // Balken bei y = 0,625, 1,25, 1,875 und 2,5 m.
            assert_eq!(einzeln.len(), 4, "geschnittene Balken: {einzeln:?}");
            let (bt, bu) = (einzeln[0].t, einzeln[0].u);
            for q in &einzeln {
                assert!(((q.u - q.t) - hoehe).abs() < EPS, "Balkenhöhe {q:?}");
                assert!((q.t - bt).abs() < EPS && (q.u - bu).abs() < EPS);
            }
            for w in einzeln.windows(2) {
                let e = (w[1].l + w[1].r - w[0].l - w[0].r) * 0.5;
                assert!((e - holz.abstand as f32 * k).abs() < EPS * k, "Achsabstand {e}");
            }
            // Einschub liegt zwischen den Balken auf UK Balken.
            let fuellung = holz.fuellung as f32 * k;
            assert!(z.iter().any(|q| q.art == Art::Daemmung
                && (q.u - bu).abs() < EPS
                && ((q.u - q.t) - fuellung).abs() < EPS));
            // Beplankung direkt über den Balken, Untersicht darunter.
            assert!(z.iter().any(|q| q.art == Art::Holzwerkstoff && (q.u - bt).abs() < EPS));
            assert!(z.iter().any(|q| q.art == Art::Platte && (q.t - bu).abs() < EPS));
            // Auflager: Die Nordwand des Erdgeschosses reicht bis UK Balken,
            // darüber liegt der Randbalken aus Holz.
            assert!(z.iter().any(|q| q.wand.is_some() && (q.t - bu).abs() < EPS), "kein Auflager");
            assert!(z.iter().any(|q| q.art == Art::Holz && (q.r - q.l) > breite * 1.5 && (q.u - bu).abs() < EPS));
            // Kein Beton in der Höhe der Balkenlage.
            assert!(!z.iter().any(|q| q.art == Art::Beton && q.t < bu - EPS && q.u > bt + EPS));
        }
    }

    #[test]
    fn laengs_zu_den_balken_ist_das_gefach_geschnitten() {
        let (d, b, holz) = haus();
        // Parallel zur Balkenrichtung mitten im Gefach zwischen 0,625 und 1,25 m.
        let [arbeit, druck] = zellen(&d, &b, Pt::new(-1.5, 0.94), Pt::new(2.5, 0.94));
        ablegen("holzdecke-laengs-druck", &druck.0, &druck.1, &holz);
        for (_, z) in [&arbeit, &druck] {
            let k = massstab(z, &holz);
            let breite = holz.breite as f32 * k;
            assert!(!z.iter().any(|q| q.art == Art::Holz && ((q.r - q.l) - breite).abs() < EPS * k));
            // Einschub über die ganze Gefachlänge.
            assert!(z.iter().any(|q| q.art == Art::Daemmung && (q.r - q.l) > 2.0 * k));
        }
    }

    #[test]
    fn laengs_durch_das_treppenloch_sind_die_wechsel_geschnitten() {
        let treppe = crate::treppe::Stair::sample();
        let (lo, hi) = treppe.hole();
        let (d, b, holz) = haus_mit(Some(treppe));
        // Mitten in einem Gefach, das am Treppenloch unterbrochen ist.
        let y = 7.5 * holz.abstand;
        assert!(lo.y < y && y < hi.y, "Schnitt liegt im Treppenloch {lo:?}–{hi:?}");
        let [arbeit, druck] = zellen(&d, &b, Pt::new(lo.x - 1.2, y), Pt::new(12.8, y));
        ablegen("holzdecke-wechsel-druck", &druck.0, &druck.1, &holz);
        for (_, z) in [&arbeit, &druck] {
            let k = massstab(z, &holz);
            let breite = holz.breite as f32 * k;
            let mut wechsel: Vec<_> = z
                .iter()
                .filter(|q| q.art == Art::Holz && ((q.r - q.l) - breite).abs() < EPS * k)
                .collect();
            wechsel.sort_by(|p, q| p.l.total_cmp(&q.l));
            // Je ein Wechsel außen an beiden Lochkanten, dazwischen kein Holz.
            assert_eq!(wechsel.len(), 2, "Wechsel: {wechsel:?}");
            let abstand = (wechsel[1].l + wechsel[1].r - wechsel[0].l - wechsel[0].r) * 0.5;
            let soll = (hi.x - lo.x + holz.breite) as f32 * k;
            assert!((abstand - soll).abs() < EPS * k, "Wechselabstand {abstand} statt {soll}");
            assert!(!z.iter().any(|q| matches!(q.art, Art::Holz | Art::Holzwerkstoff | Art::Daemmung)
                && q.l > wechsel[0].r + EPS
                && q.r < wechsel[1].l - EPS));
            // Der Wechsel trägt die volle Balkenhöhe.
            for q in &wechsel {
                assert!(((q.u - q.t) - holz.hoehe as f32 * k).abs() < EPS);
            }
        }
    }
}
