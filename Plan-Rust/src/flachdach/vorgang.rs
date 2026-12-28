//! Gemeinsame Fachoperation für Gefälledämmung und Notwege. Bedienung und
//! Agent übergeben denselben [`Vorgang`]. Die Prüfung liefert eine Vorschau,
//! die Übernahme ist ein Schritt der Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::neue_id;

/// So weit vom Dachrand rückt ein Notüberlauf in Metern noch an die Attika.
const FANG: f64 = 1.;
/// Zehntelmillimeter, damit im Eingabefeld eine lesbare Zahl steht.
fn zehntel(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Gefälle, Mindestdicke und belegte Angaben setzen. Notwege bleiben.
    Gefaelle { dach: String, gefaelle: f64, mindestdicke: f64, angaben: Block },
    /// Neuer Notweg oder Ersatz des Notwegs mit derselben Kennung.
    Notweg { dach: String, notweg: Notweg },
    NotwegEntfernen { dach: String, id: String },
    /// Zurück zur gleichmäßig dicken Dämmung. Das Dach bleibt.
    Entfernen { dach: String },
}

impl Vorgang {
    pub fn dach(&self) -> &str {
        match self {
            Self::Gefaelle { dach, .. } | Self::Notweg { dach, .. } | Self::NotwegEntfernen { dach, .. } | Self::Entfernen { dach } => dach,
        }
    }
    fn anwenden(&self, b: &mut Book) -> R<String> {
        let id = self.dach();
        let d = dach(b, id)?.clone();
        let alt = finden(b, id).cloned();
        let vorhanden = || {
            alt.clone().ok_or_else(|| format!("{} hat noch keine Gefälledämmung. Zuerst Gefälle und Mindestdicke eingeben.", d.name))
        };
        let (neu, text) = match self {
            Self::Gefaelle { gefaelle, mindestdicke, angaben, .. } => {
                let mut g = alt.clone().unwrap_or_else(|| Flachdach::neu(id, *gefaelle, *mindestdicke));
                (g.gefaelle, g.mindestdicke, g.angaben) = (*gefaelle, *mindestdicke, angaben.clone());
                let text = format!("Gefälledämmung {} ab {} mm", ergebnis::prozent(*gefaelle), zahl(*mindestdicke, 0));
                (Some(g), text)
            }
            Self::Notweg { notweg, .. } => {
                let mut g = vorhanden()?;
                let mut w = notweg.clone();
                if w.id.is_empty() {
                    w.id = neue_id();
                }
                if w.name.trim().is_empty() {
                    let n = g.notwege.iter().filter(|x| x.art == w.art && x.id != w.id).count() + 1;
                    w.name = format!("{} {n}", w.art.name());
                }
                w.pruefe()?;
                if w.art == Wegart::Ueberlauf {
                    if d.attika.is_none() {
                        return Err(format!("{} hat keine Attika. Ein Notüberlauf braucht eine, sonst läuft das Wasser über den Rand ab.", d.name));
                    }
                    let s = super::stand(&d, &g)?;
                    match s.keil.am_dachrand(w.ort) {
                        // Schon an der Attika. Erneutes Übernehmen ändert nichts.
                        Some((.., weit)) if weit < 1e-4 => {}
                        Some((q, _, weit)) if weit <= FANG => w.ort = Pt::new(zehntel(q.x), zehntel(q.y)),
                        _ => return Err(format!("{} liegt mehr als 1 m vom Dachrand entfernt. Näher an die Attika setzen.", w.name)),
                    }
                }
                let text = format!("{} · {}", w.name, ansicht::wegtext(&w));
                let i = g.notwege.iter().position(|x| x.id == w.id).unwrap_or(g.notwege.len());
                if i < g.notwege.len() {
                    g.notwege[i] = w;
                } else {
                    g.notwege.push(w);
                }
                g.pruefe()?;
                if let Some(f) = &super::stand(&d, &g)?.stau.wege[i].fehler {
                    return Err(f.clone());
                }
                (Some(g), text)
            }
            Self::NotwegEntfernen { id, .. } => {
                let mut g = vorhanden()?;
                let i = g.notwege.iter().position(|w| w.id == *id).ok_or("Der Notweg fehlt.")?;
                let text = format!("{} entfernt", g.notwege.remove(i).name);
                (Some(g), text)
            }
            Self::Entfernen { .. } => {
                vorhanden()?;
                (None, "Gefälledämmung und Notwege entfernt".into())
            }
        };
        if let (Some(g), Self::Gefaelle { .. }) = (&neu, self) {
            // Unmögliche Angaben kommen nicht ins Projekt. Entfernen bleibt
            // möglich, auch wenn das Dach inzwischen nicht mehr passt.
            g.pruefe()?;
            super::stand(&d, g)?;
        }
        if neu == alt {
            return Err("Der Vorgang ändert nichts.".into());
        }
        let liste = &mut b.flachdach.daecher;
        match (liste.iter().position(|g| g.dach == id), neu) {
            (Some(i), Some(g)) => liste[i] = g,
            (Some(i), None) => {
                liste.remove(i);
            }
            (None, Some(g)) => liste.push(g),
            (None, None) => {}
        }
        Ok(format!("{} · {text}", d.name))
    }
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Ohne Gefälleangabe nach der Änderung gibt es kein Ergebnis.
    pub ergebnis: Option<Ergebnis>,
    epoch: u64,
}

impl Plan {
    pub(crate) fn flachdach_pruefen(&self, v: &Vorgang) -> R<Wechsel> {
        let mut book = self.book.clone();
        let text = v.anwenden(&mut book)?;
        let ergebnis = finden(&book, v.dach()).and_then(|g| auswerten(&book, g).ok());
        Ok(Wechsel { book, text, ergebnis, epoch: self.revision.epoch() })
    }
    pub(crate) fn flachdach_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Gefälledämmung erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt.
    pub(crate) fn flachdach_setzen(&mut self, v: &Vorgang) -> R<String> {
        let w = self.flachdach_pruefen(v)?;
        self.flachdach_uebernehmen(w)
    }
}
