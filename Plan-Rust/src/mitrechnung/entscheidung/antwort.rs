//! Belegte Antwort auf „Warum ist es teurer geworden?“. Sie entsteht aus den
//! vorhandenen Ergebnissen, ohne Sprachmodell und ohne Versand.
use super::{
    schritt::{aenderungen, Lauf},
    vergleich::{fachname, Gesamtstand, Vergleich},
    zahl,
};
use crate::{
    app::Plan,
    mitrechnung::{
        mengenliste::{self, Einheit},
        Modellstand,
    },
};
use std::collections::BTreeMap;

/// Mehr Mengen machen die Antwort unübersichtlich. Die übrigen werden gezählt.
const MENGEN: usize = 6;

/// Titel, Wert vorher, Wert nachher.
pub(crate) type Angabe = (String, Option<String>, Option<String>);
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Auskunft {
    pub was: String,
    pub angaben: Vec<Angabe>,
    /// Was sich nicht vergleichen lässt, mit Grund.
    pub offen: Vec<String>,
}
impl Auskunft {
    /// Unterschiede zweier Stände. `seiten` sind ihre Namen.
    pub fn neu(was: String, seiten: [&str; 2], a: &Gesamtstand, b: &Gesamtstand) -> Self {
        let v = Vergleich::neu(a, b);
        let (mut angaben, mut offen) = (Vec::new(), Vec::new());
        for f in &v.faecher {
            let name = fachname(f.fach);
            for w in f.werte.iter().filter(|w| w.geaendert()) {
                let (Some(x), Some(y), Some(d)) = (w.vorher, w.nachher, w.delta) else { continue };
                angaben.push((
                    format!("{name} · {}", w.name),
                    Some(zahl::betrag(x, &w.einheit)),
                    Some(format!("{} ({})", zahl::betrag(y, &w.einheit), zahl::differenz(d, &w.einheit))),
                ));
            }
            if let Some(g) = f.grundtext(seiten) {
                offen.push(format!("{name}: {g}"));
            } else if !f.gemeinsam_offen.is_empty() {
                offen.push(format!("{name}: Auf beiden Seiten fehlt {}", f.gemeinsam_offen.join(", ")));
            }
        }
        offen.extend(v.zielkonflikt());
        Self { was, angaben, offen }
    }
    pub fn schritt(a: &Lauf, b: &Lauf) -> Self {
        let was = aenderungen(&a.modell, &b.modell).unwrap_or_else(|| "Weitere Angaben geändert".into());
        let mut s = Self::neu(was, ["vorher", "jetzt"], &a.ergebnis, &b.ergebnis);
        s.angaben.extend(mengen(&a.modell, &b.modell));
        s
    }
    pub fn text(&self) -> String {
        let mut z = vec![format!("{}.", self.was)];
        for (titel, vorher, nachher) in &self.angaben {
            let von = vorher.as_deref().unwrap_or("–");
            z.push(format!("{titel}: {von} → {}", nachher.as_deref().unwrap_or("–")));
        }
        if self.angaben.is_empty() {
            z.push("Keine Kennzahl hat sich messbar geändert.".into());
        }
        z.extend(self.offen.iter().cloned());
        z.join("\n")
    }
}

fn zeichen(e: Einheit) -> &'static str {
    match e {
        Einheit::Stueck => "Stück",
        Einheit::Meter => "m",
        Einheit::Quadratmeter => "m²",
        Einheit::Kubikmeter => "m³",
        Einheit::Kilogramm => "kg",
    }
}
/// Geänderte Mengen aus der gemeinsamen Mengenliste.
fn mengen(a: &Modellstand, b: &Modellstand) -> Vec<Angabe> {
    let mut summe: BTreeMap<(String, Einheit), [f64; 2]> = BTreeMap::new();
    for (seite, m) in [a, b].into_iter().enumerate() {
        for p in mengenliste::liste(m) {
            summe.entry((p.bezeichnung, p.einheit)).or_default()[seite] += p.menge;
        }
    }
    let geaendert: Vec<_> = summe.into_iter().filter(|(_, [x, y])| (y - x).abs() >= 0.005).collect();
    let mut v: Vec<Angabe> = geaendert
        .iter()
        .take(MENGEN)
        .map(|((name, e), [x, y])| {
            let t = |v: f64| Some(zahl::betrag(v, zeichen(*e)));
            (format!("Menge · {name}"), t(*x), t(*y))
        })
        .collect();
    if geaendert.len() > MENGEN {
        v.push(("Weitere geänderte Mengen".into(), None, Some((geaendert.len() - MENGEN).to_string())));
    }
    v
}

/// Fragt der Text nach dem Grund einer geänderten Kennzahl?
pub(crate) fn gefragt(text: &str) -> bool {
    let t = text.to_lowercase();
    let nennt = |w: &[&str]| w.iter().any(|w| t.contains(w));
    nennt(&["warum", "wieso", "weshalb"])
        && (nennt(&["teurer", "billiger", "günstiger"])
            || nennt(&["kosten", "preis", "heizlast", "energie", "auslastung", "ausgelastet", "raumluft"])
                && nennt(&["geworden", "gestiegen", "gesunken", "geändert", "höher", "niedriger", "jetzt"]))
}

impl Plan {
    /// Antwort zum letzten Schritt, wenn danach gefragt wird. `None`, wenn der
    /// Text etwas anderes meint oder noch kein Schritt gerechnet ist.
    pub(crate) fn wirkung_erklaeren(&self, text: &str) -> Option<String> {
        if !gefragt(text) {
            return None;
        }
        let v = &self.entscheidungen.verfolger;
        v.wirkung()?;
        Some(match v.schritt(self.modellrevision()) {
            Some((a, b)) => Auskunft::schritt(a, b).text(),
            None => "Der letzte Schritt wird noch gerechnet. Bitte gleich noch einmal fragen.".into(),
        })
    }
}
