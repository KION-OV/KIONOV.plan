//! LIVE-01 · Zahlen und Sätze der Kennzahlenleiste, ohne Oberfläche.
use super::{
    dienst::{Dienst, Lage, Vorher},
    Fach, Guete, Kennwert, Meldung, Stand, Stufe,
};

pub(super) const FAECHER: [Fach; 4] = [Fach::Kosten, Fach::Tragwerk, Fach::Energie, Fach::Raumluft];

pub(super) fn fachname(f: Fach) -> &'static str {
    match f {
        Fach::Kosten => "Baukosten",
        Fach::Tragwerk => "Tragwerk",
        Fach::Energie => "Energie",
        Fach::Raumluft => "Raumluft",
    }
}
/// Eine Frage je Fach, damit der Wert ohne Fachwissen einzuordnen ist.
pub(super) fn frage(f: Fach) -> &'static str {
    match f {
        Fach::Kosten => "Was kostet das Gebäude?",
        Fach::Tragwerk => "Tragen Wände und Decken die Lasten?",
        Fach::Energie => "Wie viel Wärme braucht das Gebäude?",
        Fach::Raumluft => "Bekommen die Räume genug frische Luft?",
    }
}

fn geld(einheit: &str) -> bool {
    matches!(einheit, "EUR" | "€")
}
/// Tausenderpunkte und Dezimalkomma, etwa 412.000 oder 6,2.
pub(super) fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{:.stellen$}", v.abs());
    let (ganz, rest) = t.split_once('.').unwrap_or((&t, ""));
    let mut s = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i) % 3 == 0 {
            s.push('.');
        }
        s.push(c);
    }
    if !rest.is_empty() {
        s.push(',');
        s.push_str(rest);
    }
    if v < 0. && hat_wert(&s) {
        s.insert(0, '−');
    }
    s
}
fn hat_wert(t: &str) -> bool {
    t.chars().any(|c| ('1'..='9').contains(&c))
}
fn stellen(v: f64, einheit: &str) -> usize {
    match v.abs() {
        _ if geld(einheit) => 0,
        v if v >= 100. => 0,
        v if v >= 1. || v == 0. => 1,
        _ => 2,
    }
}
fn mit_einheit(t: String, einheit: &str) -> String {
    match einheit {
        "" => t,
        e if geld(e) => format!("{t} €"),
        e => format!("{t} {e}"),
    }
}
/// Voller Wert für die Einzelheiten.
pub(super) fn wert(k: &Kennwert) -> String {
    mit_einheit(zahl(k.wert, stellen(k.wert, &k.einheit)), &k.einheit)
}
/// Überschläge stehen in der Leiste auf 100 € gerundet. Mehr Stellen würden
/// eine Genauigkeit vortäuschen, die es nicht gibt.
fn gerundet(k: &Kennwert, guete: Guete) -> Kennwert {
    let mut k = k.clone();
    if geld(&k.einheit) && guete == Guete::Ueberschlag && k.wert.abs() >= 10_000. {
        k.wert = (k.wert / 100.).round() * 100.;
    }
    k
}
/// Der Wert, der in der Leiste steht. Der Wärmeverlust gehört zum Feld
/// Energie. Ohne Luftmenge bleibt die Raumluft deshalb offen.
fn haupt(f: Fach, s: &Stand) -> Option<&Kennwert> {
    let k = s.werte.first().filter(|_| s.guete != Guete::Offen)?;
    (f != Fach::Raumluft || !matches!(k.einheit.as_str(), "W" | "kW" | "W/K")).then_some(k)
}
/// Hauptwert für die Leiste. Eine Teilsumme heißt „bisher“, ein Überschlag „ca.“.
pub(super) fn hauptwert(f: Fach, s: &Stand) -> Option<String> {
    let k = haupt(f, s)?;
    // Der Überschlag begrenzt die Auslastung. Mehr sagt dann keine Zahl.
    if f == Fach::Tragwerk && k.einheit == "%" && k.wert >= super::tragwerk::HOECHSTENS {
        return Some("Trägt nicht".into());
    }
    let t = wert(&gerundet(k, s.guete));
    Some(match s.guete {
        _ if teilsumme(f, s) => format!("bisher {t}"),
        Guete::Ueberschlag => format!("ca. {t}"),
        _ => t,
    })
}
pub(super) fn teilsumme(f: Fach, s: &Stand) -> bool {
    f == Fach::Kosten && !s.offen.is_empty()
}
/// Änderung gegenüber dem früheren Ergebnis, etwa „+3.200 €“. `None`, wenn es
/// keinen vergleichbaren Wert gibt oder sich in der Anzeige nichts bewegt.
pub(super) fn aenderung(k: &Kennwert, vorher: Option<&Vorher>) -> Option<String> {
    let alt = vorher?.werte.iter().find(|a| a.name == k.name && a.einheit == k.einheit)?;
    let d = k.wert - alt.wert;
    // Dieselben Stellen wie der Wert selbst, sonst passt beides nicht zusammen.
    let t = zahl(d.abs(), stellen(k.wert, &k.einheit));
    if !hat_wert(&t) {
        return None;
    }
    let vorzeichen = if d > 0. { "+" } else { "−" };
    Some(mit_einheit(format!("{vorzeichen}{t}"), &k.einheit))
}
/// Worauf sich eine Änderung bezieht. Bei schnellen Schritten liegen mehrere
/// zwischen zwei Ergebnissen.
pub(super) fn bezug(v: &Vorher) -> String {
    match v.schritte {
        0 | 1 => "durch den letzten Schritt".into(),
        n => format!("durch die letzten {n} Schritte"),
    }
}
pub(super) fn angaben(n: usize) -> String {
    match n {
        1 => "1 Angabe fehlt".into(),
        n => format!("{n} Angaben fehlen"),
    }
}

