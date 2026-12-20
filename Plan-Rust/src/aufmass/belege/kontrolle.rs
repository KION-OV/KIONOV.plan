//! Eine an der Anpassung beteiligte Strecke darf sich nicht selbst prüfen.
//! Der Zahlenwert bleibt für den Vergleich sichtbar. Eine neue Messung
//! benötigt eine eigene Belegnummer und einen anderen Verweis.
use super::verlauf::Evidence;
use super::*;

#[derive(Default)]
pub(in crate::aufmass) struct Used<'a> {
    by_id: BTreeMap<(&'a str, &'a str), Check>,
    by_source: BTreeMap<(&'a str, String), Check>,
}
impl<'a> Used<'a> {
    pub(in crate::aufmass) fn new(data: &'a Ledger) -> Self {
        let mut x = Self::default();
        for entry in &data.0 {
            let Some(o) = entry.basis.observation.as_deref() else {
                continue;
            };
            let state = match &entry.action {
                Evidence::Adopt { .. } => Check::Used,
                Evidence::Reject => Check::Rejected,
                _ => continue,
            };
            let key = entry.basis.subject.key.as_str();
            x.by_id.insert((key, &o.id), state);
            x.by_source.insert((key, normalized(&o.evidence)), state);
        }
        x
    }
    pub(in crate::aufmass) fn get(&self, o: &SurveyObservation) -> Option<Check> {
        let Segment::Element { key, .. } = &o.segment else {
            return None;
        };
        self.by_id
            .get(&(key.as_str(), o.id.as_str()))
            .or_else(|| self.by_source.get(&(key.as_str(), normalized(&o.evidence))))
            .copied()
    }
}
