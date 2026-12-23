//! Gemeinsame Fachoperation für Regelprofile. Oberfläche und Agent übergeben
//! denselben Vorgang, auch als JSON mit `"vorgang"`. `anwenden` ist frei von
//! Seiteneffekten und dient zugleich als Vorschau.
use super::stand::{akteur_name, pflichtdatum, sperren, unterschiede};
use super::*;
use crate::rechnung::Akteur;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Projektgebiet und Stichtag festlegen.
    Bezug {
        bezug: Projektbezug,
    },
    /// Profil in den Katalog aufnehmen oder eine noch nie eingefrorene
    /// Fassung ersetzen.
    Aufnehmen {
        profil: Box<RuleProfile>,
    },
    /// Profil aus Katalog und Auswahl nehmen. Eingefrorene Kopien bleiben.
    Entfernen {
        kennung: String,
        fassung: String,
    },
    /// Fassung für das Projekt wählen. Ersetzt eine andere Fassung.
    Waehlen {
        kennung: String,
        fassung: String,
    },
    Abwaehlen {
        kennung: String,
    },
    /// Fachliche Prüfung eines Profils vermerken. Nur durch eine Person.
    Pruefen {
        kennung: String,
        fassung: String,
        person: String,
        datum: String,
        faelle: String,
    },
    /// Auswahl und Projektbezug als neuen Regelstand festhalten.
    Einfrieren {
        #[serde(default)]
        bezeichnung: String,
        datum: String,
        durch: Akteur,
    },
    /// Fachliche Freigabe des aktuellen Regelstands. Nur durch eine Person.
    Freigeben {
        stand: u32,
        person: String,
        rolle: String,
        datum: String,
        #[serde(default)]
        vermerk: String,
    },
    /// Freigabe zurücknehmen. Der Stand und die Freigabe bleiben lesbar.
    Widerrufen {
        stand: u32,
        person: String,
        datum: String,
        grund: String,
    },
}

impl Regelwerk {
    fn verlangt(&self, kennung: &str, fassung: &str) -> R<&RuleProfile> {
        self.profil(kennung, fassung)
            .ok_or_else(|| format!("Regelprofil {kennung} · {fassung} fehlt im Katalog."))
    }
    fn stand_mut(&mut self, nummer: u32) -> R<&mut Regelstand> {
        self.staende
            .iter_mut()
            .find(|s| s.nummer == nummer)
            .ok_or_else(|| format!("Regelstand {nummer} fehlt."))
    }
}

