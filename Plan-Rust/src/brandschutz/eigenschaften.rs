//! BRA-02 · Eigenschaften der Bauteile in Abschnittsgrenzen.
//!
//! Neben dem Feuerwiderstand in Minuten führt das Modul Baustoffverhalten,
//! Rauchschutz und Selbstschluss. Anforderung und Nachweis stehen getrennt,
//! jeweils mit Quelle und Stand. Fehlt eine Seite, ist die Eigenschaft offen.
//!
//! Klassen des Baustoffverhaltens sind Freitext aus dem Beleg. Das Modul
//! kennt keine Rangfolge. Zwei verschiedene Klassen bleiben deshalb offen, bis
//! eine Fachperson die Anforderung mit derselben Bezeichnung einträgt.
use super::formen;
use super::teile::{ebenenname, paartitel, Bauteil, Bauteilart, Grenzen, Seite};
use super::{kurz, text, Belegart, Brandschutz, R};
use crate::detail::Book;
use crate::kern::Pt;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Verfahren, Werte};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Merkmal {
    #[default]
    Baustoff,
    Rauchschutz,
    Selbstschluss,
}
impl Merkmal {
    pub const ALLE: [Self; 3] = [Self::Baustoff, Self::Rauchschutz, Self::Selbstschluss];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Baustoff => "Baustoffverhalten",
            Self::Rauchschutz => "Rauchschutz",
            Self::Selbstschluss => "Selbstschluss",
        }
    }
    /// Bei welchen Bauteilen die Eigenschaft geführt wird. Leitungen haben
    /// ihre Abschottung.
    pub fn fuer(self, art: Bauteilart) -> bool {
        match self {
            Self::Baustoff => art != Bauteilart::Leitung,
            Self::Rauchschutz => matches!(art, Bauteilart::Tuer | Bauteilart::Fenster),
            Self::Selbstschluss => art == Bauteilart::Tuer,
        }
    }
    fn schluessel(self) -> &'static str {
        match self {
            Self::Baustoff => "baustoff",
            Self::Rauchschutz => "rauchschutz",
            Self::Selbstschluss => "selbstschluss",
        }
    }
}

