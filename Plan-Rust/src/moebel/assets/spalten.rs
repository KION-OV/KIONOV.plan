//! Anordnung von links nach rechts in der Möbelachse. Handwerkzeug und
//! Dialog ändern genau dieselbe Liste. Außenmaße und Materialien bleiben.
use super::*;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Layout {
    NachLinks,
    NachRechts,
    KopieLinks,
    KopieRechts,
    SpiegelLinks,
    SpiegelRechts,
    Spiegeln,
    SchrankSpiegeln,
    LeerLinks,
    LeerRechts,
    Entfernen,
}
use Layout::*;
impl Bay {
    // Eine fehlende Vorgabe bleibt am Anschlag bzw. an der Spalte gebunden.
    // Bei einzelnen Schubladen ist 0 die explizite automatische Mitte.
    fn mirror(&mut self) {
        self.front = match self.front {
            Front::Left => Front::Right,
            Front::Right => Front::Left,
            other => other,
        };
        for x in self
            .grip_x
            .iter_mut()
            .chain(self.drawers.values_mut().filter_map(|row| row.x.as_mut()))
        {
            if (5..=95).contains(x) {
                *x = 100 - *x;
            }
        }
    }
}
impl Layout {
    pub(super) fn allowed(self, index: usize, len: usize) -> bool {
        index < len
            && match self {
                NachLinks => index > 0,
                NachRechts => index + 1 < len,
                Spiegeln | SchrankSpiegeln => true,
                Entfernen => len > 1,
                _ => len < 10,
            }
    }
    pub(super) fn apply(self, a: &mut Asset, at: usize) -> Option<usize> {
        let bays = &mut a.bays;
        if !self.allowed(at, bays.len()) {
            return None;
        }
        let destination = match self {
            Spiegeln => {
                bays[at].mirror();
                at
            }
            SchrankSpiegeln => {
                a.back.mirror(bays.len());
                bays.reverse();
                for b in bays.iter_mut() {
                    b.mirror();
                }
                bays.len() - 1 - at
            }
            NachLinks | NachRechts => {
                let other = if self == NachLinks { at - 1 } else { at + 1 };
                bays.swap(at, other);
                other
            }
            Entfernen => {
                bays.remove(at);
                a.back.remove(at, bays.len());
                at.min(bays.len() - 1)
            }
            _ => {
                let offset = usize::from(matches!(self, KopieRechts | LeerRechts | SpiegelRechts));
                let mut next = if matches!(self, LeerLinks | LeerRechts) {
                    Bay::new(Front::Open, 0)
                } else {
                    bays[at].clone()
                };
                if matches!(self, SpiegelLinks | SpiegelRechts) {
                    next.mirror();
                }
                bays.insert(at + offset, next);
                a.back.insert(at + offset);
                at + offset
            }
        };
        Some(destination)
    }
    pub(super) fn label(self, it: bool) -> &'static str {
        let (de, ita) = match self {
            NachLinks => ("Nach links verschoben", "Spostata a sinistra"),
            NachRechts => ("Nach rechts verschoben", "Spostata a destra"),
            KopieLinks => ("Kopie links", "Copia a sinistra"),
            KopieRechts => ("Kopie rechts", "Copia a destra"),
            SpiegelLinks => ("Spiegelkopie links", "Copia speculare a sinistra"),
            SpiegelRechts => ("Spiegelkopie rechts", "Copia speculare a destra"),
            Spiegeln => ("Spalte gespiegelt", "Colonna specchiata"),
            SchrankSpiegeln => ("Schrank gespiegelt", "Armadio specchiato"),
            LeerLinks => ("Neue Spalte links", "Nuova colonna a sinistra"),
            LeerRechts => ("Neue Spalte rechts", "Nuova colonna a destra"),
            Entfernen => ("Spalte entfernt", "Colonna eliminata"),
        };
        if it {
            ita
        } else {
            de
        }
    }
    pub(super) fn split(text: &str) -> Option<(Self, &str)> {
        let (head, rest) = text
            .split_once(" und ")
            .or_else(|| text.split_once(" e "))
            .unwrap_or((text, ""));
        let layout = match head {
            "spiegeln" | "specchia" if rest.is_empty() => Spiegeln,
            "ganzen schrank spiegeln" | "specchia tutto l'armadio" if rest.is_empty() => {
                SchrankSpiegeln
            }
            "gespiegelt links duplizieren"
            | "gespiegelt nach links duplizieren"
            | "dupliziere gespiegelt nach links"
            | "duplica speculare a sinistra" => SpiegelLinks,
            "gespiegelt rechts duplizieren"
            | "gespiegelt nach rechts duplizieren"
            | "dupliziere gespiegelt nach rechts"
            | "duplica speculare a destra" => SpiegelRechts,
            "nach links verschieben" | "verschiebe nach links" | "sposta a sinistra" => NachLinks,
            "nach rechts verschieben" | "verschiebe nach rechts" | "sposta a destra" => NachRechts,
            "links duplizieren"
            | "dupliziere links"
            | "dupliziere nach links"
            | "duplica a sinistra" => KopieLinks,
            "rechts duplizieren"
            | "dupliziere rechts"
            | "dupliziere nach rechts"
            | "duplica a destra" => KopieRechts,
            "links leer einfügen" | "inserisci a sinistra vuota" => LeerLinks,
            "rechts leer einfügen" | "inserisci a destra vuota" => LeerRechts,
            "ganze spalte entfernen" | "elimina colonna intera" if rest.is_empty() => Entfernen,
            _ => return None,
        };
        Some((layout, rest))
    }
    // Nur explizite Spaltenbefehle auf die gebundene Auswahl beziehen.
    pub(super) fn follow(line: &str) -> Option<(bool, String)> {
        let line = line
            .strip_prefix("und ")
            .or_else(|| line.strip_prefix("e "))
            .unwrap_or(line);
        match line {
            "spiegle diese spalte"
            | "spiegel diese spalte"
            | "spiegle die spalte"
            | "spiegel die spalte" => return Some((false, "spiegeln".into())),
            "specchia questa colonna" | "specchia la colonna" => {
                return Some((true, "specchia".into()))
            }
            "spiegle den schrank"
            | "spiegel den schrank"
            | "diesen schrank spiegeln"
            | "schrank spiegeln"
            | "spiegle den ganzen schrank"
            | "spiegel den ganzen schrank"
            | "ganzen schrank spiegeln" => return Some((false, "ganzen schrank spiegeln".into())),
            "specchia tutto l'armadio" | "specchia l'armadio" => {
                return Some((true, "specchia tutto l'armadio".into()))
            }
            "entferne diese spalte" | "diese spalte entfernen" => {
                return Some((false, "ganze spalte entfernen".into()))
            }
            "elimina questa colonna" => return Some((true, "elimina colonna intera".into())),
            _ => (),
        }
        for (prefix, replacement, it) in [
            ("verschiebe diese spalte ", "verschiebe ", false),
            ("dupliziere diese spalte ", "dupliziere ", false),
            ("mach diese spalte ", "", false),
            ("mache diese spalte ", "", false),
            ("diese spalte ", "", false),
            ("sposta questa colonna ", "sposta ", true),
            ("duplica questa colonna ", "duplica ", true),
            ("questa colonna ", "", true),
            (
                "füge links daneben 1 leere spalte 1",
                "links leer einfügen",
                false,
            ),
            (
                "füge rechts daneben 1 leere spalte 1",
                "rechts leer einfügen",
                false,
            ),
            (
                "inserisci 1 colonna vuota a destra",
                "inserisci a destra vuota",
                true,
            ),
            (
                "inserisci 1 colonna vuota a sinistra",
                "inserisci a sinistra vuota",
                true,
            ),
        ] {
            if let Some(tail) = line.strip_prefix(prefix) {
                return Some((it, format!("{replacement}{tail}")));
            }
        }
        None
    }
    pub(super) fn mentioned(text: &str) -> bool {
        text.split_whitespace().any(|w| {
            w.starts_with("dupliz")
                || w.contains("spiegel")
                || w.starts_with("specchi")
                || w.starts_with("specular")
                || w.starts_with("duplic")
                || w.starts_with("verschieb")
                || w.starts_with("spost")
                || matches!(
                    w,
                    "kopie"
                        | "kopiere"
                        | "copia"
                        | "einfügen"
                        | "entfernen"
                        | "entferne"
                        | "löschen"
                        | "lösche"
                        | "elimina"
                        | "inserisci"
                )
        })
    }
}
