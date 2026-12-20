//! Ruhende Geschosse werden zwischen Anzeige, Revisionen und Bearbeitungsentwürfen
//! geteilt. Erst ein Schreibzugriff löst genau dieses Geschoss aus der gemeinsamen
//! Fassung. Der aktive Grundriss bleibt ein normaler, direkt änderbarer Doc.
use crate::kern::Doc;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct FloorPlan(Arc<Doc>);
impl From<Doc> for FloorPlan {
    fn from(value: Doc) -> Self {
        Self(Arc::new(value))
    }
}
impl From<FloorPlan> for Doc {
    fn from(value: FloorPlan) -> Self {
        Arc::unwrap_or_clone(value.0)
    }
}
impl Deref for FloorPlan {
    type Target = Doc;
    fn deref(&self) -> &Doc {
        &self.0
    }
}
impl DerefMut for FloorPlan {
    fn deref_mut(&mut self) -> &mut Doc {
        Arc::make_mut(&mut self.0)
    }
}
impl PartialEq for FloorPlan {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}
impl Serialize for FloorPlan {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de> Deserialize<'de> for FloorPlan {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Doc::deserialize(d).map(Self::from)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gleiche_ruheflaeche_bis_zum_ersten_schreibzugriff() {
        let mut d = crate::beispiel::haus();
        let mut h = super::super::House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        h.add(&d, true).unwrap();
        let previous = h.clone();
        let same = |a: &FloorPlan, b: &FloorPlan| Arc::ptr_eq(&a.0, &b.0);
        assert!(same(&h.levels[1].plan, &previous.levels[1].plan));
        let height = previous.levels[1].plan.items[0].height;
        h.levels[1].plan.items[0].height -= 0.02;
        assert!(!same(&h.levels[1].plan, &previous.levels[1].plan));
        assert!(same(&h.levels[2].plan, &previous.levels[2].plan));
        assert_eq!(previous.levels[1].plan.items[0].height, height);
        let wire = serde_json::to_string(&h.levels[1].plan).unwrap();
        assert_eq!(wire, serde_json::to_string(&*h.levels[1].plan).unwrap());
        h.switch(&mut d, 1);
        assert_eq!(d.items[0].height, height - 0.02);
        assert_eq!(previous.levels[1].plan.items[0].height, height);
    }
}
