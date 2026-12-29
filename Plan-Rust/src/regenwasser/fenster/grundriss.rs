//! Grundriss im Arbeitsbereich: Teilflächen in der Farbe ihres Fallrohrs,
//! Fließrichtung, Rinnen, Abläufe und Flächen ohne Weg. Der Plan des aktiven
//! Geschosses liegt blass darunter.
use super::*;
use crate::app::{sem, EDGE, INK, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::regenwasser::flaechen::Teilflaeche;

const RINNE: Color32 = Color32::from_rgb(52, 104, 168);
/// Farben der Fallrohre. Der Name steht immer dabei.
const FARBEN: [Color32; 6] = [
    TEAL,
    Color32::from_rgb(113, 81, 161),
    Color32::from_rgb(176, 110, 40),
    Color32::from_rgb(8, 121, 83),
    Color32::from_rgb(52, 104, 168),
    Color32::from_rgb(160, 60, 120),
];
/// Unter diesem Maßstab (Bildpunkte je Meter) entfallen Flächenangaben.
const TEXT_AB: f32 = 14.;

pub(super) fn farbe(fallrohr: usize) -> Color32 {
    FARBEN[fallrohr % FARBEN.len()]
}

/// Ausschnitt des Grundrisses. Der Ausgangswert zeigt alle Dächer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blick {
    zoom: f32,
    verschub: Vec2,
    /// Lage des Nullpunkts und Bildpunkte je Meter im letzten Bild.
    pub lage: (Pos2, f32),
}
impl Default for Blick {
    fn default() -> Self {
        Self {
            zoom: 1.,
            verschub: Vec2::ZERO,
            lage: (Pos2::ZERO, 1.),
        }
    }
}

/// Umschließendes Rechteck aller Dachflächen, Abläufe und Ausläufe.
fn rahmen(n: &Netz, e: &Entwaesserung) -> Option<(Pt, Pt)> {
    let flaechen = n
        .teilflaechen
        .iter()
        .flat_map(|t| t.stuecke.iter().flatten());
    let auslauf = e.fallrohre.iter().filter_map(|f| match &f.ziel {
        Some(Ziel::Dach { ort, .. }) => Some(*ort),
        _ => None,
    });
    flaechen
        .copied()
        .chain(n.ablaeufe.iter().map(|a| a.ort))
        .chain(auslauf)
        .map(|p| (p, p))
        .reduce(|a, b| {
            (
                Pt::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)),
                Pt::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)),
            )
        })
}

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor {
        bild,
        blick,
        auswahl,
        formular,
        ..
    } = e;
    let bild = bild.as_ref()?;
    let a = bild.gezeigt()?;
    let angaben = bild.angaben(u.book);
    let (min, max) = rahmen(&a.netz, angaben)?;
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(90., 70.);
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.))
        .min(frei.y / ((max.y - min.y) as f32).max(1.))
        .max(0.01);
    if r.dragged() {
        blick.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = blick.zoom;
        blick.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.4, 24.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - blick.verschub;
        blick.verschub += ab * (1. - blick.zoom / alt);
    }
    let scale = passend * blick.zoom;
    let o = flaeche.center() + blick.verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    blick.lage = (o, scale);
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;

    let lauf = crate::text::bildschirm::beginnen(&p); // PLN-07
    let mut blass = p.clone();
    blass.multiply_opacity(0.3);
    crate::planbild::draw_layers(&blass, u.doc, u.book, o, scale, None, &[], None);
    // Im Formular ist die bearbeitete Rinne oder das Fallrohr hervorgehoben.
    let gewaehlt = formular
        .as_ref()
        .and_then(|f| f.entwurf.auswahl())
        .unwrap_or_else(|| auswahl.clone());
    let b = Blatt {
        p: &p,
        scale,
        n: &a.netz,
        e: angaben,
        wahl: &gewaehlt,
    };
    b.flaechen(&map);
    b.rinnen(&map);
    b.beschriftung(&map);
    b.auslaeufe(&map);
    b.abflussstellen(&map);
    if let Auswahl::Stelle(q) = &gewaehlt {
        p.circle_stroke(map(*q), 14., Stroke::new(2.5_f32, RED));
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    crate::text::bildschirm::fest(&p, || {
        p.text(
            flaeche.left_bottom() + vec2(10., -8.),
            Align2::LEFT_BOTTOM,
            "Pfeil zeigt die Fließrichtung, rote Flächen haben keinen Ablauf",
            FontId::proportional(11.),
            SUB,
        );
        if flaeche.width() > 640. {
            p.text(
                flaeche.right_bottom() + vec2(-10., -8.),
                Align2::RIGHT_BOTTOM,
                "Ziehen verschiebt, Strg+Mausrad zoomt",
                FontId::proportional(11.),
                SUB,
            );
        }
    });
    lauf.ordnen(&p, None);
    let klick = r
        .clicked()
        .then(|| r.interact_pointer_pos())
        .flatten()
        .map(|q| {
            let q = (q - o) / scale;
            Tat::Klick(Pt::new(q.x as f64, q.y as f64), 10. / scale as f64)
        });
    let mut alles = false;
    if blick.zoom != 1. || blick.verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        alles = ui.put(ort, Button::new("Alles zeigen")).clicked();
    }
    if alles {
        *blick = Blick::default();
        return None;
    }
    klick
}