/// Was der Beleg sagt. `Nein` heißt bei der Anforderung „nicht gefordert“,
/// beim Nachweis „nicht vorhanden“.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Inhalt {
    Klasse(String),
    Ja,
    Nein,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Merkmalswert {
    pub inhalt: Inhalt,
    /// Dokument, Prüfzeugnis oder Konzept.
    pub quelle: String,
    /// Ausgabe, Revision oder Datum der Quelle.
    pub stand: String,
}
impl Merkmalswert {
    pub(super) fn pruefe(&self, merkmal: Merkmal, art: Belegart) -> R<()> {
        text(&self.quelle, 96, "Quelle")?;
        text(&self.stand, 64, "Stand der Quelle")?;
        match (&self.inhalt, merkmal) {
            (Inhalt::Klasse(k), Merkmal::Baustoff) => text(k, 24, "Klasse"),
            (Inhalt::Nein, Merkmal::Baustoff) if art == Belegart::Anforderung => Ok(()),
            (_, Merkmal::Baustoff) => {
                Err("Beim Baustoffverhalten die Klasse aus dem Beleg eintragen.".into())
            }
            (Inhalt::Klasse(_), _) => Err(format!("{} mit Ja oder Nein angeben.", merkmal.titel())),
            _ => Ok(()),
        }
    }
    /// Quelle und Stand, bei Klassen mit ihrem Wortlaut. Eine geänderte Klasse
    /// ist damit auch im Laufprotokoll eine geänderte Eingabe.
    fn herkunft(&self) -> String {
        let quelle = self.quelle();
        match &self.inhalt {
            Inhalt::Klasse(k) => format!("{quelle} · {}", k.trim()),
            _ => quelle,
        }
    }
    pub fn quelle(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
    pub fn anzeige(&self, art: Belegart) -> String {
        match (&self.inhalt, art) {
            (Inhalt::Klasse(k), _) => k.trim().to_string(),
            (Inhalt::Ja, Belegart::Anforderung) => "gefordert".into(),
            (Inhalt::Nein, Belegart::Anforderung) => "nicht gefordert".into(),
            (Inhalt::Ja, Belegart::Vorhanden) => "vorhanden".into(),
            (Inhalt::Nein, Belegart::Vorhanden) => "nicht vorhanden".into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Merkmalsangabe {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anforderung: Option<Merkmalswert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vorhanden: Option<Merkmalswert>,
}
impl Merkmalsangabe {
    pub fn is_empty(&self) -> bool {
        self.anforderung.is_none() && self.vorhanden.is_none()
    }
    pub fn feld(&mut self, art: Belegart) -> &mut Option<Merkmalswert> {
        match art {
            Belegart::Anforderung => &mut self.anforderung,
            Belegart::Vorhanden => &mut self.vorhanden,
        }
    }
    pub(super) fn pruefe(&self, merkmal: Merkmal) -> R<()> {
        for (art, w) in [
            (Belegart::Anforderung, &self.anforderung),
            (Belegart::Vorhanden, &self.vorhanden),
        ] {
            if let Some(w) = w {
                w.pruefe(merkmal, art)?;
            }
        }
        Ok(())
    }
}
/// Angaben je Bauteilschlüssel und Merkmal.
pub(crate) type Merkmale = BTreeMap<String, BTreeMap<Merkmal, Merkmalsangabe>>;

/// Ergebnis des Vergleichs einer Eigenschaft. „Erfüllt“ gibt es nicht: Auch
/// ein deckender Beleg ist nur ein Vergleich zweier Angaben.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Offen(Grund),
    /// Beide Angaben belegt, der Nachweis bleibt nicht unter der Anforderung.
    Deckt,
    NichtGefordert,
    Abweichung,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grund {
    Beides,
    Anforderung,
    Nachweis,
    /// Zwei verschiedene Klassen ohne bekannte Rangfolge.
    Klasse,
}
impl Status {
    pub fn offen(self) -> bool {
        matches!(self, Self::Offen(_))
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Offen(Grund::Beides) => "offen, Anforderung und Nachweis fehlen",
            Self::Offen(Grund::Anforderung) => "offen, Anforderung fehlt",
            Self::Offen(Grund::Nachweis) => "offen, Nachweis fehlt",
            Self::Offen(Grund::Klasse) => "offen, Klassen fachlich zuordnen",
            Self::Deckt => "Nachweis deckt die Anforderung",
            Self::NichtGefordert => "nicht gefordert",
            Self::Abweichung => "Nachweis weicht ab",
        }
    }
}

/// Vergleich eines Merkmals. Ohne Angabe sind beide Seiten offen.
pub(crate) fn vergleiche(a: Option<&Merkmalsangabe>) -> Status {
    let (soll, ist) = a.map_or((None, None), |a| {
        (a.anforderung.as_ref(), a.vorhanden.as_ref())
    });
    match (soll.map(|w| &w.inhalt), ist.map(|w| &w.inhalt)) {
        (None, None) => Status::Offen(Grund::Beides),
        (None, Some(_)) => Status::Offen(Grund::Anforderung),
        (Some(Inhalt::Nein), _) => Status::NichtGefordert,
        (Some(_), None) => Status::Offen(Grund::Nachweis),
        (Some(Inhalt::Ja), Some(Inhalt::Ja)) => Status::Deckt,
        (Some(Inhalt::Klasse(a)), Some(Inhalt::Klasse(b))) if gleiche_klasse(a, b) => Status::Deckt,
        (Some(Inhalt::Klasse(_)), Some(_)) => Status::Offen(Grund::Klasse),
        (Some(Inhalt::Ja), Some(_)) => Status::Abweichung,
    }
}
/// Schreibweise ohne Leerzeichen und Großschreibung.
fn gleiche_klasse(a: &str, b: &str) -> bool {
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    norm(a) == norm(b)
}

/// Eine Eigenschaft eines Bauteils. `None` steht für den Feuerwiderstand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub merkmal: Option<Merkmal>,
    pub status: Status,
}
impl Zeile {
    pub fn titel(&self) -> &'static str {
        self.merkmal.map_or("Feuerwiderstand", Merkmal::titel)
    }
}

/// Alle Eigenschaften eines Bauteils mit seiner Stelle im Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub bauteil: Bauteil,
    pub ebene: usize,
    pub ort: Pt,
    pub zeilen: Vec<Zeile>,
}
impl Befund {
    pub fn offen(&self) -> usize {
        self.zeilen.iter().filter(|z| z.status.offen()).count()
    }
    pub fn abweichend(&self) -> usize {
        self.zeilen
            .iter()
            .filter(|z| z.status == Status::Abweichung)
            .count()
    }
    /// Kurzer Stand für die Bauteilliste. Eine Abweichung geht vor, offene
    /// Eigenschaften bleiben daneben genannt.
    pub fn status(&self) -> String {
        match (self.abweichend(), self.offen()) {
            (0, 0) => "belegt".into(),
            (0, o) if o == self.zeilen.len() => "ungeklärt".into(),
            (0, o) => format!("{o} von {} Eigenschaften offen", self.zeilen.len()),
            (a, 0) => format!("{a} abweichend"),
            (a, o) => format!("{a} abweichend, {o} offen"),
        }
    }
    pub fn anzeige(&self, book: &Book) -> String {
        let gruende: Vec<String> = self
            .zeilen
            .iter()
            .filter(|z| z.status == Status::Abweichung)
            .map(|z| format!("{}: {}", z.titel(), z.status.titel()))
            .collect();
        format!(
            "{} · {} · {} · x {} y {} · {}",
            self.bauteil.titel,
            paartitel(self.bauteil.paar),
            ebenenname(book, self.ebene),
            super::ansicht::zahl(self.ort.x, 2),
            super::ansicht::zahl(self.ort.y, 2),
            gruende.join(", ")
        )
    }
}

