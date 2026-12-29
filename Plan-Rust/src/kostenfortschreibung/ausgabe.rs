//! CSV-Dateien der Kostenfortschreibung. Mehr und weniger stehen in getrennten
//! Spalten, damit kein Betrag mit einem Minus beginnt. Die CSV-Ausgabe würde
//! ihn sonst als mögliche Formel sperren.
use super::angaben::tag;
use super::vergleich::{Anteile, Betrag, Vergleich};
use crate::{
    ausgabe::{Files, Meta},
    detail::Book,
    mengen::{csv, number, Table},
    mitrechnung::kosten::euro,
};

/// Bezeichnung und Betrag jedes Anteils.
pub(super) fn anteile(a: &Anteile) -> [(&'static str, i64); 6] {
    [
        ("Andere Menge", a.menge),
        ("Anderer Preis", a.preis),
        ("Anderer Wechselkurs", a.kurs),
        ("Neue Position", a.neu),
        ("Entfallene Position", a.entfallen),
        ("Preis fehlt auf einer Seite", a.luecke),
    ]
}
fn tabelle(titel: String, info: String, spalten: &[&str], rows: Vec<Vec<String>>) -> Table {
    Table { title: titel, columns: spalten.iter().map(|s| (*s).to_owned()).collect(), rows, info }
}
/// Mehr und weniger in zwei Spalten.
fn paar(c: i64, m: &Meta) -> [String; 2] {
    let t = number(m, euro(c.abs()), 2);
    match c {
        0 => [String::new(), String::new()],
        c if c < 0 => [String::new(), t],
        _ => [t, String::new()],
    }
}
fn zahl(w: Option<f64>, m: &Meta, stellen: usize) -> String {
    w.map_or_else(|| "offen".into(), |w| number(m, w, stellen))
}
fn titel(v: &Vergleich) -> String {
    format!("{} vom {} gegen {} vom {}", v.von.name, tag(&v.von.datum), v.bis.name, tag(&v.bis.datum))
}

/// Eine Zeile je Anteil, dazu Summen und Aufschläge.
fn uebersicht(v: &Vergleich, m: &Meta) -> Table {
    let mut rows = Vec::new();
    let mut zeile = |was: String, alt: String, neu: String, c: Option<i64>| {
        let [mehr, weniger] = c.map_or_else(Default::default, |c| paar(c, m));
        rows.push(vec![was, alt, neu, mehr, weniger]);
    };
    let geld = |c: i64| number(m, euro(c), 2);
    let prozent = |p: Option<f64>| p.map_or_else(|| "nicht angesetzt".into(), |p| number(m, p, 2));
    let text = |t: Option<String>| t.unwrap_or_else(|| "ohne".into());
    let (x, y) = (&v.von.kosten, &v.bis.kosten);
    zeile("Datum".into(), v.von.datum.clone(), v.bis.datum.clone(), None);
    zeile("Währung".into(), x.waehrung.clone(), y.waehrung.clone(), None);
    let preisstand = |k: &super::Kostenkopf| text(k.preisstand.as_ref().map(|p| p.text()));
    zeile("Preisverzeichnis".into(), preisstand(x), preisstand(y), None);
    let variante = |k: &super::Kostenkopf| k.variante.clone().unwrap_or_else(|| "Entwurf".into());
    zeile("Variante".into(), variante(x), variante(y), None);
    zeile("Baukosten netto EUR".into(), geld(x.netto), geld(y.netto), Some(v.anteile.summe()));
    for (was, c) in anteile(&v.anteile) {
        zeile(format!("davon {was}"), String::new(), String::new(), Some(c));
    }
    zeile("Nebenkosten in Prozent".into(), prozent(x.nebenkosten), prozent(y.nebenkosten), None);
    zeile("Mehrwertsteuer in Prozent".into(), prozent(x.mwst), prozent(y.mwst), None);
    let z = v.zuschlaege;
    zeile("Aufschläge EUR".into(), geld(z.alt), geld(z.neu), Some(z.folge + z.satz));
    zeile("davon durch andere Baukosten".into(), String::new(), String::new(), Some(z.folge));
    zeile("davon durch andere Prozentsätze".into(), String::new(), String::new(), Some(z.satz));
    zeile("Gesamt EUR".into(), geld(x.netto + z.alt), geld(y.netto + z.neu), Some(v.gesamt()));
    zeile("Positionen ohne vollständigen Betrag".into(), v.offen_alt().to_string(), v.offen_neu().to_string(), None);
    tabelle(
        titel(v),
        "Die Mehrmenge zählt zum früheren Preis, die Preisänderung auf die ganze neue Menge. Offene Beträge zählen nicht zur Summe.".into(),
        &["Angabe", "Früher", "Später", "Mehr EUR", "Weniger EUR"],
        rows,
    )
}

/// Eine Zeile je Bauteil und Anteil. So ergibt jede Spalte für sich eine Summe.
pub(super) fn aenderungen(v: &Vergleich, m: &Meta) -> Table {
    let mut rows = Vec::new();
    for p in &v.posten {
        let preis = |s: &Option<super::vergleich::Seite>| match s {
            None => String::new(),
            Some(s) => zahl(s.preis, m, 4),
        };
        for t in &p.teile {
            let menge = |b: Option<Betrag>| b.map_or_else(String::new, |b| zahl(b.menge, m, 3));
            let mut zeile = |was: &str, c: i64| {
                let [mehr, weniger] = paar(c, m);
                rows.push(vec![
                    p.gewerk.titel().into(),
                    p.kurztext.clone(),
                    p.art.titel().into(),
                    t.geschoss.clone(),
                    t.name.clone(),
                    menge(t.alt),
                    menge(t.neu),
                    p.einheit.kurz().into(),
                    preis(&p.alt),
                    preis(&p.neu),
                    was.into(),
                    mehr,
                    weniger,
                    t.hinweis.unwrap_or_default().into(),
                    p.schluessel.clone(),
                    t.teil.clone(),
                ]);
            };
            let da: Vec<_> = anteile(&t.anteile).into_iter().filter(|a| a.1 != 0).collect();
            for (was, c) in &da {
                zeile(was, *c);
            }
            if da.is_empty() {
                zeile("ohne Betrag", 0);
            }
        }
    }
    let spalten = [
        "Gewerk",
        "Position",
        "Stand der Position",
        "Geschoss",
        "Bauteil",
        "Menge früher",
        "Menge später",
        "Einheit",
        "Einheitspreis früher EUR",
        "Einheitspreis später EUR",
        "Anteil",
        "Mehr EUR",
        "Weniger EUR",
        "Hinweis",
        "Kennung",
        "Bauteilkennung",
    ];
    let info = "Eine Zeile je Bauteil und Anteil. Mehr minus Weniger über alle Zeilen ergibt den Unterschied der Baukosten.";
    tabelle(titel(v), info.into(), &spalten, rows)
}

pub(super) fn dateien(v: &Vergleich, book: &Book) -> Files {
    let mut m = book.meta.clone();
    m.lang = 0;
    vec![
        ("Kostenvergleich.csv".to_owned(), csv(&uebersicht(v, &m), &m).into_bytes()),
        ("Aenderungen.csv".to_owned(), csv(&aenderungen(v, &m), &m).into_bytes()),
    ]
}
