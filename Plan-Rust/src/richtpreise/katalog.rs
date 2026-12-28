//! Der Katalog im Speicher. Gemeinsame Texte einer Gruppe stehen nur einmal
//! da, deshalb passt die ganze Ausgabe in wenige Megabyte.
use super::{
    kodex::{gruppen, stamm_ok, zerlegen, Ausgabe, Gueltigkeit},
    preis::{Einheitspreis, KeinPreis, Mass, Preis},
    suche::Faltung,
    R,
};
use crate::mitrechnung::mengenliste::Einheit;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Sprache {
    #[default]
    Deutsch,
    Italienisch,
}
impl Sprache {
    pub const ALLE: [Self; 2] = [Self::Deutsch, Self::Italienisch];
    pub fn titel(self) -> &'static str {
        ["Deutsch", "Italiano"][self as usize]
    }
}

/// Herkunft einer Sprachfassung.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Quelldatei {
    pub name: String,
    /// SHA-256 der eingelesenen Datei, wie sie das Land anbietet.
    pub sha256: String,
}
/// Angaben zur Ausgabe, wie sie in den XML-Dateien stehen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kopf {
    pub ausgabe: Ausgabe,
    pub herausgeber: String,
    /// Lizenzvermerk der Datei, etwa `CC BY 3.0`.
    pub lizenz: String,
    /// Deutsch, Italienisch.
    pub quellen: [Quelldatei; 2],
    /// SHA-256 über alle Texte und Preise. Gleich, egal ob die Dateien
    /// gepackt oder entpackt eingelesen wurden.
    pub inhalt: String,
}
impl Kopf {
    pub fn gueltigkeit(&self) -> Gueltigkeit {
        self.ausgabe.gueltigkeit()
    }
    /// Quellenangabe mit Lizenz für Oberfläche, Ausgaben und Berichte.
    pub fn quellenangabe(&self) -> String {
        format!(
            "{} · Richtpreisverzeichnis {} · {} · für KIONOV.plan umgewandelt, Texte und Preise unverändert",
            self.herausgeber,
            self.ausgabe.text(),
            self.lizenz
        )
    }
}

/// Texte einer Ebene der Gliederung, jeweils Deutsch und Italienisch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Stufe {
    /// Kodex der Gruppe ohne Präfix, etwa `02.04`.
    #[serde(rename = "k")]
    pub kodex: Box<str>,
    #[serde(rename = "t")]
    pub kurz: [Box<str>; 2],
    /// Leer, wenn die Kurzbezeichnung schon der ganze Text ist.
    #[serde(rename = "l")]
    pub lang: [Box<str>; 2],
}
/// Eine Ebene des amtlichen Textes. Der vollständige Text einer Position setzt
/// sich aus allen fünf Ebenen zusammen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ebene<'a> {
    /// Kodex der Gruppe ohne Präfix.
    pub kodex: &'a str,
    pub kurz: &'a str,
    pub lang: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Position {
    /// Amtlicher Kodex mit Präfix.
    #[serde(rename = "k")]
    pub kodex: Box<str>,
    #[serde(rename = "e")]
    pub(super) ebenen: [u32; 5],
    #[serde(rename = "u")]
    pub(super) einheit: u16,
    #[serde(rename = "p")]
    pub preis: Preis,
    /// Erfüllt die Mindestumweltkriterien (MUK, italienisch CAM).
    #[serde(rename = "m")]
    pub umweltkriterien: bool,
}
impl Position {
    /// Kodex ohne Präfix. Er bleibt beim Wechsel der Ausgabe gleich.
    pub fn stamm(&self) -> &str {
        self.kodex.split_once('_').map_or(&self.kodex, |v| v.1)
    }
}

/// Eine vollständige Ausgabe des Richtpreisverzeichnisses.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Katalog {
    pub kopf: Kopf,
    pub(super) stufen: Vec<Stufe>,
    /// Amtliche Einheiten, Deutsch und Italienisch.
    pub(super) einheiten: Vec<[Box<str>; 2]>,
    pub(super) positionen: Vec<Position>,
    /// Nummern der Positionen, sortiert nach Stamm.
    #[serde(skip)]
    pub(super) folge: Vec<u32>,
    #[serde(skip)]
    pub(super) faltung: Faltung,
}
impl PartialEq for Katalog {
    fn eq(&self, o: &Self) -> bool {
        self.kopf == o.kopf
            && self.stufen == o.stufen
            && self.einheiten == o.einheiten
            && self.positionen == o.positionen
    }
}

