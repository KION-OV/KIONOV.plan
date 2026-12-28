//! BIM-38 · Verglasung mit Sprossenteilung für Vordach, Wintergarten,
//! Glasdach und Lichtband.
//!
//! Alle Maße gelten in der Ebene des Glases. Ein Randprofil läuft ringsum,
//! dazwischen teilen Sprossen das Glas in gleich große Felder. Sonnenschutz
//! und Lüftungsflügel gehören zur Verglasung und folgen ihrer Teilung.
use crate::dacheinbau::{Farbe, Stueck};
use crate::kern::Pt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type R<T> = Result<T, String>;
type Punkt = (Pt, f64);

/// So viele Felder je Richtung nimmt eine Verglasung auf.
const FELDER: usize = 60;
/// Kleinstes lichtes Maß eines Glasfelds.
const FELD: f64 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Sonnenschutz {
    Aussen,
    Innen,
}
impl Sonnenschutz {
    pub const ALLE: [Self; 2] = [Self::Aussen, Self::Innen];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aussen => "außen über dem Glas",
            Self::Innen => "innen unter dem Glas",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Verglasung {
    /// Glasfelder nebeneinander, entlang der Traufe.
    pub felder: usize,
    /// Glasfelder hintereinander, in Richtung des Gefälles.
    pub reihen: usize,
    /// Ansichtsbreite einer Sprosse.
    pub sprosse: f64,
    /// Ansichtsbreite des Randprofils.
    pub rand: f64,
    /// Felder mit Lüftungsflügel als Feld und Reihe, beide ab 1 gezählt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lueftung: Vec<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sonnenschutz: Option<Sonnenschutz>,
}

/// Mengen einer Verglasung in Quadratmetern und Metern.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glasmengen {
    pub flaeche: f64,
    pub glas: f64,
    /// Randprofil und Sprossen in der Ansicht.
    pub rahmen: f64,
    /// Länge aller Sprossen. Quersprossen sind zwischen den durchlaufenden
    /// Sprossen in Gefällerichtung gestoßen.
    pub sprossen: f64,
    /// Länge des Randprofils an der Außenkante.
    pub randprofil: f64,
    pub fluegel: usize,
    pub fluegelflaeche: f64,
    /// Fläche des Sonnenschutzes zwischen den Randprofilen.
    pub behang: f64,
}

