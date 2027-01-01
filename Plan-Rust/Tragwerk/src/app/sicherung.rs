//! STR-13 · Tragwerksstand für das PLAN-Projekt. PLAN bekommt Bytes und legt
//! sie im Projekt ab. Es entsteht keine eigene Datei und es wird nichts
//! gerechnet.
//!
//! Der Stand enthält neben den Eingaben den Modellstand, zu dem sie gehören.
//! Erst damit lässt sich nach einer Änderung in PLAN je Bauteil sagen, was
//! weiter gilt. Rechenergebnisse gehören nicht dazu. Sie entstehen aus den
//! bestätigten Eingaben jederzeit neu.
use super::{
    einbau::{Arbeitsplatz, Gelesen},
    App,
};
use crate::{
    entwurf::{self, Stand},
    plan::{raumdaten::Raum, Bauteil, Bezug, Geschoss, Plan},
    system::{hash, R},
    Abbild,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicBool, Ordering},
};

mod abgleich;
mod einlesen;
mod fachauszug; // PLN-06
mod faecher;
#[cfg(test)]
mod tests;
pub use abgleich::{Abgleich, Bauteillage, Fachlage, Lage};
pub use einlesen::{aus_gesamtmodell, importieren, importieren_mit_modell, Import};
pub(super) use fachauszug::bewehrung;
pub use fachauszug::{fachauszug, Anschluss, Fachauszug}; // PLN-06
pub use faecher::Fachstand;

const FORMAT: &str = "kionov.plan-tragwerk/1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sicherung {
    format: String,
    quelle: Bezug,
    grundlage: Grundlage,
    entwurf: Stand,
}

/// Der Modellstand, auf den sich die Eingaben beziehen. Ohne Zeichnung und
/// ohne Datei, aber vollständig für den Vergleich je Bauteil.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grundlage {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modell: Option<String>,
    ebenen: Vec<String>,
    geschosse: Vec<Geschoss>,
    /// `Geschoss` überspringt dieses Feld beim Schreiben.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bodenlagen: Vec<Option<[f64; 3]>>,
    aktiv: usize,
    einheit: f64,
    teile: Vec<Bauteil>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    koerper: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    raeume: Vec<Raum>,
}
impl Grundlage {
    fn aus(p: &Plan) -> Self {
        Self {
            name: p.name.clone(),
            modell: p.modell.clone(),
            ebenen: p.ebenen.clone(),
            geschosse: p.geschosse.clone(),
            bodenlagen: p.geschosse.iter().map(|g| g.bodenlagen).collect(),
            aktiv: p.aktiv,
            einheit: p.klimaeinheit,
            teile: p.teile.clone(),
            koerper: p.klimakoerper.clone(),
            raeume: p.raeume.clone(),
        }
    }
    /// Stellt den damaligen Modellstand wieder her. Er dient nur dem
    /// Vergleich und der Anzeige bis zum Abgleich.
    fn plan(self, bezug: Bezug) -> R<Plan> {
        let n = self.ebenen.len();
        if n == 0
            || self.aktiv >= n
            || self.teile.iter().any(|t| t.geschoss >= n)
            || (!self.bodenlagen.is_empty() && self.bodenlagen.len() != self.geschosse.len())
        {
            return Err("Der Modellstand im Tragwerksstand ist unvollständig.".into());
        }
        let mut geschosse = self.geschosse;
        for (g, lagen) in geschosse.iter_mut().zip(self.bodenlagen) {
            g.bodenlagen = lagen;
        }
        Ok(Plan {
            name: self.name,
            modell: self.modell,
            ebenen: self.ebenen,
            geschosse,
            aktiv: self.aktiv,
            klimaeinheit: self.einheit,
            klimakoerper: self.koerper,
            raeume: self.raeume,
            teile: self.teile,
            ..Plan::lokaler_stand(bezug)
        })
    }
}

