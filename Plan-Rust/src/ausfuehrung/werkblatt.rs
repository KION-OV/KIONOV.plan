//! PLN-16 · Werkblätter 1:20 für Fenster, Türen, Treppen und Bäder. Vier
//! Blattarten des Planbuchs mit gemeinsamer Auswahl für Hand und KI-Agent.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`typen`] | Gleiche Öffnungen zusammenfassen, Angaben aus den Listen |
//! | [`treppendaten`], [`baddaten`] | Maße und fehlende Angaben |
//! | [`schnitt`] | Wand an einer Öffnung, waagrecht und senkrecht |
//! | [`fensterblatt`], [`treppenplan`], [`badplan`] | Zeichnung |
//! | [`blatt`] | Textfelder, Tabellen, Blattangaben für Legende und Prüfung |
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::Doc;
use crate::planbuch::abwicklung;
use crate::planbuch::blattarten::{Angebot, Blattart};
use crate::treppe::Kennung;
use serde::{Deserialize, Serialize};

mod baddaten;
mod badplan;
pub(crate) mod beispiel;
mod blatt;
mod fensterblatt;
mod schnitt;
#[cfg(test)]
mod tests;
mod treppendaten;
mod treppenplan;
pub(crate) mod typen; // Fensterblätter in der Offenliste: KI-16

use typen::Art;

const MASSSTAEBE: &[u32] = &[20, 10, 25, 50];

pub(crate) static FENSTER: Blattart = Blattart {
    name: "fensterblatt",
    kuerzel: "FE",
    massstaebe: MASSSTAEBE,
    titel: |m, b, o| typtitel(m, b, o, Art::Fenster),
    angebot: |d, b| typangebot(d, b, Art::Fenster),
    zeichnen: fensterblatt::fenster,
    ausfuehrung: true,
};
pub(crate) static TUEREN: Blattart = Blattart {
    name: "tuerblatt",
    kuerzel: "TU",
    massstaebe: MASSSTAEBE,
    titel: |m, b, o| typtitel(m, b, o, Art::Tuer),
    angebot: |d, b| typangebot(d, b, Art::Tuer),
    zeichnen: fensterblatt::tuer,
    ausfuehrung: true,
};
pub(crate) static TREPPEN: Blattart = Blattart {
    name: "treppenplan",
    kuerzel: "TR",
    massstaebe: MASSSTAEBE,
    titel: treppentitel,
    angebot: |_, b| angebote(treppendaten::kennungen(b).into_iter().map(Kennung::schluessel), true),
    zeichnen: treppenplan::zeichnen,
    ausfuehrung: true,
};
pub(crate) static BAEDER: Blattart = Blattart {
    name: "badplan",
    kuerzel: "BA",
    massstaebe: MASSSTAEBE,
    titel: badtitel,
    // Ein Hotel hat viele gleiche Bäder. Ihre Blätter werden einzeln angelegt.
    angebot: |d, b| angebote(baddaten::raeume(d, b).into_iter().map(|r| r.key), false),
    zeichnen: badplan::zeichnen,
    ausfuehrung: true,
};

fn angebote(objekte: impl Iterator<Item = String>, im_satz: bool) -> Vec<Angebot> {
    objekte.map(|objekt| Angebot { objekt, massstab: 20, im_satz }).collect()
}
fn typangebot(d: &Doc, b: &Book, art: Art) -> Vec<Angebot> {
    angebote(typen::gruppen(d, b, art).iter().map(typen::Gruppe::objekt), true)
}
fn typtitel(m: &Meta, b: &Book, objekt: &str, art: Art) -> String {
    let (name, wie, k) = match art {
        Art::Fenster => (m.t("Fensterblatt", "Scheda finestra", "Window sheet", "Fiche fenêtre"), "wie", 'F'),
        Art::Tuer => (m.t("Türblatt", "Scheda porta", "Door sheet", "Fiche porte"), "wie", 'T'),
    };
    let anker = objekt.rsplit_once(';').map_or(objekt, |x| x.0);
    // Die Nummer führt das Modell. Hier genügt die Ausstattung mit ihrer Kennung.
    let Some((id, a)) = b.oeffnungen.0.iter().find(|(id, _)| typen::schluessel(b, **id) == anker) else {
        return name.into();
    };
    let bauart = crate::oeffnung::vorlage(&a.vorlage).map_or(a.vorlage.as_str(), |v| v.titel);
    let wie = m.t(wie, "come", "as", "comme");
    format!("{name}  ·  {bauart}  ·  {wie} {k}-{id:02}")
}
fn treppentitel(m: &Meta, b: &Book, objekt: &str) -> String {
    let art = m.t("Treppenplan", "Pianta scala", "Stair plan", "Plan d'escalier");
    match treppendaten::treppe(b, objekt) {
        Ok((h, s)) => format!("{art}  ·  {}", crate::treppe::oeffnung::name(h, s.kennung())),
        Err(_) => art.into(),
    }
}
fn badtitel(m: &Meta, b: &Book, key: &str) -> String {
    let art = m.t("Badplan", "Pianta bagno", "Bathroom plan", "Plan de salle de bains");
    match b.rooms.named_rooms().find(|r| r.1 == key) {
        Some((ix, _, name)) => format!("{art}  ·  {}  ·  {name}", b.level_name(ix)),
        None => art.into(),
    }
}

