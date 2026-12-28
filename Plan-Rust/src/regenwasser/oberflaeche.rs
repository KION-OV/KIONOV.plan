//! LAND-11 · Geländeflächen, die in die Rückhaltung oder Versickerung
//! entwässern. Die Einzugsgebiete kommen aus dem Geländemodell und stehen als
//! eigene Eingaben neben den Fallrohren. So folgt die Bemessung jeder Änderung
//! am Gelände.
use super::speicher::Anlage;
use super::*;
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::wasser;
use crate::rechnung::{Art, Eingabe, Rechenmodell};
use crate::trinkwasser::block::{Meldung, Stufe};

pub(super) struct Zulauf {
    key: String,
    name: String,
    m2: f64,
}
/// Zuläufe vom Gelände. Was fehlt, steht als offener Befund in der Liste, dann
/// entstehen keine Rechenschritte mit zu kleiner Fläche.
pub(super) fn zulaeufe(b: &Book, a: Anlage, befunde: &mut Vec<Meldung>) -> Vec<Zulauf> {
    let sicker = a == Anlage::Versickerung;
    let alle = match wasser::zufluss(b, sicker) {
        Ok(v) => v,
        Err(e) => {
            let text = format!("Zulauf vom Gelände · {e}");
            befunde.push(Meldung::neu(Stufe::Offen, None, text));
            return vec![];
        }
    };
    // Den Regen auf eine Mulde rechnet REG-03 schon mit ihrer
    // Versickerungsfläche. Bei der Rigole zählt ihre Geländefläche mit.
    let art = b.regenwasser.versickerung.text("art");
    let samt_anlage = !sicker || art == Some("rigole");
    let mut v = vec![];
    for u in alle {
        let Some([ohne, mit]) = u.wirksam else {
            let text = format!(
                "{} „{}“ · Abflussbeiwert fehlt für {}. Im Gelände unter „Oberflächenwasser“ mit Quelle eintragen.",
                u.art,
                u.name,
                u.offen.join(", ")
            );
            befunde.push(Meldung::neu(Stufe::Offen, None, text));
            continue;
        };
        v.push(Zulauf {
            key: format!("{}/gelaende/{}", a.key(), u.kennung),
            name: format!("{} · {}", u.kennung, u.name),
            m2: if samt_anlage { mit } else { ohne },
        });
    }
    v
}
/// Hängt die Zuläufe an den Flächenschritt der Anlage.
pub(super) fn eintragen(r: &mut Rechenmodell, a: Anlage, zulaeufe: &[Zulauf]) {
    for z in zulaeufe {
        let e = Eingabe::neu(
            Art::Geometrie,
            z.m2,
            "m²",
            &z.name,
            "Einzugsgebiet im geplanten Gelände",
        );
        r.eingabe(z.key.clone(), e);
        if let Some(s) = r.schritte.get_mut(&format!("{}-flaeche", a.key())) {
            s.eingaben.push(z.key.clone());
        }
    }
}
