//! Die Ausgangslage bleibt aus den bestätigten Paaren rekonstruierbar.
//! Die Kontrollmaße werden für alle Stände nach denselben Regeln ausgewertet.
use super::*;
use crate::aufmass::bildmass::{self, Purpose, ResultSet};
use aufmasskern::raumlage::{self as sfm, InputPair, Solution};
impl Batch {
    pub(super) fn track(&mut self, undo: bool, pr: &Progress) -> Result<()> {
        pr.check()?;
        let s = &self.choice;
        let pairs = s.input()?;
        let mut r = s.depth.clone().ok_or("Zuerst die Geometrie berechnen.")?;
        if r.adjustment.is_some() {
            return Err("Zuerst den gemeinsamen Ausgleich lösen.".into());
        }
        if undo {
            let record = r
                .tracking
                .take()
                .ok_or("Keine verfeinerten Bildspuren vorhanden.")?;
            r.model = record.original(&r.model, &pairs)?;
        } else {
            if r.tracking.is_some() {
                return Err("Die Bildspuren wurden schon verfeinert.".into());
            }
            let ids = s.indices();
            let images = ids
                .iter()
                .map(|&i| {
                    self.photos
                        .get(i)
                        .map(|p| p.feature.as_ref())
                        .ok_or_else(|| "Bild fehlt.".to_string())
                })
                .collect::<Result<Vec<_>>>()?;
            let (model, log) = sfm::Relink::run(
                &r.model,
                &pairs,
                &images,
                |i, pixel| s.bearing(ids[i], pixel),
                || pr.check(),
            )?;
            r.model = model;
            r.tracking = Some(log)
        }
        r.surface = None;
        if !r.measures.is_empty() {
            r.metric(&r.model.visibility())?;
        }
        pr.check()?;
        self.choice.depth = Some(r);
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub(super) struct Stage {
    pub title: &'static str,
    pub rms: f64,
    pub results: Result<ResultSet>,
    pub p95: Option<f64>,
}
impl Stage {
    fn new(title: &'static str, r: &raum::Reconstruction, m: &Solution) -> Self {
        let result = bildmass::evaluate(&r.source, m, &m.visibility(), &r.measures);
        let mut errors = result
            .as_ref()
            .map(|v| {
                v.rows
                    .iter()
                    .zip(&r.measures)
                    .filter_map(|(row, k)| {
                        (k.purpose != Purpose::Scale)
                            .then_some(row.error)
                            .flatten()
                            .map(f64::abs)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        errors.sort_unstable_by(f64::total_cmp);
        let index = (errors.len() * 95).div_ceil(100).saturating_sub(1);
        Self {
            title,
            rms: m.rms(),
            results: result,
            p95: errors.get(index).copied(),
        }
    }
}
impl Selection {
    pub(super) fn bearing(&self, i: usize, pixel: [f64; 2]) -> Result<[f64; 2]> {
        let lens = self.lens.ok_or("Kameraprofil fehlt.")?;
        let scale = self.frames.get(i).ok_or("Bild fehlt.")?.quality.size;
        if pixel
            .iter()
            .zip(scale)
            .any(|(x, n)| !x.is_finite() || *x < 0. || *x >= n as f64)
        {
            return Err("Bildpunkt liegt außerhalb der Aufnahme.".into());
        }
        let native = std::array::from_fn(|k| pixel[k] * lens.size[k] as f64 / scale[k] as f64);
        lens.ray(native)
            .ok_or_else(|| "Das Kameraprofil ist im Bildbereich nicht eindeutig umkehrbar.".into())
    }
    pub(super) fn linked_pairs(
        &self,
        r: &raum::Reconstruction,
        pairs: &[InputPair],
    ) -> Result<Vec<InputPair>> {
        let Some(changes) = &r.tracking else {
            return Ok(pairs.to_vec());
        };
        let ids = self.indices();
        let fixed = changes.pairs(pairs)?;
        for x in &changes.changes {
            let obs = x.observation;
            let ray = self.bearing(*ids.get(x.camera).ok_or("Bild fehlt.")?, obs.pixel)?;
            if (ray[0] - obs.ray[0]).hypot(ray[1] - obs.ray[1]) > 1e-10 {
                return Err("Bildspur stimmt nicht mit der kalibrierten Optik überein.".into());
            }
        }
        Ok(fixed)
    }
    pub(super) fn stages(&self) -> Result<Vec<Stage>> {
        let mut out = vec![];
        let r = self.depth.as_ref().ok_or("Geometrie fehlt.")?;
        if r.tracking.is_none() && r.adjustment.is_none() || r.measures.is_empty() {
            return Ok(out);
        }
        let raw = self.input()?;
        let rebuilt;
        let previous = if let Some(log) = &r.adjustment {
            out.push(Stage::new("Ausgleich", r, &r.model));
            rebuilt = log.original(&r.model, &self.linked_pairs(r, &raw)?)?;
            &rebuilt
        } else {
            &r.model
        };
        if let Some(record) = &r.tracking {
            out.push(Stage::new("Bildspuren", r, previous));
            let original = record.original(previous, &raw)?;
            out.push(Stage::new("Ausgangslage", r, &original))
        } else {
            out.push(Stage::new("Ausgangslage", r, previous))
        }
        out.reverse();
        Ok(out)
    }
    pub(super) fn trace_files(&self, r: &raum::Reconstruction) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = vec![];
        if let Some(t) = &r.tracking {
            let raw = self.input()?;
            let mut rows = String::from(
                "Punkt;Bild;Merkmal;U_vorher_px;V_vorher_px;U_neu_px;V_neu_px;Versatz_px\r\n",
            );
            let index = raw
                .iter()
                .map(|p| {
                    p.ties
                        .iter()
                        .map(|t| (t.b.feature, t.b.pixel))
                        .collect::<std::collections::BTreeMap<_, _>>()
                })
                .collect::<Vec<_>>();
            for x in &t.changes {
                let b = x.observation;
                let [u, v] = *index
                    .get(x.camera.wrapping_sub(1))
                    .and_then(|i| i.get(&b.feature))
                    .ok_or("Bildbeleg fehlt.")?;
                let [a, c] = b.pixel;
                rows += &format!(
                    "{};{};{};{u};{v};{a};{c};{}\r\n",
                    x.point + 1,
                    r.model.poses[x.camera].frame.number,
                    b.feature,
                    (a - u).hypot(c - v)
                )
            }
            out.push(("Bildspuren.csv".into(), rows.into_bytes()));
        }
        let stages = self.stages()?;
        if !stages.is_empty() {
            let rows=stages.into_iter().map(|s|serde_json::json!({"stand":s.title,"rms_px":s.rms,"p95_absolut_mm":s.p95,"auswertung":s.results.as_ref().ok(),"hinweis":s.results.as_ref().err()})).collect::<Vec<_>>();
            out.push((
                "Kontrollvergleich.json".into(),
                serde_json::to_vec_pretty(&rows).map_err(|e| e.to_string())?,
            ));
        }
        Ok(out)
    }
}
