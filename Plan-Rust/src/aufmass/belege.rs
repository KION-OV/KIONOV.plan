//! Aussagen zu einzelnen Eigenschaften eines Bauteils. Referenz, Quelle,
//! vorgeschlagener Wert und der aktuell geplante Wert bleiben getrennt.
//! Ein gespeicherter Messbeleg öffnet niemals eine Ausführungsfreigabe.
use super::*;
use crate::{
    detail::{material::System, Spec},
    kern::Kind,
};
type R<T> = Result<T, String>;
const BAD: &str = "Bauteilbezug, Messquelle oder Verlauf der Eigenschaften ist nicht schlüssig.";
const LIMIT: usize = 100_000;
pub(crate) mod auskunft; // KI-09
mod bericht;
pub(crate) mod dialog;
mod eingabe;
pub(super) mod kontrolle;
pub(crate) mod probe;
mod status;
mod verlauf;
mod vorschlag;
pub(crate) use verlauf::Ledger;
pub(crate) use vorschlag::details;
#[cfg(test)]
mod tests;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Property {
    Length,
    Height,
    Thickness,
    Sill,
    Net,
    Core,
    CoreSize,
    Fibre,
    FibreSize,
    Recess,
    Gap,
}
impl Property {
    fn properties(k: Kind) -> &'static [Self] {
        use Property::*;
        match k {
            Kind::Wall => &[
                Length, Height, Thickness, Net, Core, CoreSize, Fibre, FibreSize,
            ],
            Kind::Window => &[Length, Height, Sill, Net, Recess, Gap],
            Kind::Door => &[Length, Height, Sill, Net],
            Kind::Line | Kind::Dim => &[Length],
            _ => &[],
        }
    }
    fn name(self, k: Kind) -> &'static str {
        match self {
            Self::Length if k.is_opening() => "Breite",
            Self::Length => "Länge",
            Self::Height => "Höhe",
            Self::Thickness => "Wandstärke",
            Self::Sill if k == Kind::Window => "Brüstung",
            Self::Sill => "Schwelle",
            Self::Net if k.is_opening() => "Öffnungsfläche",
            Self::Net => "Nettofläche",
            Self::Core => "Tragschicht",
            Self::CoreSize => "Kerndicke",
            Self::Fibre => "Dämmstoff",
            Self::FibreSize => "Dämmstärke",
            Self::Recess => "Einrückung",
            Self::Gap => "Montagefuge",
        }
    }
    fn allows_distance(self) -> bool {
        !matches!(self, Self::Core | Self::Fibre | Self::Net)
    }
    fn by_spec(self, s: &Spec) -> Option<Value> {
        Some(match self {
            Self::Core => Value::Material(s.material()),
            Self::Fibre => Value::Wood(s.wood),
            Self::CoreSize => Value::from_mm(s.core as f64),
            Self::FibreSize => Value::from_mm(s.insulation as f64),
            Self::Recess => Value::from_mm(s.recess as f64),
            Self::Gap => Value::from_mm(s.gap as f64),
            Self::Thickness => Value::from_mm(s.total() as f64),
            _ => return None,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Subject {
    id: u32,
    key: String,
    kind: Kind,
}
impl Subject {
    fn new(i: &Item, b: &Book) -> Self {
        Self {
            id: i.id,
            key: key(b, i.id),
            kind: i.kind,
        }
    }
    fn valid(&self) -> bool {
        self.id != 0
            && (self.key == format!("item/{}", self.id)
                || self.key.len() == 41
                    && self.key.starts_with('k')
                    && self
                        .key
                        .bytes()
                        .skip(1)
                        .all(|n| n.is_ascii_digit() || matches!(n, b'a'..=b'f')))
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Void {
    item: Subject,
    width: i64,
    height: i64,
    position: [i64; 5],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Value {
    // Längen in ganzen Mikrometern. Flächen werden aus den gespeicherten
    // Kanten neu ermittelt, damit auch der Abzug sichtbar bleibt.
    Size(i64),
    Material(System),
    Wood(bool),
    Area {
        width: i64,
        height: i64,
        cuts: Vec<Void>,
    },
}
fn dimension(x: i64) -> bool {
    (1..=1_000_000_000_000).contains(&x)
}
fn metres(x: f64) -> i64 {
    (x * 1e6).round() as i64
}
fn decimal(n: f64, d: usize) -> String {
    let s = format!("{n:.d$}");
    if s.contains('.') {
        s.trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    } else {
        s
    }
}
impl Value {
    fn from_mm(x: f64) -> Self {
        Self::Size((x * 1e3).round() as i64)
    }
    fn numeric(&self) -> Option<f64> {
        match self {
            Self::Size(n) => Some(*n as f64 / 1000.),
            _ => None,
        }
    }
    fn area(&self) -> Option<f64> {
        match self {
            Self::Area {
                width,
                height,
                cuts,
            } => Some(
                (*width as f64 * *height as f64
                    - cuts
                        .iter()
                        .map(|x| x.width as f64 * x.height as f64)
                        .sum::<f64>())
                    / 1e12,
            ),
            _ => None,
        }
    }
    fn show(&self) -> String {
        match self {
            Self::Material(v) => v.name().into(),
            Self::Wood(v) => if *v { "Holzfaser" } else { "Mineralwolle" }.into(),
            Self::Size(n) => format!("{} mm", decimal(*n as f64 / 1000., 3)),
            Self::Area { .. } => format!("{} m²", decimal(self.area().unwrap(), 5)),
        }
    }
    fn valid(&self, p: Property) -> bool {
        match self {
            Self::Material(_) => p == Property::Core,
            Self::Wood(_) => p == Property::Fibre,
            Self::Size(n) => {
                p.allows_distance() && (dimension(*n) || p == Property::Sill && *n == 0)
            }
            Self::Area {
                width,
                height,
                cuts,
            } => {
                let mut ids = BTreeSet::new();
                p == Property::Net
                    && dimension(*width)
                    && dimension(*height)
                    && cuts.len() <= 50000
                    && cuts.iter().all(|c| {
                        c.item.valid()
                            && c.item.kind.is_opening()
                            && ids.insert(c.item.id)
                            && dimension(c.width)
                            && dimension(c.height)
                    })
                    && self.area().is_some_and(|x| x >= -0.00001)
            }
        }
    }
    fn calculation(&self) -> Option<String> {
        let Self::Area {
            width,
            height,
            cuts,
        } = self
        else {
            return None;
        };
        let m = |x: i64| decimal(x as f64 / 1e6, 6);
        let mut lines = vec![format!(
            "{} m × {} m = {} m²",
            m(*width),
            m(*height),
            decimal(*width as f64 * *height as f64 / 1e12, 5)
        )];
        for v in cuts {
            lines.push(format!(
                "− {} #{}   {} m × {} m",
                crate::app::name(v.item.kind),
                v.item.id,
                m(v.width),
                m(v.height)
            ))
        }
        lines.push(format!("Ergebnis   {}", self.show()));
        Some(lines.join("\n"))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Basis {
    subject: Subject,
    field: Property,
    location: [i64; 5],
    value: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observation: Option<Box<SurveyObservation>>,
}
impl Basis {
    fn validate(&self) -> R<()> {
        if !self.subject.valid()
            || !Property::properties(self.subject.kind).contains(&self.field)
            || !self.value.valid(self.field)
            || self
                .location
                .iter()
                .any(|v| v.unsigned_abs() > 4_000_000_000_000)
        {
            return Err(BAD.into());
        }
        if let Some(o) = &self.observation {
            if self.field != Property::Length
                || !matches!(&o.segment,Segment::Element{id,key,..}if *id==self.subject.id&&key==&self.subject.key)
            {
                return Err(BAD.into());
            }
            o.validate()?;
        }
        Ok(())
    }
    fn pinned(&self) -> bool {
        self.observation.as_ref().is_none_or(
            |o| matches!(&o.segment,Segment::Element{position,..}if *position==self.location),
        )
    }
    fn same(&self, other: &Self) -> bool {
        self.field == other.field && self.subject == other.subject
    }
}
struct Instance<'a> {
    i: &'a Item,
    plan: &'a Doc,
    b: &'a Book,
    level: f64,
    spec: Option<Spec>,
}
impl<'a> Instance<'a> {
    fn from_item(i: &'a Item, plan: &'a Doc, b: &'a Book) -> Self {
        let level = b.house.as_ref().map_or(0., |h| h.z(b.level(i.id)));
        Self::at_level(i, plan, b, level)
    }
    fn at_level(i: &'a Item, plan: &'a Doc, b: &'a Book, level: f64) -> Self {
        let spec = if matches!(i.kind, Kind::Wall | Kind::Window) {
            let mut s = b
                .walls
                .get(&if i.kind == Kind::Wall { i.id } else { i.host })
                .cloned()
                .unwrap_or_else(|| Spec::for_wall((i.thick * 1000.) as f32));
            if i.kind == Kind::Window {
                if let Some(q) = b.windows.get(&i.id) {
                    s.window_from(q)
                }
            }
            Some(s)
        } else {
            None
        };
        Self {
            i,
            plan,
            b,
            level,
            spec,
        }
    }
    fn basis(&self, field: Property) -> Option<Basis> {
        let Self {
            i, plan, b, level, ..
        } = self;
        if !Property::properties(i.kind).contains(&field) {
            return None;
        }
        let width = metres(i.a.dist(i.b));
        let height = metres(i.height);
        let value = match field {
            Property::Length => Value::Size(width),
            Property::Height => Value::Size(height),
            Property::Thickness => Value::Size(metres(i.thick)),
            Property::Sill => Value::Size(metres(i.sill)),
            Property::Net => {
                let mut cuts: Vec<_> = if i.kind.is_opening() {
                    vec![]
                } else {
                    plan.items
                        .iter()
                        .filter(|v| v.host == i.id && v.kind.is_opening())
                        .map(|v| Void {
                            item: Subject::new(v, b),
                            width: metres(v.a.dist(v.b)),
                            height: metres(v.height),
                            position: Segment::position(v, *level),
                        })
                        .collect()
                };
                cuts.sort_by_key(|x| x.item.id);
                Value::Area {
                    width,
                    height,
                    cuts,
                }
            }
            _ => field.by_spec(self.spec.as_ref()?)?,
        };
        let subject = Subject::new(i, b);
        let observation = if field == Property::Length {
            b.survey.observations.iter().find(|o|matches!(&o.segment,Segment::Element{id,key,..}if *id==i.id&&key==&subject.key)).cloned().map(Box::new)
        } else {
            None
        };
        Some(Basis {
            subject,
            field,
            location: Segment::position(i, *level),
            value,
            observation,
        })
    }
}

pub(crate) fn supports(k: Kind) -> bool {
    !Property::properties(k).is_empty()
}