impl Katalog {
    /// Prüft den Aufbau und legt die Verzeichnisse zum Nachschlagen an.
    pub(super) fn fertig(mut self) -> R<Self> {
        let a = &self.kopf.ausgabe;
        a.pruefe()?;
        for p in &self.positionen {
            if !zerlegen(&p.kodex)
                .is_some_and(|(l, j, s)| l == a.land && j == a.jahr % 100 && stamm_ok(s))
            {
                return Err(format!("Der Kodex {} passt nicht zur Ausgabe.", p.kodex));
            }
            if p.ebenen.iter().any(|e| *e as usize >= self.stufen.len())
                || p.einheit as usize >= self.einheiten.len()
            {
                return Err("Der Preiskatalog ist unvollständig.".into());
            }
        }
        let positionen = &self.positionen;
        let stamm = |i: u32| positionen[i as usize].stamm();
        let mut folge: Vec<u32> = (0..positionen.len() as u32).collect();
        folge.sort_by(|a, b| stamm(*a).cmp(stamm(*b)));
        if let Some(w) = folge.windows(2).find(|w| stamm(w[0]) == stamm(w[1])) {
            return Err(format!("Der Kodex {} steht doppelt im Verzeichnis.", stamm(w[0])));
        }
        self.folge = folge;
        self.faltung = Faltung::neu(&self.stufen, &self.positionen);
        Ok(self)
    }

    /// Alle Positionen in amtlicher Reihenfolge.
    pub fn positionen(&self) -> &[Position] {
        &self.positionen
    }
    /// Position zu einem Kodex, mit dem Präfix dieser Ausgabe oder ohne.
    /// Ein Kodex mit fremdem Präfix wird nicht umgedeutet, dafür gibt es
    /// [`Katalog::aufloesen`].
    pub fn position(&self, kodex: &str) -> Option<&Position> {
        let kodex = kodex.trim();
        let a = &self.kopf.ausgabe;
        match zerlegen(kodex) {
            Some((l, j, s)) if l == a.land && j == a.jahr % 100 => self.nach_stamm(s),
            Some(_) => None,
            None => self.nach_stamm(kodex),
        }
    }
    pub(super) fn nach_stamm(&self, stamm: &str) -> Option<&Position> {
        self.folge
            .binary_search_by(|i| self.positionen[*i as usize].stamm().cmp(stamm))
            .ok()
            .map(|i| &self.positionen[self.folge[i] as usize])
    }
    /// Amtliche Einheit im Wortlaut.
    pub fn einheit(&self, p: &Position, s: Sprache) -> &str {
        &self.einheiten[p.einheit as usize][s as usize]
    }
    pub fn mass(&self, p: &Position) -> Mass {
        Mass::aus(self.einheit(p, Sprache::Deutsch))
    }
    /// Preis einer Position je `ziel`. `dicke` in Metern ist nötig, wenn das
    /// Verzeichnis nach Volumen oder je Zentimeter rechnet, die Menge aber eine
    /// Fläche ist.
    pub fn preis(
        &self,
        p: &Position,
        ziel: Einheit,
        dicke: Option<f64>,
    ) -> Result<Einheitspreis, KeinPreis> {
        p.preis.in_einheit(self.mass(p), ziel, dicke)
    }
    /// Kapitel, Unterkapitel, Gruppe, Hauptposition und Position.
    pub fn ebenen(&self, p: &Position, s: Sprache) -> [Ebene<'_>; 5] {
        p.ebenen.map(|i| {
            let e = &self.stufen[i as usize];
            let (kurz, lang) = (&*e.kurz[s as usize], &*e.lang[s as usize]);
            Ebene {
                kodex: &e.kodex,
                kurz,
                lang: if lang.is_empty() { kurz } else { lang },
            }
        })
    }
    /// Hauptposition und Position in Kurzform für Listen.
    pub fn kurztext(&self, p: &Position, s: Sprache) -> String {
        let e = self.ebenen(p, s);
        if e[3].kurz == e[4].kurz {
            e[4].kurz.to_owned()
        } else {
            format!("{} · {}", e[3].kurz, e[4].kurz)
        }
    }
    /// Vollständiger amtlicher Text. Wiederholt eine Ebene die vorige
    /// wörtlich, steht sie nur einmal da.
    pub fn volltext(&self, p: &Position, s: Sprache) -> String {
        let mut aus = Vec::<&str>::new();
        for e in self.ebenen(p, s) {
            if aus.last() != Some(&e.lang) {
                aus.push(e.lang);
            }
        }
        aus.join("\n\n")
    }
    /// Kapitel mit Kodex, Bezeichnung und Anzahl der Positionen.
    pub fn kapitel(&self, s: Sprache) -> Vec<(&str, &str, usize)> {
        let mut liste = Vec::<(&str, &str, usize)>::new();
        for i in &self.folge {
            let p = &self.positionen[*i as usize];
            let k = gruppen(p.stamm(), 1);
            match liste.last_mut() {
                Some(l) if l.0 == k => l.2 += 1,
                _ => liste.push((k, &self.stufen[p.ebenen[0] as usize].kurz[s as usize], 1)),
            }
        }
        liste
    }
    /// Amtliche Einheiten, wie sie im Verzeichnis vorkommen.
    pub fn einheiten(&self, s: Sprache) -> Vec<&str> {
        let mut liste: Vec<&str> = self.einheiten.iter().map(|e| &*e[s as usize]).collect();
        liste.sort_unstable();
        liste.dedup();
        liste
    }
}
