//! Zonen als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `<grenzart>_<zone>` | Summe der Grenzflächen in m² |
//! | `boden_<zone>`, `volumen_<zone>` | Summe der Räume |
//! | `last_<zone>` | Summe der inneren Lasten in W |
//! | `zuluft_`, `abluft_`, `ein_`, `aus_<zone>` | Summe der Luftmengen in m³/h |
//! | `wechsel_<raum>` | Luftwechsel mal Volumen in m³/h |
//! | `aussenluft_<zone>` | Summe der Außenluft aus dem Luftwechsel |
//!
//! Statt der Zone steht `gebaeude` für das ganze Haus. Eine gemeinsame Fläche
//! ist genau eine Eingabe. Beide Zonen und das Gebäude lesen dieselbe. Der
//! Rechenstand weist eine doppelte Eingabe in einem Schritt zurück.
use super::R;
use crate::rechnung::{pruefsumme, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte};

const REGEL: (&str, &str) = ("KIONOV.plan Summen je thermischer Zone ohne Nachweis", "ENE-01 v1");
const FLAECHE: (&str, u32) = ("Summe der Flächen", 1);
const VOLUMEN: (&str, u32) = ("Summe der Volumen", 1);
const LAST: (&str, u32) = ("Summe der inneren Lasten", 1);
const LUFT: (&str, u32) = ("Summe der Luftmengen", 1);
const WECHSEL: (&str, u32) = ("Außenluft aus Luftwechsel und Volumen", 1);

const VERFAHREN: &[Verfahren] = &[
    Verfahren { name: FLAECHE.0, version: FLAECHE.1, rechne: |w| summe(w, "m²") },
    Verfahren { name: VOLUMEN.0, version: VOLUMEN.1, rechne: |w| summe(w, "m³") },
    Verfahren { name: LAST.0, version: LAST.1, rechne: |w| summe(w, "W") },
    Verfahren { name: LUFT.0, version: LUFT.1, rechne: |w| summe(w, "m³/h") },
    Verfahren { name: WECHSEL.0, version: WECHSEL.1, rechne: wechsel },
];

fn summe(w: &Werte, einheit: &str) -> R<Ausgabe> {
    let (mut s, mut n) = (0., 0.);
    let keys: Vec<String> = w.schluessel().map(str::to_owned).collect();
    for k in &keys {
        s += w.get(k, einheit)?;
        n += 1.;
    }
    let mut a = Ausgabe::default();
    a.wert("summe", s).zwischenwert("anzahl", n, "1");
    Ok(a)
}
fn wechsel(w: &Werte) -> R<Ausgabe> {
    let (mut n, mut v) = (None, None);
    let keys: Vec<String> = w.schluessel().map(str::to_owned).collect();
    for k in &keys {
        if k.starts_with("luftwechsel/") {
            n = Some(w.get(k, "1/h")?);
        } else {
            v = Some(w.get(k, "m³")?);
        }
    }
    let (n, v) = n.zip(v).ok_or("Luftwechsel oder Volumen fehlt.")?;
    let mut a = Ausgabe::default();
    a.wert("summe", n * v);
    Ok(a)
}

/// Was ein Schritt zusammenzählt. Bestimmt Verfahren und Einheit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mass {
    Flaeche,
    Volumen,
    Last,
    Luft,
}
impl Mass {
    pub fn einheit(self) -> &'static str {
        match self {
            Self::Flaeche => "m²",
            Self::Volumen => "m³",
            Self::Last => "W",
            Self::Luft => "m³/h",
        }
    }
}

/// Raumschlüssel nennen alle Wände und können lang sein.
pub(super) fn kurz(key: &str) -> String {
    format!("r{}", &pruefsumme(&key)[..12])
}
fn begrenzt(t: &str, ersatz: &str) -> String {
    if t.trim().is_empty() {
        ersatz.into()
    } else {
        t.chars().take(192).collect()
    }
}

pub(super) struct Bau(Rechenmodell);
impl Bau {
    pub fn neu(kennung: &str, index: &str) -> Self {
        let fachmodell =
            Some(Herkunft { objekt: begrenzt(kennung, "Plan ohne Kennung"), stand: begrenzt(index, "ohne Planindex") });
        Self(Rechenmodell { fachmodell, ..Default::default() })
    }
    pub fn eingabe(&mut self, key: &str, art: crate::rechnung::Art, wert: f64, einheit: &str, objekt: &str, stand: &str) {
        let e = Eingabe::neu(art, wert, einheit, &begrenzt(objekt, "ohne Kennung"), &begrenzt(stand, "ohne Stand"));
        self.0.eingabe(key, e);
    }
    /// Summe der genannten Eingaben. Ohne Eingaben entsteht kein Schritt.
    pub fn summe(&mut self, schritt: &str, mass: Mass, eingaben: Vec<String>) {
        if eingaben.is_empty() {
            return;
        }
        let methode = match mass {
            Mass::Flaeche => FLAECHE,
            Mass::Volumen => VOLUMEN,
            Mass::Last => LAST,
            Mass::Luft => LUFT,
        };
        self.0.schritt(schritt, methode, REGEL, eingaben, &[("summe", mass.einheit())]);
    }
    /// Außenluft eines Raums. Liefert den Bezug auf das Ergebnis.
    pub fn wechsel(&mut self, raum: &str) -> String {
        let schritt = format!("wechsel_{raum}");
        let eingaben = vec![format!("luftwechsel/{raum}"), format!("volumen/{raum}")];
        self.0.schritt(&schritt, WECHSEL, REGEL, eingaben, &[("summe", "m³/h")]);
        format!("{schritt}.summe")
    }
    pub fn rechne(self) -> R<Rechenstand> {
        let mut stand = Rechenstand::default();
        stand.uebernehme(self.0)?;
        stand.rechne(VERFAHREN)?;
        // Das Archiv dient Freigaben. Hier würde es nur Speicher belegen.
        stand.archiv.clear();
        for (k, e) in &stand.ergebnisse {
            if e.gueltig().is_none() {
                return Err(format!("Der Rechenschritt {k} der thermischen Zonen lieferte kein Ergebnis."));
            }
        }
        Ok(stand)
    }
}