/// Inhalt eines Feldes der Leiste.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Feldtext {
    /// Kurzer Zusatz neben dem Namen, etwa „Überschlag · 3 offen“.
    pub zusatz: String,
    pub wert: String,
    pub aenderung: Option<String>,
    pub lage: Lage,
    /// Der Zusatz verlangt Aufmerksamkeit.
    pub warnt: bool,
}
/// `schmal` nennt nur den wichtigsten Zusatz und lässt die Änderung weg.
pub(super) fn feldtext(d: &Dienst, f: Fach, revision: [u64; 2], schmal: bool) -> Feldtext {
    let lage = d.lage(f, revision);
    let mut t = Feldtext { zusatz: String::new(), wert: String::new(), aenderung: None, lage, warnt: false };
    // Die erste Rückmeldung füllt nur ein leeres Feld. Sonst spränge die
    // Leiste bei jedem Schritt zwischen zwei verschiedenen Werten.
    let erste = d.zwischen(f, revision).filter(|s| lage == Lage::Wartet && s.guete != Guete::Offen);
    let stand = d.ergebnis(f).map(|e| &e.stand).or(erste);
    t.wert = match (lage, stand) {
        (Lage::Fehler, _) => "Nicht berechnet".into(),
        (_, None) => "Wird berechnet".into(),
        (_, Some(s)) => hauptwert(f, s).unwrap_or_else(|| "Noch offen".into()),
    };
    let Some(s) = stand.filter(|_| lage != Lage::Fehler) else {
        t.warnt = lage == Lage::Fehler;
        return t;
    };
    if lage == Lage::Wartet {
        t.zusatz = if schmal { "vorläufig" } else { "vorläufig, rechnet weiter" }.into();
        return t;
    }
    if lage == Lage::Veraltet {
        t.zusatz = if schmal { "alter Stand" } else { "alter Stand, rechnet neu" }.into();
        return t;
    }
    let offen = (!s.offen.is_empty()).then(|| format!("{} offen", s.offen.len()));
    let art = (s.guete == Guete::Ueberschlag && haupt(f, s).is_some()).then(|| "Überschlag".to_owned());
    // PLN-10: Der Abstand zum Budget sagt mehr als das Wort „Überschlag“. Dass
    // der Wert geschätzt ist, zeigt schon „ca.“ oder „bisher“ davor.
    let abstand = s.abstand.as_ref().filter(|a| !a.kurz.is_empty());
    let ueber = abstand.is_some_and(|a| a.warnt);
    let abstand = abstand.map(|a| a.kurz.clone());
    t.warnt = offen.is_some() || ueber;
    t.zusatz = if schmal {
        abstand.clone().filter(|_| ueber).or(offen).or(abstand).or(art).unwrap_or_default()
    } else {
        // LIVE-06 · Beim Tragwerk zählt, ob der Schnee zum Ort gehört.
        let schnee = super::tragwerk::standort::zusatz(s).filter(|_| f == Fach::Tragwerk).map(str::to_owned);
        [abstand.or(art), schnee, offen].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    };
    if !schmal {
        t.aenderung = haupt(f, s).and_then(|k| aenderung(k, d.vorher(f)));
    }
    t
}
/// Satz zur Verlässlichkeit über den Einzelheiten.
pub(super) fn einordnung(f: Fach, s: &Stand) -> String {
    let art = match (s.guete, f) {
        (Guete::Offen, _) => "Für einen Wert fehlen noch Angaben.",
        (Guete::Ueberschlag, Fach::Kosten) => {
            "Überschlag mit angenommenen Werten. Kein Angebot und keine Kostenberechnung."
        }
        (Guete::Ueberschlag, _) => "Überschlag mit angenommenen Werten. Kein Nachweis.",
        (Guete::Gerechnet, _) => "Mit den Angaben aus dem Projekt gerechnet.",
    };
    if teilsumme(f, s) && s.guete != Guete::Offen {
        format!("Das ist noch nicht der Gesamtpreis: {}. {art}", angaben(s.offen.len()))
    } else {
        art.into()
    }
}

