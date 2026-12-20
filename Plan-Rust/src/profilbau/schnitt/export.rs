use super::*;
use std::fmt::Write as _;
fn group(q: Source) -> String {
    let code = if q.tool { "B" } else { "A" };
    match q.surface {
        Surface::Bottom => format!("{code}_UK"),
        Surface::Top => format!("{code}_OK"),
        Surface::Edge { ring, edge } => format!("{code}_R{ring}_K{}", edge + 1),
    }
}
fn obj(q: &ResultSet) -> String {
    let mut out = String::from(
        "# KIONOV.plan · Nettoform\n# Einheit m · Projekt X, -Y, Z · A Ziel, B Werkzeug\n",
    );
    let mut n = 1u32;
    for body in &q.targets {
        writeln!(out, "o Koerper_{}", body.id).unwrap();
        for &[x, y, z] in &body.result.points {
            writeln!(out, "v {x:.12} {:.12} {z:.12}", -y).unwrap()
        }
        let mut last = None;
        for tri in &body.result.faces {
            if last != Some(tri.source) {
                writeln!(out, "g {}", group(tri.source)).unwrap();
                last = Some(tri.source)
            }
            let [a, b, c] = tri.nodes.map(|i| i + n);
            writeln!(out, "f {a} {c} {b}").unwrap()
        }
        n += body.result.points.len() as u32;
    }
    out
}
fn csv(q: &ResultSet) -> String {
    let mut out=String::from("Koerper;Geschossindex;Volumen_vorher_m3;Gemeinsam_m3;Volumen_nachher_m3;Differenz_m3;Oberflaeche_m2;Huellanzahl;Kanten\r\n");
    for t in &q.targets {
        writeln!(
            out,
            "K-{};{};{};{};{};{};{};{};{}\r",
            t.id,
            t.level,
            f(t.original, 12),
            f(t.overlap, 12),
            f(t.material, 12),
            f(t.material - t.original, 12),
            f(t.result.area, 12),
            t.result.shells,
            t.result.edges.len()
        )
        .unwrap();
    }
    out
}
fn svg(q: &Outcome, z: f64) -> R<String> {
    let s = q.result.horizontal(z).map_err(problem)?;
    let (a, b) = q.result.bounds().ok_or("Das Ziel ist leer.")?;
    if s.rings.is_empty() {
        return Err("Die Ebene schneidet kein sichtbares Material.".into());
    }
    let margin = (b[0] - a[0]).max(b[1] - a[1]) * 0.05;
    let (w, h) = (b[0] - a[0] + 2. * margin, b[1] - a[1] + 2. * margin);
    let mut data = String::new();
    for ring in s.rings {
        for (i, p) in ring.points.iter().enumerate() {
            write!(
                data,
                "{} {:.12} {:.12} ",
                if i == 0 { "M" } else { "L" },
                p.x,
                p.y
            )
            .unwrap()
        }
        data.push_str("Z ");
    }
    Ok(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="{:.3}" viewBox="{} {} {w} {h}" data-z-m="{z:.12}" data-area-m2="{:.12}" data-target="{}"><title>Schnitt bei {} · {}</title><desc>Projektmeter, X nach rechts und Y nach unten</desc><path d="{data}" fill="#b7e1e3" stroke="#112033" stroke-width="{}" fill-rule="evenodd" stroke-linejoin="round"/></svg>"##,
        1000. * h / w,
        a[0] - margin,
        a[1] - margin,
        s.area,
        q.id,
        meter(z),
        area(s.area),
        margin * 0.04
    ))
}
pub(super) fn data(link: &Link, set: &ResultSet, index: usize, z: f64, suffix: &str) -> R<String> {
    let current = set
        .targets
        .get(index)
        .ok_or("Ein Ziel für den Schnitt wählen.")?;
    set.require_material(link.operation)?;
    match suffix{
        "obj"=>Ok(obj(set)),
        "csv"=>Ok(csv(set)),
        "svg"=>svg(current,z),
        "json"=>serde_json::to_string_pretty(&serde_json::json!({
            "version":1,"einheit":"m","programm":env!("CARGO_PKG_VERSION"),"vorgang":link,
            "ergebnis":set,"schnitt":{"ziel":current.id,"z_m":z,"kontur":current.result.horizontal(z).map_err(problem)?},
        })).map_err(|e|e.to_string()),
        _=>Err("Bitte OBJ, CSV, SVG oder JSON wählen.".into())
    }
}
pub(super) fn choose(link: &Link, set: &ResultSet, index: usize, z: f64) -> R<Option<String>> {
    let Some(mut file) = rfd::FileDialog::new()
        .set_title("Ergebnis der Verschneidung ausgeben")
        .add_filter("Alle Ergebnisse · 3D in Metern", &["obj"])
        .add_filter("Aktueller Schnitt", &["svg"])
        .add_filter("Mengen aller Ziele", &["csv"])
        .add_filter("Geometrie und Rechenweg", &["json"])
        .set_file_name("Verschneidung.obj")
        .save_file()
    else {
        return Ok(None);
    };
    if file.extension().is_none() {
        file.set_extension("obj");
    }
    let kind = file
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let content = data(link, set, index, z, &kind)?;
    super::super::ausgabe::save(&file, &content)?;
    Ok(Some(format!("Ausgegeben · {}", file.display())))
}
