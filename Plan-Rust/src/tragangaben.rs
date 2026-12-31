//! STR-01 · Belegte Tragangaben für KIONOV.struct.
//!
//! PLAN hält je Wand, Decke, Stütze, Träger und Dach fest, ob das Bauteil
//! trägt, nicht trägt oder ungeklärt ist. Eine Aussage braucht Quelle und
//! Stand. Ohne Aussage ist das Bauteil ungeklärt, auch wenn Art, Dicke oder
//! Wandfuß etwas anderes vermuten lassen.
//!
//! PLAN leitet daraus nichts ab. Tragwerkserkennung, Lastpfade, Rechnung und
//! Nachweise gehören zu KIONOV.struct. Änderungen laufen ausschließlich über
//! [`Auftrag`].
use crate::detail::Book;
use crate::stuetze::Teil;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auftrag;
mod bauteile;
mod liste;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::eigenschaften;
pub(crate) use auftrag::Auftrag;
pub(crate) use bauteile::{bauteile, Ziel};
pub(crate) use liste::{wandkern, Liste, Wunsch};

type R<T> = Result<T, String>;

const MAX_ANGABEN: usize = 200_000;

/// Belegte Aussage zur Tragfunktion eines Bauteils.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub tragend: bool,
    /// Plan, Statik oder Untersuchung, aus der die Aussage stammt.
    pub quelle: String,
    /// Ausgabe, Revision oder Datum der Quelle.
    pub stand: String,
}
impl Angabe {
    fn pruefe(&self) -> R<()> {
        text(&self.quelle, 96, "Quelle")?;
        text(&self.stand, 64, "Stand der Quelle")
    }
    pub fn herkunft(&self) -> String {
        format!("{} · {}", self.quelle, self.stand)
    }
}

/// „tragend“, „nicht tragend“ oder „ungeklärt“.
pub(crate) fn titel(a: Option<&Angabe>) -> &'static str {
    match a {
        Some(a) if a.tragend => "tragend",
        Some(_) => "nicht tragend",
        None => "ungeklärt",
    }
}

/// Angaben nach dauerhafter Bauteilkennung. Wände, Geschossplatten und
/// Dachplatte tragen hier dieselbe Kennung wie in der Projektdatei.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tragangaben {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) liste: BTreeMap<String, Angabe>,
}
impl Tragangaben {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub(crate) fn zu(&self, key: &str) -> Option<&Angabe> {
        self.liste.get(key)
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.liste.len() > MAX_ANGABEN {
            return Err("Zu viele Tragangaben im Projekt.".into());
        }
        for (k, a) in &self.liste {
            if k.trim().is_empty() || k.len() > 160 || k.chars().any(char::is_control) {
                return Err("Eine Tragangabe hat keine gültige Bauteilkennung.".into());
            }
            a.pruefe().map_err(|e| format!("Tragangabe {k}: {e}"))?;
        }
        Ok(())
    }
}

/// Stützen, Träger und mehrschichtige Decken vergeben ihre Nummer nach dem
/// Löschen neu. Ihre Angabe endet deshalb mit dem Bauteil, sonst ginge sie
/// auf ein fremdes über. Die übrigen Kennungen werden nicht neu vergeben.
pub(crate) fn abgleichen(book: &mut Book) {
    if book.tragangaben.is_empty() {
        return;
    }
    let (tragwerk, decken) = (&book.tragwerk, &book.decken);
    book.tragangaben.liste.retain(|k, _| {
        let Some((art, nummer)) = k.split_once('/') else {
            return true;
        };
        match (art, nummer.parse::<u32>()) {
            ("stuetze", Ok(id)) => tragwerk.stuetzen.contains_key(&id),
            ("traeger", Ok(id)) => tragwerk.traeger.contains_key(&id),
            ("decke", Ok(id)) => decken.liste.contains_key(&id),
            ("balkon", Ok(id)) => book.balkone.liste.contains_key(&id), // BIM-32
            _ => true,
        }
    });
}

/// Kennung einer Wand aus ihrer Nummer.
pub(crate) fn wand(book: &Book, id: u32) -> String {
    book.identity.key(&format!("item/{id}"))
}
/// Kennung einer mehrschichtigen Decke.
pub(crate) fn decke(id: u32) -> String {
    format!("decke/{id}")
}
/// Kennung einer Stütze oder eines Trägers.
pub(crate) fn stab(teil: Teil) -> String {
    match teil {
        Teil::Stuetze(id) => format!("stuetze/{id}"),
        Teil::Traeger(id) => format!("traeger/{id}"),
    }
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} angeben."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!(
            "{was}: höchstens {max} Zeichen ohne Steuerzeichen."
        ));
    }
    Ok(())
}
