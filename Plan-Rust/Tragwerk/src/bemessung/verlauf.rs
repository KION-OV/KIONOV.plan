//! STR-18 · Maße über mehrere Durchläufe. Erkennt, ob sich nichts mehr
//! ändert oder ob ein Bauteil zwischen Kandidaten wechselt.
use super::Angabe;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Länge in Metern. Komma und Punkt gelten als Dezimalzeichen.
pub(super) fn laenge(wert: &str, einheit: &str) -> Option<f64> {
    let faktor = match einheit.trim() {
        "mm" => 0.001,
        "cm" => 0.01,
        "m" => 1.,
        _ => return None,
    };
    let v: f64 = wert.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v > 0.).then_some(v * faktor)
}
/// Einheitliche Schreibweise, damit „200 mm“ und „20,0 cm“ gleich sind.
fn text(wert: &str, einheit: &str) -> String {
    match laenge(wert, einheit) {
        Some(x) => {
            let mm = (x * 10_000.).round() / 10.;
            format!("{mm} mm").replace('.', ",")
        }
        None => format!("{} {}", wert.trim(), einheit.trim())
            .trim()
            .to_owned(),
    }
}
impl Angabe {
    pub(crate) fn alt_text(&self) -> String {
        text(&self.vorher, &self.einheit)
    }
    pub(crate) fn neu_text(&self) -> String {
        text(&self.nachher, &self.einheit)
    }
    pub(crate) fn geaendert(&self) -> bool {
        self.alt_text() != self.neu_text()
    }
}

/// Bauteil → Angabe → Wert in einheitlicher Schreibweise.
type Masse = BTreeMap<String, BTreeMap<String, String>>;

/// Ein Maß, das zwischen mehreren Werten wechselt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wechsel {
    pub bauteil: String,
    pub angabe: String,
    pub werte: Vec<String>,
}
impl Wechsel {
    pub fn text(&self) -> String {
        format!(
            "{} · {} wechselt zwischen {}.",
            self.bauteil,
            self.angabe,
            self.werte.join(" und ")
        )
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Schritt {
    /// Kein Maß hat sich geändert.
    Ruhe,
    /// Diese Bauteile haben neue Maße.
    Weiter(BTreeSet<String>),
    /// Dieser Stand kam schon vor. Weiterrechnen würde sich wiederholen.
    Schwingt(Vec<Wechsel>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Verlauf {
    staende: Vec<Masse>,
}
impl Verlauf {
    pub fn laenge(&self) -> usize {
        self.staende.len()
    }
    /// Nimmt die Modellmaße eines Durchlaufs auf. Andere Angaben ändern die
    /// Schnittgrößen nicht und zählen hier nicht.
    pub fn schritt<'a>(
        &mut self,
        angaben: impl IntoIterator<Item = (&'a str, &'a Angabe)>,
    ) -> Schritt {
        let angaben: Vec<_> = angaben.into_iter().filter(|(_, a)| a.im_modell).collect();
        if self.staende.is_empty() {
            self.staende.push(Masse::new());
        }
        // Ein Maß, das neu dazukommt, galt vorher unverändert.
        for (id, a) in &angaben {
            for s in &mut self.staende {
                s.entry((*id).into())
                    .or_default()
                    .entry(a.name.clone())
                    .or_insert_with(|| a.alt_text());
            }
        }
        let mut ist = self.staende.last().cloned().unwrap_or_default();
        for (id, a) in &angaben {
            setzen(&mut ist, id, &a.name, a.alt_text());
        }
        if self.staende.last() != Some(&ist) {
            // Jemand hat Maße von Hand geändert. Ein früherer Wert darf dann
            // wiederkommen, ohne als Wechsel zu gelten.
            self.staende = vec![ist.clone()];
        }
        let mut neu = ist.clone();
        for (id, a) in &angaben {
            setzen(&mut neu, id, &a.name, a.neu_text());
        }
        if neu == ist {
            return Schritt::Ruhe;
        }
        if let Some(i) = self.staende.iter().position(|s| *s == neu) {
            return Schritt::Schwingt(wechsel(&self.staende[i..]));
        }
        let ids = neu
            .iter()
            .filter(|(id, m)| ist.get(*id) != Some(m))
            .map(|(id, _)| id.clone())
            .collect();
        self.staende.push(neu);
        Schritt::Weiter(ids)
    }
}
fn setzen(m: &mut Masse, id: &str, name: &str, wert: String) {
    m.entry(id.into()).or_default().insert(name.into(), wert);
}
fn wechsel(staende: &[Masse]) -> Vec<Wechsel> {
    let mut werte: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for s in staende {
        for (id, m) in s {
            for (name, w) in m {
                let v = werte.entry((id, name)).or_default();
                if !v.contains(w) {
                    v.push(w.clone());
                }
            }
        }
    }
    werte
        .into_iter()
        .filter(|(_, w)| w.len() > 1)
        .map(|((id, name), werte)| Wechsel {
            bauteil: id.into(),
            angabe: name.into(),
            werte,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn breite(vorher: &str, nachher: &str) -> Angabe {
        Angabe {
            name: "Breite".into(),
            vorher: vorher.into(),
            nachher: nachher.into(),
            einheit: "mm".into(),
            im_modell: true,
        }
    }
    #[test]
    fn schreibweise_ist_keine_aenderung() {
        assert!(!breite("200", "200,0").geaendert());
        assert_eq!(text("20", "cm"), text("200", "mm"));
        assert_eq!(text("0.2", "m"), "200 mm");
        assert_eq!(text("172,5", "mm"), "172,5 mm");
        assert_eq!(text("IPE 300", ""), "IPE 300");
        for falsch in ["", "-200", "NaN", "inf", "zwei"] {
            assert_eq!(laenge(falsch, "mm"), None);
        }
        assert_eq!(laenge("200", ""), None);
    }
    #[test]
    fn ruhe_nach_der_letzten_aenderung() {
        let mut v = Verlauf::default();
        let a = breite("200", "240");
        assert_eq!(
            v.schritt([("S-1", &a)]),
            Schritt::Weiter(BTreeSet::from(["S-1".to_owned()]))
        );
        assert_eq!(v.schritt([("S-1", &breite("240", "240"))]), Schritt::Ruhe);
        assert_eq!(v.schritt([]), Schritt::Ruhe);
    }
    #[test]
    fn wechsel_zwischen_zwei_werten() {
        let mut v = Verlauf::default();
        let fest = breite("300", "300");
        v.schritt([("S-1", &breite("200", "240")), ("S-2", &fest)]);
        let Schritt::Schwingt(w) = v.schritt([("S-1", &breite("240", "200")), ("S-2", &fest)])
        else {
            panic!("Wechsel nicht erkannt")
        };
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].bauteil, "S-1");
        assert_eq!(w[0].werte, ["200 mm", "240 mm"]);
    }
    #[test]
    fn eingriff_von_hand_beginnt_neu() {
        let mut v = Verlauf::default();
        v.schritt([("S-1", &breite("200", "240"))]);
        // Von Hand auf 300 gesetzt. 240 ist wieder ein neuer Vorschlag.
        assert!(matches!(
            v.schritt([("S-1", &breite("300", "240"))]),
            Schritt::Weiter(_)
        ));
    }
    #[test]
    fn nachweisangaben_aendern_keine_masse() {
        let mut a = breite("200", "240");
        a.im_modell = false;
        assert_eq!(Verlauf::default().schritt([("S-1", &a)]), Schritt::Ruhe);
    }
}
