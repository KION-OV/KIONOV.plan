//! Rampen und Aufzüge als stufenlose Verbindungen für die Barrierefreiheit
//! (BAA-03). Breite, Lauflänge und Halte kommen aus dem Bauteil. Eingetippte
//! Anlagen bleiben gültig. Beschreibt eine davon dieselbe Verbindung, zählt
//! nur sie.
use super::*;
use crate::barrierefrei::wege::{Anlage, Anlagenart, Halt};
use crate::barrierefrei::Quelle;

/// Kennungen der gezeichneten Anlagen liegen über den eingetippten.
const RAMPE: u32 = 1_000_000;
const SCHACHT: u32 = 2_000_000;
/// So nah liegen zwei Anschlüsse derselben Anlage höchstens beieinander.
const NAH: f64 = 1.5;
/// Freier Streifen zwischen Rampe und Anschlusspunkt.
const VOR: f64 = 0.1;

/// Bauteil hinter einer Anlage.
pub(crate) fn bauteil(id: u32) -> Option<Bauteil> {
    match id {
        SCHACHT.. => Some(Bauteil::Schacht(id - SCHACHT)),
        RAMPE.. => Some(Bauteil::Rampe(id - RAMPE)),
        _ => None,
    }
}

/// Halte eines Bauteils mit Geschoss und Punkt auf der freien Bodenfläche.
fn halte(book: &Book, b: Bauteil, h: &Hoehen) -> Option<Vec<(usize, Pt)>> {
    let e = &book.erschliessung;
    match b {
        Bauteil::Rampe(id) => {
            let a = &e.rampen.get(&id).filter(|r| r.angabe.hoehe.is_none())?.angabe;
            let v = a.verlauf(h).ok()?;
            let (u, o) = (v.stuecke.first()?, v.stuecke.last()?);
            // Vor und hinter der Rampe bleibt Platz für ihre Breite.
            let ab = a.breite / 2. + VOR;
            let d = |a: Pt, b: Pt| (b - a) * (ab / a.dist(b));
            Some(vec![(a.von, u.a - d(u.a, u.b)), (a.nach(), o.b + d(o.a, o.b))])
        }
        Bauteil::Schacht(id) => {
            let a = &e.schaechte.get(&id)?.angabe;
            let ort = a.anschluss()?;
            Some(a.aufzug.as_ref()?.halte.iter().map(|i| (*i, ort)).collect())
        }
    }
}

/// Gezeichnete Rampen von Geschoss zu Geschoss und Aufzüge als Anlagen.
pub(crate) fn anlagen(book: &Book) -> BTreeMap<u32, Anlage> {
    let e = &book.erschliessung;
    if e.is_empty() || book.house.is_none() {
        return BTreeMap::new();
    }
    let h = Hoehen::aus(book);
    let mut out = BTreeMap::new();
    for (b, titel) in e.liste() {
        let Some(halte) = halte(book, b, &h) else { continue };
        let (id, art, breite, lauf) = match b {
            Bauteil::Rampe(id) => {
                let a = &e.rampen[&id].angabe;
                let Ok(v) = a.verlauf(&h) else { continue };
                (RAMPE + id, Anlagenart::Rampe, a.breite, Some(v.lauflaenge))
            }
            Bauteil::Schacht(id) => {
                let Some(a) = &e.schaechte[&id].angabe.aufzug else { continue };
                (SCHACHT + id, Anlagenart::Aufzug, a.tuer_breite, None)
            }
        };
        let eingetippt = book.barrierefrei.wege.anlagen.values().any(|a| {
            let lagen = a.lagen(book);
            a.art == art
                && lagen.len() >= 2
                && lagen.iter().all(|(i, p)| halte.iter().any(|(j, q)| i == j && p.dist(*q) <= NAH))
        });
        if eingetippt {
            continue;
        }
        let halte = halte
            .into_iter()
            .map(|(i, ort)| Halt { geschoss: book.identity.part("storey", i), ort })
            .collect();
        let quelle = Quelle { beleg: "Bauteil im Modell".into(), stand: "aktueller Planstand".into() };
        out.insert(id, Anlage { art, name: titel, halte, breite, lauf, quelle });
    }
    out
}

/// Weglänge und Lauflinie einer gezeichneten Rampe, Läufe schräg gemessen.
pub(crate) fn laufweg(book: &Book, id: u32) -> Option<(f64, Vec<Pt>)> {
    let Some(Bauteil::Rampe(r)) = bauteil(id) else { return None };
    let h = Hoehen::aus(book);
    let halte = halte(book, Bauteil::Rampe(r), &h)?;
    let v = book.erschliessung.rampen.get(&r)?.angabe.verlauf(&h).ok()?;
    let (u, o) = (v.stuecke.first()?.a, v.stuecke.last()?.b);
    let mut linie = vec![halte[0].1, u];
    linie.extend(v.stuecke.iter().map(|s| s.b));
    linie.push(halte[1].1);
    let zugang = halte[0].1.dist(u) + halte[1].1.dist(o);
    Some((v.lauflaenge.hypot(v.hoehe) + v.podestlaenge() + zugang, linie))
}

/// Was am Boden von `ebene` im Weg steht. Rampen im selben Geschoss bleiben
/// begehbar, ihre Höhe wertet die Wegsuche nicht aus.
pub(crate) fn hindernisse(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    let e = &book.erschliessung;
    if e.is_empty() {
        return Vec::new();
    }
    let h = Hoehen::aus(book);
    let mut out = Vec::new();
    for r in e.rampen.values().filter(|r| r.angabe.von == ebene && r.angabe.hoehe.is_none()) {
        out.extend(r.angabe.verlauf(&h).map_or_else(|_| Vec::new(), |v| v.konturen()));
    }
    for s in e.schaechte.values().filter(|s| (s.angabe.von..=s.angabe.bis).contains(&ebene)) {
        out.extend(s.angabe.aussen().ok());
    }
    out
}
