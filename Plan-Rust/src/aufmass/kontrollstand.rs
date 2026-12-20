//! Getrennte Prüfung von Bestandsmodell, Anschlussdetail und Fertigungsmaß.
//! Eine Freigabe gilt nur für die gewählte Kategorie, Messgruppe und Datenbasis.
use super::*;
use crate::{ausgabe, folgen::checksum};
use std::path::PathBuf;
mod bericht;
pub(crate) mod dialog;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
type R<T> = Result<T, String>;
const ROLES: [Role; 3] = [Building, Detail, Fabrication];
fn index(role: Role) -> usize {
    match role {
        Building => 0,
        Detail => 1,
        Fabrication => 2,
        Scale => 3,
    }
}
fn name(role: Role) -> &'static str {
    match role {
        Building => "Gebäude",
        Detail => "Detail",
        Fabrication => "Fertigung",
        Scale => "Skalierung",
    }
}
fn n(x: f64) -> String {
    format!("{x:.3}")
        .replace('.', ",")
        .trim_end_matches('0')
        .trim_end_matches(',')
        .to_string()
}
fn mm(x: Option<f64>) -> String {
    x.map_or("–".into(), |v| format!("{} mm", n(v)))
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    role: Role,
    group: Option<String>,
}
impl Selection {
    fn title(&self) -> String {
        format!(
            "{} · {}",
            name(self.role),
            self.group.as_deref().unwrap_or("Alle Messgruppen")
        )
    }
    fn contains(&self, o: &SurveyObservation) -> bool {
        self.group
            .as_ref()
            .is_none_or(|a| normalized(&o.frame) == normalized(a))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Counts {
    tests: usize,
    matching: usize,
    not_ready: usize,
    retired: usize,
    above: usize,
    p95: Option<f64>,
    largest: Option<f64>,
}
impl Counts {
    fn enough(&self, role: Role) -> bool {
        self.tests > 0
            && self.not_ready == 0
            && self.retired == 0
            && if role == Fabrication {
                self.matching == self.tests
            } else {
                self.matching * 100 >= self.tests * 95
            }
    }
    fn reason(&self, role: Role) -> String {
        if self.retired == 1 {
            return "Den verwendeten oder verworfenen Beleg durch eine unabhängige Messung ersetzen.".into();
        }
        if self.retired > 0 {
            return format!(
                "Unabhängig nachmessen. {} verwendete oder verworfene Belege ersetzen.",
                self.retired
            );
        }
        if self.tests == 0 {
            return "Keine unabhängige Kontrolle vorhanden.".into();
        }
        if self.not_ready == 1 {
            return if role == Fabrication {
                "Ein Vor-Ort-Nachweis fehlt.".into()
            } else {
                "Eine Kontrolle fehlt oder ist unsicher.".into()
            };
        }
        if self.not_ready > 0 {
            return if role == Fabrication {
                format!("Vor-Ort-Nachweis für {} Maße offen.", self.not_ready)
            } else {
                format!("{} Kontrollen fehlen oder sind unsicher.", self.not_ready)
            };
        }
        if self.matching * 100 < self.tests * 95 {
            if self.above == 1 {
                return "Das 95-%-Ziel ist verfehlt. Ein Maß liegt außerhalb.".into();
            }
            return format!(
                "Das 95-%-Ziel ist verfehlt. {} Maße liegen außerhalb.",
                self.above
            );
        }
        if self.above > 0 {
            if self.above == 1 {
                return "95-%-Ziel erreicht. Eine Abweichung nachmessen.".into();
            }
            return format!(
                "95-%-Ziel erreicht. {} Abweichungen bleiben einzeln nachzumessen.",
                self.above
            );
        }
        if role == Fabrication {
            "Alle Vor-Ort-Vermerke liegen vor. Maße einzeln prüfen.".into()
        } else {
            "Alle Kontrollmaße liegen im Zielbereich.".into()
        }
    }
    fn text(&self) -> String {
        if self.tests == 0 {
            "Keine Kontrollmaße".into()
        } else {
            format!(
                "{} von {}    ·    {} %",
                self.matching,
                self.tests,
                n(self.matching as f64 * 100. / self.tests as f64)
            )
        }
    }
    fn valid(&self) -> bool {
        self.tests <= 50000
            && self.not_ready <= self.tests
            && self.retired <= 50000
            && self.matching <= self.tests
            && self.above <= self.tests
            && self.matching + self.not_ready + self.above == self.tests
            && [self.p95, self.largest]
                .into_iter()
                .flatten()
                .all(|v| v.is_finite() && v >= 0.)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    part: Selection,
    count: Counts,
    fingerprint: String,
    scales: usize,
    name: String,
    date: String,
    note: String,
    seq: u32,
    previous: String,
    proof: String,
}
impl Receipt {
    fn number(&self) -> R<String> {
        checksum(&(
            1u8,
            self.seq,
            &self.previous,
            &self.part,
            &self.count,
            self.scales,
            &self.fingerprint,
            &self.name,
            &self.date,
            &self.note,
        ))
    }
    fn valid(&self) -> bool {
        self.part.role != Scale
            && self.part.group.as_ref().is_none_or(|g| valid_label(g, 48))
            && self.scales <= 50000
            && self.count.valid()
            && self.count.enough(self.part.role)
            && self.fingerprint.len() == 64
            && self.fingerprint.bytes().all(|c| c.is_ascii_hexdigit())
            && valid_label(&self.name, 96)
            && valid_label(&self.note, 240)
            && ausgabe::date_ok(&self.date)
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Register(Vec<Receipt>);
impl Register {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self) -> R<()> {
        if self.0.len() > 5000 {
            return Err("Das Prüfprotokoll ist voll.".into());
        }
        let mut tail = "";
        for (i, q) in self.0.iter().enumerate() {
            if !q.valid() || q.seq as usize != i + 1 || q.previous != tail || q.number()? != q.proof
            {
                return Err(format!(
                    "Prüfprotokoll der Maßkontrolle ab Eintrag {} beschädigt.",
                    i + 1
                ));
            }
            tail = &q.proof;
        }
        Ok(())
    }
    fn last(&self, s: &Selection) -> Option<&Receipt> {
        self.0.iter().rev().find(|q| q.part == *s)
    }
    fn tail(&self) -> &str {
        self.0.last().map_or("", |x| x.proof.as_str())
    }
}
#[derive(Clone, Debug, Serialize)]
struct Record {
    obs: SurveyObservation,
    check: Check,
    factor: Option<f64>,
    predicted_mm: Option<f64>,
    error_mm: Option<f64>,
    // Modellabgriff in Metern, auch bei gleich langer verschobener Strecke.
    current: Option<[[f64; 3]; 2]>,
    moved: bool,
    duplicate: bool,
}
impl Record {
    fn unresolved(&self) -> bool {
        self.moved || self.duplicate || self.check.attention()
    }
    fn status(&self) -> &'static str {
        if self.duplicate {
            "Strecke doppelt"
        } else if matches!(self.check, Check::Rejected | Check::Used | Check::Evidence) {
            self.check.title()
        } else if self.moved {
            "Lage prüfen"
        } else {
            self.check.title()
        }
    }
    fn next(&self) -> &'static str {
        if self.duplicate {
            return "Diese Endpunkte sind mehrfach belegt. Ein eigenes Kontrollmaß an einer anderen Stelle aufnehmen.";
        }
        if self.moved && !matches!(self.check, Check::Used | Check::Rejected) {
            return "Die Strecke hat ihre Lage geändert. Erneut messen und im Feldbuch die neue Lage bestätigen.";
        }
        match self.check{
            Check::Missing=>"Das Bauteil fehlt oder wurde ersetzt. Die alte Kennung nicht auf ein neues Objekt übertragen.",
            Check::Unscaled=>"Zuerst einen eigenen Maßstab in derselben Messgruppe festlegen.",
            Check::Evidence=>"Originalaufnahme unter Aufnahmen prüfen. Keine Bestätigung mit fehlendem Beleg.",
            Check::Sight=>"Endpunkte in der Bildfolge identifizieren und vor Ort nachmessen.",
            Check::Used|Check::Rejected=>"Mit einem neuen Beleg unabhängig nachmessen. Den bisherigen Beleg im Bauteilverlauf aufbewahren.",
            Check::Uncertain=>"Die Unsicherheit überschreitet das Ziel. Die Strecke genauer messen.",
            Check::Outside=>"Strecke und Bezugspunkte vor Ort nachmessen. Falls nötig das Modell anpassen und unabhängig erneut prüfen.",
            Check::Unverified=>"Dieses Maß vor Ort separat mit Bandmaß oder Laser prüfen und einen eigenen Prüfvermerk dokumentieren.",
            Check::Confirmed=>"Vor-Ort-Vermerk mit dem Original prüfen. Die Fertigung benötigt eine eigene Fachfreigabe.",
            Check::Moved=>"Die Strecke liegt jetzt an einer anderen Stelle. Diese Lage neu messen.",
            Check::Within=>"Keine Nachmessung aus dieser Stichprobe erforderlich.",
            Check::Fit=>"Dieser Bezug dient nur zur Skalierung. Er zählt nicht zur unabhängigen Kontrolle.",
        }
    }
}
#[derive(Clone, Debug, Serialize)]
struct RecordSet {
    part: Selection,
    rows: Vec<Record>,
    scales: Vec<Record>,
    count: Counts,
    fingerprint: String,
    last: Option<Receipt>,
    synthetic: bool,
}
impl RecordSet {
    fn approved(&self) -> bool {
        self.count.enough(self.part.role)
            && self
                .last
                .as_ref()
                .is_some_and(|a| a.fingerprint == self.fingerprint)
    }
    fn status(&self) -> &'static str {
        if self.approved() {
            "Bestätigt"
        } else if self.last.is_some() {
            "Prüfstand veraltet"
        } else if self.count.enough(self.part.role) {
            "Prüfbar"
        } else {
            "Nicht freigabefähig"
        }
    }
}
#[derive(Clone, Debug, Serialize)]
struct Study {
    tests: [RecordSet; 3],
    groups: Vec<String>,
    group: Option<String>,
    base: String,
}
impl Study {
    fn new(p: &Plan, group: Option<String>) -> R<Self> {
        let b = &p.book;
        let s = &b.survey;
        s.validate()?;
        s.validate_media(&b.media)?;
        let mut positions = BTreeMap::new();
        for o in &s.observations {
            if let Segment::Element { id, .. } = o.segment {
                positions.insert(id, None);
            }
        }
        if !positions.is_empty() {
            for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                let z = b.house.as_ref().map_or(0., |h| h.z(ix));
                for i in &b.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix)).items {
                    if let Some(q) = positions.get_mut(&i.id) {
                        *q = Some((i, z))
                    }
                }
            }
        }
        let mut labels = BTreeMap::new();
        let mut points = Vec::new();
        let mut locations = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (o, v) in s.observations.iter().zip(s.for_plan(p)) {
            let frame = normalized(&o.frame);
            labels
                .entry(frame.clone())
                .or_insert_with(|| o.frame.clone());
            let (current, moved, context) = match &o.segment {
                Segment::Element {
                    id,
                    key: stored,
                    position,
                    ..
                } if key(b, *id) == *stored => {
                    if let Some((i, z)) = positions[id] {
                        (
                            Some([[i.a.x, i.a.y, z + i.sill], [i.b.x, i.b.y, z + i.sill]]),
                            Segment::position(i, z) != *position,
                            "projekt".into(),
                        )
                    } else {
                        (None, false, String::new())
                    }
                }
                Segment::Element { .. } => (None, false, String::new()),
                Segment::Points { a, b, .. } => (Some([*a, *b]), false, frame.clone()),
            };
            // Ein numerisch identisches Punktepaar und ein Maß am Bauteil
            // zählen auch bei umgekehrter Achse nur einmal.
            if let Some([a, b]) = current {
                let key = Segment::Points {
                    a,
                    b,
                    metric: o.segment.metric(),
                }
                .canonical(&context);
                if let Some(idx) = locations.insert(key, points.len()) {
                    seen.insert(idx);
                    seen.insert(points.len());
                }
            }
            points.push(Record {
                obs: o.clone(),
                factor: v.scale,
                predicted_mm: v.predicted_mm,
                error_mm: v.error_mm,
                check: v.state,
                current,
                moved,
                duplicate: false,
            });
        }
        for i in seen {
            points[i].duplicate = true;
        }
        let group = match group {
            Some(x) => Some(
                labels
                    .get(&normalized(&x))
                    .cloned()
                    .ok_or("Die Messgruppe fehlt. Bitte neu prüfen.")?,
            ),
            None => None,
        };
        let build = |role: Role| -> R<RecordSet> {
            let part = Selection {
                role,
                group: group.clone(),
            };
            let mut rows: Vec<_> = points
                .iter()
                .filter(|v| v.obs.role == role && part.contains(&v.obs))
                .cloned()
                .collect();
            let frames = rows
                .iter()
                .filter(|v| !v.obs.segment.metric())
                .map(|v| normalized(&v.obs.frame))
                .collect::<BTreeSet<_>>();
            let mut scales = points
                .iter()
                .filter(|v| v.obs.role == Scale && frames.contains(&normalized(&v.obs.frame)))
                .cloned()
                .collect::<Vec<_>>();
            scales.sort_by(|x, y| x.obs.id.cmp(&y.obs.id));
            rows.sort_by(|a, b| (!a.unresolved(), &a.obs.id).cmp(&(!b.unresolved(), &b.obs.id)));
            let mut count = Counts {
                tests: 0,
                matching: 0,
                retired: 0,
                not_ready: 0,
                above: 0,
                p95: None,
                largest: None,
            };
            let mut values = Vec::new();
            for r in &rows {
                if matches!(r.check, Check::Used | Check::Rejected) {
                    count.retired += 1;
                    continue;
                }
                count.tests += 1;
                if let Some(q) = r.error_mm {
                    values.push(q.abs())
                }
                if r.moved || r.duplicate || role.limit().is_some_and(|v| r.obs.sigma_mm > v) {
                    count.not_ready += 1;
                } else {
                    match r.check {
                        Check::Confirmed if role == Fabrication => count.matching += 1,
                        Check::Within if role != Fabrication => count.matching += 1,
                        Check::Outside if role != Fabrication => count.above += 1,
                        _ => count.not_ready += 1,
                    }
                }
            }
            if !values.is_empty() && values.len() == count.tests {
                values.sort_by(f64::total_cmp);
                count.p95 = Some(values[(values.len() * 95).div_ceil(100) - 1]);
                count.largest = values.last().copied();
            }
            let fingerprint = checksum(&(1u8, &b.meta.uid, &part, &rows, &scales, &count))?;
            let last = b.inspections.last(&part).cloned();
            let synthetic = rows.iter().chain(scales.iter()).any(|q| {
                q.obs.source == Source::Synthetic
                    || normalized(&q.obs.evidence).starts_with("übung")
            });
            Ok(RecordSet {
                part,
                rows,
                scales,
                count,
                last,
                fingerprint,
                synthetic,
            })
        };
        Ok(Self {
            tests: [build(Building)?, build(Detail)?, build(Fabrication)?],
            groups: labels.into_values().collect(),
            group,
            base: b.inspections.tail().into(),
        })
    }
}
#[derive(Clone)]
pub(crate) struct Request {
    selected: Selection,
    previous: String,
    fingerprint: String,
    name: String,
    date: String,
    note: String,
    export: Option<PathBuf>,
}
impl Request {
    fn new(
        a: &Study,
        r: Role,
        name: &str,
        date: &str,
        note: &str,
        export: Option<PathBuf>,
    ) -> R<Self> {
        let q = &a.tests[index(r)];
        if export.is_none() {
            if !q.count.enough(r) {
                return Err(q.count.reason(r));
            }
            if q.approved() {
                return Err("Dieser Stand ist bereits bestätigt.".into());
            }
            if !valid_label(name.trim(), 96)
                || !valid_label(note.trim(), 240)
                || !ausgabe::date_ok(date)
            {
                return Err(
                    "Name, Datum im Format JJJJ-MM-TT und einen Prüfvermerk angeben.".into(),
                );
            }
        }
        Ok(Self {
            selected: q.part.clone(),
            previous: a.base.clone(),
            fingerprint: q.fingerprint.clone(),
            name: name.trim().into(),
            date: date.into(),
            note: note.trim().into(),
            export,
        })
    }
    pub fn operation(&self) -> &'static str {
        if self.export.is_some() {
            "Kontrollbericht speichern"
        } else {
            "Maßkontrolle bestätigen"
        }
    }
    pub fn run(&self, p: &mut Plan) -> R<String> {
        p.require_evidence()?;
        let a = Study::new(p, self.selected.group.clone())?;
        let r = self.selected.role;
        let q = &a.tests[index(r)];
        if q.fingerprint != self.fingerprint || a.base != self.previous {
            return Err(
                "Stand, Belege oder Kontrollumfang haben sich geändert. Bitte neu prüfen.".into(),
            );
        }
        if let Some(dir) = &self.export {
            let path = ausgabe::save_folder(dir, "Masskontrolle", bericht::files(q)?)?;
            return Ok(format!("Kontrollbericht in {}", path.display()));
        }
        if !q.count.enough(r) || q.approved() {
            return Err("Der Stand ist nicht für diese Übernahme offen.".into());
        }
        let mut b = p.book.clone();
        let mut slip = Receipt {
            part: q.part.clone(),
            count: q.count.clone(),
            fingerprint: q.fingerprint.clone(),
            scales: q.scales.len(),
            name: self.name.clone(),
            date: self.date.clone(),
            note: self.note.clone(),
            seq: (b.inspections.0.len() + 1) as u32,
            previous: self.previous.clone(),
            proof: String::new(),
        };
        slip.proof = slip.number()?;
        b.inspections.0.push(slip);
        b.inspections.validate()?;
        p.try_commit_all(p.doc.clone(), b, false)?;
        Ok(format!(
            "{} intern bestätigt. Strg+Z im Plan nimmt den Schritt zurück.",
            q.part.title()
        ))
    }
}