struct Blatt<'a> {
    p: &'a Painter,
    scale: f32,
    n: &'a Netz,
    e: &'a Entwaesserung,
    wahl: &'a Auswahl,
}

impl Blatt<'_> {
    fn fallrohr(&self, ablauf: usize) -> Option<usize> {
        self.n.fallrohre.iter().position(|f| f.contains(&ablauf))
    }
    /// Gehört diese Teilfläche zur Auswahl?
    fn betont(&self, i: usize) -> bool {
        let t = &self.n.teilflaechen[i];
        let am = |ablauf: usize| {
            self.n
                .anteile
                .iter()
                .any(|x| x.flaeche == i && x.ablauf == ablauf)
        };
        match self.wahl {
            Auswahl::Flaeche(dach, traufe) => t.dach == *dach && t.traufe == *traufe,
            Auswahl::Rinne(id) => self
                .e
                .rinnen
                .iter()
                .any(|r| r.id == *id && r.dach == t.dach && r.traufen.contains(&t.traufe)),
            Auswahl::Ablauf(id) => self
                .n
                .ablaeufe
                .iter()
                .position(|a| a.id == *id)
                .is_some_and(am),
            Auswahl::Fallrohr(id) => self
                .e
                .fallrohre
                .iter()
                .position(|f| f.id == *id)
                .and_then(|k| self.n.fallrohre.get(k))
                .is_some_and(|f| f.iter().any(|&a| am(a))),
            Auswahl::Rohre(ids) => self
                .e
                .fallrohre
                .iter()
                .zip(&self.n.fallrohre)
                .any(|(f, stellen)| ids.contains(&f.id) && stellen.iter().any(|&a| am(a))),
            Auswahl::Nichts | Auswahl::Stelle(_) => false,
        }
    }

    fn flaechen(&self, map: &impl Fn(Pt) -> Pos2) {
        let fuellen = |stuecke: &[Vec<Pt>], f: Color32| {
            for s in stuecke {
                self.p.add(Shape::mesh(netz(s, f, map)));
            }
        };
        for x in &self.n.anteile {
            let f = self.fallrohr(x.ablauf).map_or(WARNUNG, farbe);
            let staerke = if self.betont(x.flaeche) { 0.42 } else { 0.22 };
            fuellen(&x.stuecke, f.gamma_multiply(staerke));
        }
        for &i in &self.n.offen {
            let staerke = if self.betont(i) { 0.42 } else { 0.22 };
            fuellen(&self.n.teilflaechen[i].stuecke, RED.gamma_multiply(staerke));
        }
        // Betonte Ränder zuletzt, damit kein Nachbar sie überdeckt.
        for betont in [false, true] {
            for (i, t) in self.n.teilflaechen.iter().enumerate() {
                if self.betont(i) != betont {
                    continue;
                }
                let stift = if betont {
                    Stroke::new(2.5_f32, INK)
                } else if self.n.offen.contains(&i) {
                    Stroke::new(1.5_f32, RED)
                } else {
                    Stroke::new(1_f32, SUB)
                };
                rand(t, |a, b| {
                    self.p.line_segment([map(a), map(b)], stift);
                });
            }
        }
    }

    fn rinnen(&self, map: &impl Fn(Pt) -> Pos2) {
        for r in &self.e.rinnen {
            let an = matches!(self.wahl, Auswahl::Rinne(id) if *id == r.id);
            let stift = Stroke::new(if an { 6_f32 } else { 4. }, RINNE);
            for t in &self.n.teilflaechen {
                if t.dach != r.dach || !r.traufen.contains(&t.traufe) {
                    continue;
                }
                if let Some((a, b)) = t.sichtbar {
                    self.p.line_segment([map(a), map(b)], stift);
                }
            }
        }
    }

    /// Pfeil bergab und Grundfläche je Teilfläche.
    fn beschriftung(&self, map: &impl Fn(Pt) -> Pos2) {
        for (i, t) in self.n.teilflaechen.iter().enumerate() {
            let offen = self.n.offen.contains(&i);
            let farbe = if offen { RED } else { INK };
            let c = map(innenpunkt(t));
            let l = self.scale.clamp(16., 38.);
            let d = vec2(t.fliessrichtung.x as f32, t.fliessrichtung.y as f32) * l;
            self.p.arrow(c - d * 0.5, d, Stroke::new(2_f32, farbe));
            if self.scale < TEXT_AB {
                continue;
            }
            let m = format!("{} m²", zahl(t.grund, 2));
            let text = if offen { format!("{m} ohne Ablauf") } else { m };
            let unten = c + vec2(0., d.y.abs() * 0.5 + 5.);
            self.schild(unten, Align2::CENTER_TOP, &text, farbe);
        }
    }

    /// Fallrohre, die auf ein tieferes Dach entwässern.
    fn auslaeufe(&self, map: &impl Fn(Pt) -> Pos2) {
        for (i, f) in self.e.fallrohre.iter().enumerate() {
            let Some(Ziel::Dach { ort, .. }) = &f.ziel else {
                continue;
            };
            let ziel = map(*ort);
            for &a in self.n.fallrohre.get(i).into_iter().flatten() {
                let von = map(self.n.ablaeufe[a].ort);
                self.p.extend(Shape::dashed_line(
                    &[von, ziel],
                    Stroke::new(2_f32, farbe(i)),
                    6.,
                    4.,
                ));
            }
            self.p.circle_filled(ziel, 4., farbe(i));
        }
    }

    fn abflussstellen(&self, map: &impl Fn(Pt) -> Pos2) {
        for (i, a) in self.n.ablaeufe.iter().enumerate() {
            let f = self.fallrohr(i).map_or(WARNUNG, farbe);
            let an = matches!(self.wahl, Auswahl::Ablauf(id) if *id == a.id);
            let at = map(a.ort);
            let radius = if an { 9. } else { 6. };
            self.p.circle_filled(at, radius, WHITE);
            self.p.circle_stroke(at, radius, Stroke::new(2.5_f32, f));
            self.p.circle_filled(at, 2., f);
            self.schild(at + vec2(0., -11.), Align2::CENTER_BOTTOM, &a.name, f);
        }
    }

    /// Text auf hellem Grund.
    fn schild(&self, pos: Pos2, anker: Align2, text: &str, farbe: Color32) {
        let g = self.p.layout_no_wrap(text.to_owned(), sem(11.), farbe);
        let r = anker.anchor_size(pos, g.size());
        self.p
            .rect_filled(r.expand2(vec2(3., 0.)), 2, WHITE.gamma_multiply(0.85));
        self.p.galley(r.min, g, farbe);
    }
}

