//! LAND-11 · Geländeflächen, die in die Rückhaltung oder Versickerung
//! entwässern. Die Einzugsgebiete kommen aus dem Geländemodell und stehen als
//! eigene Eingaben neben den Fallrohren. So folgt die Bemessung jeder Änderung
//! am Gelände.
//!
//! REG-04: Führt eine Leitung zur Anlage, kommen auch Vorbauten und Balkone
//! dazu, ebenso Anlagen im Gelände ohne eigene Angabe zum Ziel.
use super::speicher::Anlage;
use super::verbund;
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::wasser;
use crate::kern::Doc;
use crate::rechnung::{Art, Eingabe, Rechenmodell};
use crate::trinkwasser::block::{Meldung, Stufe};

pub(super) enum Zulauf {
    Gelaende { key: String, name: String, m2: f64 },
    /// Vorbau oder Balkon, REG-04.
    Quelle(verbund::Quelle),
}
/// Zuläufe vom Gelände. Was fehlt, steht als offener Befund in der Liste, dann
/// entstehen keine Rechenschritte mit zu kleiner Fläche.
pub(super) fn zulaeufe(d: &Doc, b: &Book, a: Anlage, befunde: &mut Vec<Meldung>) -> Vec<Zulauf> {
    let sicker = a == Anlage::Versickerung;
    let zusatz = verbund::zusatz(d, b, a);
    let alle = match wasser::zufluss(b, sicker, &zusatz.anlagen) {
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
        v.push(Zulauf::Gelaende {
            key: format!("{}/gelaende/{}", a.key(), u.kennung),
            name: format!("{} · {}", u.kennung, u.name),
            m2: if samt_anlage { mit } else { ohne },
        });
    }
    for q in zusatz.quellen {
        for t in &q.fehlt {
            befunde.push(Meldung::neu(Stufe::Offen, None, format!("{} · {t}", q.name)));
        }
        v.push(Zulauf::Quelle(q));
    }
    v
}
/// Hängt die Zuläufe an den Flächenschritt der Anlage.
pub(super) fn eintragen(r: &mut Rechenmodell, b: &Book, a: Anlage, zulaeufe: &[Zulauf]) {
    for z in zulaeufe {
        let bezug = match z {
            Zulauf::Gelaende { key, name, m2 } => {
                let stand = "Einzugsgebiet im geplanten Gelände";
                r.eingabe(key.clone(), Eingabe::neu(Art::Geometrie, *m2, "m²", name, stand));
                key.clone()
            }
            Zulauf::Quelle(q) => verbund::quelle_eintragen(r, b, q, None),
        };
        if let Some(s) = r.schritte.get_mut(&format!("{}-flaeche", a.key())) {
            s.eingaben.push(bezug);
        }
    }
}
