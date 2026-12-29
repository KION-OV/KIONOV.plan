//! Die eine Fachoperation der Kostenfortschreibung. Fenster und KI-Agent
//! ändern Stände, Budget und Kurse nur damit.
use super::angaben::{waehrung_pruefen, Budget, Kurs};
use super::vergleich::{vergleichen, Vergleich};
use crate::{
    app::Plan,
    bestand::ansicht::heute,
    detail::Book,
    kern::Doc,
    leistungsverzeichnis::{angaben::Stand, auftrag::aus_modell},
    phasen::varianten,
};
use serde::{Deserialize, Serialize};

pub(super) type R<T> = Result<T, String>;

/// So heißt der heutige Entwurf in jedem Vergleich.
pub(crate) const HEUTE: &str = "Heute";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Mengen, Preise und Aufschläge unter einem Namen festhalten. Ohne
    /// `variante` gilt der Entwurf, sonst die gemerkte Variante mit dieser
    /// Nummer.
    StandFesthalten {
        name: String,
        #[serde(default)]
        variante: Option<u32>,
    },
    StandLoeschen { name: String },
    /// Ohne `betrag` entfällt das Budget.
    Budget {
        /// In Euro.
        #[serde(default)]
        betrag: Option<f64>,
        #[serde(default)]
        mit_aufschlaegen: bool,
    },
    /// Euro je Einheit der Währung. Ohne `euro` entfällt der Kurs.
    Kurs {
        waehrung: String,
        #[serde(default)]
        euro: Option<f64>,
        #[serde(default)]
        quelle: String,
        #[serde(default)]
        datum: String,
    },
    /// Nur eine Auskunft. Ohne Angabe: letzter Stand gegen heute.
    Vergleichen {
        #[serde(default)]
        von: Option<String>,
        #[serde(default)]
        bis: Option<String>,
    },
}

/// Kostenstand zum Modell, wie es jetzt ist.
pub(super) fn stand_heute(doc: &Doc, book: &Book, datum: &str) -> Stand {
    Stand::mit_kosten(HEUTE, datum, &aus_modell(doc, book), book, None)
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Der Auftrag zur Kostenfortschreibung ist unlesbar: {e}"))
    }
    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, doc: &Doc, book: &Book, datum: &str) -> R<Book> {
        let mut b = book.clone();
        match self {
            Self::StandFesthalten { name, variante } => {
                if name.trim().eq_ignore_ascii_case(HEUTE) {
                    return Err("„Heute“ heißt schon der aktuelle Entwurf. Bitte einen anderen Namen wählen.".into());
                }
                let s = match variante {
                    None => Stand::mit_kosten(name, datum, &aus_modell(doc, book), book, None),
                    Some(nr) => {
                        let titel = varianten::variante(book, *nr)?.name;
                        let (d, vb) = varianten::modell(book, *nr)?;
                        let vb = varianten::pruefen((doc, book), &d, vb)?;
                        Stand::mit_kosten(name, datum, &aus_modell(&d, &vb), &vb, Some(titel))
                    }
                };
                b.costs.leistungen.festhalten(s)?;
            }
            Self::StandLoeschen { name } => b.costs.leistungen.loeschen(name)?,
            Self::Budget { betrag, mit_aufschlaegen } => {
                b.costs.fortschreibung.budget = match betrag {
                    Some(v) if v.is_finite() && (0.01..=1e12).contains(v) => {
                        Some(Budget { cent: (v * 100.).round() as i64, mit_aufschlaegen: *mit_aufschlaegen })
                    }
                    Some(_) => return Err("Das Budget muss größer als null sein.".into()),
                    None => None,
                };
            }
            Self::Kurs { waehrung, euro, quelle, datum } => {
                let w = waehrung.trim().to_uppercase();
                waehrung_pruefen(&w)?;
                let kurse = &mut b.costs.fortschreibung.kurse;
                match euro {
                    Some(euro) => {
                        let k = Kurs { euro: *euro, quelle: quelle.trim().into(), datum: datum.trim().into() };
                        k.pruefe()?;
                        kurse.insert(w, k);
                    }
                    None if kurse.remove(&w).is_none() => return Err(format!("Für {w} ist kein Kurs eingetragen.")),
                    None => {}
                }
            }
            Self::Vergleichen { .. } => return Err("Ein Vergleich ändert nichts am Projekt.".into()),
        }
        b.costs.validate()?;
        if b.costs == book.costs {
            return Err("An der Kostenfortschreibung ändert sich nichts.".into());
        }
        Ok(b)
    }
    pub(super) fn text(&self) -> String {
        match self {
            Self::StandFesthalten { name, .. } => format!("Stand „{}“ festgehalten", name.trim()),
            Self::StandLoeschen { name } => format!("Stand „{}“ gelöscht", name.trim()),
            Self::Budget { betrag: Some(_), .. } => "Budget eingetragen".into(),
            Self::Budget { .. } => "Budget entfernt".into(),
            Self::Kurs { waehrung, euro: Some(_), .. } => format!("Kurs für {} eingetragen", waehrung.trim().to_uppercase()),
            Self::Kurs { waehrung, .. } => format!("Kurs für {} entfernt", waehrung.trim().to_uppercase()),
            Self::Vergleichen { .. } => "Kosten verglichen".into(),
        }
    }
    /// Ein Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let book = self.anwenden(&p.doc, &p.book, &heute())?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok(self.text())
    }
}

/// Stand mit diesem Namen, `None` oder „Heute“ für den aktuellen Entwurf.
fn seite(doc: &Doc, book: &Book, name: Option<&str>) -> R<Stand> {
    match name.map(str::trim).filter(|n| !n.eq_ignore_ascii_case(HEUTE)) {
        None => Ok(stand_heute(doc, book, &heute())),
        Some(n) => {
            book.costs.leistungen.stand(n).cloned().ok_or_else(|| format!("Einen Stand „{n}“ gibt es nicht."))
        }
    }
}
/// Vergleich zweier Stände. Ohne `von` gilt der letzte Stand des Entwurfs.
pub(super) fn vergleich(doc: &Doc, book: &Book, von: Option<&str>, bis: Option<&str>) -> R<Vergleich> {
    let von = match von {
        Some(n) => seite(doc, book, Some(n))?,
        None => super::bezug::letzter(book).cloned().ok_or("Es ist noch kein Kostenstand festgehalten.")?,
    };
    let bis = seite(doc, book, bis)?;
    if von.name == bis.name {
        return Err("Für einen Vergleich zwei verschiedene Stände nennen.".into());
    }
    vergleichen(&von, &bis)
}
