//! PDF 1.7 mit eingebetteten unveränderten Inter-Schriften des Projekts
//! (SIL Open Font License, assets/Inter-Lizenz.txt) und Unicode-Rückabbildung.
use super::{layout::Layout, Mark, Sheets};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use ttf_parser::Face;
const PT: f64 = 72. / 25.4;
const REG: &[u8] = include_bytes!("../../assets/Inter-Regular.ttf");
const SEMI: &[u8] = include_bytes!("../../assets/Inter-SemiBold.ttf");
pub(super) fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    Font::new("Inter", if bold { SEMI } else { REG })
        .and_then(|mut f| f.encode(text))
        .map_or(size * text.chars().count() as f32, |(_, w)| size * w)
}
/// Vorschub je Zeichen im Verhältnis zur Schriftgröße, für alle Zeichen der
/// eingebetteten Schrift.
pub(crate) fn schriftbreiten(bold: bool) -> std::collections::HashMap<char, f32> {
    let Ok(face) = Face::parse(if bold { SEMI } else { REG }, 0) else { return Default::default() };
    let em = f32::from(face.units_per_em());
    let zeichen = (0x20..0x3000).filter_map(char::from_u32);
    zeichen.filter_map(|c| Some((c, f32::from(face.glyph_hor_advance(face.glyph_index(c)?)?) / em))).collect()
}

