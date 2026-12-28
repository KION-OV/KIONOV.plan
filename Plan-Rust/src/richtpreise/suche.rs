//! Suche nach Text, Kodex, Kapitel und Einheit. Gesucht wird immer in beiden
//! Sprachen. Jeder gemeinsame Text wird nur einmal durchsucht, deshalb bleibt
//! die Suche auch bei der ganzen Ausgabe flüssig.
use super::{
    katalog::{Katalog, Position, Stufe},
    preis::Preis,
};
use crate::mitrechnung::mengenliste::Einheit;

/// Eine Suchanfrage. Leere Felder schränken nichts ein.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Frage {
    /// Begriffe oder Anfang eines Kodex. Alle Begriffe müssen vorkommen.
    pub text: String,
    /// Kodex einer Gruppe ohne Präfix, etwa `02` oder `02.04`.
    pub kapitel: String,
    /// Amtliche Einheit in einer der beiden Sprachen.
    pub einheit: String,
    /// Nur Positionen, deren Einheit sich auf diese Menge umrechnen lässt.
    /// Der zweite Wert ist die Dicke in Metern.
    pub fuer: Option<(Einheit, Option<f64>)>,
    pub nur_mit_preis: bool,
    /// Nur Positionen nach Mindestumweltkriterien (MUK).
    pub umweltkriterien: bool,
}

/// Kleinschreibung, Umlaute als Doppellaut und Akzente ohne Zeichen. So
/// findet „daemmung“ auch „Dämmung“ und „umidita“ auch „umidità“.
pub(super) fn falten(text: &str, aus: &mut String) {
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => aus.push_str("ae"),
            'ö' => aus.push_str("oe"),
            'ü' => aus.push_str("ue"),
            'ß' => aus.push_str("ss"),
            'à' | 'á' | 'â' => aus.push('a'),
            'è' | 'é' | 'ê' => aus.push('e'),
            'ì' | 'í' | 'î' => aus.push('i'),
            'ò' | 'ó' | 'ô' => aus.push('o'),
            'ù' | 'ú' | 'û' => aus.push('u'),
            '²' => aus.push('2'),
            '³' => aus.push('3'),
            '’' | '‘' => aus.push('\''),
            c => aus.push(c),
        }
    }
}

/// Suchtexte je Stufe. Bei Kapitel und Unterkapitel nur die Bezeichnung, denn
/// deren Vorbemerkungen zählen das ganze Kapitel auf und träfen fast alles.
#[derive(Clone, Debug, Default)]
pub(super) struct Faltung {
    texte: Vec<Box<str>>,
}
impl Faltung {
    pub fn neu(stufen: &[Stufe], positionen: &[Position]) -> Self {
        let mut oben = vec![false; stufen.len()];
        for p in positionen {
            for e in &p.ebenen[..2] {
                oben[*e as usize] = true;
            }
        }
        let texte = stufen.iter().zip(oben).map(|(s, oben)| {
            let mut t = String::new();
            for i in 0..2 {
                falten(&s.kurz[i], &mut t);
                t.push('\n');
                if !oben {
                    falten(&s.lang[i], &mut t);
                    t.push('\n');
                }
            }
            t.into_boxed_str()
        });
        Self { texte: texte.collect() }
    }
}

/// Gewicht eines Treffers je Ebene. Je näher an der Position, desto besser.
const GEWICHT: [u32; 5] = [16, 12, 6, 2, 1];

/// Ein Suchwort mit seinen Treffern.
struct Wort {
    /// Gesetzt, wenn das Wort auch der Anfang eines Kodex sein kann.
    kodex: Option<String>,
    stufen: Vec<bool>,
}
impl Wort {
    /// Gewicht des besten Treffers oder `None`.
    fn passt(&self, p: &Position) -> Option<u32> {
        if self.kodex.as_deref().is_some_and(|k| p.stamm().starts_with(k)) {
            return Some(0);
        }
        p.ebenen
            .iter()
            .zip(GEWICHT)
            .filter(|(e, _)| self.stufen[**e as usize])
            .map(|(_, g)| g)
            .min()
    }
}

impl Katalog {
    /// Passende Positionen, die besten zuerst. Bei gleicher Güte stehen
    /// Positionen mit Preis vorn, danach gilt die amtliche Reihenfolge.
    pub fn suche(&self, f: &Frage) -> Vec<&Position> {
        let nummern = self.suche_nummern(f).into_iter();
        nummern.map(|i| &self.positionen[i as usize]).collect()
    }
    /// Wie [`Katalog::suche`], aber mit den Nummern der Positionen.
    pub(super) fn suche_nummern(&self, f: &Frage) -> Vec<u32> {
        let mut text = String::new();
        falten(&f.text, &mut text);
        let einzeln = text.split_whitespace().count() == 1;
        let worte: Vec<Wort> = text
            .split_whitespace()
            .map(|w| {
                // „10“ neben anderen Wörtern ist eine Zahl und kein Kapitel.
                let form = einzeln || w.contains(['.', '_']);
                let k = w.rsplit_once('_').map_or(w, |v| v.1);
                Wort {
                    kodex: (form && k.starts_with(|c: char| c.is_ascii_digit()))
                        .then(|| k.to_ascii_uppercase()),
                    stufen: self.faltung.texte.iter().map(|t| t.contains(w)).collect(),
                }
            })
            .collect();
        let im_kapitel = |p: &Position| {
            f.kapitel.is_empty()
                || p.stamm()
                    .strip_prefix(f.kapitel.as_str())
                    .is_some_and(|r| r.is_empty() || r.starts_with('.'))
        };
        let gleiche_einheit = |p: &Position| {
            f.einheit.is_empty()
                || self.einheiten[p.einheit as usize].iter().any(|e| **e == *f.einheit)
        };
        let mut liste = Vec::<(u32, bool, u32)>::new();
        for (i, p) in self.positionen.iter().enumerate() {
            let ohne = !matches!(p.preis, Preis::Betrag(_));
            if (f.nur_mit_preis && ohne)
                || (f.umweltkriterien && !p.umweltkriterien)
                || !im_kapitel(p)
                || !gleiche_einheit(p)
                || f.fuer.is_some_and(|(z, d)| self.mass(p).faktor(z, d).is_err())
            {
                continue;
            }
            if let Some(g) = worte.iter().try_fold(0, |g, w| Some(g + w.passt(p)?)) {
                liste.push((g, ohne, i as u32));
            }
        }
        liste.sort_by_key(|(g, ohne, _)| (*g, *ohne));
        liste.into_iter().map(|v| v.2).collect()
    }
}
