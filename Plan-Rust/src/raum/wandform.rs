//! BIM-46 · Gebogene und geneigte Wände in 3D.
//!
//! Die Schichten stammen aus `schichtung` und füllen denselben Körper, den die
//! Mengen messen. Lotrechte Teile bleiben Bauteile mit Kennung. Geneigte Teile
//! liegen als freie Dreiecke in der Szene, denn ein Bauteil der Szene steht
//! immer senkrecht. Ihre Auswahl läuft deshalb über den Sehstrahl.
use super::*;
use crate::baukoerper::wandform::{
    schichtung::{am_rand, an_geneigter, gestossen, Einbaubezug, Quader, Schichtung, BILD},
    Point, Wall,
};
use crate::detail::Book;
use crate::schichten::Lage;

const GLAS: Rgb = [110, 166, 194];

fn eckpunkt((p, z): Point, origin: Pt) -> V {
    V::from(p - origin).z(z as f32)
}
fn frei(sc: &mut Scene, dreiecke: &[[Point; 3]], origin: Pt, farbe: Rgb) {
    sc.volumes.extend(dreiecke.iter().map(|t| (t.map(|p| eckpunkt(p, origin)), farbe)));
}

/// Zeichnet eine Wand mit Bogen, Neigung, Enddicke oder schräger Laibung, seit
/// BIM-48 auch eine gerade Wand, deren Stirn an einer geneigten Wand anliegt.
/// `false` bei jeder anderen Wand, dann gilt der bisherige Weg.
pub(super) fn zeichnen(
    sc: &mut Scene,
    w: &Item,
    holes: &[&Item],
    schichten: &crate::schichten::Wand,
    origin: Pt,
    selected: Option<u32>,
) -> bool {
    let Some(g) = schichten.gestalt.as_deref().filter(|g| g.verformt()) else { return false };
    let form = &g.form;
    // Farben, Rahmen und Beschläge entstehen wie an der geraden Wand.
    let mut roh = Scene::default();
    super::wall(&mut roh, w, holes, origin, selected, schichten);
    if roh.plans.is_empty() {
        return false;
    }
    let geneigt = form.profile.lean != 0. || g.gang != [0.; 2];
    grundflaeche(sc, form, origin);
    let s = g.schichtung(&schichten.teile);
    let anfang = sc.volumes.len();
    let mut steine = roh.bricks.iter();
    for (i, t) in schichten.teile.iter().enumerate() {
        let stein = if t.lage == Lage::Glas { None } else { steine.next() };
        let Some(k) = s.koerper(i, t, BILD) else {
            // Randkörper der Platte bleiben an der Plattenkante.
            if am_rand(t.lage) {
                sc.bricks.extend(stein.copied());
            }
            continue;
        };
        match stein {
            None if geneigt => frei(sc, &k.dreiecke(), origin, GLAS),
            None => sc.panes.extend(k.quader.iter().map(|q| {
                let m = |a: Point, b: Point| eckpunkt(((a.0 + b.0) * 0.5, 0.5 * (a.1 + b.1)), origin);
                Pane {
                    owner: w.id,
                    corners: [
                        m(q.unten[0], q.unten[3]),
                        m(q.unten[1], q.unten[2]),
                        m(q.oben[1], q.oben[2]),
                        m(q.oben[0], q.oben[3]),
                    ],
                    selected: selected == Some(w.id),
                }
            })),
            Some(b) if geneigt => frei(sc, &k.dreiecke(), origin, b.color),
            Some(b) => sc.bricks.extend(k.quader.iter().map(|q| {
                // Quer zur Wand waagrecht, wie unter einer schrägen Oberkante.
                let von = q.oben[0].1.min(q.oben[3].1) as f32;
                let bis = q.oben[1].1.min(q.oben[2].1) as f32;
                Brick { floor: q.unten.map(|p| eckpunkt(p, origin)), top: bis, rise: bis - von, ..*b }
            })),
        }
    }
    let merken = |sc: &mut Scene, id: u32, von: usize| {
        if sc.volumes.len() > von {
            sc.freie.push((id, von..sc.volumes.len()));
        }
    };
    merken(sc, w.id, anfang);
    let rest: Vec<Brick> = steine.copied().collect();
    let u = (w.b - w.a) * w.a.dist(w.b).recip();
    for &o in holes {
        let anfang = sc.volumes.len();
        let e = Einbaubezug::neu(form, w, o);
        let m = (o.a + o.b) * 0.5;
        // Lage an der geraden Wand auf die Wandform übertragen.
        let ort = |c: V| -> Point {
            let d = Pt::new(c.0 as f64, c.1 as f64) + origin;
            let (l, q) = (d - m, d - w.a);
            e.ort(l.x * u.x + l.y * u.y, q.y * u.x - q.x * u.y, c.2 as f64)
        };
        let neu = |c: V| eckpunkt(ort(c), origin);
        for b in rest.iter().filter(|b| b.owner == o.id) {
            if geneigt {
                let q = Quader { unten: b.floor.map(ort), oben: b.upper().map(ort) };
                frei(sc, &q.dreiecke(), origin, b.color);
            } else {
                sc.bricks.push(Brick { floor: b.floor.map(neu), ..*b });
            }
        }
        for g in roh.panes.iter().filter(|g| g.owner == o.id) {
            if !geneigt {
                sc.panes.push(Pane { corners: g.corners.map(neu), ..*g });
                continue;
            }
            // Eine Scheibe von 24 mm, damit der Körper geschlossen ist.
            let n = V::from(Pt::new(-u.y, u.x) * 0.012);
            let [a, b, c, d] = g.corners;
            let q = Quader {
                unten: [a - n, b - n, b + n, a + n].map(ort),
                oben: [d - n, c - n, c + n, d + n].map(ort),
            };
            frei(sc, &q.dreiecke(), origin, if g.selected { mix(GLAS, PETROL, 0.64) } else { GLAS });
        }
        merken(sc, o.id, anfang);
        for l in roh.lines.iter().filter(|l| l.owner == o.id) {
            sc.lines.push(Segment { a: neu(l.a), b: neu(l.b), ..*l });
        }
    }
    if geneigt {
        umriss(sc, &s, w.id, origin, selected == Some(w.id));
    }
    true
}