impl Vorgang {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Regelvorgang unlesbar: {e}"))
    }

    /// Reine Fachoperation. Liefert den neuen Projektteil und eine Zeile für
    /// Vorschau und Rückmeldung.
    pub fn anwenden(&self, alt: &Regelwerk) -> R<(Regelwerk, String)> {
        let mut neu = alt.clone();
        let text = match self {
            Self::Bezug { bezug } => {
                neu.bezug = bezug.clone();
                format!("Projektbezug: {}", bezug.text())
            }
            Self::Aufnehmen { profil } => aufnehmen(&mut neu, profil)?,
            Self::Entfernen { kennung, fassung } => {
                alt.verlangt(kennung, fassung)?;
                neu.profile
                    .retain(|p| p.kennung != *kennung || p.fassung != *fassung);
                if neu.auswahl.get(kennung) == Some(fassung) {
                    neu.auswahl.remove(kennung);
                }
                format!("{kennung} · {fassung} aus dem Katalog entfernt")
            }
            Self::Waehlen { kennung, fassung } => {
                alt.verlangt(kennung, fassung)?;
                match neu.auswahl.insert(kennung.clone(), fassung.clone()) {
                    Some(vorher) if vorher != *fassung => {
                        format!("{kennung}: Fassung {vorher} → {fassung}")
                    }
                    _ => format!("{kennung} · {fassung} für das Projekt gewählt"),
                }
            }
            Self::Abwaehlen { kennung } => {
                neu.auswahl
                    .remove(kennung)
                    .ok_or_else(|| format!("{kennung} ist nicht gewählt."))?;
                format!("{kennung} abgewählt")
            }
            Self::Pruefen {
                kennung,
                fassung,
                person,
                datum,
                faelle,
            } => {
                let p = alt.verlangt(kennung, fassung)?;
                if leer(person) || leer(faelle) {
                    return Err("Prüfende Person und Prüffälle angeben.".into());
                }
                pflichtdatum(datum, "Prüfdatum")?;
                let vermerk = Pruefvermerk {
                    person: person.trim().into(),
                    datum: datum.clone(),
                    faelle: faelle.trim().into(),
                    inhalt: p.inhalt(),
                };
                for p in &mut neu.profile {
                    if p.kennung == *kennung && p.fassung == *fassung {
                        p.pruefung = Some(vermerk.clone());
                    }
                }
                format!("{kennung} · {fassung} geprüft durch {}", person.trim())
            }
            Self::Einfrieren {
                bezeichnung,
                datum,
                durch,
            } => einfrieren(&mut neu, bezeichnung, datum, durch)?,
            Self::Freigeben {
                stand,
                person,
                rolle,
                datum,
                vermerk,
            } => {
                let f = Fachfreigabe {
                    person: person.trim().into(),
                    rolle: rolle.trim().into(),
                    datum: datum.clone(),
                    vermerk: vermerk.trim().into(),
                    widerruf: None,
                };
                freigeben(&mut neu, *stand, f)?
            }
            Self::Widerrufen {
                stand,
                person,
                datum,
                grund,
            } => {
                let s = neu.stand_mut(*stand)?;
                let f = s
                    .freigabe
                    .as_mut()
                    .filter(|f| f.widerruf.is_none())
                    .ok_or_else(|| format!("Regelstand {stand} hat keine gültige Freigabe."))?;
                if leer(person) || leer(grund) {
                    return Err("Person und Grund des Widerrufs angeben.".into());
                }
                pflichtdatum(datum, "Widerrufsdatum")?;
                if *datum < f.datum {
                    return Err("Der Widerruf liegt vor der Freigabe.".into());
                }
                f.widerruf = Some(Widerruf {
                    person: person.trim().into(),
                    datum: datum.clone(),
                    grund: grund.trim().into(),
                });
                format!("Freigabe von Regelstand {stand} widerrufen")
            }
        };
        if neu == *alt {
            return Err("Die Regelprofile sind unverändert.".into());
        }
        neu.pruefe()?;
        Ok((neu, text))
    }

    /// Prüfen, Freigeben und Widerrufen sind Personen vorbehalten. Ein Agent
    /// darf auch kein Profil mit fertigem Prüfvermerk einschleusen.
    #[cfg_attr(not(test), allow(dead_code))]
    fn fuer_agent(self, agent: &str) -> R<Self> {
        match self {
            Self::Pruefen { .. } | Self::Freigeben { .. } | Self::Widerrufen { .. } => {
                Err("Regeln prüft und gibt nur eine Person frei, kein Agent.".into())
            }
            Self::Aufnehmen { profil } if profil.pruefung.is_some() => {
                Err("Ein Agent kann keinen Prüfvermerk mitliefern.".into())
            }
            Self::Einfrieren {
                bezeichnung, datum, ..
            } => Ok(Self::Einfrieren {
                bezeichnung,
                datum,
                durch: Akteur::Agent { name: agent.into() },
            }),
            v => Ok(v),
        }
    }
}

fn aufnehmen(neu: &mut Regelwerk, profil: &RuleProfile) -> R<String> {
    profil.pruefe()?;
    let summe = profil.inhalt();
    let anders = neu.staende.iter().find(|s| {
        s.profile.iter().any(|p| {
            p.kennung == profil.kennung && p.fassung == profil.fassung && p.inhalt() != summe
        })
    });
    if let Some(s) = anders {
        return Err(format!(
            "{} ist in Regelstand {} eingefroren. Für einen anderen Inhalt eine neue Fassung anlegen.",
            profil.schluessel(),
            s.nummer
        ));
    }
    let mut p = profil.clone();
    let vorhanden = neu
        .profile
        .iter()
        .position(|v| v.kennung == p.kennung && v.fassung == p.fassung);
    let text = match vorhanden {
        Some(i) => {
            // Ein Prüfvermerk zum selben Inhalt geht nicht verloren.
            if p.pruefung.is_none() && neu.profile[i].inhalt() == summe {
                p.pruefung = neu.profile[i].pruefung.clone();
            }
            neu.profile[i] = p;
            "ersetzt"
        }
        None => {
            neu.profile.push(p);
            neu.profile
                .sort_by(|a, b| (&a.kennung, &a.fassung).cmp(&(&b.kennung, &b.fassung)));
            "aufgenommen"
        }
    };
    Ok(format!("{} {text}", profil.schluessel()))
}

