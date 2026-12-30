//! PLN-07 · Beschriftungen auf der Zeichenfläche ordnen.
//!
//! Die Fachmodule zeichnen ihre Texte wie bisher. Danach geht ein Lauf über
//! die Zeichenliste zwischen [`beginnen`] und [`Lauf::ordnen`] und verschiebt
//! nur, was sich überdeckt oder aus dem Bild ragt. Der Lauf fügt keine
//! Verzögerung um ein Bild ein, weil egui die Liste erst danach ausgibt.
use super::anordnung::{Feld, Regeln};
use super::schild::{self, Ansicht, Hand, Name, Sichtbar, Teil};
use eframe::egui::{
    epaint::{ClippedShape, TextShape}, layers::ShapeIdx, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke,
};
use std::cell::RefCell;

const LINIE: Color32 = Color32::from_rgb(83, 107, 121);

thread_local! {
    /// Namen des laufenden Durchgangs. Außerhalb eines Laufs leer.
    static NAMEN: RefCell<Option<Vec<Name>>> = const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// Rechenzeit der Anordnung in Millisekunden.
    pub(crate) static DAUER: std::cell::Cell<f64> = const { std::cell::Cell::new(0.) };
}

fn index(p: &Painter) -> usize {
    p.ctx().graphics(|g| g.get(p.layer_id()).map_or(0, |l| l.next_idx().0))
}
pub(crate) fn aktiv() -> bool {
    NAMEN.with_borrow(|n| n.is_some())
}

/// Alles, was `f` zeichnet, ist eine Beschriftung mit dieser Kennung. Linien
/// darin bleiben stehen, Texte und ihr Grund wandern gemeinsam.
pub(crate) fn gruppe<T>(p: &Painter, schluessel: impl FnOnce() -> String, anker: Option<Pos2>, f: impl FnOnce() -> T) -> T {
    if !aktiv() {
        return f();
    }
    let von = index(p);
    let out = f();
    let bis = index(p);
    if bis > von {
        eintragen(Name::neu(von, bis, schluessel(), anker));
    }
    out
}
/// Texte, die der Anwender selbst gesetzt hat. Alle anderen weichen aus.
pub(crate) fn fest<T>(p: &Painter, f: impl FnOnce() -> T) -> T {
    let von = index(p);
    let out = f();
    eintragen(Name { fest: true, ..Name::neu(von, index(p), "", None) });
    out
}
fn eintragen(n: Name) {
    NAMEN.with_borrow_mut(|v| {
        if let Some(v) = v {
            v.push(n)
        }
    });
}

/// Namen einer Grafik übernehmen, deren Marken `stellen` in der Zeichenliste
/// belegen.
pub(crate) fn uebernehmen(gruppen: &[crate::papier::Gruppe], stellen: &[usize], map: impl Fn([f32; 2]) -> Pos2) {
    let stelle = |i: usize| stellen.get(i).or(stellen.last()).copied().unwrap_or(0);
    for g in gruppen {
        let (faden, fadenteile) = match &g.faden {
            Some(f) => (Some(stelle(f.start)), stelle(f.end) - stelle(f.start)),
            None => (None, 0),
        };
        let name = Name::neu(stelle(g.von), stelle(g.bis), g.schluessel.clone(), Some(map(g.anker)));
        eintragen(Name { fest: g.fest, faden, fadenteile, ..name });
    }
}
pub(crate) fn stelle(p: &Painter) -> usize {
    index(p)
}

pub(crate) struct Lauf {
    von: usize,
    rand: bool,
}
pub(crate) fn beginnen(p: &Painter) -> Lauf {
    NAMEN.set(Some(Vec::new()));
    Lauf { von: index(p), rand: true }
}

/// Ergebnis eines Laufs, für Klicks und Ziehen im nächsten Bild.
#[derive(Clone, Debug)]
pub(crate) struct Blick {
    pub ansicht: Ansicht,
    pub abbildung: schild::Abbildung,
    pub schilder: Vec<Sichtbar>,
}
impl Blick {
    /// Beschriftung unter dem Zeiger, die sich versetzen lässt.
    pub fn bei(&self, p: Pos2) -> Option<&Sichtbar> {
        self.schilder.iter().rev().find(|s| s.schluessel.is_some() && s.frei && s.feld.enthaelt(p))
    }
    pub fn mit(&self, schluessel: &str) -> Option<&Sichtbar> {
        self.schilder.iter().find(|s| s.schluessel.as_deref() == Some(schluessel))
    }
}

fn textfeld(t: &TextShape) -> Feld {
    let g = t.galley.rect;
    let (s, c) = t.angle.sin_cos();
    let m = g.center();
    Feld {
        mitte: t.pos + vec2(c * m.x - s * m.y, s * m.x + c * m.y),
        halb: vec2(g.width() * 0.5, g.height() * 0.45),
        winkel: t.angle,
    }
}
fn schrift(t: &TextShape) -> f32 {
    t.galley.rect.height() / (1.2 * t.galley.rows.len().max(1) as f32)
}