struct Font {
    data: &'static [u8],
    face: Face<'static>,
    name: &'static str,
    used: BTreeMap<u16, (u32, char)>,
}
impl Font {
    fn new(name: &'static str, data: &'static [u8]) -> Result<Self, String> {
        let face = Face::parse(data, 0).map_err(|_| format!("Schrift {name} nicht lesbar."))?;
        Ok(Self {
            data,
            face,
            name,
            used: BTreeMap::new(),
        })
    }
    fn encode(&mut self, text: &str) -> Result<(String, f32), String> {
        let mut line = String::new();
        let mut w = 0.;
        let factor = 1000. / self.face.units_per_em() as f32;
        for c in text.chars() {
            let g = self
                .face
                .glyph_index(c)
                .filter(|g| g.0 != 0)
                .ok_or_else(|| {
                    format!(
                        "{} enthält das Zeichen „{c}“ (U+{:04X}) nicht. Beschriftung „{}“ prüfen.",
                        self.name,
                        c as u32,
                        text.chars().take(48).collect::<String>()
                    )
                })?;
            let advance =
                (self.face.glyph_hor_advance(g).unwrap_or(0) as f32 * factor).round() as u32;
            self.used.entry(g.0).or_insert((advance, c));
            let _ = write!(line, "{:04X}", g.0);
            w += advance as f32 / 1000.;
        }
        Ok((line, w))
    }
    fn objects(&self, objects: &mut Vec<Vec<u8>>) -> Result<(), String> {
        let id = objects.len() + 1;
        let name = self.name;
        let mut widths = String::new();
        let mut cmap=String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /InterUnicode def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        let glyphs: Vec<_> = self.used.iter().collect();
        for group in glyphs.chunks(96) {
            let _ = writeln!(cmap, "{} beginbfchar", group.len());
            for &(&gid, &(advance, ch)) in group {
                let _ = write!(widths, "{gid} [{advance}] ");
                let _ = write!(cmap, "<{gid:04X}> <");
                let mut utf = [0; 2];
                for unit in ch.encode_utf16(&mut utf) {
                    let _ = write!(cmap, "{unit:04X}");
                }
                cmap.push_str(">\n");
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let m = |v: i16| (v as f64 * 1000. / self.face.units_per_em() as f64).round() as i32;
        let r = self.face.global_bounding_box();
        objects.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",id+1,id+4).into_bytes());
        objects.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity /DW 1000 /W [{widths}] >>",id+2).into_bytes());
        objects.push(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 90 /FontFile2 {} 0 R >>",m(r.x_min),m(r.y_min),m(r.x_max),m(r.y_max),m(self.face.ascender()),m(self.face.descender()),m(self.face.capital_height().unwrap_or(self.face.ascender())),id+3).into_bytes());
        objects.push(stream(self.data, true)?);
        objects.push(stream(cmap.as_bytes(), false)?);
        Ok(())
    }
}
fn stream(data: &[u8], font: bool) -> Result<Vec<u8>, String> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(data).map_err(|e| e.to_string())?;
    let packed = enc.finish().map_err(|e| e.to_string())?;
    let extra = if font {
        format!(" /Length1 {}", data.len())
    } else {
        String::new()
    };
    let mut out = format!(
        "<< /Length {} /Filter /FlateDecode{extra} >>\nstream\n",
        packed.len()
    )
    .into_bytes();
    out.extend_from_slice(&packed);
    out.extend_from_slice(b"\nendstream");
    Ok(out)
}

fn page(layout: &Layout, fonts: &mut [Font; 2]) -> Result<Vec<u8>, String> {
    let p = &layout.page;
    let mut content = format!("q\n{PT:.9} 0 0 {PT:.9} 0 0 cm\n1 J 1 j\n");
    for mark in &p.d.marks {
        let (c, mode) = match mark {
            Mark::Path(_, c, w) => (*c, if *w == 0. { "rg" } else { "RG" }),
            Mark::Text(_, _, _, c, ..) => (*c, "rg"),
        };
        let channel = |i: u32| ((c >> i) & 255) as f32 / 255.;
        let _ = writeln!(
            content,
            "{:.4} {:.4} {:.4} {mode}",
            channel(16),
            channel(8),
            channel(0)
        );
        match mark {
            Mark::Path(points, _, w) => {
                if *w > 0. {
                    let _ = writeln!(content, "{w:.5} w");
                }
                for (i, q) in points.iter().enumerate() {
                    let _ = writeln!(
                        content,
                        "{:.5} {:.5} {}",
                        q.x,
                        p.h - q.y,
                        if i == 0 { "m" } else { "l" }
                    );
                }
                content.push_str(if *w == 0. { "h f\n" } else { "S\n" });
            }
            Mark::Text(q, text, size, _, bold, angle) => {
                let f = usize::from(*bold);
                let (encoded, width) = fonts[f].encode(text)?;
                let (s, c) = (-*angle).sin_cos();
                let x = q.x - size * (width * 0.5 * c - 0.35 * s);
                let y = p.h - q.y - size * (width * 0.5 * s + 0.35 * c);
                let _=writeln!(content,"BT /F{} {size:.5} Tf {c:.7} {s:.7} {:.7} {c:.7} {x:.5} {y:.5} Tm <{encoded}> Tj ET",f+1,-s);
            }
        }
        if content.len() > 48 * 1024 * 1024 {
            return Err("Blatt enthält zu viele Zeichenobjekte.".into());
        }
    }
    content.push_str("Q\n");
    stream(content.as_bytes(), false)
}
pub(super) fn write(layouts: &[Layout], s: &Sheets) -> Result<Vec<u8>, String> {
    if layouts.is_empty() {
        return Err("Keine druckbaren Blätter.".into());
    }
    let mut fonts = [
        Font::new("Inter-Regular", REG)?,
        Font::new("Inter-SemiBold", SEMI)?,
    ];
    let mut streams = Vec::new();
    for (i, l) in layouts.iter().enumerate() {
        streams.push(page(l, &mut fonts).map_err(|e| format!("{} · {e}", s.pages[i].nr))?);
    }
    let id = |i: usize| 13 + i * 2;
    let kids = (0..layouts.len())
        .map(|i| format!("{} 0 R", id(i)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", layouts.len()).into_bytes(),
    ];
    for font in &fonts {
        font.objects(&mut objects)?
    }
    for (i, (l, stream)) in layouts.iter().zip(streams).enumerate() {
        let mut links = String::new();
        let mm = |x: f32| x as f64 * PT;
        for win in &l.windows {
            for super::blattarten::Verweis { ort: p, ziel, .. } in &win.pins {
                let Some((j, v)) = super::layout::linked(s, ziel) else {
                    continue;
                };
                let r = layouts[j].windows[v].rect;
                let h = layouts[j].page.h;
                let _=write!(links,"<< /Type /Annot /Subtype /Link /Rect [{:.4} {:.4} {:.4} {:.4}] /Border [0 0 0] /Dest [{} 0 R /FitR {:.4} {:.4} {:.4} {:.4}] >> ",mm(p.x-4.),mm(l.page.h-p.y-4.),mm(p.x+4.),mm(l.page.h-p.y+4.),id(j),mm(r.left()),mm(h-r.bottom()),mm(r.right()),mm(h-r.top()));
            }
        }
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Resources << /Font << /F1 3 0 R /F2 8 0 R >> >> /Contents {} 0 R /Annots [{links}] >>",mm(l.page.w),mm(l.page.h),id(i)+1).into_bytes());
        objects.push(stream);
    }
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let count = objects.len() + 1;
    let mut xref = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for (i, o) in objects.into_iter().enumerate() {
        let _ = writeln!(xref, "{:010} 00000 n ", out.len());
        let _ = writeln!(out, "{} 0 obj", i + 1);
        out.extend(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let start = out.len();
    let _ = write!(
        out,
        "{xref}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    );
    Ok(out)
}