/// Welche Teile des Modells für diesen Tragwerksstand zählen. Räume zählen
/// nur, wenn der Lastmanager sie verwendet, Zeichenhilfen nur mit eigener
/// Zuordnung. Eine neue Maßkette macht damit keinen Nachweis ungültig.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Umfang {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aus_plan_lauf: Option<Planlauf>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub raeume: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zeichnungen: Vec<String>,
}
fn zeichnung(t: &Bauteil) -> bool {
    matches!(
        t.art.as_str(),
        "Linie" | "Maß" | "Kreis" | "Leuchte" | "Luftauslass"
    ) && t.fach.rolle == crate::bilanz::Rolle::Offen
        && t.fach.lasten.is_empty()
        && t.fach.linie.is_none()
        && t.fach.kontur.is_empty()
}
impl Umfang {
    fn aus(s: &Stand, p: &Plan) -> Self {
        let zeichen: BTreeSet<&str> = p
            .teile
            .iter()
            .filter(|t| zeichnung(t))
            .map(|t| t.token.as_str())
            .collect();
        let mut belegt = BTreeSet::new();
        if !zeichen.is_empty() {
            use crate::bilanz::Rolle::*;
            for k in &s.system.teile {
                if zeichen.contains(k.id.as_str())
                    && (matches!(k.rolle, Tragend | Ersetzt)
                        || k.gesperrt
                        || k.planpunkt.is_some()
                        || k.punkte.is_some()
                        || !k.kontur.is_empty())
                {
                    belegt.insert(k.id.clone());
                }
            }
            // Alle übrigen Stellen, an denen eine Zeichenhilfe genannt ist.
            let mut rest = s.clone();
            rest.system.teile.clear();
            rest.markierung = None;
            rest.facharchiv.clear();
            rest.vorfassungen.clear();
            faecher::kennungen(&rest, &zeichen, &mut belegt);
        }
        Self {
            aus_plan_lauf: s.aus_plan_lauf.clone(),
            raeume: s.system.raumlasten.is_some(),
            zeichnungen: belegt.into_iter().collect(),
        }
    }
    /// Prüfwert der Teile von `p`, die das Tragwerk betreffen.
    fn wert(&self, p: &Plan) -> String {
        let teile: Vec<_> = p
            .teile
            .iter()
            .filter(|t| !zeichnung(t) || self.zeichnungen.contains(&t.token))
            .collect();
        let bodenlagen: Vec<_> = p.geschosse.iter().map(|g| g.bodenlagen).collect();
        let raeume: Vec<_> = self
            .raeume
            .then_some(&p.raeume)
            .into_iter()
            .flatten()
            .map(|r| {
                (
                    (&r.key, &r.slot, r.geschoss, &r.nutzung, &r.belag),
                    (&r.punkte, &r.achsen, r.flaeche, &r.waende, &r.offen),
                )
            })
            .collect();
        hash(&(
            "tragwerksmodell-1",
            (&p.modell, &p.ebenen, &p.geschosse, bodenlagen),
            (teile, &p.klimakoerper, p.klimaeinheit, raeume),
        ))
    }
}
/// Prüfwert eines Modells, wie ihn [`Auskunft::modell`] nennt. Er hängt nur
/// von den Angaben ab, die das Tragwerk betreffen.
pub fn modellwert(bild: &Abbild, umfang: &Umfang, stop: &AtomicBool) -> Result<String, String> {
    Ok(umfang.wert(&Plan::lesen(bild, stop)?))
}

/// Was PLAN über einen gespeicherten Stand wissen muss, ohne ihn zu öffnen.
#[derive(Clone, Debug, PartialEq)]
pub struct Auskunft {
    pub projekt: String,
    pub revision: String,
    pub modell: String,
    pub umfang: Umfang,
    /// Prüfwert des Gesamtsystems. Bestätigt ist es, wenn die Person im
    /// Arbeitsplatz genau diesen Wert bestätigt hat.
    pub lauf: String,
    /// Fächer mit eigenen Eingaben, jedes mit eigenem Prüfwert.
    pub faecher: Vec<Fachstand>,
}
pub fn auskunft(daten: &[u8]) -> Result<Auskunft, String> {
    let (p, s) = lesen(daten)?;
    let umfang = Umfang::aus(&s, &p);
    Ok(Auskunft {
        projekt: p.bezug.projekt_id.clone(),
        revision: p.bezug.revision.clone(),
        modell: umfang.wert(&p),
        lauf: s.system.stand(&p),
        faecher: faecher::staende(&s, &p),
        umfang,
    })
}
/// LIVE-02 · Lasteingaben des gesicherten Standes, nur lesend.
pub(crate) fn lastansatz(daten: &[u8]) -> Result<Option<crate::lastansatz::Eingabe>, String> {
    let (_, s) = lesen(daten)?;
    Ok(s.system.lastansatz.map(|a| a.eingabe))
}
/// Vorschau des Abgleichs. Weder Stand noch Modell ändern sich.
pub fn vergleichen(daten: &[u8], bild: &Abbild, stop: &AtomicBool) -> Result<Abgleich, String> {
    Arbeitsplatz::lesen(bild, stop)?.vergleichen(daten)
}

