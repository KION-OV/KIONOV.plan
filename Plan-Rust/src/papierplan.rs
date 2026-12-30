//! ENT-04 · Papiergrundriss als bearbeitbares Bestandsmodell. Ein Scan, ein
//! PDF oder ein schräges Foto wird entzerrt, mit einem Kontrollmaß skaliert und
//! auf dem eigenen Gerät gelesen. Das Ergebnis ist ein Vorschlag in einer
//! Blattakte. Erst die Übernahme erzeugt Wände, Öffnungen und Räume.
//!
//! Das Bild selbst kommt nicht ins Projekt. Die Akte merkt sich Dateiname und
//! Prüfsumme. Alles Gelesene gilt als unbestätigt, bis eine Person es prüft.
use crate::{
    app::Plan,
    detail::Book,
    gebaeude::MAX_LEVELS,
    kern::{Doc, Item, Kind, Pt},
    raeume,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod bild;
mod entzerren;
pub(crate) use bild::Grau;
pub(crate) use entzerren::{Entzerrung, Format};
mod erkennung;
mod fachauftrag;
mod fenster;
mod lage;
mod lesung;
mod masse;
mod pdf;
pub(crate) mod pruefvorlage;
mod pruefung;
#[cfg(test)]
mod tests;
mod uebernahme;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use lage::{Lage, Passpunkt};

pub(crate) type R<T> = Result<T, String>;

const MAX_BLAETTER: usize = 40;
const MAX_TEILE: usize = 3000;

/// Eine Tür dreht um den Anfang oder das Ende der Öffnung, gesehen in
/// Laufrichtung der Wand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anschlag {
    /// Das Band sitzt am Anfang der Öffnung.
    pub anfang: bool,
    /// Der Flügel schlägt auf die Seite, die von der Wandrichtung aus im
    /// Uhrzeigersinn liegt.
    pub seite: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Typ {
    /// Eine Unterbrechung der Wand ohne lesbares Zeichen.
    Offen,
    Tuer,
    Fenster,
    /// Hier steht keine Wand.
    Luecke,
}
impl Typ {
    pub const ALLE: [Self; 4] = [Self::Offen, Self::Tuer, Self::Fenster, Self::Luecke];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Offen => "Art offen",
            Self::Tuer => "Tür",
            Self::Fenster => "Fenster",
            Self::Luecke => "Ohne Wand",
        }
    }
}

