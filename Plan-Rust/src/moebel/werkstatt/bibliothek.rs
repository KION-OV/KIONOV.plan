//! Unabhängiger Werkstattentwurf aus den tatsächlichen 3D-Platten.
//! Die Quelle enthält ausschließlich lokale Möbelmaße, keine Gebäudeadresse.
use super::*;
use eframe::egui::Ui;
use std::fmt::Write as _;
#[cfg(test)]
mod tests;

impl Board {
    pub(super) fn needs_ply(&self) -> bool {
        self.origin.is_some() && self.substrate == "Träger offen"
    }
}

impl Design {
    pub(super) fn fill_open(&mut self, stock: zuschnitt::Stock, ply: Ply) -> R<usize> {
        self.check()?;
        stock.layout(&[])?;
        let mut count = 0;
        for b in &mut self.boards {
            if b.needs_ply() && stock.fits(b, ply) {
                b.substrate = ply.name().into();
                count += 1;
            }
        }
        Ok(count)
    }
    pub(super) fn missing_materials(&mut self, ui: &mut Ui, stock: zuschnitt::Stock) -> R<bool> {
        let open = self.boards.iter().filter(|b| b.needs_ply()).count();
        if open == 0 {
            return Ok(false);
        }
        ui.separator();
        let unit = if open == 1 { "Teil" } else { "Teile" };
        ui.label(crate::app::bold(format!("{open} {unit} ohne Träger"), 14.));
        ui.small("Nur passende Stärken und Formate belegen");
        for (ply, brand) in [(Ply::WisaPremium, "WISA"), (Ply::GarnicaPoplar, "Garnica")] {
            let n = self
                .boards
                .iter()
                .filter(|b| b.needs_ply() && stock.fits(b, ply))
                .count();
            let unit = if n == 1 { "Teil" } else { "Teile" };
            if ui
                .add_enabled(
                    n > 0,
                    eframe::egui::Button::new(format!("{brand} · {n} {unit}")),
                )
                .on_hover_text(ply.name())
                .clicked()
            {
                self.fill_open(stock, ply)?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Group {
    Case,
    Front,
    Shelf,
    Back,
    Box,
}
impl Group {
    fn name(self) -> &'static str {
        match self {
            Self::Case => "Korpus",
            Self::Front => "Fronten",
            Self::Shelf => "Regalböden",
            Self::Back => "Rückwand",
            Self::Box => "Schubkästen",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    model: String,
    part: String,
    number: usize,
    group: Group,
    finish: Finish,
    axis: usize,
    start_um: [i32; 3],
    end_um: [i32; 3],
}
pub(super) fn mm(um: i32) -> i32 {
    (um + 500) / 1000
}
fn uv<T: Copy>([x, y, z]: [T; 3], axis: usize) -> [T; 3] {
    match axis {
        0 => [y, z, x],
        1 => [x, z, y],
        _ => [x, y, z],
    }
}
impl Origin {
    pub(super) fn valid(&self) -> bool {
        label(&self.model)
            && label(&self.part)
            && (1..=768).contains(&self.number)
            && self.axis <= 2
            && (0..3).all(|k| {
                self.start_um[k] >= 0
                    && self.end_um[k] <= 12_000_000
                    && self.start_um[k] < self.end_um[k]
            })
    }
    /// BIM-35 · Seitenverkehrt in einem Möbel dieser Breite in mm.
    pub(super) fn spiegeln(&mut self, breite: i32) {
        let (a, e) = (self.start_um[0], self.end_um[0]);
        self.start_um[0] = (1000 * breite - e).max(0);
        self.end_um[0] = self.start_um[0] + e - a;
    }
    fn uvt(&self) -> [i32; 3] {
        uv(
            std::array::from_fn(|k| self.end_um[k] - self.start_um[k]),
            self.axis,
        )
    }
    fn rounded(&self) -> ([i32; 3], [i32; 3]) {
        let pos = self.start_um.map(mm);
        // Dieselbe Ebene bei benachbarten Teilen immer an dieselbe Kante legen.
        (pos, std::array::from_fn(|i| mm(self.end_um[i]) - pos[i]))
    }
    pub(super) fn label(&self) -> String {
        let [u, v, t] = self
            .uvt()
            .map(|n| format!("{:.3}", n as f64 / 1000.).replace('.', ","));
        format!(
            "3D · {} · {} · {u} × {v} × {t} mm",
            self.part,
            self.finish.data().0
        )
    }
}
impl Board {
    pub(super) fn surface(&self) -> (&'static str, [u8; 3]) {
        if self.decor == 0 {
            if let Some(o) = &self.origin {
                return o.finish.data();
            }
        }
        let (label, rgb, _) = DECORS[self.decor];
        (label, rgb)
    }
    pub(super) fn source_note(&self, ui: &mut Ui) {
        if let Some(o) = &self.origin {
            ui.small(o.label())
                .on_hover_text("U × V × Dicke des Bibliotheksteils vor der Rundung");
        }
    }
    fn suggested_edge(&self) -> Option<[i32; 4]> {
        let o = self.origin.as_ref()?;
        if o.axis != self.axis || self.edge != [0; 4] {
            return None;
        }
        match (o.group, self.axis) {
            (Group::Front, 1) => Some([10; 4]),
            (Group::Case, 0) => Some([0, 10, 0, 0]),
            (Group::Case | Group::Shelf, 2) => Some([0, 0, 0, 10]),
            _ => None,
        }
    }
}
impl Design {
    pub(in crate::moebel) fn from_asset(f: &Piece) -> R<Self> {
        let rows = f.board_list()?;
        let mut boards = Vec::with_capacity(rows.len());
        for (i, line) in rows.into_iter().enumerate() {
            let (role, axis, col, row) = line.tag;
            let group = match role {
                "Schubladenfront" | "Tür links" | "Tür rechts" => Group::Front,
                "Regalboden" => Group::Shelf,
                "Rückwand" => Group::Back,
                name if name.starts_with("Kasten") => Group::Box,
                _ => Group::Case,
            };
            let mut part = role.to_owned();
            if col != 0 {
                let at = if role == "Rückwand" { "ab Sp." } else { "Sp." };
                write!(part, " · {at} {col}").unwrap()
            }
            if row != 0 {
                write!(part, " · Nr. {row}").unwrap()
            }
            let [u, v, t] = line.uvt;
            let dims = match axis {
                0 => [t, u, v],
                1 => [u, t, v],
                _ => [u, v, t],
            };
            let um = |x: f64| (1000. * x).round() as i32;
            let o = Origin {
                model: f.name().into(),
                part,
                number: i + 1,
                group,
                finish: line.finish,
                axis,
                start_um: line.xyz.map(um),
                end_um: std::array::from_fn(|k| um(line.xyz[k] + dims[k])),
            };
            let (pos, dims) = o.rounded();
            if !o.valid() || dims.contains(&0) {
                return Err(format!(
                    "{} lässt sich nicht auf ganze mm übertragen.",
                    o.part
                ));
            }
            let mut b = Board::new(&o.part, pos, dims, axis, 0);
            b.substrate = "Träger offen".into();
            b.grain = axis != 2;
            b.origin = Some(o);
            boards.push(b);
        }
        let mut m = Self {
            name: format!("{} · Werkstattkopie", f.name()),
            kitchen: f.family == Family::Kitchen,
            system: None,
            boards,
            orders: vec![
                "3D-Kopie · auf ganze mm gerundet. Abweichungen in Modellvergleich.csv prüfen."
                    .into(),
                "Sockel, Griffe, Kleiderstangen und Beschläge separat ergänzen. Tiefe ohne Griff."
                    .into(),
                "Träger, Oberfläche, Kanten, Faser, Fugen und Auszüge vor Fertigung prüfen.".into(),
            ],
        };
        if m.boards
            .iter()
            .filter(|b| {
                b.origin
                    .as_ref()
                    .is_some_and(|o| matches!(o.group, Group::Back))
            })
            .count()
            > 1
        {
            m.orders.push(
                "Geteilte Rückwand · Auflage am Stoß und Befestigung an den Trennwänden prüfen."
                    .into(),
            );
        }
        m.check()?;
        Ok(m)
    }
    pub(super) fn comparison(&self) -> Option<String> {
        if self.boards.iter().all(|b| b.origin.is_none()) {
            return None;
        }
        let mut out="\u{feff}ID;Vorlage;Quellnummer;Quellteil;Oberfläche_3D;Achse_3D;Achse_Werkstatt;Richtung;Start_3D_mm;Start_Werkstatt_mm;Maß_3D_mm;Maß_Werkstatt_mm;Abweichung_Maß_mm;Abweichung_Start_mm\r\n".to_string();
        for (i, b) in self.boards.iter().enumerate() {
            let Some(o) = &b.origin else { continue };
            for (k, key) in ["X", "Y", "Z"].iter().enumerate() {
                let p = o.start_um[k] as f64 / 1000.;
                let d = (o.end_um[k] - o.start_um[k]) as f64 / 1000.;
                let axis = ["X", "Y", "Z"];
                writeln!(
                    out,
                    "T{:03};{};{};{};{};{};{};{key};{p:.3};{};{d:.3};{};{:.3};{:.3}\r",
                    i + 1,
                    ausgabe::cell(&o.model),
                    o.number,
                    ausgabe::cell(&o.part),
                    ausgabe::cell(o.finish.data().0),
                    axis[o.axis],
                    axis[b.axis],
                    b.pos[k],
                    b.dims[k],
                    f64::from(b.dims[k]) - d,
                    f64::from(b.pos[k]) - p
                )
                .unwrap()
            }
        }
        Some(out)
    }
    fn group(&self, index: usize) -> Vec<usize> {
        let Some(current) = self.boards.get(index) else {
            return vec![];
        };
        let Some(o) = current.origin.as_ref() else {
            return vec![];
        };
        self.boards
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let source = b.origin.as_ref()?;
                (source.group == o.group && b.uv()[2] == current.uv()[2]).then_some(i)
            })
            .collect()
    }
    pub(super) fn assign(&mut self, idx: usize, ply: Ply) -> R<()> {
        let ids = self.group(idx);
        if ids.is_empty() || ply.free() {
            return Err("Keine passende Plattengruppe.".into());
        }
        for &i in &ids {
            ply.check(self.boards[i].uv()[2])?;
        }
        for i in ids {
            self.boards[i].substrate = ply.name().into();
        }
        Ok(())
    }
    pub(super) fn edge_proposal(&mut self) -> R<()> {
        let mut next = self.clone();
        for b in &mut next.boards {
            if let Some(edge) = b.suggested_edge() {
                b.edge = edge;
            }
        }
        next.check()?;
        *self = next;
        Ok(())
    }
    pub(super) fn batch(&mut self, ui: &mut Ui, idx: usize) -> R<()> {
        let Some(b) = self.boards.get(idx) else {
            return Ok(());
        };
        let Some(o) = &b.origin else { return Ok(()) };
        let count = self.group(idx).len();
        let t = b.uv()[2];
        let group = o.group.name();
        let edges = self
            .boards
            .iter()
            .filter(|b| b.suggested_edge().is_some())
            .count();
        ui.label(crate::app::bold(
            format!("{group} · {count} Teile · {t} mm"),
            14.,
        ));
        ui.small("Träger für die ganze Gruppe ersetzen");
        for ply in Ply::PRODUCTS {
            if ui
                .add_enabled(
                    ply.gauges().contains(&t),
                    eframe::egui::Button::new(ply.name()),
                )
                .on_disabled_hover_text("Stärke fehlt im lokalen Katalog")
                .clicked()
            {
                self.assign(idx, ply)?;
            }
        }
        if edges>0 && ui.button(format!("Sichtkanten 1 mm · {edges} Teile"))
            .on_hover_text("Ganzes Möbel · Fronten umlaufend, Korpus und Regalböden vorne. Teile mit eingetragenen Kanten bleiben erhalten.").clicked(){ self.edge_proposal()?; }
        ui.separator();
        Ok(())
    }
}
