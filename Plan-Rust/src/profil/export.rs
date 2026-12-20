use super::*;
use std::fmt::Write as Fmt;
use std::io::Write;
fn n(x: f64) -> String {
    if x.abs() < 1e-14 {
        "0".into()
    } else {
        format!("{x:.14}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}
fn coord(v: Point) -> String {
    format!("{} {}", n(v.x), n(v.y))
}
fn ent(out: &mut String, k: u8, v: Point, z: f64) {
    writeln!(
        out,
        "{}\n{}\n{}\n{}\n{}\n{}",
        10 + k,
        n(v.x),
        20 + k,
        n(-v.y),
        30 + k,
        n(z)
    )
    .unwrap()
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub(crate) fn paths(b: &Book) -> Vec<&Drawing> {
    let floor = b.identity.part("storey", b.index());
    b.sketches.0.values().filter(|d| d.floor == floor).collect()
}
pub(crate) fn svg_body(out: &mut String, d: &Drawing) {
    let mut path = String::new();
    for r in d.shape.rings() {
        write!(path, "M {} ", coord(r.start)).unwrap();
        for (i, e) in r.edges.iter().enumerate() {
            match *e {
                Edge::Line { end } => write!(path, "L {} ", coord(end)).unwrap(),
                Edge::Arc { end, .. } => {
                    let Some(c) = r.curve(i).ok().and_then(Curve::circle) else {
                        return;
                    };
                    let big = (c.sweep.abs() > std::f64::consts::PI) as u8;
                    write!(
                        path,
                        "A {0} {0} 0 {1} {2} {3} ",
                        n(c.radius),
                        big,
                        (c.sweep > 0.) as u8,
                        coord(end)
                    )
                    .unwrap()
                }
                Edge::Cubic { first, last, end } => {
                    write!(path, "C {} {} {} ", coord(first), coord(last), coord(end)).unwrap()
                }
            }
        }
        if r.closed() {
            path.push_str("Z ")
        }
    }
    let body = if d.shape.outside.closed() {
        "#00788C"
    } else {
        "none"
    };
    writeln!(out,"<g class=\"KIONOV_PROFILE\" data-uk-m=\"{}\"><title>{}</title><path d=\"{}\" stroke=\"#00788C\" stroke-width=\"0.016\" fill=\"{body}\" fill-opacity=\"0.08\" fill-rule=\"evenodd\"/></g>",n(d.z),escape(&d.title),path.trim()).unwrap()
}
pub(crate) fn dxf_body(out: &mut String, d: &Drawing, handle: &mut u32) {
    for (j, r) in d.shape.rings().enumerate() {
        let layer = if j == 0 {
            "KIONOV_PROFILE"
        } else {
            "KIONOV_CUT"
        };
        for (i, &e) in r.edges.iter().enumerate() {
            let Ok(c) = r.curve(i) else { return };
            let kind = match e {
                Edge::Line { .. } => "LINE",
                Edge::Arc { .. } => "ARC",
                Edge::Cubic { .. } => "SPLINE",
            };
            writeln!(
                out,
                "0\n{kind}\n5\n{:X}\n100\nAcDbEntity\n8\n{layer}",
                *handle
            )
            .unwrap();
            *handle += 1;
            match e {
                Edge::Line { end } => {
                    out.push_str("100\nAcDbLine\n");
                    ent(out, 0, c.start(), d.z);
                    ent(out, 1, end, d.z)
                }
                Edge::Arc { .. } => {
                    let arc = c.circle().unwrap();
                    out.push_str("100\nAcDbCircle\n");
                    ent(out, 0, arc.center, d.z);
                    let angle = |a: f64| n((-a.to_degrees()).rem_euclid(360.));
                    let (u, v) = if arc.sweep > 0. {
                        (arc.start_angle + arc.sweep, arc.start_angle)
                    } else {
                        (arc.start_angle, arc.start_angle + arc.sweep)
                    };
                    writeln!(
                        out,
                        "40\n{}\n100\nAcDbArc\n50\n{}\n51\n{}",
                        n(arc.radius),
                        angle(u),
                        angle(v)
                    )
                    .unwrap()
                }
                Edge::Cubic { first, last, end } => {
                    out.push_str("100\nAcDbSpline\n210\n0\n220\n0\n230\n1\n70\n8\n71\n3\n72\n8\n73\n4\n74\n0\n");
                    for k in [0, 0, 0, 0, 1, 1, 1, 1] {
                        writeln!(out, "40\n{k}").unwrap()
                    }
                    for v in [c.start(), first, last, end] {
                        ent(out, 0, v, d.z)
                    }
                }
            }
        }
    }
}
pub(super) fn svg(d: &Drawing) -> R<String> {
    inspect(&d.shape).map_err(cause)?;
    Ok(crate::export::profile_file(d, true))
}
pub(super) fn dxf(d: &Drawing) -> R<String> {
    inspect(&d.shape).map_err(cause)?;
    Ok(crate::export::profile_file(d, false))
}
fn save(d: &Drawing) -> R<Option<String>> {
    let Some(mut path) = rfd::FileDialog::new()
        .set_title("Profil als Kurven ausgeben")
        .add_filter("SVG oder DXF in Metern", &["svg", "dxf"])
        .set_file_name("Profil.svg")
        .save_file()
    else {
        return Ok(None);
    };
    if path.extension().is_none() {
        path.set_extension("svg");
    }
    let suffix = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let data = match suffix.as_str() {
        "svg" => svg(d)?,
        "dxf" => dxf(d)?,
        _ => return Err("Dateiname mit .svg oder .dxf wählen.".into()),
    };
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Datei vorhanden. Für den Export einen neuen Namen wählen.".into()
            } else {
                e.to_string()
            }
        })?;
    file.write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(Some(format!(
        "Profil in Metern gespeichert · {}",
        path.display()
    )))
}
impl dialog::Pad {
    pub(super) fn export(&mut self) {
        if self.fields_dirty() {
            self.error = "Zuerst die Koordinaten anwenden.".into();
            return;
        }
        self.error.clear();
        match self.state.candidate().and_then(|d| save(&d)) {
            Ok(Some(s)) => self.info = s,
            Ok(None) => (),
            Err(m) => self.error = m,
        }
    }
}
