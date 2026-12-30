//! Preisangaben in Cent und ihre Umrechnung in die Einheit einer Menge.
use crate::mitrechnung::mengenliste::Einheit;
use serde::{Deserialize, Serialize};

/// Was das Verzeichnis zu einer Position angibt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Preis {
    /// Das Land hat noch keinen Preis veröffentlicht. Nie als null rechnen.
    #[serde(rename = "f")]
    Fehlt,
    /// Zuschlag in Hundertstel Prozent, 1680 sind 16,80 %. Kein Preis.
    #[serde(rename = "p")]
    Prozent(i64),
    #[serde(rename = "b")]
    Betrag(Betrag),
}
/// Alle Beträge in Cent ohne Mehrwertsteuer. `None` heißt nicht angegeben.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Betrag {
    /// Richtpreis einschließlich 15 % allgemeiner Spesen und 10 % Gewinn.
    #[serde(rename = "c")]
    pub cent: i64,
    /// Preis ohne allgemeine Spesen und Gewinn.
    #[serde(rename = "n")]
    pub netto: Option<i64>,
    /// Allgemeine Spesen.
    #[serde(rename = "a")]
    pub spesen: Option<i64>,
    #[serde(rename = "g")]
    pub gewinn: Option<i64>,
    /// Darin enthaltene Lohnkosten, nur mit Preisanalyse.
    #[serde(rename = "l")]
    pub lohn: Option<i64>,
    /// Lohnanteil am Preis in Hundertstel Prozent.
    #[serde(rename = "lp")]
    pub lohn_anteil: Option<i64>,
    /// Betriebliche Sicherheitskosten. Sie stecken in den allgemeinen Spesen.
    #[serde(rename = "s")]
    pub sicherheit: Option<i64>,
}
impl Betrag {
    pub fn euro(&self) -> f64 {
        self.cent as f64 / 100.
    }
}

/// Bedeutung der amtlichen Einheit, gleich für beide Sprachen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Mass {
    Stueck,
    Meter,
    Kilometer,
    Quadratmeter,
    /// Je Quadratmeter und Zentimeter Dicke, etwa bei Dämmplatten.
    QuadratmeterJeZentimeter,
    Kubikmeter,
    Kubikdezimeter,
    Kilogramm,
    Tonne,
    Stunde,
    Pauschale,
    Prozent,
    /// Alles, was sich keiner Menge eines Bauteils zuordnen lässt. Dazu gehört
    /// auch `cm`: Es meint mal eine Länge und mal die Dicke einer Fläche.
    Andere,
}
impl Mass {
    /// Liest die amtliche Bezeichnung in Deutsch oder Italienisch.
    pub fn aus(amtlich: &str) -> Self {
        match amtlich.trim() {
            // Eine Anlage ist ein Stück, etwa ein Aufzug.
            "St" | "Nr" | "cad" | "nr" | "Anlage" => Self::Stueck,
            // „ml“ steht in der Ausgabe 2026 nur bei Rohren: laufender Meter.
            "m" | "ml" => Self::Meter,
            "km" => Self::Kilometer,
            "m2" | "m²" => Self::Quadratmeter,
            "m2/cm" | "m²/cm" => Self::QuadratmeterJeZentimeter,
            "m3" | "m³" => Self::Kubikmeter,
            "dm3" | "dm³" => Self::Kubikdezimeter,
            "kg" => Self::Kilogramm,
            "t" => Self::Tonne,
            "h" => Self::Stunde,
            "psch" | "a c" => Self::Pauschale,
            "%" => Self::Prozent,
            _ => Self::Andere,
        }
    }
    /// Faktor vom amtlichen Preis zum Preis je `ziel`. `dicke` in Metern.
    pub fn faktor(self, ziel: Einheit, dicke: Option<f64>) -> Result<f64, KeinPreis> {
        let dicke = || {
            dicke
                .filter(|d| d.is_finite() && *d > 0.)
                .ok_or(KeinPreis::DickeFehlt)
        };
        Ok(match (self, ziel) {
            (Self::Stueck, Einheit::Stueck)
            | (Self::Meter, Einheit::Meter)
            | (Self::Quadratmeter, Einheit::Quadratmeter)
            | (Self::Kubikmeter, Einheit::Kubikmeter)
            | (Self::Kilogramm, Einheit::Kilogramm) => 1.,
            (Self::Kilometer, Einheit::Meter) | (Self::Tonne, Einheit::Kilogramm) => 0.001,
            (Self::Kubikdezimeter, Einheit::Kubikmeter) => 1000.,
            (Self::QuadratmeterJeZentimeter, Einheit::Quadratmeter) => dicke()? * 100.,
            (Self::QuadratmeterJeZentimeter, Einheit::Kubikmeter) => 100.,
            (Self::Kubikmeter, Einheit::Quadratmeter) => dicke()?,
            (Self::Kubikdezimeter, Einheit::Quadratmeter) => dicke()? * 1000.,
            _ => return Err(KeinPreis::EinheitPasstNicht),
        })
    }
}

/// Preis je gewünschter Einheit. Gerundet wird erst der Betrag der Menge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einheitspreis {
    /// EUR je Einheit, mit Spesen und Gewinn, ohne Mehrwertsteuer.
    pub euro: f64,
    /// 1, wenn die amtliche Einheit schon passt.
    pub faktor: f64,
}
/// Warum es keinen Preis gibt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeinPreis {
    /// Im Verzeichnis steht kein Preis.
    Fehlt,
    /// Ein Zuschlag in Prozent braucht eine eigene Bezugsgröße.
    Prozentansatz,
    /// Der Preis hängt von der Dicke ab, sie ist aber nicht bekannt.
    DickeFehlt,
    EinheitPasstNicht,
}
impl KeinPreis {
    /// Was ist los und was hilft, ohne Fachwissen verständlich.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::Fehlt => (
                "Das Land hat für diese Position noch keinen Preis veröffentlicht.",
                "Eine vergleichbare Position mit Preis wählen oder einen eigenen Preis mit Quelle eintragen.",
            ),
            Self::Prozentansatz => (
                "Diese Position ist ein Zuschlag in Prozent und kein Preis.",
                "Eine Position mit Preis wählen und den Zuschlag gesondert auf seine Grundposition rechnen.",
            ),
            Self::DickeFehlt => (
                "Der Preis hängt von der Dicke ab, und die Dicke fehlt.",
                "Dicke der Schicht im Bauteil eintragen.",
            ),
            Self::EinheitPasstNicht => (
                "Die Einheit der Position passt nicht zur Menge des Bauteils.",
                "Eine Position mit passender Einheit wählen.",
            ),
        }
    }
}
impl Preis {
    /// Preis je `ziel`. `dicke` in Metern ist nur nötig, wenn zwischen Fläche
    /// und Volumen umgerechnet wird.
    pub fn in_einheit(
        &self,
        mass: Mass,
        ziel: Einheit,
        dicke: Option<f64>,
    ) -> Result<Einheitspreis, KeinPreis> {
        if mass == Mass::Prozent || matches!(self, Self::Prozent(_)) {
            return Err(KeinPreis::Prozentansatz);
        }
        let Self::Betrag(b) = self else {
            return Err(KeinPreis::Fehlt);
        };
        let faktor = mass.faktor(ziel, dicke)?;
        Ok(Einheitspreis { euro: b.euro() * faktor, faktor })
    }
}
