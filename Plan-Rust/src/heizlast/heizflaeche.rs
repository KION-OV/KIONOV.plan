//! HEI-02 · Heizkörper und Fußbodenheizung je Raum.
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `heizflaeche_<raum>h<nr>` | Leistung bei Vorlauf-, Rücklauf- und Raumtemperatur |
//! | `deckung_<raum>` | Summe der Heizflächen gegen die Heizlast aus HEI-01 |
//!
//! Beide Verfahren nutzen die logarithmische Übertemperatur
//! Δθ = (θV − θR) / ln((θV − θi) / (θR − θi)).
//!
//! **Heizkörper:** Φ = Φ_N · (Δθ / Δθ_N)^n mit Normleistung, Exponent und
//! Prüftemperaturen aus dem Datenblatt (Prüfung nach EN 442).
//!
//! **Fußbodenheizung:** q = K_H · Δθ und Φ = q · A nach dem Aufbau von
//! EN 1264. K_H und die Grenzwärmestromdichte nennt der Hersteller für
//! Verlegeabstand und Bodenbelag. Darüber hinaus wird nichts angerechnet. Eine
//! zulässige Bodentemperatur begrenzt ebenso, eine der beiden Grenzen genügt. Die
//! mittlere Bodentemperatur folgt aus der Basiskennlinie
//! q = 8,92 · (θF − θi)^1,1.
//!
//! Das Modul enthält keine Herstellerwerte und schlägt keine vor. Quellen und
//! Handrechnung stehen in `Test/HEI-02/Heizflaechen.md`.
use super::rechnen::{eigen, noetig};
use super::*;
use crate::analyse::raumhuelle::Zone;
use crate::rechnung::{Ausgabe, Werte};

pub(super) const HEIZKOERPER: (&str, u32) = ("Wärmeleistung eines Heizkörpers", 1);
pub(super) const FUSSBODEN: (&str, u32) = ("Wärmeleistung einer Fußbodenheizung", 1);
pub(super) const DECKUNG: (&str, u32) = ("Deckung der Heizlast durch Heizflächen", 1);

/// Halbe letzte angezeigte Stelle in W. Kleinere Abweichungen zählen nicht.
const GENAU_W: f64 = 0.05;
/// Basiskennlinie der Fußbodenheizung in W/m² und K.
pub(crate) const BASIS: (f64, f64) = (8.92, 1.1);
/// Ab dieser Nummer stammen Heizflächen aus der verlegten Fußbodenheizung
/// (HEI-03). Sie stehen nie im Projekt, sondern entstehen beim Rechnen.
pub(crate) const AUS_VERLEGUNG: u32 = 9000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Flaechenart {
    Heizkoerper,
    Fussbodenheizung,
}
impl Flaechenart {
    pub fn name(self) -> &'static str {
        match self {
            Self::Heizkoerper => "Heizkörper",
            Self::Fussbodenheizung => "Fußbodenheizung",
        }
    }
    /// Ohne diese Angaben bleibt die Leistung offen.
    pub fn noetig(self) -> &'static [Groesse] {
        match self {
            Self::Heizkoerper => &[
                Groesse::Normleistung,
                Groesse::Exponent,
                Groesse::Pruefvorlauf,
                Groesse::Pruefruecklauf,
                Groesse::Pruefraum,
            ],
            Self::Fussbodenheizung => &[
                Groesse::Heizflaeche,
                Groesse::Waermekennwert,
                Groesse::Grenzwaermestrom,
            ],
        }
    }
    /// Alle Angaben in der Reihenfolge der Eingabe.
    pub fn groessen(self) -> impl Iterator<Item = Groesse> {
        let wahlweise: &[Groesse] = match self {
            Self::Heizkoerper => &[],
            Self::Fussbodenheizung => &[Groesse::Bodentemperatur],
        };
        self.noetig().iter().chain(wahlweise).copied()
    }
}
/// Name einer Größe im Rechenstand.
pub(super) fn kurzname(g: Groesse) -> &'static str {
    match g {
        Groesse::Normleistung => "normleistung",
        Groesse::Exponent => "exponent",
        Groesse::Pruefvorlauf => "pruefvorlauf",
        Groesse::Pruefruecklauf => "pruefruecklauf",
        Groesse::Pruefraum => "pruefraum",
        Groesse::Heizflaeche => "belegt",
        Groesse::Waermekennwert => "kennwert",
        Groesse::Grenzwaermestrom => "grenzwert",
        Groesse::Bodentemperatur => "bodengrenze",
        _ => "wert",
    }
}

