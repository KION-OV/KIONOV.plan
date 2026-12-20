use super::*;
use std::fmt::Write as Fmt;
use std::fs;
use std::io::Write;
use std::path::Path as File;
const SEGMENTS: usize = 800_000;
pub(super) struct Section {
    pub z: f64,
    pub area: f64,
    pub profile: Vec<Profile>,
}
impl Section {
    pub(super) fn from(g: &Solid<'_>, fraction: f64) -> R<Self> {
        let k = g.quantities;
        let z = if fraction == 1. {
            k.z1
        } else {
            k.z0 + fraction * k.height
        };
        let profile = g.horizontal(z).map_err(explain)?;
        let mut area = 0.;
        for q in &profile {
            area += q.measure().map_err(crate::profil::cause)?.area
        }
        Ok(Self { z, area, profile })
    }
}
fn obj(skin: &Skin, z: f64, eps: f64) -> String {
    let mut out=format!("# KIONOV.plan · Profilkörper\n# Einheit m · Projekt X, -Y, Z · Sehnenabweichung {eps:.9} m\no Profilkoerper\n");
    for &[x, y, d] in &skin.points {
        writeln!(out, "v {x:.12} {:.12} {:.12}", -y, z + d).unwrap()
    }
    let mut prev = None;
    for q in &skin.faces {
        if prev != Some(q.side) {
            let g = match q.side {
                Side::Begin => "Beginn".into(),
                Side::End => "Ende".into(),
                Side::Outer => "Mantel".into(),
                Side::Inner(i) => format!("Innen_{}", i + 1),
            };
            writeln!(out, "g {g}").unwrap();
            prev = Some(q.side)
        }
        let [a, b, c] = q.nodes.map(|i| i + 1);
        writeln!(out, "f {a} {c} {b}").unwrap()
    }
    out
}
fn csv(q: Quantities, c: &Section, h: f64) -> String {
    let mut o = String::from("Groesse;Wert;Einheit\r\n");
    for (k, v, u) in [
        ("Unterkante_Projekt", q.z0 + h, "m"),
        ("Oberkante_Projekt", q.z1 + h, "m"),
        ("Profil_brutto", q.full_area, "m²"),
        ("Profil_netto", q.section_area, "m²"),
        ("Umfang_inkl_Loecher", q.section_perimeter, "m"),
        ("Weg", q.travel, "m"),
        ("Wirksame_Laenge", q.effective_length, "m"),
        ("Brutto", q.gross, "m³"),
        ("Abzug", q.deduction, "m³"),
        ("Netto", q.volume, "m³"),
        ("Schnitthoehe_Projekt", h + c.z, "m"),
        ("Schnittflaeche", c.area, "m²"),
    ] {
        writeln!(o, "{k};{};{u}\r", f(v, 12)).unwrap()
    }
    o
}
fn svg(q: &Drawing, c: &Section, h: f64) -> R<String> {
    let mut bounds = None::<geometriekern::Bounds>;
    let mut paths = String::new();
    for (i, p) in c.profile.iter().enumerate() {
        let b = p.measure().map_err(crate::profil::cause)?.bounds;
        if let Some(bx) = bounds.as_mut() {
            bx.add(b.lo);
            bx.add(b.hi)
        } else {
            bounds = Some(b)
        }
        let d = Drawing {
            title: format!("{} · Schnitt {}", q.title, i + 1),
            floor: q.floor.clone(),
            z: c.z,
            shape: p.clone(),
            source: None,
        };
        crate::profil::export::svg_body(&mut paths, &d)
    }
    let b = bounds.ok_or("An dieser Höhe entsteht keine geschlossene Schnittfläche.")?;
    let z = meter(h + c.z);
    let a = area(c.area);
    let size = b.size();
    let padding = size.x.max(size.y) * 0.07;
    let pen = 0.0025 * size.x.max(size.y);
    let view = b.pad(padding);
    let len = view.size();
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="1000" height="{:.3}"><title>Schnitt bei {z} · {a}</title><desc>Lokale Projektachsen in Metern. X nach rechts, Y nach unten.</desc><style>.KIONOV_PROFILE path{{stroke-width:{pen}}}</style>{paths}</svg>"#,
        view.lo.x,
        view.lo.y,
        len.x,
        len.y,
        1000. * len.y / len.x
    ))
}
pub(super) struct Output<'a> {
    guide: Option<&'a Drawing>,
    item: &'a Body,
    model: Solid<'a>,
    slice: Section,
    eps: f64,
    level: f64,
    source: &'a Drawing,
}
impl<'a> Output<'a> {
    pub fn new(
        book: &'a Book,
        item: &'a Body,
        profiles: &'a crate::profil::Registry,
        fraction: f64,
        eps: f64,
    ) -> R<Self> {
        let source = item.source(profiles)?;
        let model = item.geometry(profiles)?;
        let (_, level) = modell::level_z(book, source)?;
        let slice = Section::from(&model, fraction)?;
        let guide = item.guide.as_ref().and_then(|id| profiles.0.get(id));
        Ok(Self {
            guide,
            item,
            model,
            slice,
            eps,
            level,
            source,
        })
    }
    pub fn data(&self, suffix: &str) -> R<String> {
        let g = &self.model;
        let s = &self.slice;
        let h = self.level;
        match suffix {
            "svg" => svg(self.source, s, h),
            "csv" => Ok(csv(g.quantities, s, h)),
            "obj" => Ok(obj(
                &g.skin(self.eps, SEGMENTS).map_err(explain)?,
                h,
                self.eps,
            )),
            "json" => {
                let skin = g.skin(self.eps, SEGMENTS).map_err(explain)?;
                let guide = self.guide;
                serde_json::to_string_pretty(&serde_json::json!({"format":1,"einheit":"m","programm":env!("CARGO_PKG_VERSION"),"bauteil":self.item,"profil":self.source,"leitweg":guide,"geschosshoehe_m":h,"mengen":g.quantities,"schnitt":{"z_relativ_m":s.z,"z_projekt_m":h+s.z,"flaeche_m2":s.area,"konturen":s.profile},"ansicht":{"toleranz_m":self.eps,"punkte":skin.points.len(),"flaechen":skin.faces.len(),"volumen_m3":skin.signed_volume(),"geschlossen":skin.closed()}})).map_err(|e|e.to_string())
            }
            _ => Err("Bitte .obj, .svg, .csv oder .json wählen.".into()),
        }
    }
    pub fn choose(&self) -> R<Option<String>> {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Profilkörper und Schnitt ausgeben")
            .add_filter("3D in Metern", &["obj"])
            .add_filter("Schnitt", &["svg"])
            .add_filter("Mengen", &["csv"])
            .add_filter("Rechenweg", &["json"])
            .set_file_name("Profilkoerper.obj")
            .save_file()
        else {
            return Ok(None);
        };
        if path.extension().is_none() {
            path.set_extension("obj");
        }
        let suffix = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_lowercase();
        save(&path, &self.data(&suffix)?)?;
        Ok(Some(format!("Ausgegeben · {}", path.display())))
    }
}
pub(super) fn save(file: &File, data: &str) -> R<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(file)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Datei bereits vorhanden. Einen freien Namen wählen.".into()
            } else {
                e.to_string()
            }
        })?;
    f.write_all(data.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
