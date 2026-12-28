//! BIM-30 · Mehrere freie Platten in einem Schritt, etwa alle Balkone eines
//! Hauses. Nutzt denselben Entwurf und dieselbe Prüfung wie das
//! Baukörperfenster.
use super::*;

/// Platte über einem Geschossfußboden.
#[derive(Clone, Debug)]
pub(crate) struct Platte {
    pub name: String,
    pub ebene: usize,
    pub umriss: Vec<Pt>,
    /// Oberseite über dem Fußboden des Geschosses, negativ darunter.
    pub oberkante: f64,
    pub dicke: f64,
}

impl Plan {
    /// Legt alle Platten gemeinsam an. Passt eine nicht, bleibt alles.
    pub(crate) fn platten_setzen(&mut self, platten: &[Platte]) -> Result<(), String> {
        if platten.is_empty() {
            return Err("Keine Platte angegeben.".into());
        }
        let geschosse = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        let mut e = Editor::start(&self.doc, &self.book);
        for p in platten {
            if p.ebene >= geschosse {
                return Err(format!("{} · Das Geschoss fehlt.", p.name));
            }
            let mut v = Body::new(Kind::Slab, p.umriss.clone(), &self.book);
            v.label = p.name.clone();
            v.level = Some(self.book.identity.part("storey", p.ebene));
            (v.z, v.depth) = (p.oberkante, p.dicke);
            e.draft.bodies.push(v);
        }
        e.apply(self)
    }
}
