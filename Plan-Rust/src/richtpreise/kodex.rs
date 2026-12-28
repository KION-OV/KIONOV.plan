//! Kodexe und Ausgaben. Der Präfix `BOL26_` nennt Land und Jahr und wechselt
//! mit jeder Ausgabe. Der Rest des Kodex heißt hier Stamm und bleibt gleich.
use serde::{Deserialize, Serialize};

/// Eine Ausgabe des Verzeichnisses, zum Beispiel 2026 oder 2025/1.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ausgabe {
    /// Land im Präfix, für Südtirol `BOL`.
    pub land: String,
    pub jahr: u16,
    /// Fassung im Jahr. Die erste Fassung ist 0.
    pub fassung: u16,
}
impl Ausgabe {
    /// Präfix aller Kodexe, zum Beispiel `BOL26_`.
    pub fn praefix(&self) -> String {
        format!("{}{:02}_", self.land, self.jahr % 100)
    }
    /// 2026 oder 2025/1.
    pub fn text(&self) -> String {
        if self.fassung == 0 {
            self.jahr.to_string()
        } else {
            format!("{}/{}", self.jahr, self.fassung)
        }
    }
    pub fn pruefe(&self) -> Result<(), String> {
        if self.land.len() == 3
            && self.land.bytes().all(|b| b.is_ascii_uppercase())
            && (2000..2100).contains(&self.jahr)
            && self.fassung < 100
        {
            Ok(())
        } else {
            Err("Die Ausgabe des Richtpreisverzeichnisses ist ungültig.".into())
        }
    }
    /// Zeitraum, in dem die Ausgabe gilt.
    pub fn gueltigkeit(&self) -> Gueltigkeit {
        Gueltigkeit {
            ab: VEROEFFENTLICHT
                .iter()
                .find(|(l, j, f, _)| *l == self.land && *j == self.jahr && *f == self.fassung)
                .map(|v| v.3.to_owned()),
            bis: format!("{}-12-31", self.jahr),
            uebergang_bis: format!("{}-06-30", self.jahr + 1),
        }
    }
}

/// Datum im Amtsblatt je Ausgabe. Es steht nicht in den XML-Dateien.
/// 2026: Beschluss der Landesregierung Nr. 511 vom 26.06.2026, Amtsblatt Nr. 26
/// vom 30.06.2026, Rundschreiben der AOV Nr. 2 vom 09.07.2026.
const VEROEFFENTLICHT: &[(&str, u16, u16, &str)] = &[("BOL", 2026, 0, "2026-06-30")];

/// Alle Daten als JJJJ-MM-TT, Grenzen eingeschlossen.
///
/// Das Ende folgt aus Art. 4 Abs. 2 Anhang I.14 GvD 36/2023: Ein
/// Richtpreisverzeichnis endet jedes Jahr am 31. Dezember. Übergangsweise gilt
/// es bis zum 30. Juni des Folgejahres für auszuschreibende Projekte, die bis
/// dahin genehmigt wurden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Gueltigkeit {
    /// Unbekannt, solange das Datum der Veröffentlichung nicht belegt ist.
    pub ab: Option<String>,
    pub bis: String,
    pub uebergang_bis: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Geltung {
    NochNicht,
    Gueltig,
    /// Nur noch für bestimmte, bereits genehmigte Projekte.
    Uebergang,
    Abgelaufen,
}
impl Gueltigkeit {
    /// Geltung am Stichtag JJJJ-MM-TT.
    pub fn am(&self, tag: &str) -> Geltung {
        if self.ab.as_deref().is_some_and(|ab| tag < ab) {
            Geltung::NochNicht
        } else if tag <= self.bis.as_str() {
            Geltung::Gueltig
        } else if tag <= self.uebergang_bis.as_str() {
            Geltung::Uebergang
        } else {
            Geltung::Abgelaufen
        }
    }
}

/// Zerlegt `BOL26_02.04.68.01.A` in Land, zweistelliges Jahr und Stamm.
pub(super) fn zerlegen(kodex: &str) -> Option<(&str, u16, &str)> {
    let (vorn, stamm) = kodex.split_once('_')?;
    if vorn.len() != 5 || !vorn.is_ascii() || stamm.is_empty() {
        return None;
    }
    let (land, jahr) = vorn.split_at(3);
    if !land.bytes().all(|b| b.is_ascii_uppercase()) || !jahr.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((land, jahr.parse().ok()?, stamm))
}

/// Fünf durch Punkt getrennte Gruppen aus Ziffern und Großbuchstaben.
pub(super) fn stamm_ok(stamm: &str) -> bool {
    stamm.len() <= 32
        && stamm.split('.').count() == 5
        && stamm.split('.').all(|g| {
            !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        })
}

/// Die ersten `n` Gruppen eines Stamms, etwa das Kapitel `02`.
pub(super) fn gruppen(stamm: &str, n: usize) -> &str {
    match stamm.match_indices('.').nth(n - 1) {
        Some((i, _)) => &stamm[..i],
        None => stamm,
    }
}