/// Ein gelesenes Teil. Punkte und Längen in Metern auf dem Blatt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Was {
    Wand {
        a: Pt,
        b: Pt,
        dicke: f64,
    },
    Oeffnung {
        /// Nummer der Wand im selben Blatt.
        wand: u32,
        mitte: Pt,
        breite: f64,
        typ: Typ,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anschlag: Option<Anschlag>,
    },
    Treppe {
        start: Pt,
        ende: Pt,
        breite: f64,
        /// Gezeichnete Stufenlinien einschließlich An- und Austritt.
        linien: usize,
        /// Steigt der Lauf von `start` nach `ende`? Ohne Angabe ist es offen.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aufwaerts: Option<bool>,
    },
    Raum {
        punkt: Pt,
        name: String,
    },
    Mass {
        a: Pt,
        b: Pt,
        /// Maßzahl wie auf dem Papier. Leer heißt noch nicht gelesen.
        text: String,
    },
}
impl Was {
    fn kuerzel(&self) -> &'static str {
        match self {
            Self::Wand { .. } => "W",
            Self::Oeffnung { .. } => "Ö",
            Self::Treppe { .. } => "T",
            Self::Raum { .. } => "R",
            Self::Mass { .. } => "M",
        }
    }
    fn gleiche_art(&self, o: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }
    fn pruefe(&self) -> R<()> {
        let punkt = |p: &Pt| p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1000. && p.y.abs() < 1000.;
        let text = |t: &str, max: usize| t.chars().count() <= max && !t.chars().any(char::is_control);
        let gut = match self {
            Self::Wand { a, b, dicke } => punkt(a) && punkt(b) && a.dist(*b) >= 0.05 && (0.03..=1.5).contains(dicke),
            Self::Oeffnung { mitte, breite, .. } => punkt(mitte) && (0.03..=12.).contains(breite),
            Self::Treppe { start, ende, breite, linien, .. } => {
                punkt(start) && punkt(ende) && start.dist(*ende) >= 0.3 && (0.3..=6.).contains(breite) && (2..=60).contains(linien)
            }
            Self::Raum { punkt: p, name } => punkt(p) && text(name, 80),
            Self::Mass { a, b, text: t } => punkt(a) && punkt(b) && a.dist(*b) >= 0.01 && text(t, 24),
        };
        gut.then_some(()).ok_or_else(|| "Ein Maß oder Text liegt außerhalb des zulässigen Bereichs.".into())
    }
    /// Ein Punkt mitten im Teil, für Beschriftung und Auswahl.
    fn ort(&self) -> Pt {
        match self {
            Self::Wand { a, b, .. } | Self::Mass { a, b, .. } => (*a + *b) * 0.5,
            Self::Treppe { start, ende, .. } => (*start + *ende) * 0.5,
            Self::Oeffnung { mitte, .. } => *mitte,
            Self::Raum { punkt, .. } => *punkt,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stand {
    #[default]
    Vorschlag,
    Angenommen,
    Verworfen,
    /// Schlüssel der Bauteile im Modell.
    Uebernommen(Vec<String>),
}
impl Stand {
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Vorschlag => "Vorschlag",
            Self::Angenommen => "Angenommen",
            Self::Verworfen => "Verworfen",
            Self::Uebernommen(_) => "Im Modell",
        }
    }
    fn uebernommen(&self) -> bool {
        matches!(self, Self::Uebernommen(_))
    }
}

/// Wer ein Teil am Original geprüft hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    pub person: String,
    pub datum: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Teil {
    pub nr: u32,
    pub was: Was,
    /// Grund der Unsicherheit. Ohne Eintrag war die Lesart eindeutig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsicher: Option<String>,
    /// Erste Lesart, sobald jemand das Teil korrigiert hat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gelesen: Option<Was>,
    /// Von Hand oder durch den Agenten ergänzt, nicht im Bild erkannt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ergaenzt: bool,
    #[serde(default)]
    pub stand: Stand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geprueft: Option<Beleg>,
}
impl Teil {
    fn neu(nr: u32, was: Was, unsicher: Option<String>) -> Self {
        Self { nr, was, unsicher, gelesen: None, ergaenzt: false, stand: Stand::Vorschlag, geprueft: None }
    }
    pub fn name(&self) -> String {
        format!("{}{}", self.was.kuerzel(), self.nr)
    }
    fn gilt(&self) -> bool {
        self.stand != Stand::Verworfen
    }
}

/// Bekannte Strecke auf dem Blatt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kontrollmass {
    pub name: String,
    pub a: Pt,
    pub b: Pt,
    /// Länge aus der Quelle in Metern.
    pub soll: f64,
}
impl Kontrollmass {
    fn pruefe(&self) -> R<()> {
        let laenge = self.a.dist(self.b);
        if self.name.trim().is_empty() || self.name.chars().count() > 80 || self.name.chars().any(char::is_control) {
            return Err("Das Kontrollmaß braucht eine kurze Bezeichnung.".into());
        }
        if !(0.05..=1000.).contains(&laenge) || !(0.05..=1000.).contains(&self.soll) {
            return Err("Das Kontrollmaß braucht zwei Punkte und eine Länge ab 5 cm.".into());
        }
        Ok(())
    }
}

/// Dunkle Fläche oder andere Stelle, die sich keinem Teil zuordnen lässt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stelle {
    pub punkt: Pt,
    pub text: String,
}

