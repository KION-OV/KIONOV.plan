//! ELT-05 · Angaben zur Leitung eines Stromkreises. Leitungstyp, Querschnitt
//! und Verlegeart sind Eingaben mit Quelle. Das Programm schlägt keine Werte
//! vor und prüft nicht, ob sie zur Last oder zum Weg passen.
use super::*;

/// Größter Zahlenwert der Eingabe. Kein fachlicher Grenzwert.
pub(super) const QUERSCHNITT_MAX: f64 = 2000.;

/// Text mit Quelle und Stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub text: String,
    pub quelle: String,
    pub stand: String,
}
impl Angabe {
    pub(super) fn pruefe(&self, was: &str) -> R<()> {
        if !text_ok(&self.text, 96) {
            return Err(format!(
                "{was} · Bezeichnung mit höchstens 96 Zeichen angeben."
            ));
        }
        quelle_pruefen(&self.quelle, &self.stand, was)
    }
    pub(super) fn herkunft(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Leitung {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typ: Option<Angabe>,
    /// Leiterquerschnitt in mm².
    #[serde(skip_serializing_if = "Option::is_none")]
    pub querschnitt: Option<Beleg>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verlegeart: Option<Angabe>,
}
impl Leitung {
    pub fn is_empty(&self) -> bool {
        self.typ.is_none() && self.querschnitt.is_none() && self.verlegeart.is_none()
    }
    pub(super) fn pruefe(&self, kreis: &str) -> R<()> {
        if let Some(a) = &self.typ {
            a.pruefe(&format!("{kreis} · Leitungstyp"))?;
        }
        if let Some(a) = &self.verlegeart {
            a.pruefe(&format!("{kreis} · Verlegeart"))?;
        }
        if let Some(b) = &self.querschnitt {
            let was = format!("{kreis} · Querschnitt");
            b.pruefe(QUERSCHNITT_MAX, &was)?;
            if b.wert <= 0. {
                return Err(format!("{was} · Der Wert muss größer als null sein."));
            }
        }
        Ok(())
    }
}
