//! Differenz zweier Rechenstände. Verglichen werden nur Ergebnisse, die zum
//! jeweiligen Modellstand gehören. Fehlt links oder rechts etwas, nennt der
//! Vergleich den Grund und keine Zahl.
use super::zahl;
use crate::mitrechnung::{Fach, Guete, Kennwert, Meldung, Stand};
use std::collections::BTreeMap;

pub(crate) const FAECHER: [Fach; 4] = [Fach::Kosten, Fach::Tragwerk, Fach::Energie, Fach::Raumluft];

pub(crate) fn fachname(f: Fach) -> &'static str {
    match f {
        Fach::Kosten => "Kosten",
        Fach::Tragwerk => "Statik",
        Fach::Energie => "Energie",
        Fach::Raumluft => "Raumluft",
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Eintrag {
    revision: [u64; 2],
    ergebnis: Result<Stand, String>,
}

/// Ergebnisse aller Fächer zu einem Modellstand. Jedes Fach behält die
/// Revision, für die es gerechnet hat.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gesamtstand {
    pub revision: [u64; 2],
    faecher: BTreeMap<Fach, Eintrag>,
}

/// Was von einem Fach vorliegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lage<'a> {
    /// Noch kein Ergebnis zu diesem Modellstand.
    Ausstehend,
    /// Das Ergebnis gehört zu einem anderen Modellstand.
    Veraltet(&'a Stand),
    Fehler(&'a str),
    /// Gerechnet, aber ohne Wert, weil Angaben fehlen.
    Offen(&'a Stand),
    Da(&'a Stand),
}

impl Gesamtstand {
    pub fn neu(revision: [u64; 2]) -> Self {
        Self { revision, faecher: BTreeMap::new() }
    }
    pub fn eintragen(&mut self, fach: Fach, revision: [u64; 2], ergebnis: Result<Stand, String>) {
        self.faecher.insert(fach, Eintrag { revision, ergebnis });
    }
    pub fn lage(&self, fach: Fach) -> Lage<'_> {
        let Some(e) = self.faecher.get(&fach) else {
            return Lage::Ausstehend;
        };
        match &e.ergebnis {
            Ok(s) if e.revision != self.revision => Lage::Veraltet(s),
            Err(_) if e.revision != self.revision => Lage::Ausstehend,
            Err(t) => Lage::Fehler(t),
            Ok(s) if s.werte.iter().any(|w| !w.wert.is_finite()) => {
                Lage::Fehler("Das Ergebnis enthält keinen gültigen Zahlenwert.")
            }
            Ok(s) if s.guete == Guete::Offen || s.werte.is_empty() => Lage::Offen(s),
            Ok(s) => Lage::Da(s),
        }
    }
    /// Alle genannten Fächer haben zu diesem Modellstand geantwortet.
    pub fn vollzaehlig(&self, faecher: &[Fach]) -> bool {
        faecher
            .iter()
            .all(|f| self.faecher.get(f).is_some_and(|e| e.revision == self.revision))
    }
    /// Fächer mit einer Antwort, auch wenn sie ein Fehler ist.
    pub fn anzahl(&self) -> usize {
        self.faecher.len()
    }
    /// Gleiche Ergebnisse, unabhängig von der Nummer des Modellstands.
    pub fn gleich(&self, o: &Self) -> bool {
        FAECHER.iter().all(|f| self.lage(*f) == o.lage(*f))
    }
    /// Meldungen aller Fächer mit gültigem Ergebnis.
    pub fn meldungen(&self) -> impl Iterator<Item = (Fach, &Meldung)> {
        FAECHER.into_iter().flat_map(|f| {
            let m = match self.lage(f) {
                Lage::Da(s) | Lage::Offen(s) => s.meldungen.as_slice(),
                _ => &[],
            };
            m.iter().map(move |m| (f, m))
        })
    }
}

/// Wohin sich ein Wert bewegen soll. Unbekannte Werte bleiben ohne Urteil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ziel {
    Weniger,
    Mehr,
    /// Erst oberhalb der Grenze zählt der Wert als schlechter.
    Hoechstens(f64),
}
pub(crate) fn ziel(fach: Fach, name: &str, einheit: &str) -> Option<Ziel> {
    let name = name.to_lowercase();
    let nennt = |t: &[&str]| t.iter().any(|t| name.contains(t));
    match fach {
        Fach::Kosten => zahl::euro(einheit).then_some(Ziel::Weniger),
        Fach::Tragwerk => (einheit == "%").then_some(Ziel::Hoechstens(100.)),
        // Einzelne Räume stehen ohne Urteil da, es zählt das ganze Gebäude.
        Fach::Energie if nennt(&[" im raum „"]) => None,
        Fach::Energie => nennt(&["heizlast", "bedarf", "verlust", "kühllast", "verbrauch"]).then_some(Ziel::Weniger),
        Fach::Raumluft if nennt(&["co2", "co₂", "überhitzung", "übertemperatur", "feuchte über"]) => Some(Ziel::Weniger),
        Fach::Raumluft if nennt(&["tageslicht"]) => Some(Ziel::Mehr),
        Fach::Raumluft => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Urteil {
    Besser,
    Schlechter,
    /// Unverändert oder ohne festes Ziel.
    Neutral,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wertvergleich {
    pub name: String,
    pub einheit: String,
    pub vorher: Option<f64>,
    pub nachher: Option<f64>,
    /// Nur vorhanden, wenn beide Seiten vergleichbar sind.
    pub delta: Option<f64>,
}
impl Wertvergleich {
    /// In der angezeigten Genauigkeit gibt es einen Unterschied.
    pub fn geaendert(&self) -> bool {
        match (self.vorher, self.nachher, self.delta) {
            (Some(a), Some(b), Some(_)) if self.einheit == "%" => {
                zahl::betrag(a, "%") != zahl::betrag(b, "%")
            }
            (_, _, Some(d)) => !zahl::null(d, &self.einheit),
            _ => false,
        }
    }
    pub fn urteil(&self, fach: Fach) -> Urteil {
        let (Some(a), Some(b), true) = (self.vorher, self.nachher, self.geaendert()) else {
            return Urteil::Neutral;
        };
        let besser = |ja: bool| if ja { Urteil::Besser } else { Urteil::Schlechter };
        match ziel(fach, &self.name, &self.einheit) {
            None => Urteil::Neutral,
            Some(Ziel::Weniger) => besser(b < a),
            Some(Ziel::Mehr) => besser(b > a),
            Some(Ziel::Hoechstens(g)) if a <= g && b <= g => Urteil::Neutral,
            Some(Ziel::Hoechstens(_)) => besser(b < a),
        }
    }
}

/// Warum es zu einem Fach keine Differenz gibt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Grund {
    Preisbasis,
    /// Welche Seite noch rechnet: vorher, nachher.
    Ausstehend([bool; 2]),
    Veraltet([bool; 2]),
    Fehler([Option<String>; 2]),
    /// Fehlende Angaben je Seite. Auf einer Seite fehlt mehr als auf der anderen.
    Luecke([Vec<String>; 2]),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fachvergleich {
    pub fach: Fach,
    pub werte: Vec<Wertvergleich>,
    pub grund: Option<Grund>,
    /// Fehlt auf beiden Seiten gleich. Die Differenz gilt ohne diese Posten.
    pub gemeinsam_offen: Vec<String>,
    /// Mindestens eine Seite beruht auf Startannahmen.
    pub ueberschlag: bool,
    /// Eine Seite ist überschlagen, die andere aus Projektangaben gerechnet.
    pub grundlage_verschieden: bool,
    pub neu: Vec<Meldung>,
    pub geloest: Vec<Meldung>,
}
impl Fachvergleich {
    fn neu(a: &Gesamtstand, b: &Gesamtstand, fach: Fach) -> Self {
        let mut v = Self {
            fach,
            werte: Vec::new(),
            grund: None,
            gemeinsam_offen: Vec::new(),
            ueberschlag: false,
            grundlage_verschieden: false,
            neu: Vec::new(),
            geloest: Vec::new(),
        };
        let (x, y) = (a.lage(fach), b.lage(fach));
        let beide = |f: fn(&Lage) -> bool| [f(&x), f(&y)];
        let aus = |l: &Lage| matches!(l, Lage::Ausstehend);
        let alt = |l: &Lage| matches!(l, Lage::Veraltet(_));
        let fehler = |l: &Lage| match l {
            Lage::Fehler(t) => Some((*t).to_owned()),
            _ => None,
        };
        let f = [fehler(&x), fehler(&y)];
        v.grund = if f.iter().any(Option::is_some) {
            Some(Grund::Fehler(f))
        } else if beide(alt).contains(&true) {
            Some(Grund::Veraltet(beide(alt)))
        } else if beide(aus).contains(&true) {
            Some(Grund::Ausstehend(beide(aus)))
        } else {
            None
        };
        // Zahlen einer gültigen Seite bleiben sichtbar, nur ohne Differenz.
        fn stand<'a>(l: &Lage<'a>) -> Option<&'a Stand> {
            match l {
                Lage::Da(s) | Lage::Offen(s) => Some(*s),
                _ => None,
            }
        }
        let (s, t) = (stand(&x), stand(&y));
        if let (Some(s), Some(t)) = (s, t) {
            let gleich = s.offen.iter().all(|o| t.offen.contains(o)) && t.offen.iter().all(|o| s.offen.contains(o));
            let ohne_wert = |l: &Lage| matches!(l, Lage::Offen(_));
            if gleich && !ohne_wert(&x) && !ohne_wert(&y) {
                v.gemeinsam_offen = t.offen.clone();
            } else {
                v.grund = Some(Grund::Luecke([s.offen.clone(), t.offen.clone()]));
            }
            // Ein anderer Anteil bepreister Bauteile verändert die Basis der
            // Gebäudesumme. Die beiden Beträge bleiben lesbar, ohne Mehrpreis.
            if fach==Fach::Kosten && v.grund.is_none() {
                let anteil=|stand:&Stand|stand.werte.iter().find(|k|k.name==crate::mitrechnung::kosten::OFFENER_ANTEIL && k.einheit=="%").map(|k|k.wert);
                let phasen=|stand:&Stand|stand.werte.iter().any(|k|k.name==crate::mitrechnung::kosten::PHASEN_OFFEN && k.wert>0.);
                if anteil(s)!=anteil(t) || phasen(s) || phasen(t) || s.annahmen!=t.annahmen || s.guete!=t.guete{
                    v.grund=Some(Grund::Preisbasis);
                }
            }
            v.ueberschlag = [s, t].iter().any(|s| s.guete == Guete::Ueberschlag);
            v.grundlage_verschieden = s.guete != t.guete && v.grund.is_none();
            let fehlt = |m: &Meldung, l: &[Meldung]| !l.iter().any(|n| n.text == m.text && n.ort == m.ort);
            v.neu = t.meldungen.iter().filter(|m| fehlt(m, &s.meldungen)).cloned().collect();
            v.geloest = s.meldungen.iter().filter(|m| fehlt(m, &t.meldungen)).cloned().collect();
        }
        let werte = |s: Option<&Stand>| s.filter(|s| s.guete != Guete::Offen).map(|s| s.werte.clone()).unwrap_or_default();
        let (links, rechts): (Vec<Kennwert>, Vec<Kennwert>) = (werte(s), werte(t));
        let finde = |l: &[Kennwert], k: &Kennwert| {
            l.iter().find(|n| n.name == k.name && n.einheit == k.einheit).map(|n| n.wert)
        };
        for k in rechts.iter().chain(links.iter().filter(|k| finde(&rechts, k).is_none())) {
            let (vorher, nachher) = (finde(&links, k), finde(&rechts, k));
            v.werte.push(Wertvergleich {
                name: k.name.clone(),
                einheit: k.einheit.clone(),
                vorher,
                nachher,
                delta: vorher.zip(nachher).filter(|_| v.grund.is_none()).map(|(a, b)| b - a),
            });
        }
        v
    }
    /// Hinweise, die wirklich dazukommen. Nennt eine Meldung zum selben Bauteil
    /// nur eine neue Zahl, zählt sie nicht als neu.
    pub fn dazu(&self) -> Vec<&Meldung> {
        ohne(&self.neu, &self.geloest)
    }
    /// Hinweise, die wirklich wegfallen.
    pub fn erledigt(&self) -> Vec<&Meldung> {
        ohne(&self.geloest, &self.neu)
    }
    /// Der Wert für den kurzen Satz. In der Statik ist das der höchste
    /// geänderte Ausnutzungsgrad, sonst der Hauptwert des Fachs.
    pub fn hauptwert(&self) -> Option<&Wertvergleich> {
        if self.fach == Fach::Tragwerk {
            let hoch = self
                .werte
                .iter()
                .filter(|w| w.einheit == "%" && w.geaendert())
                .max_by(|a, b| a.nachher.unwrap_or(0.).total_cmp(&b.nachher.unwrap_or(0.)));
            if hoch.is_some() {
                return hoch;
            }
        }
        self.werte.first()
    }
    /// Erklärt eine fehlende Differenz. `seiten` sind die Namen beider Stände.
    pub fn grundtext(&self, seiten: [&str; 2]) -> Option<String> {
        let wer = |b: &[bool; 2]| {
            let n: Vec<_> = seiten.iter().zip(b).filter(|(_, b)| **b).map(|(s, _)| *s).collect();
            n.join(" und ")
        };
        Some(match self.grund.as_ref()? {
            Grund::Preisbasis => "Kein vergleichbarer Gesamtbetrag. Preisabdeckung, Annahmen und offene Bauphasen prüfen.".into(),
            Grund::Ausstehend(b) => format!("Wird noch gerechnet: {}", wer(b)),
            Grund::Veraltet(b) => format!("Veraltet, gehört zu einem anderen Modellstand: {}", wer(b)),
            Grund::Fehler(f) => {
                let t: Vec<_> = seiten
                    .iter()
                    .zip(f)
                    .filter_map(|(s, f)| f.as_ref().map(|f| format!("{s}: {f}")))
                    .collect();
                format!("Nicht gerechnet. {}", t.join(" "))
            }
            Grund::Luecke([a, b]) => {
                let nur = |x: &[String], y: &[String]| -> Vec<String> {
                    x.iter().filter(|o| !y.contains(o)).cloned().collect()
                };
                let mut t = Vec::new();
                for (s, l) in [(seiten[0], nur(a, b)), (seiten[1], nur(b, a))] {
                    if !l.is_empty() {
                        t.push(format!("Unvollständig bei „{s}“: {}", l.join(", ")));
                    }
                }
                if t.is_empty() {
                    let l = nur(b, &[]);
                    t.push(if l.is_empty() {
                        "Es fehlen noch Angaben.".into()
                    } else {
                        format!("Es fehlen noch Angaben: {}", l.join(", "))
                    });
                }
                t.join(". ")
            }
        })
    }
}

fn ohne<'a>(a: &'a [Meldung], b: &[Meldung]) -> Vec<&'a Meldung> {
    a.iter().filter(|m| !b.iter().any(|n| n.ort == m.ort && n.stufe >= m.stufe)).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vergleich {
    pub faecher: Vec<Fachvergleich>,
}
impl Vergleich {
    pub fn neu(a: &Gesamtstand, b: &Gesamtstand) -> Self {
        Self { faecher: FAECHER.iter().map(|f| Fachvergleich::neu(a, b, *f)).collect() }
    }
    pub fn fach(&self, f: Fach) -> &Fachvergleich {
        self.faecher.iter().find(|v| v.fach == f).expect("Der Vergleich enthält jedes Fach")
    }
    /// Kurze Teile für den Satz, etwa „+640 €“ und „+45 W Heizlast“.
    pub fn teile(&self) -> Vec<String> {
        self.faecher
            .iter()
            .filter_map(|f| f.hauptwert().filter(|w| w.geaendert()).map(|w| zahl::teil(f.fach, w)))
            .collect()
    }
    fn mit_urteil(&self, u: Urteil) -> Vec<String> {
        self.faecher
            .iter()
            .filter_map(|f| {
                let w = f.werte.iter().find(|w| w.urteil(f.fach) == u)?;
                Some(format!("{} ({})", fachname(f.fach), zahl::teil(f.fach, w)))
            })
            .collect()
    }
    /// Verbessert sich ein Fach und verschlechtert sich ein anderes, wird das
    /// genannt. Eine Gesamtnote gibt es nicht.
    pub fn zielkonflikt(&self) -> Option<String> {
        let (gut, schlecht) = (self.mit_urteil(Urteil::Besser), self.mit_urteil(Urteil::Schlechter));
        (!gut.is_empty() && !schlecht.is_empty()).then(|| {
            format!("Zielkonflikt. Besser: {}. Dafür schlechter: {}.", gut.join(", "), schlecht.join(", "))
        })
    }
}
