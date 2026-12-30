//! KI-08 · Liest eine deutsche Gebäudebeschreibung auf diesem Gerät. Es zählt
//! nur, was sich an einer Stelle im Text festmachen lässt. Alles andere bleibt
//! offen und wird später als Annahme gezeigt.
use super::{Angaben, Bauweise, Dachform, Feld, Gelaende, NUR_MFH, R};
use std::collections::BTreeMap;

pub(super) struct Lesung {
    pub angaben: Angaben,
    /// Wortlaut je Angabe.
    pub stellen: BTreeMap<Feld, String>,
    pub offen: Vec<String>,
}

/// Wort mit seiner Lage im Text. Bindestriche trennen Wörter.
struct Wort {
    klein: String,
    von: usize,
    bis: usize,
    /// Danach endet ein Satz.
    ende: bool,
}

fn worte(text: &str) -> Vec<Wort> {
    let zeichen: Vec<(usize, char)> = text.char_indices().collect();
    let mut out: Vec<Wort> = Vec::new();
    let mut i = 0;
    while i < zeichen.len() {
        let (von, c) = zeichen[i];
        if !c.is_alphanumeric() {
            if matches!(c, '.' | ';' | '!' | '?' | '\n') {
                if let Some(w) = out.last_mut() {
                    w.ende = true;
                }
            }
            i += 1;
            continue;
        }
        let ziffer = c.is_ascii_digit();
        let mut j = i;
        while j < zeichen.len() {
            let c = zeichen[j].1;
            // „82,5“ bleibt eine Zahl, „6 Wohnungen“ und „6Wohnungen“ trennen sich.
            let komma = ziffer
                && matches!(c, ',' | '.')
                && zeichen.get(j + 1).is_some_and(|n| n.1.is_ascii_digit());
            if !(komma || c.is_alphanumeric() && (c.is_ascii_digit() || !ziffer)) {
                break;
            }
            j += 1;
        }
        let bis = zeichen.get(j).map_or(text.len(), |z| z.0);
        out.push(Wort { klein: text[von..bis].to_lowercase(), von, bis, ende: false });
        i = j;
    }
    out
}

const ZAHLWORTE: [(&str, usize); 28] = [
    ("vierundzwanzig", 24),
    ("dreiundzwanzig", 23),
    ("zweiundzwanzig", 22),
    ("einundzwanzig", 21),
    ("zwanzig", 20),
    ("neunzehn", 19),
    ("achtzehn", 18),
    ("siebzehn", 17),
    ("sechzehn", 16),
    ("fünfzehn", 15),
    ("vierzehn", 14),
    ("dreizehn", 13),
    ("zwölf", 12),
    ("elf", 11),
    ("zehn", 10),
    ("neun", 9),
    ("acht", 8),
    ("sieben", 7),
    ("sechs", 6),
    ("fünf", 5),
    ("vier", 4),
    ("drei", 3),
    ("zwei", 2),
    ("beide", 2),
    ("einer", 1),
    ("eine", 1),
    ("einem", 1),
    ("ein", 1),
];
/// Ganze Zahl am Wortanfang und der Rest: „dreigeschossig“ ergibt 3 und
/// „geschossig“.
fn mit_zahl(w: &str) -> Option<(usize, &str)> {
    let ziffern = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if ziffern > 0 {
        return w[..ziffern].parse().ok().map(|n| (n, &w[ziffern..]));
    }
    ZAHLWORTE.iter().find_map(|(t, n)| w.strip_prefix(t).map(|rest| (*n, rest)))
}
fn ganz(w: &str) -> Option<usize> {
    mit_zahl(w).filter(|(_, rest)| rest.is_empty()).map(|(n, _)| n)
}
fn dezimal(w: &str) -> Option<f64> {
    if !w.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // „1.200“ hat einen Tausenderpunkt, „82,5“ ein Komma.
    let teile: Vec<&str> = w.split('.').collect();
    let punkt_ok = teile.len() == 1 || teile[1..].iter().all(|t| t.split(',').next().is_some_and(|t| t.len() == 3));
    punkt_ok.then(|| w.replace('.', "").replace(',', ".").parse().ok()).flatten()
}

