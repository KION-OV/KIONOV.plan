//! LAND-09 · Freianlagen: Terrassen, Beläge, Pflanzflächen, Mauern, Zäune,
//! Tore, Bäume, Beleuchtung und Ausstattung im Gelände.
//!
//! Die Oberfläche des geplanten Geländes ist die fertige Oberfläche, Aufbauten
//! liegen darunter. Wege und Stellplätze aus LAND-08 bleiben dort und erhalten
//! hier nur Aufbau und Versiegelungsgrad. [`bilanz`] zählt jede Stelle des
//! Grundstücks genau einmal. Versiegelung, Wurzel- und Kronenbereiche und
//! Schutzabstände sind Angaben mit Quelle. Das Modul enthält keine Normwerte.
//! Die Stützwand der Baugrube führt LAND-07, die Bemessung das Tragwerk.
use super::*;
use crate::ausbau::geometrie as bau;
pub(super) mod beispiel;
pub(crate) mod bilanz;
pub(crate) mod fachauftrag;
pub(crate) mod karte; // REG-04
pub(crate) mod koerper;
pub(super) mod konflikt;
pub(crate) mod kosten; // KOS-03
pub(crate) mod tabelle;
#[cfg(test)]
mod tests;
pub(super) mod umgebung;
pub(super) mod vorgang;

pub(super) const TEILE: usize = 60;
pub(super) const ECKEN: usize = 64;

/// Wert mit Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Angabe {
    pub wert: f64,
    pub quelle: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Zustand {
    Bestand,
    #[default]
    Planung,
    /// Bestand, der entfernt wird.
    Entfall,
}
impl Zustand {
    pub const ALLE: [Self; 3] = [Self::Bestand, Self::Planung, Self::Entfall];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Bestand => "Bestand",
            Self::Planung => "Planung",
            Self::Entfall => "Entfällt",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Flaechenart {
    Terrasse,
    Belag,
    Pflanzflaeche,
    Rasen,
}
/// Schicht des Aufbaus, von oben nach unten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schicht {
    #[serde(default)]
    pub id: u32,
    pub baustoff: String,
    pub dicke: f64,
}
/// Stückzahl als feste Zahl oder als Dichte in Stück je m² der wirksamen
/// Fläche. Fehlt beides, bleibt sie offen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pflanze {
    #[serde(default)]
    pub id: u32,
    pub art: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub groesse: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stueck: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dichte: Option<Angabe>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Flaeche {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub art: Flaechenart,
    #[serde(default)]
    pub zustand: Zustand,
    pub ring: Vec<Pt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schichten: Vec<Schicht>,
    /// Prozent der Fläche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versiegelung: Option<Angabe>,
    /// Art der Pflege, zum Beispiel „Mahd zweimal im Jahr“.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pflege: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pflanzen: Vec<Pflanze>,
}
/// Aufbau einer Strecke oder eines Stellplatzes aus LAND-08.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wegbelag {
    #[serde(default)]
    pub id: u32,
    /// Name der Strecke oder des Stellplatzes.
    pub weg: String,
    #[serde(default)]
    pub zustand: Zustand,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schichten: Vec<Schicht>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versiegelung: Option<Angabe>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Linienart {
    Mauer,
    Zaun,
}
/// Tor in einer Mauer oder einem Zaun, `ab` zählt vom ersten Punkt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tor {
    #[serde(default)]
    pub id: u32,
    pub ab: f64,
    pub breite: f64,
    pub hoehe: f64,
    pub baustoff: String,
}
/// Mauer im Freien oder Zaun. Die Punkte liegen in der Achse, die Höhe zählt
/// ab dem Gelände.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Linie {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub art: Linienart,
    #[serde(default)]
    pub zustand: Zustand,
    pub punkte: Vec<Pt>,
    pub hoehe: f64,
    pub dicke: f64,
    pub baustoff: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versiegelung: Option<Angabe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tore: Vec<Tor>,
}
/// Herkunft eines übernommenen Baums aus der Umgebung (LAND-03).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Herkunft {
    pub ebene: String,
    pub objekt: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Baum {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub art: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub groesse: String,
    #[serde(default)]
    pub zustand: Zustand,
    /// Mitte des Stamms.
    pub ort: Pt,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Durchmesser der Krone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub krone: Option<Angabe>,
    /// Radius des Wurzelbereichs ab Stammmitte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wurzel: Option<Angabe>,
    /// Kleinster Abstand von Bauteilen zur Stammmitte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schutz: Option<Angabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub umgebung: Option<Herkunft>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Dingart {
    Leuchte,
    Ausstattung,
}
/// Leuchte oder Ausstattung als einfacher Quader. Breite entlang des Winkels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ding {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub art: Dingart,
    #[serde(default)]
    pub zustand: Zustand,
    pub ort: Pt,
    #[serde(default)]
    pub winkel: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub hoehe: f64,
    pub baustoff: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Garten {
    /// Letzte vergebene Kennung. Eine frei gewordene kommt nicht wieder.
    pub zaehler: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<Flaeche>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub belaege: Vec<Wegbelag>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linien: Vec<Linie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub baeume: Vec<Baum>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dinge: Vec<Ding>,
}

