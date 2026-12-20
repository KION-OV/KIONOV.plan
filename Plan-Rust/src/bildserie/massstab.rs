//! Vom Bildbeleg ins Feldbuch. Dieselbe Auswertung speist Vorschau,
//! Projekt, Korrektur, Rücknahme und Bericht.
use super::*;
use crate::aufmass::{
    bildmass::{self, Reading, ResultSet},
    Survey,
};
use aufmasskern::raumlage::{self as sfm, Visibility};

#[derive(Deserialize)]
struct Trace {
    quelle: String,
    daten: Vec<Reading>,
}
pub(super) fn reference(r: &raum::Reconstruction, label: &str) -> Result<Vec<Reading>> {
    let bytes: &[u8] = match label {
        "fotos" => include_bytes!("../../Test/AUF-08/Strecken/fotos.json"),
        "mp4" => include_bytes!("../../Test/AUF-08/Strecken/mp4.json"),
        "mov" => include_bytes!("../../Test/AUF-08/Strecken/mov.json"),
        _ => return Err("Unbekannte Testserie.".into()),
    };
    let mut list: Trace = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if r.source != list.quelle || list.daten.len() != 64 {
        return Err("Die Zuordnung hat sich geändert. Für die Testmaße das unveränderte Bildbeispiel laden.".into());
    }
    for v in &mut list.daten {
        v.synthetic = true;
    }
    Ok(list.daten)
}
pub(super) fn demo(r: &raum::Reconstruction) -> Result<Vec<Reading>> {
    let all = reference(r, "fotos")?;
    Ok([0, 4, 5].into_iter().map(|k| all[k].clone()).collect())
}
impl History {
    pub(crate) fn update_measures(&self, field: &mut Survey) -> Result<()> {
        let mut records = vec![];
        for study in &self.0 {
            if let Some(depth) = &study.depth {
                if depth.measures.is_empty() {
                    continue;
                }
                let set = depth.metric(&depth.model.visibility())?;
                records.push(set.field);
            }
        }
        field.replace_photos(records)
    }
    pub(crate) fn check_measures(&self, field: &Survey) -> Result<()> {
        let mut current = field.clone();
        self.update_measures(&mut current)?;
        if !current.same_photos(field) {
            return Err(
                "Bildstrecken im Feldbuch und in der Rekonstruktion stimmen nicht überein.".into(),
            );
        }
        Ok(())
    }
}
impl Selection {
    pub(super) fn revise(&mut self, undo: bool, pr: &Progress) -> Result<()> {
        let pairs = self.input()?;
        let r = self
            .depth
            .as_ref()
            .ok_or("Zuerst die Geometrie berechnen.")?;
        let pairs = self.linked_pairs(r, &pairs)?;
        let (model, log) = if let Some(log) = &r.adjustment {
            if !undo {
                return Err("Die Bildfolge wurde bereits ausgeglichen.".into());
            }
            (log.original(&r.model, &pairs)?, None)
        } else {
            if undo {
                return Err("Kein Ausgleich zum Zurücknehmen.".into());
            }
            let (next, record) = sfm::adjust(&r.model, &pairs, || pr.check())?;
            (next, Some(record))
        };
        let next = raum::Reconstruction {
            model,
            adjustment: log,
            tracking: r.tracking.clone(),
            source: r.source.clone(),
            measures: r.measures.clone(),
            surface: None,
            version: 1,
        };
        if !next.measures.is_empty() {
            next.metric(&next.model.visibility())?;
        }
        pr.check()?;
        self.depth = Some(next);
        Ok(())
    }
}
impl raum::Reconstruction {
    pub(super) fn metric(&self, flags: &[Visibility]) -> Result<ResultSet> {
        bildmass::evaluate(&self.source, &self.model, flags, &self.measures)
    }
    pub(super) fn replace(
        &mut self,
        flags: &[Visibility],
        items: Vec<Reading>,
    ) -> Result<ResultSet> {
        let v = bildmass::evaluate(&self.source, &self.model, flags, &items)?;
        self.measures = items;
        Ok(v)
    }
    pub(super) fn more_files(&self, flags: &[Visibility]) -> Result<Vec<(String, Vec<u8>)>> {
        let mut files = vec![];
        if let Some(log) = &self.adjustment {
            let mut rows=String::from("Bild;Messungen;RMS_vorher_px;RMS_nachher_px;P95_vorher_px;P95_nachher_px;Differenz_RMS_px\r\n");
            let final_data = self.model.errors();
            for ((n, k, v, p), (_, _, a, q)) in log.before.iter().zip(&final_data) {
                rows += &format!("{n};{k};{v};{a};{p};{q};{}\r\n", a - v)
            }
            files.push(("Ausgleich.csv".into(), rows.into_bytes()));
            files.push((
                "Ausgleich.json".into(),
                serde_json::to_vec_pretty(log).map_err(|e| e.to_string())?,
            ));
        }
        if !self.measures.is_empty() {
            let result = self.metric(flags)?;
            let info = serde_json::json!({"hinweis":"Längen in mm. Maßstab in Metern je relativer Einheit. Lage im ersten Kamerasystem. Keine Fertigungsfreigabe.","quelle":self.source,"ausgeglichen":self.adjustment.is_some(),"strecken":self.measures,"pruefung":result});
            files.push((
                "Massbelege.json".into(),
                serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
            ));
            let field = |s: &str| {
                format!(
                    "\"{}{}\"",
                    if s.starts_with(['=', '+', '-', '@']) {
                        "'"
                    } else {
                        ""
                    },
                    s.replace('"', "\"\"")
                )
            };
            let fmt = |v: Option<f64>| v.map(|d| d.to_string()).unwrap_or_default();
            let mut rows="Punkt_A;Punkt_B;Rolle;Quelle;Beleg;Messung_mm;Unsicherheit_mm;Modell_mm;Differenz_mm;Stand\r\n".to_string();
            for (r, w) in self.measures.iter().zip(result.rows.iter()) {
                rows += &format!(
                    "{};{};{};{};{};{};{};{};{};{}\r\n",
                    r.ends[0],
                    r.ends[1],
                    r.purpose.label(),
                    if r.synthetic {
                        "Synthetische Referenz"
                    } else if r.laser {
                        "Laserdistanz"
                    } else {
                        "Bandmaß"
                    },
                    field(&r.evidence),
                    r.mm,
                    r.sigma,
                    fmt(w.mm),
                    fmt(w.error),
                    w.status
                )
            }
            files.push(("Bildstrecken.csv".into(), rows.into_bytes()));
            if let Some(scale) = result.scale {
                let mut out =
                    "Nr;X_m;Y_m;Z_m;Bilder;Sichtpruefung;Ausgangsbild;Quelle_SHA256\r\n".to_owned();
                for (i, (track, f)) in self.model.points.iter().zip(flags).enumerate() {
                    let [x, y, z] = track.xyz.map(|k| k * scale);
                    out += &format!(
                        "{};{x};{y};{z};{};{};{};{}\r\n",
                        i + 1,
                        track.views.len(),
                        f.label(),
                        self.model.poses[0].frame.number,
                        self.source
                    )
                }
                files.push(("Punkte-Meter.csv".into(), out.into_bytes()));
            }
        }
        Ok(files)
    }
}