/// Vor- und Rücklauf für alle Heizflächen, die daran hängen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Heizkreis {
    pub name: String,
    pub vorlauf: Kennwert,
    pub ruecklauf: Kennwert,
}
impl Heizkreis {
    pub fn titel(&self) -> String {
        format!(
            "{} · {}/{} °C",
            self.name,
            knapp(self.vorlauf.wert),
            knapp(self.ruecklauf.wert)
        )
    }
    pub(super) fn pruefe(&self, eingabe: u32) -> R<()> {
        text_ok(&self.name, 64, "Name des Heizkreises")?;
        self.vorlauf.pruefe(Groesse::Vorlauftemperatur, eingabe)?;
        self.ruecklauf
            .pruefe(Groesse::Ruecklauftemperatur, eingabe)?;
        waermer(self.vorlauf.wert, self.ruecklauf.wert)
    }
}
fn waermer(vorlauf: f64, ruecklauf: f64) -> R<()> {
    if vorlauf > ruecklauf {
        Ok(())
    } else {
        Err("Der Vorlauf muss wärmer als der Rücklauf sein.".into())
    }
}

/// Sichtbare Vorderkante im Grundriss und Höhen über dem Geschossboden.
/// Verdeckte Tiefe und Anschlüsse sind aus einer Front nicht ableitbar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Front {
    pub kante: [crate::kern::Pt; 2],
    pub unten: f64,
    pub hoehe: f64,
    pub quelle: Quelle,
}
impl Front {
    fn pruefe(&self) -> R<()> {
        self.quelle.pruefe()?;
        if self.kante.iter().any(|q| {
            !q.x.is_finite() || !q.y.is_finite() || q.x.abs() > 100_000. || q.y.abs() > 100_000.
        }) || self.kante[0].dist(self.kante[1]) < 0.01
            || !self.hoehe.is_finite()
            || self.hoehe <= 0.
            || !self.unten.is_finite()
            || self.unten < 0.
        {
            return Err("Front mit zwei getrennten Punkten, positiver Höhe und Unterkante über dem Boden angeben.".into());
        }
        Ok(())
    }
    pub(super) fn passt(&self, z: &Zone) -> bool {
        use crate::ausbau::geometrie::{aus_kontur, strecken};
        let [a, b] = self.kante;
        let innen: f64 = strecken(&aus_kontur(&z.kontur), a, b)
            .iter()
            .map(|(x, y)| y - x)
            .sum();
        self.unten + self.hoehe <= z.hoehe + 1e-6 && innen + 1e-6 >= a.dist(b)
    }
}

/// Ohne Angabe bleibt eine bestehende Zuordnung beim Ändern der Leistung bestehen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Lage {
    Setzen(Front),
    Entfernen,
}

/// Heizkörper oder beheizte Bodenfläche eines Raums. Fehlende Werte sind
/// offen, nicht null.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Heizflaeche {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<Front>,
    pub art: Flaechenart,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kreis: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub werte: BTreeMap<Groesse, Kennwert>,
}
impl Heizflaeche {
    pub(super) fn pruefe(&self, eingabe: u32, kreise: &BTreeMap<u32, Heizkreis>) -> R<()> {
        let ort = |e: String| format!("{} · {e}", self.name);
        text_ok(&self.name, 64, "Name der Heizfläche")?;
        if let Some(front) = &self.front {
            if self.art != Flaechenart::Heizkoerper {
                return Err(ort("Nur Heizkörper haben eine Front.".into()));
            }
            front.pruefe().map_err(ort)?;
        }
        if self.kreis.is_some_and(|k| !kreise.contains_key(&k)) {
            return Err(ort("Der Heizkreis fehlt.".into()));
        }
        for (g, k) in &self.werte {
            if !self.art.groessen().any(|x| x == *g) {
                let art = self.art.name();
                return Err(ort(format!("{} gehört nicht zu {art}.", g.name())));
            }
            k.pruefe(*g, eingabe).map_err(ort)?;
        }
        Ok(())
    }
}

