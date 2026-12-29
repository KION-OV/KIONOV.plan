//! Gemeinsame Parameter für die Geländestudie. Die Bestandsmessung bleibt
//! unverändert. Der Aushub ist ein eigener, rekonstruierbarer Bauzustand.
use super::*;
use std::collections::BTreeMap;
mod abfrage;
mod ansicht;
mod baugrube; // LAND-07
mod baugrund; // LAND-06
mod beispiel;
mod boden;
mod dialog;
pub(crate) mod erdauftrag; // LAND-06, LAND-07
#[cfg(test)]
mod erdtest;
pub(crate) mod fachauftrag;
pub(crate) mod garten; // LAND-09
mod grube;
pub(crate) mod hang; // LAND-05
pub(crate) mod koordination; // LAND-10
pub(crate) mod lageplan; // LAND-12
mod kostenmengen; // KOS-03
mod nachweis;
mod netz;
#[cfg(test)]
mod netztest;
mod phasen;
#[cfg(test)]
mod tests;
pub(crate) mod verkehr; // LAND-08
pub(crate) mod wasser; // LAND-11
pub(crate) use dialog::Editor;

/// LAND-04 · Bestandsgelände entlang einer Linie, Station und Höhe.
pub(in crate::gelaende) fn bestandsprofil(t: &Terrain, linie: &[Pt]) -> R<Vec<Vec<[f64; 2]>>> {
    let tin = t.triangulate()?;
    abfrage::profil(t, &tin, linie).map(|p| p.zuege)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::gelaende) struct Forms {
    // Indizes beziehen sich auf die gespeicherte Basis plus neue Planungspunkte.
    changes: BTreeMap<usize, i32>,
    #[serde(deserialize_with = "sequence")]
    slope: Vec<Bank>,
    #[serde(deserialize_with = "sequence")]
    wall: Vec<Wall>,
    #[serde(deserialize_with = "sequence")]
    pit: Vec<Pit>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    flows: BTreeMap<u8, phasen::Flow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    nodes: Vec<terrain::Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    edges: Vec<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bores: Vec<Bore>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<(Target, Option<Trace>)>,
    // LAND-02 · Neue Lage von Punkten des Ausgangsgeländes. Die Messung
    // selbst bleibt unverändert.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    moves: BTreeMap<usize, Pt>,
    /// Aussparungen als Ringe aus Punktindizes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    holes: Vec<Vec<usize>>,
    /// Bruchkanten aus `edges`, die Kreuzungen mit einem gemeinsamen Punkt lösen.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    joined: std::collections::BTreeSet<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zone: Option<netz::Zone>,
    /// LAND-05 · Anschlüsse am Haus und Höhenvarianten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hang: Option<Box<hang::Hang>>,
    /// LAND-08 · Zufahrten, Wege, Stellplätze und Bewegungsflächen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verkehr: Option<Box<verkehr::Verkehr>>,
    /// LAND-09 · Terrassen, Pflanzen, Mauern, Zäune und Ausstattung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    garten: Option<Box<garten::Garten>>,
    /// LAND-11 · Anlagen für Regenwasser und Abflussbeiwerte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wasser: Option<Box<wasser::Wasser>>,
    /// LAND-06 · Eigene Einstufung der Schichten und belastete Flächen.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    klassen: BTreeMap<String, baugrund::Klasse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lasten: Vec<baugrund::Belastung>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bank {
    a: usize,
    b: usize,
    grade: f64,
    along_x: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wall {
    a: Pt,
    b: Pt,
    height: f64,
    width: f64,
    /// LAND-07 · Ab dieser Phase steht die Mauer. Ohne Angabe offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bauphase: Option<u8>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pit {
    #[serde(default = "phasen::initial")]
    phase: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    outline: Vec<Pt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proof: Option<nachweis::Input>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<f64>,
    center: Pt,
    width: f64,
    length: f64,
    depth: f64,
    run: f64,
    /// LAND-07 · Bauwerk, Arbeitsraum, Verbau und Hinterfüllung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bau: Option<Box<baugrube::Bau>>,
}

impl Default for Bank {
    fn default() -> Self {
        Self {
            a: 41,
            b: 63,
            grade: -22.,
            along_x: false,
        }
    }
}
impl Default for Wall {
    fn default() -> Self {
        Self {
            a: Pt::new(-7., 11.5),
            b: Pt::new(0., 11.5),
            height: 1.10,
            width: 0.28,
            bauphase: None,
        }
    }
}
impl Pit {
    fn floor(&self, datum: f64) -> f64 {
        self.reference.unwrap_or(datum) - self.depth
    }
}
impl Default for Pit {
    fn default() -> Self {
        Self {
            reference: None,
            outline: vec![],
            phase: 1,
            proof: None,
            center: Pt::new(6., 4.),
            width: 13.,
            length: 9.,
            depth: 3.4,
            run: 0.65,
            bau: None,
        }
    }
}
// Alte Dateien enthalten pro Typ ein einzelnes Objekt oder null.
fn sequence<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Items<T> {
        Many(Vec<T>),
        One(T),
    }
    Ok(match Option::<Items<T>>::deserialize(d)? {
        None => vec![],
        Some(Items::Many(v)) => v,
        Some(Items::One(x)) => vec![x],
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bore {
    at: Pt,
    source: String,
    date: String,
    layers: Vec<(String, f64)>,
    water: Option<f64>,
    #[serde(default, skip_serializing_if = "baugrund::Zusatz::leer")]
    mehr: baugrund::Zusatz,
}

fn bounds(t: &Terrain) -> (V, f64, f64, f64) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for n in &t.points {
        for (i, q) in v(n.p, n.z).into_iter().enumerate() {
            lo[i] = lo[i].min(q);
            hi[i] = hi[i].max(q);
        }
    }
    (
        std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5),
        hi[0] - lo[0],
        hi[1] - lo[1],
        hi[2] - lo[2],
    )
}
fn boundary(t: &Terrain, p: Pt) -> bool {
    t.limits
        .iter()
        .zip(t.limits.iter().cycle().skip(1))
        .any(|(&i, &j)| terrain::on(p, t.points[i].p, t.points[j].p))
}
fn movable(t: &Terrain, k: usize) -> bool {
    t.points
        .get(k)
        .is_some_and(|n| terrain::inside(n.p, &t.plot()) && !boundary(t, n.p))
}
fn span(t: &Terrain, a: usize, b: usize) -> R<(Pt, Pt)> {
    if !movable(t, a) || !movable(t, b) {
        return Err("Beide Ecken innerhalb des Grundstücks wählen.".into());
    }
    let (a, b) = (t.points[a].p, t.points[b].p);
    if a.x >= b.x || a.y >= b.y {
        return Err("Ecke A muss links oberhalb von B liegen.".into());
    }
    if !terrain::enclosed(&[a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)], &t.plot()) {
        return Err("Böschung überschreitet die Grundstücksgrenze.".into());
    }
    Ok((a, b))
}
impl Forms {
    pub(super) fn surface(&self, cm: i16) -> R<Terrain> {
        if self.reference.is_some() {
            return Err("Eigenes Geländenetz".into());
        }
        self.alter(design(cm)?, true)
    }
    fn alter(&self, mut t: Terrain, hill: bool) -> R<Terrain> {
        let plot = t.plot();
        if self.slope.len() > 32
            || self.wall.len() > 32
            || self.pit.len() > 16
            || self.bores.len() > 32
            || self.edges.len() > netz::KANTEN
            || self.nodes.len() + t.points.len() > terrain::PUNKTE
        {
            return Err("Zu viele Formen oder Punkte für dieses Geländenetz.".into());
        }
        // Beim H1-Beispiel sind die Rasterlinien künstliche Hilfskanten.
        // Echte importierte Bruchkanten bleiben dagegen immer erzwungen.
        if hill && self.raster_geloest() {
            t.breaks.clear()
        }
        self.punkte_umlegen(&mut t, &plot)?;
        for n in &self.nodes {
            if !terrain::inside(n.p, &plot) || boundary(&t, n.p) {
                return Err("Neuen Punkt innerhalb des Grundstücks setzen.".into());
            }
            t.points.push(n.clone());
        }
        let geteilt = !self.moves.is_empty() || self.zone.is_some();
        for &[a, b] in &self.edges {
            if geteilt && t.breaks.iter().any(|e| *e == [a, b] || *e == [b, a]) {
                continue;
            }
            if a == b
                || a >= t.points.len()
                || b >= t.points.len()
                || !terrain::enclosed(&[t.points[a].p, t.points[b].p], &plot)
                || t.breaks.iter().any(|e| *e == [a, b] || *e == [b, a])
            {
                return Err(
                    "Bruchkante doppelt, außerhalb oder ohne zwei gültige Endpunkte.".into(),
                );
            }
            t.breaks.push([a, b]);
        }
        self.ringe_einsetzen(&mut t)?;
        let mut occupied = std::collections::BTreeSet::new();
        let fest = self.festpunkte();
        for bank in &self.slope {
            let (a, b) = span(&t, bank.a, bank.b)?;
            if !(-150. ..=150.).contains(&bank.grade) {
                return Err("Böschungsneigung prüfen.".into());
            }
            let start = t.points[bank.a].z;
            for k in (0..t.points.len()).filter(|k| !fest.contains(k)) {
                let p = t.points[k].p;
                if (a.x..=b.x).contains(&p.x) && (a.y..=b.y).contains(&p.y) && !boundary(&t, p) {
                    if !occupied.insert(k) {
                        return Err("Zwei Böschungen belegen denselben Höhenpunkt.".into());
                    }
                    let delta = if bank.along_x { p.x - a.x } else { p.y - a.y };
                    t.points[k].z = (1000. * start + bank.grade * delta * 10.).round() / 1000.;
                }
            }
        }
        for (&k, &mm) in &self.changes {
            if !movable(&t, k) || !(-5000..=5000).contains(&mm) {
                return Err("Randpunkte bleiben fest. Höhenversatz bis ±5 m möglich.".into());
            }
            t.points[k].z += f64::from(mm) / 1000.;
        }
        self.hang_anwenden(&mut t)?;
        self.schnittpunkte(&mut t)?;
        self.verkehr_einsetzen(&mut t)?;
        self.wasser_pruefen(&t)?;
        for (i, b) in self.bores.iter().enumerate() {
            let valid = |s: &str| {
                !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
            };
            let mut last = 0.;
            if !terrain::inside(b.at, &plot)
                || !valid(&b.source)
                || !valid(&b.date)
                || b.layers.is_empty()
                || b.layers.len() > 32
                || b.layers.iter().any(|(s, z)| {
                    let ok = valid(s) && *z > last && *z <= 1000.;
                    last = *z;
                    !ok
                })
                || b.water.is_some_and(|z| !(-100. ..=1000.).contains(&z))
            {
                return Err(format!(
                    "Bohrung {} · Lage, Quelle, Datum und zunehmende Schichttiefen prüfen.",
                    i + 1
                ));
            }
        }
        Ok(t)
    }
    fn courtyard() -> Self {
        let mut f = Self::study();
        f.slope.push(Bank {
            a: 57,
            b: 68,
            grade: -4.,
            along_x: false,
        });
        f.wall.push(Wall {
            a: Pt::new(12., 11.5),
            b: Pt::new(16.5, 11.5),
            height: 0.8,
            width: 0.24,
            ..Default::default()
        });
        f.pit.push(Pit {
            reference: None,
            center: Pt::new(15.5, 14.),
            width: 2.,
            length: 2.,
            depth: 1.5,
            run: 0.5,
            ..Pit::default()
        });
        f.edges.push([54, 67]);
        f.bores.push(Bore {
            at: Pt::new(6., 4.),
            source: "Synthetisches Bohrprofil H1".into(),
            date: "2026-12-14".into(),
            layers: vec![
                ("Oberboden".into(), 0.35),
                ("Kies".into(), 2.1),
                ("Schluff".into(), 5.),
            ],
            water: Some(1.6),
            mehr: Default::default(),
        });
        f
    }
    fn study() -> Self {
        Self {
            changes: BTreeMap::from([(68, 250)]),
            slope: vec![Bank::default()],
            wall: vec![Wall::default()],
            pit: vec![Pit::default()],
            ..Default::default()
        }
    }
}
#[derive(Clone, Copy)]
struct Facet {
    v: [V; 3],
    rgb: [u8; 3],
}
fn v(p: Pt, z: f64) -> V {
    [p.x, p.y, z]
}
impl Wall {
    // Strecke an allen Dreieckskanten teilen. Die Mauer folgt der
    // geplanten Oberfläche an der Achse, auch über Gefällewechsel hinweg.
    fn build(self, t: &Terrain, tin: &[[usize; 3]]) -> R<Vec<Facet>> {
        let len = self.a.dist(self.b);
        if !terrain::inside(self.a, &t.plot())
            || !terrain::inside(self.b, &t.plot())
            || len < 0.25
            || !(0.1..=6.).contains(&self.height)
            || !(0.1..=1.5).contains(&self.width)
        {
            return Err("Mauer innerhalb der Grenze platzieren. Mindestlänge 25 cm.".into());
        }
        let edge = self.b - self.a;
        let half = Pt::new(-edge.y, edge.x) * (self.width / 2. / len);
        if !terrain::enclosed(
            &[self.a + half, self.a - half, self.b - half, self.b + half],
            &t.plot(),
        ) {
            return Err("Mauerkante liegt außerhalb des Grundstücks.".into());
        }
        if !t.clear_of_holes(&[self.a - half, self.b - half, self.b + half, self.a + half]) {
            return Err("Mauer führt durch eine Aussparung im Gelände.".into());
        }
        self.koerper(t, tin)
    }
    fn koerper(self, t: &Terrain, tin: &[[usize; 3]]) -> R<Vec<Facet>> {
        let edge = self.b - self.a;
        let half = Pt::new(-edge.y, edge.x) * (self.width / 2. / self.a.dist(self.b));
        let cross = |a: Pt, b: Pt| a.x * b.y - a.y * b.x;
        let mut stations = vec![0., 1.];
        for &[a, b, c] in tin {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let p = t.points[i].p;
                let side = t.points[j].p - p;
                let den = cross(edge, side);
                if den.abs() < 1e-10 {
                    continue;
                }
                let u = cross(p - self.a, side) / den;
                let s = cross(p - self.a, edge) / den;
                if u > 0. && u < 1. && (-1e-8..=1.00000001).contains(&s) {
                    stations.push(u)
                }
            }
        }
        stations.sort_by(f64::total_cmp);
        stations.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        let mut mesh = Vec::new();
        let mut quad = |a, b, c, d, rgb| {
            mesh.push(Facet { v: [a, b, c], rgb });
            mesh.push(Facet { v: [a, c, d], rgb });
        };
        let row = |u: f64| -> R<[V; 4]> {
            let p = self.a + edge * u;
            let z = t.height(tin, p).ok_or("Mauerfuß außerhalb des Netzes.")?;
            Ok([
                v(p - half, z),
                v(p + half, z),
                v(p + half, z + self.height),
                v(p - half, z + self.height),
            ])
        };
        let mut prev = row(0.)?;
        quad(prev[3], prev[2], prev[1], prev[0], [93, 105, 117]);
        for &u in &stations[1..] {
            let next = row(u)?;
            for (i, col) in [
                [74, 84, 95],
                [135, 145, 151],
                [224, 221, 208],
                [101, 117, 129],
            ]
            .into_iter()
            .enumerate()
            {
                let j = (i + 1) % 4;
                quad(prev[i], prev[j], next[j], next[i], col);
            }
            prev = next;
        }
        quad(prev[0], prev[1], prev[2], prev[3], [93, 105, 117]);
        Ok(mesh)
    }
}