fn teil(s: &ClippedShape, clip: Rect) -> Teil<'_> {
    match &s.shape {
        Shape::Text(t) => {
            // Texte in Teilfenstern gehören nicht zum Plan.
            if s.clip_rect == clip {
                Teil::Text(textfeld(t), schrift(t), t.galley.text())
            } else {
                Teil::Sonst
            }
        }
        Shape::Rect(r) if r.fill != Color32::TRANSPARENT => Teil::Grund(r.rect),
        Shape::Path(q) if q.closed && q.points.len() == 4 && q.fill != Color32::TRANSPARENT => {
            Teil::Grund(Rect::from_points(&q.points))
        }
        Shape::Circle(k) => Teil::Kreis(k.center, k.radius),
        _ => Teil::Sonst,
    }
}

fn linien(shapes: &[&ClippedShape], clip: Rect) -> Vec<[Pos2; 2]> {
    let mut v = Vec::new();
    let mut zug = |a: Pos2, b: Pos2| {
        if Rect::from_two_pos(a, b).expand(0.5).intersects(clip) {
            v.push([a, b]);
        }
    };
    for s in shapes {
        match &s.shape {
            Shape::LineSegment { points: [a, b], stroke } if stroke.width > 0. => zug(*a, *b),
            Shape::Path(q) if !q.stroke.is_empty() => {
                q.points.windows(2).for_each(|w| zug(w[0], w[1]));
                if let (true, Some(a), Some(b)) = (q.closed, q.points.first(), q.points.last()) {
                    zug(*b, *a);
                }
            }
            _ => {}
        }
    }
    v
}

impl Lauf {
    /// Für eine Zeichnung in einem rollenden Bereich: Texte am Rand des
    /// Ausschnitts bleiben stehen, statt beim Rollen mitzuwandern.
    pub(crate) fn ohne_rand(self) -> Self {
        Self { rand: false, ..self }
    }
    /// Ordnet alle Texte seit [`beginnen`] und liefert ihre Lage.
    pub(crate) fn ordnen(self, p: &Painter, hand: Option<Hand>) -> Vec<Sichtbar> {
        #[cfg(test)]
        let start = std::time::Instant::now();
        let out = self.lauf(p, hand);
        #[cfg(test)]
        DAUER.set(DAUER.get() + start.elapsed().as_secs_f64() * 1000.);
        out
    }
    fn lauf(self, p: &Painter, hand: Option<Hand>) -> Vec<Sichtbar> {
        let namen = NAMEN.take().unwrap_or_default();
        let clip = p.clip_rect();
        if !clip.is_positive() {
            return Vec::new();
        }
        let von = self.von;
        p.ctx().graphics_mut(|g| {
            let liste = g.entry(p.layer_id());
            let namen: Vec<Name> = namen
                .into_iter()
                .filter(|n| n.von >= von)
                .map(|n| Name { von: n.von - von, bis: n.bis - von, faden: n.faden.and_then(|i| i.checked_sub(von)), ..n })
                .collect();
            let (schilder, aenderungen, neu) = {
                let shapes: Vec<&ClippedShape> = liste.all_entries().skip(von).collect();
                let teile: Vec<Teil> = shapes.iter().map(|s| teil(s, clip)).collect();
                let regeln = Regeln { spalt: 2., weite: 140., linie_ab: 9., grenze: self.rand.then(|| clip.shrink(3.)), rand: None, hand_halten: false, meiden: None };
                let o = schild::ordnen(&teile, &namen, hand.as_ref(), &regeln, Some(clip), || linien(&shapes, clip).into_iter().map(Into::into).collect());
                let mut aenderungen = Vec::new();
                let (mut striche, mut oben) = (Vec::new(), Vec::new());
                for (b, q) in o.bloecke.iter().zip(&o.plaetze) {
                    if !q.frei {
                        // So weit herausgezoomt hat der Text keinen Platz. Ein
                        // Punkt hält seine Stelle, bis man näher heranfährt.
                        aenderungen.extend(&b.teile);
                        striche.push(Shape::circle_filled(b.anker.unwrap_or(b.feld.mitte), 1.8, LINIE));
                        continue;
                    }
                    if !q.versetzt {
                        continue;
                    }
                    aenderungen.extend(&b.teile);
                    aenderungen.extend(b.faden.clone().filter(|&i| i < shapes.len()));
                    for s in &q.linie {
                        striche.push(Shape::line_segment(*s, Stroke::new(0.9f32, LINIE)));
                    }
                    if let Some([_, ziel]) = q.linie.last() {
                        striche.push(Shape::circle_filled(*ziel, 2., LINIE));
                    }
                    if q.grund && !b.grund {
                        let f = Feld { mitte: q.mitte, ..b.feld }.weiter(1.5);
                        oben.push(Shape::convex_polygon(f.ecken().to_vec(), Color32::from_white_alpha(238), Stroke::NONE));
                    }
                    let um = q.mitte - b.feld.mitte;
                    for &i in &b.teile {
                        let mut s = shapes[i].shape.clone();
                        s.translate(um);
                        oben.push(s);
                    }
                }
                striche.append(&mut oben);
                (o.schilder, aenderungen, striche)
            };
            for i in aenderungen {
                liste.reset_shape(ShapeIdx(von + i));
            }
            liste.extend(clip, neu);
            schilder
        })
    }
}

/// Grundriss: Punkt `o` ist der Modellursprung, `scale` Bildpunkte je Meter.
pub(crate) fn grundriss(o: Pos2, scale: f32) -> schild::Abbildung {
    schild::Abbildung { null: pos2(o.x, o.y), je_m: vec2(scale, scale) }
}