fn feuerwiderstand(b: &Brandschutz, key: &str) -> Status {
    let a = b.angaben.get(key);
    let (soll, ist) = a.map_or((None, None), |a| {
        (a.anforderung.as_ref(), a.vorhanden.as_ref())
    });
    match (soll, ist) {
        (None, None) => Status::Offen(Grund::Beides),
        (None, Some(_)) => Status::Offen(Grund::Anforderung),
        (Some(_), None) => Status::Offen(Grund::Nachweis),
        // Grenzfall: Gleiche Werte decken sich.
        (Some(soll), Some(ist)) if ist.minuten >= soll.minuten => Status::Deckt,
        _ => Status::Abweichung,
    }
}

/// Außenbauteile zählen nur mit mindestens einer Angabe.
fn zaehlt(b: &Brandschutz, t: &Bauteil) -> bool {
    t.paar[1] != Seite::Aussen
        || b.angaben.contains_key(&t.key)
        || b.eigenschaften.contains_key(&t.key)
}

/// Vergleich aller Bauteile der Grenze. Leitungen prüft die Abschottung.
pub(crate) fn befunde(book: &Book, g: &Grenzen) -> Vec<Befund> {
    let b = &book.brandschutz;
    g.bauteile(book)
        .into_iter()
        .filter(|t| t.art != Bauteilart::Leitung && zaehlt(b, t))
        .map(|t| {
            let mut zeilen = vec![Zeile {
                merkmal: None,
                status: feuerwiderstand(b, &t.key),
            }];
            let angaben = b.eigenschaften.get(&t.key);
            for m in Merkmal::ALLE.into_iter().filter(|m| m.fuer(t.art)) {
                zeilen.push(Zeile {
                    merkmal: Some(m),
                    status: vergleiche(angaben.and_then(|a| a.get(&m))),
                });
            }
            let (ebene, ort) = stelle(book, g, &t);
            Befund {
                bauteil: t,
                ebene,
                ort,
                zeilen,
            }
        })
        .collect()
}

