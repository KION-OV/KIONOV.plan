//! BIM-21: Dächer aus BIM-13 im Gebäudeschnitt.
//!
//! Jede Dachfläche liegt als geneigter Dachkörper im Projekt. Der Schnitt
//! zerlegt ihn nach dem Schichtaufbau des Dachtyps in geneigte Zellen. Damit
//! gelten für Dach, Wand und Decke dieselben Linienregeln: kräftige
//! Schnittkante gegen Luft, dünne Schichtgrenzen, gleiche Dämmung ohne Fuge.
//! Traufe, Ortgang und Dachrand enden lotrecht wie der Dachkörper im Modell.
use super::zellen::{Art, Zellen};
use super::*;
use crate::baukoerper::dach::{daecher, tonne, Dachtyp};

/// Geschnittene Dachfläche in Modellkoordinaten entlang der Schnittlinie.
pub(super) struct Spur {
    pub x0: f64,
    pub x1: f64,
    /// Oberkante Dachhaut an `x0` und `x1`.
    pub z0: f64,
    pub z1: f64,
    /// Senkrechte Dicke des Dachkörpers an `x0` und `x1`. Nur am Tonnendach
    /// ist sie an beiden Enden verschieden.
    pub dicke: [f64; 2],
    pub typ: &'static Dachtyp,
    /// BIM-25: Eine Gefälledämmung ersetzt diese Fläche im Bild.
    pub keil: bool,
}
impl Spur {
    fn anteil(&self, x: f64) -> f64 {
        if self.x1 - self.x0 > 1e-9 { (x - self.x0) / (self.x1 - self.x0) } else { 0. }
    }
    pub fn oben(&self, x: f64) -> f64 {
        self.z0 + (self.z1 - self.z0) * self.anteil(x)
    }
    fn dicke(&self, x: f64) -> f64 {
        self.dicke[0] + (self.dicke[1] - self.dicke[0]) * self.anteil(x)
    }
    /// Unterseite des Dachkörpers an der Stelle `x`.
    pub fn unterseite(&self, x: f64) -> f64 {
        self.oben(x) - self.dicke(x)
    }
    /// Dieselbe Fläche wie ein allgemeiner Körperschnitt.
    pub fn gleich(&self, s: &crate::baukoerper::Span) -> bool {
        s.kind == crate::baukoerper::Kind::Roof
            && (s.x0 - self.x0).abs() < 1e-6
            && (s.x1 - self.x1).abs() < 1e-6
            && (s.z0 - self.z0).abs() < 1e-6
            && (s.z1 - self.z1).abs() < 1e-6
    }
}

pub(super) fn spuren(book: &Book, a: Pt, e: Pt) -> Vec<Spur> {
    let mut out = Vec::new();
    let keile = crate::flachdach::ersetzte(book); // BIM-25
    for d in daecher(book) {
        let typ = d.dachtyp();
        for id in &d.flaechen {
            let Some(v) = book.volumes.bodies.iter().find(|v| &v.id == id) else { continue };
            let keil = keile.contains(&id.as_str());
            if let Some(bogen) = tonne::schnitt(book, v, a, e) {
                // BIM-36: das ganze Tonnendach in feinen Sehnen.
                out.extend(bogen.into_iter().map(|s| Spur {
                    x0: s.x[0],
                    x1: s.x[1],
                    z0: s.oben[0],
                    z1: s.oben[1],
                    dicke: [s.oben[0] - s.unten[0], s.oben[1] - s.unten[1]],
                    typ,
                    keil,
                }));
                continue;
            }
            for s in v.sections(v.z(book), a, e) {
                if s.kind != crate::baukoerper::Kind::Roof || s.x1 - s.x0 < 1e-4 {
                    continue;
                }
                let dicke = [s.z0 - s.underside(s.z0); 2];
                out.push(Spur { x0: s.x0, x1: s.x1, z0: s.z0, z1: s.z1, dicke, typ, keil });
            }
        }
    }
    out
}