/// Wie das Blatt aus seinem Bild entsteht. Damit lässt sich die Überlagerung
/// wieder herstellen, sobald dieselbe Datei gewählt wird.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Herkunft {
    /// Dateiname ohne Pfad.
    pub datei: String,
    /// SHA-256 der Datei.
    pub summe: String,
    /// Seite im PDF, bei Bildern 0.
    pub seite: u32,
    pub ecken: [Pt; 4],
    pub b: f64,
    pub h: f64,
    pub drehung: f64,
    /// Meter je Bildpunkt im geraden Blatt.
    pub meter: f64,
}

/// Blattakte eines Papierplans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Blatt {
    pub nr: u32,
    pub name: String,
    pub herkunft: Herkunft,
    /// Setzt den Maßstab. Es taugt deshalb nicht zur eigenen Gegenprobe.
    pub massstab: Kontrollmass,
    /// Unabhängige Kontrollmaße.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kontrollen: Vec<Kontrollmass>,
    /// Geschoss im Gebäude, für das der Plan gilt.
    pub geschoss: usize,
    /// Lichte Höhe in Metern. Ein Grundriss nennt sie nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    #[serde(default)]
    pub lage: Lage,
    /// Gemeinsame Punkte mit dem Modell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passpunkte: Vec<Passpunkt>,
    pub teile: Vec<Teil>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stellen: Vec<Stelle>,
}
impl Blatt {
    pub fn teil(&self, nr: u32) -> R<&Teil> {
        self.teile.iter().find(|t| t.nr == nr).ok_or_else(|| format!("Teil {nr} gibt es auf diesem Blatt nicht."))
    }
    fn teil_mut(&mut self, nr: u32) -> R<&mut Teil> {
        self.teile.iter_mut().find(|t| t.nr == nr).ok_or_else(|| format!("Teil {nr} gibt es auf diesem Blatt nicht."))
    }
    pub fn uebernommen(&self) -> bool {
        self.teile.iter().any(|t| t.stand.uebernommen())
    }
    /// Größe eines Bildpunkts, der über die Genauigkeit entscheidet.
    pub fn punkt(&self) -> f64 {
        self.herkunft.meter
    }
    fn pruefe(&self) -> R<()> {
        let kurz = |t: &str, max: usize| !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control);
        let h = &self.herkunft;
        if !kurz(&self.name, 80) {
            return Err("Das Blatt braucht einen kurzen Namen.".into());
        }
        if !kurz(&h.datei, 255)
            || h.datei.contains(['/', '\\'])
            || h.summe.len() != 64
            || !h.summe.bytes().all(|b| b.is_ascii_hexdigit())
            || !(1e-5..=0.1).contains(&h.meter)
            || !(1. ..=1e5).contains(&h.b)
            || !(1. ..=1e5).contains(&h.h)
            || !h.drehung.is_finite()
            || h.ecken.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err(format!("{}: Die Angaben zum Bild sind ungültig.", self.name));
        }
        if self.geschoss >= MAX_LEVELS {
            return Err("Dieses Geschoss gibt es nicht.".into());
        }
        if self.hoehe.is_some_and(|v| !(1.5..=20.).contains(&v)) {
            return Err("Die lichte Höhe muss zwischen 1,50 und 20 m liegen.".into());
        }
        self.lage.pruefe()?;
        self.massstab.pruefe()?;
        for k in &self.kontrollen {
            k.pruefe()?;
        }
        if self.kontrollen.len() > 50 || self.passpunkte.len() > 50 || self.stellen.len() > 500 || self.teile.len() > MAX_TEILE {
            return Err(format!("{}: Zu viele Einträge.", self.name));
        }
        let mut nummern = BTreeSet::new();
        for t in &self.teile {
            if t.nr == 0 || !nummern.insert(t.nr) {
                return Err(format!("{}: Die Nummer {} ist null oder doppelt.", self.name, t.nr));
            }
            t.was.pruefe().map_err(|e| format!("{}: {e}", t.name()))?;
            if let Some(b) = &t.geprueft {
                crate::bestand::datum(&b.datum)?;
                if !kurz(&b.person, 80) {
                    return Err("Bitte die prüfende Person nennen.".into());
                }
            }
        }
        for t in &self.teile {
            if let Was::Oeffnung { wand, .. } = &t.was {
                if !self.teile.iter().any(|w| w.nr == *wand && matches!(w.was, Was::Wand { .. })) {
                    return Err(format!("{}: Die Wand W{wand} fehlt.", t.name()));
                }
            }
        }
        Ok(())
    }
}

