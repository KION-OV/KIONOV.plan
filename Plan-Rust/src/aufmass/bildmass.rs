//! Bezug von Messstrecken auf eine konkrete Rekonstruktion. Die Rollen,
//! Gewichte und Grenzwerte kommen aus dem Feldbuch.
use super::*;
use aufmasskern::raumlage::{Solution, Visibility};
type R<T> = Result<T, String>;
const PREFIX: &str = "bildmass-";
const GROUP: &str = "Bildraum · ";
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Purpose {
    #[default]
    Scale,
    Building,
    Detail,
}
impl Purpose {
    pub(crate) fn label(self) -> &'static str {
        self.role().title()
    }
    fn role(self) -> Role {
        match self {
            Self::Scale => Scale,
            Self::Building => Building,
            Self::Detail => Detail,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reading {
    /// Sichtbare Raumpunktnummern, beginnend mit eins.
    pub ends: [usize; 2],
    pub purpose: Purpose,
    pub laser: bool,
    #[serde(default)]
    pub synthetic: bool,
    pub mm: f64,
    pub sigma: f64,
    pub evidence: String,
}
impl Default for Reading {
    fn default() -> Self {
        Self {
            ends: [0, 0],
            purpose: Purpose::Scale,
            laser: true,
            synthetic: false,
            mm: 0.,
            sigma: 2.,
            evidence: String::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Row {
    pub mm: Option<f64>,
    pub error: Option<f64>,
    pub status: &'static str,
    pub warning: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sight: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ResultSet {
    pub scale: Option<f64>,
    pub rows: Vec<Row>,
    pub references: usize,
    pub controls: usize,
    pub within: usize,
    #[serde(skip)]
    pub(crate) field: Survey,
}
impl ResultSet {
    pub(crate) fn short(&self) -> String {
        match self.scale {
            Some(k) => format!(
                "Basis {:.2} mm · {} zur Skalierung · {} von {} Kontrollen im Ziel",
                k * 1000.,
                self.references,
                self.within,
                self.controls
            )
            .replace('.', ","),
            None => format!("Ohne Maßstab · {} Kontrollstrecken", self.controls),
        }
    }
}
/// Die Messgruppen können keine zweite, frei bearbeitete Skalierung erhalten.
impl Survey {
    pub(crate) fn same_photos(&self, other: &Self) -> bool {
        self.observations
            .iter()
            .filter(|o| o.image_owned())
            .eq(other.observations.iter().filter(|o| o.image_owned()))
    }
    pub(crate) fn replace_photos(&mut self, fields: impl IntoIterator<Item = Survey>) -> R<()> {
        let mut next = self.clone();
        next.observations.retain(|o| !o.image_owned());
        for field in fields {
            next.observations.extend(field.observations);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
}
impl SurveyObservation {
    pub(super) fn image_owned(&self) -> bool {
        self.id.starts_with(PREFIX)
    }
    pub(super) fn image_group(&self) -> bool {
        normalized(&self.frame).starts_with("bildraum · ")
    }
}
pub(crate) fn evaluate(
    key: &str,
    s: &Solution,
    flags: &[Visibility],
    items: &[Reading],
) -> R<ResultSet> {
    if items.is_empty() {
        return Ok(ResultSet::default());
    }
    if items.len() > 512
        || key.len() != 64
        || !key.bytes().all(|b| b.is_ascii_hexdigit())
        || flags.len() != s.points.len()
    {
        return Err("Raumpunkte und Maßbelege sind unvollständig oder zu umfangreich.".into());
    }
    let frame = format!("{GROUP}{}", &key[..28]);
    let mut field = Survey::default();
    for r in items {
        let [a, b] = r.ends;
        if a == 0 || b == 0 || a == b || a > s.points.len() || b > s.points.len() {
            return Err("Zwei verschiedene Raumpunkte als A und B markieren.".into());
        }
        let flagged = [a, b]
            .into_iter()
            .filter(|n| !flags[*n - 1].good())
            .map(|n| format!("Punkt {n} · {}", flags[n - 1].label()))
            .collect::<Vec<_>>();
        let sight = (!flagged.is_empty()).then(|| flagged.join(" / "));
        // Eine bestehende Kontrollstrecke mit neu erkanntem Tiefensprung
        // bleibt prüfbar, beeinflusst weder die Skalierung noch die Erfolgszahl.
        if sight.is_some()
            && (r.purpose == Purpose::Scale
                || [a, b].iter().any(|n| s.points[*n - 1].views.len() < 3))
        {
            return Err(format!("Strecke {a}–{b} · Die Endpunkte benötigen mindestens drei Ansichten ohne Sichtwarnung. Messung prüfen."));
        }
        let pos = |n: usize| s.points[n - 1].xyz;
        let segment = Segment::Points {
            a: pos(a),
            b: pos(b),
            metric: false,
        };
        field.observations.push(SurveyObservation {
            id: format!("{PREFIX}{key}-{}-{}", a.min(b), a.max(b)),
            role: r.purpose.role(),
            evidence: r.evidence.clone(),
            source: if r.synthetic {
                Source::Synthetic
            } else if r.laser {
                Source::Laser
            } else {
                Source::Tape
            },
            location: format!("Raumpunkt {a} – {b}"),
            frame: frame.clone(),
            segment,
            measured_mm: r.mm,
            sigma_mm: r.sigma,
            verification: None,
            mobile: None,
            sight,
        });
    }
    field.validate()?;
    let factors = field.scales();
    let scale = factors.get(&normalized(&frame)).copied();
    if scale.is_some_and(|k| !(1.0e-5..=10000.).contains(&k)) {
        return Err("Maßstab unplausibel. Einheiten und Punktwahl prüfen.".into());
    }
    let mut outcome = ResultSet {
        scale,
        ..Default::default()
    };
    for o in &field.observations {
        let v = Survey::assess(o, &factors, None);
        if o.role == Scale {
            outcome.references += 1
        } else {
            outcome.controls += 1;
            outcome.within += usize::from(v.state == Check::Within);
        }
        let conflict = o.role == Scale && v.error_mm.is_some_and(|x| x.abs() > 3. * o.sigma_mm);
        outcome.rows.push(Row {
            mm: v.predicted_mm,
            error: v.error_mm,
            status: if conflict {
                "Passmaß prüfen"
            } else {
                v.state.title()
            },
            warning: conflict || v.state.attention(),
            sight: o.sight.clone(),
        });
    }
    outcome.field = field;
    Ok(outcome)
}