impl Verglasung {
    /// Lichte Maße eines Glasfelds.
    pub fn feldmass(&self, b: f64, l: f64) -> [f64; 2] {
        let licht = |mass: f64, n: usize| (mass - 2. * self.rand - (n as f64 - 1.) * self.sprosse) / n as f64;
        [licht(b, self.felder), licht(l, self.reihen)]
    }
    pub fn pruefe(&self, b: f64, l: f64) -> R<()> {
        if !(1..=FELDER).contains(&self.felder) || !(1..=FELDER).contains(&self.reihen) {
            return Err(format!("1 bis {FELDER} Glasfelder je Richtung eingeben."));
        }
        if !(0.01..=0.3).contains(&self.sprosse) || !(0.01..=0.3).contains(&self.rand) {
            return Err("Sprossen und Randprofil sind 10 bis 300 mm breit.".into());
        }
        let [x, y] = self.feldmass(b, l);
        if !(x >= FELD && y >= FELD) {
            return Err("Die Glasfelder wären schmaler als 100 mm. Weniger Felder wählen.".into());
        }
        for (i, f) in self.lueftung.iter().enumerate() {
            if !(1..=self.felder).contains(&f[0]) || !(1..=self.reihen).contains(&f[1]) {
                return Err(format!("Das Glasfeld {}/{} für den Lüftungsflügel gibt es nicht.", f[0], f[1]));
            }
            if self.lueftung[..i].contains(f) {
                return Err(format!("Der Lüftungsflügel {}/{} ist doppelt genannt.", f[0], f[1]));
            }
        }
        Ok(())
    }
    pub fn mengen(&self, b: f64, l: f64) -> Glasmengen {
        let [x, y] = self.feldmass(b, l);
        let (n, m) = (self.felder as f64, self.reihen as f64);
        let glas = x * n * y * m;
        Glasmengen {
            flaeche: b * l,
            glas,
            rahmen: b * l - glas,
            sprossen: (n - 1.) * (l - 2. * self.rand) + (m - 1.) * x * n,
            randprofil: 2. * (b + l),
            fluegel: self.lueftung.len(),
            fluegelflaeche: self.lueftung.len() as f64 * x * y,
            behang: self.sonnenschutz.map_or(0., |_| (b - 2. * self.rand) * (l - 2. * self.rand)),
        }
    }
    /// Glasfeld als x von, x bis, y von, y bis ab der ersten Ecke.
    fn feld(&self, b: f64, l: f64, i: usize, j: usize) -> [f64; 4] {
        let [x, y] = self.feldmass(b, l);
        let x0 = self.rand + i as f64 * (x + self.sprosse);
        let y0 = self.rand + j as f64 * (y + self.sprosse);
        [x0, x0 + x, y0, y0 + y]
    }
    /// Sprossen als Rechtecke, zuerst die durchlaufenden in Gefällerichtung.
    pub fn sprossen(&self, b: f64, l: f64) -> Vec<[f64; 4]> {
        let mut out: Vec<_> = (1..self.felder)
            .map(|i| {
                let x = self.feld(b, l, i - 1, 0)[1];
                [x, x + self.sprosse, self.rand, l - self.rand]
            })
            .collect();
        for j in 1..self.reihen {
            for i in 0..self.felder {
                let [x0, x1, _, y] = self.feld(b, l, i, j - 1);
                out.push([x0, x1, y, y + self.sprosse]);
            }
        }
        out
    }
    /// Lage der Lüftungsflügel.
    pub fn fluegel(&self, b: f64, l: f64) -> Vec<[f64; 4]> {
        self.lueftung.iter().map(|f| self.feld(b, l, f[0] - 1, f[1] - 1)).collect()
    }
    /// Randprofil, Sprossen, Glas, Flügelrahmen und Sonnenschutz. `punkt`
    /// legt x, y und die Höhe senkrecht zur Ebene in den Raum. Die Profile
    /// reichen von `h` bis `h + dicke`, das Randprofil beginnt bei `h_rand`.
    pub fn koerper(
        &self,
        [b, l]: [f64; 2],
        [h_rand, h, dicke]: [f64; 3],
        punkt: impl Fn(f64, f64, f64) -> Punkt,
    ) -> Vec<Stueck> {
        const GLAS: f64 = 0.03;
        let quader = |r: [f64; 4], u: f64, o: f64, farbe: Farbe| {
            let ecken = [(r[0], r[2]), (r[1], r[2]), (r[1], r[3]), (r[0], r[3])];
            let ring = |h: f64| ecken.iter().map(|&(x, y)| punkt(x, y, h)).collect::<Vec<_>>();
            Stueck::neu(ring(u), ring(o), farbe)
        };
        let (r, oben) = (self.rand, h + dicke);
        let mut out: Vec<Stueck> = [[0., b, 0., r], [0., b, l - r, l], [0., r, r, l - r], [b - r, b, r, l - r]]
            .into_iter()
            .map(|q| quader(q, h_rand, oben, Farbe::Rahmen))
            .collect();
        out.extend(self.sprossen(b, l).into_iter().map(|q| quader(q, h, oben, Farbe::Rahmen)));
        // Das Glas liegt knapp unter der Oberkante der Profile.
        let o = oben - 0.005;
        let u = (o - GLAS).max(h);
        for j in 0..self.reihen {
            for i in 0..self.felder {
                out.push(quader(self.feld(b, l, i, j), u, o, Farbe::Glas));
            }
        }
        // Der Rahmen eines Lüftungsflügels steht über dem Glas.
        for [x0, x1, y0, y1] in self.fluegel(b, l) {
            let w = ((x1 - x0).min(y1 - y0) * 0.2).min(0.05);
            for q in [
                [x0, x1, y0, y0 + w],
                [x0, x1, y1 - w, y1],
                [x0, x0 + w, y0 + w, y1 - w],
                [x1 - w, x1, y0 + w, y1 - w],
            ] {
                out.push(quader(q, o, oben + 0.02, Farbe::Metall));
            }
        }
        if let Some(s) = self.sonnenschutz {
            let q = [r, b - r, r, l - r];
            out.push(match s {
                Sonnenschutz::Aussen => quader(q, oben + 0.06, oben + 0.065, Farbe::Behang),
                Sonnenschutz::Innen => quader(q, h - 0.045, h - 0.04, Farbe::Behang),
            });
        }
        out
    }
    /// Teilung in einem Satz.
    pub fn text(&self) -> String {
        let mut t = format!(
            "{} × {} Felder · Sprossen {} mm · Randprofil {} mm",
            self.felder,
            self.reihen,
            mm(self.sprosse),
            mm(self.rand)
        );
        if !self.lueftung.is_empty() {
            t += &format!(" · Lüftungsflügel in Feld {}", self.fluegeltext());
        }
        if let Some(s) = self.sonnenschutz {
            t += &format!(" · Sonnenschutz {}", s.titel());
        }
        t
    }
    fn fluegeltext(&self) -> String {
        self.lueftung.iter().map(|f| format!("{}/{}", f[0], f[1])).collect::<Vec<_>>().join(", ")
    }
}