pub(super) fn kennung(id: u32) -> String {
    format!("GA-{id:03}")
}
/// Kennung einer Schicht, Pflanze oder eines Tors.
fn unter(id: u32, teil: u32) -> String {
    format!("{}/{teil}", kennung(id))
}
fn zwischen(x: f64, lo: f64, hi: f64) -> bool {
    x.is_finite() && (lo..=hi).contains(&x)
}
fn text_ok(t: &str, bis: usize) -> bool {
    !t.is_empty() && t.trim() == t && t.chars().count() <= bis && !t.chars().any(char::is_control)
}
fn ort_ok(p: Pt) -> bool {
    zwischen(p.x, -1e5, 1e5) && zwischen(p.y, -1e5, 1e5)
}
fn angabe(teil: &str, was: &str, a: &Option<Angabe>, [lo, hi]: [f64; 2], einheit: &str) -> R<()> {
    let Some(a) = a else {
        return Ok(());
    };
    if !zwischen(a.wert, lo, hi) {
        return Err(format!(
            "{teil} · {was} zwischen {} und {}{einheit} angeben.",
            netz::meter(lo),
            netz::meter(hi)
        ));
    }
    if !text_ok(&a.quelle, 120) {
        return Err(format!(
            "{teil} · Für „{was}“ fehlt die Quelle. Zum Beispiel Produktblatt, Gutachten oder Aufmaß nennen."
        ));
    }
    Ok(())
}
const PROZENT: [f64; 2] = [0., 100.];
fn schichten_pruefen(teil: &str, v: &[Schicht]) -> R<()> {
    if v.len() > 12
        || v.iter()
            .any(|s| !text_ok(&s.baustoff, 60) || !zwischen(s.dicke, 0.001, 3.))
    {
        return Err(format!(
            "{teil} · Bis zu 12 Schichten mit Baustoff und Dicke bis 3 m angeben."
        ));
    }
    Ok(())
}
impl Flaechenart {
    pub const ALLE: [Self; 4] = [
        Self::Terrasse,
        Self::Belag,
        Self::Pflanzflaeche,
        Self::Rasen,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Terrasse => "Terrasse",
            Self::Belag => "Belag",
            Self::Pflanzflaeche => "Pflanzfläche",
            Self::Rasen => "Rasen",
        }
    }
    pub fn pflege(self) -> bool {
        matches!(self, Self::Pflanzflaeche | Self::Rasen)
    }
}
impl Linienart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Mauer => "Mauer",
            Self::Zaun => "Zaun",
        }
    }
}
impl Dingart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Leuchte => "Leuchte",
            Self::Ausstattung => "Ausstattung",
        }
    }
}
/// Strecke zwischen zwei Punkten.
pub(super) type Strich = (Pt, Pt);
impl Linie {
    /// Geschlossene Stücke und die Tore in ihrer Reihenfolge.
    pub fn zerlegt(&self) -> (Vec<Strich>, Vec<Strich>) {
        let mut voll = vec![];
        let mut tore = vec![(Pt::default(), Pt::default()); self.tore.len()];
        let mut start = 0.;
        for w in self.punkte.windows(2) {
            let l = w[0].dist(w[1]);
            let u = (w[1] - w[0]) * (1. / l.max(1e-9));
            let mut hier = self
                .tore
                .iter()
                .enumerate()
                .filter(|(_, t)| t.ab >= start - 1e-9 && t.ab + t.breite <= start + l + 1e-9)
                .map(|(i, t)| (i, t.ab - start, t.ab + t.breite - start))
                .collect::<Vec<(usize, f64, f64)>>();
            hier.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut s = 0.;
            for (i, a, b) in hier {
                if a - s > 1e-6 {
                    voll.push((w[0] + u * s, w[0] + u * a));
                }
                tore[i] = (w[0] + u * a, w[0] + u * b);
                s = b;
            }
            if l - s > 1e-6 {
                voll.push((w[0] + u * s, w[1]));
            }
            start += l;
        }
        (voll, tore)
    }
    /// Länge ohne Tore, an der Achse gemessen.
    pub fn laenge(&self) -> f64 {
        self.zerlegt().0.iter().map(|(a, b)| a.dist(*b)).sum()
    }
    fn pruefen(&self) -> R<()> {
        let n = &self.name;
        if !(2..=ECKEN).contains(&self.punkte.len())
            || !self.punkte.iter().all(|p| ort_ok(*p))
            || self.punkte.windows(2).any(|w| w[0].dist(w[1]) < 0.1)
        {
            return Err(format!(
                "{n} · 2 bis {ECKEN} Punkte mit mindestens 10 cm Abstand angeben."
            ));
        }
        if !zwischen(self.hoehe, 0.1, 6.)
            || !zwischen(self.dicke, 0.01, 1.5)
            || !text_ok(&self.baustoff, 60)
        {
            return Err(format!(
                "{n} · Höhe 0,10 bis 6 m, Dicke 1 cm bis 1,50 m und Baustoff angeben."
            ));
        }
        let mut felder: Vec<(f64, f64)> = vec![];
        for w in self.punkte.windows(2) {
            let a = felder.last().map_or(0., |f| f.1);
            felder.push((a, a + w[0].dist(w[1])));
        }
        for (i, t) in self.tore.iter().enumerate() {
            let k = i + 1;
            if !zwischen(t.breite, 0.3, 15.)
                || !zwischen(t.hoehe, 0.1, 6.)
                || !text_ok(&t.baustoff, 60)
            {
                return Err(format!(
                    "{n} · Tor {k} braucht Breite 0,30 bis 15 m, Höhe bis 6 m und Baustoff."
                ));
            }
            let passt = felder
                .iter()
                .any(|f| t.ab >= f.0 - 1e-9 && t.ab + t.breite <= f.1 + 1e-9);
            if !t.ab.is_finite() || !passt {
                return Err(format!(
                    "{n} · Tor {k} reicht über eine Ecke oder das Ende hinaus. Lage oder Breite ändern."
                ));
            }
            let quer = |q: &Tor| t.ab < q.ab + q.breite - 1e-9 && q.ab < t.ab + t.breite - 1e-9;
            if self.tore[..i].iter().any(quer) {
                return Err(format!("{n} · Tor {k} überdeckt ein anderes Tor."));
            }
        }
        angabe(n, "Versiegelung", &self.versiegelung, PROZENT, " %")
    }
}
impl Flaeche {
    fn pruefen(&self) -> R<()> {
        let n = &self.name;
        if self.ring.len() > ECKEN || !self.ring.iter().all(|p| ort_ok(*p)) {
            return Err(format!("{n} · 3 bis {ECKEN} Eckpunkte angeben."));
        }
        crate::platte::pruefe(&self.ring).map_err(|e| format!("{n} · {e}"))?;
        if crate::platte::flaeche(&self.ring) < 0.01 {
            return Err(format!("{n} · Die Fläche ist kleiner als 0,01 m²."));
        }
        schichten_pruefen(n, &self.schichten)?;
        angabe(n, "Versiegelung", &self.versiegelung, PROZENT, " %")?;
        if !self.pflege.is_empty() && !text_ok(&self.pflege, 80) {
            return Err(format!("{n} · Pflege mit höchstens 80 Zeichen angeben."));
        }
        if self.pflanzen.len() > 40 {
            return Err(format!("{n} · Höchstens 40 Pflanzenarten je Fläche."));
        }
        if !self.pflanzen.is_empty() && !self.art.pflege() {
            return Err(format!(
                "{n} · Pflanzen gehören in eine Pflanzfläche oder einen Rasen."
            ));
        }
        for p in &self.pflanzen {
            if !text_ok(&p.art, 80)
                || !p.groesse.is_empty() && !text_ok(&p.groesse, 60)
                || p.stueck.is_some_and(|k| !(1..=100_000).contains(&k))
            {
                return Err(format!(
                    "{n} · Jede Pflanze braucht eine Art. Größe und Stückzahl prüfen."
                ));
            }
            if p.stueck.is_some() && p.dichte.is_some() {
                return Err(format!(
                    "{n} · {} · Entweder Stückzahl oder Stück je m² angeben.",
                    p.art
                ));
            }
            angabe(n, "Stück je m²", &p.dichte, [0.01, 500.], "")?;
        }
        Ok(())
    }
}
impl Baum {
    fn pruefen(&self) -> R<()> {
        let n = &self.name;
        if !ort_ok(self.ort)
            || !text_ok(&self.art, 80)
            || !self.groesse.is_empty() && !text_ok(&self.groesse, 60)
            || self.hoehe.is_some_and(|h| !zwischen(h, 0.2, 80.))
        {
            return Err(format!("{n} · Art, Lage und Höhe bis 80 m prüfen."));
        }
        angabe(n, "Krone", &self.krone, [0.1, 60.], " m")?;
        angabe(n, "Wurzelbereich", &self.wurzel, [0.1, 60.], " m")?;
        angabe(n, "Schutzabstand", &self.schutz, [0.1, 60.], " m")
    }
}
impl Ding {
    fn pruefen(&self) -> R<()> {
        let masse = [self.breite, self.tiefe, self.hoehe];
        if !ort_ok(self.ort)
            || !zwischen(self.winkel, -360., 360.)
            || masse.iter().any(|m| !zwischen(*m, 0.02, 20.))
            || !text_ok(&self.baustoff, 60)
        {
            return Err(format!(
                "{} · Lage, Maße von 2 cm bis 20 m und Baustoff angeben.",
                self.name
            ));
        }
        Ok(())
    }
    pub fn ecken(&self) -> [Pt; 4] {
        let (s, c) = self.winkel.to_radians().sin_cos();
        let (b, t) = (self.breite / 2., self.tiefe / 2.);
        [(-b, -t), (b, -t), (b, t), (-b, t)]
            .map(|(x, y)| self.ort + Pt::new(c * x - s * y, s * x + c * y))
    }
}
impl Garten {
    pub fn leer(&self) -> bool {
        self.namen().next().is_none()
    }
    pub fn hat_terrasse(&self) -> bool {
        let mut v = self.flaechen.iter();
        v.any(|f| f.art == Flaechenart::Terrasse)
    }
    /// Namen aller Teile. Ein Aufbau heißt wie seine Strecke.
    pub fn namen(&self) -> impl Iterator<Item = &str> {
        let a = self.flaechen.iter().map(|t| t.name.as_str());
        let b = self.belaege.iter().map(|t| t.weg.as_str());
        let c = self.linien.iter().map(|t| t.name.as_str());
        let d = self.baeume.iter().map(|t| t.name.as_str());
        let e = self.dinge.iter().map(|t| t.name.as_str());
        a.chain(b).chain(c).chain(d).chain(e)
    }
    /// Alle Kennungen, auch die der Schichten, Pflanzen und Tore.
    fn nummern(&mut self) -> Vec<&mut u32> {
        let mut v = vec![];
        for f in &mut self.flaechen {
            v.push(&mut f.id);
            v.extend(f.schichten.iter_mut().map(|s| &mut s.id));
            v.extend(f.pflanzen.iter_mut().map(|s| &mut s.id));
        }
        for f in &mut self.belaege {
            v.push(&mut f.id);
            v.extend(f.schichten.iter_mut().map(|s| &mut s.id));
        }
        for f in &mut self.linien {
            v.push(&mut f.id);
            v.extend(f.tore.iter_mut().map(|s| &mut s.id));
        }
        v.extend(self.baeume.iter_mut().map(|t| &mut t.id));
        v.extend(self.dinge.iter_mut().map(|t| &mut t.id));
        v
    }
    fn nummerieren(&mut self) {
        let mut n = self.zaehler;
        for id in self.nummern() {
            if *id == 0 {
                n += 1;
                *id = n;
            }
        }
        self.zaehler = n;
    }
    fn pruefen(&self) -> R<()> {
        let anzahl = [
            self.flaechen.len(),
            self.belaege.len(),
            self.linien.len(),
            self.baeume.len(),
            self.dinge.len(),
        ];
        if anzahl.iter().any(|n| *n > TEILE) {
            return Err(format!("Höchstens {TEILE} Teile je Art im Garten."));
        }
        let mut da = HashSet::new();
        for n in self.namen() {
            if !text_ok(n, 40) {
                return Err(
                    "Jedes Teil im Garten braucht einen Namen mit 1 bis 40 Zeichen.".into(),
                );
            }
            if !da.insert(n.to_lowercase()) {
                return Err(format!("Den Namen „{n}“ gibt es im Garten zweimal."));
            }
        }
        let mut kopie = self.clone();
        let mut ids = HashSet::new();
        for id in kopie.nummern() {
            if *id == 0 || *id > self.zaehler || !ids.insert(*id) {
                return Err("Eine Kennung im Garten fehlt oder ist doppelt.".into());
            }
        }
        self.flaechen.iter().try_for_each(Flaeche::pruefen)?;
        for b in &self.belaege {
            schichten_pruefen(&b.weg, &b.schichten)?;
            angabe(&b.weg, "Versiegelung", &b.versiegelung, PROZENT, " %")?;
        }
        self.linien.iter().try_for_each(Linie::pruefen)?;
        self.baeume.iter().try_for_each(Baum::pruefen)?;
        self.dinge.iter().try_for_each(Ding::pruefen)
    }
    /// Liegt alles im Grundstück? Eine Linie darf auf der Grenze stehen, ein
    /// Baum auch beim Nachbarn.
    fn lage_pruefen(&self, t: &Terrain) -> R<()> {
        let plot = t.plot();
        let mut draussen = self
            .flaechen
            .iter()
            .filter(|f| !terrain::enclosed(&f.ring, &plot))
            .map(|f| &f.name)
            .chain(
                self.linien
                    .iter()
                    .filter(|l| {
                        let mut w = l.punkte.windows(2);
                        w.any(|w| !terrain::enclosed(&[w[0], w[1]], &plot))
                    })
                    .map(|l| &l.name),
            )
            .chain(
                self.dinge
                    .iter()
                    .filter(|d| !terrain::inside(d.ort, &plot))
                    .map(|d| &d.name),
            );
        match draussen.next() {
            Some(n) => Err(format!(
                "„{n}“ liegt nicht ganz im Grundstück. Lage an der Grenze ausrichten."
            )),
            None => Ok(()),
        }
    }
}
impl Site {
    /// Zahl der Teile im Garten, für den Bericht zum IFC-Export.
    pub(crate) fn garten_anzahl(&self) -> usize {
        let forms = self.work.as_ref().and_then(|w| w.forms.as_ref());
        let g = forms.and_then(|f| f.garten.as_ref());
        g.map_or(0, |g| g.namen().count())
    }
}
impl Study {
    pub(super) fn garten(&self) -> Option<&Garten> {
        let g = self.site.work.as_ref()?.forms.as_ref()?.garten.as_deref();
        g.filter(|g| !g.leer())
    }
}