/// Angaben eines Auftrags zu einer Heizfläche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Flaechenangabe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lage: Option<Lage>,
    pub art: Flaechenart,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kreis: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub werte: BTreeMap<Groesse, f64>,
    /// Gilt für neue und geänderte Werte. Unveränderte behalten ihre Quelle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quelle: Option<Quelle>,
}

fn belegt(g: Groesse, wert: f64, quelle: Option<&Quelle>, eingabe: u32) -> R<Kennwert> {
    let quelle = quelle.ok_or_else(|| format!("{} · Quelle fehlt.", g.name()))?;
    let k = Kennwert {
        wert,
        quelle: quelle.clone(),
        eingabe,
    };
    k.pruefe(g, eingabe)?;
    Ok(k)
}
fn naechste<T>(liste: &BTreeMap<u32, T>) -> R<u32> {
    (liste.keys().next_back().copied().unwrap_or(0))
        .checked_add(1)
        .ok_or_else(|| "Keine weitere Nummer möglich.".to_string())
}

/// Heizkreis anlegen oder ändern. Wirkt auf alle seine Heizflächen.
pub(super) fn kreis_setzen(
    h: &mut Heizung,
    nr: Option<u32>,
    name: &str,
    [vorlauf, ruecklauf]: [f64; 2],
    quelle: &Quelle,
) -> R<String> {
    if nr.is_some_and(|n| !h.kreise.contains_key(&n)) {
        return Err("Der Heizkreis fehlt.".into());
    }
    let wert = |g, v| belegt(g, v, Some(quelle), h.eingabe);
    let k = Heizkreis {
        name: name.into(),
        vorlauf: wert(Groesse::Vorlauftemperatur, vorlauf)?,
        ruecklauf: wert(Groesse::Ruecklauftemperatur, ruecklauf)?,
    };
    k.pruefe(h.eingabe)?;
    let nr = nr.map_or_else(|| naechste(&h.kreise), Ok)?;
    let text = format!("Heizkreis {} · {}", k.titel(), quelle.text());
    h.kreise.insert(nr, k);
    Ok(text)
}
pub(super) fn kreis_entfernen(h: &mut Heizung, nr: u32) -> R<String> {
    let k = h.kreise.get(&nr).ok_or("Der Heizkreis fehlt.")?;
    let genutzt = (h.raeume.values())
        .flat_map(|r| r.heizflaechen.values())
        .filter(|f| f.kreis == Some(nr))
        .count();
    if genutzt > 0 {
        return Err(format!(
            "{} · Der Heizkreis versorgt noch {genutzt} {}.",
            k.name,
            if genutzt == 1 {
                "Heizfläche"
            } else {
                "Heizflächen"
            }
        ));
    }
    let text = format!("Heizkreis {} entfernt", k.name);
    h.kreise.remove(&nr);
    Ok(text)
}
/// Abgeleitete Heizflächen lassen sich nur in ihrer Verlegung ändern.
fn aus_verlegung(nr: Option<u32>) -> R<()> {
    if nr.is_some_and(|n| n >= AUS_VERLEGUNG) {
        return Err("Diese Heizfläche folgt aus den verlegten Kreisen. Bitte unter „Fußbodenheizung“ ändern.".into());
    }
    Ok(())
}
/// Heizfläche anlegen oder ganz ersetzen. Unveränderte Werte behalten ihre
/// Quelle und Eingaberevision.
pub(super) fn flaeche_setzen(
    h: &mut Heizung,
    z: &Zone,
    nr: Option<u32>,
    neu: &Flaechenangabe,
) -> R<String> {
    aus_verlegung(nr)?;
    let raum = h.raeume.get(&z.key);
    let alt = match nr {
        None => None,
        Some(n) => Some(
            raum.and_then(|r| r.heizflaechen.get(&n))
                .ok_or("Die Heizfläche fehlt.")?,
        ),
    };
    let mut werte = BTreeMap::new();
    for (g, v) in &neu.werte {
        let gleich = alt.and_then(|a| a.werte.get(g)).filter(|k| k.wert == *v);
        let k = match gleich {
            Some(k) => k.clone(),
            None => belegt(*g, *v, neu.quelle.as_ref(), h.eingabe)?,
        };
        werte.insert(*g, k);
    }
    let front = match &neu.lage {
        Some(Lage::Setzen(f)) => Some(f.clone()),
        Some(Lage::Entfernen) => None,
        None => alt.and_then(|a| a.front.clone()),
    };
    let f = Heizflaeche {
        front,
        art: neu.art,
        name: neu.name.clone(),
        kreis: neu.kreis,
        werte,
    };
    f.pruefe(h.eingabe, &h.kreise)?;
    if f.front.as_ref().is_some_and(|x| !x.passt(z)) {
        return Err(
            "Die Heizkörperfront liegt außerhalb des Raums. Punkte und Höhen prüfen.".into(),
        );
    }
    let nr = match (nr, raum) {
        (Some(n), _) => n,
        (None, Some(r)) => naechste(&r.heizflaechen)?,
        (None, None) => 1,
    };
    let was = if alt.is_some() {
        "geändert"
    } else {
        "angelegt"
    };
    let text = format!("{} · {} {was}", z.name, f.name);
    let e = super::auftrag::eintrag(h, z);
    e.heizflaechen.insert(nr, f);
    Ok(text)
}
pub(super) fn flaeche_entfernen(h: &mut Heizung, raum: &str, nr: u32) -> R<String> {
    aus_verlegung(Some(nr))?;
    let fehlt = "Die Heizfläche fehlt.";
    let r = h.raeume.get_mut(raum).ok_or(fehlt)?;
    let f = r.heizflaechen.remove(&nr).ok_or(fehlt)?;
    let text = format!("{} · {} entfernt", r.name, f.name);
    if r.leer() {
        h.raeume.remove(raum);
    }
    Ok(text)
}

