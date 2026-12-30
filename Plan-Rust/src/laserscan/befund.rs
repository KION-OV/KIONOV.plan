//! Auszug von belegten Messflächen. Der Export enthält die Quellnummern,
//! Messpunkte, Ausdehnung und die tatsächliche Belegung im Flächenraster.
use super::*;
use aufmasskern::flaechen::{self as plane, Face};
use aufmasskern::kacheln::Source;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
pub(super) fn example(pr: &Progress) -> Result<Scene> {
    sample("Eckraum.ply", plane::beispiel::room(), pr)
}
pub(super) fn apartment(pr: &Progress) -> Result<Scene> {
    sample("Wohnung.ply", aufmasskern::bestand::beispiel::rooms(), pr)
}
/// AUF-15: künstlicher Technikraum mit Stützen, Unterzug und Leitungen.
#[cfg(test)]
pub(super) fn tragwerk(pr: &Progress) -> Result<Scene> {
    let szene = aufmasskern::kandidaten::beispiel::Szene::default();
    sample("Technikraum.ply", szene.punkte(), pr)
}
pub(super) fn sample(name: &str, points: Vec<Point>, pr: &Progress) -> Result<Scene> {
    let mut bytes=format!("ply\nformat binary_little_endian 1.0\nelement vertex {}\nproperty double x\nproperty double y\nproperty double z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n",points.len()).into_bytes();
    for p in points {
        for x in p.xyz {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        bytes.extend_from_slice(&p.rgb.unwrap_or([124, 160, 169]));
    }
    let base = Loaded::get(Input::example(name, bytes), Unit::Metre, pr)?;
    Ok(Scene {
        base: Some(base),
        refine: true,
        ..Scene::default()
    })
}
#[derive(Clone, Debug)]
pub(super) struct Study {
    pub source: Source,
    pub sample: Vec<Point>,
    pub found: Vec<Face>,
    pub junctions: Vec<plane::Junction>,
    pub span: bool,
    pub original: u64,
    pub tol: f64,
    pub seeds: Option<[u64; 3]>,
    ergaenzt: BTreeMap<usize, [u64; 3]>,
}
impl Study {
    pub(super) fn make(
        source: Source,
        sample: Vec<Point>,
        original: u64,
        span: bool,
        tol: f64,
        seeds: Option<[u64; 3]>,
        pr: &Progress,
    ) -> Result<Self> {
        pr.check()?;
        let found = if let Some(seed) = seeds {
            vec![plane::from_three(&sample, seed, tol)?]
        } else {
            plane::detect(&sample, tol, 24, || pr.check())?
        };
        pr.check()?;
        let junctions = plane::junctions(&found, &sample)?;
        Ok(Self {
            junctions,
            source,
            sample,
            found,
            span,
            original,
            tol,
            seeds,
            ergaenzt: BTreeMap::new(),
        })
    }
    /// Auf derselben Prüfmenge eine weitere Fläche bestimmen. Ein Messpunkt
    /// darf nur eine Fläche stützen. Bei Abbruch bleibt die bisherige Auswahl.
    pub(super) fn ergaenzen(mut self, seed: [u64; 3], pr: &Progress) -> Result<Self> {
        pr.check()?;
        if self.found.len() >= 24 {
            return Err("Für mehr als 24 Flächen einen eigenen Ausschnitt wählen.".into());
        }
        let belegt = self
            .found
            .iter()
            .flat_map(|f| f.rows.iter().copied())
            .collect::<BTreeSet<_>>();
        if seed.iter().any(|id| belegt.contains(id)) {
            return Err("Punkte außerhalb bereits bestimmter Flächen wählen.".into());
        }
        let frei = self
            .sample
            .iter()
            .filter(|p| !belegt.contains(&p.row))
            .copied()
            .collect::<Vec<_>>();
        if seed.iter().any(|id| !frei.iter().any(|p| p.row == *id)) {
            return Err(
                "Die Punkte fehlen in der Prüfmenge. Mit einem kleineren Ausschnitt neu beginnen."
                    .into(),
            );
        }
        let f = plane::from_three(&frei, seed, self.tol)?;
        pr.check()?;
        self.found.push(f);
        self.ergaenzt.insert(self.found.len(), seed);
        self.junctions = plane::junctions(&self.found, &self.sample)?;
        Ok(self)
    }
    pub(super) fn kept<'a>(
        &'a self,
        ignored: &'a BTreeSet<usize>,
    ) -> impl Iterator<Item = &'a plane::Junction> {
        self.junctions
            .iter()
            .filter(move |j| j.faces.iter().all(|n| !ignored.contains(&(n - 1))))
    }
    pub(super) fn files(&self, ignored: &BTreeSet<usize>) -> Result<Vec<(String, Vec<u8>)>> {
        let mut data =
            "Quelle_SHA256;Station;Quellnummer;X_m;Y_m;Z_m;Flaeche;Abstand_m\r\n".to_string();
        let mut lines =
            "Flaeche;Punkte;Breite_m;Hoehe_m;Neigung_grad;RMS_mm;P95_mm;Rasterbelegung_prozent\r\n"
                .to_string();
        let mut intersections =
            "A;B;Winkel_grad;Laenge_m;Start_X_m;Start_Y_m;Start_Z_m;Ende_X_m;Ende_Y_m;Ende_Z_m\r\n"
                .to_string();
        let mut faces = Vec::new();
        let mut edges = Vec::new();
        let mut used = BTreeMap::new();
        for (i, f) in self.found.iter().enumerate() {
            if ignored.contains(&i) {
                continue;
            }
            f.validate()?;
            for &row in &f.rows {
                if used.insert(row, i).is_some() {
                    return Err("Ein Punkt ist mehreren Flächen zugeordnet.".into());
                }
            }
            let [w, h] = f.size();
            lines += &format!(
                "{};{};{w:.6};{h:.6};{:.6};{:.4};{:.4};{:.3}\r\n",
                i + 1,
                f.rows.len(),
                f.slope(),
                f.rms * 1000.,
                f.p95 * 1000.,
                f.occupied() * 100.
            );
            faces.push(serde_json::json!({"nr":i+1,"messung":f}));
            for j in i + 1..self.found.len() {
                if ignored.contains(&j) {
                    continue;
                }
                if let Some(edge) = plane::edge(f, &self.found[j]) {
                    let [a, b, c] = edge.start;
                    let [d, e, g] = edge.end;
                    intersections += &format!(
                        "{};{};{:.6};{:.6};{a};{b};{c};{d};{e};{g}\r\n",
                        i + 1,
                        j + 1,
                        edge.angle,
                        edge.length()
                    );
                    edges.push(serde_json::json!({"a":i+1,"b":j+1,"schnitt":edge}));
                }
            }
        }
        if faces.is_empty() {
            return Err("Keine Fläche zur Ausgabe ausgewählt.".into());
        }
        for p in &self.sample {
            let [x, y, z] = p.xyz;
            let fields = if let Some(i) = used.remove(&p.row) {
                let err = self.found[i].local(p.xyz)[2];
                if err.abs() > self.tol + 1e-7 {
                    return Err("Der Flächenstand stimmt nicht mit den Messpunkten überein.".into());
                }
                format!("{};{err}", i + 1)
            } else {
                ";".into()
            };
            data += &format!(
                "{};{};{};{x};{y};{z};{fields}\r\n",
                self.source.hash,
                p.scan + 1,
                p.row
            );
        }
        if !used.is_empty() {
            return Err("Quellpunkte fehlen.".into());
        }
        let corners = self.kept(ignored).collect::<Vec<_>>();
        let mut junctions="Nr;Flaechen;X_m;Y_m;Z_m;Flaeche;Naechste_Quellnummer;Abstand_mm;Vertikale_Luecke_mm;Herkunft\r\n".to_string();
        for (i, p) in corners.iter().enumerate() {
            let [x, y, z] = p.xyz;
            let [a, b, c] = p.faces;
            for k in 0..3 {
                junctions += &format!(
                    "{};{a}/{b}/{c};{x};{y};{z};{};{};{:.6};{:.6};geometrisch abgeleitet\r\n",
                    i + 1,
                    p.faces[k],
                    p.nearest[k],
                    p.distances[k] * 1000.,
                    p.vertical[k] * 1000.
                );
            }
        }
        let result = serde_json::json!({
          "version":1,"quelle":self.source,"ausschnitt":self.span,"pruefmenge":self.original,"ausgewertet":self.sample.len(),
          "toleranz_m":self.tol,"ausgangspunkte":self.seeds,"ergaenzte_flaechen":self.ergaenzt,"ausgeschlossen":ignored.iter().map(|i|i+1).collect::<Vec<_>>(),
          "flaechen":faces,"schnittkanten":edges,"eckpunkte":corners
        });
        Ok(vec![
            (
                "Flaechen.json".into(),
                serde_json::to_vec_pretty(&result).map_err(|e| e.to_string())?,
            ),
            ("Messwerte.csv".into(), data.into_bytes()),
            ("Flaechen.csv".into(), lines.into_bytes()),
            ("Schnittkanten.csv".into(), intersections.into_bytes()),
            ("Eckpunkte.csv".into(), junctions.into_bytes()),
        ])
    }
}
pub(crate) fn probe() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-11");
    let v = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|i| {
            if i == 0 {
                base.join(v)
            } else {
                base.join(format!("{v}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("Kein freier Prüfordner.")?;
    let pr = Progress::default();
    let scene = example(&pr)?;
    let s = scene.base.as_ref().unwrap();
    let (source, bytes) = s.original.input.clone().bytes(&pr, 1024 * 1024 * 5)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("Eckraum.ply"), bytes).map_err(|e| e.to_string())?;
    if source.hash != s.scan.hash {
        return Err("Quelldatei verändert.".into());
    }
    let input = Source::from_scan(&s.scan.hash, &s.scan.info);
    let st = Study::make(
        input.clone(),
        s.points.to_vec(),
        s.points.len() as u64,
        false,
        0.008,
        None,
        &pr,
    )?;
    let inclined = st
        .found
        .iter()
        .find(|f| (88.0..89.).contains(&f.slope()))
        .ok_or("Wandneigung fehlt.")?;
    let mut seeds = [0; 3];
    for (i, (x, h)) in [(0.8, 0.35), (5.4, 0.47), (1.6, 2.4)]
        .into_iter()
        .enumerate()
    {
        let q = [1.25 + x, 2.50 + h * 0.024, -0.16 + h];
        seeds[i] = s
            .points
            .iter()
            .filter(|p| inclined.rows.binary_search(&p.row).is_ok())
            .min_by(|a, b| passung::distance(a.xyz, q).total_cmp(&passung::distance(b.xyz, q)))
            .ok_or("Startpunkt fehlt.")?
            .row;
    }
    let man = Study::make(
        input,
        s.points.to_vec(),
        s.points.len() as u64,
        false,
        0.008,
        Some(seeds),
        &pr,
    )?;
    for (name, study, drop) in [
        ("Automatik", &st, BTreeSet::new()),
        ("Manuell", &man, BTreeSet::new()),
        ("Auswahl", &st, BTreeSet::from([0])),
    ] {
        let path = dir.join(name);
        std::fs::create_dir(&path).map_err(|e| e.to_string())?;
        for (filename, bytes) in study.files(&drop)? {
            std::fs::write(path.join(filename), bytes).map_err(|e| e.to_string())?
        }
    }
    Ok(())
}
