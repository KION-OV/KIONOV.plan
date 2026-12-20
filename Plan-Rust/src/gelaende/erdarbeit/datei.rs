use super::*;
use bilanz::*;
use std::fmt::Write as Fmt;
use std::fs;
fn kind(v: Soil) -> &'static str {
    match v {
        Soil::Cut => "Abtrag",
        Soil::Fill => "Auftrag",
        Soil::Same => "Unverändert",
    }
}
fn color(v: Soil) -> &'static str {
    match v {
        Soil::Cut => "#EFB58D",
        Soil::Fill => "#73CDD0",
        Soil::Same => "#CDDBCE",
    }
}
pub(super) fn csv(c: &Calculation) -> String {
    let mut s=String::from("Feld;Bestand;Planung;Art;Flaeche_m2;Menge_m3;Punkt;X_m;Y_m;Z_Bestand_m;Z_Planung_m;Delta_m\r\n");
    for (i, p) in c.result.pieces.iter().enumerate() {
        for (j, u) in p.rim.iter().enumerate() {
            // Nur die erste Zeile je Fläche trägt die Menge. Summieren ist direkt möglich.
            let a = if j == 0 {
                decimal(p.area, 12)
            } else {
                String::new()
            };
            let v = if j == 0 {
                decimal(p.volume, 12)
            } else {
                String::new()
            };
            writeln!(
                s,
                "{};{};{};{};{a};{v};{};{};{};{};{};{}\r",
                i + 1,
                p.origin + 1,
                p.target + 1,
                kind(p.kind),
                j + 1,
                decimal(u.at.x, 12),
                decimal(u.at.y, 12),
                decimal(u.before, 12),
                decimal(u.after, 12),
                decimal(u.rise(), 12)
            )
            .unwrap()
        }
    }
    s
}
fn escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
const TITLE: &str = "KIONOV.plan";
pub(super) fn svg(land: &Terrain, w: &Work, c: &Calculation) -> R<String> {
    let b = c.result.totals;
    let mut bb = c.before.bounds;
    bb.add(c.after.bounds.lo);
    bb.add(c.after.bounds.hi);
    let u = bb.size();
    let k = (1000. / u.x).min(492. / u.y);
    let mid = bb.middle();
    let point = |p: Point| {
        format!(
            "{:.8},{:.8}",
            560. + (p.x - mid.x) * k,
            412. + (p.y - mid.y) * k
        )
    };
    let shape = |p: &[Pt]| {
        p.iter()
            .map(|p| point(Point::new(p.x, p.y)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut s = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1120" height="808" viewBox="0 0 1120 808">
 <title>Abtrag und Auftrag</title>
 <rect width="1120" height="808" fill="#ffffff"/>
 <g font-family="Inter, Arial, sans-serif" fill="#112033">
 <path d="M40 107H1080M40 711H1080" stroke="#CAD7E1"/>
 <rect x="40" y="126" width="1040" height="564" fill="#F4F7FA" rx="8"/>
 "##,
    );
    writeln!(s,r##"<text x="40" y="53" font-size="26" font-weight="650">Abtrag und Auftrag</text>
 <text x="1080" y="53" text-anchor="end" font-size="21">{TITLE}</text>
 <text x="40" y="86" font-size="15" fill="#435770">{} → {}   ·   Höhen in m   ·   X nach rechts, Y nach unten</text>"##,escaped(&land.source.chars().take(40).collect::<String>()),escaped(&c.design.source.chars().take(40).collect::<String>())).unwrap();
    for t in [land, &c.design] {
        writeln!(
            s,
            r##"<polygon points="{}" fill="#D9E1E9"/>"##,
            shape(&t.plot())
        )
        .unwrap()
    }
    for (i, p) in c.result.pieces.iter().enumerate() {
        let points = p
            .rim
            .iter()
            .map(|x| point(x.at))
            .collect::<Vec<_>>()
            .join(" ");
        let color = color(p.kind);
        writeln!(s,r##"<polygon id="F{}" data-kind="{}" data-area="{:.12}" data-volume="{:.12}" points="{points}" fill="{color}" stroke="{color}" stroke-width="0.35"><title>F{} · {} · {} · {}</title></polygon>"##,i+1,kind(p.kind),p.area,p.volume,i+1,kind(p.kind),area(p.area),mass(p.volume)).unwrap()
    }
    if w.lines {
        for h in c.lines(Stage::Stock, w.interval)? {
            let a = point(h.a);
            let b = point(h.b);
            writeln!(s,r##"<path class="contour" d="M{a} L{b}" stroke="#395B65" stroke-opacity=".62" stroke-width="0.9" fill="none"><title>{}</title></path>"##,z(h.height)).unwrap()
        }
    }
    for (t, col, dash) in [(land, "#162A43", "none"), (&c.design, "#00788C", "7 5")] {
        writeln!(s,r##"<polygon points="{}" fill="none" stroke="{col}" stroke-width="2.1" stroke-dasharray="{dash}"/>"##,shape(&t.plot())).unwrap()
    }
    let extra = if w.lines {
        format!("   ·   Höhenlinien im Bestand alle {} m", plain(w.interval))
    } else {
        String::new()
    };
    writeln!(s,r##"<text x="56" y="150" font-size="14">Gemeinsam {}   ·   Grau ohne Vergleich{extra}</text>
 <rect x="40" y="738" width="16" height="16" fill="#EFB58D"/><text x="67" y="752" font-size="18">Abtrag {}</text>
 <rect x="385" y="738" width="16" height="16" fill="#73CDD0"/><text x="412" y="752" font-size="18">Auftrag {}</text>
 <text x="1080" y="752" font-size="18" text-anchor="end">{}</text>
 <text x="40" y="784" font-size="14" fill="#4B6376">Ohne Vergleich   ·   Bestand {}   ·   Planung {}   ·   Rein geometrische Mengen, ohne Verdichtung oder Lockerung</text></g></svg>"##,area(b.common),mass(b.cut),mass(b.fill),balance(b),area(b.outside_before),area(b.outside_after)).unwrap();
    Ok(s)
}
fn data(path: &Path, t: &Terrain, w: &Work, c: &Calculation) -> R<String> {
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_lowercase();
    match ext.as_str(){
 "svg"=>svg(t,w,c),"csv"=>Ok(csv(c)),"json"=>serde_json::to_string_pretty(&serde_json::json!({"verfahren":VER,"bestand":t,"ziel":c.design,"parameter":w,"berechnung":c.result})).map_err(|e|e.to_string()),
 _=>Err("Dateiname mit .csv, .svg oder .json wählen.".into())
 }
}
pub(super) fn export(t: &Terrain, w: &Work, c: &Calculation) -> R<Option<String>> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Massen und Flächen ausgeben")
        .add_filter("Erdarbeiten", &["csv", "svg", "json"])
        .set_file_name("Erdarbeiten.csv")
        .save_file()
    else {
        return Ok(None);
    };
    write_local(&path, &data(&path, t, w, c)?)?;
    Ok(Some(format!("Ausgegeben · {}", path.display())))
}
pub(super) fn proof(dir: &Path, s: &Site) -> R<()> {
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let t = s.land.as_ref().ok_or("Bestand fehlt.")?;
    let w = s.work.as_deref().ok_or("Planung fehlt.")?;
    let c = w.verify(t)?;
    write_local(&dir.join("Bestand.csv"), &t.csv())?;
    write_local(&dir.join("Planung.csv"), &c.design.csv())?;
    for ext in ["svg", "csv", "json"] {
        let path = dir.join(format!("Erdarbeiten.{ext}"));
        write_local(&path, &data(&path, t, w, &c)?)?;
    }
    Ok(())
}