/// Meter als Millimeter ohne Rechenrest.
fn mm(v: f64) -> String {
    ((v * 10_000.).round() / 10.).to_string().replace('.', ",")
}

/// Beschreibung der Verglasung für die Fachaufträge des KI-Agenten.
pub(crate) fn schema() -> Value {
    let (zahl, ganz) = (json!({"type": "number"}), json!({"type": "integer"}));
    json!({"type": "object", "additionalProperties": false, "properties": {
        "felder": ganz, "reihen": ganz, "sprosse": zahl, "rand": zahl,
        "lueftung": {"type": "array", "items": {"type": "array", "items": {"type": "integer"}}},
        "sonnenschutz": {"type": "string", "enum": ["aussen", "innen"]}}})
}

/// Eingabe der Teilung als Text, für beide Formulare. Es gibt keine
/// Vorgabewerte.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Glasform {
    pub felder: String,
    pub reihen: String,
    /// Millimeter.
    pub sprosse: String,
    pub rand: String,
    /// Etwa „1/2, 3/2“.
    pub lueftung: String,
    pub sonnenschutz: Option<Sonnenschutz>,
}
impl Glasform {
    pub fn neu(v: &Verglasung) -> Self {
        Self {
            felder: v.felder.to_string(),
            reihen: v.reihen.to_string(),
            sprosse: mm(v.sprosse),
            rand: mm(v.rand),
            lueftung: v.fluegeltext(),
            sonnenschutz: v.sonnenschutz,
        }
    }
    pub fn lesen(&self) -> R<Verglasung> {
        let anzahl = |t: &str, name: &str| -> R<usize> {
            t.trim().parse().map_err(|_| format!("{name} als ganze Zahl eingeben."))
        };
        let breite = |t: &str, name: &str| -> R<f64> {
            let v = if t.contains('.') { None } else { t.trim().replace(',', ".").parse::<f64>().ok() };
            let v = v.filter(|v| v.is_finite()).ok_or_else(|| format!("{name} in mm eingeben."))?;
            Ok(v / 1000.)
        };
        let mut lueftung: Vec<[usize; 2]> = Vec::new();
        for t in self.lueftung.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let paar = t.split_once('/').and_then(|(a, b)| Some([a.trim().parse().ok()?, b.trim().parse().ok()?]));
            lueftung.push(paar.ok_or("Lüftungsflügel als Feld/Reihe eingeben, etwa 1/2, 3/2.")?);
        }
        Ok(Verglasung {
            felder: anzahl(&self.felder, "Glasfelder in der Breite")?,
            reihen: anzahl(&self.reihen, "Glasfelder im Gefälle")?,
            sprosse: breite(&self.sprosse, "Sprossenbreite")?,
            rand: breite(&self.rand, "Randprofil")?,
            lueftung,
            sonnenschutz: self.sonnenschutz,
        })
    }
    pub fn zeigen(&mut self, ui: &mut eframe::egui::Ui) {
        let feld = |ui: &mut eframe::egui::Ui, name: &str, hinweis: &str, wert: &mut String| {
            let l = ui.label(crate::app::bold(name, 13.));
            let e = eframe::egui::TextEdit::singleline(wert).hint_text(hinweis).desired_width(300.);
            ui.add(e).labelled_by(l.id);
        };
        feld(ui, "Glasfelder in der Breite", "Anzahl in der Breite", &mut self.felder);
        feld(ui, "Glasfelder im Gefälle", "Anzahl im Gefälle", &mut self.reihen);
        feld(ui, "Sprossenbreite in mm", "Sprosse in mm", &mut self.sprosse);
        feld(ui, "Randprofil in mm", "Rand in mm", &mut self.rand);
        feld(ui, "Lüftungsflügel als Feld/Reihe", "etwa 1/2, 3/2, sonst leer", &mut self.lueftung);
        ui.label(crate::app::bold("Sonnenschutz", 13.));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut self.sonnenschutz, None, "Keiner");
            for s in Sonnenschutz::ALLE {
                ui.radio_value(&mut self.sonnenschutz, Some(s), s.titel());
            }
        });
    }
}