/// Bezeichnet den Ausgangslauf im gemeinsamen Archiv. Die Eingaben bleiben
/// nach der Übernahme im Tragwerk bearbeitbar. Ergebnisse und persönliche
/// Freigaben werden nie aus dem Gebäudelauf in diesen Stand kopiert.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Planlauf {
    pub id: String,
    pub eingaben: String,
}

impl Gelesen {
    /// Dasselbe PLAN-Modell einschließlich der von PLAN ergänzten
    /// Streifenfundamente, Dachstäbe und stabilen Teilflächenkennungen.
    pub fn gesamtmodell(p: Plan) -> R<Self> {
        if !p.aus_plan() || p.bild.is_none() {
            return Err("Für das Gesamtmodell wird das geöffnete PLAN-Projekt benötigt.".into());
        }
        Ok(Self(p))
    }

    pub fn modellwert(&self, umfang: &Umfang) -> String {
        umfang.wert(&self.0)
    }

    pub fn vergleichen(mut self, daten: &[u8]) -> R<Abgleich> {
        let (alt, s) = lesen(daten)?;
        zugehoerig(&alt, &self.0)?;
        abgleich::fortschreiben(&alt, &s, &mut self.0).map(|(_, a)| a)
    }

    pub fn fachauszug(&self, daten: &[u8]) -> R<Fachauszug> {
        fachauszug::am_modell(daten, &self.0)
    }
}

fn lesen(daten: &[u8]) -> R<(Plan, Stand)> {
    if daten.len() as u64 > entwurf::LIMIT {
        return Err("Der Tragwerksstand ist größer als 192 MiB.".into());
    }
    #[derive(Deserialize)]
    struct Kopf {
        format: String,
    }
    let kopf: Kopf = serde_json::from_slice(daten)
        .map_err(|e| format!("Der Tragwerksstand ist nicht lesbar. {e}"))?;
    if kopf.format != FORMAT {
        return Err(format!(
            "Unbekannter Tragwerksstand „{}“. Eine neuere Fassung von PLAN verwenden oder den Entwurf einlesen.",
            kopf.format.chars().take(60).collect::<String>()
        ));
    }
    let d: Sicherung = serde_json::from_slice(daten)
        .map_err(|e| format!("Der Tragwerksstand ist nicht lesbar. {e}"))?;
    let p = d.grundlage.plan(d.quelle)?;
    entwurf::pruefen(&p, &d.entwurf)?;
    Ok((p, d.entwurf))
}
fn schreiben(p: &Plan, s: &Stand) -> R<Vec<u8>> {
    if p.bezug.beispiel || p.lokal() {
        return Err("Nur ein Tragwerk aus einem PLAN-Projekt gehört in das Projekt.".into());
    }
    entwurf::pruefen(p, s)?;
    let b = serde_json::to_vec(&Sicherung {
        format: FORMAT.into(),
        quelle: p.bezug.clone(),
        grundlage: Grundlage::aus(p),
        entwurf: s.clone(),
    })
    .map_err(|e| e.to_string())?;
    if b.len() as u64 > entwurf::LIMIT {
        return Err("Der Tragwerksstand ist größer als 192 MiB.".into());
    }
    Ok(b)
}
/// Projekt und Modell müssen dieselben sein. Der Stand darf abweichen.
fn zugehoerig(alt: &Plan, neu: &Plan) -> R<()> {
    let fremd = matches!((&alt.modell, &neu.modell), (Some(a), Some(b)) if a != b);
    if alt.bezug.projekt_id != neu.bezug.projekt_id
        || alt.bezug.beispiel
        || neu.bezug.beispiel
        || fremd
    {
        return Err(
            "Der Tragwerksstand gehört zu einem anderen Projekt. Es wurde nichts übernommen."
                .into(),
        );
    }
    Ok(())
}
fn abbruch(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        return Err("Abgebrochen. Es wurde nichts übernommen.".into());
    }
    Ok(())
}

