//! Was das Projekt für die Kostenfortschreibung speichert.
use crate::{
    detail::Book,
    leistungsverzeichnis::{angaben::Stand, Verzeichnis},
    listen,
    mitrechnung::kosten::katalog::Katalog,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

type R<T> = Result<T, String>;

/// In dieser Währung rechnet PLAN alle Summen.
pub(crate) const WAEHRUNG: &str = "EUR";

/// Euro je Einheit einer fremden Währung, mit Herkunft.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kurs {
    pub euro: f64,
    pub quelle: String,
    pub datum: String,
}
/// Kurse nach Währungskürzel.
pub(crate) type Kurse = BTreeMap<String, Kurs>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Budget {
    pub cent: i64,
    /// Das Budget schließt Nebenkosten und Mehrwertsteuer ein.
    #[serde(default)]
    pub mit_aufschlaegen: bool,
}

/// Teil von [`crate::kosten::Costs`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angaben {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<Budget>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kurse: Kurse,
}
impl Kurs {
    pub fn pruefe(&self) -> R<()> {
        if !(1e-6..=1e6).contains(&self.euro) {
            return Err("Den Kurs als Euro je Einheit der Währung eingeben, größer als null.".into());
        }
        let q = self.quelle.trim();
        if q.is_empty() || self.quelle.chars().count() > 200 || self.quelle.chars().any(char::is_control) {
            return Err("Für den Kurs fehlt die Quelle, höchstens 200 Zeichen.".into());
        }
        if !crate::ausgabe::date_ok(&self.datum) {
            return Err("Für den Kurs fehlt das Datum (JJJJ-MM-TT).".into());
        }
        Ok(())
    }
}
impl Angaben {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.budget.is_some_and(|b| !(1..=100_000_000_000_000).contains(&b.cent)) {
            return Err("Das Budget muss größer als null sein.".into());
        }
        if self.kurse.len() > 20 {
            return Err("Ein Projekt führt höchstens 20 Wechselkurse.".into());
        }
        for (w, k) in &self.kurse {
            waehrung_pruefen(w)?;
            k.pruefe()?;
        }
        Ok(())
    }
}
pub(crate) fn waehrung_pruefen(w: &str) -> R<()> {
    if w.len() != 3 || !w.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("Die Währung als Kürzel mit drei Großbuchstaben eingeben, zum Beispiel CHF.".into());
    }
    if w == WAEHRUNG {
        return Err("Euro braucht keinen Kurs. PLAN rechnet alle Summen in Euro.".into());
    }
    Ok(())
}

/// Ausgabe des Preisverzeichnisses, aus der die Preise eines Stands kommen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preisstand {
    pub ausgabe: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datum: Option<String>,
}
impl Preisstand {
    pub fn aus(k: &Katalog) -> Self {
        Self { ausgabe: k.kopf.ausgabe.text(), datum: k.kopf.gueltigkeit().ab }
    }
    pub fn text(&self) -> String {
        match &self.datum {
            Some(d) => format!("Preisverzeichnis {}, gültig ab {}", self.ausgabe, tag(d)),
            None => format!("Preisverzeichnis {}", self.ausgabe),
        }
    }
}

/// Haus, für das ein Stand gilt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Haus {
    pub kennung: String,
    pub name: String,
}

/// Alles, was zu den Beträgen eines Stands gehört und nicht an einer Position
/// hängt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kostenkopf {
    pub waehrung: String,
    /// Summe der Positionen in Cent.
    pub netto: i64,
    /// Aufschläge in Prozent. Fehlen sie, waren sie nicht angesetzt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nebenkosten: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mwst: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preisstand: Option<Preisstand>,
    /// Name der Variante. Ohne Angabe gilt der Stand für den Entwurf selbst.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variante: Option<String>,
    /// Bei mehreren Häusern: welches gerechnet ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub haus: Option<Haus>,
}
impl Kostenkopf {
    pub fn neu(v: &Verzeichnis, book: &Book, variante: Option<String>) -> Self {
        Self {
            waehrung: WAEHRUNG.into(),
            netto: v.netto,
            nebenkosten: book.costs.gebaeude.nebenkosten,
            mwst: book.costs.gebaeude.mwst,
            preisstand: v.preisstand.clone(),
            variante,
            haus: Self::haus(book),
        }
    }
    /// Das gerechnete Haus, wenn das Projekt mehrere hat.
    pub fn haus(book: &Book) -> Option<Haus> {
        let g = &book.hausgruppe;
        g.aktiv()
            .filter(|_| g.haeuser.len() > 1)
            .map(|h| Haus { kennung: h.kennung.to_string(), name: h.name.to_string() })
    }
    pub fn pruefe(&self, s: &Stand) -> R<()> {
        let summe: i64 = s.positionen.iter().flat_map(|p| p.teile.values()).filter_map(|t| t.cent).sum();
        if summe != self.netto {
            return Err("Die Beträge ergeben nicht die Summe.".into());
        }
        if [self.nebenkosten, self.mwst].into_iter().flatten().any(|p| !(0. ..=100.).contains(&p)) {
            return Err("Ein Aufschlag ist ungültig.".into());
        }
        if self.waehrung.len() != 3 || !self.waehrung.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("Die Währung fehlt.".into());
        }
        Ok(())
    }
}

/// Lage eines Bauteils im Grundriss seines Geschosses, in Metern: von x, y bis
/// x, y. Flächen stehen als umschließendes Rechteck da.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Lage {
    Strecke([f64; 4]),
    Feld([f64; 4]),
}
impl Lage {
    pub fn aus(b: &listen::Bezug) -> Option<Self> {
        let rund = |v: f64| (v * 1000.).round() / 1000.;
        match b {
            listen::Bezug::Strecke(a, b) => Some(Self::Strecke([a.x, a.y, b.x, b.y].map(rund))),
            listen::Bezug::Flaeche(k) if !k.is_empty() => {
                let mut r = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                for p in k {
                    r = [r[0].min(p.x), r[1].min(p.y), r[2].max(p.x), r[3].max(p.y)];
                }
                Some(Self::Feld(r.map(rund)))
            }
            _ => None,
        }
    }
}

/// „2026-12-29“ als „29.12.2026“.
pub(crate) fn tag(d: &str) -> String {
    match d.split('-').collect::<Vec<_>>()[..] {
        [j, m, t] => format!("{t}.{m}.{j}"),
        _ => d.to_owned(),
    }
}
