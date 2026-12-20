//! Plattenstärken je Möbel. Fehlt ein Wert, gilt die ursprüngliche Geometrie.
//! Die Liste liest die tatsächlichen Volumenkörper vor jeder Öffnungsbewegung.
use super::*;
use eframe::egui::{DragValue, Ui};
use std::fmt::Write as _;

// Bezeichnung, Dickenachse, Spalte, Nummer von unten. 0 bedeutet gemeinsam.
pub(super) type Tag = (&'static str, usize, usize, usize);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Boards {
    pub(super) case_mm: Option<u16>,
    pub(super) front_mm: Option<u16>,
    pub(super) back_mm: Option<u16>,
    pub(super) shelf_mm: Option<u16>,
}
impl Asset {
    pub(super) fn inside(&self, w: f64, d: f64, h: f64) -> (f64, f64, f64, f64) {
        let (pl, auto, _, _) = koerper::inside(w, d, h, self.lift);
        let t = self.boards.case_mm.map_or(auto, f64::from);
        (pl, t, pl + t, h - t)
    }
}
impl Boards {
    pub(super) fn empty(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn back(self, t: f64) -> f64 {
        self.back_mm.map_or(t * 0.5, f64::from)
    }
    pub(super) fn front(self, t: f64) -> f64 {
        self.front_mm.map_or(t, f64::from)
    }
    pub(super) fn shelf(self, auto: f64) -> f64 {
        self.shelf_mm.map_or(auto, f64::from)
    }
    pub(super) fn front_y(self, d: f64, t: f64) -> f64 {
        // Griff und Außenmaße bleiben bei stärkerer Front am selben Ort.
        d - 1.6 * t + (t - self.front(t))
    }
    pub(super) fn shelf_depth(self, d: f64, t: f64) -> f64 {
        self.front_y(d, t) - 0.12 * t - self.back(t)
    }
    pub(super) fn validate(
        self,
        a: &Asset,
        d: f64,
        t: f64,
        low: f64,
        high: f64,
    ) -> Result<(), String> {
        if self.empty() {
            return Ok(());
        }
        let valid = |v: Option<u16>, lo, hi| v.is_none_or(|x| (lo..=hi).contains(&x));
        if a.bays.is_empty()
            || !valid(self.case_mm, 8, 50)
            || !valid(self.front_mm, 6, 50)
            || !valid(self.back_mm, 3, 40)
            || !valid(self.shelf_mm, 6, 50)
        {
            return Err("Plattenstärken für dieses Möbel prüfen.".into());
        }
        let back = self.back(t);
        let y = self.front_y(d, t);
        if high - low < 30. || self.shelf_depth(d, t) < 20. || y - back <= t {
            return Err("Platten lassen zu wenig Platz im Korpus.".into());
        }
        for b in &a.bays {
            if b.front != Front::Rail {
                continue;
            }
            let ((lo, hi), _) = b.zones(low, high, t);
            let span = hi - lo;
            let z = |k: Stop| k.z(span);
            let top = z(b.stops.last().copied().unwrap_or(Stop::Ratio(1000)));
            let below = z(b
                .stops
                .iter()
                .rev()
                .nth(1)
                .copied()
                .unwrap_or(Stop::Ratio(0)));
            let axis = top - ((span * 0.065).min((top - below) / 2.));
            let half = self.shelf(t.min(span * 0.031)) * 0.5;
            if back > d * 0.46
                || y < d * 0.46 + t
                || axis < t * 0.5
                || axis + t * 0.5 > span
                || b.stops.iter().enumerate().any(|(i, &s)| {
                    (axis - z(s)).abs() < t * 0.5 + half
                        && y - t * 0.12 - f64::from(b.setback((i + 1) as u8)) > d * 0.46
                })
            {
                return Err("Kleiderstange und Platten überschneiden sich.".into());
            }
        }
        Ok(())
    }
}
pub(in crate::moebel) struct Line {
    pub(in crate::moebel) tag: Tag,
    pub(in crate::moebel) xyz: [f64; 3],
    pub(in crate::moebel) uvt: [f64; 3],
    pub(in crate::moebel) finish: Finish,
}
fn decimal(n: f64) -> String {
    format!("{n:.2}").replace('.', ",")
}
fn number(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        n.to_string()
    }
}
impl Piece {
    pub(in crate::moebel) fn board_list(&self) -> Result<Vec<Line>, String> {
        let a = self
            .asset
            .as_ref()
            .filter(|a| !a.bays.is_empty())
            .ok_or("Kein Korpus")?;
        a.validate(self)?;
        Ok(self
            .solids(None)
            .into_iter()
            .filter_map(|p| {
                let tag = p.board?;
                let [x, y, z, end_x, end_y, end_z] = p.bounds;
                let (w, d, h) = (end_x - x, end_y - y, end_z - z);
                let uvt = match tag.1 {
                    0 => [d, h, w],
                    1 => [w, h, d],
                    _ => [w, d, h],
                };
                let front = matches!(tag.0, "Tür links" | "Tür rechts" | "Schubladenfront")
                    || (tag.0 == "Regalboden" && !a.bays[tag.2 - 1].doors());
                let finish = if front { self.finish } else { a.frame };
                Some(Line {
                    tag,
                    xyz: [x, y, z],
                    uvt,
                    finish,
                })
            })
            .collect())
    }
    pub(super) fn board_report(&self, it: bool) -> Result<String, String> {
        let rows = self.board_list()?;
        let area = rows.iter().map(|r| r.uvt[0] * r.uvt[1]).sum::<f64>() / 1e6;
        Ok(format!(
            "{} {} · {} m²",
            rows.len(),
            if it { "pannelli" } else { "Platten" },
            decimal(area)
        ))
    }
}
fn csv(rows: &[Line]) -> String {
    let mut text="Pos;Teil;Spalte;Nr von unten;U mm;V mm;Dicke mm;Dickenachse;X mm;Y mm;Z mm;Oberfläche;Stand\r\n".to_string();
    for (i, r) in rows.iter().enumerate() {
        let (label, axis, col, n) = r.tag;
        let [u, v, t] = r.uvt.map(decimal);
        let [x, y, z] = r.xyz.map(decimal);
        writeln!(
            text,
            "{};{label};{};{};{u};{v};{t};{};{x};{y};{z};{};Modellmaß ohne Fertigungsfreigabe\r",
            i + 1,
            number(col),
            number(n),
            ["X", "Y", "Z"][axis],
            r.finish.data().0
        )
        .unwrap();
    }
    text
}
fn field(
    ui: &mut Ui,
    name: &str,
    slot: &mut Option<u16>,
    range: std::ops::RangeInclusive<u16>,
    default: f64,
) {
    ui.horizontal_wrapped(|ui| {
        let mut fixed = slot.is_some();
        if ui.checkbox(&mut fixed, name).changed() {
            *slot = fixed.then_some((default.round() as u16).clamp(*range.start(), *range.end()));
        }
        if let Some(mm) = slot {
            ui.add(DragValue::new(mm).range(range).suffix(" mm"));
        } else {
            ui.small("Automatisch");
        }
    });
}
impl Gallery {
    pub(super) fn plates_button(&mut self, ui: &mut Ui) {
        if self.piece.has_bays() {
            ui.toggle_value(&mut self.boards_open, "Platten")
                .on_hover_text("Plattenstärken und Teileliste für das gesamte Möbel");
        }
    }
}
pub(super) fn panel(ui: &mut Ui, f: &mut Piece) -> bool {
    let a = f.asset.as_mut().unwrap();
    let [w, d, h] = f.size.map(|v| 1000. * v);
    let (_, auto, _, _) = koerper::inside(w, d, h, a.lift);
    ui.label(crate::app::bold("Platten am ganzen Möbel", 13.).color(crate::app::TEAL));
    field(ui, "Korpus", &mut a.boards.case_mm, 8..=50, auto);
    rueckwand::panel(ui, a, [w, d, h]);
    let b = &mut a.boards;
    let t = b.case_mm.map_or(auto, f64::from);
    field(ui, "Front", &mut b.front_mm, 6..=50, t);
    field(ui, "Rückwand", &mut b.back_mm, 3..=40, t * 0.5);
    field(ui, "Regalböden", &mut b.shelf_mm, 6..=50, t);
    ui.separator();
    let rows = match f.board_list() {
        Ok(r) => r,
        Err(e) => {
            ui.colored_label(crate::app::RED, e);
            return false;
        }
    };
    let copy=ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} Platten", rows.len()));
        if ui
            .button("CSV kopieren")
            .on_hover_text("Modellmaße der Vorschau mit Position und Oberfläche kopieren")
            .clicked()
        {
            ui.ctx().copy_text(csv(&rows));
        }
        ui.button("Werkstattkopie").on_hover_text("Vorschau als eigene Konstruktion öffnen. Teile auf ganze Millimeter runden. Original behalten.").clicked()
    }).inner;
    ui.small("Vorschau · U × V × Dicke in mm");
    ui.small("Ohne Sockel, Griffe und Stangen. Keine Fertigungsfreigabe.");
    for (i, r) in rows.iter().enumerate() {
        let (label, _, col, n) = r.tag;
        let mut name = format!("{:02}  {label}", i + 1);
        if col != 0 {
            let at = if label == "Rückwand" {
                "ab Sp."
            } else {
                "Sp."
            };
            name += &format!(" · {at} {col}")
        }
        if n != 0 {
            name += &format!(" · Nr. {n}")
        }
        ui.label(name);
        ui.small(format!(
            "{} · {}",
            r.uvt.map(decimal).join(" × "),
            r.finish.data().0
        ));
    }
    copy
}

