//! LAND-01 · Vermessungsaufnahmen mit Quelle, Zuordnung und Vergleich.
//!
//! Eine [`Aufnahme`] trennt, was in der Datei steht, von dem, was im Projekt
//! darüber festgelegt wurde. Die [`Quelle`] ändert sich nach dem Einlesen nie.
//! Achsen, Einheit, Bezüge, Höhenversatz und Genauigkeit stehen in der
//! [`Zuordnung`]. Vor der Übernahme als Gelände vergleicht [`abgleich`] die
//! Aufnahme mit allen anderen und mit dem heutigen Gelände.
//!
//! Messungen auszuwerten bleibt Aufgabe der Vermessung und von SURVEY. PLAN
//! liest fertige Koordinaten.
use super::{
    einlesen::{
        self,
        formate::{Linie, Raster, Roh},
    },
    *,
};
use crate::grundstueck::{
    bezug::{Bezug, XY},
    de, Lage,
};
use std::sync::Arc;

pub(crate) mod abgleich;
pub(crate) mod beispiel;
pub(crate) mod fachauftrag;
pub(crate) mod lesen;
#[cfg(test)]
mod tests;

type R<T> = Result<T, String>;

pub(crate) const MAX_AUFNAHMEN: usize = 12;
/// Punkte und Dreiecke je gespeicherter Aufnahme.
pub(super) const PUNKTE: usize = 20_000;
pub(super) const DREIECKE: usize = 40_000;
pub(super) const RASTER: usize = 40_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    Festpunkte,
    Tachymeter,
    Gnss,
    #[default]
    Punktliste,
    Gelaendemodell,
    Hoehenraster,
    Punktwolke,
}
impl Art {
    pub(crate) const ALLE: [Self; 7] = [
        Self::Festpunkte,
        Self::Tachymeter,
        Self::Gnss,
        Self::Punktliste,
        Self::Gelaendemodell,
        Self::Hoehenraster,
        Self::Punktwolke,
    ];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Festpunkte => "Festpunkte",
            Self::Tachymeter => "Tachymeter",
            Self::Gnss => "GNSS",
            Self::Punktliste => "Punktliste",
            Self::Gelaendemodell => "Geländemodell",
            Self::Hoehenraster => "Höhenraster",
            Self::Punktwolke => "Punktwolke",
        }
    }
    /// Angenommene Standardabweichung in mm für Lage und Höhe, solange weder
    /// die Datei noch das Projekt eine nennt.
    fn annahme(self) -> [f64; 2] {
        match self {
            Self::Festpunkte => [5., 5.],
            Self::Tachymeter => [10., 10.],
            Self::Gnss => [15., 25.],
            Self::Punktliste => [20., 20.],
            Self::Gelaendemodell | Self::Punktwolke => [30., 30.],
            Self::Hoehenraster => [300., 150.],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Einheit {
    #[default]
    Meter,
    Zentimeter,
    Millimeter,
    Fuss,
}
impl Einheit {
    pub(crate) const ALLE: [Self; 4] = [Self::Meter, Self::Zentimeter, Self::Millimeter, Self::Fuss];
    pub(crate) fn faktor(self) -> f64 {
        match self {
            Self::Meter => 1.,
            Self::Zentimeter => 0.01,
            Self::Millimeter => 0.001,
            Self::Fuss => 0.3048,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Meter => "Meter",
            Self::Zentimeter => "Zentimeter",
            Self::Millimeter => "Millimeter",
            Self::Fuss => "Fuß",
        }
    }
}

/// Höhensysteme werden benannt und verglichen, aber nie umgerechnet. Dafür
/// braucht es amtliche Modelle oder gemessene Festpunkte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Hoehensystem {
    #[default]
    Unbekannt,
    Dhhn2016,
    Dhhn92,
    Genua1942,
    Triest1875,
    Evrf2019,
    Ellipsoid,
    Oertlich,
}
impl Hoehensystem {
    pub(crate) const ALLE: [Self; 8] = [
        Self::Unbekannt,
        Self::Dhhn2016,
        Self::Dhhn92,
        Self::Genua1942,
        Self::Triest1875,
        Self::Evrf2019,
        Self::Ellipsoid,
        Self::Oertlich,
    ];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Unbekannt => "nicht angegeben",
            Self::Dhhn2016 => "DHHN2016",
            Self::Dhhn92 => "DHHN92",
            Self::Genua1942 => "Genua 1942",
            Self::Triest1875 => "Triest 1875 (GHA)",
            Self::Evrf2019 => "EVRF2019",
            Self::Ellipsoid => "ellipsoidische Höhe",
            Self::Oertlich => "örtliche Höhe",
        }
    }
    pub(crate) fn erkennen(t: &str) -> Self {
        let t = t.to_lowercase();
        let hat = |v: &[&str]| v.iter().any(|s| t.contains(s));
        if hat(&["ellips"]) {
            Self::Ellipsoid
        } else if hat(&["dhhn2016", "dhhn 2016", "7837"]) {
            Self::Dhhn2016
        } else if hat(&["dhhn92", "dhhn 92", "5783"]) {
            Self::Dhhn92
        } else if hat(&["genua", "genova", "genoa", "5214"]) {
            Self::Genua1942
        } else if hat(&["triest", "gha", "adria", "5778"]) {
            Self::Triest1875
        } else if hat(&["evrf2019", "evrf 2019", "9389"]) {
            Self::Evrf2019
        } else if hat(&["örtlich", "lokal"]) {
            Self::Oertlich
        } else {
            Self::Unbekannt
        }
    }
}

