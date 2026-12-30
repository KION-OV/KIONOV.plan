//! Gemeinsame Fachoperation für Fenster und KI-Agent. Ein Schritt im Verlauf.
use super::{kennung, pruefe, schluessel, Angaben, Zusatzlast, R};
use crate::{app::Plan, detail::Book, erschliessung::zahl};
use serde::{Deserialize, Serialize};

/// Kräfte in kN, Längen in m. Bauteile heißen wie im Projekt, etwa T-01.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Beim Träger Anfang und Ende, bei der Stütze Fuß und Kopf.
    Anschluss {
        bauteil: String,
        anfang_biegesteif: bool,
        ende_biegesteif: bool,
    },
    /// Hält die Decke über dem Geschoss die Stützenköpfe?
    Halterung { ebene: usize, x: bool, y: bool },
    /// Setzt eine Last oder ersetzt die mit demselben Namen.
    Last {
        name: String,
        bauteil: String,
        stelle: f64,
        kraft_x: f64,
        kraft_y: f64,
        kraft_unten: f64,
        veraenderlich: bool,
        quelle: String,
    },
    LastEntfernen { name: String },
}
impl Auftrag {
    /// Reine Fachoperation. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, b: &Book) -> R<(Angaben, String)> {
        let mut neu = b.stabmodell.clone();
        let text = match self {
            Self::Anschluss { bauteil, anfang_biegesteif, ende_biegesteif } => {
                let k = schluessel(b, bauteil)?;
                let enden = [*anfang_biegesteif, *ende_biegesteif];
                let namen = if k.starts_with("stuetze") { ["Fuß", "Kopf"] } else { ["Anfang", "Ende"] };
                let art = |steif: bool| if steif { "biegesteif" } else { "gelenkig" };
                let text = format!(
                    "{} · {} {}, {} {}",
                    kennung(&k),
                    namen[0],
                    art(enden[0]),
                    namen[1],
                    art(enden[1])
                );
                if enden == [false; 2] {
                    neu.enden.remove(&k);
                } else {
                    neu.enden.insert(k, enden);
                }
                text
            }
            Self::Halterung { ebene, x, y } => {
                if [*x, *y] == [true; 2] {
                    neu.frei.remove(ebene);
                } else {
                    neu.frei.insert(*ebene, [!x, !y]);
                }
                let wie = match (x, y) {
                    (true, true) => "in beiden Richtungen",
                    (true, false) => "nur in X-Richtung",
                    (false, true) => "nur in Y-Richtung",
                    (false, false) => "nicht",
                };
                format!("Die Decke über {} hält die Stützen {wie}", b.level_name(*ebene))
            }
            Self::Last { name, bauteil, stelle, kraft_x, kraft_y, kraft_unten, veraenderlich, quelle } => {
                let k = schluessel(b, bauteil)?;
                if k.starts_with("traeger") {
                    let id = k.split_once('/').and_then(|k| k.1.parse::<u32>().ok()).unwrap_or_default();
                    let lang = b.tragwerk.traeger.get(&id).map_or(0., |t| t.laenge());
                    if *stelle > lang + 1e-6 {
                        return Err(format!("{} ist nur {} m lang.", kennung(&k), zahl(lang, 2)));
                    }
                }
                let last = Zusatzlast {
                    name: name.trim().into(),
                    bauteil: k,
                    stelle: *stelle,
                    kraft: [*kraft_x, *kraft_y, *kraft_unten],
                    veraenderlich: *veraenderlich,
                    quelle: quelle.trim().into(),
                };
                let text = format!("Zusatzlast „{}“", last.name);
                match neu.lasten.iter_mut().find(|l| l.name == last.name) {
                    Some(alt) => {
                        *alt = last;
                        format!("{text} geändert")
                    }
                    None => {
                        neu.lasten.push(last);
                        format!("{text} gesetzt")
                    }
                }
            }
            Self::LastEntfernen { name } => {
                let i = neu.lasten.iter().position(|l| l.name == name.trim());
                let i = i.ok_or_else(|| format!("Die Zusatzlast „{}“ gibt es nicht.", name.trim()))?;
                neu.lasten.remove(i);
                format!("Zusatzlast „{}“ entfernt", name.trim())
            }
        };
        pruefe(&neu, b.house.as_ref().map_or(1, |h| h.levels.len()))?;
        Ok((neu, text))
    }
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.book)?;
        if neu == p.book.stabmodell {
            return Err("Daran ändert sich nichts.".into());
        }
        let mut book = p.book.clone();
        book.stabmodell = neu;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
