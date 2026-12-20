use super::*;
use aufmasskern::dichte::{Cell, Gap};
use image::ImageEncoder;
use serde_json::json;
use std::fmt::Write as _;

/// Die Farben kennzeichnen die Tiefe in der Bezugskamera. Fehlende Stellen
/// bleiben transparent. Nahe Werte sind warm, die Ferne läuft in Petrol aus.
pub(in crate::bildserie) fn gradient(k: f64) -> [u8; 3] {
    let ramp = [
        [253., 174., 61.],
        [236., 235., 142.],
        [71., 223., 203.],
        [20., 149., 183.],
        [25., 64., 137.],
    ];
    let q = k.clamp(0., 1.) * 4.;
    let i = (q as usize).min(3);
    std::array::from_fn(|j| {
        (ramp[i][j] + (ramp[i + 1][j] - ramp[i][j]) * (q - i as f64)).round() as u8
    })
}
impl Surface {
    pub(in crate::bildserie) fn color(&self, z: f64) -> [u8; 3] {
        let [near, far] = self.map.range;
        gradient((z - near) / (far - near).max(1.0e-12))
    }
    fn paint(&self) -> Result<Vec<u8>> {
        let [w, h] = self.map.grid;
        let mut pixels = Vec::with_capacity(w * h * 4);
        for c in &self.map.cells {
            match c {
                Cell::Missing(_) => pixels.extend_from_slice(&[0, 0, 0, 0]),
                Cell::Point(hit) => {
                    pixels.extend_from_slice(&self.color(hit.z));
                    pixels.push(255)
                }
            }
        }
        let mut file = vec![];
        image::codecs::png::PngEncoder::new(&mut file)
            .write_image(&pixels, w as u32, h as u32, image::ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        Ok(file)
    }
    pub(super) fn files(&self, b: &Batch) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = vec![];
        let s = &b.choice;
        let r = s.depth.as_ref().ok_or("Kamerabahn fehlt.")?;
        let m = self.map.as_ref();
        self.record.validate(s, r)?;
        let mark = r.metric(&r.model.visibility())?;
        let factor = mark.scale;
        let num = |idx: usize| r.model.poses[idx].frame.number;
        let mut cloud=format!("ply\nformat ascii 1.0\ncomment KIONOV Aufmass\ncomment relative camera coordinates scaled by references in m\nelement vertex {}\nproperty double x\nproperty double y\nproperty double z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n",self.record.interior);
        let mut rows="Zelle;Quelle;U_px;V_px;X_rel;Y_rel;Z_rel;Tiefe_rel;Tiefe_m;Pixelversatz;NCC;Stuetzbilder;Gegenbilder;Kleinste_Abweichung_Prozent;Flaecheninneres;R;G;B\r\n".to_owned();
        let mut gaps = "Zelle;U_px;V_px;Grund\r\n".to_owned();
        let mut rc = 0;
        for (i, c) in m.cells.iter().enumerate() {
            let [u, v] = m.pixel(i);
            let hit = match c {
                Cell::Missing(g) => {
                    write!(gaps, "{};{u};{v};{}\r\n", i + 1, g.label()).unwrap();
                    continue;
                }
                Cell::Point(hit) => hit,
            };
            let [x, y, z] = m.xyz(i).ok_or("Ungültiger Sichtstrahl.")?;
            let supports = m
                .sources
                .iter()
                .filter(|&&k| hit.views & (1 << k) > 0)
                .map(|&k| num(k).to_string())
                .collect::<Vec<_>>()
                .join(" ");
            let views = self
                .check
                .as_ref()
                .map(|c| {
                    c.proof[i]
                        .iter()
                        .flatten()
                        .map(|q| num(q.pivot).to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let delta = self
                .check
                .as_ref()
                .and_then(|c| c.other(i))
                .map(|q| q.difference.to_string())
                .unwrap_or_default();
            let [red, green, blue] = self.sample(b, i);
            let real = factor.map(|k| (k * hit.z).to_string()).unwrap_or_default();
            let inside = if self.interior[i] { "ja" } else { "nein" };
            write!(rows,"{};{};{u};{v};{x:.10};{y:.10};{z:.10};{:.10};{real};{};{};{supports};{views};{delta};{inside};{red};{green};{blue}\r\n",i+1,m.frame.frame.number,hit.z,hit.offset_px,hit.ncc).unwrap();
            if let Some(k) = factor.filter(|_| self.interior[i]) {
                rc += 1;
                writeln!(
                    cloud,
                    "{:.9} {:.9} {:.9} {red} {green} {blue}",
                    k * x,
                    k * y,
                    k * z
                )
                .unwrap();
            }
        }
        let mut report = String::new();
        writeln!(
            report,
            "{}\nProjektbezug {}\nErgebnis {}",
            self.record.label(s),
            r.source,
            self.record.digest
        )
        .unwrap();
        writeln!(report,"Projektionszentrum der ersten Kamera als Ursprung. X nach rechts, Y nach unten und Z nach vorne. Tiefe ist der positive Z-Wert in der ausgewählten Kamera.").unwrap();
        writeln!(report,"RGB aus dem verwendeten Arbeitsbild. Die PNG zeigt die Belegung in Rasterauflösung. In CSV beginnen Bild und Zelle bei 1. In JSON beginnen pivot, sources, neighbor und die Bits der Stützmaske bei 0. Die Bildnummern der Kamerabahn verweisen auf die Auswahl.").unwrap();
        if let Some(k) = factor {
            writeln!(
                report,
                "{k:.9} m je relativer Einheit aus {} Passmaßen. {} von {} Kontrollen im Ziel.",
                mark.references, mark.within, mark.controls
            )
            .unwrap();
        } else {
            writeln!(report, "Ohne Passmaß bleiben alle Werte relativ.").unwrap()
        }
        if rc > 0 {
            writeln!(report,"Die PLY enthält {rc} Punkte im Flächeninneren in Metern im ersten Kamerasystem. Keine Ausrichtung zum Projekt oder zum Lot.").unwrap();
            out.push(("Flaechenpunkte.ply".to_owned(), cloud.into_bytes()));
        } else {
            writeln!(report,"Für eine PLY werden ein Maßstab und gestützte Flächenpunkte nach der Gegenprobe benötigt.").unwrap()
        }
        writeln!(report,"Die Gegenprobe vergleicht zwei zusätzliche Tiefenkarten auf derselben Kamerabahn. Sie ersetzt keine unabhängige Messung. Ungeprüfte Arbeitsdaten. Keine Fertigungsfreigabe.\n").unwrap();
        for (gap, count) in Gap::ALL.into_iter().zip(m.gaps()) {
            writeln!(report, "{count:7}  {}", gap.label()).unwrap()
        }
        let bytes = |data: &serde_json::Value| serde_json::to_vec(data).map_err(|e| e.to_string());
        out.push(("Tiefenkarte.json".into(), bytes(&json!(m))?));
        out.push(("Tiefenkarte.png".into(), self.paint()?));
        out.push(("Tiefenpunkte.csv".into(), rows.into_bytes()));
        out.push(("Luecken.csv".into(), gaps.into_bytes()));
        out.push(("Tiefenkarte.txt".into(), report.into_bytes()));
        out.push(("Gegenprobe.json".into(),bytes(&json!({"recipe":self.record,"check":self.check,"interior":self.interior,"meters":factor,"source":r.source}))?));
        Ok(out)
    }
}
