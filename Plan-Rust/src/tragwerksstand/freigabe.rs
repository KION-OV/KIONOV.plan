//! STR-13 · Freigabe je Fach. Name und Datum sind Angaben im Projekt und
//! keine elektronische Signatur.
use super::*;

/// Beleg für einen Klick in der Oberfläche. Agent, Auftragstext und Import
/// können ihn nicht erzeugen. Damit entsteht eine Freigabe nur durch eine
/// Person.
pub(crate) struct Bestaetigung(());
impl Bestaetigung {
    pub fn klick(r: &eframe::egui::Response) -> Option<Self> {
        r.clicked().then_some(Self(()))
    }
    #[cfg(test)]
    pub fn test() -> Self {
        Self(())
    }
}

/// Angaben der Person bei der Freigabe.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pruefvermerk {
    pub person: String,
    pub datum: String,
    /// Was geprüft wurde, in eigenen Worten.
    pub umfang: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Widerruf {
    pub person: String,
    pub datum: String,
    pub grund: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freigabe {
    /// Kennung des Fachs, etwa `massivbau`.
    pub fach: String,
    pub titel: String,
    pub person: String,
    pub datum: String,
    pub umfang: String,
    /// Fachbereiche mit Eingaben zum Zeitpunkt der Freigabe.
    pub bereiche: Vec<String>,
    /// Fassung und Modellstand, die geprüft wurden.
    pub fassung: u32,
    pub revision: String,
    pub modell: String,
    pub pruefwert: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widerruf: Option<Widerruf>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Geltung {
    Gueltig,
    /// Bleibt als Verlauf sichtbar. Der Grund nennt die Ursache.
    Veraltet(String),
    Widerrufen,
}

fn angabe(t: &str, max: usize, name: &str) -> R<()> {
    if t.trim().is_empty() || t.trim() != t || t.chars().count() > max {
        return Err(format!("{name} angeben, höchstens {max} Zeichen."));
    }
    if t.chars().any(|c| c.is_control() && c != '\n') {
        return Err(format!("{name} enthält unzulässige Zeichen."));
    }
    Ok(())
}
fn person(t: &str) -> R<()> {
    angabe(t, 96, "Name der prüfenden Person")?;
    let klein = t.to_lowercase();
    if matches!(klein.as_str(), "agent" | "ki") || klein.contains("ki-agent") {
        return Err("Eine Freigabe kann nur eine Person erteilen.".into());
    }
    Ok(())
}
fn sauber(t: String) -> String {
    t.trim().to_owned()
}

impl Freigabe {
    pub(super) fn neu(
        s: &Fassung,
        fach: &str,
        modell: &str,
        v: Pruefvermerk,
        _: Bestaetigung,
    ) -> R<Self> {
        if modell != s.modell {
            return Err("Das Modell in PLAN hat sich geändert. Zuerst den Tragwerksstand abgleichen und neu nachweisen.".into());
        }
        // Maßgeblich ist der Inhalt des Stands, nicht die gespeicherte Auskunft.
        let a = sicherung::auskunft(s.daten())?;
        if a.faecher != s.faecher || a.modell != s.modell {
            return Err(
                "Auskunft und Inhalt des Tragwerksstands weichen ab. Den Stand neu sichern.".into(),
            );
        }
        let f = s
            .fach(fach)
            .ok_or("Dieses Fach hat im Tragwerksstand keine Eingaben.")?;
        if let Some(grund) = f.offen.first() {
            return Err(format!("{} · noch nicht freigabefähig. {grund}", f.titel));
        }
        let neu = Self {
            fach: f.kennung.clone(),
            titel: f.titel.clone(),
            person: sauber(v.person),
            datum: sauber(v.datum),
            umfang: sauber(v.umfang),
            bereiche: f.bereiche.clone(),
            fassung: s.nummer,
            revision: s.revision.clone(),
            modell: s.modell.clone(),
            pruefwert: f.pruefwert.clone(),
            widerruf: None,
        };
        neu.pruefe()?;
        Ok(neu)
    }
    pub(super) fn widerrufen(&mut self, w: Widerruf, _: Bestaetigung) -> R<()> {
        if self.widerruf.is_some() {
            return Err("Diese Freigabe ist bereits zurückgezogen.".into());
        }
        let w = Widerruf {
            person: sauber(w.person),
            datum: sauber(w.datum),
            grund: sauber(w.grund),
        };
        w.pruefe()?;
        self.widerruf = Some(w);
        Ok(())
    }
    pub(super) fn pruefe(&self) -> R<()> {
        person(&self.person)?;
        crate::bestand::datum(&self.datum)?;
        angabe(&self.umfang, 2000, "Umfang der Prüfung")?;
        if self.fach.is_empty()
            || self.fassung == 0
            || self.modell.is_empty()
            || self.pruefwert.is_empty()
        {
            return Err("Einer Freigabe des Tragwerks fehlt der geprüfte Stand.".into());
        }
        self.widerruf.iter().try_for_each(Widerruf::pruefe)
    }
    pub(super) fn geltung(&self, s: Option<&Fassung>, modell: R<&str>) -> Geltung {
        if self.widerruf.is_some() {
            return Geltung::Widerrufen;
        }
        let grund = match (s, modell) {
            (None, _) => "Der geprüfte Tragwerksstand liegt nicht mehr im Projekt.".into(),
            (_, Err(e)) => format!("Das Modell lässt sich nicht vergleichen. {e}"),
            (Some(s), Ok(m)) if m != self.modell || s.modell != self.modell => {
                "Das Modell in PLAN hat sich geändert.".into()
            }
            (Some(s), Ok(_)) => match s.fach(&self.fach) {
                None => "Das Fach hat keine Eingaben mehr.".into(),
                Some(f) if f.pruefwert != self.pruefwert => {
                    "Eingaben oder Rechenstand haben sich geändert.".into()
                }
                Some(f) => match f.offen.first() {
                    Some(o) => o.clone(),
                    None => return Geltung::Gueltig,
                },
            },
        };
        Geltung::Veraltet(grund)
    }
}
impl Widerruf {
    fn pruefe(&self) -> R<()> {
        person(&self.person)?;
        crate::bestand::datum(&self.datum)?;
        angabe(&self.grund, 2000, "Grund")
    }
}
