//! CSV-Dateien des Leistungsverzeichnisses. Positionen und Mengenansätze
//! stehen in getrennten Dateien, damit keine Menge doppelt in einer Spalte
//! steht. Die Texte sind deutsch wie die Positionen selbst.
use super::vergleich::Unterschied;
use super::Verzeichnis;
use crate::{
    ausgabe::{Files, Meta},
    detail::Book,
    listen::Bezug,
    mengen::{csv, number, Table},
    mitrechnung::kosten::euro,
};

pub(super) const HINWEIS: &str = "Ohne Mehrwertsteuer. Offene Mengen und Beträge zählen nicht zur Summe.";

pub(super) fn hinweis(v: &Verzeichnis) -> String {
    let mut t = HINWEIS.to_owned();
    if v.offen() > 0 {
        t.push_str(&format!(" {} von {} Positionen sind noch nicht vollständig.", v.offen(), v.positionen.len()));
    }
    for x in [&v.quelle, &v.haus].into_iter().flatten() {
        t.push(' ');
        t.push_str(x);
    }
    t
}

fn tabelle(titel: &str, info: String, spalten: &[&str], rows: Vec<Vec<String>>) -> Table {
    Table { title: titel.into(), columns: spalten.iter().map(|s| (*s).to_owned()).collect(), rows, info }
}

/// Lage im Grundriss des Geschosses in Metern.
fn bezugstext(b: &Bezug, m: &Meta) -> String {
    let punkt = |p: &crate::kern::Pt| format!("{} / {}", number(m, p.x, 3), number(m, p.y, 3));
    match b {
        Bezug::Strecke(a, b) => format!("Achse {} bis {}", punkt(a), punkt(b)),
        Bezug::Flaeche(k) => format!("Umriss {}", k.iter().map(punkt).collect::<Vec<_>>().join(" · ")),
        Bezug::Keiner => "ohne eigenen Umriss im Grundriss".into(),
    }
}

pub(super) fn positionen(v: &Verzeichnis, m: &Meta) -> Table {
    let zahl = |w: Option<f64>, stellen: usize| w.map_or_else(|| "offen".into(), |w| number(m, w, stellen));
    let mut rows = Vec::new();
    for p in &v.positionen {
        rows.push(vec![
            p.nummer.clone(),
            p.gewerk.titel().into(),
            p.kodex.clone().unwrap_or_default(),
            p.kurztext.clone(),
            p.langtext.clone(),
            p.amtlich.clone().unwrap_or_default(),
            zahl(p.menge, 3),
            p.einheit.kurz().into(),
            zahl(p.preis, 2),
            zahl(p.cent.map(euro), 2),
            p.quelle.clone(),
            p.offene().to_string(),
            p.offen.join(" "),
            p.hinweise.join(" "),
            p.schluessel.clone(),
        ]);
    }
    let spalten = [
        "Position",
        "Gewerk",
        "Kodex",
        "Kurztext",
        "Langtext",
        "Kurztext im Preisverzeichnis",
        "Menge",
        "Einheit",
        "Einheitspreis EUR",
        "Betrag EUR",
        "Preisquelle",
        "Bauteile ohne Betrag",
        "Offen",
        "Hinweis zum Preis",
        "Kennung",
    ];
    tabelle("Leistungsverzeichnis", hinweis(v), &spalten, rows)
}