/// Punkt in der Fläche für Pfeil und Beschriftung.
fn innenpunkt(t: &Teilflaeche) -> Pt {
    if t.enthaelt(t.schwerpunkt) {
        return t.schwerpunkt;
    }
    // Ohne Inhaltsvergleich: Die Mitte eines konvexen Stücks liegt innen.
    t.stuecke
        .iter()
        .max_by_key(|s| s.len())
        .filter(|s| !s.is_empty())
        .map_or(t.schwerpunkt, |s| {
            let summe = s.iter().fold(Pt::default(), |a, b| a + *b);
            summe * (1. / s.len() as f64)
        })
}

/// Außenrand der Teilfläche. Kanten zwischen zwei Stücken gehören nicht dazu.
/// Stücke können versetzt aneinandergrenzen, deshalb entscheidet jeder
/// Kantenabschnitt für sich.
fn rand(t: &Teilflaeche, mut linie: impl FnMut(Pt, Pt)) {
    const TEILE: usize = 8;
    for s in &t.stuecke {
        for i in 0..s.len() {
            let (a, b) = (s[i], s[(i + 1) % s.len()]);
            let l = a.dist(b);
            if l < 1e-6 {
                continue;
            }
            // Stücke laufen gegen den Uhrzeigersinn, rechts liegt außen.
            let aus = Pt::new(b.y - a.y, a.x - b.x) * (0.002 / l);
            for k in 0..TEILE {
                let bei = |x: f64| a + (b - a) * (x / TEILE as f64);
                if !t.enthaelt(bei(k as f64 + 0.5) + aus) {
                    linie(bei(k as f64), bei(k as f64 + 1.));
                }
            }
        }
    }
}

/// Gefüllte Fläche in Dreiecken. Beim Flachdach hat der Umriss Innenecken.
fn netz(ring: &[Pt], farbe: Color32, map: impl Fn(Pt) -> Pos2) -> Mesh {
    let mut out = Mesh::default();
    for t in crate::platte::dreiecke(ring) {
        let i = out.vertices.len() as u32;
        for q in t {
            out.colored_vertex(map(q), farbe);
        }
        out.add_triangle(i, i + 1, i + 2);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Füllung eines L-Dachs endet an der Innenecke.
    #[test]
    fn fuellung_bleibt_im_umriss_mit_innenecke() {
        let l = [(0., 0.), (8., 0.), (8., 2.), (12., 2.), (12., 8.), (0., 8.)].map(|(x, y)| Pt::new(x, y));
        let n = netz(&l, WARNUNG, |q| pos2(q.x as f32, q.y as f32));
        let summe: f32 = n
            .indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| n.vertices[i as usize].pos);
                let (u, v) = (b - a, c - a);
                let mitte = a + (u + v) / 3.;
                assert!(!(mitte.x > 8. && mitte.y < 2.), "{mitte:?}");
                (u.x * v.y - u.y * v.x).abs() * 0.5
            })
            .sum();
        assert!((summe - 88.).abs() < 1e-3, "{summe}");
    }
}
