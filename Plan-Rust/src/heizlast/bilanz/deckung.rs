//! HEI-02 · Heizflächen eines Raums und ihre Deckung, gelesen aus dem
//! Rechenstand. Hier wird nichts gerechnet.
use super::*;
use crate::heizlast::aufbau::Flaechenaufbau;
use crate::heizlast::heizflaeche::{deckt, Flaechenart};

/// Heizfläche mit Rechenwerten. `None` heißt offen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flaechenzeile {
    pub nr: u32,
    pub schritt: String,
    pub name: String,
    pub art: Flaechenart,
    pub kreis: Option<String>,
    pub leistung: Option<f64>,
    pub uebertemperatur: Option<f64>,
    /// W/m², nur Fußbodenheizung.
    pub stromdichte: Option<f64>,
    /// Mittlere Bodentemperatur in °C, nur Fußbodenheizung.
    pub boden: Option<f64>,
    pub offen: Vec<String>,
    pub hinweise: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deckung {
    pub flaechen: Vec<Flaechenzeile>,
    pub leistung: Option<f64>,
    /// Leistung minus Heizlast in W.
    pub rest: Option<f64>,
    /// Leistung in Prozent der Heizlast.
    pub anteil: Option<f64>,
    /// Gründe, warum der Vergleich fehlt.
    pub offen: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Deckung {
    pub fn deckt(&self) -> Option<bool> {
        self.rest.map(deckt)
    }
    pub fn text(&self) -> String {
        match (self.rest, self.offen.as_slice()) {
            (Some(r), _) if deckt(r) => {
                format!("Heizfläche deckt die Heizlast, Reserve {} W", watt(r.max(0.)))
            }
            (Some(r), _) => format!("Heizfläche zu klein, es fehlen {} W", watt(-r)),
            (None, [grund, ..]) => format!("Heizfläche offen · {grund}"),
            (None, []) => "Heizfläche offen".into(),
        }
    }

    pub(super) fn lesen(
        stand: &Rechenstand,
        kurz: &str,
        flaechen: Vec<Flaechenaufbau>,
        heizlast: Option<f64>,
    ) -> Option<Self> {
        if flaechen.is_empty() {
            return None;
        }
        let flaechen: Vec<_> = flaechen.into_iter().map(|f| zeile(stand, f)).collect();
        let schritt = format!("deckung_{kurz}");
        let l = lauf(stand, &schritt);
        let mut offen: Vec<String> = flaechen
            .iter()
            .filter_map(|f| Some(format!("{}: {}", f.name, f.offen.first()?)))
            .collect();
        if heizlast.is_none() {
            offen.push("Die Heizlast des Raums ist ungeklärt".into());
        }
        if l.is_none() && offen.is_empty() {
            offen.extend(meldung(stand, &schritt));
        }
        Some(Self {
            leistung: l.and_then(|l| l.wert("leistung")),
            rest: l.and_then(|l| l.wert("rest")),
            anteil: l.and_then(|l| Some(l.zwischenwerte.get("anteil")?.0)),
            hinweise: l.map(|l| l.warnungen.clone()).unwrap_or_default(),
            offen,
            flaechen,
        })
    }

    /// Zeilen für die Tabelle mit Tabulatoren.
    pub(super) fn tabelle(&self) -> String {
        let sauber = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        let wert = |v: Option<f64>| v.map_or_else(|| "offen".to_string(), |v| zahl(v, 1));
        let mut out =
            String::from("Heizfläche\tArt\tHeizkreis\tÜbertemperatur K\tLeistung W\tHinweis\n");
        for f in &self.flaechen {
            let texte: Vec<_> = f.offen.iter().chain(&f.hinweise).map(|t| sauber(t)).collect();
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&f.name),
                f.art.name(),
                sauber(f.kreis.as_deref().unwrap_or("offen")),
                wert(f.uebertemperatur),
                wert(f.leistung),
                texte.join(" · ")
            );
        }
        out += &format!("Deckung\t{}\n", sauber(&self.text()));
        for t in &self.hinweise {
            out += &format!("Hinweis\t{}\n", sauber(t));
        }
        out
    }
}

fn zeile(stand: &Rechenstand, f: Flaechenaufbau) -> Flaechenzeile {
    let l = lauf(stand, &f.schritt);
    let zwischen = |name: &str| Some(l?.zwischenwerte.get(name)?.0);
    let mut offen = f.offen;
    // Nennt erst der Rechenkern einen Grund, etwa einen zu kalten Rücklauf,
    // steht er hier.
    if l.is_none() && offen.is_empty() {
        offen.extend(meldung(stand, &f.schritt));
    }
    Flaechenzeile {
        leistung: l.and_then(|l| l.wert("leistung")),
        uebertemperatur: zwischen("uebertemperatur"),
        stromdichte: zwischen("stromdichte"),
        boden: zwischen("bodentemperatur"),
        hinweise: l.map(|l| l.warnungen.clone()).unwrap_or_default(),
        nr: f.nr,
        schritt: f.schritt,
        name: f.name,
        art: f.art,
        kreis: f.kreis,
        offen,
    }
}