fn einfrieren(neu: &mut Regelwerk, bezeichnung: &str, datum: &str, durch: &Akteur) -> R<String> {
    let profile = neu.auswahl_profile();
    if profile.is_empty() {
        return Err("Zuerst mindestens ein Regelprofil für das Projekt wählen.".into());
    }
    if leer(akteur_name(durch)) {
        return Err("Name für den Regelstand angeben.".into());
    }
    pflichtdatum(datum, "Datum")?;
    if let Some(p) = profile.iter().find(|p| {
        p.pruefung
            .as_ref()
            .is_some_and(|v| v.datum.as_str() > datum)
    }) {
        return Err(format!(
            "{} wurde laut Vermerk erst nach diesem Datum geprüft.",
            p.schluessel()
        ));
    }
    let mut zeilen = Vec::new();
    if let Some(s) = neu.aktuell() {
        if s.profile == profile && s.bezug == neu.bezug {
            return Err(format!(
                "Regelstand {} enthält bereits genau diese Auswahl.",
                s.nummer
            ));
        }
        if datum < s.datum.as_str() {
            return Err(format!(
                "Das Datum liegt vor Regelstand {} vom {}.",
                s.nummer, s.datum
            ));
        }
        zeilen = unterschiede(&s.profile, &profile);
        if s.bezug != neu.bezug {
            zeilen.push(format!("Projektbezug: {}", neu.bezug.text()));
        }
    }
    let anzahl = profile.len();
    let s = Regelstand::neu(
        neu.aktuell(),
        bezeichnung,
        datum,
        durch,
        &neu.bezug,
        profile,
    );
    let mut text = format!(
        "Regelstand {} mit {anzahl} {} eingefroren",
        s.nummer,
        if anzahl == 1 { "Profil" } else { "Profilen" }
    );
    if !zeilen.is_empty() {
        text = format!("{text} · {}", zeilen.join(" · "));
    }
    neu.staende.push(s);
    Ok(text)
}

fn freigeben(neu: &mut Regelwerk, stand: u32, f: Fachfreigabe) -> R<String> {
    let letzter = neu.aktuell().map(|s| s.nummer);
    let s = neu.stand_mut(stand)?;
    if s.freigabe.is_some() {
        return Err(format!(
            "Regelstand {stand} wurde bereits freigegeben oder widerrufen. Für eine neue Entscheidung einen neuen Stand einfrieren."
        ));
    }
    if letzter != Some(stand) {
        return Err(format!(
            "Regelstand {stand} ist überholt. Nur der aktuelle Stand kann freigegeben werden."
        ));
    }
    let offen = sperren(&s.profile, &s.bezug);
    if !offen.is_empty() {
        return Err(format!(
            "Regelstand {stand} ist gesperrt. {}",
            offen
                .iter()
                .map(Sperre::zeile)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    if leer(&f.person) || leer(&f.rolle) {
        return Err("Name und fachliche Rolle der freigebenden Person angeben.".into());
    }
    pflichtdatum(&f.datum, "Freigabedatum")?;
    if f.datum < s.datum {
        return Err(format!(
            "Die Freigabe liegt vor dem Einfrieren am {}.",
            s.datum
        ));
    }
    let text = format!("Regelstand {stand} fachlich freigegeben durch {}", f.person);
    s.freigabe = Some(f);
    Ok(text)
}

impl crate::app::Plan {
    /// Mehrere Vorgänge als ein Schritt. Scheitert einer, bleibt alles.
    pub(crate) fn regelwerk_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        if liste.is_empty() {
            return Err("Kein Regelvorgang.".into());
        }
        let mut regelwerk = self.book.regelwerk.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&regelwerk)?;
            regelwerk = neu;
            texte.push(text);
        }
        let mut book = self.book.clone();
        book.regelwerk = regelwerk;
        self.try_commit_all(self.doc.clone(), book, false)?;
        let text = texte.join(" · ");
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
    /// Vorschau für den Agenten. Ändert nichts am Projekt.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn regelwerk_vorschau_json(&self, agent: &str, text: &str) -> R<String> {
        let v = Vorgang::aus_json(text)?.fuer_agent(agent)?;
        v.anwenden(&self.book.regelwerk).map(|(_, t)| t)
    }
    /// Eingang für den Agenten: derselbe Vorgang als JSON, ohne die
    /// Entscheidungen, die einer Person vorbehalten sind.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn regelwerk_json(&mut self, agent: &str, text: &str) -> R<String> {
        let v = Vorgang::aus_json(text)?.fuer_agent(agent)?;
        self.regelwerk_ausfuehren(std::slice::from_ref(&v))
    }
}