const WOHNUNG: [&str; 9] =
    ["wohnung", "wohnungen", "wohneinheit", "wohneinheiten", "we", "whg", "parteien", "einheiten", "mietwohnungen"];
const GESCHOSS: [&str; 10] = [
    "geschoss", "geschosse", "geschossen", "vollgeschosse", "vollgeschossen", "stockwerke", "stockwerken", "etagen",
    "etage", "wohngeschosse",
];
const NICHT: [&str; 7] = ["ohne", "kein", "keine", "keinen", "keiner", "keinem", "nicht"];

struct Leser<'a> {
    text: &'a str,
    w: Vec<Wort>,
    out: Lesung,
}
impl Leser<'_> {
    fn stelle(&self, von: usize, bis: usize) -> String {
        self.text[self.w[von].von..self.w[bis].bis].split_whitespace().collect::<Vec<_>>().join(" ")
    }
    fn merke(&mut self, f: Feld, von: usize, bis: usize) {
        let t = self.stelle(von, bis);
        self.out.stellen.insert(f, t);
    }
    /// Zwischen den Wörtern liegt kein Satzende.
    fn ein_satz(&self, von: usize, bis: usize) -> bool {
        !self.w[von..bis].iter().any(|w| w.ende)
    }
    fn verneint(&self, i: usize) -> Option<usize> {
        (i.saturating_sub(2)..i).rev().find(|&j| NICHT.contains(&self.w[j].klein.as_str()) && self.ein_satz(j, i))
    }
    fn finde(&self, passt: impl Fn(&str) -> bool) -> Option<usize> {
        self.w.iter().position(|w| passt(&w.klein))
    }
    /// Zahl vor Wort `i`, höchstens `weit` Wörter davor. Zahlen, die zu
    /// Zimmern oder Quadratmetern gehören, zählen nicht.
    fn zahl_davor(&self, i: usize, weit: usize) -> Option<(usize, usize)> {
        let mut j = i;
        while j > 0 && i - j < weit {
            j -= 1;
            if self.w[j].ende {
                return None;
            }
            let t = self.w[j].klein.as_str();
            if t.starts_with("zimmer") || t == "m²" || t == "qm" || t == "m2" {
                j = j.saturating_sub(1);
                continue;
            }
            if let Some(n) = ganz(t) {
                return Some((n, j));
            }
        }
        None
    }

    fn zimmer(&mut self) {
        let mut alle: Vec<(usize, usize, usize)> = Vec::new();
        for i in 0..self.w.len() {
            let t = self.w[i].klein.as_str();
            if t.starts_with("zimmer") && i > 0 {
                if let Some(n) = ganz(&self.w[i - 1].klein) {
                    alle.push((n, i - 1, i));
                }
            } else if let Some((n, _)) = mit_zahl(t).filter(|(_, rest)| rest.starts_with("zimmer")) {
                alle.push((n, i, i));
            }
        }
        let Some(&(n, von, bis)) = alle.first() else { return };
        self.out.angaben.zimmer = Some(n);
        self.merke(Feld::Zimmer, von, bis);
        if alle.iter().any(|a| a.0 != n) {
            self.out.offen.push(format!(
                "Verschiedene Wohnungsgrößen: Der Entwurf rechnet vorerst für alle Wohnungen mit {n} Zimmern."
            ));
        }
    }

    fn wohnungen(&mut self) {
        // „Sechsfamilienhaus“ oder „6-Familienhaus“.
        for i in 0..self.w.len() {
            let t = self.w[i].klein.clone();
            let treffer = if t.starts_with("familienh") && i > 0 {
                ganz(&self.w[i - 1].klein).map(|n| (n, i - 1))
            } else {
                mit_zahl(&t).filter(|(_, rest)| rest.starts_with("familienh")).map(|(n, _)| (n, i))
            };
            if let Some((n, von)) = treffer {
                self.out.angaben.wohnungen = Some(n);
                self.merke(Feld::Wohnungen, von, i);
                return;
            }
        }
        // Zahl, von, bis, mit Zimmerzahl, je Geschoss.
        let mut alle: Vec<(usize, usize, usize, bool, bool)> = Vec::new();
        for i in 0..self.w.len() {
            let t = self.w[i].klein.as_str();
            let zimmer = t.starts_with("zimmerwohnung")
                || mit_zahl(t).is_some_and(|(_, r)| r.starts_with("zimmerwohnung"))
                || i > 0 && self.w[i - 1].klein.starts_with("zimmer");
            if !(WOHNUNG.contains(&t) || zimmer && t.contains("wohnung")) {
                continue;
            }
            // Bei „vier 3-Zimmerwohnungen“ gehört die 3 zu den Zimmern.
            let ab = if t.starts_with("zimmerwohnung") { i.saturating_sub(1) } else { i };
            let Some((n, von)) = self.zahl_davor(ab, 4) else { continue };
            let teil = self.w[von.saturating_sub(1)..(i + 3).min(self.w.len())]
                .iter()
                .any(|w| ["davon", "darunter", "hiervon"].contains(&w.klein.as_str()));
            if teil && !alle.is_empty() {
                continue;
            }
            let je = i + 2 < self.w.len()
                && ["je", "pro"].contains(&self.w[i + 1].klein.as_str())
                && GESCHOSS.contains(&self.w[i + 2].klein.as_str());
            alle.push((n, von, if je { i + 2 } else { i }, zimmer, je));
        }
        // Eine Gesamtzahl geht der Aufzählung nach Wohnungsgrößen vor.
        if let Some(&(n, von, bis, ..)) = alle.iter().find(|a| !a.3 && !a.4) {
            self.out.angaben.wohnungen = Some(n);
            self.merke(Feld::Wohnungen, von, bis);
        } else if let (Some(&(n, von, bis, ..)), Some(g)) = (alle.iter().find(|a| a.4), self.out.angaben.geschosse) {
            self.out.angaben.wohnungen = Some(n * g);
            self.merke(Feld::Wohnungen, von, bis);
        } else if let (Some(a), Some(z)) = (alle.iter().find(|a| !a.4), alle.iter().rfind(|a| !a.4)) {
            self.out.angaben.wohnungen = Some(alle.iter().filter(|a| !a.4).map(|a| a.0).sum());
            self.merke(Feld::Wohnungen, a.1, z.2);
        }
    }

    fn barrierefrei(&mut self) {
        let Some(i) = self.finde(|t| {
            ["barrierefrei", "barrierearm", "rollstuhl", "behindertengerecht", "altersgerecht"].iter().any(|s| t.starts_with(s))
        }) else {
            return;
        };
        if let Some(j) = self.verneint(i) {
            self.out.angaben.barrierefrei = Some(0);
            self.merke(Feld::Barrierefrei, j, i);
            return;
        }
        let ab = (0..i).rev().find(|&j| self.w[j].ende).map_or(0, |j| j + 1).max(i.saturating_sub(4));
        if let Some(j) = (ab..i).find(|&j| ["alle", "sämtliche", "jede"].contains(&self.w[j].klein.as_str())) {
            self.out.angaben.barrierefrei = self.out.angaben.wohnungen;
            self.merke(Feld::Barrierefrei, j, i);
        } else if let Some((n, j)) = self.zahl_davor(i, 3) {
            // „ein barrierefreies Mehrfamilienhaus“ meint das ganze Haus.
            let haus = self.w.get(i + 1).is_some_and(|w| w.klein.contains("haus") || w.klein.contains("gebäude"));
            self.out.angaben.barrierefrei = if haus { self.out.angaben.wohnungen } else { Some(n) };
            self.merke(Feld::Barrierefrei, j, i);
        } else {
            self.out.angaben.barrierefrei = self.out.angaben.wohnungen;
            self.merke(Feld::Barrierefrei, i, i);
        }
    }

    fn geschosse(&mut self) {
        for i in 0..self.w.len() {
            let t = self.w[i].klein.as_str();
            let endung = |r: &str| r.starts_with("geschossig") || r.starts_with("stöckig");
            let treffer = if GESCHOSS.contains(&t) || endung(t) {
                // „auf jedem Geschoss“ und „je Geschoss“ nennen keine Zahl.
                if i > 0 { ganz(&self.w[i - 1].klein).map(|n| (n, i - 1)) } else { None }
            } else {
                mit_zahl(t).filter(|(_, r)| endung(r)).map(|(n, _)| (n, i))
            };
            if let Some((n, von)) = treffer {
                self.out.angaben.geschosse = Some(n);
                self.merke(Feld::Geschosse, von, i);
                return;
            }
        }
    }

    fn flaeche(&mut self) {
        for i in 1..self.w.len() {
            let t = self.w[i].klein.as_str();
            if !(["m²", "qm", "m2", "quadratmeter", "quadratmetern"].contains(&t)) {
                // „m²“ kann als „m“ und „²“ getrennt sein.
                continue;
            }
            let Some(v) = dezimal(&self.w[i - 1].klein) else { continue };
            let nahe = |von: usize, bis: usize, was: &[&str]| {
                self.w[von.min(self.w.len())..bis.min(self.w.len())].iter().any(|w| was.iter().any(|s| w.klein.starts_with(s)))
            };
            if nahe(i.saturating_sub(5), i, &["grundstück"]) || nahe(i + 1, i + 3, &["grundstück", "großes"]) {
                self.out.offen.push(format!(
                    "„{}“: Grundstücksgrenzen und Abstände prüft der Entwurf nicht.",
                    self.stelle(i - 1, i)
                ));
                continue;
            }
            let n = self.out.angaben.wohnungen.unwrap_or(1).max(1);
            let je = nahe(i.saturating_sub(4), i, &["je", "pro", "à"]) || nahe(i + 1, i + 3, &["je", "pro"]);
            let gesamt = !je && (nahe(i.saturating_sub(5), i, &["insgesamt", "gesamt", "zusammen"]) || v > *super::FLAECHE.end());
            self.out.angaben.wohnflaeche = Some(if gesamt { (v / n as f64 * 10.).round() / 10. } else { v });
            self.merke(Feld::Wohnflaeche, i - 1, i);
            return;
        }
    }

    /// Ja oder Nein zu einem Stichwort.
    fn stichwort(&mut self, f: Feld, passt: impl Fn(&str) -> bool) -> Option<bool> {
        let i = self.finde(passt)?;
        let nein = self.verneint(i);
        self.merke(f, nein.unwrap_or(i), i);
        Some(nein.is_none())
    }

    fn uebrige(&mut self) {
        let hang = self.stichwort(Feld::Gelaende, |t| {
            t.starts_with("hang") && !t.starts_with("hangar") || t.starts_with("steil") && !t.contains("dach")
        });
        self.out.angaben.gelaende = match hang {
            Some(true) => Some(Gelaende::Hang),
            Some(false) => Some(Gelaende::Eben),
            None => self
                .stichwort(Feld::Gelaende, |t| ["ebenes", "ebenem", "ebenen", "ebene", "flaches", "flachem"].contains(&t))
                .map(|_| Gelaende::Eben),
        };
        let holz = |t: &str| {
            t.contains("holz") && !["fenster", "fassade", "boden", "balkon", "terrasse", "decke"].iter().any(|s| t.contains(s))
        };
        for (art, passt) in [
            (Bauweise::Holz, &holz as &dyn Fn(&str) -> bool),
            (Bauweise::Mauerwerk, &|t: &str| t.contains("ziegel") && !t.contains("dach") || t.contains("mauerwerk") || t.starts_with("massiv")),
            (Bauweise::Stahlbeton, &|t: &str| t.contains("beton")),
        ] {
            let Some(i) = self.finde(passt) else { continue };
            if self.verneint(i).is_none() {
                self.out.angaben.bauweise = Some(art);
                self.merke(Feld::Bauweise, i, i);
                break;
            }
        }
        for (form, wort) in [
            (Dachform::Sattel, "satteldach"),
            (Dachform::Walm, "walmdach"),
            (Dachform::Pult, "pultdach"),
            (Dachform::Flach, "flachdach"),
        ] {
            let Some(i) = self.finde(|t| t.starts_with(wort)) else { continue };
            if self.verneint(i).is_none() {
                self.out.angaben.dach = Some(form);
                self.merke(Feld::Dach, i, i);
                break;
            }
        }
        self.out.angaben.keller =
            self.stichwort(Feld::Keller, |t| t.contains("keller") || t.starts_with("untergeschoss"));
        self.out.angaben.aufzug =
            self.stichwort(Feld::Aufzug, |t| t.contains("aufzug") || t == "lift" || t.contains("fahrstuhl"));
        self.out.angaben.balkone =
            self.stichwort(Feld::Balkone, |t| t.contains("balkon") || t.starts_with("loggi") || t == "terrassen" || t == "terrasse");
    }

    /// Genannt, aber nicht umgesetzt. Das steht vor dem Entwurf in der Liste.
    fn nicht_umgesetzt(&mut self) {
        const STICHWORTE: [(&[&str], &str); 9] = [
            (&["garage", "stellplatz", "stellplätze", "carport", "parkplätze", "tiefgarage"], "Stellplätze und Garagen"),
            (&["gewerbe", "laden", "büro", "praxis", "café", "restaurant"], "Gewerbliche Flächen im Haus"),
            (&["penthouse", "maisonette", "staffelgeschoss", "dachgeschoss"], "Besondere Wohnungen im Dach"),
            (&["dachterrasse", "dachgarten", "innenhof", "atrium", "wintergarten"], "Dachterrasse, Innenhof und Wintergarten"),
            (&["passivhaus", "klimahaus", "kfw", "niedrigenergie", "plusenergie"], "Der Energiestandard. Die laufende Energierechnung zeigt den Stand"),
            (&["photovoltaik", "solar", "pv"], "Die Solaranlage"),
            (&["umbau", "sanierung", "aufstockung", "anbau", "bestand"], "Bauen im Bestand"),
            (&["krüppelwalmdach", "mansarddach", "zeltdach", "tonnendach", "sheddach"], "Diese Dachform"),
            (&["nach norden", "nach osten", "nach westen"], "Eine andere Ausrichtung. Wohnräume liegen im Süden"),
        ];
        let klein = self.text.to_lowercase();
        for (worte, was) in STICHWORTE {
            let da = worte.iter().any(|s| {
                if s.contains(' ') { klein.contains(s) } else { self.w.iter().any(|w| w.klein.starts_with(s)) }
            });
            if da {
                self.out.offen.push(format!("{was}: im Entwurf nicht berücksichtigt."));
            }
        }
    }
}