impl Site {
    fn forms(&self) -> Forms {
        self.work
            .as_ref()
            .and_then(|w| w.forms.as_deref())
            .cloned()
            .unwrap_or_default()
    }
    pub(in crate::gelaende) fn check_forms(&self) -> R<()> {
        let Some(w) = self.work.as_ref() else {
            return Ok(());
        };
        let Some(f) = w.forms.as_deref() else {
            return Ok(());
        };
        let Target::Points(t) = &w.design else {
            return Err("Geländeparameter ohne Zielnetz.".into());
        };
        f.hang_bezug(self.datum)?;
        if let Some((origin, trace)) = &f.reference {
            let stock = self.land.as_ref().ok_or("Bestand fehlt.")?;
            let r = match origin {
                Target::Plane(g) => g.surface(stock)?,
                Target::Points(r) => r.clone(),
            };
            if let Some(a) = trace {
                if !matches!(origin, Target::Plane(_)) {
                    return Err("Planum für Auftrag fehlt.".into());
                }
                a.verify(stock)?;
            }
            r.triangulate()?;
            if f.alter(r, false)? != *t {
                return Err("Zielnetz und Ausgangsnetz passen nicht zu den Formen.".into());
            }
        } else {
            self.hill_cm()
                .ok_or("Geländeparameter passen nicht mehr zu Messung und Zielnetz.")?;
        }
        let tin = t.triangulate()?;
        for wall in &f.wall {
            wall.build(t, &tin)?;
        }
        let dig = grube::group(&f.pit, t, &tin, self.datum)?;
        f.bauten_pruefen(t, &tin, self.datum)?;
        phasen::analyse(f, self.land.as_ref().ok_or("Bestand fehlt.")?, dig.as_ref())?;
        f.garten_koerper(t, &tin)?;
        Ok(())
    }
    pub(in crate::gelaende) fn wall_faces(&self, t: &Terrain, tin: &[[usize; 3]]) -> Vec<Face> {
        if !self.work.as_ref().is_some_and(|w| w.design_3d) {
            return vec![];
        }
        self.forms()
            .wall
            .into_iter()
            .flat_map(|m| m.build(t, tin).unwrap_or_default())
            .map(|f| Face {
                points: f.v.map(|[x, y, z]| (Pt::new(x, y), z - self.datum)),
                color: f.rgb,
            })
            .collect()
    }
}