#[test]
fn schrank_platten_katalog_und_liste() {
    let mut total = 0;
    for spec in ALL.iter().filter(|s| !s.layout.is_empty()) {
        total += 1;
        let mut f = Piece::preset(spec, String::new());
        let rows = f.board_list().unwrap();
        let workshop =
            werkstatt::Design::from_asset(&f).unwrap_or_else(|e| panic!("{} · {e}", spec.key));
        assert!(workshop.title().contains("Werkstattkopie"));
        let mut count = 3 + spec.layout.len() + 1;
        for b in &f.asset.as_ref().unwrap().bays {
            let (s, k) = b.counts();
            count += s + 5 * k + usize::from(b.stack.is_some()) + usize::from(b.doors());
        }
        assert_eq!(rows.len(), count, "{}", spec.key);
        let out = csv(&rows);
        assert_eq!(out.lines().count(), count + 1);
        assert!(out.lines().all(|l| l.split(';').count() == 13));
        let a = f.asset.as_mut().unwrap();
        a.boards = Boards {
            case_mm: Some(18),
            front_mm: Some(20),
            back_mm: Some(8),
            shelf_mm: Some(22),
        };
        let rows = f
            .board_list()
            .unwrap_or_else(|e| panic!("{} {e}", spec.key));
        werkstatt::Design::from_asset(&f).unwrap_or_else(|e| panic!("{} · {e}", spec.key));
        assert_eq!(rows.len(), count);
        for row in rows {
            let t = match row.tag.0 {
                "Regalboden" => 22.,
                "Rückwand" => 8.,
                "Tür links" | "Tür rechts" | "Schubladenfront" => 20.,
                label if label.starts_with("Kasten") => continue,
                _ => 18.,
            };
            assert!((row.uvt[2] - t).abs() < 1e-6);
            assert!(row.uvt.iter().all(|&x| x > 0.));
        }
    }
    println!("{total} Schrankvorlagen mit automatischen und festen Platten geprüft");
    assert!(total > 10);
}
#[test]
fn schrank_platten_ruecksprung_und_konflikte() {
    let mut f = Piece::preset(ALL.iter().find(|s| s.key == "R02").unwrap(), String::new());
    f.size = [1.8, 0.62, 2.25];
    let a = f.asset.as_mut().unwrap();
    a.bays = vec![Bay::new(Front::Open, 4); 3];
    a.bays[1].set_setback(3, 40);
    a.boards = Boards {
        case_mm: Some(22),
        front_mm: Some(20),
        back_mm: Some(8),
        shelf_mm: Some(25),
    };
    let rows = f.board_list().unwrap();
    let s = rows
        .iter()
        .find(|r| r.tag == ("Regalboden", 2, 2, 3))
        .unwrap();
    assert_eq!(s.uvt.map(decimal), ["570,67", "536,16", "25,00"]);
    assert_eq!(s.xyz[1], 8.);
    assert!(csv(&rows).contains("Regalboden;2;3;570,67;536,16;25,00;Z;"));
    let a = f.asset.as_mut().unwrap();
    a.bays[1].set_setback(3, 557);
    assert!(f.board_list().is_err());
    let a = f.asset.as_mut().unwrap();
    a.bays[1].set_setback(3, 0);
    for (b, mm) in a.bays.iter_mut().zip([570, 571, 571]) {
        b.fixed_mm = Some(mm)
    }
    assert!(f.board_list().is_ok());
    f.asset.as_mut().unwrap().boards.case_mm = Some(21);
    assert!(f.board_list().is_err());
}
