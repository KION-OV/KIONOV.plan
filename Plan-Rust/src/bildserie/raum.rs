//! Vom geprüften Bildpaar zur relativen Kamerabahn im Projekt.
//! Keine Kameraposition und keine Abmessung der Testszene ist eine Eingabe.
use super::*;
use aufmasskern::raumlage::{
    self as sfm, Frame as Shot, InputPair, Observation as Feature, Solution, Tie, Visibility,
};
pub(crate) mod probe;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Reconstruction {
    pub version: u8,
    pub source: String,
    pub model: Solution,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjustment: Option<sfm::Adjustment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking: Option<sfm::Relink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<crate::aufmass::bildmass::Reading>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<super::oberflaeche::Recipe>,
}
impl Selection {
    fn dependency(&self) -> Result<String> {
        let meta = (
            &self.frames,
            &self.links,
            &self.lens,
            &self.profile,
            &self.clip,
        );
        Ok(depot::digest(
            &serde_json::to_vec(&meta).map_err(|e| e.to_string())?,
        ))
    }
    pub(super) fn input(&self) -> Result<Vec<InputPair>> {
        let lens = self
            .lens
            .ok_or("Unter Optik zuerst ein passendes Kameraprofil zuweisen.")?;
        lens.validate()?;
        let shot = |i: usize| -> Result<Shot> {
            let v = self.frames.get(i).ok_or("Bild fehlt.")?;
            if v.original != lens.size {
                return Err("Die Auflösung stimmt nicht mit dem Kameraprofil überein.".into());
            }
            let [w, h] = v.quality.size;
            Ok(Shot {
                number: i as u32 + 1,
                focal: [
                    lens.fx * w as f64 / lens.size[0] as f64,
                    lens.fy * h as f64 / lens.size[1] as f64,
                ],
            })
        };
        let observed = |i: usize, pixel: [f64; 2], feature: u32| -> Result<Feature> {
            let ray = self.bearing(i, pixel)?;
            Ok(Feature {
                feature,
                ray,
                pixel,
            })
        };
        self.links
            .iter()
            .map(|p| {
                let (left, right) = (shot(p.left)?, shot(p.right)?);
                let mut ties = vec![];
                for (i, t) in p.pair.inliers.iter().enumerate() {
                    if p.removed.contains(&i) {
                        continue;
                    }
                    ties.push(Tie {
                        id: i as u32 + 1,
                        a: observed(p.left, t.a, t.ia)?,
                        b: observed(p.right, t.b, t.ib)?,
                    })
                }
                Ok(InputPair {
                    ties,
                    left,
                    right,
                    planar: p.pair.planar,
                })
            })
            .collect()
    }
    pub(super) fn compute(&self, pr: &Progress) -> Result<Reconstruction> {
        self.validate(None)?;
        let input = self.input()?;
        let model = sfm::solve(&input, || pr.check())?;
        model.validate(&input)?;
        pr.check()?;
        Ok(Reconstruction {
            version: 1,
            source: self.dependency()?,
            adjustment: None,
            tracking: None,
            measures: vec![],
            surface: None,
            model,
        })
    }
    pub(super) fn validate_geometry(&self) -> Result<()> {
        if let Some(r) = &self.depth {
            if r.version != 1 || r.source != self.dependency()? {
                return Err("Die Bildauswahl weicht vom Stand der Rekonstruktion ab.".into());
            }
            let raw = self.input()?;
            let pairs = self.linked_pairs(r, &raw)?;
            let previous;
            let source = if let Some(stat) = &r.adjustment {
                previous = stat.original(&r.model, &pairs)?;
                &previous
            } else {
                r.model.validate(&pairs)?;
                &r.model
            };
            if let Some(record) = &r.tracking {
                record.original(source, &raw)?;
            }
            if let Some(record) = &r.surface {
                record.validate(self, r)?;
            }
            if !r.measures.is_empty() {
                r.metric(&r.model.visibility())?;
            }
        }
        Ok(())
    }
}
impl Reconstruction {
    pub(super) fn files(
        &self,
        s: &Selection,
        flags: &[Visibility],
    ) -> Result<Vec<(String, Vec<u8>)>> {
        if flags.len() != self.model.points.len() {
            return Err("Sichtprüfung fehlt.".into());
        }
        let mut points =
            "Nr;X_rel;Y_rel;Z_rel;Bilder;Winkel_grad;Fehler_max_px;Pruefung\r\n".to_string();
        let mut cameras =
            "Bild;Quelle_SHA256;Zeit_ms;Cx_rel;Cy_rel;Cz_rel;Beobachtungen;RMS_px;P95_px\r\n"
                .to_string();
        let mut report = "Von;Bis;Paar;Grund\r\n".to_string();
        let mut obs =
            "Punkt;Bild;Merkmal;U_px;V_px;Restfehler_px;Tiefensprung;Sichtkonflikt\r\n".to_string();
        let metrics = self.model.errors();
        for (pose, (nr, n, rms, p95)) in self.model.poses.iter().zip(&metrics) {
            let f = &s.frames[*nr as usize - 1];
            let [x, y, z] = pose.center;
            let time = f.time_ms.map(|v| v.to_string()).unwrap_or_default();
            cameras += &format!(
                "{nr};{};{time};{x};{y};{z};{n};{rms:.7};{p95:.7}\r\n",
                f.file
            );
        }
        for step in &self.model.steps {
            for (id, why) in &step.rejected {
                report += &format!("{};{};{};{}\r\n", step.first, step.last, id, why.label())
            }
        }
        for (i, (track, flag)) in self.model.points.iter().zip(flags).enumerate() {
            let [x, y, z] = track.xyz;
            points += &format!(
                "{};{x};{y};{z};{};{:.6};{:.7};{}\r\n",
                i + 1,
                track.views.len(),
                track.angle,
                track.peak,
                flag.label()
            );
            for view in &track.views {
                let [u, v] = view.image.pixel;
                obs += &format!(
                    "{};{};{};{u};{v};{};{};{}\r\n",
                    i + 1,
                    self.model.poses[view.camera].frame.number,
                    view.image.feature,
                    view.error,
                    flag.edge.contains(&view.camera),
                    flag.conflict.contains(&view.camera)
                );
            }
        }
        let doc = serde_json::json!({"hinweis":"Relative Kamerakoordinaten. Erste Basis = 1. Metrische Umrechnung gegebenenfalls in Massbelege.json.","basis":"Kamera 1 nach Kamera 2","achsen":"X rechts, Y unten, Z nach vorn in der ersten Kamera","quelle":self.source,"version":self.version,"geometrie":self.model,"sicht":flags,"bildfehler":metrics});
        let mut files = vec![
            (
                "Raumtiefe.json".into(),
                serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?,
            ),
            ("Punkte-relativ.csv".into(), points.into_bytes()),
            ("Kameras-relativ.csv".into(), cameras.into_bytes()),
            ("Beobachtungen.csv".into(), obs.into_bytes()),
            ("Ausschluesse.csv".into(), report.into_bytes()),
        ];
        files.extend(self.more_files(flags)?);
        files.extend(s.trace_files(self)?);
        Ok(files)
    }
}
