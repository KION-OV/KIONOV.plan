use super::*;
pub const LIMIT: usize = 1_500_000;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub p: [V; 3],
    pub material: Role,
    pub object: u32,
}
impl Face {
    pub fn normal(self) -> V {
        (self.p[1] - self.p[0]).cross(self.p[2] - self.p[0])
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Model {
    pub faces: Vec<Face>,
    pub lo: V,
    pub hi: V,
    pub skipped: usize,
    pub has_site: bool,
    #[serde(skip)]
    wells: Vec<([f32; 4], f32, f32)>,
    pub counts: [usize; 17],
}
impl Default for Model {
    fn default() -> Self {
        Self {
            faces: Vec::new(),
            lo: V::ONE * f32::MAX,
            hi: V::ONE * f32::MIN,
            skipped: 0,
            has_site: false,
            wells: Vec::new(),
            counts: [0; 17],
        }
    }
}
impl Model {
    /// Die Öffnung ist Teil des vorhandenen Deckenrings. Diese Ableitung
    /// lässt ihre Geometrie in der rein visuellen Ebene der Umgebung frei.
    pub fn well(&mut self, a: V, b: V, lo: f32, hi: f32) -> R<()> {
        if !a.valid()
            || !b.valid()
            || !lo.is_finite()
            || !hi.is_finite()
            || lo >= hi
            || a.0 == b.0
            || a.1 == b.1
        {
            return Err("Ungültige Aussparung in der Geschossdecke.".into());
        }
        self.wells.push((
            [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)],
            lo,
            hi,
        ));
        Ok(())
    }
    pub fn well_at(&self, grade: f32) -> [f32; 4] {
        self.wells
            .iter()
            .find(|(_, lo, hi)| grade >= *lo && grade <= *hi)
            .map_or([0.; 4], |t| t.0)
    }
    pub fn push(&mut self, mut p: [V; 3], material: Role, object: u32) -> R<()> {
        if self.faces.len() >= LIMIT {
            return Err(format!("Mehr als {LIMIT} Renderdreiecke. Ein Geschoss oder einen kleineren Ausschnitt wählen."));
        }
        if !p.iter().all(|q| q.valid()) {
            return Err("Ungültige Koordinate im Modell.".into());
        }
        // Die Ausgabe enthält keine nahezu punktförmigen Dreiecke.
        for q in &mut p {
            *q = q.map(|x| if x == 0. { 0. } else { x })
        }
        let f = Face {
            p,
            material,
            object,
        };
        if f.normal().length() < 1e-10 {
            self.skipped += 1;
            return Ok(());
        }
        if material != Role::Terrain && material != Role::Ground {
            for q in p {
                self.lo = self.lo.min(q);
                self.hi = self.hi.max(q)
            }
        } else if material == Role::Terrain {
            self.has_site = true
        }
        self.counts[material as usize] += 1;
        self.faces.push(f);
        Ok(())
    }
    pub fn quad(&mut self, [a, b, c, d]: [V; 4], material: Role, object: u32) -> R<()> {
        self.push([a, b, c], material, object)?;
        self.push([a, c, d], material, object)
    }
    pub fn validate(&self) -> R<()> {
        if self.faces.is_empty()
            || !self.lo.valid()
            || !self.hi.valid()
            || (self.hi - self.lo).length() < 0.005
        {
            return Err("Eine Wand, ein Geschoss oder einen Körper zum Rendern auswählen.".into());
        }
        if self.faces.len() != self.counts.iter().sum::<usize>() || self.faces.len() > LIMIT {
            return Err("Unvollständige Rendergeometrie.".into());
        }
        Ok(())
    }
    pub fn hash(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"KIONOV.Geometry.v1\0");
        for f in &self.faces {
            h.update(f.object.to_le_bytes());
            h.update((f.material as u32).to_le_bytes());
            for p in f.p {
                for c in p.xyz() {
                    h.update(c.to_le_bytes())
                }
            }
        }
        format!("{:x}", h.finalize())
    }
    pub fn frame(&self, r: &Recipe) -> R<Frame> {
        self.validate()?;
        r.validate()?;
        let mut l = self.lo;
        if r.paint.site != licht::Site::None && !self.has_site {
            if r.grade >= self.hi.2 - 0.01 {
                return Err(
                    "Die Umgebung verdeckt das gesamte Gebäude. Geländehöhe prüfen.".into(),
                );
            }
            l.2 = l.2.max(r.grade);
        }
        r.camera.frame(l, self.hi, r.grade, r.aspect())
    }
}
