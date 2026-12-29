//! Geometrie einer einzelnen Öffnungswand. CAD-Maße und Fangpunkte bleiben
//! im exakten Modell. Die vier Bereiche beschreiben die belegten Zeichenplätze.
use super::*;
use crate::{detail::Book, journal::SceneDelta};
use std::ops::Range;

#[derive(Clone, Copy)]
pub(super) struct Span {
    pub id: u32,
    start: [u32; 4],
    end: [u32; 4],
}
impl Scene {
    pub(super) fn clock(&self) -> [u32; 4] {
        [
            self.bricks.len() as u32,
            self.parts.len() as u32,
            self.panes.len() as u32,
            self.lines.len() as u32,
        ]
    }
    pub(super) fn close_wall(&mut self, id: u32, start: [u32; 4]) {
        self.walls.push(Span {
            id,
            start,
            end: self.clock(),
        })
    }
}
impl Span {
    pub(super) fn lift(mut self, offset: [u32; 4]) -> Self {
        for (i, v) in offset.into_iter().enumerate() {
            self.start[i] += v;
            self.end[i] += v
        }
        self
    }
    fn range(&self, i: usize) -> Range<usize> {
        self.start[i] as usize..self.end[i] as usize
    }
    pub fn bricks(&self) -> Range<usize> {
        self.range(0)
    }
    pub fn families(&self) -> Range<usize> {
        self.range(1)
    }
    pub fn panes(&self) -> Range<usize> {
        self.range(2)
    }
    pub fn lines(&self) -> Range<usize> {
        self.range(3)
    }
    fn matches(&self, s: &Scene) -> bool {
        self.end
            .iter()
            .zip(self.start)
            .zip(s.clock())
            .all(|((&end, start), n)| end - start == n)
    }
}
pub(super) struct Change {
    pub span: Span,
    pub next: Scene,
}
impl Change {
    pub fn build(
        sc: &Scene,
        doc: &Doc,
        b: &Book,
        selected: Option<u32>,
        gap: f32,
        edit: &SceneDelta,
    ) -> Option<Self> {
        // Eine verschobene bodentiefe Öffnung verändert auch den Boden unter dem Durchgang.
        if (edit.before.sill <= 1e-8 || edit.after.sill <= 1e-8)
            && (edit.before.a != edit.after.a || edit.before.b != edit.after.b
                || (edit.before.sill <= 1e-8) != (edit.after.sill <= 1e-8))
        {
            return None;
        }
        // BIM-15: Eine versetzte Öffnung ändert auch das Fassadenraster.
        // BIM-39: Ebenso das Raster einer Glastrennwand und ihre Nachbarn.
        // KOD-06: Ein Durchbruch liegt nicht in der versetzten Öffnung.
        if !b.fassaden.is_empty() || !b.glaswaende.is_empty() || !b.durchbrueche.leer() {
            return None;
        }
        // Flügel, Kasten und Läden der Öffnung sowie Bekleidung, Laibung und
        // Fußboden des Geschosses liegen als freie Dreiecke außerhalb der Wand.
        // Ihre Zahl kann sich ändern, deshalb die Szene neu aufbauen.
        if b.oeffnungen.zu(edit.after.id).is_some() || b.ausbau.auf_ebene(edit.floor).next().is_some() {
            return None;
        }
        let id = edit.wall;
        let h = b.house.as_ref()?;
        if h.active != edit.floor {
            return None;
        }
        let origin = h
            .levels
            .iter()
            .find_map(|f| f.plate.outline.first().copied())
            .map(|v| Pt::new(v.x.round(), v.y.round()))?;
        let w = doc
            .items
            .iter()
            .find(|q| q.id == id && q.kind == Kind::Wall)?;
        let holes = doc
            .items
            .iter()
            .filter(|v| v.host == id && v.kind.is_opening())
            .collect::<Vec<_>>();
        let layers = crate::schichten::einzelwand(doc, b, w, &holes)?;
        let span = *sc.walls.iter().find(|s| s.id == id)?;
        let mut next = Scene::default();
        let ab = next.bricks.len();
        wall(&mut next, w, &holes, origin, selected, &layers);
        wandkopf(&mut next, ab, b, w, origin);
        if !span.matches(&next) {
            return None;
        }
        let z = h.z(h.active) as f32 + gap.max(0.) * h.active as f32;
        let offset = V(0., 0., z);
        for b in &mut next.bricks {
            b.floor = b.floor.map(|p| p + offset);
            b.top += z
        }
        for v in &mut next.panes {
            v.corners = v.corners.map(|p| p + offset)
        }
        for v in &mut next.lines {
            v.a = v.a + offset;
            v.b = v.b + offset
        }
        let shift = span.start[0];
        for (prev, new) in sc.parts[span.families()].iter().zip(&mut next.parts) {
            new.from += shift;
            new.to += shift;
            if prev.id != new.id || prev.from != new.from || prev.to != new.to {
                return None;
            }
        }
        Some(Self { span, next })
    }
    pub fn replace(self, sc: &mut Scene) {
        sc.bricks[self.span.bricks()].copy_from_slice(&self.next.bricks);
        sc.parts[self.span.families()].copy_from_slice(&self.next.parts);
        sc.panes[self.span.panes()].copy_from_slice(&self.next.panes);
        sc.lines[self.span.lines()].copy_from_slice(&self.next.lines);
    }
}