/// Geschoss und Grundrisspunkt eines Bauteils: Mitte des längsten Wandstücks,
/// Mitte der Öffnung oder ein Punkt im größten Deckenfeld.
pub(super) fn stelle(book: &Book, g: &Grenzen, t: &Bauteil) -> (usize, Pt) {
    let waende = || g.waende.iter().filter(|w| w.paar == t.paar);
    if let Some(w) = waende()
        .filter(|w| w.key == t.key)
        .max_by(|a, b| a.laenge().total_cmp(&b.laenge()))
    {
        return (w.ebene, (w.a + w.b) * 0.5);
    }
    for w in waende() {
        if let Some(o) = w.oeffnungen.iter().find(|o| o.key == t.key) {
            return (w.ebene, w.punkt((o.von + o.bis) * 0.5));
        }
    }
    let geschosse = book.house.as_ref().map_or(1, |h| h.levels.len().max(1));
    // BIM-47: Einbau im Dach, gezeigt im obersten Geschoss.
    for d in g.decken.iter().filter(|d| d.paar == t.paar) {
        if let Some(f) = d.einbauten.iter().find(|e| e.key == t.key).and_then(|e| e.formen.first()) {
            return (d.ebene.min(geschosse - 1), formen::innenpunkt(f));
        }
    }
    let feld = g.decken.iter().find(|d| d.paar == t.paar && d.key == t.key);
    if let Some(d) = feld {
        let zu = formen::ohne(&d.flaeche, &d.durchlass());
        let teil = zu
            .iter()
            .max_by(|a, b| {
                let f = |t: &Vec<formen::Ring>| formen::flaeche(&vec![t.clone()]);
                f(a).total_cmp(&f(b))
            })
            .or(d.flaeche.first())
            .map(|t| formen::innenpunkt(t));
        // Das Dach liegt über dem obersten Geschoss und wird dort gezeigt.
        return (d.ebene.min(geschosse - 1), teil.unwrap_or_default());
    }
    g.durchdringungen
        .iter()
        .flatten()
        .find(|d| d.key == t.key)
        .map_or((0, Pt::default()), |d| (d.ebene.min(geschosse - 1), d.ort))
}

pub(super) const REGEL: (&str, &str) = (
    "KIONOV.plan Vergleich belegter Eigenschaften ohne Aussage zur Zulässigkeit",
    "BRA-02/1",
);
const VERGLEICH: (&str, u32) = ("Vergleich belegter Bauteileigenschaften", 1);
pub(super) const VERFAHREN: Verfahren = Verfahren {
    name: VERGLEICH.0,
    version: VERGLEICH.1,
    rechne: vergleich,
};
const WERTE: [(&str, &str); 5] = [
    ("anzahl", "1"),
    ("belegt", "1"),
    ("nicht_gefordert", "1"),
    ("abweichend", "1"),
    ("ungeklaert", "1"),
];

