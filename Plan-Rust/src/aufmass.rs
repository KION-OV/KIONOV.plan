//! Lokales Feldbuch. Beobachtungen bleiben unabhängig von der jeweils
//! aktuellen Modellgeometrie erhalten. Nur die Auswertung folgt dem Modell.
use crate::{
    app::{find, Plan},
    detail::Book,
    kern::{Doc, Item},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) mod belege;
pub(crate) mod bildmass;
mod dialog;
pub(crate) mod kontrollstand;
mod zuordnung;
pub(crate) use dialog::Editor;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Scale,
    Building,
    Detail,
    Fabrication,
}
use Role::*;
impl Role {
    fn title(self) -> &'static str {
        match self {
            Scale => "Skalierung",
            Building => "Kontrolle Gebäude",
            Detail => "Kontrolle Detail",
            Fabrication => "Fertigungsmaß",
        }
    }
    fn limit(self) -> Option<f64> {
        match self {
            Building => Some(20.),
            Detail => Some(5.),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Tape,
    Synthetic,
    Laser,
    Scan,
    Photo,
    Video,
    Mobile,
}
impl Source {
    fn label(self) -> &'static str {
        match self {
            Self::Tape => "Bandmaß",
            Self::Synthetic => "Synthetische Referenz",
            Self::Laser => "Laserdistanz",
            Self::Scan => "Punktwolke",
            Self::Photo => "Foto",
            Self::Video => "Videobild",
            Self::Mobile => "Mobiles Aufmaß",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Segment {
    // Metrischer, lokaler Punktbezug oder frei skalierbarer Rekonstruktionsraum.
    Points {
        a: [f64; 3],
        b: [f64; 3],
        metric: bool,
    },
    // Die dauerhafte Kennung schützt auch beim Löschen und neu Zeichnen.
    Element {
        id: u32,
        key: String,
        initial_mm: f64,
        position: [i64; 5],
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SurveyObservation {
    id: String,
    role: Role,
    source: Source,
    evidence: String,
    location: String,
    frame: String,
    segment: Segment,
    measured_mm: f64,
    sigma_mm: f64,
    // Optionales Vor-Ort-Protokoll. Niemals aus einer Toleranz erzeugen.
    verification: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mobile: Option<zuordnung::Link>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sight: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Survey {
    observations: Vec<SurveyObservation>,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Check {
    Fit,
    Within,
    Moved,
    Outside,
    Uncertain,
    Unscaled,
    Missing,
    Unverified,
    Evidence,
    Used,
    Rejected,
    Sight,
    Confirmed,
}
impl Check {
    fn title(self) -> &'static str {
        match self {
            Self::Fit => "Nur Skalierung",
            Self::Within => "Im Zielbereich",
            Self::Moved => "Lage prüfen",
            Self::Outside => "Nachmessen",
            Self::Uncertain => "Unsicherheit prüfen",
            Self::Unscaled => "Maßstab fehlt",
            Self::Missing => "Bezug fehlt",
            Self::Unverified => "Vor Ort prüfen",
            Self::Evidence => "Beleg prüfen",
            Self::Used => "Zum Anpassen verwendet",
            Self::Rejected => "Beleg zurückgewiesen",
            Self::Sight => "Sicht prüfen",
            Self::Confirmed => "Vor Ort dokumentiert",
        }
    }
    fn attention(self) -> bool {
        !matches!(self, Self::Within | Self::Confirmed | Self::Fit)
    }
}
#[derive(Clone, Debug)]
struct Evaluation {
    scale: Option<f64>,
    predicted_mm: Option<f64>,
    error_mm: Option<f64>,
    state: Check,
}
#[derive(Default)]
struct Accuracy {
    count: usize,
    matching: usize,
    missing: usize,
    p95: Option<f64>,
}
impl Accuracy {
    fn ratio(&self) -> Option<f64> {
        (self.count > 0).then(|| 100. * self.matching as f64 / self.count as f64)
    }
    fn summary(&self) -> String {
        match self.ratio() {
            Some(p) => {
                format!("{} von {} · {:.1} %", self.matching, self.count, p).replace('.', ",")
            }
            None => "Keine unabhängigen Maße".into(),
        }
    }
}
fn valid_label(s: &str, n: usize) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn normalized(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn dist_mm(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]) * 1000.
}
fn key(b: &Book, id: u32) -> String {
    b.identity.key(&format!("item/{id}"))
}
impl Segment {
    fn element(i: &Item, b: &Book) -> Self {
        Self::Element {
            id: i.id,
            key: key(b, i.id),
            position: Self::position(i, b.house.as_ref().map_or(0., |h| h.z(b.level(i.id)))),
            initial_mm: i.a.dist(i.b) * 1000.,
        }
    }
    fn metric(&self) -> bool {
        !matches!(self, Self::Points { metric: false, .. })
    }
    // Die Aufnahmeposition in Mikrometern unterscheidet einen versetzten
    // Einbau von einer weiterhin gültigen Vor-Ort-Kontrolle gleicher Länge.
    fn position(i: &Item, floor: f64) -> [i64; 5] {
        [i.a.x, i.a.y, i.b.x, i.b.y, floor + i.sill].map(|v| (v * 1e6).round() as i64)
    }
    fn canonical(&self, frame: &str) -> String {
        match self {
            Self::Element { key, .. } => format!("e/{key}"),
            Self::Points { a, b, .. } => {
                let q = |x: &[f64; 3]| x.map(|v| (v * 1e6).round() as i64);
                let mut pair = [q(a), q(b)];
                pair.sort();
                format!("p/{frame}/{pair:?}")
            }
        }
    }
}
impl SurveyObservation {
    fn validate(&self) -> Result<(), String> {
        if self.sight.as_ref().is_some_and(|s| {
            !self.image_owned()
                || self.segment.metric()
                || self.role == Scale
                || self.role == Fabrication
                || !valid_label(s, 120)
        }) {
            return Err("Sichtwarnung ohne Kontrollstrecke aus einer Bildfolge.".into());
        }
        if self.image_owned() != self.image_group() {
            return Err("Messgruppen mit Bildraum-Bezug in der Bildfolge verwalten.".into());
        }
        if self.id.is_empty()
            || self.id.len() > 128
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            || !valid_label(&self.evidence, 96)
            || !valid_label(&self.location, 72)
            || !valid_label(&self.frame, 48)
        {
            return Err("Raum, Messgruppe und eindeutigen Beleg angeben.".into());
        }
        if !(0.01..=1.0e9).contains(&self.measured_mm)
            || !(0.001..=100000.).contains(&self.sigma_mm)
        {
            return Err("Ein positives Maß und seine Unsicherheit in Millimetern angeben.".into());
        }
        match &self.segment {
            Segment::Points { a, b, .. } => {
                if !a.iter().chain(b).all(|v| v.abs() <= 1e6) || dist_mm(*a, *b) < 0.01 {
                    return Err("Zwei unterschiedliche räumliche Punkte angeben.".into());
                }
            }
            Segment::Element {
                id,
                key,
                initial_mm,
                ..
            } => {
                if *id == 0 || !valid_label(key, 128) || !(0.01..=1e9).contains(initial_mm) {
                    return Err("Der Bauteilbezug ist ungültig.".into());
                }
            }
        }
        if self.role == Scale && self.segment.metric() {
            return Err(
                "Ein metrischer Plan darf nicht über ein Kontrollmaß umskaliert werden.".into(),
            );
        }
        if let Some(ref note) = self.verification {
            if self.role != Fabrication
                || !self.segment.metric()
                || !valid_label(note, 96)
                || !matches!(self.source, Source::Laser | Source::Tape)
            {
                return Err(
                    "Vor-Ort-Vermerk nur mit separatem Hand- oder Laserdistanzmaß möglich.".into(),
                );
            }
        }
        Ok(())
    }
}
impl Survey {
    pub fn is_empty(&self) -> bool {
        self.observations.is_empty()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.observations.len() > 50000 {
            return Err("Das Feldbuch hat mehr als 50.000 Beobachtungen.".into());
        }
        let mut ids = BTreeSet::new();
        let mut evidence = BTreeSet::new();
        let mut roles = BTreeMap::new();
        let mut frames = BTreeMap::new();
        for o in &self.observations {
            o.validate()?;
            if !ids.insert(&o.id) || !evidence.insert(normalized(&o.evidence)) {
                return Err("Dieser Beleg ist bereits im Feldbuch. Jede Beobachtung braucht einen eigenen Nachweis.".into());
            }
            let frame = normalized(&o.frame);
            if let Some(metric) = frames.insert(frame.clone(), o.segment.metric()) {
                if metric != o.segment.metric() {
                    return Err(
                        "Metrische und unskalierte Daten benötigen getrennte Messgruppen.".into(),
                    );
                }
            }
            let k = o.segment.canonical(&frame);
            if let Some(previous) = roles.insert(k, o.role) {
                if previous == Scale || o.role == Scale {
                    return Err("Die Skalierungsstrecke ist bereits belegt. Zur Kontrolle eine unabhängige Strecke wählen.".into());
                }
                return Err("Diese Strecke ist bereits erfasst. Eine Wiederholung darf die Stichprobe nicht vergrößern.".into());
            }
        }
        Ok(())
    }
    fn add(&mut self, obs: SurveyObservation) -> Result<(), String> {
        self.observations.push(obs);
        if let Err(e) = self.validate() {
            self.observations.pop();
            return Err(e);
        }
        Ok(())
    }
    /// Kleinste Quadrate für einen gemeinsamen Maßstabsfaktor pro Messgruppe.
    /// Die Standardunsicherheit des gemessenen Maßes bestimmt das Gewicht.
    fn scales(&self) -> BTreeMap<String, f64> {
        Self::fit(self.observations.iter())
    }
    fn fit<'a>(obs: impl Iterator<Item = &'a SurveyObservation>) -> BTreeMap<String, f64> {
        let mut terms = BTreeMap::new();
        for o in obs {
            if o.role != Scale {
                continue;
            }
            if let Segment::Points {
                a,
                b,
                metric: false,
            } = o.segment
            {
                let x = dist_mm(a, b) / o.sigma_mm;
                let y = o.measured_mm / o.sigma_mm;
                let sum = terms.entry(normalized(&o.frame)).or_insert((0_f64, 0_f64));
                sum.0 += x * y;
                sum.1 += x * x;
            }
        }
        terms
            .into_iter()
            .filter_map(|(k, (a, b))| {
                let s = a / b;
                (s.is_finite() && s > 0.).then_some((k, s))
            })
            .collect()
    }
    fn evaluate(&self, d: &Doc, b: &Book) -> Vec<Evaluation> {
        let scales = self.scales();
        // Gleiches Bauteilregister für alle Beobachtungen, unabhängig von der Anzahl der Ebenen.
        let mut lookup = rustc_hash::FxHashMap::default();
        for o in &self.observations {
            if let Segment::Element { id, .. } = o.segment {
                lookup.insert(id, None);
            }
        }
        if !lookup.is_empty() {
            for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                let (doc, floor) = b
                    .house
                    .as_ref()
                    .map_or((d, 0.), |h| (h.doc(d, ix), h.z(ix)));
                for i in &doc.items {
                    if let Some(slot) = lookup.get_mut(&i.id) {
                        *slot = Some((i, floor));
                    }
                }
            }
        }
        let used = belege::kontrolle::Used::new(&b.sources);
        self.observations
            .iter()
            .map(|o| {
                let item = match &o.segment {
                    Segment::Element {
                        id, key: stored, ..
                    } if key(b, *id) == *stored => lookup[id],
                    _ => None,
                };
                let mut result = Self::assess(o, &scales, item);
                if item.is_some() {
                    if let Some(reason) = used.get(o) {
                        result.state = reason;
                    }
                }
                result
            })
            .collect()
    }
    fn assess(
        o: &SurveyObservation,
        scales: &BTreeMap<String, f64>,
        item: Option<(&Item, f64)>,
    ) -> Evaluation {
        let scale = if o.segment.metric() {
            Some(1.)
        } else {
            scales.get(&normalized(&o.frame)).copied()
        };
        let length = match o.segment {
            Segment::Points { a, b, .. } => Some(dist_mm(a, b)),
            Segment::Element { .. } => item.map(|(i, _)| i.a.dist(i.b) * 1000.),
        };
        let predicted_mm = length.zip(scale).map(|(x, s)| x * s);
        let error_mm = predicted_mm.map(|v| v - o.measured_mm);
        let state = match error_mm {
            _ if o.sight.is_some() => Check::Sight,
            None if length.is_none() => Check::Missing,
            None => Check::Unscaled,
            Some(_) if o.role == Scale => Check::Fit,
            Some(e) if o.role == Fabrication => {
                let changed = matches!(o.segment,Segment::Element{initial_mm,position,..} if (initial_mm-predicted_mm.unwrap()).abs()>1e-6 || item.map(|(i,f)|Segment::position(i,f))!=Some(position));
                if !changed && o.verification.is_some() && e.abs() <= o.sigma_mm {
                    Check::Confirmed
                } else {
                    Check::Unverified
                }
            }
            Some(e) if e.abs() > o.role.limit().unwrap() + 1e-6 => Check::Outside,
            Some(_) if o.sigma_mm > o.role.limit().unwrap() => Check::Uncertain,
            Some(_) if matches!(o.segment,Segment::Element{position,..} if item.map(|(i,f)|Segment::position(i,f))!=Some(position)) => {
                Check::Moved
            }
            Some(_) => Check::Within,
        };
        Evaluation {
            scale,
            predicted_mm,
            error_mm,
            state,
        }
    }
    fn accuracy(&self, report: &[Evaluation], role: Role) -> Accuracy {
        let mut r = Accuracy::default();
        let mut errors = vec![];
        for (o, v) in self.observations.iter().zip(report) {
            if o.role != role || matches!(v.state, Check::Used | Check::Rejected) {
                continue;
            }
            r.count += 1;
            if v.state == Check::Within {
                r.matching += 1;
            }
            if let Some(err) = v.error_mm {
                errors.push(err.abs());
            } else {
                r.missing += 1;
            }
        }
        errors.sort_by(f64::total_cmp);
        r.p95 = if errors.is_empty() || r.missing > 0 {
            None
        } else {
            Some(errors[(errors.len() * 95).div_ceil(100) - 1])
        };
        r
    }
    /// Nur der lokale Export enthält das Feldbuch. Keine automatische Übermittlung
    /// der Belege, Ortsnamen oder Messeingaben an den Kontodienst.
    pub(crate) fn report_csv(&self, d: &Doc, b: &Book) -> Vec<u8> {
        use crate::kosten::quote;
        let mut s=String::from("\u{feff}Beobachtung;Ort;Messgruppe;Quelle;Beleg;Rolle;Messwert_mm;Unsicherheit_mm;Faktor;Modell_mm;Differenz_mm;Ziel_mm;Status;Vor_Ort;Strecke\r\n");
        let num = |n: Option<f64>| {
            n.map(|x| format!("{x:.6}").replace('.', ","))
                .unwrap_or_default()
        };
        for (o, v) in self.observations.iter().zip(self.evaluate(d, b)) {
            let fields = [
                quote(&o.id),
                quote(&o.location),
                quote(&o.frame),
                quote(o.source.label()),
                quote(&o.evidence),
                quote(o.role.title()),
                num(Some(o.measured_mm)),
                num(Some(o.sigma_mm)),
                num(v.scale),
                num(v.predicted_mm),
                num(v.error_mm),
                num(o.role.limit()),
                quote(v.state.title()),
                quote(o.verification.as_deref().unwrap_or("")),
                quote(&o.segment.canonical(&o.frame)),
            ];
            s.push_str(&fields.join(";"));
            s.push_str("\r\n");
        }
        s.into_bytes()
    }
    pub(crate) fn residence(b: &Book, d: &Doc) -> Result<Self, String> {
        let mut s = Self::default();
        for (id, location, role, measured_mm, evidence) in [
            (121, "Anbau · Nordwand", Building, 4009., "M-01"),
            (122, "Anbau · Ostwand", Building, 5973., "M-02"),
            (125, "Anbau · Ostfenster", Detail, 2803., "M-03"),
            (127, "Übergang zum Haupthaus", Fabrication, 1600., "M-04"),
        ] {
            let i = find(d, id).ok_or("Das Beispielmaß hat keinen Planbezug.")?;
            s.add(SurveyObservation {
                id: format!("WH-{id}"),
                mobile: None,
                sight: None,
                role,
                source: Source::Laser,
                evidence: format!("Übung · {evidence}"),
                location: location.into(),
                frame: "Projekt".into(),
                segment: Segment::element(i, b),
                measured_mm,
                sigma_mm: 2.,
                verification: None,
            })?;
        }
        Ok(s)
    }
}
