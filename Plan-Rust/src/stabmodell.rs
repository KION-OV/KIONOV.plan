//! STR-02 · Stabmodell und Lager aus Stützen und Trägern des Gebäudemodells.
//! STR-05 · Schnittgrößen, Verformung und Auflagerkräfte am Bauteil.
//! Berichte: Plan-Rust/Test/STR-02/Stabmodell.md und
//! Plan-Rust/Test/STR-05/Verformung.md
//!
//! Abgeleitet und gerechnet wird in `tragwerk::stabmodell` mit dem vorhandenen
//! Löser. Hier stehen nur die Angaben des Projekts und ihre Bedienung.
use crate::{
    app::Plan,
    detail::Book,
    mitrechnung::{Abbruch, Meldung, Modellstand, Stand, Stufe},
};
use std::sync::atomic::AtomicBool;
pub(crate) use ::tragwerk::stabmodell::Angaben;
use ::tragwerk::{
    stabmodell::{self as kern, Modell, Zusatzlast, Zustand},
    ueberschlag::{self, Ergebnis},
};

mod auftrag;
mod fachauftrag;
mod fenster;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Editor, Stellen};

type R<T> = Result<T, String>;

const HOECHSTENS: usize = 200;

/// Kennung im Tragwerk zu S-01 oder T-01.
fn schluessel(b: &Book, kennung: &str) -> R<String> {
    let k = kennung.trim();
    let fehlt = || format!("Stütze oder Träger „{k}“ gibt es nicht.");
    let (art, nr) = k.split_once('-').ok_or_else(fehlt)?;
    let id: u32 = nr.parse().map_err(|_| fehlt())?;
    match art {
        "S" if b.tragwerk.stuetzen.contains_key(&id) => Ok(format!("stuetze/{id}")),
        "T" if b.tragwerk.traeger.contains_key(&id) => Ok(format!("traeger/{id}")),
        _ => Err(fehlt()),
    }
}
/// S-01 oder T-01 zur Kennung im Tragwerk.
fn kennung(schluessel: &str) -> String {
    let (art, nr) = schluessel.split_once('/').unwrap_or((schluessel, ""));
    match (art, nr.parse::<u32>()) {
        ("stuetze", Ok(id)) => format!("S-{id:02}"),
        ("traeger", Ok(id)) => format!("T-{id:02}"),
        _ => schluessel.into(),
    }
}

pub(crate) fn pruefe(a: &Angaben, ebenen: usize) -> R<()> {
    if a.lasten.len() > HOECHSTENS {
        return Err(format!("Höchstens {HOECHSTENS} Zusatzlasten je Projekt."));
    }
    if a.frei.keys().any(|e| *e >= ebenen) {
        return Err("Das Geschoss der seitlichen Halterung gibt es nicht.".into());
    }
    let gut = |t: &str, leer: bool| {
        (leer || !t.trim().is_empty()) && t.chars().count() <= 160 && !t.chars().any(char::is_control)
    };
    let mut namen = std::collections::BTreeSet::new();
    for l in &a.lasten {
        if !gut(&l.name, false) || !gut(&l.quelle, false) {
            return Err("Eine Zusatzlast braucht einen Namen und eine Quelle, etwa das Datenblatt.".into());
        }
        if !namen.insert(l.name.trim()) {
            return Err(format!("Die Zusatzlast „{}“ gibt es schon.", l.name.trim()));
        }
        if !(0.0..=200.).contains(&l.stelle) {
            return Err("Die Stelle der Zusatzlast liegt außerhalb des Bauteils.".into());
        }
        if l.kraft.iter().any(|k| !k.is_finite() || k.abs() > 10_000.) || l.kraft == [0.; 3] {
            return Err("Die Zusatzlast liegt über 0 und höchstens bei 10 000 kN.".into());
        }
    }
    Ok(())
}
/// Angaben zu gelöschten Stützen und Trägern entfallen im selben Schritt.
pub(crate) fn abgleichen(book: &mut Book) {
    if book.stabmodell.is_empty() {
        return;
    }
    let tragwerk = &book.tragwerk;
    let da = |k: &str| match k.split_once('/').map(|(a, n)| (a, n.parse::<u32>())) {
        Some(("stuetze", Ok(id))) => tragwerk.stuetzen.contains_key(&id),
        Some(("traeger", Ok(id))) => tragwerk.traeger.contains_key(&id),
        _ => false,
    };
    book.stabmodell.enden.retain(|k, _| da(k));
    book.stabmodell.lasten.retain(|l| da(&l.bauteil));
}
/// Folgt einer neuen Geschossordnung.
pub(crate) fn umordnen(book: &mut Book, positionen: &[Option<usize>]) {
    let alt = std::mem::take(&mut book.stabmodell.frei);
    book.stabmodell.frei =
        alt.into_iter().filter_map(|(e, f)| Some((positionen.get(e).copied().flatten()?, f))).collect();
}

