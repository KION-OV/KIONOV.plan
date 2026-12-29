//! KOS-03 · Freianlagen aus LAND-09 und Außenleitungen aus LAND-10. Beide
//! führen Bestand und Planung selbst.
use super::{zahl, Einheit::*, Posten, Umgebung, Zustand};
use crate::{
    aussenleitungen::{self, Mengenart, Teil, Zustand as Lage},
    gelaende::erdarbeit::hanghaus::formen::garten,
};
use std::collections::BTreeMap;

pub(super) fn freianlagen(u: &Umgebung) -> Vec<Posten> {
    garten::kosten::kostenposten(u.book)
}

fn mit(a: &str, b: &str) -> String {
    match b.trim() {
        "" => a.to_owned(),
        b => format!("{a} · {b}"),
    }
}

pub(super) fn leitungen(u: &Umgebung) -> Vec<Posten> {
    let e = &u.book.aussenleitungen;
    if e.leer() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut graben: BTreeMap<u32, (f64, String)> = BTreeMap::new();
    let mengen = aussenleitungen::mengen(u.book, &aussenleitungen::pruefen(u.doc, u.book));
    for m in &mengen {
        let mut dazu = |mut p: Posten, z: Lage| {
            // Vorhandene und stillgelegte Leitungen sind keine Bauleistung.
            p.zustand = if z == Lage::Geplant { Zustand::Neubau } else { Zustand::Bestand };
            out.push(p);
        };
        let kennung = format!("aussenleitung/{}", m.schluessel);
        match (m.art, m.teil) {
            (Mengenart::Rohr, Teil::Leitung(id)) => {
                let Some(l) = e.leitungen.get(&id) else { continue };
                let menge = (m.menge.unwrap_or(0.), Meter);
                let p = Posten::neu(kennung, 0, "aussenleitung/rohr", e.titel(m.teil), menge)
                    .aus(mit(l.sparte.titel(), &l.baustoff))
                    .dick(l.aussen.unwrap_or(0.))
                    .weil("Rohrachse im Raum, ab der Außenwand");
                dazu(if m.hinweis.is_empty() { p } else { p.fehlt(format!("{}.", m.hinweis)) }, m.zustand);
            }
            (Mengenart::Schacht, Teil::Schacht(id)) => {
                let Some(s) = e.schaechte.get(&id) else { continue };
                let mut stoff = mit(s.sparte.titel(), &s.baustoff);
                if let Some(d) = s.durchmesser {
                    stoff.push_str(&format!(" · {} m Durchmesser", zahl(d, 2)));
                }
                let mut p = Posten::neu(kennung, 0, "aussenleitung/schacht", e.titel(m.teil), (1., Stueck));
                if let Some(t) = s.tiefe() {
                    stoff.push_str(&format!(" · {} m tief", zahl(t, 2)));
                    p = p.auch(t, Meter);
                }
                dazu(p.aus(stoff), m.zustand);
            }
            (Mengenart::Graben, Teil::Leitung(id)) => {
                graben.insert(id, (m.menge.unwrap_or(f64::NAN), m.hinweis.clone()));
            }
            // Die Tiefe steht schon beim Schacht.
            _ => {}
        }
    }
    // Leitungen mit derselben Trasse liegen in einem Graben. Er zählt einmal.
    let mut trassen: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (&id, l) in e.leitungen.iter().filter(|(_, l)| l.zustand == Lage::Geplant) {
        let name = match l.trasse.trim() {
            "" => Teil::Leitung(id).kennung(),
            t => format!("Trasse {t}"),
        };
        trassen.entry(name).or_default().push(id);
    }
    for (name, ids) in trassen {
        let eigene: Vec<_> = ids.iter().filter_map(|id| graben.get(id)).collect();
        let neu = |menge: f64| {
            let titel = format!("{name} · Graben");
            Posten::neu(format!("aussenleitung/{name}/graben"), 0, "aussenleitung/graben", titel, (menge, Kubikmeter))
        };
        out.push(match eigene[..] {
            [] => neu(0.).fehlt("Für den Graben fehlen Breite und Bettung."),
            [(menge, weg)] if menge.is_finite() => neu(*menge).weil(weg),
            [(_, grund)] => neu(0.).fehlt(format!("Der Graben lässt sich nicht berechnen. {grund}.")),
            _ => neu(0.).fehlt(
                "In dieser Trasse haben mehrere Leitungen einen eigenen Graben. Den gemeinsamen Graben nur bei einer Leitung eintragen.",
            ),
        });
    }
    out
}