/// Alle Papierpläne eines Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Register {
    pub zaehler: u32,
    pub blaetter: Vec<Blatt>,
}
impl Register {
    pub fn is_empty(&self) -> bool {
        self.zaehler == 0 && self.blaetter.is_empty()
    }
    pub fn blatt(&self, nr: u32) -> R<&Blatt> {
        self.blaetter.iter().find(|b| b.nr == nr).ok_or_else(|| format!("Das Blatt {nr} gibt es nicht."))
    }
    fn blatt_mut(&mut self, nr: u32) -> R<&mut Blatt> {
        self.blaetter.iter_mut().find(|b| b.nr == nr).ok_or_else(|| format!("Das Blatt {nr} gibt es nicht."))
    }
    pub fn pruefe(&self) -> R<()> {
        if self.blaetter.len() > MAX_BLAETTER {
            return Err(format!("Höchstens {MAX_BLAETTER} Papierpläne je Projekt."));
        }
        let mut nummern = BTreeSet::new();
        for b in &self.blaetter {
            if b.nr == 0 || b.nr > self.zaehler || !nummern.insert(b.nr) {
                return Err("Die Papierpläne sind nicht eindeutig nummeriert.".into());
            }
            b.pruefe()?;
        }
        Ok(())
    }
}

/// Gelesener Text zu einem Teil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lesart {
    pub teil: u32,
    pub text: String,
}

/// Fachoperation. Fenster und KI-Agent senden dieselbe. Ein Vorgang ist ein
/// Schritt im Änderungsverlauf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Legt eine gelesene Blattakte ab. `ersetzt` tauscht ein Blatt aus, aus
    /// dem noch nichts im Modell steht.
    Einlesen {
        akte: Box<Blatt>,
        #[serde(default)]
        ersetzt: Option<u32>,
    },
    Annehmen { blatt: u32, teile: Vec<u32> },
    /// Nimmt alle eindeutig gelesenen Wände und Öffnungen an.
    SichereAnnehmen { blatt: u32 },
    Verwerfen { blatt: u32, teile: Vec<u32> },
    /// Setzt Entscheidungen auf „Vorschlag“ zurück.
    Zuruecksetzen { blatt: u32, teile: Vec<u32> },
    Aendern { blatt: u32, teil: u32, was: Was },
    Ergaenzen { blatt: u32, was: Was },
    /// Trägt gelesene Maßzahlen und Raumnamen ein.
    Texte { blatt: u32, lesarten: Vec<Lesart> },
    KontrolleSetzen { blatt: u32, mass: Kontrollmass },
    KontrolleEntfernen { blatt: u32, name: String },
    Einstellen {
        blatt: u32,
        #[serde(default)]
        geschoss: Option<usize>,
        #[serde(default)]
        hoehe: Option<f64>,
    },
    /// Legt das Blatt über gemeinsame Punkte auf das Modell.
    Ausrichten { blatt: u32, punkte: Vec<Passpunkt> },
    /// Hält fest, wer Teile am Original geprüft hat. Nur für Menschen.
    Bestaetigen { blatt: u32, teile: Vec<u32>, person: String, datum: String },
    /// Erzeugt aus angenommenen Teilen Wände, Öffnungen, Räume und Treppen.
    Uebernehmen { blatt: u32 },
    Entfernen { blatt: u32 },
}