/// Alle Stabmodelle zum Projektstand. `Ok(None)` heißt abgebrochen oder ohne
/// Geschossmodell.
pub(crate) fn auswerten(m: &Modellstand, stop: &AtomicBool) -> R<Option<Vec<Modell>>> {
    if m.book.house.is_none() {
        return Err("Zuerst ein Geschoss mit Decke anlegen. Daraus kommen die Lasten.".into());
    }
    let plan = crate::modellkern::tragwerksabbild(&m.doc, &m.book).and_then(|b| ::tragwerk::Plan::lesen(&b, stop))?;
    let e = crate::mitrechnung::tragwerk::eingaben::sammeln(m);
    let speicher = crate::mitrechnung::tragwerk::speicher();
    match ueberschlag::rechnen(&plan, &e.vorgaben, speicher, stop)? {
        Some(u) => kern::rechnen(&plan, &u, &m.book.stabmodell, stop),
        None => Ok(None),
    }
}

/// Ergänzt die laufende Mitrechnung, sobald das Projekt eigene Angaben zum
/// Stabmodell enthält. Ohne sie gilt der Überschlag allein.
pub(crate) fn ergaenzen(stand: &mut Stand, m: &Modellstand, plan: &::tragwerk::Plan, u: &Ergebnis, abbruch: &Abbruch) {
    if m.book.stabmodell.is_empty() {
        return;
    }
    let modelle = match kern::rechnen(plan, u, &m.book.stabmodell, abbruch.zeichen()) {
        Ok(Some(modelle)) => modelle,
        Ok(None) => return,
        Err(grund) => return stand.offen.push(format!("Stabmodell: {grund}")),
    };
    for s in &modelle {
        let ort = m.book.level_name(s.geschoss);
        match &s.zustand {
            Zustand::Beweglich(b) => stand.meldungen.push(meldung(
                Stufe::Problem,
                format!("Stabmodell im {ort}: {}", b.text),
                b.rat.clone(),
            )),
            Zustand::Offen(grund) => stand.offen.push(format!("Stabmodell im {ort}: {grund}")),
            Zustand::Gerechnet(w) => {
                for n in &w.nachweise {
                    if let Some(a) = n.wert.auslastung.filter(|a| *a > 1.) {
                        stand.meldungen.push(meldung(
                            Stufe::Warnung,
                            format!("{} ist im Stabmodell zu {} % ausgelastet.", kennung(&n.wert.token), (a * 100.).round()),
                            "Querschnitt vergrößern oder Last und Anschlüsse prüfen.".into(),
                        ));
                    }
                }
            }
        }
    }
}
fn meldung(stufe: Stufe, text: String, rat: String) -> Meldung {
    Meldung { stufe, text, rat: Some(rat), ort: None }
}

impl Plan {
    fn stabstand(&self) -> Modellstand {
        Modellstand {
            doc: self.doc.clone(),
            book: self.book.clone(),
            revision: self.modellrevision(),
        }
    }
}
