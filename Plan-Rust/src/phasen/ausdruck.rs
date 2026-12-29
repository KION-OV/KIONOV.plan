use super::{staende::R, *};
use crate::{
    papier::escape,
    raum::umbau::{self, View},
};
use base64::Engine;
fn image(rgb: &[u8], size: [usize; 2]) -> R<String> {
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, size[0] as u32, size[1] as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header()
        .map_err(|e| e.to_string())?
        .write_image_data(rgb)
        .map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}
fn dimension(q: &Report, ix: usize, base: &Baseline, b: &Book, svg: &mut String) {
    let bounds = q.bounds(ix);
    if !bounds.is_finite() {
        return;
    }
    let Some(f) = base.0.get(ix) else { return };
    let mut box2 = Rect::NOTHING;
    for i in f.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        for p in [i.a, i.b] {
            box2.extend_with(pos2(p.x as f32, p.y as f32));
        }
    }
    if !box2.is_finite() {
        return;
    }
    let (s, _) = schnitte::paper_scale(bounds);
    let map = |p: Pos2| pos2(2100., 1485.) + (p - bounds.center()) * s;
    let mut layer = massketten::draw(&f.doc, bounds, s);
    for room in crate::raeume::im_projekt(&f.doc, b, ix) {
        let p = map(pos2(room.mitte.x as f32, room.mitte.y as f32));
        let _ = write!(
            layer,
            r#"<text x="{}" y="{}">{:.2} m²{}</text>"#,
            p.x,
            p.y,
            room.flaeche,
            if room.innen { "" } else { "*" }
        );
    }
    layer.push_str("</g>");
    svg.insert_str(svg.len() - 6, &layer);
}
pub(super) fn package(p: &Plan, l: u32, r: u32) -> R<ausgabe::Files> {
    let a = p.book.renovation.as_ref().ok_or("Keine Modellstände.")?;
    let left = a.state(l)?;
    let before = left.model()?;
    let (d, mut b, title) = if r == 0 {
        (
            p.doc.clone(),
            p.book.clone(),
            format!("Arbeitsstand · Sitzung {}", p.revision.epoch()),
        )
    } else {
        let s = a.state(r)?;
        let (d, b) = s.model()?;
        (d, b, s.title())
    };
    b.section = p.book.section;
    b.phases = left.base()?;
    let target = Baseline::read(&d, &b);
    let q = Report::compare(&b.phases, &target).with_outlines(&before.1, &b);
    let mut files = q.files(&b);
    files.push(("Bauteilflaechen.csv".into(), q.area_csv(&b).into_bytes()));
    files.push(("Entscheidungen.csv".into(), a.csv().into_bytes()));
    files.push(("Bauzeiten.csv".into(), bauzeit::schedule(a).into_bytes()));
    let set = &b.volumes.footings;
    if !set.is_empty() {
        let mut meta = p.book.meta.clone();
        if r > 0 {
            meta.revision = format!("R{r}");
        }
        files.push(("Gruendung.pdf".into(), set.pdf(&b, &meta)?));
        files.push(("Fundamente.csv".into(), set.schedule(&b, &meta)?));
    }
    let mut chains = String::from("Stand;Ebene;Wand;Von_mm;Bis_mm;Teil_mm;Abschnitt;Gesamt_mm\r\n");
    let mut wall_rows = vec![];
    let mut html = String::from(
        r#"<!doctype html><html lang="de"><meta charset="utf-8"><title>KIONOV.plan · Umbauakte</title>
<style>@page{size:420mm 297mm;margin:0}*{box-sizing:border-box}body{margin:0;background:#e7edee;font:4mm 'Segoe UI',sans-serif;color:#142635}section{width:420mm;height:297mm;background:white;position:relative;break-after:page;margin:auto}section:last-child{break-after:auto}svg{display:block}main{padding:14mm 16mm}header,footer{display:flex;align-items:center;justify-content:space-between}header{font-size:7mm;border-bottom:.35mm solid #96b1b8;padding-bottom:5mm}b{color:#007687}img{width:388mm;height:202mm;object-fit:contain;display:block;margin:7mm 0}footer{position:absolute;bottom:3mm;left:16mm;right:16mm;font-size:3.2mm;border-top:.25mm solid #94b5bb;padding-top:1mm}footer span{max-width:175mm;overflow-wrap:anywhere}table{width:100%;border-collapse:collapse;margin-top:8mm}td,th{text-align:left;padding:2.2mm;border-bottom:.2mm solid #cdd9da}th{color:#007687}@media screen{section{margin:6mm auto}}</style>"#,
    );
    let mut page = 0;
    let mut sheet = |body: String| {
        page += 1;
        let _=write!(html,"<section>{body}<footer><span>{}</span> → <span>{}</span> <b>A3 · {:02} · Entwurf</b></footer></section>",escape(&left.title()),escape(&title),page);
    };
    let mut openings =
        String::from("\u{feff}Stand;Geschoss;Objekt;Nr;Wand;Breite_m;Hoehe_m;Bruestung_m\r\n");
    let mut rooms = String::from("\u{feff}Stand;Geschoss;Raum;Flaeche_m2;Bezug\r\n");
    let mut rows = vec![];
    for ix in 0..q.levels {
        for stage in [Stock, Compare, Final] {
            let mut svg = q.svg(ix, stage, &b);
            if stage != Compare {
                let (base, book) = if stage == Stock {
                    (&b.phases, &before.1)
                } else {
                    (&target, &b)
                };
                dimension(&q, ix, base, book, &mut svg);
                if let Some((_, data)) = files
                    .iter_mut()
                    .find(|(n, _)| n == &format!("{ix:02}-{}.svg", stage.title()))
                {
                    *data = svg.as_bytes().to_vec();
                }
            }
            sheet(svg);
        }
        for (label, base, book) in [("Bestand", &b.phases, &before.1), ("Ziel", &target, &b)] {
            let Some(f) = base.0.get(ix) else { continue };
            wall_rows.extend(massketten::chains(
                &f.doc,
                &book.level_name(ix),
                label,
                &mut chains,
            ));
            let level = crate::kosten::quote(&book.level_name(ix));
            for (i, rm) in crate::raeume::im_projekt(&f.doc, book, ix)
                .iter()
                .enumerate()
            {
                let _ = writeln!(
                    rooms,
                    "{label};{level};{};{:.3};{}",
                    i + 1,
                    rm.flaeche,
                    if rm.innen { "Innenkante" } else { "Achse" }
                );
            }
            for v in f.doc.items.iter().filter(|i| i.kind.is_opening()) {
                let _ = writeln!(
                    openings,
                    "{label};{level};{};{};{};{:.3};{:.3};{:.3}",
                    name(v.kind),
                    v.id,
                    v.host,
                    width(v),
                    v.height,
                    v.sill
                );
                if label == "Ziel" {
                    rows.push(format!("<tr><td>{}</td><td>{} {}</td><td>W{}</td><td>{:.3} × {:.3} m</td><td>Brüstung {:.3} m</td></tr>",book.level_xml(ix),name(v.kind),v.id,v.host,width(v),v.height,v.sill));
                }
            }
        }
    }
    for index in 0..7 {
        let size = [1560, 810];
        let (rgb, zero, scale) = umbau::projected(
            (&before.0, &before.1),
            (&d, &b),
            q.axes(&b),
            View {
                index,
                ..Default::default()
            },
            size,
        );
        let png = image(&rgb, size)?;
        let mut levels = String::new();
        if index >= 5 && scale > 0. {
            if let Some(h) = &b.house {
                for n in 0..h.levels.len() {
                    let z = h.z(n);
                    let y = zero - z as f32 * scale;
                    let _ = write!(
                        levels,
                        r##"<path d="M142 {y}h1270" stroke="#647987" stroke-width="1" stroke-dasharray="9 6"/><text x="10" y="{}" fill="#18374a" font-size="17">OKFF {z:+.3} m</text>"##,
                        y - 4.
                    );
                }
            }
        }
        sheet(format!(
            r#"<main><header><b>KIONOV.plan</b> {} · Flächenvergleich <small>ohne Maßstab</small></header><div style="position:relative;margin:7mm 0"><img style="margin:0" alt="Modellvergleich" src="data:image/png;base64,{png}"><svg style="position:absolute;inset:0;width:100%;height:100%" viewBox="0 0 1560 810">{levels}</svg></div>Grau bis Schwarz bleibt · Gelb entfällt · Rot kommt hinzu · Gelände im Hintergrund · Nur sichtbare Oberflächen</main>"#,
            umbau::NAMES[index]
        ));
    }
    for row in q.rows.iter().filter(|v| v.stage != Stock) {
        rows.push(format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.3} m</td></tr>",
            b.level_xml(row.ix),
            row.label(),
            row.stage.title(),
            row.amount(),
            width(&row.item)
        ));
    }
    for z in q.balkone.iter().filter(|z| z.stage != Stock) {
        rows.push(format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>–</td></tr>",
            b.level_xml(z.ix),
            escape(&z.label()),
            z.stage.title(),
            z.amount()
        ));
    }
    for ix in &q.balkone_offen {
        rows.push(format!("<tr><td>{}</td><td colspan=\"4\">{}</td></tr>", b.level_xml(*ix), balkone::HINWEIS));
    }
    for (st, v) in &q.edges {
        if *st != Stock {
            rows.push(format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.3} m²</td><td>–</td></tr>",
                b.level_xml(v.ix),
                escape(&v.label),
                st.title(),
                v.area
            ));
        }
    }
    for chunk in rows.chunks(17) {
        sheet(format!("<main><header><b>KIONOV.plan</b> Öffnungen im Ziel und Eingriffe</header><table><tr><th>Geschoss</th><th>Position</th><th>Wand / Phase</th><th>Format / Menge</th><th>Brüstung / Länge</th></tr>{}</table><p>Grundrissmaße beziehen sich auf Wandachsen. * Fläche bis zur Achse. Mengen ohne Eckkorrektur. Keine Genehmigungs- oder Tragwerksfreigabe.</p></main>",chunk.join("")));
    }
    for chunk in wall_rows.chunks(16) {
        sheet(format!("<main><header><b>KIONOV.plan</b> Maßketten · mm</header><table><tr><th>Stand</th><th>Achse</th><th>Wandabschnitte und Öffnungen ab Achsanfang</th><th>Gesamt</th></tr>{}</table><p>Ö bezeichnet die Öffnungsnummer. Klammern zeigen die Breite im Modell. Gerundete Stationen in Millimetern.</p></main>",chunk.join("")));
    }
    files.push(("Massketten.csv".into(), chains.into_bytes()));
    for period in &a.periods {
        let mut page=String::from("<main><header><b>KIONOV.plan</b> Bauablauf · Arbeitsgeschoss</header><div style='display:grid;grid-template-columns:1fr 1fr;gap:3mm'>");
        let origin = a.state(period.first)?.base()?;
        let initial = a.state(period.first)?.model()?.1;
        for (i, label) in period.labels().iter().enumerate() {
            let rev = period.first + i as u32;
            let state = a.state(rev)?;
            let (_, mut model) = state.model()?;
            model.phases = origin.clone();
            let compare = Report::compare(&origin, &state.base()?).with_outlines(&initial, &model);
            let svg = compare.svg(model.index(), Compare, &model);
            let cut = svg.find("</g>").ok_or("Plan fehlt.")? + 4;
            let _=write!(page,"<div><h3 style='margin:2mm 0'>R{rev} · {}</h3><svg width='184mm' height='94mm' viewBox='0 375 4200 2150'>{}</svg></div>",escape(label),&svg[cut..svg.len()-6]);
        }
        page.push_str("</div>Vergleich zum Beginn der Baufolge · Schwarz bleibt · Gelb entfällt · Rot kommt hinzu · ohne Maßstab</main>");
        sheet(page);
    }
    html.push_str("</html>");
    files.extend([
        ("Umbauakte.html".into(), html.into_bytes()),
        ("Oeffnungen.csv".into(), openings.into_bytes()),
        ("Raumflaechen.csv".into(), rooms.into_bytes()),
    ]);
    Ok(files)
}