/// Neuer Stand und Text für den Verlauf.
pub(crate) struct Folge {
    pub doc: Doc,
    pub book: Box<Book>,
    pub text: String,
    /// Was offen bleibt.
    pub hinweise: Vec<String>,
    /// Geschoss, das nach der Übernahme gezeigt wird.
    pub ziel: Option<usize>,
}

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Papierplan unlesbar: {e}"))
    }

    /// Rechnet die Änderung, ohne sie zu übernehmen.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<Folge> {
        if let Self::Uebernehmen { blatt } = self {
            return uebernahme::uebernehmen(doc, book, *blatt);
        }
        let mut neu = book.papierplaene.clone();
        let text = self.eintragen(&mut neu)?;
        neu.pruefe()?;
        if neu == book.papierplaene {
            return Err("Die Angaben sind unverändert.".into());
        }
        let mut book = Box::new(book.clone());
        book.papierplaene = neu;
        Ok(Folge { doc: doc.clone(), book, text, hinweise: Vec::new(), ziel: None })
    }

    fn eintragen(&self, r: &mut Register) -> R<String> {
        Ok(match self {
            Self::Einlesen { akte, ersetzt } => {
                let mut b = akte.as_ref().clone();
                b.nr = match ersetzt {
                    Some(nr) => {
                        if r.blatt(*nr)?.uebernommen() {
                            return Err("Aus diesem Blatt stehen schon Bauteile im Modell. Den Plan als neues Blatt einlesen.".into());
                        }
                        r.blaetter.retain(|b| b.nr != *nr);
                        *nr
                    }
                    None => {
                        r.zaehler += 1;
                        r.zaehler
                    }
                };
                // Eine Akte beginnt immer als unbestätigter Vorschlag.
                for t in &mut b.teile {
                    t.stand = Stand::Vorschlag;
                    t.geprueft = None;
                }
                let text = format!("Papierplan „{}“ gelesen · {}", b.name, anzahl(b.teile.len(), "Teil", "Teile"));
                r.blaetter.push(b);
                r.blaetter.sort_by_key(|b| b.nr);
                text
            }
            Self::Annehmen { blatt, teile } => {
                let b = r.blatt_mut(*blatt)?;
                let liste = auswahl(b, teile)?;
                for nr in &liste {
                    let t = b.teil(*nr)?;
                    if liste.len() > 1 && t.unsicher.is_some() {
                        return Err(format!("{} ist unsicher gelesen und wird einzeln entschieden.", t.name()));
                    }
                    annehmbar(b, t)?;
                }
                setzen(b, &liste, Stand::Angenommen)?;
                format!("{} angenommen", namen(b, &liste))
            }
            Self::SichereAnnehmen { blatt } => {
                let b = r.blatt_mut(*blatt)?;
                let liste: Vec<u32> = b
                    .teile
                    .iter()
                    .filter(|t| t.stand == Stand::Vorschlag && t.unsicher.is_none() && annehmbar(b, t).is_ok())
                    .map(|t| t.nr)
                    .collect();
                if liste.is_empty() {
                    return Err("Es gibt keine weiteren eindeutig gelesenen Teile.".into());
                }
                setzen(b, &liste, Stand::Angenommen)?;
                format!("{} angenommen", anzahl(liste.len(), "eindeutig gelesenes Teil", "eindeutig gelesene Teile"))
            }
            Self::Verwerfen { blatt, teile } => {
                let b = r.blatt_mut(*blatt)?;
                let mut liste = auswahl(b, teile)?;
                // Ohne Wand haben ihre Öffnungen keinen Ort.
                let dazu: Vec<u32> = b
                    .teile
                    .iter()
                    .filter(|t| matches!(&t.was, Was::Oeffnung { wand, .. } if liste.contains(wand)) && !liste.contains(&t.nr) && t.gilt())
                    .map(|t| t.nr)
                    .collect();
                liste.extend(dazu);
                setzen(b, &liste, Stand::Verworfen)?;
                format!("{} verworfen", namen(b, &liste))
            }
            Self::Zuruecksetzen { blatt, teile } => {
                let b = r.blatt_mut(*blatt)?;
                let liste = auswahl(b, teile)?;
                setzen(b, &liste, Stand::Vorschlag)?;
                format!("{} wieder offen", namen(b, &liste))
            }
            Self::Aendern { blatt, teil, was } => {
                was.pruefe()?;
                let b = r.blatt_mut(*blatt)?;
                let alt = b.teil(*teil)?;
                if alt.stand.uebernommen() {
                    return Err(format!("{} steht schon im Modell. Bitte dort ändern.", alt.name()));
                }
                if !alt.was.gleiche_art(was) {
                    return Err(format!("{} behält seine Art. Ein anderes Teil ergänzen.", alt.name()));
                }
                let was = auf_die_wand(b, was.clone())?;
                let t = b.teil_mut(*teil)?;
                if t.was == was && t.unsicher.is_none() {
                    return Err("Die Angaben sind unverändert.".into());
                }
                let alt = std::mem::replace(&mut t.was, was);
                t.gelesen.get_or_insert(alt);
                t.unsicher = offener_grund(&t.was);
                t.geprueft = None;
                if t.stand == Stand::Verworfen {
                    t.stand = Stand::Vorschlag;
                }
                format!("{} korrigiert", t.name())
            }
            Self::Ergaenzen { blatt, was } => {
                was.pruefe()?;
                let b = r.blatt_mut(*blatt)?;
                let was = auf_die_wand(b, was.clone())?;
                let nr = b.teile.iter().map(|t| t.nr).max().unwrap_or(0) + 1;
                let mut t = Teil::neu(nr, was, None);
                t.unsicher = offener_grund(&t.was);
                t.ergaenzt = true;
                let text = format!("{} ergänzt", t.name());
                b.teile.push(t);
                text
            }
            Self::Texte { blatt, lesarten } => {
                let b = r.blatt_mut(*blatt)?;
                if lesarten.is_empty() {
                    return Err("Es gibt keine Lesart zum Eintragen.".into());
                }
                for l in lesarten {
                    let t = b.teil_mut(l.teil)?;
                    if t.stand.uebernommen() {
                        return Err(format!("{} steht schon im Modell. Bitte dort ändern.", t.name()));
                    }
                    let neu = l.text.split_whitespace().collect::<Vec<_>>().join(" ");
                    match &mut t.was {
                        Was::Mass { text, .. } => {
                            if !neu.is_empty() {
                                masse::lesarten(&neu)?;
                            }
                            *text = neu;
                        }
                        Was::Raum { name, .. } => *name = neu,
                        _ => return Err(format!("{} trägt keinen Text.", t.name())),
                    }
                    t.geprueft = None;
                    t.unsicher = Some(match offener_grund(&t.was) {
                        Some(g) => g,
                        None => "Am Papier vergleichen und einzeln annehmen.".into(),
                    });
                    if t.stand == Stand::Angenommen {
                        t.stand = Stand::Vorschlag;
                    }
                }
                format!("{} eingetragen", anzahl(lesarten.len(), "Lesart", "Lesarten"))
            }
            Self::KontrolleSetzen { blatt, mass } => {
                mass.pruefe()?;
                let b = r.blatt_mut(*blatt)?;
                let mut k = mass.clone();
                k.name = k.name.trim().into();
                let text = format!("Kontrollmaß „{}“ · {} m", k.name, masse::meter(k.soll));
                match b.kontrollen.iter_mut().find(|x| x.name == k.name) {
                    Some(alt) => *alt = k,
                    None => b.kontrollen.push(k),
                }
                text
            }
            Self::KontrolleEntfernen { blatt, name } => {
                let b = r.blatt_mut(*blatt)?;
                let i = b.kontrollen.iter().position(|k| k.name == *name).ok_or("Dieses Kontrollmaß gibt es nicht.")?;
                b.kontrollen.remove(i);
                format!("Kontrollmaß „{name}“ entfernt")
            }
            Self::Einstellen { blatt, geschoss, hoehe } => {
                let b = r.blatt_mut(*blatt)?;
                if b.uebernommen() && geschoss.is_some_and(|g| g != b.geschoss) {
                    return Err("Aus diesem Blatt stehen schon Bauteile im Modell. Das Geschoss bleibt.".into());
                }
                b.geschoss = geschoss.unwrap_or(b.geschoss);
                b.hoehe = hoehe.or(b.hoehe);
                format!("Angaben zu „{}“ geändert", b.name)
            }
            Self::Ausrichten { blatt, punkte } => {
                let b = r.blatt_mut(*blatt)?;
                if b.uebernommen() {
                    return Err("Aus diesem Blatt stehen schon Bauteile im Modell. Die Lage bleibt.".into());
                }
                let a = lage::ausgleich(punkte)?;
                (b.lage, b.passpunkte) = (a.lage, punkte.clone());
                format!("„{}“ über {} Punkte ausgerichtet · {}", b.name, punkte.len(), a.text())
            }
            Self::Bestaetigen { blatt, teile, person, datum } => {
                crate::bestand::datum(datum)?;
                let b = r.blatt_mut(*blatt)?;
                let liste = auswahl_alle(b, teile)?;
                for nr in &liste {
                    let t = b.teil_mut(*nr)?;
                    if !matches!(t.stand, Stand::Angenommen | Stand::Uebernommen(_)) {
                        return Err(format!("{} zuerst annehmen.", t.name()));
                    }
                    t.geprueft = Some(Beleg { person: person.trim().into(), datum: datum.clone() });
                }
                format!("{} geprüft", namen(b, &liste))
            }
            Self::Entfernen { blatt } => {
                let name = r.blatt(*blatt)?.name.clone();
                r.blaetter.retain(|b| b.nr != *blatt);
                format!("Papierplan „{name}“ entfernt")
            }
            Self::Uebernehmen { .. } => return Err("Die Übernahme rechnet am Modell.".into()),
        })
    }

    /// Ein Vorgang, ein Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if matches!(self, Self::Uebernehmen { .. }) {
            p.floor_change_ready()?;
        } else if p.proposal.is_some() || p.job.is_some() {
            return Err("Zuerst die laufende Änderung abschließen.".into());
        }
        let f = self.anwenden(&p.doc, &p.book)?;
        p.commit_identified(f.doc, *f.book, false)?;
        if let Some(ix) = f.ziel {
            if p.book.house.is_some() {
                p.switch_floor(ix);
            }
            p.fit = true;
        }
        let mut text = f.text.clone();
        for h in &f.hinweise {
            text.push_str(". ");
            text.push_str(h.trim_end_matches('.'));
        }
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(f.text)
    }
}