/// Alle Meldungen der Fächer, dringende zuerst. `true` heißt: Die Meldung
/// gehört zu einem früheren Modellstand.
pub(super) fn meldungen(d: &Dienst, revision: [u64; 2]) -> Vec<(Fach, bool, &Meldung)> {
    let mut v = Vec::new();
    for f in FAECHER {
        if let Some(s) = d.zwischen(f, revision) {
            v.extend(s.meldungen.iter().map(|m| (f, false, m)));
            continue;
        }
        let alt = d.lage(f, revision) != Lage::Aktuell;
        if let Some(e) = d.ergebnis(f) {
            v.extend(e.stand.meldungen.iter().map(|m| (f, alt, m)));
        }
    }
    v.sort_by(|a, b| b.2.stufe.cmp(&a.2.stufe));
    v
}
/// Feld „Hinweise“: Anzahl je Stufe über alle Fächer.
pub(super) fn hinweisfeld(d: &Dienst, revision: [u64; 2]) -> Feldtext {
    let alle = meldungen(d, revision);
    let zahl = |s: Stufe| alle.iter().filter(|(_, _, m)| m.stufe == s).count();
    let (p, w, i) = (zahl(Stufe::Problem), zahl(Stufe::Warnung), zahl(Stufe::Info));
    // Mit erster Rückmeldung sind die Meldungen neu, aber noch nicht vollständig.
    let lagen = FAECHER.map(|f| match d.lage(f, revision) {
        Lage::Veraltet if d.zwischen(f, revision).is_some() => Lage::Wartet,
        l => l,
    });
    let lage = if lagen.contains(&Lage::Veraltet) {
        Lage::Veraltet
    } else if lagen.contains(&Lage::Wartet) {
        Lage::Wartet
    } else {
        Lage::Aktuell
    };
    let anzahl = |n: usize, eins: &str, viele: &str| format!("{n} {}", if n == 1 { eins } else { viele });
    let wert = match (p, w, i) {
        // „Keine“ erst, wenn jedes Fach geantwortet hat.
        (0, 0, 0) if lage != Lage::Aktuell => "Wird geprüft".into(),
        (0, 0, 0) if lagen.contains(&Lage::Fehler) => "Unvollständig".into(),
        (0, 0, 0) => "Keine".into(),
        (0, 0, n) => anzahl(n, "Hinweis", "Hinweise"),
        (0, n, _) => anzahl(n, "Warnung", "Warnungen"),
        (n, _, _) => anzahl(n, "Problem", "Probleme"),
    };
    let rest = if p > 0 { w + i } else if w > 0 { i } else { 0 };
    Feldtext {
        zusatz: match (lage, rest) {
            (Lage::Veraltet, _) => "alter Stand".into(),
            (_, 0) => String::new(),
            (_, n) => format!("{n} weitere"),
        },
        wert,
        aenderung: None,
        lage,
        warnt: p > 0,
    }
}