/// Freie Dreiecke tragen keine Kennung. Der Umriss gehört zur Wand und zeigt
/// ihre Auswahl.
fn umriss(sc: &mut Scene, wand: &Schichtung, id: u32, origin: Pt, gewaehlt: bool) {
    let (color, weight) = if gewaehlt { (PETROL, 3.) } else { (mix(WHITE, DARK, 0.35), 0.7) };
    let mut linie = |a: Point, b: Point| {
        sc.lines.push(Segment { owner: id, a: eckpunkt(a, origin), b: eckpunkt(b, origin), color, weight });
    };
    let seiten = [0., 1.].map(|q| wand.umriss(q, BILD));
    for s in &seiten {
        for (i, &p) in s.iter().enumerate() {
            linie(p, s[(i + 1) % s.len()]);
        }
    }
    let n = seiten[0].len();
    for i in [0, n / 2 - 1, n / 2, n - 1] {
        linie(seiten[0][i], seiten[1][i]);
    }
}

fn grundflaeche(sc: &mut Scene, form: &Wall, origin: Pt) {
    let l = form.length();
    let n = form.count(l, BILD);
    let p = |i: usize, q: f64| eckpunkt(form.at(l * i as f64 / n as f64, q, 0.), origin);
    sc.plans.extend((0..n).map(|i| [p(i, 0.), p(i + 1, 0.), p(i + 1, 1.), p(i, 1.)]));
}