/// Lösungsart einer GNSS-Messung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Loesung {
    Fix,
    Float,
    Einzeln,
}

/// Ein Punkt, wie er in der Datei steht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Messpunkt {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nummer: String,
    /// Erste Koordinate als Ost, zweite als Nord gelesen.
    pub ort: XY,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Standardabweichungen in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s_lage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s_hoehe: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loesung: Option<Loesung>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Messlinie {
    pub punkte: Vec<usize>,
    pub geschlossen: bool,
    pub hoehenlinie: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Messraster {
    pub ecke: XY,
    pub weite: f64,
    pub spalten: usize,
    pub zeilen: usize,
    /// Zeilen von Süden nach Norden.
    pub z: Vec<Option<f64>>,
}

/// Inhalt der Datei. Bleibt nach dem Einlesen unverändert.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub datei: String,
    pub format: String,
    /// SHA-256 der ganzen Datei.
    pub pruefsumme: String,
    /// Tag der Messung als JJJJ-MM-TT, leer ohne Angabe in der Datei.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub messdatum: String,
    pub art: Art,
    pub bezug: Option<Bezug>,
    pub hoehensystem: Hoehensystem,
    /// `None`, wenn die Datei keine Einheit nennt.
    pub einheit: Option<Einheit>,
    pub punkte: Vec<Messpunkt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dreiecke: Vec<[usize; 3]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linien: Vec<Messlinie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rand: Vec<(XY, Option<f64>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raster: Option<Messraster>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meldungen: Vec<String>,
}
impl Quelle {
    /// Orte aller Punkte oder die Ecken des Rasters.
    pub(super) fn rahmen(&self) -> Option<[XY; 2]> {
        let mut orte: Vec<XY> = self.punkte.iter().map(|p| p.ort).collect();
        if let Some(r) = &self.raster {
            let ende = |k: usize, n: usize| r.ecke[k] + (n - 1) as f64 * r.weite;
            orte.extend([r.ecke, [ende(0, r.spalten), ende(1, r.zeilen)]]);
        }
        let erst = *orte.first()?;
        Some(orte.iter().fold([erst, erst], |[a, b], p| {
            [
                [a[0].min(p[0]), a[1].min(p[1])],
                [b[0].max(p[0]), b[1].max(p[1])],
            ]
        }))
    }
    pub(crate) fn anzahl(&self) -> usize {
        self.punkte.len() + self.raster.as_ref().map_or(0, |r| r.z.iter().flatten().count())
    }
    fn hoehen(&self) -> impl Iterator<Item = f64> + '_ {
        self.punkte
            .iter()
            .filter_map(|p| p.hoehe)
            .chain(self.raster.iter().flat_map(|r| r.z.iter().flatten().copied()))
    }
    fn validate(&self) -> R<()> {
        let n = self.punkte.len();
        let gut = |p: &XY| p.iter().all(|x| x.is_finite() && x.abs() <= 1e11);
        let hoch = |z: &Option<f64>| z.is_none_or(|z| z.is_finite() && z.abs() <= 1e8);
        let mm = |s: &Option<f64>| s.is_none_or(|s| (0. ..=1e6).contains(&s));
        let raster = self.raster.as_ref().is_none_or(|r| {
            r.weite > 0.
                && r.weite.is_finite()
                && gut(&r.ecke)
                && r.spalten >= 2
                && r.zeilen >= 2
                && r.spalten.checked_mul(r.zeilen) == Some(r.z.len())
                && r.z.len() <= RASTER
                && r.z.iter().all(hoch)
        });
        if n > PUNKTE
            || self.dreiecke.len() > DREIECKE
            || self.rand.len() > PUNKTE
            || self.linien.iter().map(|l| l.punkte.len()).sum::<usize>() > 2 * PUNKTE
            || !raster
            || !self.punkte.iter().all(|p| gut(&p.ort) && hoch(&p.hoehe) && mm(&p.s_lage) && mm(&p.s_hoehe))
            || !self.rand.iter().all(|(p, z)| gut(p) && hoch(z))
            || self.dreiecke.iter().flatten().any(|&k| k >= n)
            || self.linien.iter().flat_map(|l| &l.punkte).any(|&k| k >= n)
        {
            return Err(format!("Aufnahme {}: Der gespeicherte Inhalt ist beschädigt.", self.datei));
        }
        Ok(())
    }
}

