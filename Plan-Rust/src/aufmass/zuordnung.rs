//! Erst die bestätigte Zuordnung verknüpft ein mobiles Maß mit der Planung.
//! Ein Name wie „Ostfenster“ allein erzeugt weder einen Treffer noch eine Freigabe.
use super::*;
use crate::aufnahme::{Library, Measure, Role as Purpose, Study};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Link {
    project: String,
    revision: u64,
    measure: String,
}
impl Link {
    fn new(s: &Study, m: &Measure) -> Self {
        Self {
            project: s.data.id.clone(),
            revision: s.data.revision,
            measure: m.id.clone(),
        }
    }
    fn lookup<'a>(&self, library: &'a Library) -> Option<(&'a Study, &'a Measure)> {
        let study = library
            .entries()
            .iter()
            .find(|q| q.data.id == self.project && q.data.revision == self.revision)?;
        let m = study.data.controls.iter().find(|v| v.id == self.measure)?;
        Some((study, m))
    }
    pub(super) fn label(&self, library: &Library) -> String {
        self.lookup(library)
            .map(|(s, m)| format!("{} · R{} · {} – {}", s.data.name, s.data.revision, m.a, m.b))
            .unwrap_or_else(|| "Quellmaß fehlt".into())
    }
    pub(super) fn hash<'a>(&self, library: &'a Library) -> Option<&'a str> {
        let (s, m) = self.lookup(library)?;
        s.hashes.get(m.image.as_ref()?).map(String::as_str)
    }
}
fn role(r: Purpose) -> Role {
    match r {
        Purpose::Scale => Scale,
        Purpose::Control => Building,
        Purpose::Detail => Detail,
        Purpose::Fabrication => Fabrication,
    }
}
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect::<String>().trim().to_owned()
}
fn evidence(s: &Study, m: &Measure) -> String {
    format!(
        "{} · {} · {}",
        cut(&m.evidence, 60),
        &s.data.id[..8],
        &m.id[..12]
    )
}
fn location(s: &Study, m: &Measure) -> String {
    cut(&s.data.place(&m.area), 72)
}
impl Survey {
    pub(crate) fn validate_media(&self, library: &Library) -> Result<(), String> {
        let mut active = BTreeSet::new();
        for v in &self.observations {
            if let Some(link) = &v.mobile {
                let (s, m) = link
                    .lookup(library)
                    .ok_or("Das ursprüngliche mobile Maß fehlt.")?;
                if !active.insert((&link.project, &link.measure))
                    || v.source != Source::Mobile
                    || v.measured_mm != m.mm
                    || v.sigma_mm != m.sigma
                    || v.role != role(m.role)
                    || v.evidence != evidence(s, m)
                    || v.location != location(s, m)
                    || v.verification.is_some()
                {
                    return Err(
                        "Die Zuordnung widerspricht dem unveränderten mobilen Messbeleg.".into(),
                    );
                }
            } else if v.source == Source::Mobile {
                return Err("Mobiler Beleg fehlt.".into());
            }
        }
        Ok(())
    }
    pub(crate) fn linked_measure(&self, s: &Study, m: &Measure) -> Option<String> {
        self.observations.iter().find_map(|o| {
            o.mobile
                .as_ref()
                .and_then(|v| (v.project == s.data.id && v.measure == m.id).then(|| o.id.clone()))
        })
    }
    pub(crate) fn bind_measure(
        &self,
        p: &Plan,
        s: &Study,
        m: &Measure,
        target: u32,
    ) -> Result<Self, String> {
        if m.role == Purpose::Scale {
            return Err("Eine Skalierungsstrecke gehört zur Rekonstruktion. Das metrische Bauteil bleibt unverändert.".into());
        }
        if self.linked_measure(s, m).is_some() {
            return Err("Die Strecke ist schon im Feldbuch. Vor einer Neuzuordnung die vorhandene Zuordnung lösen.".into());
        }
        let doc = p.book.plan(&p.doc, target);
        let item = find(doc, target)
            .filter(|i| {
                matches!(
                    i.kind,
                    crate::kern::Kind::Wall
                        | crate::kern::Kind::Window
                        | crate::kern::Kind::Door
                        | crate::kern::Kind::Line
                        | crate::kern::Kind::Dim
                ) && i.a.dist(i.b) > 0.00001
            })
            .ok_or("Eine Wand, Öffnung, Linie oder Maßlinie wählen.")?;
        let mut next = self.clone();
        next.add(SurveyObservation {
            id: crate::ausgabe::uid(),
            role: role(m.role),
            source: Source::Mobile,
            evidence: evidence(s, m),
            location: location(s, m),
            frame: "Projekt".into(),
            measured_mm: m.mm,
            sigma_mm: m.sigma,
            verification: None,
            segment: Segment::element(item, &p.book),
            mobile: Some(Link::new(s, m)),
            sight: None,
        })?;
        next.validate_media(&p.book.media)?;
        Ok(next)
    }
    pub(super) fn for_plan(&self, p: &Plan) -> Vec<Evaluation> {
        let mut rows = self.evaluate(&p.doc, &p.book);
        for (o, row) in self.observations.iter().zip(&mut rows) {
            if o.mobile
                .as_ref()
                .and_then(|k| k.hash(&p.book.media))
                .is_some_and(|h| !p.recordings.verified(p, h))
            {
                row.state = Check::Evidence;
                row.error_mm = None;
                row.predicted_mm = None;
            }
        }
        rows
    }
}
