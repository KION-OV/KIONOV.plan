//! Der Schnitt dreier Ebenen ist eine geometrische Ableitung. Die nächsten
//! Stützpunkte und deren Abstände bleiben als separate Beobachtungen erhalten.
use super::*;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Junction {
    /// Nummern wie im Flächennachweis, beginnend mit eins.
    pub faces: [usize; 3],
    pub xyz: Xyz,
    pub nearest: [u64; 3],
    pub distances: [f64; 3],
    /// In Richtung der Schwerkraft fehlende Stützung bei steilen Flächen.
    pub vertical: [f64; 3],
}
impl Junction {
    pub fn extension(&self, index: usize) -> Option<f64> {
        self.faces
            .iter()
            .position(|&n| n == index + 1)
            .map(|p| self.vertical[p])
    }
}
/// Dreifachpunkte benötigen lokale Stützung an allen drei Oberflächen.
/// Die Berechnung erfolgt im lokalen Bezug der ersten Ebene. Keine große
/// globale Absolutkoordinate im Gleichungssystem.
pub fn junctions(faces: &[Face], sample: &[Point]) -> Result<Vec<Junction>> {
    if faces.len() > 24 || sample.len() > MAX_POINTS {
        return Err(LIMIT.into());
    }
    if faces.len() < 3 {
        return Ok(vec![]);
    }
    let mut map = BTreeMap::new();
    for p in sample {
        if !valid(p.xyz) || map.insert(p.row, p.xyz).is_some() {
            return Err("Ungültiger Messpunkt in der Eckprüfung.".into());
        }
    }
    let mut source = Vec::new();
    let mut limits = Vec::new();
    let mut used = BTreeSet::new();
    for f in faces {
        f.validate()?;
        let mut points = vec![];
        for &id in &f.rows {
            if !used.insert(id) {
                return Err("Doppelte Stützung eines Eckpunkts.".into());
            }
            let p = *map.get(&id).ok_or("Messung für die Ecke fehlt.")?;
            if f.local(p)[2].abs() > f.tolerance + 1e-7 {
                return Err("Messung liegt außerhalb der Ebene.".into());
            }
            points.push((id, V::from(p)));
        }
        let [a, b] = f.size();
        // Typischen Abstand aus dem tatsächlich gestützten Teil der Fläche abschätzen.
        let step = (f.occupied() * a * b / (points.len() as f64)).sqrt();
        limits.push((step * 2.35 + f.tolerance).clamp(0.008, 0.090));
        source.push(points);
    }
    let ns = faces.iter().map(|f| V::from(f.normal)).collect::<Vec<_>>();
    let os = faces.iter().map(|f| V::from(f.origin)).collect::<Vec<_>>();
    let mut out = vec![];
    for a in 0..faces.len() {
        for b in a + 1..faces.len() {
            'candidate: for c in b + 1..faces.len() {
                let indices = [a, b, c];
                let mat = Matrix3::from_columns(&indices.map(|k| ns[k])).transpose();
                if mat.determinant().abs() < 0.20 {
                    continue;
                }
                let rhs = V::from(indices.map(|k| ns[k].dot(&(os[k] - os[a]))));
                let Some(local) = mat.lu().solve(&rhs) else {
                    continue;
                };
                let corner = os[a] + local;
                let xyz = corner.into();
                if !valid(xyz) {
                    continue;
                }
                let mut result = Junction {
                    xyz,
                    faces: indices.map(|i| i + 1),
                    nearest: [0; 3],
                    distances: [f64::INFINITY; 3],
                    vertical: [0.; 3],
                };
                for (j, &k) in indices.iter().enumerate() {
                    let f = &faces[k];
                    let limit = limits[k];
                    let loc = f.local(xyz);
                    if (0..2).any(|axis| {
                        loc[axis] < f.min[axis] - limit || loc[axis] > f.max[axis] + limit
                    }) {
                        continue 'candidate;
                    }
                    let mut lo = f64::INFINITY;
                    let mut hi = f64::NEG_INFINITY;
                    for &(row, q) in &source[k] {
                        let d = (q - corner).norm();
                        if d < result.distances[j] {
                            result.distances[j] = d;
                            result.nearest[j] = row
                        }
                        if d <= limit * 1.6 {
                            lo = lo.min(q.z);
                            hi = hi.max(q.z);
                        }
                    }
                    if result.distances[j] > limit {
                        continue 'candidate;
                    }
                    if f.slope() > 60. {
                        result.vertical[j] = (lo - corner.z).max(corner.z - hi).max(0.);
                    }
                }
                out.push(result);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dreifachpunkt_ergaenzt_beobachtung_ohne_messwerte_zu_aendern() {
        let sample = beispiel::room();
        let data = detect(&sample, 0.008, 10, || Ok(())).unwrap();
        let corners = junctions(&data, &sample).unwrap();
        assert_eq!(corners.len(), 1);
        let q = &corners[0];
        assert!((V::from(q.xyz) - V::from(beispiel::CORNER)).norm() < 0.00015);
        assert!(q.vertical.iter().any(|d| *d > 0.035 && *d < 0.042));
        for (i, &n) in q.nearest.iter().enumerate() {
            assert!(data[i].rows.contains(&n));
            assert!((V::from(q.xyz) - V::from(sample[n as usize - 1].xyz)).norm() <= 0.09);
        }
        assert!(junctions(&data[1..], &sample).unwrap().is_empty());
        assert!(junctions(&data, &sample[10..]).is_err());
        let mut distant = sample.clone();
        let mut sep = data.clone();
        for row in &sep[0].rows {
            distant[*row as usize - 1].xyz[2] -= 0.25
        }
        sep[0].origin[2] -= 0.25;
        assert!(junctions(&sep, &distant).unwrap().is_empty());
    }
}