/// Logarithmische Übertemperatur in K. Ein Rücklauf auf Raumtemperatur hätte
/// kein Ergebnis und wird mit Grund abgelehnt.
pub(crate) fn uebertemperatur(vorlauf: f64, ruecklauf: f64, raum: f64) -> R<f64> {
    waermer(vorlauf, ruecklauf)?;
    if ruecklauf <= raum {
        return Err(format!(
            "Der Rücklauf mit {} °C ist nicht wärmer als der Raum mit {} °C. Dafür lässt sich keine Leistung angeben.",
            knapp(ruecklauf),
            knapp(raum)
        ));
    }
    let spreizung = vorlauf - ruecklauf;
    Ok(spreizung / (spreizung / (ruecklauf - raum)).ln_1p())
}
/// Raumtemperatur und Übertemperatur im Betrieb.
fn betrieb(w: &Werte) -> R<(f64, f64)> {
    let raum = noetig(w, "temperatur", "°C", "Raumtemperatur")?;
    let vorlauf = noetig(w, "vorlauf", "°C", "Vorlauftemperatur")?;
    let ruecklauf = noetig(w, "ruecklauf", "°C", "Rücklauftemperatur")?;
    Ok((raum, uebertemperatur(vorlauf, ruecklauf, raum)?))
}
fn angabe(w: &Werte, g: Groesse) -> R<f64> {
    noetig(w, kurzname(g), g.einheit(), g.name())
}

