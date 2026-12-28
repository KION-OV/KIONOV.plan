//! BIM-17: Innenausbau im Gebäudeschnitt als Schichtzellen. Fußbodenaufbau
//! und Wandbekleidung ersetzen im Raum die schematische Fußbodenzone der
//! Geschossplatte. Rohdecke, Wandfuß und Randbeton bleiben unberührt.
//! Linien entstehen wie bei Wand und Decke erst in `Zellen::kanten`.
use super::zellen::{Art as Zart, Zellen};
use super::*;
use crate::ausbau::{geometrie, Art, Stoff};

pub(crate) fn zellart(s: Stoff) -> Option<Zart> {
    Some(match s {
        Stoff::Belag => Zart::Belag(0xc19460),
        Stoff::Estrich => Zart::Estrich,
        Stoff::Trittschall => Zart::Trittschall,
        Stoff::Schuettung => Zart::Schuettung,
        Stoff::Daemmung => Zart::Daemmung,
        Stoff::Putz => Zart::Putz,
        Stoff::Platte => Zart::Platte,
        Stoff::Hohlraum => return None,
    })
}

/// Schematische Fußbodenzone der Platte zwischen `l` und `r` entfernen.
fn raeumen(b: &mut Bild, z: &mut Zellen, l: f32, r: f32, oben: f32, unten: f32) {
    let mut rest = Vec::new();
    z.liste.retain(|c| {
        let boden = matches!(c.art, Zart::Belag(_) | Zart::Estrich | Zart::Trittschall);
        let drin = c.wand.is_none() && boden && c.t >= oben - 0.05 && c.u <= unten + 0.05;
        if !drin || c.r <= l + 0.005 || c.l >= r - 0.005 {
            return true;
        }
        for (a, e) in [(c.l, l), (r, c.r)] {
            if e - a > 0.01 {
                rest.push(super::zellen::Zelle { l: a, r: e, ..*c });
            }
        }
        false
    });
    z.liste.extend(rest);
    if unten - oben > 0.01 && r - l > 0.01 {
        b.rect(l, oben, r - l, unten - oben, WHITE, NONE, 0.);
    }
}

