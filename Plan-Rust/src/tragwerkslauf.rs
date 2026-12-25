//! STR-10, STR-14 · Probelauf mit der Bibliothek Tragwerk.
//!
//! PLAN übergibt den offenen Stand als Abbild an [`tragwerk`]. Die Bibliothek
//! leitet das Tragwerk ab, vernetzt es und rechnet linear. Das Ergebnis steht
//! am Bauteil und gilt genau für diesen Modellstand und diese Annahmen. Nach
//! jeder Änderung ist es veraltet und wird nicht mehr als Wert gezeigt.
//!
//! Der Lauf bleibt in der Sitzung und verändert das Projekt nicht. Er ist
//! keine Bemessung und keine Freigabe.
use crate::detail::Book;
use crate::kern::Doc;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use tragwerk::{lauf, Plan as Gebaeude};

mod annahmen;
mod ansicht;
mod fenster;
#[cfg(test)]
pub(crate) mod tests; // STR-13: Referenzhaus auch für den Tragwerksstand

pub(crate) use annahmen::{Annahmen, Land};
pub(crate) use fenster::Fenster;
pub(crate) use tragwerk::lauf::Bauteilwert;

type R<T> = Result<T, String>;

/// Ein Lastfall oder eine Kombination mit den Größtwerten je Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fall {
    pub name: String,
    pub werte: BTreeMap<String, Bauteilwert>,
    /// Summe der vertikalen Lasten und Auflagerkräfte in kN.
    pub last: f64,
    pub reaktion: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ergebnis {
    pub annahmen: Annahmen,
    pub faelle: Vec<Fall>,
    pub knoten: usize,
    pub elemente: usize,
    /// Größter relativer Restfehler aller Lastfälle.
    pub restfehler: f64,
    pub ungeklaert: Vec<String>,
    pub ecklager: Vec<[f64; 3]>,
    /// Dächer und Baukörper, deren Last und Steifigkeit fehlen.
    pub nicht_enthalten: Vec<String>,
}

/// Rechnet den Stand. Läuft im Hintergrund und greift auf keine Datei zu.
pub(crate) fn rechnen(doc: &Doc, book: &Book, a: &Annahmen, stop: &AtomicBool) -> R<Ergebnis> {
    let p = haupttragwerk(doc, book, stop)?;
    let nicht_enthalten = abgleich(doc, book, &p)?;
    let t = annahmen::ableiten(&p, a, &book.tragangaben)?;
    let r = lauf::rechnen(&t.system, &p, stop)?;
    if !r.weitere().is_empty() {
        return Err(format!(
            "Der Probelauf zeigt diese Auswertungen noch nicht: {}.",
            r.weitere().join(", ")
        ));
    }
    let faelle = r.faelle().iter().enumerate().map(|(i, name)| {
        let (last, reaktion, _) = r.bilanz(i).unwrap_or_default();
        Fall {
            name: name.clone(),
            werte: r
                .bauteile(i)
                .into_iter()
                .map(|(id, w)| (id.to_owned(), w))
                .collect(),
            last,
            reaktion,
        }
    });
    Ok(Ergebnis {
        annahmen: a.clone(),
        faelle: faelle.collect(),
        knoten: r.netz().punkte.len(),
        elemente: r.netz().schalen.len() + r.netz().staebe.len(),
        restfehler: (0..r.faelle().len())
            .filter_map(|i| r.bilanz(i))
            .fold(0., |m, b| b.2.max(m)),
        ungeklaert: t.ungeklaert,
        ecklager: t.ecklager,
        nicht_enthalten,
    })
}

/// Das Modell ohne freie Platten, Dachflächen und Kellerkästen. Ihre
/// Tragfunktion und ihre Auflager sind offen, und der Kern rechnet nur Teile
/// mit geklärter Rolle. [`abgleich`] nennt sie deshalb als nicht enthalten.
/// Gerechnet werden sie im Arbeitsbereich „Tragwerk“.
fn haupttragwerk(doc: &Doc, book: &Book, stop: &AtomicBool) -> R<Gebaeude> {
    let bild = crate::modellkern::tragwerksabbild(doc, book)?;
    let mut p = Gebaeude::lesen(&bild, stop)?;
    p.teile.retain(|t| !t.frei());
    Ok(p)
}

/// Vergleicht die Bauteile in PLAN mit denen im Kern. Stützen, Träger, freie
/// Decken und Teilgeschosse gehören zum Lastabtrag. Fehlen sie, wird nicht
/// gerechnet. Fehlende Dächer und Baukörper nennt das Ergebnis.
fn abgleich(doc: &Doc, book: &Book, p: &Gebaeude) -> R<Vec<String>> {
    use crate::tragangaben::{bauteile, Ziel};
    let mut fehlt = Vec::new();
    let mut offen = Vec::new();
    for t in bauteile(doc, book) {
        if p.index(&t.key).is_some() {
            continue;
        }
        match t.ziel {
            Ziel::Ort => offen.push(t.titel),
            _ => fehlt.push(t.titel),
        }
    }
    // Kellerkästen haben keine Tragangabe und fehlen darum in der Liste oben.
    let keller = |k: &&crate::baukoerper::Body| k.kind == crate::baukoerper::Kind::Basement;
    let kaesten = book.volumes.bodies.iter().filter(keller);
    offen.extend(kaesten.map(|k| k.label.clone()));
    if !book.teilebenen.is_empty() {
        fehlt.push("Galerien und Zwischenebenen".into());
    }
    if fehlt.is_empty() {
        Ok(offen)
    } else {
        Err(format!(
            "Der Rechenkern übernimmt diese Bauteile noch nicht: {}.",
            fehlt.join(", ")
        ))
    }
}

/// Bezeichnung eines Lastfalls in der Oberfläche.
pub(crate) fn falltitel(name: &str) -> String {
    let art = match name.rsplit_once('-').map_or(name, |(a, _)| a) {
        "G" => "ständige Lasten",
        "Q" => "Nutzlasten",
        "SLS_CHAR" => "Gebrauch, charakteristisch",
        "SLS_FREQ" => "Gebrauch, häufig",
        "SLS_QP" => "Gebrauch, quasi-ständig",
        "ULS_STR" => "Tragfähigkeit",
        _ => return name.into(),
    };
    format!("{art} · {name}")
}
