//! LAND-06 · Baugrund und Grundwasser mit Quelle, Messdatum und Unsicherheit.
//!
//! Gemessen ist nur, was an einer Bohrung steht. Dazwischen entstehen Werte
//! nur bei gleicher Schichtfolge und gelten als abgeleitet. Überall sonst
//! bleibt der Baugrund offen. Unsicherheiten ohne Angabe bleiben ebenfalls
//! offen und werden nicht geschätzt.
use super::*;
use netz::meter;

/// Einträge je Liste: Messungen einer Bohrung, belastete Flächen, Schichtnamen.
const LISTE: usize = 64;
/// So nah an der Bohrung gilt ein Ort als gemessen.
const AM_PUNKT: f64 = 0.005;
pub(super) const FUELLUNG: &str = "Hinterfüllung";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Klasse {
    Oberboden,
    Boden,
    Fels,
}
impl Klasse {
    pub const ALLE: [Self; 3] = [Self::Oberboden, Self::Boden, Self::Fels];
    pub fn name(self) -> &'static str {
        NAMEN[self as usize]
    }
}
/// Namen der drei Klassen, danach alles ohne Einstufung.
pub(super) const NAMEN: [&str; 4] = ["Oberboden", "Boden", "Fels", "Ohne Einstufung"];
pub(super) const OFFEN: usize = 3;

