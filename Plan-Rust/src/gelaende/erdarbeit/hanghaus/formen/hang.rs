//! LAND-05 · Gebäude und Freiflächen am Hang koppeln.
//!
//! Ein [`Anschluss`] fasst Geländepunkte an Eingang, Keller, Lichtschacht,
//! Terrasse, Hof oder Straße zusammen. Seine Höhe folgt dem EG, ist fest oder
//! bleibt, wie sie ist. Ein [`Uebergang`] verbindet zwei Anschlüsse mit
//! gleichmäßigem Gefälle. Jede [`Variante`] speichert nur diese Eingaben, das
//! Gelände entsteht daraus neu. Messung, Grundstücksgrenze und gesperrte
//! Punkte ändert keine Variante.
use super::*;
use std::collections::HashSet;
pub(super) mod beispiel;
pub(crate) mod fachauftrag;
#[cfg(test)]
mod tests;
pub(super) mod vergleich;
pub(super) mod vorgang;

pub(super) const ANSCHLUESSE: usize = 32;
pub(super) const UEBERGAENGE: usize = 32;
pub(super) const VARIANTEN: usize = 8;
const GESPERRT: usize = 1000;
/// Bis zu dieser Abweichung gelten zwei Höhen als gleich.
pub(super) const GLEICH: f64 = 0.0005;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Art {
    Eingang,
    Keller,
    Lichtschacht,
    Terrasse,
    Hof,
    Strasse,
}
impl Art {
    pub const ALLE: [Self; 6] = [
        Self::Eingang,
        Self::Keller,
        Self::Lichtschacht,
        Self::Terrasse,
        Self::Hof,
        Self::Strasse,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Eingang => "Eingang",
            Self::Keller => "Keller",
            Self::Lichtschacht => "Lichtschacht",
            Self::Terrasse => "Terrasse",
            Self::Hof => "Hof",
            Self::Strasse => "Straße",
        }
    }
    /// Bauteil, dessen Höhe am Anschluss zählt.
    pub fn bauteil(self) -> &'static str {
        match self {
            Self::Eingang => "Schwelle",
            Self::Keller => "Kellerboden",
            Self::Lichtschacht => "Oberkante Lichtschacht",
            Self::Terrasse => "Belag Terrasse",
            Self::Hof => "Boden am Hof",
            Self::Strasse => "Straßenrand",
        }
    }
}
/// Woran sich die Höhe eines Anschlusses hält.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(super) enum Kopplung {
    /// Folgt dem EG mit festem Versatz.
    Haus { versatz: f64 },
    /// Absolute Höhe, unabhängig vom Haus.
    Fest { hoehe: f64 },
    /// Behält die Höhe des Ausgangsstands, zum Beispiel am Straßenrand.
    Unveraendert {},
}
impl Kopplung {
    pub fn hoehe(self, eg: f64) -> Option<f64> {
        match self {
            Self::Haus { versatz } => Some(eg + versatz),
            Self::Fest { hoehe } => Some(hoehe),
            Self::Unveraendert {} => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Anschluss {
    pub name: String,
    pub art: Art,
    /// Ein Punkt, eine Kante oder ein Ring. Die ersten beiden Punkte bilden
    /// die Anschlusskante am Bauteil.
    pub punkte: Vec<usize>,
    /// Höhe des Bauteils über dem EG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bauteil: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Uebergang {
    pub von: usize,
    pub nach: usize,
    /// Eigener Höchstwert in Prozent. Keine Normvorgabe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoechstens: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lage {
    pub kopplung: Kopplung,
    /// Prozent von der Anschlusskante weg, positiv bergab.
    pub gefaelle: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Variante {
    pub name: String,
    /// Höhe des EG ±0,00 im Bezugssystem des Geländes.
    pub eg: f64,
    /// Eine Lage je Anschluss, in derselben Reihenfolge.
    pub lagen: Vec<Lage>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hang {
    pub anschluesse: Vec<Anschluss>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uebergaenge: Vec<Uebergang>,
    /// Punkte, deren Höhe in allen Varianten gleich bleibt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gesperrt: BTreeMap<usize, f64>,
    pub varianten: Vec<Variante>,
    pub aktiv: usize,
    /// Nur H1: Die künstlichen Rasterlinien galten beim Anlegen nicht mehr.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ohne_raster: bool,
}

/// Ausgangsnetz, wenn noch keines gespeichert ist. Das Beispiel H1 leitet sein
/// Netz sonst aus der EG-Höhe ab. Mit Anschlüssen gilt sein aktueller Stand.
pub(super) fn grundlage(base: &Site, forms: &Forms) -> R<(Target, Option<Trace>)> {
    if let Some(cm) = base.hill_cm() {
        let mut t = design(cm)?;
        if forms.hang.as_ref().is_some_and(|h| h.ohne_raster) {
            t.breaks.clear();
        }
        return Ok((Target::Points(t), None));
    }
    Ok(match &base.work {
        Some(w) => (w.design.clone(), w.origin.clone()),
        None => (
            Target::Points(base.land.clone().ok_or("Bestand fehlt.")?),
            None,
        ),
    })
}
pub(super) fn mm(z: f64) -> f64 {
    (z * 1000.).round() / 1000.
}
/// Lot auf die Gerade durch zwei Punkte. Ohne Kante der Abstand zum Punkt.
pub(super) fn lot(p: Pt, [a, b]: [Pt; 2]) -> f64 {
    let (d, q) = (b - a, p - a);
    let len = a.dist(b);
    if len < 1e-9 {
        return a.dist(p);
    }
    ((d.x * q.y - d.y * q.x) / len).abs()
}
/// Nächster Ort auf der Strecke als Anteil von a nach b.
fn anteil(p: Pt, [a, b]: [Pt; 2]) -> f64 {
    let (d, q) = (b - a, p - a);
    let l2 = d.x * d.x + d.y * d.y;
    if l2 < 1e-18 {
        return 0.;
    }
    ((d.x * q.x + d.y * q.y) / l2).clamp(0., 1.)
}
impl Anschluss {
    pub fn kante(&self) -> [usize; 2] {
        [
            self.punkte[0],
            *self.punkte.get(1).unwrap_or(&self.punkte[0]),
        ]
    }
    pub fn kanten(&self) -> Vec<[usize; 2]> {
        let v = &self.punkte;
        match v.len() {
            0..=2 => vec![self.kante()],
            n => (0..n).map(|i| [v[i], v[(i + 1) % n]]).collect(),
        }
    }
    pub fn ring(&self, t: &Terrain) -> Vec<Pt> {
        self.punkte.iter().map(|&k| t.points[k].p).collect()
    }
    /// Alle Punkte des Anschlusses, bei einer Fläche auch die inneren.
    pub fn umfang(&self, t: &Terrain, bis: usize) -> Vec<usize> {
        if self.punkte.len() < 3 {
            return self.punkte.clone();
        }
        let ring = self.ring(t);
        (0..bis.min(t.points.len()))
            .filter(|k| self.punkte.contains(k) || terrain::inside(t.points[*k].p, &ring))
            .collect()
    }
}

/// Streifen zwischen den nächstgelegenen Kanten zweier Anschlüsse.
#[derive(Clone, Copy, Debug)]
pub(super) struct Korridor {
    pub von: [usize; 2],
    pub nach: [usize; 2],
}
impl Korridor {
    fn neu(t: &Terrain, a: &Anschluss, b: &Anschluss) -> Self {
        let p = |k: usize| t.points[k].p;
        let weite = |x: [usize; 2], y: [usize; 2]| {
            ((p(x[0]) + p(x[1])) * 0.5).dist((p(y[0]) + p(y[1])) * 0.5)
        };
        let mut beste = (f64::INFINITY, a.kante(), b.kante());
        for x in a.kanten() {
            for y in b.kanten() {
                let d = weite(x, y);
                if d < beste.0 - 1e-9 {
                    beste = (d, x, y);
                }
            }
        }
        let (_, von, mut nach) = beste;
        let gerade = p(von[0]).dist(p(nach[0])) + p(von[1]).dist(p(nach[1]));
        let quer = p(von[0]).dist(p(nach[1])) + p(von[1]).dist(p(nach[0]));
        if quer < gerade {
            nach.reverse();
        }
        Self { von, nach }
    }
    pub fn ring(&self, t: &Terrain) -> [Pt; 4] {
        [self.von[0], self.von[1], self.nach[1], self.nach[0]].map(|k| t.points[k].p)
    }
    /// Höhe auf der gleichmäßig geneigten Fläche zwischen beiden Kanten.
    fn hoehe(&self, t: &Terrain, p: Pt, z: impl Fn(usize) -> f64) -> f64 {
        let auf = |e: [usize; 2]| {
            let o = e.map(|k| t.points[k].p);
            let u = anteil(p, o);
            let ort = o[0] + (o[1] - o[0]) * u;
            (ort.dist(p), z(e[0]) + (z(e[1]) - z(e[0])) * u)
        };
        let ((da, za), (db, zb)) = (auf(self.von), auf(self.nach));
        if da + db < 1e-9 {
            za
        } else {
            za + (zb - za) * (da / (da + db))
        }
    }
}

fn name_pruefen(was: &str, name: &str) -> R<()> {
    if name.trim().is_empty()
        || name.trim() != name
        || name.chars().count() > 40
        || name.chars().any(char::is_control)
    {
        return Err(format!("{was} · Einen Namen mit 1 bis 40 Zeichen angeben."));
    }
    Ok(())
}
impl Hang {
    pub fn neu(eg: f64, ohne_raster: bool) -> Self {
        Self {
            anschluesse: vec![],
            uebergaenge: vec![],
            gesperrt: BTreeMap::new(),
            varianten: vec![Variante {
                name: "Ausgang".into(),
                eg,
                lagen: vec![],
            }],
            aktiv: 0,
            ohne_raster,
        }
    }
    pub fn variante(&self) -> &Variante {
        &self.varianten[self.aktiv]
    }
    pub fn anschluss(&self, name: &str) -> R<usize> {
        self.anschluesse
            .iter()
            .position(|a| a.name == name.trim())
            .ok_or_else(|| format!("Den Anschluss „{name}“ gibt es nicht."))
    }
    pub fn variante_mit(&self, name: &str) -> R<usize> {
        self.varianten
            .iter()
            .position(|v| v.name == name.trim())
            .ok_or_else(|| format!("Die Variante „{name}“ gibt es nicht."))
    }
    fn pruefen(&self, t: &Terrain) -> R<()> {
        let n = t.points.len();
        if self.anschluesse.len() > ANSCHLUESSE
            || self.uebergaenge.len() > UEBERGAENGE
            || self.varianten.len() > VARIANTEN
            || self.gesperrt.len() > GESPERRT
        {
            return Err(format!("Höchstens {ANSCHLUESSE} Anschlüsse, {UEBERGAENGE} Übergänge, {VARIANTEN} Varianten und {GESPERRT} gesperrte Punkte."));
        }
        if self.aktiv >= self.varianten.len() {
            return Err("Die gewählte Höhenvariante fehlt.".into());
        }
        let mut namen = HashSet::new();
        for a in &self.anschluesse {
            name_pruefen("Anschluss", &a.name)?;
            if !namen.insert(a.name.to_lowercase()) {
                return Err(format!("Den Anschluss „{}“ gibt es zweimal.", a.name));
            }
            let ids = a.punkte.iter().collect::<HashSet<_>>();
            if !(1..=64).contains(&a.punkte.len())
                || ids.len() != a.punkte.len()
                || a.punkte.iter().any(|&k| k >= n)
            {
                return Err(format!(
                    "{} · 1 bis 64 verschiedene Geländepunkte angeben.",
                    a.name
                ));
            }
            if a.punkte.len() > 2 {
                platte::pruefe(&a.ring(t)).map_err(|e| format!("{} · {e}", a.name))?;
            }
            if a.bauteil.is_some_and(|z| !z.is_finite() || z.abs() > 100.) {
                return Err(format!("{} · Höhe des Bauteils prüfen.", a.name));
            }
        }
        let mut paare = HashSet::new();
        for u in &self.uebergaenge {
            let m = self.anschluesse.len();
            if u.von == u.nach
                || u.von >= m
                || u.nach >= m
                || !paare.insert((u.von.min(u.nach), u.von.max(u.nach)))
            {
                return Err("Ein Übergang verbindet zwei verschiedene Anschlüsse, jedes Paar nur einmal.".into());
            }
            if u.hoechstens.is_some_and(|p| !(0.0..=100.).contains(&p)) {
                return Err("Den Höchstwert eines Übergangs zwischen 0 und 100 % angeben.".into());
            }
        }
        let mut namen = HashSet::new();
        for v in &self.varianten {
            name_pruefen("Variante", &v.name)?;
            if !namen.insert(v.name.to_lowercase()) {
                return Err(format!("Die Variante „{}“ gibt es zweimal.", v.name));
            }
            if !v.eg.is_finite() || v.eg.abs() > 10_000. || v.lagen.len() != self.anschluesse.len()
            {
                return Err(format!("Variante „{}“ · EG-Höhe prüfen.", v.name));
            }
            for (l, a) in v.lagen.iter().zip(&self.anschluesse) {
                let gut = match l.kopplung {
                    Kopplung::Haus { versatz } => versatz.is_finite() && versatz.abs() <= 100.,
                    Kopplung::Fest { hoehe } => hoehe.is_finite() && hoehe.abs() <= 1e5,
                    Kopplung::Unveraendert {} => true,
                };
                if !gut || !l.gefaelle.is_finite() || l.gefaelle.abs() > 50. {
                    return Err(format!(
                        "{} in „{}“ · Höhe und Gefälle bis ±50 % prüfen.",
                        a.name, v.name
                    ));
                }
            }
        }
        if self
            .gesperrt
            .iter()
            .any(|(&k, z)| k >= n || !z.is_finite() || z.abs() > 1e5)
        {
            return Err("Ein gesperrter Punkt fehlt im Gelände.".into());
        }
        Ok(())
    }
    pub fn korridor(&self, t: &Terrain, u: &Uebergang) -> Korridor {
        Korridor::neu(t, &self.anschluesse[u.von], &self.anschluesse[u.nach])
    }
    /// Höhen aller Punkte, die zu einem Anschluss oder Übergang gehören.
    /// `hilfspunkte` hält eine Bearbeitungsgrenze fest.
    fn sollhoehen(&self, t: &Terrain, hilfspunkte: &HashSet<usize>) -> R<BTreeMap<usize, f64>> {
        let v = self.variante();
        let code = |k: usize| t.points[k].code.as_str();
        let mut soll = BTreeMap::<usize, (f64, usize)>::new();
        for (i, (a, l)) in self.anschluesse.iter().zip(&v.lagen).enumerate() {
            let kante = a.kante().map(|k| t.points[k].p);
            let ziel = l.kopplung.hoehe(v.eg);
            for k in a.umfang(t, t.points.len()) {
                if hilfspunkte.contains(&k) && !a.punkte.contains(&k) {
                    continue;
                }
                let n = &t.points[k];
                let z = match ziel {
                    None => self.gesperrt.get(&k).copied().unwrap_or(n.z),
                    Some(z) => mm(z - l.gefaelle / 100. * lot(n.p, kante)),
                };
                if (n.z - z).abs() > GLEICH && ziel.is_some() && boundary(t, n.p) {
                    return Err(format!("{} · Punkt {} liegt auf der Grundstücksgrenze und bleibt fest. Den Anschluss auf „bleibt“ stellen oder nach innen legen.", a.name, code(k)));
                }
                if let Some(g) = self.gesperrt.get(&k).filter(|g| (*g - z).abs() > GLEICH) {
                    return Err(format!("Punkt {} ist auf {} m gesperrt, „{}“ braucht dort {} m. Den Punkt freigeben oder den Anschluss anders legen.", code(k), netz::meter(*g), a.name, netz::meter(z)));
                }
                match soll.get(&k) {
                    Some((alt, j)) if (alt - z).abs() > GLEICH => {
                        return Err(format!(
                            "Punkt {} gehört zu „{}“ mit {} m und zu „{}“ mit {} m.",
                            code(k),
                            self.anschluesse[*j].name,
                            netz::meter(*alt),
                            a.name,
                            netz::meter(z)
                        ));
                    }
                    Some(_) => {}
                    None => {
                        soll.insert(k, (z, i));
                    }
                }
            }
        }
        let mut dazwischen = BTreeMap::<usize, f64>::new();
        for u in &self.uebergaenge {
            let q = self.korridor(t, u);
            let ring = q.ring(t);
            for (k, n) in t.points.iter().enumerate() {
                if !terrain::inside(n.p, &ring)
                    || soll.contains_key(&k)
                    || self.gesperrt.contains_key(&k)
                    || hilfspunkte.contains(&k)
                    || boundary(t, n.p)
                {
                    continue;
                }
                let z = mm(q.hoehe(t, n.p, |k| soll.get(&k).map_or(t.points[k].z, |s| s.0)));
                if dazwischen
                    .insert(k, z)
                    .is_some_and(|alt| (alt - z).abs() > GLEICH)
                {
                    return Err(format!("Punkt {} liegt in zwei Übergängen mit verschiedenen Höhen. Dort einen Anschluss setzen.", code(k)));
                }
            }
        }
        dazwischen.extend(soll.into_iter().map(|(k, (z, _))| (k, z)));
        Ok(dazwischen)
    }
    /// Punkte, deren Höhe ein Anschluss oder Übergang bestimmt.
    fn gekoppelt(&self, t: &Terrain, bis: usize) -> HashSet<usize> {
        let mut v = self
            .anschluesse
            .iter()
            .flat_map(|a| a.umfang(t, bis))
            .collect::<HashSet<_>>();
        for u in &self.uebergaenge {
            let ring = self.korridor(t, u).ring(t);
            v.extend((0..bis).filter(|&k| terrain::inside(t.points[k].p, &ring)));
        }
        v
    }
    /// Ein Planungspunkt entfällt, die folgenden rücken nach.
    pub fn entferne(&mut self, k: usize) {
        let nach = |i: usize| if i > k { i - 1 } else { i };
        for i in self
            .anschluesse
            .iter_mut()
            .flat_map(|a| a.punkte.iter_mut())
        {
            *i = nach(*i);
        }
        self.gesperrt = std::mem::take(&mut self.gesperrt)
            .into_iter()
            .filter(|(i, _)| *i != k)
            .map(|(i, z)| (nach(i), z))
            .collect();
    }
}
impl Forms {
    /// Höhen der gewählten Variante einsetzen. Gesperrte Punkte zuletzt, so
    /// bleiben sie auch gegen Böschungen und Versätze stehen.
    pub(super) fn hang_anwenden(&self, t: &mut Terrain) -> R<()> {
        let Some(h) = &self.hang else {
            return Ok(());
        };
        h.pruefen(t)?;
        for (k, z) in h.sollhoehen(t, &self.festpunkte())? {
            t.points[k].z = z;
        }
        for (&k, &z) in &h.gesperrt {
            t.points[k].z = z;
        }
        Ok(())
    }
    /// Der Höhenbezug des Projekts gehört zur gewählten Variante.
    pub(super) fn hang_bezug(&self, datum: f64) -> R<()> {
        match &self.hang {
            Some(h) if (h.variante().eg - datum).abs() > 1e-9 => {
                Err("Die EG-Höhe gehört zu einer Höhenvariante. In „Gelände in 3D“ unter „Anschlüsse“ ändern.".into())
            }
            _ => Ok(()),
        }
    }
    pub(super) fn hang_punkte(&self, t: &Terrain, bis: usize) -> HashSet<usize> {
        self.hang
            .as_ref()
            .map(|h| h.gekoppelt(t, bis))
            .unwrap_or_default()
    }
    /// Grund, warum ein Punkt nur über die Anschlüsse beweglich ist.
    pub(super) fn hang_sperrt(&self, s: &Study, k: usize) -> Option<&'static str> {
        let h = self.hang.as_ref()?;
        if h.gesperrt.contains_key(&k) {
            Some("ist gesperrt, unter „Anschlüsse“ freigeben")
        } else if s.gekoppelt.contains(&k) {
            Some("gehört zu einem Anschluss oder Übergang, unter „Anschlüsse“ ändern")
        } else {
            None
        }
    }
}

/// Höhen an einem Anschluss, gemessen in der Mitte der Anschlusskante.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Befund {
    pub name: String,
    pub art: Art,
    pub bestand: Option<f64>,
    pub hoehe: f64,
    /// Absolute Höhe des Bauteils.
    pub bauteil: Option<f64>,
}
impl Befund {
    /// Bauteil minus Gelände.
    pub fn absatz(&self) -> Option<f64> {
        self.bauteil.map(|b| b - self.hoehe)
    }
    /// Lesbare Folge und ob sie Aufmerksamkeit braucht.
    pub fn urteil(&self) -> Option<(String, bool)> {
        let d = self.absatz()?;
        let cm = |d: f64| {
            format!("{:.1} cm", d.abs() * 100.)
                .replace(".0 ", " ")
                .replace('.', ",")
        };
        let unten = d < -GLEICH;
        Some(match self.art {
            Art::Strasse => return None,
            Art::Keller if unten => (
                format!("Kellerboden {} m unter Gelände", netz::meter(-d)),
                false,
            ),
            Art::Keller => (
                format!("Kellerboden {} m über Gelände", netz::meter(d)),
                false,
            ),
            Art::Lichtschacht if unten => (
                format!("Oberkante {} unter Gelände, Wasser kann hineinlaufen", cm(d)),
                true,
            ),
            Art::Lichtschacht => (format!("Oberkante {} über Gelände", cm(d)), false),
            _ if unten => (
                format!("Gelände {} über {}", cm(d), self.art.bauteil()),
                true,
            ),
            _ if d <= GLEICH => ("Stufenlos".into(), false),
            _ => (format!("Absatz {} zum Haus", cm(d)), false),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Neigung {
    pub name: String,
    pub laenge: f64,
    pub von: f64,
    pub nach: f64,
    /// Größter Betrag entlang der Achse und der beiden Seiten.
    pub steilste: f64,
    pub hoechstens: Option<f64>,
}
impl Neigung {
    /// Mittleres Gefälle in Prozent, negativ bergab.
    pub fn prozent(&self) -> f64 {
        if self.laenge < 1e-6 {
            0.
        } else {
            100. * (self.nach - self.von) / self.laenge
        }
    }
    pub fn ueberschritten(&self) -> bool {
        self.hoechstens.is_some_and(|h| self.steilste > h + 0.005)
    }
}
impl Study {
    pub(super) fn hang(&self) -> Option<&Hang> {
        self.site.work.as_ref()?.forms.as_ref()?.hang.as_deref()
    }
    pub(super) fn befunde(&self) -> R<Vec<Befund>> {
        let Some(h) = self.hang() else {
            return Ok(vec![]);
        };
        let stock = self.site.land.as_ref().ok_or("Bestand fehlt.")?;
        let tin = stock.triangulate()?;
        let eg = h.variante().eg;
        Ok(h.anschluesse
            .iter()
            .map(|a| {
                let [p, q] = a.kante().map(|k| &self.surface.points[k]);
                Befund {
                    name: a.name.clone(),
                    art: a.art,
                    bestand: stock.height(&tin, (p.p + q.p) * 0.5),
                    hoehe: (p.z + q.z) / 2.,
                    bauteil: a.bauteil.map(|b| eg + b),
                }
            })
            .collect())
    }
    pub(super) fn neigungen(&self) -> R<Vec<Neigung>> {
        let Some(h) = self.hang() else {
            return Ok(vec![]);
        };
        let t = &self.surface;
        h.uebergaenge
            .iter()
            .map(|u| {
                let q = h.korridor(t, u);
                let [a, b] = [q.von, q.nach].map(|e| e.map(|k| &t.points[k]));
                let (ma, mb) = ((a[0].p + a[1].p) * 0.5, (b[0].p + b[1].p) * 0.5);
                let mut steilste = 0_f64;
                for (p, r) in [(a[0].p, b[0].p), (ma, mb), (a[1].p, b[1].p)] {
                    if p.dist(r) >= 0.001 {
                        steilste = steilste.max(abfrage::profil(t, &self.tin, &[p, r])?.steilste());
                    }
                }
                Ok(Neigung {
                    name: format!(
                        "{} → {}",
                        h.anschluesse[u.von].name, h.anschluesse[u.nach].name
                    ),
                    laenge: ma.dist(mb),
                    von: (a[0].z + a[1].z) / 2.,
                    nach: (b[0].z + b[1].z) / 2.,
                    steilste,
                    hoechstens: u.hoechstens,
                })
            })
            .collect()
    }
}
