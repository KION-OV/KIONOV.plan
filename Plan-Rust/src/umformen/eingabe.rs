use super::*;
pub(super) const NAMES: [&str; 5] = ["Drehen", "Spiegeln", "Strecken", "Teilen", "Verlängern"];
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Inputs {
    pub mode: usize,
    pub copy: bool,
    pub linked: bool,
    pub start: bool,
    pub fields: [String; 8],
}
fn exact(v: f64) -> String {
    let n = (v * 1e8).round() / 1e8;
    (if (n - v).abs() < 1e-10 { n } else { v })
        .to_string()
        .replace('.', ",")
}
fn numeric(t: &str, angle: bool) -> R<f64> {
    let s = t.trim().to_lowercase().replace(',', ".").replace('−', "-");
    let (main, factor) = if angle {
        if let Some(q) = s.strip_suffix("rad") {
            (q, 1.)
        } else if let Some(q) = s.strip_suffix("gon") {
            (q, std::f64::consts::PI / 200.)
        } else {
            (
                s.trim_end_matches('°').trim_end_matches("grad"),
                std::f64::consts::PI / 180.,
            )
        }
    } else if let Some(q) = s.strip_suffix("mm") {
        (q, 0.001)
    } else if let Some(q) = s.strip_suffix("cm") {
        (q, 0.01)
    } else if let Some(q) = s.strip_suffix('m') {
        (q, 1.)
    } else {
        (s.as_str(), 0.001)
    };
    let v = main
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 1e10)
        .ok_or("Bitte eine gültige Zahl eingeben.")?;
    Ok(v * factor)
}
impl Inputs {
    pub fn from(b: &Basis, linked: bool, mode: usize) -> Self {
        let first = b.first();
        let a = first.a;
        let end = first.b;
        let size = len(first);
        let pad = (size * 0.09).clamp(0.1, 0.6);
        let mut v = Self {
            mode,
            copy: false,
            linked,
            start: false,
            fields: Default::default(),
        };
        v.set(0, if mode == 0 { 30. } else { 90. });
        v.point(
            1,
            if mode == 2 {
                end - Pt::new(pad, pad)
            } else {
                a
            },
        );
        v.point(3, end + Pt::new(pad, pad));
        v.point(5, Pt::new(0.25, 0.));
        v.set(7, if mode == 3 { size * 0.5 } else { 0.25 });
        v
    }
    pub fn set(&mut self, k: usize, m: f64) {
        self.fields[k] = exact(if k == 0 { m } else { m * 1000. });
    }
    pub fn read(&self, k: usize) -> R<f64> {
        numeric(&self.fields[k], k == 0)
    }
    pub fn point(&mut self, k: usize, q: Pt) {
        self.set(k, q.x);
        self.set(k + 1, q.y);
    }
    pub fn pair(&self, k: usize) -> R<Pt> {
        Ok(Pt::new(self.read(k)?, self.read(k + 1)?))
    }
    pub fn adopt(&mut self, act: Act) {
        self.copy = act.copying();
        match act {
            Act::Map { op, .. } => match op {
                Change::Rotate { center, angle } => {
                    self.mode = 0;
                    self.point(1, pos(center));
                    self.set(0, angle.to_degrees())
                }
                Change::Reflect { through, bearing } => {
                    self.mode = 1;
                    self.point(1, pos(through));
                    self.set(0, bearing.to_degrees())
                }
                Change::Stretch { a, b, delta } => {
                    self.mode = 2;
                    self.point(1, pos(a));
                    self.point(3, pos(b));
                    self.point(5, pos(delta))
                }
            },
            Act::Split { at } => {
                self.mode = 3;
                self.set(7, at)
            }
            Act::Extend { delta, start } => {
                self.mode = 4;
                self.start = start;
                self.set(7, delta)
            }
        }
    }
    pub fn request(&self) -> R<Request> {
        let op = match self.mode {
            0 => Some(Change::Rotate {
                center: xy(self.pair(1)?),
                angle: self.read(0)?,
            }),
            1 => Some(Change::Reflect {
                through: xy(self.pair(1)?),
                bearing: self.read(0)?,
            }),
            2 => Some(Change::Stretch {
                a: xy(self.pair(1)?),
                b: xy(self.pair(3)?),
                delta: xy(self.pair(5)?),
            }),
            _ => None,
        };
        let act = if let Some(op) = op {
            Act::Map {
                op,
                copy: self.mode <= 1 && self.copy,
            }
        } else if self.mode == 3 {
            Act::Split { at: self.read(7)? }
        } else {
            Act::Extend {
                delta: self.read(7)?,
                start: self.start,
            }
        };
        Ok(Request {
            act,
            linked: self.linked && !act.copying() && self.mode != 3,
        })
    }
}