/// Ergänzende Angaben einer Bohrung. Ältere Dateien kennen sie nicht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Zusatz {
    /// Unsicherheit der Lage und der Schichtgrenzen, jeweils ± Meter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lage: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiefe: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pegel: Vec<Pegel>,
}
impl Zusatz {
    pub fn leer(&self) -> bool {
        *self == Self::default()
    }
}
/// Grundwasserstand unter dem gemessenen Bestand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pegel {
    pub datum: String,
    pub tiefe: f64,
    /// Ruhewasserstand oder beim Bohren angetroffen. Ohne Angabe offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruhe: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genau: Option<f64>,
}
impl Pegel {
    pub fn art(&self) -> &'static str {
        match self.ruhe {
            Some(true) => "Ruhewasserstand",
            Some(false) => "angetroffen",
            None => "Art der Messung offen",
        }
    }
    pub fn text(&self) -> String {
        format!(
            "{} · {} m unter Bestand · {} · {}",
            self.datum,
            meter(self.tiefe),
            plusminus(self.genau),
            self.art()
        )
    }
}
/// Belastete Fläche aus einem Gutachten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Belastung {
    pub name: String,
    pub ring: Vec<Pt>,
    /// Tiefe unter Bestand. Ohne Unterkante ist die Tiefe offen.
    pub von: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<f64>,
    pub gutachten: String,
    pub datum: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genau: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub einstufung: String,
}
impl Belastung {
    pub fn text(&self) -> String {
        format!(
            "{} · {} m² · {} bis {} unter Bestand · {}\n{} · {} · {}",
            self.name,
            meter(platte::flaeche(&self.ring)),
            meter(self.von),
            self.bis
                .map_or("offener Tiefe".into(), |z| format!("{} m", meter(z))),
            plusminus(self.genau),
            self.gutachten,
            self.datum,
            if self.einstufung.is_empty() {
                "Einstufung offen"
            } else {
                &self.einstufung
            }
        )
    }
    /// Belasteter Anteil des Aushubs einer Phase. Bei offener Tiefe zählt
    /// alles bis zur Sohle, der Wert ist dann eine Obergrenze.
    pub fn menge(&self, stock: &Terrain, teile: &[([V; 3], [V; 3])]) -> R<f64> {
        boden::Model::zone(stock, &self.ring, self.von, self.bis.unwrap_or(1000.))?.belastet(teile)
    }
}
pub(super) fn plusminus(u: Option<f64>) -> String {
    u.map_or("Unsicherheit offen".into(), |u| format!("± {} m", meter(u)))
}
pub(super) fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
/// Kalendertag als JJJJ-MM-TT.
pub(super) fn tag(s: &str) -> R<String> {
    let s = s.trim();
    let teile = s.split('-').collect::<Vec<_>>();
    let zahl = |i: usize, n: usize| {
        teile
            .get(i)
            .filter(|t| t.len() == n && t.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|t| t.parse::<u32>().ok())
    };
    if let (3, Some(j), Some(m), Some(t)) = (teile.len(), zahl(0, 4), zahl(1, 2), zahl(2, 2)) {
        let schalt = j % 4 == 0 && (j % 100 != 0 || j % 400 == 0);
        let tage = match m {
            2 => 28 + u32::from(schalt),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if (1..=12).contains(&m) && (1..=tage).contains(&t) {
            return Ok(s.to_owned());
        }
    }
    Err("Datum als JJJJ-MM-TT angeben, zum Beispiel 2026-12-10.".into())
}
fn ungenau(u: Option<f64>) -> bool {
    u.is_some_and(|u| !(0. ..=100.).contains(&u))
}
/// Nur eindeutige Bodenarten. Alles andere stuft ein Mensch ein.
fn vorgabe(name: &str) -> Option<Klasse> {
    match name.trim().to_lowercase().as_str() {
        "oberboden" | "mutterboden" => Some(Klasse::Oberboden),
        "kies" | "sand" | "schluff" | "ton" | "lehm" => Some(Klasse::Boden),
        "fels" => Some(Klasse::Fels),
        _ => None,
    }
}

impl Bore {
    /// Alle Wasserstände. Das ältere Feld gilt für den Tag der Bohrung.
    pub(super) fn messungen(&self) -> Vec<Pegel> {
        let alt = self.water.map(|tiefe| Pegel {
            datum: self.date.clone(),
            tiefe,
            ruhe: None,
            genau: None,
        });
        alt.into_iter()
            .chain(self.mehr.pegel.iter().cloned())
            .collect()
    }
    fn gleiche_folge(&self, b: &Self) -> bool {
        self.layers.len() == b.layers.len()
            && self
                .layers
                .iter()
                .zip(&b.layers)
                .all(|(x, y)| x.0.trim() == y.0.trim())
    }
}

impl Forms {
    /// Eigene Einstufung vor der Vorgabe.
    pub(super) fn klasse(&self, schicht: &str) -> Option<Klasse> {
        if schicht == FUELLUNG {
            return Some(Klasse::Boden);
        }
        self.klassen
            .get(schicht.trim())
            .copied()
            .or_else(|| vorgabe(schicht))
    }
    pub(super) fn schichtnamen(&self) -> std::collections::BTreeSet<String> {
        self.bores
            .iter()
            .flat_map(|b| b.layers.iter().map(|(s, _)| s.trim().to_owned()))
            .collect()
    }
    pub(super) fn baugrund_pruefen(&self, stock: &Terrain) -> R<()> {
        for (i, b) in self.bores.iter().enumerate() {
            let m = &b.mehr;
            let doppelt = m.pegel.iter().enumerate().any(|(k, p)| {
                m.pegel[..k]
                    .iter()
                    .any(|q| q.datum == p.datum && q.ruhe == p.ruhe)
            });
            if ungenau(m.lage)
                || ungenau(m.tiefe)
                || m.pegel.len() > LISTE
                || doppelt
                || m.pegel.iter().any(|p| {
                    !valid(&p.datum) || !(-100. ..=1000.).contains(&p.tiefe) || ungenau(p.genau)
                })
            {
                return Err(format!(
                    "Bohrung {} · Unsicherheiten und Wasserstände prüfen. Je Tag und Art gilt eine Messung.",
                    i + 1
                ));
            }
        }
        if self.klassen.len() > LISTE || self.klassen.keys().any(|k| !valid(k)) {
            return Err("Einstufung der Schichten prüfen.".into());
        }
        if self.lasten.len() > LISTE {
            return Err(format!("Höchstens {LISTE} belastete Flächen je Studie."));
        }
        let plot = stock.plot();
        for (i, l) in self.lasten.iter().enumerate() {
            let fehler = |e: &str| Err(format!("Belastete Fläche {} · {e}", i + 1));
            if !valid(&l.name) || !valid(&l.gutachten) || !valid(&l.datum) {
                return fehler("Name, Gutachten und Messdatum angeben.");
            }
            if l.einstufung.len() > 256 || l.einstufung.chars().any(char::is_control) {
                return fehler("Einstufung kürzen.");
            }
            if !(0. ..=1000.).contains(&l.von)
                || l.bis.is_some_and(|z| !(z > l.von && z <= 1000.))
                || ungenau(l.genau)
            {
                return fehler("Tiefen unter Bestand und Unsicherheit prüfen.");
            }
            if !(3..=64).contains(&l.ring.len()) || platte::pruefe(&l.ring).is_err() {
                return fehler("Der Umriss braucht 3 bis 64 Ecken ohne Überschneidung.");
            }
            if !terrain::enclosed(&l.ring, &plot) {
                return fehler("Der Umriss liegt nicht vollständig im Grundstück.");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Herkunft {
    /// Nummer der Bohrung, ab 0
    Gemessen(usize),
    Abgeleitet([usize; 3]),
    /// Zwischen Bohrungen mit verschiedenen Schichtfolgen
    Widerspruch([usize; 3]),
    Unbekannt,
}
/// Was an einem Ort über den Baugrund bekannt ist.
#[derive(Clone, Debug)]
pub(super) struct Stelle {
    pub gelaende: f64,
    pub herkunft: Herkunft,
    /// Name, Oberkante und Unterkante als Tiefe unter Bestand
    pub schichten: Vec<(String, f64, f64)>,
    pub genau: Option<f64>,
    /// Nur an einer Bohrung
    pub wasser: Vec<Pegel>,
    pub naechste: Option<(usize, f64)>,
    pub lasten: Vec<usize>,
}
fn nummern(ids: [usize; 3]) -> String {
    let [a, b, c] = ids.map(|i| i + 1);
    format!("B{a}, B{b} und B{c}")
}
fn schichten(namen: &[(String, f64)], tiefen: &[f64]) -> Vec<(String, f64, f64)> {
    let mut oben = 0.;
    namen
        .iter()
        .zip(tiefen)
        .map(|((s, _), &z)| (s.trim().to_owned(), std::mem::replace(&mut oben, z), z))
        .collect()
}
/// Anteile der drei Ecken an einem Ort im Dreieck.
fn anteile([a, b, c]: [Pt; 3], p: Pt) -> Option<[f64; 3]> {
    let seite = |a: Pt, b: Pt, p: Pt| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let ganz = seite(a, b, c);
    let w = [seite(b, c, p), seite(c, a, p), seite(a, b, p)].map(|x| x / ganz);
    w.iter().all(|x| *x >= -1e-9).then_some(w)
}
impl Study {
    pub(super) fn boden_an(
        &self,
        forms: &Forms,
        stock: &Terrain,
        stock_tin: &[[usize; 3]],
        p: Pt,
    ) -> R<Stelle> {
        let gelaende = stock
            .height(stock_tin, p)
            .ok_or("Hier liegt keine Bestandsmessung.")?;
        let mut out = Stelle {
            gelaende,
            herkunft: Herkunft::Unbekannt,
            schichten: vec![],
            genau: None,
            wasser: vec![],
            naechste: forms
                .bores
                .iter()
                .enumerate()
                .map(|(i, b)| (i, b.at.dist(p)))
                .min_by(|a, b| a.1.total_cmp(&b.1)),
            lasten: (0..forms.lasten.len())
                .filter(|&i| terrain::inside(p, &forms.lasten[i].ring))
                .collect(),
        };
        if let Some((i, _)) = out.naechste.filter(|(_, d)| *d <= AM_PUNKT) {
            let b = &forms.bores[i];
            let tiefen = b.layers.iter().map(|l| l.1).collect::<Vec<_>>();
            out.herkunft = Herkunft::Gemessen(i);
            out.schichten = schichten(&b.layers, &tiefen);
            out.genau = b.mehr.tiefe;
            out.wasser = b.messungen();
            return Ok(out);
        }
        for &(ids, gleich) in &self.soil.netz {
            let bohrungen = ids.map(|i| &forms.bores[i]);
            let Some(w) = anteile(bohrungen.map(|b| b.at), p) else {
                continue;
            };
            if !gleich {
                if out.herkunft == Herkunft::Unbekannt {
                    out.herkunft = Herkunft::Widerspruch(ids);
                }
                continue;
            }
            let tiefen = (0..bohrungen[0].layers.len())
                .map(|j| (0..3).map(|k| w[k] * bohrungen[k].layers[j].1).sum::<f64>())
                .collect::<Vec<_>>();
            out.herkunft = Herkunft::Abgeleitet(ids);
            out.schichten = schichten(&bohrungen[0].layers, &tiefen);
            // Ohne Angabe an einer beteiligten Bohrung bleibt auch die
            // Unsicherheit dazwischen offen.
            out.genau = (0..3)
                .filter(|&k| w[k] > 1e-9)
                .map(|k| bohrungen[k].mehr.tiefe)
                .try_fold(0_f64, |m, u| u.map(|u| m.max(u)));
            break;
        }
        Ok(out)
    }
}
impl Stelle {
    /// Dieselben Zeilen für Hand und Agent.
    pub(super) fn zeilen(&self, forms: &Forms) -> Vec<(String, String)> {
        let mut v = vec![("Bestand".into(), format!("{} m", meter(self.gelaende)))];
        v.push((
            "Baugrund".into(),
            match self.herkunft {
                Herkunft::Gemessen(i) => {
                    let b = &forms.bores[i];
                    format!("gemessen in B{} · {} · {}", i + 1, b.source, b.date)
                }
                Herkunft::Abgeleitet(ids) => format!("abgeleitet aus {}", nummern(ids)),
                Herkunft::Widerspruch(ids) => {
                    format!("offen, {} haben abweichende Schichtfolgen", nummern(ids))
                }
                Herkunft::Unbekannt => "nicht untersucht, keine Bodenwerte".into(),
            },
        ));
        for (name, oben, unten) in &self.schichten {
            v.push((
                name.clone(),
                format!(
                    "{} bis {} m unter Bestand · Unterkante {} m",
                    meter(*oben),
                    meter(*unten),
                    meter(self.gelaende - unten)
                ),
            ));
        }
        if let Some((_, _, unten)) = self.schichten.last() {
            v.push(("Schichtgrenzen".into(), plusminus(self.genau)));
            v.push((
                "Tiefer".into(),
                format!("unter {} m nicht untersucht", meter(*unten)),
            ));
        }
        for w in &self.wasser {
            v.push(("Grundwasser".into(), w.text()));
        }
        if self.wasser.is_empty() {
            v.push(("Grundwasser".into(), "hier nicht gemessen".into()));
        }
        if let Some((i, d)) = self.naechste.filter(|(_, d)| *d > AM_PUNKT) {
            v.push((
                "Nächste Bohrung".into(),
                format!("B{} in {} m", i + 1, meter(d)),
            ));
        }
        for &i in &self.lasten {
            v.push((
                "Belastete Fläche".into(),
                forms.lasten[i].text().replace('\n', " · "),
            ));
        }
        v
    }
}

/// Gemessene Schichten einer Bohrung als Höhen.
#[derive(Clone, Debug)]
pub(super) struct Saeule {
    pub bohrung: usize,
    pub s: f64,
    pub z: f64,
    pub schichten: Vec<(String, f64, f64)>,
    pub wasser: Vec<(Pegel, f64)>,
}
/// Abgeleitete Schicht zwischen den Bohrungen, je Station Ober- und Unterkante.
#[derive(Clone, Debug)]
pub(super) struct Band {
    pub name: String,
    pub stationen: Vec<[f64; 3]>,
}
impl Band {
    #[cfg(test)]
    pub(super) fn bei(&self, s: f64) -> Option<[f64; 2]> {
        self.stationen.windows(2).find_map(|w| {
            let u = (s - w[0][0]) / (w[1][0] - w[0][0]);
            (-1e-9..=1. + 1e-9)
                .contains(&u)
                .then(|| [1, 2].map(|k| w[0][k] + u * (w[1][k] - w[0][k])))
        })
    }
}
/// Verbindung zweier Wasserstände vom selben Tag.
#[derive(Clone, Debug)]
pub(super) struct Spiegel {
    pub datum: String,
    pub z: [f64; 2],
}
/// Senkrechter Schnitt zwischen zwei Bohrungen.
#[derive(Clone, Debug)]
pub(super) struct Schnitt {
    pub laenge: f64,
    pub gelaende: abfrage::Profil,
    pub saeulen: [Saeule; 2],
    pub baender: Vec<Band>,
    pub genau: Option<f64>,
    /// Weshalb zwischen den Bohrungen keine Schichten stehen.
    pub grund: Option<String>,
    pub spiegel: Vec<Spiegel>,
}
pub(super) fn schnitt(
    forms: &Forms,
    stock: &Terrain,
    stock_tin: &[[usize; 3]],
    von: usize,
    bis: usize,
) -> R<Schnitt> {
    let (Some(a), Some(b)) = (forms.bores.get(von), forms.bores.get(bis)) else {
        return Err("Zwei vorhandene Bohrungen wählen.".into());
    };
    let laenge = a.at.dist(b.at);
    if laenge < 0.05 {
        return Err("Für den Schnitt zwei Bohrungen an verschiedenen Orten wählen.".into());
    }
    let gelaende = abfrage::profil(stock, stock_tin, &[a.at, b.at])?;
    let saeule = |i: usize, s: f64| -> R<Saeule> {
        let q = &forms.bores[i];
        let z = stock
            .height(stock_tin, q.at)
            .ok_or_else(|| format!("B{} liegt außerhalb der Bestandsmessung.", i + 1))?;
        let tiefen = q.layers.iter().map(|l| l.1).collect::<Vec<_>>();
        Ok(Saeule {
            bohrung: i,
            s,
            z,
            schichten: schichten(&q.layers, &tiefen)
                .into_iter()
                .map(|(n, o, u)| (n, z - o, z - u))
                .collect(),
            wasser: q
                .messungen()
                .into_iter()
                .map(|p| {
                    let hoehe = z - p.tiefe;
                    (p, hoehe)
                })
                .collect(),
        })
    };
    let saeulen = [saeule(von, 0.)?, saeule(bis, laenge)?];
    let grund = if !a.gleiche_folge(b) {
        Some(format!(
            "B{} und B{} haben abweichende Schichtfolgen. Dazwischen bleibt der Baugrund offen.",
            von + 1,
            bis + 1
        ))
    } else if !gelaende.luecken().is_empty() {
        Some(
            "Zwischen den Bohrungen ist das Gelände unterbrochen. Der Baugrund bleibt offen."
                .into(),
        )
    } else {
        None
    };
    let mut baender = vec![];
    if grund.is_none() {
        let tiefe = |j: Option<usize>, u: f64| {
            j.map_or(0., |j| a.layers[j].1 + u * (b.layers[j].1 - a.layers[j].1))
        };
        for (j, (name, _)) in a.layers.iter().enumerate() {
            baender.push(Band {
                name: name.trim().to_owned(),
                stationen: gelaende
                    .zuege
                    .iter()
                    .flatten()
                    .map(|&[s, z]| {
                        let u = s / laenge;
                        [s, z - tiefe(j.checked_sub(1), u), z - tiefe(Some(j), u)]
                    })
                    .collect(),
            });
        }
    }
    let mut spiegel = vec![];
    for (p, za) in &saeulen[0].wasser {
        for (q, zb) in &saeulen[1].wasser {
            if p.datum == q.datum && p.ruhe == q.ruhe {
                spiegel.push(Spiegel {
                    datum: p.datum.clone(),
                    z: [*za, *zb],
                });
            }
        }
    }
    Ok(Schnitt {
        laenge,
        gelaende,
        saeulen,
        genau: a.mehr.tiefe.zip(b.mehr.tiefe).map(|(x, y)| x.max(y)),
        baender,
        grund,
        spiegel,
    })
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schicht {
    pub name: String,
    pub bis: f64,
}
/// Gemeinsame Fachoperation für Hand und Agent. Nummern zählen ab 1.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(super) enum Eintrag {
    /// Ohne Nummer entsteht eine neue Bohrung.
    BohrungSetzen {
        #[serde(default)]
        bohrung: Option<usize>,
        x: f64,
        y: f64,
        quelle: String,
        datum: String,
        schichten: Vec<Schicht>,
        #[serde(default)]
        lage_genau: Option<f64>,
        #[serde(default)]
        tiefe_genau: Option<f64>,
    },
    BohrungEntfernen {
        bohrung: usize,
    },
    WasserMessen {
        bohrung: usize,
        datum: String,
        tiefe: f64,
        #[serde(default)]
        ruhe: Option<bool>,
        #[serde(default)]
        genau: Option<f64>,
    },
    WasserEntfernen {
        bohrung: usize,
        datum: String,
    },
    /// Ohne Klasse gilt wieder die Vorgabe.
    SchichtEinstufen {
        schicht: String,
        #[serde(default)]
        klasse: Option<Klasse>,
    },
    BelastungSetzen {
        #[serde(default)]
        flaeche: Option<usize>,
        name: String,
        ring: Vec<[f64; 2]>,
        von: f64,
        #[serde(default)]
        bis: Option<f64>,
        gutachten: String,
        datum: String,
        #[serde(default)]
        genau: Option<f64>,
        #[serde(default)]
        einstufung: String,
    },
    BelastungEntfernen {
        flaeche: usize,
    },
}
/// Nummer ab 1 in einen gültigen Index.
pub(super) fn index(nummer: usize, zahl: usize, was: &str) -> R<usize> {
    nummer
        .checked_sub(1)
        .filter(|i| *i < zahl)
        .ok_or_else(|| format!("{was} {nummer} gibt es nicht."))
}
impl Forms {
    pub(super) fn baugrund_eintragen(&self, e: &Eintrag) -> R<(Self, String)> {
        let mut f = self.clone();
        let zahl = f.bores.len();
        let bohrung = |n: usize| index(n, zahl, "Bohrung");
        let text = match e {
            Eintrag::BohrungSetzen {
                bohrung: nummer,
                x,
                y,
                quelle,
                datum,
                schichten,
                lage_genau,
                tiefe_genau,
            } => {
                let datum = tag(datum)?;
                let layers = schichten
                    .iter()
                    .map(|s| (s.name.trim().to_owned(), s.bis))
                    .collect();
                let i = nummer.map_or(Ok(zahl), bohrung)?;
                if i == zahl {
                    f.bores.push(Bore {
                        at: Pt::new(*x, *y),
                        source: quelle.trim().to_owned(),
                        date: datum.clone(),
                        layers: vec![],
                        water: None,
                        mehr: Zusatz::default(),
                    });
                }
                let b = &mut f.bores[i];
                // Ein älterer Wasserstand behält seinen Messtag.
                if b.date != datum && b.water.is_some() {
                    b.mehr.pegel = b.messungen();
                    b.water = None;
                }
                b.at = Pt::new(*x, *y);
                b.source = quelle.trim().to_owned();
                b.date = datum;
                b.layers = layers;
                b.mehr.lage = lage_genau.or(b.mehr.lage);
                b.mehr.tiefe = tiefe_genau.or(b.mehr.tiefe);
                format!(
                    "Bohrung {} {}",
                    i + 1,
                    if i == zahl { "angelegt" } else { "geändert" }
                )
            }
            Eintrag::BohrungEntfernen { bohrung: n } => {
                f.bores.remove(bohrung(*n)?);
                format!("Bohrung {n} entfernt, folgende rücken nach")
            }
            Eintrag::WasserMessen {
                bohrung: n,
                datum,
                tiefe,
                ruhe,
                genau,
            } => {
                let neu = Pegel {
                    datum: tag(datum)?,
                    tiefe: *tiefe,
                    ruhe: *ruhe,
                    genau: *genau,
                };
                let b = &mut f.bores[bohrung(*n)?];
                if b.water.is_some() && b.date == neu.datum && ruhe.is_none() {
                    b.water = None;
                }
                let gleich = |p: &Pegel| p.datum == neu.datum && p.ruhe == neu.ruhe;
                b.mehr.pegel.retain(|p| !gleich(p));
                let text = format!("Grundwasser in Bohrung {n} · {}", neu.text());
                b.mehr.pegel.push(neu);
                b.mehr
                    .pegel
                    .sort_by(|p, q| (&p.datum, p.ruhe).cmp(&(&q.datum, q.ruhe)));
                text
            }
            Eintrag::WasserEntfernen { bohrung: n, datum } => {
                let b = &mut f.bores[bohrung(*n)?];
                let vorher = b.messungen().len();
                if b.date == datum.trim() {
                    b.water = None;
                }
                b.mehr.pegel.retain(|p| p.datum != datum.trim());
                if b.messungen().len() == vorher {
                    return Err(format!(
                        "In Bohrung {n} gibt es keine Messung vom {}.",
                        datum.trim()
                    ));
                }
                format!("Wasserstand vom {} in Bohrung {n} entfernt", datum.trim())
            }
            Eintrag::SchichtEinstufen { schicht, klasse } => {
                let name = schicht.trim().to_owned();
                if !f.schichtnamen().contains(&name) {
                    return Err(format!("Keine Bohrung nennt eine Schicht „{name}“."));
                }
                match klasse {
                    Some(k) if vorgabe(&name) != Some(*k) => f.klassen.insert(name.clone(), *k),
                    _ => f.klassen.remove(&name),
                };
                format!(
                    "Schicht „{name}“ · {}",
                    f.klasse(&name).map_or("Einstufung offen", Klasse::name)
                )
            }
            Eintrag::BelastungSetzen {
                flaeche,
                name,
                ring,
                von,
                bis,
                gutachten,
                datum,
                genau,
                einstufung,
            } => {
                let neu = Belastung {
                    name: name.trim().to_owned(),
                    ring: ring.iter().map(|&[x, y]| Pt::new(x, y)).collect(),
                    von: *von,
                    bis: *bis,
                    gutachten: gutachten.trim().to_owned(),
                    datum: tag(datum)?,
                    genau: *genau,
                    einstufung: einstufung.trim().to_owned(),
                };
                let n = f.lasten.len();
                let i = flaeche.map_or(Ok(n), |k| index(k, n, "Belastete Fläche"))?;
                if i == n {
                    f.lasten.push(neu);
                } else {
                    f.lasten[i] = neu;
                }
                format!("Belastete Fläche {} „{}“ eingetragen", i + 1, name.trim())
            }
            Eintrag::BelastungEntfernen { flaeche } => {
                let l = f
                    .lasten
                    .remove(index(*flaeche, f.lasten.len(), "Belastete Fläche")?);
                format!("Belastete Fläche {flaeche} „{}“ entfernt", l.name)
            }
        };
        Ok((f, text))
    }
}