/// Vereinfachtes Erstbild. Verformte Wände sind selten und erscheinen gleich in
/// ihrer endgültigen Gestalt.
pub(super) fn erstbild(
    sc: &mut Scene,
    doc: &Doc,
    w: &Item,
    holes: &[&Item],
    book: &Book,
    origin: Pt,
    selected: Option<u32>,
) -> bool {
    if !book.volumes.forms.0.get(&w.id).is_some_and(|p| p.verformt(w.thick)) && !an_geneigter(book, &doc.items, w) {
        return false;
    }
    let Some(teile) = crate::schichten::einzelwand(doc, book, w, holes) else { return false };
    let fertig = zeichnen(sc, w, holes, &teile, origin, selected);
    // Ohne Grundflächen erkennt die Szene das Erstbild.
    sc.plans.clear();
    fertig
}

/// Treffer auf der Oberfläche einer verformten Wand.
pub(super) struct Treffer {
    pub t: f32,
    /// Tür oder Fenster an dieser Stelle.
    pub oeffnung: Option<u32>,
    /// Die eigenen freien Dreiecke liegen auf derselben Fläche.
    pub spiel: f32,
}
/// Schneidet den Sehstrahl mit der Wandform. Äußeres `None` bei einer geraden
/// Wand. `strahl` liefert die Entfernung eines Dreiecks und den Punkt dazu.
pub(super) fn treffer(
    book: &Book,
    doc: &Doc,
    w: &Item,
    origin: Pt,
    z: f32,
    strahl: impl Fn([V; 3]) -> Option<(f32, V)>,
) -> Option<Option<Treffer>> {
    let p = book.volumes.forms.0.get(&w.id).filter(|p| p.verformt(w.thick));
    if p.is_none() && !an_geneigter(book, &doc.items, w) {
        return None;
    }
    let holes: Vec<_> = doc.items.iter().filter(|o| o.host == w.id && o.kind.is_opening()).collect();
    let form = match p {
        Some(p) => p.am_dach(book, w, &holes).ok()?,
        None => gestossen(w, &holes)?,
    };
    let frei = p.is_none() || form.profile.lean != 0.;
    let netz = form.gross_mesh(BILD).ok()?;
    let vorn = netz
        .faces
        .iter()
        .filter_map(|f| strahl(f.points.map(|q| eckpunkt(q, origin) + V(0., 0., z))))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    Some(vorn.map(|(t, v)| {
        let ort = Pt::new(v.0 as f64, v.1 as f64) + origin;
        Treffer {
            t,
            oeffnung: form.oeffnung_bei(ort, (v.2 - z) as f64),
            spiel: if frei { 0.06 } else { 0. },
        }
    }))
}
/// Gehört das Bauteil zu einer Wand, deren Dreiecke ohne Kennung gezeichnet sind?
pub(super) fn ohne_kennung(p: &crate::app::Plan, hit: &Hit3d) -> bool {
    let Hit3d::Element(ix, id) = hit else { return false };
    let doc = p.book.house.as_ref().map_or(p.current(), |h| h.doc(p.current(), *ix));
    let frei = |w: u32| {
        p.book.volumes.forms.0.get(&w).is_some_and(|f| f.lean != 0.)
            || crate::app::find(doc, w).is_some_and(|w| an_geneigter(&p.book, &doc.items, w))
    };
    crate::app::find(doc, *id).is_some_and(|i| frei(if i.kind.is_opening() { i.host } else { i.id }))
}
/// Wie `ohne_kennung` für eine Wand oder Öffnung in irgendeinem Geschoss.
pub(super) fn frei_gezeichnet(p: &crate::app::Plan, id: u32) -> bool {
    geneigte(p) && (0..p.book.house.as_ref().map_or(1, |h| h.levels.len())).any(|ix| ohne_kennung(p, &Hit3d::Element(ix, id)))
}
pub(super) fn geneigte(p: &crate::app::Plan) -> bool {
    p.book.volumes.forms.0.values().any(|f| f.lean != 0.)
}

#[cfg(test)]
mod tests;