struct Study {
    /// LAND-02 · Ausgangsgelände vor den Formen und Zahl der Punkte, die sich
    /// ansprechen lassen. Danach folgen nur berechnete Schnittpunkte.
    grund: Terrain,
    ansprechbar: usize,
    /// LAND-05 · Punkte, deren Höhe ein Anschluss bestimmt.
    gekoppelt: HashSet<usize>,
    /// LAND-08 · Achsen und Flächen auf dem fertigen Gelände.
    verkehr: verkehr::Stand,
    hill: bool,
    site: Site,
    surface: Terrain,
    terrain: Vec<Facet>,
    tin: Vec<[usize; 3]>,
    dig: Option<grube::Cut>,
    soil: boden::Model,
    bills: Vec<phasen::Bill>,
    /// LAND-07 · Was fachlich noch offen ist.
    offen: Vec<String>,
    wall: Vec<Facet>,
}
impl Study {
    fn prepare(base: &Site, forms: &Forms) -> R<Self> {
        let stock = base
            .land
            .as_ref()
            .ok_or("Zuerst ein Grundstück mit Höhenpunkten übernehmen.")?;
        let hill = base.hill_cm().filter(|_| forms.hang.is_none());
        let mut saved = forms.clone();
        let (grund, surface) = if let Some(cm) = hill {
            (design(cm)?, forms.surface(cm)?)
        } else {
            let reference = match base.forms().reference {
                Some(r) => r,
                None => hang::grundlage(base, forms)?,
            };
            let baseline = match &reference.0 {
                Target::Plane(g) => g.surface(stock)?,
                Target::Points(t) => t.clone(),
            };
            saved.reference = Some(reference);
            let surface = forms.alter(baseline.clone(), false)?;
            (baseline, surface)
        };
        let h1 = hill.is_some() || saved.h1_raster(stock);
        let mut empty = saved.clone();
        empty.reference = None;
        let (target, origin) = if empty == Forms::default() {
            saved
                .reference
                .clone()
                .unwrap_or_else(|| (Target::Points(surface.clone()), None))
        } else {
            (Target::Points(surface.clone()), None)
        };
        let calc = Calculation::build(stock, &target)?;
        let mut site = base.clone();
        site.show_land = true;
        if let Some(h) = &forms.hang {
            site.datum = h.variante().eg;
        }
        site.work = Some(Box::new(Work {
            version: VER,
            source: code(stock),
            design: target,
            origin,
            forms: (empty != Forms::default()).then(|| Box::new(saved)),
            interval: base.work.as_ref().map_or(0.5, |w| w.interval),
            lines: base.work.as_ref().is_some_and(|w| w.lines),
            display: Stage::Earth,
            design_3d: true,
            totals: calc.result.totals,
        }));
        let tin = surface.triangulate()?;
        let mut wall = vec![];
        for m in &forms.wall {
            wall.extend(m.build(&surface, &tin)?);
        }
        wall.extend(forms.garten_koerper(&surface, &tin)?); // LAND-09
        let dig = grube::group(&forms.pit, &surface, &tin, site.datum)?;
        forms.bauten_pruefen(&surface, &tin, site.datum)?;
        let (soil, bills) = phasen::analyse(forms, stock, dig.as_ref())?;
        let stand = verkehr::Stand::neu(forms, &surface, &tin)?;
        let belaege = verkehr::belag::Belaege::neu(h1, forms, &stand);
        let bild = forms.garten_bild(&surface, &stand); // LAND-09
        let terrain = tin
            .iter()
            .flat_map(|&tri| {
                let ganz = surface.xyz(tri);
                let sonst = belaege.farbe(ganz).unwrap_or([161, 193, 157]);
                let teile = bild.teilen(ganz).into_iter();
                teile.map(move |(v, rgb)| Facet {
                    rgb: rgb.unwrap_or(sonst),
                    v,
                })
            })
            .collect();
        let offen = baugrube::offen(
            forms,
            stock,
            &surface,
            &tin,
            dig.as_ref(),
            &bills,
            site.datum,
        )?;
        Ok(Self {
            offen,
            ansprechbar: grund.points.len() + forms.nodes.len(),
            gekoppelt: forms.hang_punkte(&surface, grund.points.len() + forms.nodes.len()),
            verkehr: stand,
            grund,
            hill: hill.is_some(),
            site,
            surface,
            terrain,
            tin,
            dig,
            soil,
            bills,
            wall,
        })
    }
}
