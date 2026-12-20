//! Der Zustand einer Eigenschaft gilt für einen konkreten Plan- und Quellenstand.
use super::verlauf::{Entry, Evidence};
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Measured,
    Derived,
    Agent,
    Confirmed,
    Open,
}
impl State {
    pub fn label(self) -> &'static str {
        match self {
            Self::Measured => "Gemessen",
            Self::Derived => "Geometrisch abgeleitet",
            Self::Agent => "KI-Vorschlag",
            Self::Confirmed => "Manuell bestätigt",
            Self::Open => "Ungeklärt",
        }
    }
}
pub(super) struct Reading<'a> {
    pub basis: &'a Basis,
    pub last: Option<&'a Entry>,
    pub state: State,
    pub stale: bool,
    pub source: String,
    pub warning: String,
}
impl<'a> Reading<'a> {
    pub fn new(basis: &'a Basis, last: Option<&'a Entry>) -> Self {
        let stale = last.is_some_and(|x| &x.basis != basis);
        let mut warning = vec![];
        let mut state = State::Open;
        let mut source = String::new();
        if matches!(basis.value, Value::Area { .. }) {
            state = State::Derived;
            source = "Aus dem Modell".into()
        }
        let mut original = None;
        if let Some(obs) = &basis.observation {
            original = Some((obs.measured_mm, obs.sigma_mm));
            source = format!(
                "{} ± {} mm",
                decimal(obs.measured_mm, 3),
                decimal(obs.sigma_mm, 3)
            );
            if basis.pinned() && obs.sight.is_none() {
                state = State::Measured
            } else {
                warning.push(
                    "Die ursprünglichen Messpunkte oder ihre Sichtbarkeit haben sich geändert."
                        .to_string(),
                );
            }
            if obs.role == Fabrication {
                warning.push(
                    "Für ein Fertigungsmaß zählt allein die separate Prüfung im Feldbuch.".into(),
                );
            }
        }
        if let Some(x) = last {
            if stale {
                warning.push(format!("Beleg {} gehört zum früheren Stand mit {}. Lage, Planwert oder Quelle erneut prüfen.",x.seq,x.basis.value.show()));
                state = State::Open;
                if source.is_empty() {
                    source = format!("Vorher {}", x.basis.value.show());
                }
            } else {
                match &x.action {
                    Evidence::Distance { um, sigma, .. } | Evidence::Adopt { um, sigma, .. } => {
                        state = State::Measured;
                        let pair = (*um as f64 / 1000., *sigma as f64 / 1000.);
                        source = format!("{} ± {} mm", decimal(pair.0, 3), decimal(pair.1, 3));
                        if original.is_some_and(|(a, b)| (a - pair.0).abs() > b + pair.1) {
                            warning.push("Die Messbereiche von Feldbuch und Zusatzmessung überlappen sich nicht.".into());
                        }
                        if original != Some(pair) {
                            if let Some(d) = basis.discrepancy(pair) {
                                warning.push(d)
                            }
                        }
                    }
                    Evidence::Confirm => {
                        state = State::Confirmed;
                        source = format!("Beleg {}", x.seq)
                    }
                    Evidence::Reject | Evidence::Unknown => {
                        state = State::Open;
                        source = x.action.label().into()
                    }
                    Evidence::Agent(s) => {
                        state = State::Agent;
                        source = s.suggested.show();
                        if s.user_changed {
                            warning.push(
                                "Der Vorschlag wurde vor der Übernahme von Hand korrigiert.".into(),
                            )
                        }
                    }
                }
            }
        }
        if basis.observation.is_some()
            && last.is_some_and(|x| matches!(x.action, Evidence::Adopt { .. }))
        {
            warning.push("Die ursprüngliche Strecke wurde zum Anpassen verwendet. Für eine unabhängige Prüfung neu messen.".into());
        }
        if let Some(t) = original.and_then(|m| basis.discrepancy(m)) {
            warning.push(format!("Feldbuch · {t}"));
        }
        Self {
            basis,
            last,
            state,
            stale,
            source,
            warning: warning.join("\n"),
        }
    }
    pub fn info(&self) -> String {
        let mut lines = vec![];
        if let Some(o) = &self.basis.observation {
            let Segment::Element { initial_mm, .. } = o.segment else {
                return BAD.into();
            };
            lines.push(format!("{} · {} · {}\n{}\n{} · {}\nAufgenommenes Maß   {} ± {} mm\nPlan bei der Aufnahme   {} mm",o.id,o.source.label(),o.role.title(),o.evidence,o.location,o.frame,decimal(o.measured_mm,3),decimal(o.sigma_mm,3),decimal(initial_mm,3)));
            if o.mobile.is_some() {
                lines.push(
                    "Original aus der mobilen Erfassung. Medien im Aufmaß prüfen.".to_owned(),
                );
            }
            if let Some(v) = &o.verification {
                lines.push(format!("Protokoll · {v}"))
            }
        }
        if let Some(t) = self.basis.value.calculation() {
            lines.push(t)
        }
        if let Some(e) = self.last {
            lines.push(format!(
                "Beleg {} · {}{}\n{}\n{}",
                e.seq,
                e.action.label(),
                if self.stale {
                    " · früherer Stand"
                } else {
                    ""
                },
                e.note,
                e.action.description(&e.basis)
            ));
        }
        if lines.is_empty() {
            lines.push("Der Planwert hat noch keinen Beleg. Verdeckte Schichten und unbekannte Baustoffe bleiben Annahmen.".into());
        }
        lines.join("\n\n")
    }
}
impl Basis {
    pub(super) fn discrepancy(&self, (value, sigma): (f64, f64)) -> Option<String> {
        let diff = self.value.numeric()? - value;
        (diff.abs()>sigma+0.0005).then(||format!("Plan {}{} mm gegenüber der Messung. Die Abweichung ist größer als die angegebene Messunsicherheit.",if diff>0.{"+"}else{""},decimal(diff,3)))
    }
    pub(super) fn name(&self) -> &'static str {
        self.field.name(self.subject.kind)
    }
}