/// Unterseite des Dachs an der Stelle `x`, falls eine Dachfläche darüber liegt.
pub(super) fn unterseite(spuren: &[Spur], x: f64) -> Option<f64> {
    spuren
        .iter()
        .filter(|s| s.x0 - 1e-6 <= x && x <= s.x1 + 1e-6)
        .map(|s| s.unterseite(x))
        .reduce(f64::min)
}

/// Baustoffklasse einer Dachschicht nach ihrem Namen im Dachtyp.
pub(super) fn art(name: &str) -> Art {
    let n = name.to_lowercase();
    if n.contains("abdichtung") || n.contains("dampfsperre") || n.contains("trennlage") {
        Art::Abdichtung
    } else if n.contains("holzfaser") {
        Art::Holzfaser
    } else if n.contains("dämmung") || n.contains("mineralwolle") {
        Art::Daemmung
    } else if n.contains("beton") {
        Art::Beton
    } else if n.contains("brettsperrholz") {
        Art::Kern(2)
    } else if n.contains("schalung") {
        Art::Kern(4)
    } else if n.contains("gipskarton") {
        Art::Platte
    } else if n.contains("lattung") || n.contains("lüftung") || n.contains("drän") {
        Art::Luft
    } else {
        // Ziegel, Blech, Kies, Substrat.
        Art::Deckung
    }
}

/// Schichten der Dachfläche als geneigte Zellen. Die Schichtdicken teilen
/// die senkrechte Dicke des Dachkörpers im Verhältnis des Dachtyps.
/// Das Dach hat Vorrang: Wand, Dachrand und Dachplatte enden an seiner
/// Unterseite. BIM-13 misst die Traufhöhe an der Dachhaut in der
/// Wandflucht, darunter liegt die ganze Dachdicke.
pub(super) fn zeichnen(b: &mut Bild, z: &mut Zellen, v: &Page, spuren: &[Spur]) {
    let umrisse: Vec<_> = spuren
        .iter()
        .filter(|s| !s.keil)
        .map(|s| {
            (
                [v.x(s.x0), v.x(s.x1)],
                [v.y(s.z0), v.y(s.z1)],
                [v.y(s.unterseite(s.x0)), v.y(s.unterseite(s.x1))],
            )
        })
        .collect();
    z.ausschneiden(&umrisse);
    for s in spuren.iter().filter(|s| !s.keil) {
        let summe: f64 = s.typ.schichten.iter().map(|q| q.1).sum::<f64>().max(1e-6);
        let mut tiefe = 0.;
        for &(name, mm) in s.typ.schichten {
            let d = mm / summe;
            let y = |x: f64, t: f64| v.y(s.oben(x) - s.dicke(x) * t);
            z.schraeg(
                b,
                v.x(s.x0),
                v.x(s.x1),
                [y(s.x0, tiefe), y(s.x1, tiefe)],
                [y(s.x0, tiefe + d), y(s.x1, tiefe + d)],
                art(name),
                None,
            );
            tiefe += d;
        }
    }
}