pub(super) fn heizkoerper(w: &Werte) -> R<Ausgabe> {
    let (_, dt) = betrieb(w)?;
    let pruefung = uebertemperatur(
        angabe(w, Groesse::Pruefvorlauf)?,
        angabe(w, Groesse::Pruefruecklauf)?,
        angabe(w, Groesse::Pruefraum)?,
    )
    .map_err(|e| format!("Prüftemperaturen im Datenblatt · {e}"))?;
    let faktor = (dt / pruefung).powf(angabe(w, Groesse::Exponent)?);
    let mut out = Ausgabe::default();
    out.wert("leistung", angabe(w, Groesse::Normleistung)? * faktor)
        .zwischenwert("uebertemperatur", dt, "K")
        .zwischenwert("uebertemperatur_pruefung", pruefung, "K")
        .zwischenwert("faktor", faktor, "1");
    Ok(out)
}

pub(super) fn fussboden(w: &Werte) -> R<Ausgabe> {
    let (raum, dt) = betrieb(w)?;
    let flaeche = angabe(w, Groesse::Heizflaeche)?;
    let rechnerisch = angabe(w, Groesse::Waermekennwert)? * dt;
    let g = Groesse::Grenzwaermestrom;
    let hersteller = eigen(w, kurzname(g), g.einheit())?;
    let g = Groesse::Bodentemperatur;
    let boden_max = eigen(w, kurzname(g), g.einheit())?;
    if boden_max.is_some_and(|t| t <= raum) {
        return Err("Die zulässige Bodentemperatur liegt nicht über der Raumtemperatur.".into());
    }
    if hersteller.is_none() && boden_max.is_none() {
        return Err(format!("{} fehlt.", Groesse::Grenzwaermestrom.name()));
    }
    let (basis, hoch) = BASIS;
    let aus_boden = boden_max.map(|t| basis * (t - raum).powf(hoch));
    let grenze = hersteller
        .unwrap_or(f64::INFINITY)
        .min(aus_boden.unwrap_or(f64::INFINITY));
    let q = rechnerisch.min(grenze);
    let mut out = Ausgabe::default();
    out.wert("leistung", q * flaeche)
        .zwischenwert("uebertemperatur", dt, "K")
        .zwischenwert("stromdichte_rechnerisch", rechnerisch, "W/m²")
        .zwischenwert("stromdichte", q, "W/m²")
        .zwischenwert("bodentemperatur", raum + (q / basis).powf(1. / hoch), "°C");
    if let Some(v) = aus_boden {
        out.zwischenwert("stromdichte_bodengrenze", v, "W/m²");
    }
    if rechnerisch > grenze {
        let grund = if hersteller.is_some_and(|h| h <= grenze) {
            "Der Hersteller lässt"
        } else {
            "Die zulässige Bodentemperatur lässt"
        };
        out.warnung(format!(
            "{grund} höchstens {} W/m² zu, gerechnet wären es {} W/m². Mehr zählt nicht. Den Vorlauf senken oder mehr Fläche belegen.",
            zahl(grenze, 1),
            zahl(rechnerisch, 1)
        ));
    }
    Ok(out)
}

pub(super) fn deckung(w: &Werte) -> R<Ausgabe> {
    let last = |name: &str| {
        w.schluessel()
            .find(|k| k.starts_with("raum_") && k.ends_with(name))
            .ok_or_else(|| "Heizlast fehlt.".to_string())
            .and_then(|k| w.get(k, "W"))
    };
    let (summe, ohne_gewinne) = (last(".summe")?, last(".ohne_gewinne")?);
    let mut leistung = 0.;
    for k in w.schluessel().filter(|k| k.starts_with("heizflaeche_")) {
        leistung += w.get(k, "W")?;
    }
    let rest = leistung - summe;
    let mut out = Ausgabe::default();
    out.wert("leistung", leistung).wert("rest", rest);
    if summe > 0. {
        out.zwischenwert("anteil", 100. * leistung / summe, "%");
    }
    let knapp_ohne = leistung - ohne_gewinne;
    if deckt(rest) && !deckt(knapp_ohne) {
        out.warnung(format!(
            "Die Heizfläche reicht nur mit der Wärme aus wärmeren Nachbarräumen. Ohne sie fehlen {} W.",
            watt(-knapp_ohne)
        ));
    }
    Ok(out)
}
/// Deckt die Heizfläche die Heizlast bei diesem Rest in W?
pub(super) fn deckt(rest: f64) -> bool {
    rest >= -GENAU_W
}
