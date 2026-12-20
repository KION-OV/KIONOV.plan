//! Frei konstruierter Holzschubkasten. Alle Maße in mm, keine
//! Herstellerannahmen für Führung, Verbinder oder Auszugslänge.
use super::{Bay, Board, Design, Front, Ply, System, R};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Drawer {
    pub length: i32,
    pub play: i32,
    pub side: i32,
    pub floor: i32,
    pub below: i32,
    pub above: i32,
    pub cap: i32,
    // Auslassen hält den SHA-256 bestehender Vorlagen unverändert.
    #[serde(default, skip_serializing_if = "Ply::free")]
    pub frame_product: Ply,
    #[serde(default, skip_serializing_if = "Ply::free")]
    pub bottom_product: Ply,
}

pub(super) struct Body {
    pub id: String,
    pub origin: [i32; 3],
    pub outside: [i32; 3],
    pub inside: [i32; 3],
    pub rear: i32,
    pub spec: Drawer,
}

impl Drawer {
    pub fn new(available: i32) -> Self {
        Self {
            length: ((available - 10) / 50 * 50).clamp(100, 500),
            play: 15,
            side: 15,
            floor: 8,
            below: 12,
            above: 20,
            cap: 0,
            frame_product: Ply::Free,
            bottom_product: Ply::Free,
        }
    }
    pub fn body(self, s: &System, i: usize, row: i32) -> R<Body> {
        let bay = &s.bays[i];
        let id = format!("M{:02} S{:02}", i + 1, row + 1);
        let Self {
            length,
            play,
            side,
            floor,
            below,
            above,
            cap,
            frame_product,
            bottom_product,
        } = self;
        frame_product
            .check(side)
            .map_err(|e| format!("{id} · Rahmen · {e}"))?;
        bottom_product
            .check(floor)
            .map_err(|e| format!("{id} · Boden · {e}"))?;
        if bay.kind != Front::Drawer
            || !(1..=12).contains(&bay.count)
            || !(0..bay.count).contains(&row)
            || !(100..=1400).contains(&length)
            || !(1..=100).contains(&play)
            || !(6..=35).contains(&side)
            || !(3..=30).contains(&floor)
            || !(1..=200).contains(&below)
            || !(1..=200).contains(&above)
            || !(0..=3000).contains(&cap)
        {
            return Err(format!("{id} · Kastenmaße und Freiräume prüfen."));
        }
        let rear = s.depth - s.front - s.back - length;
        if rear < 1 {
            return Err(format!(
                "{id} · Kastentiefe höchstens {} mm.",
                s.depth - s.front - s.back - 1
            ));
        }
        let start: i32 = s.bays[..i].iter().map(|b| b.width).sum();
        let width = bay.width - 2 * (s.thick + play);
        let inner = width - 2 * side;
        if inner < 50 || length - 2 * side < 50 {
            return Err(format!("{id} · Innenmaß unter 50 mm."));
        }
        // Identische Teilung wie bei den Fronten, kein kumulierter Rundungsfehler.
        let z = |k| (s.height - s.gap) * k / bay.count;
        let base = (z(row) + s.gap).max(s.thick) + below;
        let limit = z(row + 1).min(s.height - s.thick) - above;
        let room = limit - base;
        let height = if cap == 0 { room } else { cap };
        if height > room || height - floor < 30 {
            return Err(format!(
                "{id} · Kastenhöhe, Freiräume und Aufteilung prüfen."
            ));
        }
        Ok(Body {
            id,
            origin: [
                start + s.thick + play,
                s.depth - s.front - length,
                s.toe + base,
            ],
            outside: [width, length, height],
            inside: [inner, length - 2 * side, height - floor],
            rear,
            spec: self,
        })
    }
}
impl Body {
    // Axonometrie aus den fünf realen Teilen. Die Versätze gelten nur im Blatt.
    pub fn sheet(&self, boards: &[Board], header: &str) -> String {
        let [w, d, h] = self.outside;
        let [u, v, t] = self.inside;
        let [x, y, z] = self.origin;
        let a = ((w + d) / 10).clamp(35, 180);
        let width = (w + d + 4 * a) as f64;
        let height = (h + 2 * a) as f64 + width * 0.42;
        let scale = (720. / width).min(362. / height);
        let point = |[i, j, k]: [i32; 3]| {
            let dx = (i - x) - (j - y);
            let dy = (i - x) + (j - y);
            let px = 380. + scale * (dx as f64 - (w - d) as f64 * 0.5);
            let py = 205.
                + scale
                    * (0.42 * (dy as f64 - (w + d) as f64 * 0.5)
                        - ((k - z) as f64 - h as f64 * 0.5));
            format!("{px:.2},{py:.2}")
        };
        let mut svg = String::new();
        let mut rows = String::new();
        let parts = boards
            .iter()
            .enumerate()
            .filter(|(_, part)| part.name.starts_with(&self.id))
            .collect::<Vec<_>>();
        for (index, shift) in [
            (0, [0, 0, -a]),
            (3, [0, -a, 0]),
            (1, [-a, 0, 0]),
            (2, [a, 0, 0]),
            (4, [0, a, 0]),
        ] {
            let Some(&(i, b)) = parts.get(index) else {
                continue;
            };
            let id = format!("T{:03}", i + 1);
            let title = super::blatt::esc(&b.name);
            let [l, m, n] = b.uv();
            rows += &format!(
                "<tr><td><a href='#{}'>{id}</a></td><td>{title}</td><td>{l} × {m} × {n}</td></tr>",
                id
            );
            svg += &format!("<a href='#{id}'><title>{id} · {title}</title>");
            let corners: [String; 8] = std::array::from_fn(|mask| {
                point(std::array::from_fn(|j| {
                    b.pos[j] + shift[j] + if mask & (1 << j) == 0 { 0 } else { b.dims[j] }
                }))
            });
            for (ix, color) in [
                ([1usize, 3, 7, 5], "#88b8b2"),
                ([2, 3, 7, 6], "#bbdcd4"),
                ([4, 5, 7, 6], "#def0e9"),
            ] {
                let ps = ix.map(|i| corners[i].as_str()).join(" ");
                svg += &format!(
                    "<polygon points='{ps}' stroke='#234c4f' stroke-width='1' fill='{color}'/>"
                );
            }
            svg += "</a>";
        }
        format!("<section class='box' id='{}'>{header}<h1>{} · Holzschubkasten</h1><p>Außen {w} × {d} × {h} mm · Innen {u} × {v} × {t} mm</p>
        <svg viewBox='0 0 760 410' aria-label='Explosionsansicht ohne Möbelfront'>{svg}</svg>
        <p>Einbau ab X {x} · Y {y} · Z {z} mm. Freiraum seitlich je {} mm, hinten {} mm.</p>
        <p>Rahmen · {}　 Boden · {}</p>
        <table><thead><tr><th>Teil</th><th>Bezeichnung</th><th>U × V × Dicke</th></tr></thead>{rows}</table>
        <aside>Entwurf mit untergesetztem Boden. Führung, Verbinder, Frontbefestigung und Bohrungen vor Fertigung festlegen.</aside><a href='#'>Zum Verzeichnis</a></section>",self.id.replace(' ',""),self.id,self.spec.play,self.rear,self.spec.frame_product.name(),self.spec.bottom_product.name())
    }
    pub fn build(&self, out: &mut Vec<Board>) {
        let [x, y, z] = self.origin;
        let [w, d, h] = self.outside;
        let [inner, _, clear] = self.inside;
        let Drawer { side, floor, .. } = self.spec;
        debug_assert_eq!(clear + floor, h);
        let mut add = |name: &str, pos, dims, axis| {
            let mut item = Board::new(&format!("{} {name}", self.id), pos, dims, axis, 0);
            item.substrate = if axis == 2 {
                self.spec.bottom_product
            } else {
                self.spec.frame_product
            }
            .name()
            .into();
            out.push(item);
        };
        add("Boden", [x, y, z], [w, d, floor], 2);
        add("Seite L", [x, y, z + floor], [side, d, clear], 0);
        add("Seite R", [x + w - side, y, z + floor], [side, d, clear], 0);
        add("Hinten", [x + side, y, z + floor], [inner, side, clear], 1);
        add(
            "Vorne",
            [x + side, y + d - side, z + floor],
            [inner, side, clear],
            1,
        );
    }
}
impl Bay {
    pub fn wood_depth(&self) -> Option<i32> {
        self.wood.map(|d| d.length)
    }
}
impl Design {
    // Breite und Lage des einzelnen Moduls im lokalen Koordinatensystem.
    // Geometrische Wegreserve, kein errechneter Beschlaghub.
    pub(in crate::moebel) fn sweeps(&self) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
        self.system.iter().flat_map(|s| {
            s.bays
                .iter()
                .scan(0, move |x, b| {
                    let start = *x;
                    *x += b.width;
                    Some(b.wood.map(|drawer| {
                        (
                            (start as f64 + b.width as f64 / 2.) / 1000.,
                            (b.width - 2 * s.gap) as f64 / 1000.,
                            drawer.length as f64 / 1000.,
                        )
                    }))
                })
                .flatten()
        })
    }
    pub(super) fn boxes(&self) -> R<Vec<Body>> {
        let mut rows = vec![];
        if let Some(s) = &self.system {
            for (i, b) in s.bays.iter().enumerate() {
                if let Some(spec) = b.wood {
                    for j in 0..b.count {
                        rows.push(spec.body(s, i, j)?)
                    }
                }
            }
        }
        Ok(rows)
    }
    pub(super) fn box_list(&self) -> R<Option<String>> {
        let rows = self.boxes()?;
        if rows.is_empty() {
            return Ok(None);
        }
        let mut csv="\u{feff}Kasten;Aussen_B;Aussen_T;Aussen_H;Innen_B;Innen_T;Innen_H;Seite;Boden;Luft_seitlich_je;Luft_hinten;X;Y;Z;Boden_ID;Links_ID;Rechts_ID;Hinten_ID;Vorne_ID\r\n".to_string();
        for b in rows {
            let [w, d, h] = b.outside;
            let [u, v, t] = b.inside;
            let [x, y, z] = b.origin;
            let Drawer {
                play, side, floor, ..
            } = b.spec;
            let refs = self
                .boards
                .iter()
                .enumerate()
                .filter(|(_, part)| part.name.starts_with(&b.id))
                .map(|(i, _)| format!("T{:03}", i + 1))
                .collect::<Vec<_>>();
            if refs.len() != 5 {
                return Err("Unvollständige Schubkastenliste.".into());
            }
            csv += &format!(
                "{};{w};{d};{h};{u};{v};{t};{side};{floor};{play};{};{x};{y};{z};{}\r\n",
                b.id,
                b.rear,
                refs.join(";")
            );
        }
        Ok(Some(csv))
    }
}