pub(super) fn ansaetze(v: &Verzeichnis, book: &Book, m: &Meta) -> Table {
    let mut rows = Vec::new();
    for p in &v.positionen {
        for a in &p.ansaetze {
            // Brutto, Abzug und Menge stehen in eigenen Spalten. Ein Minus am
            // Anfang sperrt die CSV-Ausgabe als mögliche Formel.
            let zeile = |zeile: &str, text: &str, werte: [Option<f64>; 3], herleitung: &str| {
                let [brutto, abzug, menge] = werte.map(|w| w.map_or(String::new(), |w| number(m, w, 4)));
                let menge = if zeile == "Bauteil" && menge.is_empty() { "offen".into() } else { menge };
                vec![
                    p.nummer.clone(),
                    book.level_name(a.geschoss),
                    a.objekt.map_or(String::new(), |id| id.to_string()),
                    zeile.to_owned(),
                    text.to_owned(),
                    brutto,
                    abzug,
                    menge,
                    p.einheit.kurz().into(),
                    herleitung.to_owned(),
                    bezugstext(&a.bezug, m),
                    a.teil.clone(),
                ]
            };
            let weg = a.menge.offen.as_ref().unwrap_or(&a.menge.herleitung);
            rows.push(zeile("Bauteil", &a.bezeichnung, [a.menge.brutto, None, a.menge.wert], weg));
            for x in &a.menge.abzuege {
                rows.push(zeile("Abzug", &x.text, [None, Some(x.wert), None], ""));
            }
        }
    }
    let spalten = [
        "Position",
        "Geschoss",
        "Nr. im Plan",
        "Zeile",
        "Bauteil",
        "Vor Abzug",
        "Abzug",
        "Menge",
        "Einheit",
        "Herleitung",
        "Lage in m",
        "Kennung",
    ];
    let info = "Die Spalte Menge ergibt je Position ihre Menge im Leistungsverzeichnis. Vor Abzug minus Abzüge ist die Menge.";
    tabelle("Mengenansätze", info.into(), &spalten, rows)
}

pub(super) fn unterschiede(name: &str, datum: &str, u: &[Unterschied], m: &Meta) -> Table {
    let zahl = |w: Option<f64>, stellen: usize| w.map_or_else(|| "offen".into(), |w| number(m, w, stellen));
    // Mehr und weniger in zwei Spalten, damit keine Zahl mit Minus beginnt.
    let paar = |w: Option<f64>, stellen: usize| match w {
        None => ["offen".to_owned(), String::new()],
        Some(w) if w < 0. => [String::new(), number(m, -w, stellen)],
        Some(w) => [number(m, w, stellen), String::new()],
    };
    let mut rows = Vec::new();
    for x in u {
        let [mehr, weniger] = paar(x.mehr, 3);
        let [teurer, guenstiger] = paar(x.cent.map(euro), 2);
        // Eine Seite ohne Position bleibt leer. Offen heißt, die Menge fehlt.
        let alt = if x.art == super::vergleich::Art::Neu { String::new() } else { zahl(x.alt, 3) };
        let neu = if x.art == super::vergleich::Art::Entfallen { String::new() } else { zahl(x.neu, 3) };
        rows.push(vec![
            x.nummer.clone().unwrap_or_default(),
            x.gewerk.titel().into(),
            x.kurztext.clone(),
            x.art.titel().into(),
            alt,
            neu,
            mehr,
            weniger,
            x.einheit.kurz().into(),
            teurer,
            guenstiger,
            x.hinweise.join(" · "),
            x.schluessel.clone(),
        ]);
    }
    let spalten = [
        "Position",
        "Gewerk",
        "Kurztext",
        "Unterschied",
        "Menge im Stand",
        "Menge heute",
        "Mehrmenge",
        "Mindermenge",
        "Einheit",
        "Mehrbetrag zum heutigen Preis EUR",
        "Minderbetrag zum heutigen Preis EUR",
        "Hinweis",
        "Kennung",
    ];
    tabelle(&format!("Unterschiede zum Stand {name} vom {datum}"), super::ausgabe::HINWEIS.into(), &spalten, rows)
}

/// Alle Dateien der CSV-Ausgabe. `stand` ist der gewählte Stand mit seinen
/// Unterschieden.
pub(super) fn dateien(v: &Verzeichnis, book: &Book, stand: Option<(&str, &str, &[Unterschied])>) -> Files {
    let mut m = book.meta.clone();
    m.lang = 0;
    let mut out = vec![
        ("Leistungsverzeichnis.csv".to_owned(), csv(&positionen(v, &m), &m).into_bytes()),
        ("Mengenansaetze.csv".to_owned(), csv(&ansaetze(v, book, &m), &m).into_bytes()),
    ];
    if let Some((name, datum, u)) = stand {
        out.push(("Unterschiede.csv".to_owned(), csv(&unterschiede(name, datum, u, &m), &m).into_bytes()));
    }
    out
}