/// Welche Werkblätter ein Auftrag anlegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Auswahl {
    Fenster,
    Tueren,
    Treppen,
    Baeder,
}
impl Auswahl {
    pub const ALLE: [Self; 4] = [Self::Fenster, Self::Tueren, Self::Treppen, Self::Baeder];
    pub fn schluessel(self) -> &'static str {
        match self {
            Self::Fenster => "fenster",
            Self::Tueren => "tueren",
            Self::Treppen => "treppen",
            Self::Baeder => "baeder",
        }
    }
    pub fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Fenster => m.t("Fensterblätter", "Schede finestre", "Window sheets", "Fiches fenêtres"),
            Self::Tueren => m.t("Türblätter", "Schede porte", "Door sheets", "Fiches portes"),
            Self::Treppen => m.t("Treppenpläne", "Piante scale", "Stair plans", "Plans d'escaliers"),
            Self::Baeder => m.t("Badpläne", "Piante bagni", "Bathroom plans", "Plans de salles de bains"),
        }
    }
    pub fn blattart(self) -> &'static Blattart {
        match self {
            Self::Fenster => &FENSTER,
            Self::Tueren => &TUEREN,
            Self::Treppen => &TREPPEN,
            Self::Baeder => &BAEDER,
        }
    }
    fn art(self) -> Option<Art> {
        match self {
            Self::Fenster => Some(Art::Fenster),
            Self::Tueren => Some(Art::Tuer),
            _ => None,
        }
    }
}

/// Ein Gegenstand mit seinem Namen für Auswahl und Auszug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gegenstand {
    pub objekt: String,
    pub name: String,
    /// Weitere Bezeichnungen, unter denen er zu finden ist.
    alias: Vec<String>,
}
pub(crate) fn gegenstaende(doc: &Doc, book: &Book, auswahl: Auswahl) -> Vec<Gegenstand> {
    if let Some(art) = auswahl.art() {
        return typen::gruppen(doc, book, art)
            .into_iter()
            .map(|g| {
                let nummern = typen::kennungen(doc, book, &g);
                Gegenstand {
                    objekt: g.objekt(),
                    name: format!("{} · {} Stück", typen::nummern(&nummern, 3), nummern.len()),
                    alias: nummern,
                }
            })
            .collect();
    }
    if auswahl == Auswahl::Treppen {
        let namen = treppendaten::kennungen(book).into_iter().filter_map(|k| {
            let h = book.house.as_ref()?;
            Some(Gegenstand { objekt: k.schluessel(), name: crate::treppe::oeffnung::name(h, k), alias: Vec::new() })
        });
        return namen.collect();
    }
    let raum = |r: abwicklung::Raumort| Gegenstand {
        objekt: r.key,
        name: format!("{} · {}", book.level_name(r.ix), r.label),
        alias: vec![r.label, r.nummer, r.name],
    };
    baddaten::raeume(doc, book).into_iter().map(raum).collect()
}

/// Gegenstände ohne Werkblatt. `vorhanden` sind die Kennungen der schon
/// angelegten Blätter dieser Art. Ein Typ zählt als vorhanden, wenn eines der
/// Blätter ihn heute zeigt.
pub(crate) fn fehlende(
    doc: &Doc,
    book: &Book,
    auswahl: Auswahl,
    gegenstand: Option<&str>,
    vorhanden: &[String],
) -> Result<Vec<String>, String> {
    let mut alle = gegenstaende(doc, book, auswahl);
    if alle.is_empty() {
        return Err(match auswahl {
            Auswahl::Fenster => "Im Modell gibt es keine Fenster.",
            Auswahl::Tueren => "Im Modell gibt es keine Türen.",
            Auswahl::Treppen => "Im Modell gibt es keine Treppe.",
            Auswahl::Baeder => "Im Modell gibt es kein Bad. Einen Raum so benennen oder Sanitärobjekte einsetzen.",
        }
        .into());
    }
    if let Some(t) = gegenstand.map(str::trim) {
        let gleich = |a: &str| !a.is_empty() && a.to_lowercase() == t.to_lowercase();
        alle.retain(|g| g.objekt == t || gleich(&g.name) || g.alias.iter().any(|a| gleich(a)));
        match alle.len() {
            1 => {}
            0 => return Err(format!("„{t}“ gibt es unter den {} nicht.", auswahl.titel(&book.meta))),
            n => return Err(format!("„{t}“ passt auf {n} Einträge. Bitte genauer angeben.")),
        }
    }
    let da: Vec<String> = match auswahl.art() {
        Some(art) => {
            vorhanden.iter().filter_map(|o| typen::aufloesen(doc, book, art, o).ok()).map(|g| g.objekt()).collect()
        }
        None => vorhanden.to_vec(),
    };
    Ok(alle.into_iter().map(|g| g.objekt).filter(|o| !da.contains(o)).collect())
}