impl Arbeitsplatz {
    /// Der vollständige Tragwerksstand für das PLAN-Projekt. Nach dem Ablegen
    /// [`Arbeitsplatz::gesichert`] aufrufen.
    pub fn stand(&self) -> Result<Vec<u8>, String> {
        schreiben(&self.app.plan, &self.app.stand)
    }
    /// Der letzte Stand liegt im Projekt.
    pub fn gesichert(&mut self) {
        self.app.gesichert = self.app.stand.clone();
    }
    /// Öffnet einen Stand mit dem Modell, zu dem er gehört. Danach
    /// [`Arbeitsplatz::abgleichen`] mit dem aktuellen Modell aufrufen. Bei
    /// einem Fehler bleibt der offene Stand unverändert.
    pub fn laden(&mut self, daten: &[u8]) -> Result<(), String> {
        let (mut p, s) = lesen(daten)?;
        zugehoerig(&p, &self.app.plan)?;
        // Die Darstellung kommt weiter aus dem offenen Modell.
        p.raummodell = self.app.plan.raummodell.clone();
        p.raumkennung = self.app.plan.raumkennung.clone();
        let umfang = Umfang::aus(&s, &p);
        let gleich = umfang.wert(&p) == umfang.wert(&self.app.plan);
        if gleich {
            // Die Fachmodule dürfen das offene Modell weiter lesen.
            let offen = &self.app.plan;
            let gelesen = offen.gelesen.as_ref().unwrap_or(&offen.bezug);
            p.gelesen = (*gelesen != p.bezug).then(|| gelesen.clone());
            p.bild = offen.bild.clone();
        }
        self.app.plan = p;
        self.app.wiederherstellen(s);
        self.app.module.neuladen();
        if gleich {
            self.app
                .melden("Tragwerksstand aus dem Projekt geöffnet.", false);
        } else {
            self.app.melden(
                "Das Modell in PLAN hat sich geändert. Tragwerksstand abgleichen.",
                true,
            );
        }
        Ok(())
    }
    /// Wie [`Arbeitsplatz::abgleichen`] mit einem Modell, das schon im
    /// Hintergrund gelesen wurde.
    pub fn fortsetzen(&mut self, modell: Gelesen) -> Result<Abgleich, String> {
        let app = &mut self.app;
        let mut neu = modell.0;
        zugehoerig(&app.plan, &neu)?;
        let (stand, ergebnis) = abgleich::fortschreiben(&app.plan, &app.stand, &mut neu)?;
        einsetzen(app, neu, stand, &ergebnis);
        Ok(ergebnis)
    }
    /// Führt die Eingaben auf das aktuelle Modell fort. Betrifft die Änderung
    /// das Tragwerk nicht, bleiben Bestätigung und Verlauf erhalten.
    /// Bei einem Fehler bleibt der offene Stand unverändert.
    pub fn abgleichen(&mut self, bild: &Abbild, stop: &AtomicBool) -> Result<Abgleich, String> {
        let modell = Self::lesen(bild, stop)?;
        abbruch(stop)?;
        self.fortsetzen(modell)
    }
}
fn einsetzen(app: &mut App, mut neu: Plan, stand: Stand, a: &Abgleich) {
    let ebene = app.plan.ebenen.get(app.plan.aktiv);
    if let Some(i) = neu.ebenen.iter().position(|e| Some(e) == ebene) {
        neu.aktiv = i;
    }
    if a.modell_gleich {
        app.plan = neu;
        // Bewehrung und Holzwerk halten das übergebene Modell für gültig.
        app.module.neuladen();
        return;
    }
    // Schritte des alten Modells dürfen nicht auf das neue wirken. Der
    // gesicherte Stand bleibt stehen, damit die Fortschreibung als offen gilt.
    app.agenten.wechsel();
    app.raum = crate::raum::Raum::start(false);
    app.raum.vor_revision(&app.plan, &app.stand.system, &neu);
    app.platz.wechsel(Some(app.plan.bezug.revision.clone()));
    app.rahmen = Default::default();
    app.module = Default::default();
    app.vergleich = crate::bilanz::vergleich(&app.plan, &neu);
    app.plan = neu;
    app.stand = stand;
    app.historie.clear();
    app.wieder.clear();
    app.platz.verlauf_laden(&app.stand);
    app.ansicht = super::Ansicht::neu();
    if app
        .wahl
        .as_ref()
        .is_some_and(|id| !app.stand.system.teile.iter().any(|t| t.id == *id))
    {
        app.wahl = super::startziel(&app.plan);
    }
    app.module.einstieg(&app.stand, app.wahl.as_deref());
    app.melden(a.zusammenfassung(), true);
}
