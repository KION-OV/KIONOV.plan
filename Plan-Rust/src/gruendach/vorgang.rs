//! Gemeinsame Fachoperation für die Begrünung. Bedienung und Agent übergeben
//! denselben [`Vorgang`]. Die Prüfung liefert eine Vorschau, die Übernahme ist
//! ein Schritt der Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::wand::{konvexe, und};
use crate::baukoerper::dach::{neue_id, signed, Aenderung};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neue Fläche oder Ersatz der Fläche mit derselben Kennung. Mit
    /// `dachtyp` wechselt der Dachtyp im selben Schritt.
    Feld {
        dach: String,
        feld: Feld,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dachtyp: Option<String>,
    },
    FeldEntfernen { dach: String, id: String },
    /// Kiesdicke, Randprofil und belegte Angaben für das ganze Dach ersetzen.
    Angaben {
        dach: String,
        kies: f64,
        angaben: Block,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rand: Option<Randprofil>,
    },
    Durchdringung { dach: String, durchdringung: Durchdringung },
    DurchdringungEntfernen { dach: String, id: String },
    /// Entfernt die ganze Begrünung. Das Dach bleibt.
    Entfernen { dach: String },
}

/// Setzt oder ersetzt einen Eintrag mit Kennung.
fn setze<T>(liste: &mut Vec<T>, neu: T, id: impl Fn(&T) -> &String) {
    match liste.iter().position(|x| id(x) == id(&neu)) {
        Some(i) => liste[i] = neu,
        None => liste.push(neu),
    }
}
/// Zwei eigene Umrisse dürfen sich nicht überdecken.
fn ueberdeckung(felder: &[Feld]) -> R<()> {
    for (i, x) in felder.iter().enumerate() {
        for y in felder[..i].iter().filter(|y| !y.umriss.is_empty() && !x.umriss.is_empty()) {
            let (p, q) = (konvexe(&x.umriss), konvexe(&y.umriss));
            let a: f64 = p.iter().flat_map(|p| q.iter().map(|q| signed(&und(p.clone(), q)).abs())).sum();
            if a > 1e-4 {
                return Err(format!("{} und {} überdecken sich um {} m².", y.name, x.name, ergebnis::zahl(a, 2)));
            }
        }
    }
    Ok(())
}

impl Vorgang {
    pub fn dach(&self) -> &str {
        match self {
            Self::Feld { dach, .. }
            | Self::FeldEntfernen { dach, .. }
            | Self::Angaben { dach, .. }
            | Self::Durchdringung { dach, .. }
            | Self::DurchdringungEntfernen { dach, .. }
            | Self::Entfernen { dach } => dach,
        }
    }
    /// Wendet den Vorgang an. Der Dachtyp ist hier schon gewechselt.
    fn anwenden(&self, b: &mut Book) -> R<String> {
        let id = self.dach();
        let d = dach(b, id)?.clone();
        let mut g = finden(b, id).cloned().unwrap_or_else(|| Gruendach::neu(id));
        let text = match self {
            Self::Feld { feld, .. } => {
                if !geeignet(d.dachtyp()) {
                    return Err(format!(
                        "Der Dachtyp „{}“ hat schon eine eigene Deckschicht. Zuerst zu „{}“ wechseln.",
                        d.dachtyp().name,
                        passender_typ(&d.typ).name
                    ));
                }
                let mut feld = feld.clone();
                if feld.id.is_empty() {
                    feld.id = neue_id();
                }
                if feld.name.trim().is_empty() {
                    feld.name = format!("Begrünung {}", g.felder.len() + 1);
                }
                let text = format!("{} · {} mit {} mm Aufbau", feld.name, feld.art.name(), ergebnis::zahl(feld.schichten.dicke() * 1000., 0));
                setze(&mut g.felder, feld, |f| &f.id);
                ueberdeckung(&g.felder)?;
                text
            }
            Self::FeldEntfernen { id, .. } => {
                let i = g.felder.iter().position(|f| f.id == *id).ok_or("Die begrünte Fläche fehlt.")?;
                format!("{} entfernt", g.felder.remove(i).name)
            }
            Self::Angaben { kies, angaben, rand, .. } => {
                g.kies = *kies;
                g.rand = *rand;
                g.angaben = angaben.clone();
                "Streifen, Attika und Kies geändert".into()
            }
            Self::Durchdringung { durchdringung, .. } => {
                let mut x = durchdringung.clone();
                if x.id.is_empty() {
                    x.id = neue_id();
                }
                if x.name.trim().is_empty() {
                    x.name = format!("Durchdringung {}", g.durchdringungen.len() + 1);
                }
                let text = format!("{} gesetzt", x.name);
                setze(&mut g.durchdringungen, x, |x| &x.id);
                text
            }
            Self::DurchdringungEntfernen { id, .. } => {
                let i = g.durchdringungen.iter().position(|x| x.id == *id).ok_or("Die Durchdringung fehlt.")?;
                format!("{} entfernt", g.durchdringungen.remove(i).name)
            }
            Self::Entfernen { .. } => {
                if finden(b, id).is_none() {
                    return Err(format!("{} hat keine Begrünung.", d.name));
                }
                g = Gruendach::neu(id);
                "Begrünung entfernt".into()
            }
        };
        g.pruefen()?;
        if finden(b, id).is_some_and(|x| *x == g) {
            return Err("Der Vorgang ändert nichts.".into());
        }
        let fit = b.volumes.fit.get_or_insert_with(Default::default);
        if g.ist_leer() {
            fit.gruendaecher.retain(|x| x.dach != id);
        } else {
            setze(&mut fit.gruendaecher, g, |x| &x.dach);
        }
        Ok(format!("{} · {text}", d.name))
    }
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Ohne Begrünung nach der Änderung gibt es kein Ergebnis.
    pub ergebnis: Option<Ergebnis>,
    epoch: u64,
}

impl Plan {
    pub(crate) fn gruendach_pruefen(&self, v: &Vorgang) -> R<Wechsel> {
        let mut zusatz = String::new();
        let mut book = match v {
            // Der Wechsel des Dachtyps läuft über die Dachoperation. Ein
            // aufliegendes Dach behält damit sein Auflager.
            Vorgang::Feld { dach: id, dachtyp: Some(typ), .. } if dach(&self.book, id)?.typ != *typ => {
                let w = self.dach_pruefen(Aenderung::Typ { dach: id.clone(), typ: typ.clone() })?;
                zusatz = format!(" · Dachtyp {}", dach(&w.book, id)?.dachtyp().name);
                w.book
            }
            _ => self.book.clone(),
        };
        // BIM-22: Eine Durchdringung kann Module ungültig machen.
        let text = v.anwenden(&mut book)? + &zusatz + &crate::solar::pruefhinweis(&self.book, &book);
        let ergebnis = finden(&book, v.dach()).map(|g| auswerten(&book, g)).transpose()?;
        Ok(Wechsel { book, text, ergebnis, epoch: self.revision.epoch() })
    }
    pub(crate) fn gruendach_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Begrünung erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt.
    pub(crate) fn gruendach_setzen(&mut self, v: &Vorgang) -> R<String> {
        let w = self.gruendach_pruefen(v)?;
        self.gruendach_uebernehmen(w)
    }
}
