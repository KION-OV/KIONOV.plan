use super::*;
pub(super) fn initial(i: usize) -> Form {
    match i {
        1 => Form {
            base: 0.1,
            motion: Motion::Revolve {
                axis: p(-2., 4.),
                inner: 1.55,
                start: 0.75,
                angle: std::f64::consts::PI * 1.5,
            },
        },
        2 => Form {
            base: 0.15,
            motion: Motion::Sweep { offset: 0. },
        },
        _ => Form {
            base: 0.,
            motion: Motion::Extrude {
                height: 0.24,
                offset: p(0., 0.),
            },
        },
    }
}
pub(super) fn kind(f: Form) -> usize {
    match f.motion {
        Motion::Extrude { .. } => 0,
        Motion::Revolve { .. } => 1,
        Motion::Sweep { .. } => 2,
    }
}
pub(super) fn values(f: Form) -> [f64; 8] {
    let mut v = [0.; 8];
    v[0] = f.base * 1000.;
    match f.motion {
        Motion::Extrude { height, offset } => {
            v[1] = 1000. * height;
            v[2] = offset.x * 1000.;
            v[3] = offset.y * 1000.
        }
        Motion::Revolve {
            axis,
            inner,
            start,
            angle,
        } => {
            v[2] = axis.x * 1000.;
            v[3] = axis.y * 1000.;
            v[4] = inner * 1000.;
            v[5] = start.to_degrees();
            v[6] = angle.to_degrees()
        }
        Motion::Sweep { offset } => v[7] = offset * 1000.,
    }
    v
}
pub(super) fn parameters(i: usize) -> &'static [(usize, &'static str)] {
    match i {
        1 => &[
            (0, "Unterkante"),
            (2, "Achse X"),
            (3, "Achse Y"),
            (4, "Innenradius"),
            (5, "Startwinkel"),
            (6, "Drehwinkel"),
        ],
        2 => &[(0, "Unterkante"), (7, "Versatz")],
        _ => &[
            (0, "Unterkante"),
            (1, "Höhe"),
            (2, "Versatz X"),
            (3, "Versatz Y"),
        ],
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::profilbau) struct Inputs {
    pub base: Body,
    pub field: [String; 8],
}
fn strings(fm: Form) -> [String; 8] {
    values(fm).map(|v| f(v, 7))
}
fn input(text: &str, angle: bool) -> R<f64> {
    let mut t = text.trim();
    if angle {
        if let Some(v) = t.strip_suffix('°') {
            t = v.trim()
        }
    } else if let Some(v) = t.strip_suffix("mm") {
        t = v.trim()
    }
    let plain = t.replace('−', "-").replace(',', ".");
    if plain.len() > 24
        || plain.is_empty()
        || !plain
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.'))
    {
        return Err("Eine Dezimalzahl eingeben.".into());
    }
    let n = plain.parse::<f64>().map_err(|_| "Ungültige Zahl.")?;
    if !n.is_finite() || n.abs() > 1e9 {
        return Err("Wert außerhalb des Zeichenbereichs.".into());
    }
    Ok(if angle { n.to_radians() } else { n / 1000. })
}
impl Inputs {
    pub fn from(v: Body) -> Self {
        Self {
            field: strings(v.form),
            base: v,
        }
    }
    pub fn mode(&self) -> usize {
        kind(self.base.form)
    }
    pub fn build(&self) -> R<Body> {
        let mut q = self.base.clone();
        let orig = strings(q.form);
        q.name = q.name.trim().into();
        for &(i, key) in parameters(self.mode()) {
            if self.field[i] == orig[i] {
                continue;
            }
            let n = input(&self.field[i], i == 5 || i == 6).map_err(|v| format!("{key} · {v}"))?;
            if i == 0 {
                q.form.base = n;
                continue;
            }
            match &mut q.form.motion {
                Motion::Extrude { height, offset } => match i {
                    1 => *height = n,
                    2 => offset.x = n,
                    _ => offset.y = n,
                },
                Motion::Revolve {
                    axis,
                    inner,
                    start,
                    angle,
                } => match i {
                    2 => axis.x = n,
                    3 => axis.y = n,
                    4 => *inner = n,
                    5 => *start = n,
                    _ => *angle = n,
                },
                Motion::Sweep { offset } => *offset = n,
            }
        }
        if self.mode() != 2 {
            q.guide = None
        }
        Ok(q)
    }
}
pub(super) fn rail() -> Path {
    let mut l = Path::new(p(8., 11.));
    l.edges = vec![
        Edge::line(p(12., 11.)),
        Edge::arc(p(12. + 2f64.sqrt(), 9. + 2f64.sqrt()), p(14., 9.)),
        Edge::line(p(14., 5.)),
    ];
    l
}
pub(super) fn coping() -> Profile {
    // 420 × 640 mm, ein Kreisbogen im Kopf, runde Durchführung.
    let mut a = Path::new(p(0., 0.64));
    a.edges = vec![
        Edge::line(p(0., 0.21)),
        Edge::arc(p(0.21, 0.), p(0.42, 0.21)),
        Edge::line(p(0.42, 0.64)),
        Edge::line(p(0., 0.64)),
    ];
    Profile {
        outside: a,
        holes: vec![Path::circle(p(0.21, 0.24), 0.085).unwrap()],
    }
}
pub(in crate::profilbau) fn example(i: usize, floor: &str) -> (Body, Vec<(String, Drawing)>) {
    let mut list = vec![];
    let mut drawing = |name: &str, shape: Profile| {
        let id = uid();
        list.push((
            id.clone(),
            Drawing {
                z: 0.,
                title: name.into(),
                floor: floor.to_owned(),
                shape,
                source: None,
            },
        ));
        id
    };
    let (name, sketch) = match i {
        1 => ("Sitzring", drawing("Ringprofil", coping())),
        2 => ("Geschwungener Rand", drawing("Randprofil", coping())),
        _ => (
            "Terrasse mit Schacht",
            drawing(
                "Terrassenkontur",
                crate::profil::niche().transform(|v| v + p(0.8, 8.5)),
            ),
        ),
    };
    let guide = (i == 2).then(|| drawing("Gartenkante", Profile::new(rail())));
    (
        Body {
            name: name.into(),
            purpose: Purpose::default(),
            sketch,
            guide,
            form: initial(i),
            origin: None,
        },
        list,
    )
}
