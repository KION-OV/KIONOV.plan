//! Streifenaufteilung in Zehntelmillimetern, ohne Richtungswechsel der Faser.
use super::{ausgabe::cell, blatt::esc, Board, Design, R};
use crate::app::{bold, INK, RED, SUB, TEAL};
use eframe::egui::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Stock {
    pub x: i32,
    pub y: i32,
    pub trim: i32,
    pub kerf: i32,
}
impl Default for Stock {
    fn default() -> Self {
        Self {
            x: 2800,
            y: 2070,
            trim: 10,
            kerf: 32,
        }
    }
}
struct Part {
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
#[derive(Default)]
struct Sheet {
    parts: Vec<Part>,
    rows: Vec<(i32, i32, i32)>,
}
pub(super) struct Layout {
    stock: Stock,
    sheets: Vec<Sheet>,
    open: Vec<usize>,
}
fn mm(n: i32) -> f64 {
    n as f64 / 10.
}
fn dims(a: &Board) -> [i32; 2] {
    let mut d = a.blank();
    if a.grain {
        d.swap(0, 1)
    }
    d
}
impl Stock {
    pub(super) fn fits(self, b: &Board, ply: super::Ply) -> bool {
        let Some([x, y]) = ply.size() else {
            return false;
        };
        let [w, h] = dims(b);
        ply.gauges().contains(&b.uv()[2])
            && w <= 10 * (x - 2 * self.trim)
            && h <= 10 * (y - 2 * self.trim)
    }
    fn for_board(self, b: &Board) -> Self {
        if let Some([x, y]) = super::Ply::named(&b.substrate).size() {
            Self { x, y, ..self }
        } else {
            self
        }
    }
    pub(super) fn layout(self, boards: &[Board]) -> R<Layout> {
        if !(100..=12000).contains(&self.x)
            || !(100..=12000).contains(&self.y)
            || !(0..=100).contains(&self.trim)
            || !(1..=200).contains(&self.kerf)
            || self.x.min(self.y) <= 2 * self.trim
        {
            return Err("Plattenmaß, Besäumung und Sägefuge prüfen.".into());
        }
        let mut plan = Layout {
            stock: self,
            sheets: vec![],
            open: vec![],
        };
        let t = 10 * self.trim;
        let mut groups = BTreeMap::<_, Vec<usize>>::new();
        for (i, b) in boards.iter().enumerate() {
            let s = self.for_board(b);
            let (right, bottom) = (10 * s.x - t, 10 * s.y - t);
            let [w, h] = dims(b);
            if w > right - t || h > bottom - t {
                plan.open.push(i);
                continue;
            }
            groups
                .entry((&b.substrate, b.decor, b.surface().0, b.uv()[2]))
                .or_default()
                .push(i);
        }
        for (_, mut ids) in groups {
            let s = self.for_board(&boards[ids[0]]);
            let (right, bottom) = (10 * s.x - t, 10 * s.y - t);
            ids.sort_by_key(|&i| {
                let [w, h] = dims(&boards[i]);
                (-h, -w, i)
            });
            let start = plan.sheets.len();
            for id in ids {
                let [w, h] = dims(&boards[id]);
                let mut best = None;
                for (i, s) in plan.sheets.iter().enumerate().skip(start) {
                    for (j, &(x, _, height)) in s.rows.iter().enumerate() {
                        if x + w <= right && h <= height {
                            let key = (height - h, right - x - w, i, j);
                            if best.is_none_or(|old| key < old) {
                                best = Some(key)
                            }
                        }
                    }
                }
                let (sheet, row) = if let Some((_, _, i, j)) = best {
                    (i, j)
                } else {
                    let mut slot = None;
                    for i in start..plan.sheets.len() {
                        let y = plan.sheets[i]
                            .rows
                            .last()
                            .map_or(t, |&(_, y, r)| y + r + self.kerf);
                        if y + h <= bottom {
                            slot = Some((i, y));
                            break;
                        }
                    }
                    let (i, y) = slot.unwrap_or_else(|| {
                        plan.sheets.push(Sheet::default());
                        (plan.sheets.len() - 1, t)
                    });
                    let rows = &mut plan.sheets[i].rows;
                    rows.push((t, y, h));
                    (i, rows.len() - 1)
                };
                let s = &mut plan.sheets[sheet];
                let (x, y, _) = s.rows[row];
                s.parts.push(Part { id, x, y, w, h });
                s.rows[row].0 += w + self.kerf;
            }
        }
        Ok(plan)
    }
}
impl Sheet {
    fn summary(&self, b: &[Board], s: Stock) -> String {
        let a = &b[self.parts[0].id];
        let s = s.for_board(a);
        let area: f64 = self.parts.iter().map(|p| mm(p.w) * mm(p.h)).sum();
        format!(
            "{} · {} · {} mm · {} × {} mm · {:.1} % belegt",
            a.substrate,
            a.surface().0,
            a.uv()[2],
            s.x,
            s.y,
            100. * area / f64::from(s.x * s.y)
        )
    }
}
impl Layout {
    pub(super) fn counts(&self) -> (usize, usize) {
        (self.sheets.len(), self.open.len())
    }
    pub(super) fn preview(&self, ui: &mut Ui, size: Vec2, idx: &mut usize, b: &[Board]) {
        let n = self.sheets.len();
        *idx = (*idx).min(n.saturating_sub(1));
        if !self.open.is_empty() {
            ui.colored_label(RED, format!("{} zu groß · siehe Mappe", self.open.len()))
                .on_hover_text(
                    self.open
                        .iter()
                        .map(|i| format!("T{:03}", i + 1))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
        }
        if n == 0 {
            ui.label("Keine belegten Platten.");
            return;
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(*idx > 0, Button::new("‹")).clicked() {
                *idx -= 1
            }
            ui.label(bold(format!("Platte {} / {n}", *idx + 1), 15.));
            if ui.add_enabled(*idx + 1 < n, Button::new("›")).clicked() {
                *idx += 1
            }
        });
        let sheet = &self.sheets[*idx];
        let s = self.stock.for_board(&b[sheet.parts[0].id]);
        let title = sheet.summary(b, s);
        ui.add(Label::new(&title).truncate()).on_hover_text(&title);
        let k = ((size.x - 8.) / s.x as f32).min((size.y - 124.).max(40.) / s.y as f32) / 10.;
        let (r, _) = ui.allocate_exact_size(
            vec2(s.x as f32 * 10. * k, s.y as f32 * 10. * k),
            Sense::hover(),
        );
        let painter = ui.painter();
        painter.rect_filled(r, 1., Color32::from_rgb(220, 227, 228));
        for p in &sheet.parts {
            let v = |x: i32, y: i32| vec2(x as f32 * k, y as f32 * k);
            let z = Rect::from_min_size(r.min + v(p.x, p.y), v(p.w, p.h));
            let id = format!("T{:03}", p.id + 1);
            painter.rect_filled(z, 1., Color32::from_rgb(202, 235, 229));
            painter.rect_stroke(z, 1., Stroke::new(1_f32, TEAL), StrokeKind::Inside);
            if z.width() > 38. && z.height() > 16. {
                painter.text(
                    z.center(),
                    Align2::CENTER_CENTER,
                    &id,
                    FontId::proportional(12.),
                    INK,
                );
            }
            ui.interact(z, ui.id().with(p.id), Sense::hover())
                .on_hover_text(format!(
                    "{id} · {}\n{} × {} mm",
                    b[p.id].name,
                    mm(p.w),
                    mm(p.h)
                ));
        }
        ui.colored_label(SUB, "Faser →    ·    Ursprung oben links");
    }
    pub(super) fn export(&self, d: &Design, digest: &str) -> (String, String) {
        let mut csv="\u{feff}Platte;Teil;X;Y;Laenge;Breite;Faser;Traeger;Dekor;Dicke;Platte_X;Platte_Y;Rand;Saegefuge\r\n".to_string();
        let s = self.stock;
        let mut html = format!(
            r##"<!doctype html><html lang="de"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline'"><title>Zuschnitt · KIONOV.plan</title><style>
*{{box-sizing:border-box}}body{{margin:auto;max-width:920px;background:#eef3f3;color:#19343c;font:15px/1.5 'Segoe UI',sans-serif;overflow-wrap:anywhere}}section{{padding:5%;margin:16px auto;background:white;break-before:page}}section:first-child{{break-before:auto}}header,a{{color:#08786e}}h1{{font-size:26px;margin:12px 0}}strong{{color:#a73532}}svg{{display:block;width:100%;height:auto;max-height:48vh;margin:12px auto}}table{{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}}td,th{{text-align:left;border-bottom:1px solid #d6e5e3;padding:4px}}@media print{{body{{background:white;font-size:10pt}}section{{margin:0;padding:0}}svg{{max-height:130mm}}}}</style>
<section><header><a href="Werkstatt.html">KIONOV.plan · Tischlerei</a>　·　{}</header><h1>{} · Zuschnitt</h1><p>{} Rohplatten · {} Teile · <strong>{} offen</strong></p><p>Standard {} × {} mm · Rand je {} mm · Sägefuge {:.1} mm. Herstellerformate je Platte beachten.</p>
<p>Faser nach rechts. X und Y ab der linken oberen Plattenecke in mm. Erst Streifen bilden, dann die Rohlinge trennen und auf Breite bringen. Auslastung bezogen auf das volle Plattenformat.</p>
<p>Vorschlag zur Prüfung. Formate, Reststreifen, Aufmaß und Bearbeitungszugaben vor dem Zuschnitt klären. Keine Maschinenfreigabe.</p>"##,
            &digest[..10],
            esc(&d.name),
            self.sheets.len(),
            d.boards.len(),
            self.open.len(),
            s.x,
            s.y,
            s.trim,
            mm(s.kerf)
        );
        let mut record = |key: String, id: usize, x: String, y: String| {
            let b = &d.boards[id];
            let s = s.for_board(b);
            let [w, h] = dims(b);
            csv += &format!(
                "{key};T{:03};{x};{y};{:.1};{:.1};{};{};{};{};{};{};{};{:.1}\r\n",
                id + 1,
                mm(w),
                mm(h),
                if b.grain { "V" } else { "U" },
                cell(&b.substrate),
                cell(b.surface().0),
                b.uv()[2],
                s.x,
                s.y,
                s.trim,
                mm(s.kerf)
            );
        };
        for &i in &self.open {
            record("OFFEN".into(), i, String::new(), String::new());
            let [w, h] = dims(&d.boards[i]);
            html += &format!(
                "<p><strong>T{:03} · {} · {} × {} mm passt nicht auf das Format.</strong></p>",
                i + 1,
                esc(&d.boards[i].name),
                mm(w),
                mm(h)
            );
        }
        for (i, sh) in self.sheets.iter().enumerate() {
            html += &format!(
                "<p><a href=\"#P{i}\">Platte {} · {}</a></p>",
                i + 1,
                esc(&sh.summary(&d.boards, s))
            );
        }
        html += "</section>";
        for (i, sh) in self.sheets.iter().enumerate() {
            let s = s.for_board(&d.boards[sh.parts[0].id]);
            html += &format!(
                r##"<section id="P{i}"><header>KIONOV.plan　·　{}　·　Faser →</header><h1>Platte {} · {} × {} mm</h1>{}<svg viewBox="0 0 {} {}"><rect class="stock" width="{5}" height="{6}" fill="#e4ebeb"/>"##,
                &digest[..10],
                i + 1,
                s.x,
                s.y,
                esc(&sh.summary(&d.boards, s)),
                s.x * 10,
                s.y * 10
            );
            for p in &sh.parts {
                html += &format!(
                    r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#c6e7e2" stroke="#08786e" stroke-width="12"/>"##,
                    p.x, p.y, p.w, p.h
                );
                let font = (p.w / 4).min(p.h / 2).min(s.x / 5);
                if font >= s.x / 10 {
                    html += &format!(
                        r##"<text x="{}" y="{}" font-size="{font}" text-anchor="middle" fill="#19343c">T{:03}</text>"##,
                        p.x + p.w / 2,
                        p.y + p.h / 2 + font / 3,
                        p.id + 1
                    )
                }
            }
            html+="</svg><table><thead><tr><th>Teil</th><th>X</th><th>Y</th><th>Rohmaß</th></tr></thead><tbody>";
            for p in &sh.parts {
                record(
                    format!("P{:03}", i + 1),
                    p.id,
                    format!("{:.1}", mm(p.x)),
                    format!("{:.1}", mm(p.y)),
                );
                html+=&format!("<tr><td><a href=\"Werkstatt.html#T{:03}\">T{:03}</a></td><td>{}</td><td>{}</td><td>{} × {}</td></tr>",p.id+1,p.id+1,mm(p.x),mm(p.y),mm(p.w),mm(p.h));
            }
            html += "</tbody></table></section>";
        }
        (csv, html)
    }
}
#[test]
fn werkstatt_zuschnitt_alle_vorlagen() -> R<()> {
    for m in Design::library() {
        let s = Stock::default();
        let layout = s.layout(&m.boards)?;
        let mut ids = layout.open.clone();
        for sheet in &layout.sheets {
            let first = &m.boards[sheet.parts[0].id];
            for (i, p) in sheet.parts.iter().enumerate() {
                ids.push(p.id);
                let b = &m.boards[p.id];
                assert_eq!(
                    (&first.substrate, first.decor, first.uv()[2]),
                    (&b.substrate, b.decor, b.uv()[2])
                );
                assert_eq!([p.w, p.h], dims(b));
                assert!(p.x >= 100 && p.y >= 100 && p.x + p.w <= 27900 && p.y + p.h <= 20600);
                for a in &sheet.parts[..i] {
                    assert!(
                        a.x + a.w + 32 <= p.x
                            || p.x + p.w + 32 <= a.x
                            || a.y + a.h + 32 <= p.y
                            || p.y + p.h + 32 <= a.y
                    )
                }
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, (0..m.boards.len()).collect::<Vec<_>>());
    }
    let s = Stock {
        x: 1020,
        y: 520,
        trim: 10,
        kerf: 32,
    };
    let mut b = Board::new("Front", [0; 3], [500, 1000, 19], 2, 0);
    let mut m = Design::line();
    m.boards = vec![b.clone()];
    let l = s.layout(&m.boards)?;
    assert_eq!(l.open, vec![0]);
    assert!(l
        .export(&m, "0000000000")
        .0
        .contains("OFFEN;T001;;;500.0;1000.0"));
    b.grain = true;
    let l = s.layout(&[b.clone()])?;
    assert!(l.open.is_empty());
    b.dims[1] = 500;
    assert_eq!(s.layout(&[b.clone(), b.clone()])?.sheets.len(), 2);
    b.edge[2] = 16;
    let l = s.layout(&[b.clone(), b])?;
    assert_eq!(l.sheets.len(), 1);
    assert_eq!(l.sheets[0].parts[1].x, 5116);
    assert!(Stock {
        x: 100,
        trim: 50,
        ..s
    }
    .layout(&[])
    .is_err());
    Ok(())
}