/// Nummern ohne Doppelte. Teile im Modell sind hier nicht mehr änderbar.
fn auswahl(b: &Blatt, teile: &[u32]) -> R<Vec<u32>> {
    let liste = auswahl_alle(b, teile)?;
    for nr in &liste {
        let t = b.teil(*nr)?;
        if t.stand.uebernommen() {
            return Err(format!("{} steht schon im Modell.", t.name()));
        }
    }
    Ok(liste)
}
fn auswahl_alle(b: &Blatt, teile: &[u32]) -> R<Vec<u32>> {
    let liste: Vec<u32> = teile.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    if liste.is_empty() {
        return Err("Es ist kein Teil gewählt.".into());
    }
    for nr in &liste {
        b.teil(*nr)?;
    }
    Ok(liste)
}
fn setzen(b: &mut Blatt, liste: &[u32], stand: Stand) -> R<()> {
    for nr in liste {
        let t = b.teil_mut(*nr)?;
        t.stand = stand.clone();
        if stand != Stand::Angenommen {
            t.geprueft = None;
        }
    }
    Ok(())
}
fn namen(b: &Blatt, liste: &[u32]) -> String {
    match liste {
        [nr] => b.teil(*nr).map_or_else(|_| "Teil".into(), Teil::name),
        _ => anzahl(liste.len(), "Teil", "Teile"),
    }
}

