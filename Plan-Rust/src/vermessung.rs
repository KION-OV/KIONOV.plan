//! Lokales Arbeitskoordinatensystem und ebene, metrische Landeskoordinaten.
//! Die Zeichnung verwendet X nach rechts und Y nach unten. Der Weltbezug
//! wird ausschließlich an Ein- und Ausgängen angewandt. Die Kamera und
//! die exakten Bauteilkoordinaten bleiben dadurch unverändert.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) mod dialog;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
type Result<T> = std::result::Result<T, String>;
pub(crate) type P = [f64; 3];
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placement {
    /// X, Y, Z in lokalen Metern am Bezugspunkt.
    pub local: P,
    /// E, N, H in Metern am gleichen Bezugspunkt.
    pub grid: P,
    /// Winkel im Gradmaß der positiven, lokalen X-Achse, von Ost nach Nord.
    pub angle: f64,
    /// Horizontaler Faktor vom lokalen Meter zum Gittermeter. Z bleibt metrisch.
    pub scale: f64,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            local: [0.; 3],
            grid: [0.; 3],
            angle: 0.,
            scale: 1.,
        }
    }
}
fn valid(p: P, max: f64) -> bool {
    p[0].abs() <= max && p[1].abs() <= max && p[2].abs() <= 100_000.
}
fn text(s: &str, n: usize) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= n
        && !s.chars().any(|c| {
            c.is_control() || matches!(c,';'|'"'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        && !s.starts_with(['=', '+', '-', '@'])
}
impl Placement {
    pub(crate) fn validate(&self) -> Result<()> {
        if !valid(self.local, 1e7) || !valid(self.grid, 1e8) {
            return Err("Lokalen Ursprung und Landeskoordinaten in Metern prüfen.".into());
        }
        if !(0.9..=1.1).contains(&self.scale) || !(-360.0..=360.0).contains(&self.angle) {
            return Err("Winkel in Grad und horizontalen Faktor zwischen 0,9 und 1,1 prüfen. Ausschließlich Meter verwenden.".into());
        }
        Ok(())
    }
    pub(crate) fn axes(self) -> [f64; 2] {
        let (s, c) = self.angle.to_radians().sin_cos();
        [c, s]
    }
    pub(crate) fn map(self, p: P) -> P {
        let [c, s] = self.axes();
        let [x, y, z] = std::array::from_fn(|i| p[i] - self.local[i]);
        [
            self.grid[0] + self.scale * (x * c + y * s),
            self.grid[1] + self.scale * (x * s - y * c),
            self.grid[2] + z,
        ]
    }
    pub(crate) fn inverse(self, p: P) -> P {
        let [c, s] = self.axes();
        let [e, n, h] = std::array::from_fn(|i| p[i] - self.grid[i]);
        [
            self.local[0] + (e * c + n * s) / self.scale,
            self.local[1] + (e * s - n * c) / self.scale,
            self.local[2] + h,
        ]
    }
    fn relative(self, p: &Pair) -> P {
        let q = self.map(p.local);
        std::array::from_fn(|i| (q[i] - p.grid[i]) * 1000.)
    }
    fn horizontal(self, p: &Pair) -> f64 {
        let [e, n, _] = self.relative(p);
        e.hypot(n)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Role {
    Tie,
    Control,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pair {
    pub name: String,
    pub role: Role,
    pub local: P,
    pub grid: P,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub(crate) enum Source {
    #[default]
    Manual,
    Ties,
    Example,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct System {
    pub crs: String,
    pub height: String,
    pub evidence: String,
    /// Winkel vom Gitternord im Uhrzeigersinn zum geografischen Norden.
    /// Unbekannt ist ausdrücklich etwas anderes als null Grad.
    pub convergence: Option<f64>,
    pub placement: Placement,
    pub pairs: Vec<Pair>,
    pub source: Source,
}
fn check_pairs(pairs: &[Pair]) -> Result<()> {
    if pairs.len() > 2048 {
        return Err("Höchstens 2.048 Vermessungspunkte je Gebäude verwenden.".into());
    }
    let mut names = BTreeSet::new();
    for p in pairs {
        if !text(&p.name, 64) || !names.insert(p.name.to_lowercase()) {
            return Err("Für jeden Punkt eine eigene Nummer oder Bezeichnung verwenden.".into());
        }
        if !valid(p.local, 1e7) || !valid(p.grid, 1e8) {
            return Err(format!("Koordinaten von „{}“ in Metern prüfen.", p.name));
        }
    }
    // Ein Kontrollpunkt darf nicht lediglich ein anders benannter Passpunkt sein.
    let mut local = BTreeSet::new();
    let mut grid = BTreeSet::new();
    let mm = |p: P| p.map(|n| (n * 1000.).round() as i64);
    for p in pairs {
        if !local.insert(mm(p.local)) || !grid.insert(mm(p.grid)) {
            return Err(format!("„{}“ verwendet eine bereits belegte Koordinate. Für die Kontrolle einen eigenen Punkt wählen.",p.name));
        }
    }
    Ok(())
}
/// Zunächst in beiden Systemen zentrieren. Die Translation wird so von der
/// Bestimmung von Drehung und Maßstab getrennt. Nur bezeichnete Passpunkte.
fn fit(pairs: &[Pair]) -> Result<Placement> {
    check_pairs(pairs)?;
    let v = pairs
        .iter()
        .filter(|p| p.role == Role::Tie)
        .collect::<Vec<_>>();
    if v.len() < 2 {
        return Err("Mindestens zwei getrennte Passpunkte eintragen. Kontrollpunkte bleiben außerhalb der Anpassung.".into());
    }
    let n = v.len() as f64;
    let mean = |p: fn(&Pair) -> P| {
        std::array::from_fn::<_, 3, _>(|i| {
            let first = p(v[0])[i];
            first + v.iter().map(|q| p(q)[i] - first).sum::<f64>() / n
        })
    };
    let local = mean(|p| p.local);
    let grid = mean(|p| p.grid);
    let mut a = 0.;
    let mut b = 0.;
    let mut den = 0.;
    let mut reach = 0_f64;
    for p in v {
        let x = p.local[0] - local[0];
        let y = p.local[1] - local[1];
        let e = p.grid[0] - grid[0];
        let north = p.grid[1] - grid[1];
        a += x * e - y * north;
        b += x * north + y * e;
        den += x * x + y * y;
        reach = reach.max(x.hypot(y))
    }
    if reach < 0.25 || den <= 1e-10 {
        return Err(
            "Die Passpunkte liegen zu eng beieinander. Eine längere Basis verwenden.".into(),
        );
    }
    let r = Placement {
        local,
        grid,
        angle: b.atan2(a).to_degrees(),
        scale: a.hypot(b) / den,
    };
    r.validate()?;
    Ok(r)
}
impl System {
    /// Richtung im rechtshändigen Koordinatensystem für die IFC-Ausgabe.
    pub(crate) fn true_north(&self) -> Option<[f64; 2]> {
        let (s, c) = (self.placement.angle + self.convergence?)
            .to_radians()
            .sin_cos();
        Some([s, c])
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if !text(&self.crs, 96) || !text(&self.height, 96) || !text(&self.evidence, 180) {
            return Err("Koordinatensystem, Höhenbezug und Quelle der Vermessung angeben.".into());
        }
        let crs = self.crs.to_ascii_uppercase();
        if crs.starts_with("EPSG")
            && (!crs.strip_prefix("EPSG:").is_some_and(|s| {
                s.len() >= 4 && s.len() <= 8 && s.chars().all(|v| v.is_ascii_digit())
            }) || matches!(
                crs.as_str(),
                "EPSG:4326" | "EPSG:4258" | "EPSG:4979" | "EPSG:4978"
            ))
        {
            return Err("Projiziertes, metrisches Koordinatensystem angeben. Breiten- und Längengrade sind keine Gitterkoordinaten.".into());
        }
        if self
            .convergence
            .is_some_and(|n| !(-180.0..=180.0).contains(&n))
        {
            return Err("Nordabweichung als Winkel zwischen −180° und +180° angeben.".into());
        }
        self.placement.validate()?;
        check_pairs(&self.pairs)?;
        if self.source == Source::Ties {
            let expected = fit(&self.pairs)?;
            if (self.placement.scale - expected.scale).abs() > 1e-10
                || (self.placement.angle - expected.angle).abs() > 1e-8
                || (0..3).any(|i| {
                    (self.placement.local[i] - expected.local[i]).abs() > 1e-7
                        || (self.placement.grid[i] - expected.grid[i]).abs() > 1e-7
                })
            {
                return Err("Passpunkte oder Transformation geändert. Bezug neu berechnen oder auf manuelle Eingabe wechseln.".into());
            }
        }
        Ok(())
    }
    fn residuals(&self, role: Role) -> (usize, f64, f64) {
        let mut count = 0;
        let mut max_h = 0_f64;
        let mut max_v = 0_f64;
        for q in &self.pairs {
            if q.role == role {
                count += 1;
                max_h = max_h.max(self.placement.horizontal(q));
                max_v = max_v.max(self.placement.relative(q)[2].abs())
            }
        }
        (count, max_h, max_v)
    }
}
pub(crate) const COLUMNS: &str = "Punkt;Rolle;X_m;Y_m;Z_m;Ost_m;Nord_m;Hoehe_m";
fn parse_decimal(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}
fn parse_pairs(s: &str) -> Result<Vec<Pair>> {
    if s.len() > 1024 * 1024 {
        return Err("Die Punktliste ist größer als 1 MiB.".into());
    }
    let mut list = Vec::new();
    for (i, line) in s.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || i == 0 && line == COLUMNS {
            continue;
        }
        let mut f = line.split(';').map(str::trim);
        let id = f.next().unwrap();
        let err = || {
            format!(
                "Zeile {} · Name, Pass oder Kontrolle und sechs Zahlen in Metern angeben.",
                i + 1
            )
        };
        let role = match f.next() {
            Some("Pass") => Role::Tie,
            Some("Kontrolle") => Role::Control,
            _ => return Err(err()),
        };
        let mut p = [0.; 6];
        for q in &mut p {
            *q = f.next().and_then(parse_decimal).ok_or_else(err)?;
        }
        if f.next().is_some() || list.len() >= 2048 {
            return Err(err());
        }
        list.push(Pair {
            name: id.into(),
            role,
            local: [p[0], p[1], p[2]],
            grid: [p[3], p[4], p[5]],
        });
    }
    check_pairs(&list)?;
    Ok(list)
}
fn row(v: &Pair) -> String {
    let [x, y, z] = v.local;
    let [e, n, h] = v.grid;
    format!(
        "{};{};{x};{y};{z};{e};{n};{h}",
        v.name,
        if v.role == Role::Tie {
            "Pass"
        } else {
            "Kontrolle"
        }
    )
}
impl System {
    pub(crate) fn exact_ifc(&self) -> bool {
        (self.placement.scale - 1.).abs() <= 1e-12
    }
    fn recalculate(&mut self) -> Result<()> {
        let r = fit(&self.pairs)?;
        self.placement = r;
        self.source = Source::Ties;
        Ok(())
    }
    fn csv(&self) -> String {
        let mut rows = vec![COLUMNS.to_owned()];
        rows.extend(self.pairs.iter().map(row));
        rows.join("\r\n") + "\r\n"
    }
    pub(crate) fn report(&self) -> Result<Vec<(String, Vec<u8>)>> {
        self.validate()?;
        let mut report=String::from("Punkt;Rolle;Ost_berechnet_m;Nord_berechnet_m;Hoehe_berechnet_m;dE_mm;dN_mm;dH_mm;Lage_mm\r\n");
        for v in &self.pairs {
            let [e, n, h] = self.placement.map(v.local);
            let [a, b, c] = self.placement.relative(v);
            report.push_str(&format!(
                "{};{};{e:.6};{n:.6};{h:.6};{a:.3};{b:.3};{c:.3};{:.3}\r\n",
                v.name,
                if v.role == Role::Tie {
                    "Pass"
                } else {
                    "Kontrolle"
                },
                a.hypot(b)
            ));
        }
        let params = serde_json::json!({"version":1,"bezug":self,"lokal":["X rechts","Y unten","Z oben"],"gitter":["E","N","H"],"einheit":"m","winkel":"positive lokale X-Achse, von Gitterost gegen den Uhrzeigersinn in Grad","konvergenz":"von Gitternord im Uhrzeigersinn nach geografisch Nord in Grad","ursprung":self.placement.map([0.;3]),"ifc4_konversion":self.exact_ifc(),"hoehenfaktor":1,"differenz":"berechnet minus beobachtet in mm","kontrolle":"Unabhängige Vergleichspunkte. Keine Vermessungsfreigabe."});
        Ok(vec![
            (
                "Vermessung.json".into(),
                serde_json::to_vec_pretty(&params).map_err(|e| e.to_string())?,
            ),
            (
                "Pass-und-Kontrollpunkte.csv".into(),
                self.csv().into_bytes(),
            ),
            ("Abweichungen.csv".into(), report.into_bytes()),
        ])
    }
    pub(crate) fn example() -> Self {
        let rows="P1;Pass;5;3;1;670000;5160000;262\nP2;Pass;13;9;1.4;670010;5160000;262.4\nP3;Pass;11;-5;2;670000;5160010;263\nK1;Kontrolle;19;1;1;670010.003;5160010.004;262.002\nK2;Kontrolle;-3;-3;0;669990;5160000;261";
        let pairs = parse_pairs(rows).unwrap();
        let placement = fit(&pairs).unwrap();
        Self {
            crs: "Beispielgitter M1".into(),
            height: "Lokale Beispielhöhe".into(),
            evidence: "Synthetische Messreihe P1–P3, K1 und K2".into(),
            convergence: Some(-2.2),
            pairs,
            placement,
            source: Source::Example,
        }
    }
}
impl crate::app::Plan {
    fn apply_coordinates(&mut self, saved: &Option<System>, draft: Option<System>) -> Result<()> {
        if &self.book.coordinates != saved || self.proposal.is_some() || self.job.is_some() {
            return Err(
                "Der Projektbezug hat sich geändert oder eine Planänderung ist offen. Neu prüfen."
                    .into(),
            );
        }
        if let Some(q) = &draft {
            q.validate()?
        }
        let mut next = self.book.clone();
        next.coordinates = draft;
        self.try_commit_all(self.doc.clone(), next, false)
    }
}