/// Wände, die BIM-10 bis an eine Dachfläche führt, laufen über ihre
/// Geschosshöhe hinaus bis an die Dachunterseite. Jede Wandschicht wird
/// mit geneigtem Kopf verlängert. Unter der Dachplatte beginnt die
/// Verlängerung über OK Dachplatte.
pub(super) fn wandkoepfe(
    b: &mut Bild,
    z: &mut Zellen,
    v: &Page,
    spuren: &[Spur],
    book: &Book,
    kopf: f32,
    platte: &[(f32, f32, f32)],
) {
    let modell = |xp: f32| v.left + ((xp - 500.) / v.k) as f64;
    let koepfe: Vec<_> = z
        .liste
        .iter()
        .filter(|c| (c.t - kopf).abs() < 0.05 && !c.schraeg())
        .filter_map(|c| {
            let gap = book.volumes.forms.0.get(&c.wand?)?.head.as_ref()?.gap;
            Some((*c, gap))
        })
        .collect();
    for (c, gap) in koepfe {
        // An der Plattenkante teilen: innen beginnt der Kopf über der
        // Dachplatte, außen direkt auf der Wandkrone.
        let mut xs = vec![c.l, c.r];
        for &(a, e, _) in platte {
            xs.extend([a, e].into_iter().filter(|&x| x > c.l + 0.01 && x < c.r - 0.01));
        }
        xs.sort_by(f32::total_cmp);
        for w in xs.windows(2) {
            let (pl, pr) = (w[0], w[1]);
            let m = (pl + pr) * 0.5;
            let (Some(ul), Some(ur)) = (unterseite(spuren, modell(pl)), unterseite(spuren, modell(pr))) else { continue };
            let start = platte.iter().find(|q| q.0 <= m && m <= q.1).map_or(c.t, |q| q.2);
            let oben = [v.y(ul - gap), v.y(ur - gap)];
            if oben[0] >= start - 0.01 && oben[1] >= start - 0.01 {
                continue;
            }
            z.schraeg(b, pl, pr, oben, [start, start], c.art, c.wand);
        }
    }
}

/// Außenwände, die das Dach bis an seine Unterseite führt (BIM-13). Die
/// Schichten stammen aus dem Wandmodell und laufen ohne Fuge weiter.
pub(super) fn dachwaende(b: &mut Bild, z: &mut Zellen, v: &Page, doc: &Doc, book: &Book, a: Pt, e: Pt) {
    use crate::baukoerper::dach::wand;
    use crate::schichten::Lage;
    // BIM-36: Glas zwischen den Sheds.
    for d in daecher(book) {
        let hoehe = wand::hoehe_von(book, wand::ebene_von(book, d).unwrap_or(0));
        for g in d.glasbaender() {
            for (x0, x1, unten, o0, o1) in wand::schnitt(&g.kopf, a, e) {
                let (l, r, u) = (v.x(x0), v.x(x1), v.y(hoehe + unten));
                b.poly(&[[l, v.y(hoehe + o0)], [r, v.y(hoehe + o1)], [r, u], [l, u]], 0xa9cfdb, INK, 0.7);
            }
        }
    }
    for k in wand::koepfe(doc, book) {
        let level = book.house.as_ref().map_or(doc, |h| h.doc(doc, k.ix));
        let Some(w) = level.items.iter().find(|w| w.id == k.wand) else { continue };
        let s = book.walls.get(&w.id).cloned().unwrap_or_else(|| Spec::for_wall(w.thick as f32 * 1000.));
        let hoehe = wand::hoehe_von(book, k.ix);
        // Dünne Wände zeichnet der Schnitt ohne Schichten.
        let schichten = w.thick >= 0.165;
        for t in if schichten { &k.teile } else { &k.huelle } {
            let art = match t.lage {
                Lage::Aussen | Lage::Innen => Art::Putz,
                Lage::Daemmung => Art::daemmung(&s),
                _ => Art::kern(&s),
            };
            for (x0, x1, unten, o0, o1) in wand::schnitt(t, a, e) {
                let u = v.y(hoehe + unten);
                z.schraeg(b, v.x(x0), v.x(x1), [v.y(hoehe + o0), v.y(hoehe + o1)], [u, u], art, Some(w.id));
            }
        }
        // Rahmen und Glas der Fenster im Giebel.
        for (t, glas) in k.fenster.iter().flat_map(|f| &f.teile) {
            for (x0, x1, unten, o0, o1) in wand::schnitt(t, a, e) {
                let (l, r, u) = (v.x(x0), v.x(x1), v.y(hoehe + unten));
                let q = [[l, v.y(hoehe + o0)], [r, v.y(hoehe + o1)], [r, u], [l, u]];
                b.poly(&q, if *glas { 0xa9cfdb } else { WHITE }, INK, 0.7);
            }
        }
    }
}
