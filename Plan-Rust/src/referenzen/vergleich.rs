use super::{
    modell::{Element, Model, Value},
    norm, sub, References, V,
};
use std::collections::{BTreeSet, HashMap};
pub(super) const NEW: u8 = 1;
pub(super) const GONE: u8 = 2;
pub(super) const LOCATION: u8 = 4;
pub(super) const FORM: u8 = 8;
pub(super) const TYPE: u8 = 16;
pub(super) const PROPS: u8 = 32;
pub(super) const PARTIAL: u8 = 64;
pub(super) const MODIFIED: u8 = LOCATION | FORM | TYPE | PROPS;
pub(super) struct Row {
    pub guid: String,
    pub name: String,
    pub flags: u8,
    pub delta: V,
    pub info: Vec<String>,
}
impl Row {
    pub fn status(&self) -> String {
        let mut words = vec![];
        for (flag, text) in [
            (NEW, "Neu"),
            (GONE, "Entfallen"),
            (LOCATION, "Lage"),
            (FORM, "Form"),
            (TYPE, "Typ"),
            (PROPS, "Werte"),
            (PARTIAL, "Ohne Netz"),
        ] {
            if self.flags & flag != 0 {
                words.push(text)
            }
        }
        if words.is_empty() {
            "Gleich".into()
        } else {
            words.join(" · ")
        }
    }
}
// Nicht die Nummerierung und Reihenfolge der STEP-Entitäten vergleichen.
// Punkte werden in einem lokalen Raster mit allen Nachbarzellen abgeglichen,
// damit Rundung an einer Zellgrenze keine Änderung erzeugt.
fn covered(a: &[V], b: &[V], tol: f64) -> bool {
    let key = |v: V| v.map(|n| (n / tol).floor() as i64);
    let mut bins = HashMap::<[i64; 3], Vec<V>>::new();
    for &p in b {
        bins.entry(key(p)).or_default().push(p)
    }
    'points: for &p in a {
        let [x, y, z] = key(p);
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for k in z - 1..=z + 1 {
                    if bins
                        .get(&[i, j, k])
                        .is_some_and(|group| group.iter().any(|&q| norm(sub(p, q)) <= tol))
                    {
                        continue 'points;
                    }
                }
            }
        }
        return false;
    }
    true
}
// Ein schräg geschnittener Fensterdurchbruch darf zusätzliche Eckpunkte auf
// einer unveränderten Fläche erzeugen. Bei anders zerlegten Netzen prüfen wir
// deshalb Stützpunkte und Flächenmitten gegen die Gegendreiecke.
fn surface(a: &Element, b: &Element, tol: f64) -> bool {
    let dot = |u: V, v: V| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let local = |obj: &Element, p: V| {
        obj.pose
            .unwrap_or_default()
            .axes
            .map(|u| dot(sub(p, obj.center), u))
    };
    let target = b
        .tri
        .iter()
        .map(|t| t.map(|v| local(b, v)))
        .collect::<Vec<_>>();
    let on = |p: V, [x, y, z]: [V; 3]| {
        let u = sub(y, x);
        let v = sub(z, x);
        let w = sub(p, x);
        let (uu, vv, uv, wu, wv) = (dot(u, u), dot(v, v), dot(u, v), dot(w, u), dot(w, v));
        let det = uu * vv - uv * uv;
        if det > 1e-22 {
            let r = (vv * wu - uv * wv) / det;
            let s = (uu * wv - uv * wu) / det;
            if r >= 0. && s >= 0. && r + s <= 1. {
                return norm(std::array::from_fn(|k| w[k] - u[k] * r - v[k] * s)) <= tol;
            }
        }
        [(x, y), (y, z), (z, x)].iter().any(|&(first, last)| {
            let dir = sub(last, first);
            let q = sub(p, first);
            let t = (dot(q, dir) / dot(dir, dir).max(1e-24)).clamp(0., 1.);
            norm(sub(q, dir.map(|x| x * t))) <= tol
        })
    };
    let centers = a.tri.iter().map(|t| {
        local(
            a,
            std::array::from_fn(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.),
        )
    });
    a.local
        .iter()
        .copied()
        .chain(centers)
        .all(|p| target.iter().any(|&tri| on(p, tri)))
}
fn same_form(a: &Element, b: &Element, tol: f64) -> bool {
    if sub(a.span, b.span).into_iter().any(|n| n.abs() > tol)
        || (a.volume - b.volume).abs() > tol * a.area.max(b.area)
        || (a.area - b.area).abs() > tol * 8. * norm(a.span).max(norm(b.span))
    {
        return false;
    }
    if a.local.len() == b.local.len()
        && a.local
            .iter()
            .zip(&b.local)
            .all(|(&x, &y)| norm(sub(x, y)) <= tol)
    {
        return true;
    }
    if covered(&a.local, &b.local, tol) && covered(&b.local, &a.local, tol) {
        return true;
    }
    a.tri.len().saturating_mul(b.tri.len()) <= 1_000_000 && surface(a, b, tol) && surface(b, a, tol)
}
fn dims(v: V) -> String {
    format!(
        "{:.1} × {:.1} × {:.1} mm",
        1000. * v[0],
        1000. * v[1],
        1000. * v[2]
    )
    .replace('.', ",")
}
pub(super) fn compare(a: &Model, b: &Model, settings: &References) -> Vec<Row> {
    let tol = settings.tolerance_mm / 1000. + 1e-8;
    let (left, right) = (settings.alignment(0), settings.alignment(1));
    let ids = a
        .records
        .keys()
        .chain(b.records.keys())
        .collect::<BTreeSet<_>>();
    let mut rows = Vec::new();
    for guid in ids {
        let (x, y) = (a.records.get(guid), b.records.get(guid));
        let obj = y.or(x).unwrap();
        let mut row = Row {
            guid: guid.clone(),
            name: if obj.name.is_empty() {
                obj.class.clone()
            } else {
                obj.name.clone()
            },
            flags: 0,
            delta: [0.; 3],
            info: vec![],
        };
        if let (Some(x), Some(y)) = (x, y) {
            let complete = !x.tri.is_empty() && !y.tri.is_empty();
            if complete {
                if !same_form(x, y, tol) {
                    row.flags |= FORM;
                    row.info
                        .push(format!("Form    {} → {}", dims(x.span), dims(y.span)));
                }
            } else if !x.tri.is_empty()
                || !y.tri.is_empty()
                || !matches!(
                    obj.class.as_str(),
                    "IFCSITE" | "IFCBUILDING" | "IFCBUILDINGSTOREY" | "IFCOPENINGELEMENT"
                )
            {
                row.flags |= PARTIAL;
                row.info
                    .push("Formvergleich unvollständig. Mindestens ein Körper fehlt.".into());
            }
            let mut rotation = false;
            if let (Some(ax), Some(by)) = (x.pose, y.pose) {
                let (p, q) = (ax.mapped(&left), by.mapped(&right));
                rotation = p
                    .axes
                    .iter()
                    .zip(q.axes)
                    .any(|(&s, t)| norm(sub(s, t)) * norm(x.span).max(1.) > tol);
                row.delta = sub(q.origin, p.origin);
            }
            if complete && row.flags & FORM == 0 && !rotation {
                // Auch eine Translation innerhalb der Körperdarstellung
                // ohne Änderung des LocalPlacement ist eine Lageänderung.
                row.delta = sub(right.map(y.center), left.map(x.center));
            }
            if norm(row.delta) > tol || rotation {
                row.flags |= LOCATION;
                row.info.push(
                    format!(
                        "Δ XYZ   {:+.2} / {:+.2} / {:+.2} mm{}",
                        row.delta[0] * 1000.,
                        row.delta[1] * 1000.,
                        row.delta[2] * 1000.,
                        if rotation { " · gedreht" } else { "" }
                    )
                    .replace('.', ","),
                );
            }
            if x.class != y.class || x.ty != y.ty {
                row.flags |= TYPE;
                row.info
                    .push(format!("Typ   {} {} → {} {}", x.class, x.ty, y.class, y.ty));
            }
            for key in &settings.properties {
                let (a, b) = (x.attrs.get(key), y.attrs.get(key));
                if match (a, b) {
                    (Some(a), Some(b)) => !a.same(b, tol),
                    (None, None) => false,
                    _ => true,
                } {
                    let show = |v: Option<&Value>| v.map_or_else(|| "–".into(), Value::label);
                    row.flags |= PROPS;
                    row.info.push(format!("{key}   {} → {}", show(a), show(b)));
                }
            }
        } else {
            row.flags = if x.is_none() { NEW } else { GONE };
            if obj.tri.is_empty() {
                row.flags |= PARTIAL;
            }
        }
        rows.push(row);
    }
    rows.sort_by_key(|r| {
        (
            r.flags & LOCATION == 0,
            r.flags & MODIFIED == 0,
            r.flags & (NEW | GONE) == 0,
            r.flags == 0,
        )
    });
    rows
}