pub(super) fn lesen(text: &str) -> R<Lesung> {
    let mut l = Leser {
        text,
        w: worte(text),
        out: Lesung { angaben: Angaben::default(), stellen: BTreeMap::new(), offen: Vec::new() },
    };
    l.geschosse();
    l.zimmer();
    l.wohnungen();
    l.barrierefrei();
    l.flaeche();
    l.uebrige();
    l.nicht_umgesetzt();
    let wohnhaus = l.out.angaben.wohnungen.is_some_and(|n| n > 1)
        || l.w.iter().any(|w| {
            ["mehrfamilien", "wohnhaus", "wohngebäude", "wohnanlage", "wohnung", "wohnblock", "mietshaus"]
                .iter()
                .any(|s| w.klein.starts_with(s))
        });
    if !wohnhaus {
        return Err(format!("In der Beschreibung steht kein Mehrfamilienhaus. {NUR_MFH}"));
    }
    Ok(l.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(text: &str) -> Angaben {
        lesen(text).map(|l| l.angaben).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    #[test]
    fn auftragssatz_wird_vollstaendig_gelesen() {
        let l = lesen("Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau").unwrap();
        assert_eq!(
            l.angaben,
            Angaben {
                wohnungen: Some(6),
                barrierefrei: Some(2),
                gelaende: Some(Gelaende::Hang),
                bauweise: Some(Bauweise::Holz),
                ..Default::default()
            }
        );
        assert_eq!(l.stellen[&Feld::Wohnungen], "sechs Wohnungen");
        assert_eq!(l.stellen[&Feld::Barrierefrei], "zwei davon barrierefrei");
        assert_eq!(l.stellen[&Feld::Gelaende], "Hanglage");
        assert!(l.offen.is_empty());
    }

    #[test]
    fn zahlen_und_verneinungen() {
        let x = a("Dreigeschossiges Sechsfamilienhaus ohne Keller, kein Aufzug, 3-Zimmer-Wohnungen mit je 82,5 m², Ziegel, Flachdach");
        assert_eq!((x.wohnungen, x.geschosse, x.zimmer, x.wohnflaeche), (Some(6), Some(3), Some(3), Some(82.5)));
        assert_eq!((x.keller, x.aufzug), (Some(false), Some(false)));
        assert_eq!((x.bauweise, x.dach), (Some(Bauweise::Mauerwerk), Some(Dachform::Flach)));

        let x = a("Wohnhaus: vier 3-Zimmer-Wohnungen und zwei 2-Zimmer-Wohnungen, insgesamt 450 m²");
        assert_eq!((x.wohnungen, x.zimmer, x.wohnflaeche), (Some(6), Some(3), Some(75.)));

        let x = a("8 Wohnungen, alle barrierefrei, mit Lift auf 4 Etagen, ebenes Grundstück, Balkone");
        assert_eq!((x.wohnungen, x.barrierefrei, x.geschosse), (Some(8), Some(8), Some(4)));
        assert_eq!((x.aufzug, x.gelaende, x.balkone), (Some(true), Some(Gelaende::Eben), Some(true)));

        let x = a("Mehrfamilienhaus mit drei Geschossen und zwei Wohnungen je Geschoss, nicht barrierefrei");
        assert_eq!((x.wohnungen, x.geschosse, x.barrierefrei), (Some(6), Some(3), Some(0)));

        let x = a("Haus mit 10 Wohnungen. Zwei Wohnungen davon rollstuhlgerecht. Holzfenster, Mauerwerk.");
        assert_eq!((x.wohnungen, x.barrierefrei, x.bauweise), (Some(10), Some(2), Some(Bauweise::Mauerwerk)));
    }

    #[test]
    fn was_nicht_geht_wird_genannt() {
        let l = lesen("Mehrfamilienhaus mit fünf Wohnungen, Tiefgarage und Laden im Erdgeschoss, Grundstück 900 m²").unwrap();
        assert_eq!(l.angaben.wohnungen, Some(5));
        assert_eq!(l.angaben.wohnflaeche, None);
        assert_eq!(l.offen.len(), 3, "{:?}", l.offen);
        for text in ["Hotel mit 40 Betten", "Ein Bürogebäude in Holz", "Blumenwiese"] {
            assert!(lesen(text).is_err(), "{text}");
        }
    }
}