/// Was im Projekt zur Datei festgelegt ist.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zuordnung {
    pub art: Art,
    /// Ost und Nord der Datei sind vertauscht.
    pub tauschen: bool,
    pub einheit: Einheit,
    /// `None` steht für örtliche Koordinaten.
    pub bezug: Option<Bezug>,
    pub hoehensystem: Hoehensystem,
    /// Zuschlag auf jede Höhe in Metern.
    pub versatz: f64,
    /// Woher der Versatz stammt, etwa ein Festpunkt.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub beleg: String,
    /// Eigene Angabe der Standardabweichung in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s_lage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s_hoehe: Option<f64>,
}
impl Zuordnung {
    pub(super) fn aus(q: &Quelle) -> Self {
        Self {
            art: q.art,
            einheit: q.einheit.unwrap_or_default(),
            bezug: q.bezug,
            hoehensystem: q.hoehensystem,
            ..Self::default()
        }
    }
    /// Ost und Nord in Metern.
    pub(super) fn ort(&self, p: XY) -> XY {
        let k = self.einheit.faktor();
        if self.tauschen {
            [p[1] * k, p[0] * k]
        } else {
            [p[0] * k, p[1] * k]
        }
    }
    /// Zurück zu den Werten der Datei.
    pub(super) fn datei(&self, p: XY) -> XY {
        let k = self.einheit.faktor();
        if self.tauschen {
            [p[1] / k, p[0] / k]
        } else {
            [p[0] / k, p[1] / k]
        }
    }
    pub(super) fn hoehe(&self, z: f64) -> f64 {
        z * self.einheit.faktor() + self.versatz
    }
    /// Lagebezug, wie ihn [`Vorgang::Zuordnen`] wieder liest. Der volle Name
    /// eignet sich dafür nicht, er endet auf die Nummer der Zone.
    pub(super) fn kennung(&self) -> String {
        self.bezug.map_or("örtlich".into(), |b| format!("EPSG:{}", b.epsg()))
    }
    fn validate(&self, q: &Quelle) -> R<()> {
        if !self.versatz.is_finite() || self.versatz.abs() > 1000. {
            return Err("Höhenversatz in Metern zwischen −1000 und 1000 angeben.".into());
        }
        if self.beleg.chars().count() > 160 || self.beleg.chars().any(char::is_control) {
            return Err("Beleg mit höchstens 160 Zeichen angeben.".into());
        }
        if [self.s_lage, self.s_hoehe].iter().flatten().any(|s| !(0.1..=10_000.).contains(s)) {
            return Err("Genauigkeit zwischen 0,1 und 10 000 mm angeben.".into());
        }
        if self.bezug.is_some_and(|b| !b.metrisch()) {
            return Err("Länge und Breite in Grad ergeben kein Gelände in Metern. Die Aufnahme in UTM ausgeben.".into());
        }
        if self.versatz != 0. && self.beleg.trim().is_empty() {
            return Err("Einen Höhenversatz mit Beleg angeben, etwa dem verglichenen Festpunkt.".into());
        }
        let fremd = q.hoehensystem != Hoehensystem::Unbekannt && q.hoehensystem != self.hoehensystem;
        if fremd && self.beleg.trim().is_empty() {
            return Err(format!(
                "Die Datei nennt {}. Für ein anderes Höhensystem den Versatz und seinen Beleg angeben. PLAN rechnet Höhensysteme nicht um.",
                q.hoehensystem.name()
            ));
        }
        Ok(())
    }
}

