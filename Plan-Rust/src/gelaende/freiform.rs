//! OBJ in lokalem, rechtshändigem Z-oben-System. Der Kommentar transportiert die
//! Projekttransformation. Beim Aktualisieren bleibt die Zuordnung des im Plan
//! gewählten Netzes maßgeblich, auch wenn ein Modellierer Kommentare entfernt.
use super::*;
use std::collections::BTreeMap;

const TAG: &str = "# KIONOV-OBJ-1 ";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Meta {
    pub source: String,
    pub unit: String,
    pub version: u32,
    pub matrix: [[f64; 4]; 4],
}
impl Meta {
    fn new(source: &str) -> Self {
        Self {
            source: source.into(),
            version: 1,
            unit: "m".into(),
            matrix: [
                [1., 0., 0., 0.],
                [0., -1., 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., 0., 1.],
            ],
        }
    }
    pub fn scale(&self) -> f64 {
        match self.unit.as_str() {
            "mm" => 0.001,
            "cm" => 0.01,
            _ => 1.,
        }
    }
    pub fn map(&self, v: V) -> V {
        let k = self.scale();
        std::array::from_fn(|i| {
            self.matrix[i][3] + k * (0..3).map(|j| self.matrix[i][j] * v[j]).sum::<f64>()
        })
    }
    fn check(&self) -> Result<(), String> {
        if self.source.trim().is_empty()
            || self.source.chars().count() > 256
            || self.source.chars().any(char::is_control)
            || self.version == 0
            || !matches!(self.unit.as_str(), "m" | "cm" | "mm")
            || self.matrix[3] != [0., 0., 0., 1.]
            || self
                .matrix
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e6)
        {
            return Err("Quelle, Einheit, Version und Transformationsmatrix prüfen.".into());
        }
        let [a, b, c] =
            [0, 1, 2].map(|i| [self.matrix[i][0], self.matrix[i][1], self.matrix[i][2]]);
        if dot(a, normal([0.; 3], b, c)).abs() < 1e-10 {
            return Err("Die Transformationsmatrix ist nicht umkehrbar.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Free {
    pub meta: Meta,
    pub nodes: Vec<V>,
    pub triangles: Vec<[usize; 3]>,
}
impl Free {
    pub fn sample() -> Self {
        Self {
            meta: Meta::new("Pultdach-Nord.obj"),
            nodes: vec![
                [0., 0., 3.],
                [9., 0., 3.2],
                [8., -3., 5.6],
                [0., -2., 4.7],
                [8., -7., 3.5],
                [1., -7., 3.1],
            ],
            triangles: vec![[0, 3, 1], [1, 3, 2], [3, 5, 2], [2, 5, 4]],
        }
    }
    pub fn world(&self, i: usize) -> V {
        self.meta.map(self.nodes[i])
    }
    pub fn validate(&self) -> Result<(), String> {
        self.meta.check()?;
        if !(3..=25000).contains(&self.nodes.len()) || !(1..=50000).contains(&self.triangles.len())
        {
            return Err(
                "Die Referenz braucht 3 bis 25.000 Punkte und bis zu 50.000 Dreiecke.".into(),
            );
        }
        let mut faces = HashSet::new();
        if self.nodes.iter().any(|&p| {
            p.iter().any(|x| !x.is_finite())
                || self
                    .meta
                    .map(p)
                    .iter()
                    .any(|x| !x.is_finite() || x.abs() > 1e5)
        }) {
            return Err("Netzpunkte oder Projektlage außerhalb des lokalen Bereichs.".into());
        }
        for &face in &self.triangles {
            if face.iter().any(|&i| i >= self.nodes.len()) {
                return Err("Ein Punkt der Referenz fehlt.".into());
            }
            let [a, b, c] = face.map(|i| self.world(i));
            let mut ids = face;
            ids.sort_unstable();
            if norm(normal(a, b, c)) < 1e-10 || !faces.insert(ids) {
                return Err("Das Netz enthält ein doppeltes oder leeres Dreieck.".into());
            }
        }
        Ok(())
    }
    pub fn obj(&self) -> Result<String, String> {
        self.validate()?;
        let mut s=format!("{}{}\n# Local XYZ, right-handed, Z up. Keep Y forward and Z up in Blender.\no KIONOV_reference\n",TAG,serde_json::to_string(&self.meta).map_err(|e|e.to_string())?);
        for [x, y, z] in &self.nodes {
            s.push_str(&format!("v {x} {y} {z}\n"));
        }
        for &[a, b, c] in &self.triangles {
            s.push_str(&format!("f {} {} {}\n", a + 1, b + 1, c + 1));
        }
        Ok(s)
    }
    pub fn parse(raw: &str, file: &str, prior: Option<&Self>) -> Result<Self, String> {
        let mut meta = None;
        let mut nodes = Vec::<V>::new();
        let mut triangles = Vec::new();
        for (ln, raw) in raw.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = raw.trim();
            if let Some(json) = line.strip_prefix(TAG) {
                if meta.is_some() {
                    return Err("Mehrere KIONOV-Kopfzeilen im OBJ.".into());
                }
                let header: Meta =
                    serde_json::from_str(json).map_err(|_| "Metadaten im OBJ sind ungültig.")?;
                header.check()?;
                meta = Some(header);
                continue;
            }
            if line.len() > 64000 {
                return Err("Ein OBJ-Eintrag ist zu lang.".into());
            }
            let mut fields = line.split('#').next().unwrap_or("").split_whitespace();
            let bad = || format!("Ungültiger OBJ-Eintrag in Zeile {}.", ln + 1);
            match fields.next(){
                Some("v")=>{
                    let mut v=[0.;3];
                    for n in &mut v{*n=fields.next().ok_or_else(bad)?.parse::<f64>().map_err(|_|bad())?;}
                    if v.iter().any(|n|!n.is_finite()){return Err(bad())}
                    nodes.push(v);
                }
                Some("f")=>{
                    let mut face=Vec::new();
                    for entry in fields{
                        let k=entry.split('/').next().unwrap_or("").parse::<i64>().map_err(|_|bad())?;
                        if k==0||k>nodes.len()as i64||k< -(nodes.len() as i64){return Err(bad())}
                        face.push(if k<0{(nodes.len()as i64+k)as usize}else{k as usize-1});
                    }
                    match face.as_slice(){
                        &[a,b,c]=>triangles.push([a,b,c]),
                        _ if (4..=128).contains(&face.len())=>{
                            // Die Ebene mit der größten projizierten Fläche erhält auch konkave n-Ecke.
                            let make=|i:usize|face.iter().map(|&j|Pt::new(nodes[j][i],nodes[j][(i+1)%3])).collect::<Vec<_>>();
                            let ring=(0..3).map(make).max_by(|a,b|platte::flaeche(a).total_cmp(&platte::flaeche(b))).ok_or_else(bad)?;
                            platte::pruefe(&ring).map_err(|_|bad())?;
                            let tris=platte::dreiecke(&ring);
                            if tris.is_empty(){return Err(bad())}
                            let signed=ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a,b)|a.x*b.y-a.y*b.x).sum::<f64>();
                            for t in tris{
                                let mut f=[0usize;3];
                                for i in 0..3{f[i]=face[ring.iter().position(|p|*p==t[i]).ok_or_else(bad)?];}
                                let sign=(t[1].x-t[0].x)*(t[2].y-t[0].y)-(t[2].x-t[0].x)*(t[1].y-t[0].y);
                                if sign*signed<0.{f.swap(1,2);}
                                triangles.push(f);
                            }
                        }
                        _=>return Err(bad())
                    }
                }
                Some("curv"|"curv2"|"surf"|"l"|"p")=>return Err(format!("Zeile {} enthält Kurven, Linien oder Punkte. In Blender nur Flächen des ausgewählten Netzes exportieren.",ln+1)),
                _=>{} // Nie externe Material- oder Texturpfade öffnen.
            }
            if nodes.len() > 25000 || triangles.len() > 50000 {
                return Err("Das Netz ist zu groß.".into());
            }
        }
        let mut meta = meta.unwrap_or_else(|| Meta::new(file));
        if let Some(old) = prior {
            meta = old.meta.clone();
            meta.version = meta
                .version
                .checked_add(1)
                .ok_or("Ungültige Versionsnummer.")?;
        }
        let result = Self {
            meta,
            nodes,
            triangles,
        };
        result.validate()?;
        Ok(result)
    }
    pub fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|f| {
                let [a, b, c] = f.map(|i| self.world(i));
                norm(normal(a, b, c)) * 0.5
            })
            .sum()
    }
    /// Nur ein einzelner, zusammenhängender und konsistent orientierter
    /// Kantengraph kann einen Volumenhinweis liefern. Kein Bau-Mengenansatz.
    pub fn volume(&self) -> Option<f64> {
        if self.nodes.is_empty() || self.triangles.is_empty() {
            return None;
        }
        let mut edges = BTreeMap::<(usize, usize), Vec<(usize, bool)>>::new();
        let mut sum = 0.;
        let o = self.world(0);
        for (i, &tri) in self.triangles.iter().enumerate() {
            let [a, b, c] = tri.map(|k| sub(self.world(k), o));
            sum += dot(a, normal([0.; 3], b, c)) / 6.;
            for k in 0..3 {
                let (u, v) = (tri[k], tri[(k + 1) % 3]);
                edges
                    .entry((u.min(v), u.max(v)))
                    .or_default()
                    .push((i, u < v));
            }
        }
        let mut graph = vec![Vec::<usize>::new(); self.triangles.len()];
        for occurrences in edges.values() {
            let &[(a, first), (b, second)] = occurrences.as_slice() else {
                return None;
            };
            if first == second {
                return None;
            }
            graph[a].push(b);
            graph[b].push(a);
        }
        let mut visited = HashSet::new();
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            if visited.insert(i) {
                stack.extend_from_slice(&graph[i]);
            }
        }
        (visited.len() == graph.len() && sum.abs() > 1e-9).then_some(sum.abs())
    }
}
