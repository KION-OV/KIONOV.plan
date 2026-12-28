//! BIM-20 · Bodenplatte und wandgebundene Streifen in einem Schritt, mit
//! demselben Entwurf und derselben Prüfung wie im Gründungsfenster.
use super::*;
use crate::app::Plan;

/// Streifenfundament unter einer Wand. `anfang` und `ende` sind Abstände
/// entlang der Wandachse, positiv nach innen und negativ über das Ende hinaus.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Streifen {
    pub wand: u32,
    pub anfang: f64,
    pub ende: f64,
}
/// Neue Bodenplatte mit Oberkante über dem Geschossfußboden.
#[derive(Clone, Debug)]
pub(crate) struct Platte {
    pub umriss: Vec<Pt>,
    pub dicke: f64,
    pub oberkante: f64,
}

impl Plan {
    /// Ohne `platte` stehen die Streifen unter der Platte des Geschosses.
    pub(crate) fn gruendung_anlegen(&mut self, ebene: usize, platte: Option<Platte>, streifen: &[Streifen]) -> R<()> {
        let mut w = Work::new(self);
        let basis = match platte {
            Some(v) => w.add_plate(&self.book, ebene, v.umriss, v.dicke, v.oberkante)?,
            None => Base::floor(&self.book, ebene),
        };
        for s in streifen {
            let wand = plan(&self.doc, &self.book, ebene)
                .items
                .iter()
                .find(|i| i.id == s.wand && i.kind == Drawing::Wall)
                .ok_or_else(|| format!("Wand {} fehlt im Bezugsgeschoss.", s.wand))?;
            let i = w.along(&self.book, &basis, wand)?;
            let f = &mut w.data.items[i];
            let mut t = Tie::new(&self.book, s.wand);
            (t.start, t.end) = (s.anfang, s.ende);
            (f.a, f.b) = t.anchors(&self.book, wand)?;
            f.tie = Some(t);
        }
        w.prepare(self)?.apply(self, &w)
    }
}
