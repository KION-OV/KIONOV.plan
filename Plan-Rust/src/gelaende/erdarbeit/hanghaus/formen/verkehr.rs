//! LAND-08 · Erschließung und Verkehrsflächen im Gelände.
//!
//! Eine [`Strecke`] führt als Achse mit [`Knoten`] vom Straßenrand zur Garage
//! oder zum Eingang. Jeder Knoten nennt Breite, Kurvenradius, Höhe und
//! Quergefälle. Die Enden liegen auf dem Gelände, dazwischen verteilt sich das
//! Gefälle gleichmäßig. Ändert sich die Schwelle oder ein Anschluss aus
//! LAND-05, entsteht das Längsprofil daraus neu. Rampen mit Podesten rechnet
//! BIM-16, Grenzwerte für stufenlose Wege kommen aus der Barrierefreiheit.
//! Das Modul enthält keine Normwerte.
use super::*;
use crate::barrierefrei::Form;
pub(super) mod achse;
pub(in crate::gelaende) mod belag;
pub(super) mod beispiel;
mod einbau;
pub(crate) mod fachauftrag;
pub(super) mod pruefung;
pub(super) mod schlepp;
#[cfg(test)]
mod tests;
pub(super) mod vorgang;
use achse::Achse;

pub(super) const STRECKEN: usize = 12;
pub(super) const KNOTEN: usize = 24;
pub(super) const STELLPLAETZE: usize = 40;
pub(super) const FLAECHEN: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Nutzung {
    Fahrt,
    Gang,
}
impl Nutzung {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Fahrt => "Zufahrt",
            Self::Gang => "Weg",
        }
    }
}
/// Ausführung bis zum nächsten Knoten.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art")]
pub(super) enum Bauart {
    #[default]
    Belag,
    /// Größte Lauflänge und Podestlänge in Metern.
    Rampe { lauf: f64, podest: f64 },
    Treppe { stufen: u32 },
}
fn belag(b: &Bauart) -> bool {
    *b == Bauart::Belag
}
fn null(x: &f64) -> bool {
    *x == 0.
}
fn wahr() -> bool {
    true
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Knoten {
    pub x: f64,
    pub y: f64,
    pub breite: f64,
    #[serde(default, skip_serializing_if = "null")]
    pub radius: f64,
    /// Absolute Höhe der Achse. Ohne Angabe liegt ein Ende auf dem Gelände,
    /// dazwischen ist das Gefälle gleichmäßig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Prozent, positiv nach rechts in Laufrichtung bergab. An einem Ende ohne
    /// eigene Höhe gilt das Gelände.
    #[serde(default, skip_serializing_if = "null")]
    pub quer: f64,
    #[serde(default, skip_serializing_if = "belag")]
    pub weiter: Bauart,
}
impl Knoten {
    pub fn neu(x: f64, y: f64, breite: f64) -> Self {
        Self {
            x,
            y,
            breite,
            radius: 0.,
            hoehe: None,
            quer: 0.,
            weiter: Bauart::Belag,
        }
    }
    pub fn ort(&self) -> Pt {
        Pt::new(self.x, self.y)
    }
}
/// Höhen der Bordsteine in Metern. Am Anfang liegt die Fahrbahn der Straße um
/// dieses Maß tiefer als die Strecke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Borde {
    pub anfang: f64,
    pub links: f64,
    pub rechts: f64,
}
/// Höhe, die am Ende der Strecke zu erreichen ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "an", deny_unknown_fields)]
pub(super) enum Schwelle {
    /// Bauteil eines Anschlusses aus LAND-05.
    Anschluss { name: String },
    /// Höhe über dem EG.
    Eg { versatz: f64 },
}
/// Eigene Höchst- und Mindestwerte. Keine Normvorgaben.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Grenzen {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub laengs: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quer: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Strecke {
    pub name: String,
    pub nutzung: Nutzung,
    pub knoten: Vec<Knoten>,
    #[serde(default)]
    pub borde: Borde,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schwelle: Option<Schwelle>,
    /// Lichte Breite von Tür oder Tor am Ende.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oeffnung: Option<f64>,
    #[serde(default)]
    pub grenzen: Grenzen,
    /// Soll ohne Stufen nutzbar sein.
    #[serde(default)]
    pub stufenlos: bool,
    /// Das Gelände folgt der Strecke.
    #[serde(default = "wahr")]
    pub gelaende: bool,
}
/// Stellplatz an einer Kante. Er liegt in Richtung a → b rechts davon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stellplatz {
    pub name: String,
    pub a: Pt,
    pub b: Pt,
    pub tiefe: f64,
    /// Prozent von der Kante weg, positiv bergab.
    #[serde(default)]
    pub gefaelle: f64,
}
impl Stellplatz {
    pub fn breite(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Ecken a, b und die beiden hinteren.
    pub fn ecken(&self) -> [Pt; 4] {
        let d = (self.b - self.a) * (self.tiefe / self.breite());
        let n = Pt::new(-d.y, d.x);
        [self.a, self.b, self.b + n, self.a + n]
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bewegungsflaeche {
    pub name: String,
    pub mitte: Pt,
    /// Grad von der X-Achse zur Breite.
    #[serde(default)]
    pub winkel: f64,
    pub form: Form,
    /// Eigenes größtes Gefälle in Prozent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoechstens: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fahrzeug {
    pub name: String,
    pub laenge: f64,
    pub breite: f64,
    pub radstand: f64,
    /// Überhang vor der Vorderachse.
    pub vorn: f64,
    /// Kleinster Radius, den die Mitte der Vorderachse fährt.
    pub radius: f64,
}
impl Default for Fahrzeug {
    fn default() -> Self {
        Self {
            name: "Beispiel-Pkw".into(),
            laenge: 4.8,
            breite: 1.85,
            radstand: 2.8,
            vorn: 0.9,
            radius: 5.,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Verkehr {
    pub strecken: Vec<Strecke>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stellplaetze: Vec<Stellplatz>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<Bewegungsflaeche>,
    pub fahrzeug: Fahrzeug,
}

/// Rechts in Laufrichtung. Y zeigt im Plan nach unten.
pub(super) fn rechts(d: Pt) -> Pt {
    Pt::new(-d.y, d.x)
}
fn zwischen(x: f64, lo: f64, hi: f64) -> bool {
    x.is_finite() && (lo..=hi).contains(&x)
}
fn namen_pruefen(name: &str) -> R<()> {
    if name.trim().is_empty()
        || name.trim() != name
        || name.chars().count() > 40
        || name.chars().any(char::is_control)
    {
        return Err("Jede Strecke und Fläche braucht einen Namen mit 1 bis 40 Zeichen.".into());
    }
    Ok(())
}
impl Strecke {
    fn pruefen(&self) -> R<()> {
        let fehler = |t: &str| Err(format!("{} · {t}", self.name));
        if !(2..=KNOTEN).contains(&self.knoten.len()) {
            return Err(format!("{} · 2 bis {KNOTEN} Knoten angeben.", self.name));
        }
        for k in &self.knoten {
            if !zwischen(k.x, -1e5, 1e5)
                || !zwischen(k.y, -1e5, 1e5)
                || !zwischen(k.breite, 0.3, 30.)
                || !zwischen(k.radius, 0., 500.)
                || !zwischen(k.quer, -20., 20.)
                || k.hoehe.is_some_and(|z| !zwischen(z, -1e5, 1e5))
            {
                return fehler("Lage, Höhe, Breite 0,30 bis 30 m, Radius bis 500 m und Quergefälle bis ±20 % prüfen.");
            }
            match k.weiter {
                Bauart::Rampe { lauf, podest }
                    if !zwischen(lauf, 0.5, 100.) || !zwischen(podest, 0.5, 20.) =>
                {
                    return fehler("Lauflänge 0,50 bis 100 m und Podest 0,50 bis 20 m angeben.");
                }
                Bauart::Treppe { stufen } if !(1..=60).contains(&stufen) => {
                    return fehler("Eine Treppe hat 1 bis 60 Stufen.");
                }
                _ => {}
            }
        }
        let b = &self.borde;
        if [b.anfang, b.links, b.rechts]
            .iter()
            .any(|h| !zwischen(*h, 0., 0.5))
        {
            return fehler("Bordsteine bis 0,50 m Höhe angeben.");
        }
        if self.oeffnung.is_some_and(|b| !zwischen(b, 0.3, 30.)) {
            return fehler("Lichte Breite der Öffnung zwischen 0,30 und 30 m angeben.");
        }
        let g = &self.grenzen;
        if [g.laengs, g.quer]
            .iter()
            .flatten()
            .any(|p| !zwischen(*p, 0., 100.))
            || g.breite.is_some_and(|b| !zwischen(b, 0., 30.))
        {
            return fehler("Eigene Grenzwerte zwischen 0 und 100 % und bis 30 m Breite angeben.");
        }
        if let Some(Schwelle::Eg { versatz }) = &self.schwelle {
            if !zwischen(*versatz, -100., 100.) {
                return fehler("Höhe der Schwelle prüfen.");
            }
        }
        Ok(())
    }
}
impl Fahrzeug {
    fn pruefen(&self) -> R<()> {
        namen_pruefen(&self.name)?;
        if !zwischen(self.laenge, 1., 30.)
            || !zwischen(self.breite, 0.5, 5.)
            || !zwischen(self.radstand, 0.5, 20.)
            || !zwischen(self.vorn, 0., 10.)
            || self.vorn + self.radstand > self.laenge + 1e-9
            || !zwischen(self.radius, 0.5, 100.)
            || self.radius <= self.radstand
        {
            return Err("Fahrzeug · Länge, Breite, Radstand und Überhang prüfen. Der kleinste Radius ist größer als der Radstand.".into());
        }
        Ok(())
    }
}
impl Verkehr {
    pub fn namen(&self) -> impl Iterator<Item = &str> {
        let a = self.strecken.iter().map(|s| s.name.as_str());
        let b = self.stellplaetze.iter().map(|s| s.name.as_str());
        let c = self.flaechen.iter().map(|s| s.name.as_str());
        a.chain(b).chain(c)
    }
    pub fn strecke(&self, name: &str) -> R<usize> {
        self.strecken
            .iter()
            .position(|s| s.name == name.trim())
            .ok_or_else(|| format!("Die Strecke „{name}“ gibt es nicht."))
    }
    fn pruefen(&self) -> R<()> {
        if self.strecken.len() > STRECKEN
            || self.stellplaetze.len() > STELLPLAETZE
            || self.flaechen.len() > FLAECHEN
        {
            return Err(format!("Höchstens {STRECKEN} Strecken, {STELLPLAETZE} Stellplätze und {FLAECHEN} Bewegungsflächen."));
        }
        let mut da = HashSet::new();
        for n in self.namen() {
            namen_pruefen(n)?;
            if !da.insert(n.to_lowercase()) {
                return Err(format!("Den Namen „{n}“ gibt es zweimal."));
            }
        }
        for s in &self.strecken {
            s.pruefen()?;
        }
        for s in &self.stellplaetze {
            let orte = [s.a.x, s.a.y, s.b.x, s.b.y];
            if orte.iter().any(|x| !zwischen(*x, -1e5, 1e5))
                || !zwischen(s.breite(), 1., 30.)
                || !zwischen(s.tiefe, 1., 30.)
                || !zwischen(s.gefaelle, -20., 20.)
            {
                return Err(format!(
                    "{} · Breite und Tiefe 1 bis 30 m, Gefälle bis ±20 % angeben.",
                    s.name
                ));
            }
        }
        for f in &self.flaechen {
            let maß = match f.form {
                Form::Rechteck { breite, tiefe } => [breite, tiefe],
                Form::Kreis { durchmesser } => [durchmesser; 2],
            };
            if maß.iter().any(|m| !zwischen(*m, 0.05, 20.))
                || !zwischen(f.winkel, -360., 360.)
                || !zwischen(f.mitte.x, -1e5, 1e5)
                || !zwischen(f.mitte.y, -1e5, 1e5)
                || f.hoechstens.is_some_and(|p| !zwischen(p, 0., 100.))
            {
                return Err(format!("{} · Maß, Lage und Gefälle prüfen.", f.name));
            }
        }
        self.fahrzeug.pruefen()
    }
}

/// Achsen und Stellplätze auf dem fertigen Gelände.
#[derive(Clone, Debug, Default)]
pub(super) struct Stand {
    pub achsen: Vec<Achse>,
    pub stellplaetze: Vec<[V; 4]>,
    /// Geländepunkte, deren Höhe eine Verkehrsfläche bestimmt.
    pub punkte: HashSet<usize>,
}
impl Stand {
    pub fn neu(forms: &Forms, t: &Terrain, tin: &[[usize; 3]]) -> R<Self> {
        let Some(v) = &forms.verkehr else {
            return Ok(Self::default());
        };
        v.pruefen()?;
        let achsen = v
            .strecken
            .iter()
            .map(|s| Achse::neu(s, |p| t.height(tin, p)))
            .collect::<R<Vec<_>>>()?;
        let stellplaetze = v
            .stellplaetze
            .iter()
            .map(|s| einbau::stellplatz(s, |p| t.height(tin, p)))
            .collect::<R<Vec<_>>>()?;
        let mut ringe = v
            .strecken
            .iter()
            .zip(&achsen)
            .filter(|(s, _)| s.gelaende)
            .map(|(_, a)| a.ring())
            .collect::<Vec<_>>();
        ringe.extend(v.stellplaetze.iter().map(|s| s.ecken().to_vec()));
        let punkte = (0..t.points.len())
            .filter(|&k| ringe.iter().any(|r| terrain::inside(t.points[k].p, r)))
            .collect();
        Ok(Self {
            achsen,
            stellplaetze,
            punkte,
        })
    }
}
impl Study {
    pub(super) fn verkehr(&self) -> Option<&Verkehr> {
        self.site.work.as_ref()?.forms.as_ref()?.verkehr.as_deref()
    }
}