/// Ein Schritt je Seitenpaar, sobald dort mindestens eine Eigenschaft
/// eingetragen ist. Ohne Einträge bleibt das Rechenmodell wie in BRA-01.
///
/// Verschlüsselung: Ja und Klasse der Anforderung 1, Nein 0. Beim Nachweis
/// einer Klasse steht 1 für dieselbe Klasse, 0 für eine andere.
pub(super) fn schritte(g: &Grenzen, book: &Book, m: &mut Rechenmodell) {
    let b = &book.brandschutz;
    let mut je_paar: BTreeMap<_, Vec<Bauteil>> = BTreeMap::new();
    for t in g.bauteile(book) {
        if t.art != Bauteilart::Leitung && zaehlt(b, &t) {
            je_paar.entry(t.paar).or_default().push(t);
        }
    }
    for (paar, teile) in je_paar {
        if !teile.iter().any(|t| b.eigenschaften.contains_key(&t.key)) {
            continue;
        }
        let ps = super::rechenstand::paarschluessel(paar);
        let mut e = Vec::new();
        for t in &teile {
            let objekt = super::rechenstand::objekt(&t.key);
            let angaben = b.eigenschaften.get(&t.key);
            for merkmal in Merkmal::ALLE.into_iter().filter(|x| x.fuer(t.art)) {
                let vor = format!("{ps}/eigenschaft/{}/{}", kurz(&t.key), merkmal.schluessel());
                let mut dazu = |name: &str, art: Art, wert: f64, stand: &str| {
                    let key = format!("{vor}/{name}");
                    m.eingabe(key.clone(), Eingabe::neu(art, wert, "1", &objekt, stand));
                    e.push(key);
                };
                dazu("gefuehrt", Art::Randbedingung, 1., REGEL.1);
                let Some(a) = angaben.and_then(|x| x.get(&merkmal)) else {
                    continue;
                };
                if let Some(w) = &a.anforderung {
                    let soll = if w.inhalt == Inhalt::Nein { 0. } else { 1. };
                    dazu("anforderung", Art::Randbedingung, soll, &w.herkunft());
                }
                if let Some(w) = &a.vorhanden {
                    let ist = match (&w.inhalt, a.anforderung.as_ref().map(|s| &s.inhalt)) {
                        (Inhalt::Klasse(k), Some(Inhalt::Klasse(s))) => gleiche_klasse(k, s),
                        (Inhalt::Klasse(_), _) => false,
                        (inhalt, _) => *inhalt == Inhalt::Ja,
                    };
                    dazu(
                        "vorhanden",
                        Art::Kennwert,
                        f64::from(u8::from(ist)),
                        &w.herkunft(),
                    );
                }
            }
        }
        m.schritt(&format!("eigenschaften_{ps}"), VERGLEICH, REGEL, e, &WERTE);
    }
}

fn vergleich(w: &Werte) -> R<Ausgabe> {
    let (mut anzahl, mut belegt, mut ohne, mut abweichend) = (0., 0., 0., 0.);
    for k in w.schluessel() {
        let Some(teil) = k.strip_suffix("/gefuehrt") else {
            continue;
        };
        anzahl += w.get(k, "1")?;
        let soll = w.optional(&format!("{teil}/anforderung"), "1")?;
        let ist = w.optional(&format!("{teil}/vorhanden"), "1")?;
        match (soll, ist) {
            (Some(soll), _) if soll < 0.5 => ohne += 1.,
            (Some(_), Some(ist)) if ist > 0.5 => belegt += 1.,
            // Verschiedene Klassen sind keine Abweichung, sondern ungeklärt.
            (Some(_), Some(_)) if !teil.ends_with("/baustoff") => abweichend += 1.,
            _ => {}
        }
    }
    let ungeklaert = anzahl - belegt - ohne - abweichend;
    let mut a = Ausgabe::default();
    if ungeklaert > 0. {
        a.warnung(format!(
            "{ungeklaert} von {anzahl} Eigenschaften ungeklärt: Anforderung oder Nachweis fehlt oder die Klassen sind verschieden."
        ));
    }
    if abweichend > 0. {
        a.warnung(format!(
            "Bei {abweichend} Eigenschaften nennt der Nachweis „nicht vorhanden“, obwohl sie gefordert sind."
        ));
    }
    a.wert("anzahl", anzahl)
        .wert("belegt", belegt)
        .wert("nicht_gefordert", ohne)
        .wert("abweichend", abweichend)
        .wert("ungeklaert", ungeklaert);
    Ok(a)
}