pub(super) fn draw(b: &mut Bild, z: &mut Zellen, v: &Page, doc: &Doc, book: &Book, ix: usize, a: Pt, e: Pt) {
    if book.ausbau.auf_ebene(ix).next().is_none() {
        return;
    }
    let lagen = crate::ausbau::ansicht::ebene(doc, book, ix);
    let ok: Vec<_> = lagen.iter().filter_map(|(_, r)| r.as_ref().ok()).collect();
    // BIM-41: Sockel und Bekleidung mit eigener Höhe stehen auf dem fertigen
    // Fußboden und lassen seine Schichten stehen.
    let am_rohbau = |l: &geometrie::Lage| l.teile.first().is_some_and(|t| t.unten < l.hoehen.rohdecke + 1e-6);
    for l in ok.iter().filter(|l| l.art != Art::Decke && am_rohbau(l)) {
        let h = l.hoehen;
        let (oben, unten) = (v.y(0.), v.y(h.rohdecke - h.ffb));
        for (s0, s1) in geometrie::strecken(&l.umriss, a, e) {
            raeumen(b, z, v.x(s0), v.x(s1), oben, unten);
        }
    }
    for l in &ok {
        let h = l.hoehen;
        let mut zelle = |b: &mut Bild, k: &geometrie::Koerper, art| {
            for (s0, s1) in geometrie::strecken(&k.flaeche, a, e) {
                z.add(b, v.x(s0), v.x(s1), v.y(k.oben - h.ffb), v.y(k.unten - h.ffb), art, None);
            }
        };
        for t in &l.teile {
            let Some(art) = zellart(t.stoff) else { continue };
            // Vor Fenstern bleibt die Wandbekleidung zwischen Brüstung und Sturz offen.
            for k in l.scheiben(t) {
                zelle(b, &k, art);
            }
        }
        for lb in &l.laibungen {
            let Some(art) = zellart(lb.stoff) else { continue };
            for k in &lb.koerper {
                zelle(b, k, art);
            }
        }
        // BIM-41: Fugen des Rasters in der Deckschicht.
        if let (Some(f), Some(t)) = (&l.felder, l.teile.iter().rev().find(|t| !t.stoff.hohl())) {
            let len = a.dist(e).max(1e-9);
            let u = (e - a) * (1. / len);
            let quer = |p: Pt| (p.x - a.x) * u.y - (p.y - a.y) * u.x;
            for (p, q) in &f.fugen {
                let (dp, dq) = (quer(*p), quer(*q));
                if dp * dq >= 0. {
                    continue;
                }
                let s = *p + (*q - *p) * (dp / (dp - dq));
                let x = (s.x - a.x) * u.x + (s.y - a.y) * u.y;
                if (0.0..=len).contains(&x) {
                    b.line([v.x(x), v.y(t.oben - h.ffb)], [v.x(x), v.y(t.unten - h.ffb)], 0.6, INK);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::zellen::{Zelle, LETZTE};
    use super::*;
    use crate::ausbau::{Auftrag, Ort};

    /// Haus am Hof mit kopiertem Obergeschoss wie in BIM-21.
    fn haus() -> (Doc, Book) {
        let d = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        (d, Book { house: Some(h), ..Default::default() })
    }

    fn anlegen(d: &Doc, b: &mut Book, ebene: usize, typ: &str, punkt: Pt) {
        let (neu, _) = Auftrag::Anlegen { ebene, typ: typ.into(), ort: Ort::Raum { punkt }, waende: vec![] }
            .anwenden(d, b)
            .unwrap();
        b.ausbau = neu;
    }

    fn zellen(d: &Doc, b: &Book, a: Pt, e: Pt) -> (Bild, Vec<Zelle>) {
        let p = crate::schnitt::berechne(d, a, e);
        let (bild, _) = zeichne(d, b, &p, None);
        if let Ok(dir) = std::env::var("BIM17_BILDER") {
            let svg = |name: &str, [x, y, w, h]: [f32; 4], s: f32| {
                let body = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{}" height="{}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="white"/>{}</svg>"#,
                    w * s,
                    h * s,
                    bild.svg_body()
                );
                std::fs::write(std::path::Path::new(&dir).join(name), body).unwrap();
            };
            svg("schnitt.svg", [0., 0., 1000., 520.], 1.6);
            ERSTER.with(|n| {
                let [x, y] = n.get();
                svg("schnitt-detail.svg", [x - 40., y - 70., 120., 150.], 7.);
            });
        }
        (bild, LETZTE.with(|l| l.borrow().clone()))
    }

    thread_local!(static ERSTER: std::cell::Cell<[f32; 2]> = const { std::cell::Cell::new([0., 0.]) });

    fn ohne_ueberlappung(z: &[Zelle]) {
        for (i, p) in z.iter().enumerate() {
            for q in &z[i + 1..] {
                let w = p.r.min(q.r) - p.l.max(q.l);
                let h = p.u.min(q.u) - p.t.max(q.t);
                assert!(w <= 0.02 || h <= 0.02, "Überlappung {p:?} / {q:?}");
            }
        }
    }

    /// Fußbodenaufbau, Vorsatzschale und abgehängte Decke im Obergeschoss
    /// eines Raums, Schnitt quer durch den Raum.
    #[test]
    fn innenausbau_im_schnitt() {
        let (d, mut b) = haus();
        let og = b.house.as_ref().unwrap().doc(&d, 1).clone();
        let raum = crate::raeume::erkennen(&og)
            .into_iter()
            .filter(|r| r.innen)
            .max_by(|p, q| p.flaeche.total_cmp(&q.flaeche))
            .unwrap();
        let m = raum.mitte;
        anlegen(&d, &mut b, 1, "FB-04", m);
        anlegen(&d, &mut b, 1, "WB-02", m);
        anlegen(&d, &mut b, 1, "DB-02", m);
        let r = crate::ausbau::geometrie::raum(&og, m).unwrap();
        // Schnitt waagrecht durch die Raummitte über die ganze Breite.
        let xs = r.kontur.iter().map(|p| p.x);
        let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
        let (a, e) = (Pt::new(x0 - 1.5, m.y), Pt::new(x1 + 1.5, m.y));
        let (bild, z) = zellen(&d, &b, a, e);
        ohne_ueberlappung(&z);
        let k = bild.units_per_mm * 1000.;
        // Vorsatzschale: Dämmung 50 mm und Platte 25 mm, stehend über die Geschosshöhe.
        // Vor einem Fenster bleibt die Bekleidung zwischen Brüstung und Sturz
        // offen. Eine Wandseite kann daher aus mehreren Zellen bestehen.
        let mut platten: Vec<_> = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t > 30.).collect();
        platten.sort_by(|p, q| p.l.total_cmp(&q.l));
        platten.dedup_by(|p, q| (p.l - q.l).abs() < 0.02 && (p.r - q.r).abs() < 0.02);
        assert_eq!(platten.len(), 2, "Platte links und rechts: {platten:?}");
        for p in &platten {
            assert!(((p.r - p.l) / k - 0.025).abs() < 2e-3, "Plattendicke {}", (p.r - p.l) / k);
        }
        // Fußbodenaufbau FB-04: vier Schichten, 155 mm auf der Rohdecke, endet an der Platte.
        let belag: Vec<_> = z.iter().filter(|q| q.art == Zart::Belag(0xc19460)).collect();
        assert_eq!(belag.len(), 1);
        let fb = belag[0];
        let links = platten.iter().map(|p| p.r).fold(f32::MAX, f32::min);
        let rechts = platten.iter().map(|p| p.l).fold(f32::MIN, f32::max);
        assert!((fb.l - links).abs() < 0.02 && (fb.r - rechts).abs() < 0.02, "Belag {fb:?}, Platten {links} {rechts}");
        let stapel: Vec<_> = z.iter().filter(|q| q.wand.is_none() && (q.l - fb.l).abs() < 0.02 && (q.r - fb.r).abs() < 0.02 && q.u - q.t < 15. && q.t >= fb.t - 0.02).collect();
        let unten = stapel.iter().map(|q| q.u).fold(f32::MIN, f32::max);
        let oben = stapel.iter().map(|q| q.t).fold(f32::MAX, f32::min);
        assert!(((unten - oben) / k - 0.155).abs() < 2e-3, "Aufbau {} m", (unten - oben) / k);
        // Unter dem Aufbau liegt die Rohdecke, keine schematische Zone mehr.
        assert!(z.iter().any(|q| q.art == Zart::Beton && (q.t - unten).abs() < 0.02 && q.l <= fb.l && q.r >= fb.r));
        assert!(!z.iter().any(|q| q.art == Zart::Belag(0xd7b485) && q.l < fb.r - 0.05 && q.r > fb.l + 0.05 && q.u > oben && q.t < unten));
        // Abgehängte Decke 200 + 12,5 mm unter der Rohdecke des Dachs bzw. darüber.
        // Kurze liegende Platten sind Sturz und Brüstung der Fensterlaibung.
        let decke: Vec<_> = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t < 5. && q.r - q.l > 0.5 * k).collect();
        assert_eq!(decke.len(), 1, "{decke:?}");
        let laibung = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t < 5. && q.r - q.l < 0.3 * k).count();
        assert!(laibung % 2 == 0, "Sturz und Brüstung paarweise: {laibung}");
        let roh = z
            .iter()
            .filter(|q| q.art == Zart::Beton && q.u <= decke[0].t && q.l <= decke[0].l + 0.02 && q.r >= decke[0].r - 0.02)
            .map(|q| q.u)
            .fold(f32::MIN, f32::max);
        assert!(((decke[0].t - roh) / k - 0.2).abs() < 2e-3, "Abhängung {}", (decke[0].t - roh) / k);
        ERSTER.with(|n| n.set([links, fb.t]));
        let _ = zellen(&d, &b, a, e);
    }

    /// Eingeschossiges Haus am Hof: Aufbau auf der Bodenplatte, Bekleidung
    /// und abgehängte Decke unter der obersten Rohdecke.
    #[test]
    fn innenausbau_im_schnitt_eingeschossig() {
        let d = crate::beispiel::haus();
        let h = crate::gebaeude::House::new(&d).unwrap();
        assert_eq!(h.levels.len(), 1);
        let mut b = Book { house: Some(h), ..Default::default() };
        let eg = b.house.as_ref().unwrap().doc(&d, 0).clone();
        let raum = crate::raeume::erkennen(&eg)
            .into_iter()
            .filter(|r| r.innen)
            .max_by(|p, q| p.flaeche.total_cmp(&q.flaeche))
            .unwrap();
        let m = raum.mitte;
        anlegen(&d, &mut b, 0, "FB-01", m);
        anlegen(&d, &mut b, 0, "WB-02", m);
        anlegen(&d, &mut b, 0, "DB-02", m);
        let hh = crate::ausbau::geometrie::hoehen(&d, &b, 0);
        let r = crate::ausbau::geometrie::raum(&eg, m).unwrap();
        let xs = r.kontur.iter().map(|p| p.x);
        let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
        let (a, e) = (Pt::new(x0 - 1.5, m.y), Pt::new(x1 + 1.5, m.y));
        let (bild, z) = zellen(&d, &b, a, e);
        ohne_ueberlappung(&z);
        let k = bild.units_per_mm * 1000.;
        // FB-01 mit drei Schichten, 110 mm, Oberkante FFB.
        let belag: Vec<_> = z.iter().filter(|q| q.art == Zart::Belag(0xc19460)).collect();
        assert_eq!(belag.len(), 1, "{belag:?}");
        let fb = belag[0];
        let estrich = z.iter().filter(|q| q.art == Zart::Estrich && q.wand.is_none() && (q.l - fb.l).abs() < 0.02).count();
        assert_eq!(estrich, 1);
        // Vorsatzschale links und rechts über die Geschosshöhe.
        let mut platten: Vec<_> = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t > 30.).collect();
        platten.sort_by(|p, q| p.l.total_cmp(&q.l));
        platten.dedup_by(|p, q| (p.l - q.l).abs() < 0.02 && (p.r - q.r).abs() < 0.02);
        assert_eq!(platten.len(), 2, "{platten:?}");
        // Abgehängte Decke: lichte Höhe bis UK Gipskarton.
        // Kurze liegende Platten sind Sturz und Brüstung der Fensterlaibung.
        let decke: Vec<_> = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t < 5. && q.r - q.l > 0.5 * k).collect();
        assert_eq!(decke.len(), 1, "{decke:?}");
        let laibung = z.iter().filter(|q| q.art == Zart::Platte && q.u - q.t < 5. && q.r - q.l < 0.3 * k).count();
        assert!(laibung % 2 == 0, "Sturz und Brüstung paarweise: {laibung}");
        let frei = (fb.t - decke[0].u) / k;
        let soll = hh.decke - hh.ffb - 0.2125;
        assert!((frei as f64 - soll).abs() < 3e-3, "lichte Höhe {frei} statt {soll}");
        // Darüber liegt eine Rohdecke oder das Dach, nicht der leere Himmel.
        assert!(
            z.iter().any(|q| q.art != Zart::Platte && q.u <= decke[0].t + 0.02 && q.u >= decke[0].t - 0.2 * k && q.l <= decke[0].l + 0.02 && q.r >= decke[0].r - 0.02),
            "Über der Abhängung fehlt die Rohdecke"
        );
    }
}
