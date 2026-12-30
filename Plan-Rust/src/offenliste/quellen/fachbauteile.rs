//! Kleinere Fachmodule mit eigener Prüfung. Jede Quelle meldet je Bauteil und
//! Thema eine Angabe, damit ein geändertes Maß im Text den Schlüssel nicht
//! ändert. Ohne solche Bauteile kostet keine davon Zeit.
use super::*;
use crate::offenliste::{schluessel, Entscheidung, Rolle::*};

/// Ein Eintrag „Angaben geprüft“ je Bauteil. Er ist offen, solange die Prüfung
/// etwas meldet, und nennt den ersten Punkt.
fn je_bauteil(kennung: String, name: &str, ziel: Ziel, offen: &[String]) -> Angabe {
    let was = if offen.is_empty() { format!("{name}: geprüft.") } else { format!("{name}: {}.", erster(offen).trim_end_matches('.')) };
    Angabe::wenn(kennung, Konstruktion, ziel, was, !offen.is_empty())
}

pub(super) static BALKONE: Quelle = Quelle { name: "Balkone, Loggien und Terrassen", liest_auch: &[], art: Art::Projekt(balkone) };
fn balkone(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    if k.book.balkone.liste.is_empty() {
        return;
    }
    let alle = crate::balkon::befunde(k.doc, k.book);
    for b in k.book.balkone.liste.values() {
        let offen: Vec<String> = alle.iter().filter(|x| x.balkon == b.kennung()).map(|x| x.text.clone()).collect();
        let ort = b.angabe.umriss.first().copied().unwrap_or_default();
        let ziel = Ziel::Stelle { ebene: b.angabe.ebene, ort };
        out.push(je_bauteil(format!("balkon/{}", b.id), &b.titel(), ziel, &offen));
    }
}

pub(super) static ERSCHLIESSUNG: Quelle = Quelle { name: "Rampen und Schächte", liest_auch: &[], art: Art::Projekt(erschliessung) };
fn erschliessung(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let e = &k.book.erschliessung;
    if e.is_empty() {
        return;
    }
    let alle = crate::erschliessung::befunde(k.doc, k.book);
    for (t, titel) in e.liste() {
        let offen: Vec<String> = alle.iter().filter(|x| x.bauteil == t).map(|x| x.text.clone()).collect();
        out.push(je_bauteil(format!("erschliessung/{}", t.kennung()), &titel, Ziel::Projekt, &offen));
    }
}

pub(super) static HALLEN: Quelle = Quelle { name: "Hallen und Tiefgaragen", liest_auch: &[], art: Art::Projekt(hallen) };
fn hallen(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let h = &k.book.hallenbau;
    if h.is_empty() {
        return;
    }
    let alle = crate::halle::befunde(k.doc, k.book);
    for (t, titel) in h.liste() {
        let offen: Vec<String> = alle.iter().filter(|x| x.bauteil == t).map(|x| x.text.clone()).collect();
        out.push(je_bauteil(format!("halle/{}", t.kennung()), &titel, Ziel::Projekt, &offen));
    }
}

pub(super) static DACHEINBAUTEN: Quelle = Quelle { name: "Dachfenster und Durchdringungen", liest_auch: &[], art: Art::Projekt(dacheinbauten) };
fn dacheinbauten(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    for s in crate::dacheinbau::auswerten(k.book) {
        let mut offen = s.gruende.clone();
        offen.extend(s.offen.iter().map(|t| format!("{t} fehlt")));
        let ziel = match (s.ebene, s.umriss.first()) {
            (Some(ebene), Some(ort)) => Ziel::Stelle { ebene, ort: *ort },
            _ => Ziel::Projekt,
        };
        out.push(je_bauteil(format!("dacheinbau/{}", s.einbau.id), &s.einbau.name, ziel, &offen));
    }
}

pub(super) static DACHSICHERHEIT: Quelle = Quelle { name: "Absturzsicherung auf dem Dach", liest_auch: &[], art: Art::Projekt(dachsicherheit) };
fn dachsicherheit(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    use crate::dachsicherheit::Stufe;
    for d in crate::dachsicherheit::auswerten(k.doc, k.book).daecher {
        let mut offen: Vec<String> = d.fehler.iter().cloned().collect();
        offen.extend(d.befunde.iter().filter(|b| b.stufe != Stufe::Hinweis).map(|b| b.text.clone()));
        let was = format!("Absturzsicherung auf {}", d.name);
        out.push(je_bauteil(format!("dachsicherheit/{}", d.id), &was, Ziel::Projekt, &offen).entscheidet(Entscheidung::Standsicherheit));
    }
}

pub(super) static AUSSENLEITUNGEN: Quelle = Quelle { name: "Leitungen im Außenbereich", liest_auch: &[], art: Art::Projekt(aussenleitungen) };
fn aussenleitungen(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    use crate::aussenleitungen::{pruefen, Urteil};
    if k.book.aussenleitungen.is_empty() {
        return;
    }
    for b in pruefen(k.doc, k.book).befunde {
        // Gleiche Hilfe an derselben Leitung ist dieselbe Angabe.
        let teil = b.teil.kennung();
        let key = format!("aussenleitung/{teil}/{}", schluessel::satz(&b.hilfe));
        let was = format!("{teil}: {} {}", b.text, b.hilfe);
        out.push(Angabe::wenn(key, Technik, Ziel::Projekt, was.trim(), b.urteil != Urteil::Gut));
    }
}