/// Die Quelle wird mit dem Projekt gespeichert, im Speicher aber von allen
/// Ständen des Verlaufs geteilt.
mod geteilt {
    use super::{Arc, Quelle};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(q: &Arc<Quelle>, s: S) -> Result<S::Ok, S::Error> {
        q.as_ref().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Quelle>, D::Error> {
        Quelle::deserialize(d).map(Arc::new)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Aufnahme {
    pub name: String,
    #[serde(with = "geteilt")]
    pub quelle: Arc<Quelle>,
    pub zuordnung: Zuordnung,
}
impl Aufnahme {
    pub(super) fn neu(name: &str, quelle: Quelle) -> Self {
        Self { name: name.into(), zuordnung: Zuordnung::aus(&quelle), quelle: Arc::new(quelle) }
    }
    /// Standardabweichung in mm für Lage und Höhe und ob sie nur angenommen ist.
    pub(crate) fn genauigkeit(&self) -> ([f64; 2], bool) {
        let mitte = |w: &dyn Fn(&Messpunkt) -> Option<f64>| {
            let v = self.quelle.punkte.iter().filter_map(w).filter(|s| *s > 0.).collect::<Vec<_>>();
            abgleich::median(v)
        };
        let z = &self.zuordnung;
        let lage = z.s_lage.or_else(|| mitte(&|p| p.s_lage));
        let hoehe = z.s_hoehe.or_else(|| mitte(&|p| p.s_hoehe));
        let a = z.art.annahme();
        ([lage.unwrap_or(a[0]), hoehe.unwrap_or(a[1])], hoehe.is_none())
    }
    /// Das heutige Gelände als Vergleichsaufnahme.
    pub(super) fn aus_gelaende(land: &Terrain, lage: Option<(Lage, Option<Bezug>)>) -> Self {
        let ort = |p: Pt| lage.map_or([p.x, -p.y], |(l, _)| l.gitter(p));
        let quelle = Quelle {
            datei: land.source.clone(),
            format: "Gelände".into(),
            art: Art::Gelaendemodell,
            bezug: lage.and_then(|l| l.1),
            einheit: Some(Einheit::Meter),
            punkte: land
                .points
                .iter()
                .map(|n| Messpunkt { nummer: String::new(), ort: ort(n.p), hoehe: Some(n.z), ..Messpunkt::default() })
                .collect(),
            dreiecke: land.triangulate().unwrap_or_default(),
            ..Quelle::default()
        };
        Self::neu("heutiges Gelände", quelle)
    }
    /// Rohdaten in Metern für denselben Weg wie „Gelände öffnen“.
    pub(super) fn roh(&self) -> R<Roh> {
        let (q, z) = (&*self.quelle, &self.zuordnung);
        let ort = |p: XY, h: f64| {
            let o = z.ort(p);
            [o[0], o[1], z.hoehe(h)]
        };
        let ecke = |k: usize| q.punkte[k].hoehe.map(|h| ort(q.punkte[k].ort, h));
        let mut roh = Roh { format: z.art.name(), bezug: z.bezug, ..Roh::default() };
        for t in &q.dreiecke {
            if let [Some(a), Some(b), Some(c)] = t.map(ecke) {
                roh.dreiecke.push([a, b, c]);
            }
        }
        if roh.dreiecke.is_empty() {
            roh.punkte = (0..q.punkte.len())
                .filter_map(|k| Some((q.punkte[k].nummer.clone(), ecke(k)?)))
                .collect();
            let ohne = q.punkte.len() - roh.punkte.len();
            if ohne > 0 {
                roh.meldungen.push(format!("{ohne} Punkte ohne Höhe nicht übernommen."));
            }
        } else {
            // Kennungen der Netzpunkte erhalten, lose Festpunkte bleiben draußen.
            let netz: std::collections::BTreeSet<usize> = q.dreiecke.iter().flatten().copied().collect();
            roh.punkte = netz.into_iter().filter_map(|k| Some((q.punkte[k].nummer.clone(), ecke(k)?))).collect();
        }
        roh.linien = q
            .linien
            .iter()
            .map(|l| Linie {
                punkte: l.punkte.iter().filter_map(|&k| ecke(k)).collect(),
                geschlossen: l.geschlossen,
                hoehenlinie: l.hoehenlinie,
            })
            .filter(|l| l.punkte.len() > 1)
            .collect();
        roh.rand = q.rand.iter().map(|&(p, h)| ort(p, h.unwrap_or(f64::NAN))).collect();
        roh.raster = q.raster.as_ref().map(|r| {
            let k = z.einheit.faktor();
            let (spalten, zeilen) = if z.tauschen { (r.zeilen, r.spalten) } else { (r.spalten, r.zeilen) };
            let an = |i: usize, j: usize| if z.tauschen { r.z[i * r.spalten + j] } else { r.z[j * r.spalten + i] };
            Raster {
                ecke: z.ort(r.ecke),
                weite: r.weite * k,
                spalten,
                zeilen,
                z: (0..zeilen).flat_map(|j| (0..spalten).map(move |i| (i, j))).map(|(i, j)| an(i, j).map(|h| z.hoehe(h))).collect(),
            }
        });
        if roh.raster.is_none() && roh.punkte.len() < 3 {
            return Err(format!("„{}“ hat zu wenige Punkte mit Höhe für ein Gelände.", self.name));
        }
        Ok(roh)
    }
}

/// Welche Aufnahme das heutige Gelände geliefert hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Uebernahme {
    pub name: String,
    pub datum: String,
    /// Die Zuordnung, mit der übernommen wurde.
    pub zuordnung: Zuordnung,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub begruendung: String,
    /// Prüfsumme des Geländes nach der Übernahme.
    pub gelaende: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Aufnahmen {
    pub liste: Vec<Aufnahme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uebernommen: Option<Uebernahme>,
}
impl Aufnahmen {
    pub(crate) fn ist_leer(&self) -> bool {
        self.liste.is_empty() && self.uebernommen.is_none()
    }
    pub(crate) fn finde(&self, name: &str) -> R<usize> {
        self.liste
            .iter()
            .position(|a| a.name.to_lowercase() == name.trim().to_lowercase())
            .ok_or_else(|| format!("Die Aufnahme „{name}“ ist nicht vorhanden."))
    }
    pub(super) fn validate(&self) -> R<()> {
        if self.liste.len() > MAX_AUFNAHMEN {
            return Err(format!("Höchstens {MAX_AUFNAHMEN} Aufnahmen je Projekt."));
        }
        let mut da = HashSet::new();
        for a in &self.liste {
            let n = a.name.chars().count();
            if !(1..=60).contains(&n) || a.name.trim() != a.name || a.name.chars().any(char::is_control) {
                return Err("Aufnahmen mit 1 bis 60 Zeichen benennen.".into());
            }
            if !da.insert(a.name.to_lowercase()) {
                return Err(format!("Die Aufnahme „{}“ ist doppelt vorhanden.", a.name));
            }
            a.quelle.validate()?;
            a.zuordnung.validate(&a.quelle)?;
        }
        Ok(())
    }
}

/// Gemeinsame Fachoperation für Oberfläche und Agenten. Nur geänderte Felder
/// der Zuordnung angeben.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Dateien liest immer eine Person ein.
    #[serde(skip)]
    Einlesen { aufnahme: Box<Aufnahme> },
    Zuordnen {
        name: String,
        #[serde(default)]
        art: Option<Art>,
        #[serde(default)]
        tauschen: Option<bool>,
        #[serde(default)]
        einheit: Option<Einheit>,
        /// Etwa „EPSG:25832“ oder „örtlich“.
        #[serde(default)]
        bezug: Option<String>,
        #[serde(default)]
        hoehensystem: Option<Hoehensystem>,
        #[serde(default)]
        versatz: Option<f64>,
        #[serde(default)]
        beleg: Option<String>,
        #[serde(default)]
        s_lage: Option<f64>,
        #[serde(default)]
        s_hoehe: Option<f64>,
    },
    Uebernehmen {
        name: String,
        /// Auf das vorhandene Grundstück zuschneiden.
        #[serde(default = "ja")]
        grenze_behalten: bool,
        #[serde(default)]
        begruendung: String,
        /// Absolute Höhe von ±0,00, falls sie dabei festgelegt wird.
        #[serde(default)]
        projektnull: Option<f64>,
    },
    Entfernen { name: String },
}
fn ja() -> bool {
    true
}
impl Vorgang {
    /// Alle Felder einer Zuordnung, wie sie die Oberfläche übergibt.
    pub(crate) fn zuordnen(name: &str, z: &Zuordnung) -> Self {
        Self::Zuordnen {
            name: name.into(),
            art: Some(z.art),
            tauschen: Some(z.tauschen),
            einheit: Some(z.einheit),
            bezug: Some(z.kennung()),
            hoehensystem: Some(z.hoehensystem),
            versatz: Some(z.versatz),
            beleg: Some(z.beleg.clone()),
            s_lage: Some(z.s_lage.unwrap_or(0.)),
            s_hoehe: Some(z.s_hoehe.unwrap_or(0.)),
        }
    }
}

impl Site {
    /// Höhen des Geländes stammen aus einer Aufnahme und nicht nur aus einem
    /// Grundstücksumriss auf Höhe null.
    fn hat_hoehen(&self) -> bool {
        self.land.as_ref().is_some_and(|t| t.points.iter().any(|n| n.z != 0.))
    }
    fn gelaende_lage(&self, land: &Terrain) -> Option<(Lage, Option<Bezug>)> {
        // Örtliche Koordinaten werden ohne die Lage des Grundstücks gelesen.
        if let Some(l) = einlesen::nullpunkt(&land.source) {
            return Some((l, None));
        }
        let g = self.grundstueck.as_deref()?;
        Some((g.lage?, Some(g.bezug)))
    }
    /// Alles, womit eine Aufnahme verglichen wird. `eigene` bleibt außen vor.
    fn vergleichsaufnahmen(&self, eigene: Option<&str>) -> Vec<Aufnahme> {
        let mut v: Vec<Aufnahme> = self.aufnahmen.liste.iter().filter(|a| Some(a.name.as_str()) != eigene).cloned().collect();
        // Das übernommene Gelände ist schon über seine Aufnahme dabei.
        let bekannt = self.aufnahmen.uebernommen.as_ref().is_some_and(|u| {
            u.gelaende == self.gelaendesumme() && self.aufnahmen.liste.iter().any(|a| a.name == u.name)
        });
        if let Some(land) = self.land.as_ref().filter(|_| self.hat_hoehen() && !bekannt) {
            v.push(Aufnahme::aus_gelaende(land, self.gelaende_lage(land)));
        }
        v
    }
    /// Bereich um das Grundstück, auf den große Dateien zugeschnitten werden.
    pub(crate) fn lesefenster(&self) -> lesen::Fenster {
        let land = self.land.as_ref()?;
        let lage = self.gelaende_lage(land);
        let orte = land.plot().into_iter().map(|p| lage.map_or([p.x, -p.y], |(l, _)| l.gitter(p)));
        let [a, b] = orte.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[a, b], q| {
            [[a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]]
        });
        let w = ((b[0] - a[0]).max(b[1] - a[1]) * 0.25).max(20.);
        Some([a.map(|x| x - w), b.map(|x| x + w)])
    }
    pub(crate) fn aufnahme_pruefen(&self, name: &str) -> R<abgleich::Pruefung> {
        let a = &self.aufnahmen.liste[self.aufnahmen.finde(name)?];
        let ziel = self.grundstueck.as_deref().map(|g| g.bezug);
        Ok(abgleich::pruefen(a, &self.vergleichsaufnahmen(Some(&a.name)), ziel))
    }
    /// Warnungen beim direkten Öffnen einer Geländedatei. `self` ist der Stand
    /// davor.
    pub(super) fn gelaende_vergleichen(&self, land: &Terrain) -> Vec<String> {
        let andere = self.vergleichsaufnahmen(None);
        if andere.is_empty() || land.points.iter().all(|n| n.z == 0.) {
            return vec![];
        }
        let neu = Aufnahme { name: "neues Gelände".into(), ..Aufnahme::aus_gelaende(land, self.gelaende_lage(land)) };
        let p = abgleich::pruefen(&neu, &andere, None);
        p.befunde.into_iter().filter(|b| b.stufe >= abgleich::Stufe::Klaeren).map(|b| format!("{} {}", b.text, b.hilfe)).collect()
    }
    /// Warum Schnitte und Ansichten kein Gelände zeigen können. `None`, wenn
    /// eine Aufnahme mit Höhen und passendem ±0,00 vorliegt.
    pub(crate) fn gelaende_offen(&self) -> Option<String> {
        let Some(land) = &self.land else {
            return Some(if self.aufnahmen.liste.is_empty() {
                "Es sind keine Geländehöhen aufgenommen.".into()
            } else {
                "Eine Aufnahme ist eingelesen, aber noch nicht als Gelände übernommen.".into()
            });
        };
        let nah = land.points.iter().map(|n| n.z.abs()).fold(f64::INFINITY, f64::min);
        (self.datum == 0. && nah > OHNE_NULL).then(|| {
            format!("Die absolute Höhe von ±0,00 ist nicht festgelegt. Das Gelände liegt bei {} m.", de(land.points[0].z, 2))
        })
    }

    pub(super) fn aufnahme_anwenden(&self, v: &Vorgang, datum: &str) -> R<(Self, String)> {
        let mut s = self.clone();
        let text = match v {
            Vorgang::Einlesen { aufnahme } => {
                let q = &aufnahme.quelle;
                if let Some(a) = s.aufnahmen.liste.iter().find(|a| a.quelle.pruefsumme == q.pruefsumme) {
                    return Err(format!("Diese Datei ist als „{}“ schon eingelesen.", a.name));
                }
                let mut neu = (**aufnahme).clone();
                neu.name = self.freier_name(&neu.name);
                let t = format!("Aufnahme „{}“ mit {} Punkten eingelesen.", neu.name, q.anzahl());
                s.aufnahmen.liste.push(neu);
                t
            }
            Vorgang::Zuordnen { name, art, tauschen, einheit, bezug, hoehensystem, versatz, beleg, s_lage, s_hoehe } => {
                let i = s.aufnahmen.finde(name)?;
                let z = &mut s.aufnahmen.liste[i].zuordnung;
                let vorher = z.clone();
                z.art = art.unwrap_or(z.art);
                z.tauschen = tauschen.unwrap_or(z.tauschen);
                z.einheit = einheit.unwrap_or(z.einheit);
                if let Some(b) = bezug {
                    z.bezug = if ["örtlich", "lokal", ""].contains(&b.trim().to_lowercase().as_str()) {
                        None
                    } else {
                        Some(Bezug::erkennen(b)?.bezug)
                    };
                }
                z.hoehensystem = hoehensystem.unwrap_or(z.hoehensystem);
                z.versatz = versatz.unwrap_or(z.versatz);
                if let Some(b) = beleg {
                    z.beleg = b.trim().into();
                }
                // 0 nimmt die eigene Angabe zurück.
                z.s_lage = s_lage.or(z.s_lage).filter(|s| *s != 0.);
                z.s_hoehe = s_hoehe.or(z.s_hoehe).filter(|s| *s != 0.);
                if *z == vorher {
                    return Err("Die Zuordnung ändert nichts.".into());
                }
                format!("Zuordnung von „{}“ geändert.", s.aufnahmen.liste[i].name)
            }
            Vorgang::Uebernehmen { name, grenze_behalten, begruendung, projektnull } => {
                self.uebernehmen(&mut s, name, *grenze_behalten, begruendung.trim(), *projektnull, datum)?
            }
            Vorgang::Entfernen { name } => {
                let i = s.aufnahmen.finde(name)?;
                let a = s.aufnahmen.liste.remove(i);
                format!("Aufnahme „{}“ entfernt. Ein übernommenes Gelände bleibt bestehen.", a.name)
            }
        };
        s.validate()?;
        Ok((s, text))
    }
    fn freier_name(&self, wunsch: &str) -> String {
        let stamm: String = wunsch.chars().filter(|c| !c.is_control()).take(50).collect();
        let stamm = if stamm.trim().is_empty() { "Aufnahme" } else { stamm.trim() };
        let mut name = stamm.to_owned();
        let mut i = 2;
        while self.aufnahmen.finde(&name).is_ok() {
            name = format!("{stamm} ({i})");
            i += 1;
        }
        name
    }
    fn uebernehmen(&self, s: &mut Self, name: &str, grenze: bool, grund: &str, null: Option<f64>, datum: &str) -> R<String> {
        let a = &self.aufnahmen.liste[self.aufnahmen.finde(name)?];
        if a.zuordnung.art == Art::Festpunkte {
            return Err("Festpunkte dienen dem Vergleich und ergeben kein Gelände.".into());
        }
        let p = self.aufnahme_pruefen(name)?;
        if let Some(b) = p.befunde.iter().find(|b| b.stufe == abgleich::Stufe::Sperre) {
            return Err(format!("Nicht übernommen. {} {}", b.text, b.hilfe));
        }
        if let Some(b) = p.befunde.iter().find(|b| b.stufe == abgleich::Stufe::Klaeren).filter(|_| grund.is_empty()) {
            return Err(format!("Vor der Übernahme klären oder begründen: {} {}", b.text, b.hilfe));
        }
        if grund.chars().count() > 400 || grund.chars().any(char::is_control) {
            return Err("Begründung mit höchstens 400 Zeichen angeben.".into());
        }
        let e = einlesen::aus_roh(&a.name, a.roh()?, &self.vorgabe(grenze))?;
        s.land = Some(e.land);
        s.work = None;
        s.show_land = true;
        if let Some(n) = null {
            s.datum = n;
        }
        s.aufnahmen.uebernommen = Some(Uebernahme {
            name: a.name.clone(),
            datum: datum.into(),
            zuordnung: a.zuordnung.clone(),
            begruendung: grund.into(),
            gelaende: s.gelaendesumme(),
        });
        let mut t = format!("„{}“ als Gelände übernommen. {}", a.name, e.meldungen.join(" "));
        if self.work.is_some() {
            t.push_str(" Die bisherige Massenbilanz, Geländeformen und Bohrprofile sind entfernt.");
        }
        if let Some(o) = s.gelaende_offen() {
            t.push(' ');
            t.push_str(&o);
        }
        Ok(t)
    }
}
/// Liegt das Gelände weiter als das von null entfernt, fehlt ±0,00.
const OHNE_NULL: f64 = 20.;

impl Plan {
    /// Gemeinsamer Weg für Oberfläche und Agenten, ein Rücknahmeschritt.
    pub(crate) fn aufnahme_anwenden(&mut self, v: &Vorgang) -> R<String> {
        let (neu, text) = self.book.site.aufnahme_anwenden(v, &crate::ausgabe::calendar())?;
        let mut b = self.book.clone();
        b.site = neu;
        self.try_commit_all(self.doc.clone(), b, false)?;
        self.view.renderer.invalidate();
        self.section.cache = None;
        Ok(text)
    }
}