/// Was an einem Teil trotz Korrektur noch fehlt.
fn offener_grund(was: &Was) -> Option<String> {
    let t = match was {
        Was::Oeffnung { typ: Typ::Offen, .. } => "Die Art der Öffnung ist offen.",
        Was::Treppe { aufwaerts: None, .. } => "Die Laufrichtung ist offen.",
        Was::Raum { name, .. } if name.is_empty() => "Der Raumname ist offen.",
        Was::Mass { text, .. } if text.is_empty() => "Die Maßzahl ist offen.",
        _ => return None,
    };
    Some(t.into())
}
/// Lässt sich das Teil so übernehmen, wie es dasteht?
fn annehmbar(b: &Blatt, t: &Teil) -> R<()> {
    if t.stand.uebernommen() {
        return Err(format!("{} steht schon im Modell.", t.name()));
    }
    if let Some(g) = offener_grund(&t.was) {
        return Err(format!("{}: {g}", t.name()));
    }
    if let Was::Oeffnung { wand, .. } = &t.was {
        if !b.teil(*wand)?.gilt() {
            return Err(format!("{}: Die Wand W{wand} ist verworfen.", t.name()));
        }
    }
    Ok(())
}
/// Rückt die Mitte einer Öffnung auf die Achse ihrer Wand.
fn auf_die_wand(b: &Blatt, was: Was) -> R<Was> {
    let Was::Oeffnung { wand, mitte, breite, typ, anschlag } = was else {
        return Ok(was);
    };
    let Was::Wand { a, b: e, .. } = b.teil(wand)?.was else {
        return Err(format!("W{wand} ist keine Wand."));
    };
    let (u, l) = (richtung(a, e), a.dist(e));
    let t = skalar(mitte - a, u);
    if t - breite / 2. < -1e-6 || t + breite / 2. > l + 1e-6 {
        return Err(format!("Die Öffnung ragt über die Wand W{wand} hinaus."));
    }
    let anschlag = anschlag.filter(|_| typ == Typ::Tuer || typ == Typ::Offen);
    Ok(Was::Oeffnung { wand, mitte: a + u * t, breite, typ, anschlag })
}

fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * (1. / a.dist(b).max(1e-9))
}

/// Wandstücke zwischen den Stellen ohne Wand, als Abstände vom Wandanfang.
fn stuecke(laenge: f64, mut luecken: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    luecken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut aus, mut von) = (Vec::new(), 0.);
    for (a, b) in luecken {
        if a - von > 0.02 {
            aus.push((von, a));
        }
        von = f64::max(von, b);
    }
    if laenge - von > 0.02 {
        aus.push((von, laenge));
    }
    aus
}

/// Wände des Blatts als Grundriss in Blattmetern. Die Kennung eines Bauteils
/// ist die Nummer des Teils, bei weiteren Stücken einer Wand darüber.
fn grundriss<'a>(teile: impl Iterator<Item = (u32, &'a Was)> + Clone) -> Doc {
    let mut d = Doc::default();
    let mut naechste = teile.clone().map(|t| t.0).max().unwrap_or(0) + 1;
    for (nr, was) in teile.clone() {
        let Was::Wand { a, b, dicke } = was else { continue };
        let u = richtung(*a, *b);
        let luecken = teile
            .clone()
            .filter_map(|(_, w)| match w {
                Was::Oeffnung { wand, mitte, breite, typ: Typ::Luecke, .. } if *wand == nr => {
                    let t = skalar(*mitte - *a, u);
                    Some((t - breite / 2., t + breite / 2.))
                }
                _ => None,
            })
            .collect();
        for (i, (von, bis)) in stuecke(a.dist(*b), luecken).into_iter().enumerate() {
            let id = if i == 0 {
                nr
            } else {
                naechste += 1;
                naechste - 1
            };
            d.items.push(Item { id, kind: Kind::Wall, a: *a + u * von, b: *a + u * bis, thick: *dicke, ..Item::default() });
        }
    }
    d
}
/// Raummitten aus frisch gelesenen Wänden.
fn raeume_aus(teile: &[(Was, Option<String>)]) -> Vec<Pt> {
    let d = grundriss(teile.iter().enumerate().map(|(i, t)| (i as u32 + 1, &t.0)));
    raeume::erkennen(&d).into_iter().map(|r| r.mitte).collect()
}
