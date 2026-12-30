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
    pub vergleich: Option<lauf::Netzvergleich>,
    pub stabilitaet: Option<R<lauf::Stabilitaet>>,
    pub imperfektion: Option<R<lauf::Vergleich>>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ergebnis {
    pub annahmen: Annahmen,
    pub stand: String,
    pub konvergenz: Option<lauf::Konvergenz>,
    pub faelle: Vec<Fall>,
    pub knoten: usize,
    pub elemente: usize,
    /// Größter relativer Restfehler aller Lastfälle.
    pub restfehler: f64,
    pub ungeklaert: Vec<String>,
    pub ecklager: Vec<[f64; 3]>,
    /// Dächer und Baukörper, deren Last und Steifigkeit fehlen.
    pub nicht_enthalten: Vec<String>,
    /// BIM-23: Begrünung, die zusätzlich zur Dachauflast angesetzt ist.
    pub begruenung: Vec<String>,
}

/// Rechnet den Stand. Läuft im Hintergrund und greift auf keine Datei zu.
pub(crate) fn rechnen(doc: &Doc, book: &Book, a: &Annahmen, stop: &AtomicBool) -> R<Ergebnis> {
    let bild = crate::modellkern::tragwerksabbild(doc, book)?;
    let p = Gebaeude::lesen(&bild, stop)?;
    let mut nicht_enthalten = abgleich(doc, book, &p)?;
    // BIM-23: Eigenlast der Begrünung auf der Dachplatte. Eine fehlende
    // Dachauflast bleibt eine Lücke.
    let gruen = crate::gruendach::dachlast(book);
    let mut mit = a.clone();
    let mut begruenung = Vec::new();
    nicht_enthalten.extend(gruen.fehlt);
    nicht_enthalten.extend(crate::vorbau::lasten(doc, book)); // BIM-38
    if !a.dach_mit_gruen {
        nicht_enthalten.extend(gruen.offen);
        if a.dach > 0. {
            mit.dach += gruen.flaechenlast;
            begruenung = gruen.enthalten;
        }
    }
    let t = annahmen::ableiten(&p, &mit, &book.tragangaben)?;
    let r = lauf::rechnen(&t.system, &p, stop)?;
    if a.kontrollnetz && r.faelle().iter().any(|name|r.netzvergleich(name).is_none()) {
        return Err("Kontrollnetz fehlt für mindestens einen Lastfall.".into());
    }
    if r.weitere().iter().any(|&fach| fach != "Netzvergleich" || !a.kontrollnetz) {
        return Err(format!(
            "Der Probelauf zeigt diese Auswertungen noch nicht: {}.",
            r.weitere().join(", ")
        ));
    }
    if a.knickfall.as_ref().is_some_and(|fall| !r.faelle().contains(fall)) {
        return Err("Der Bezugsfall für die Stabilität fehlt. Lastfall erneut wählen.".into());
    }
    let konvergenz = r.konvergenz();
    if a.folge.is_some() != konvergenz.is_some() {
        return Err("Auftrag und Ergebnis der Netzfolge stimmen nicht überein.".into());
    }
    let faelle = r.faelle().iter().enumerate().map(|(i, name)| {
        let (last, reaktion, _) = r.bilanz(i).unwrap_or_default();
        let stabilitaet = (a.knickfall.as_ref()==Some(name)).then(||r.stabilitaet(name,stop));
        let imperfektion = match (&stabilitaet, &a.imperfektion) {
            (Some(Ok(s)),Some(i))=>Some(s.vergleichen(i)),
            _=>None,
        };
        Fall {
            name: name.clone(),
            werte: r
                .bauteile(i)
                .into_iter()
                .map(|(id, w)| (id.to_owned(), w))
                .collect(),
            last,
            reaktion,
            vergleich: r.netzvergleich(name),
            stabilitaet,
            imperfektion,
        }
    });
    let faelle=faelle.collect();
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Tragwerkslauf abgebrochen.".into());
    }
    Ok(Ergebnis {
        stand: r.stand.clone(),
        konvergenz,
        annahmen: a.clone(),
        faelle,
        knoten: r.netz().punkte.len(),
        elemente: r.netz().schalen.len() + r.netz().staebe.len(),
        restfehler: (0..r.faelle().len())
            .filter_map(|i| r.bilanz(i))
            .fold(0., |m, b| b.2.max(m)),
        ungeklaert: t.ungeklaert,
        ecklager: t.ecklager,
        nicht_enthalten,
        begruenung,
    })
}

/// Vergleicht die Bauteile in PLAN mit denen im Kern. Stützen, Träger, freie
/// Decken und Teilgeschosse gehören zum Lastabtrag. Fehlen sie, wird nicht
/// gerechnet. Fehlende Dächer und Baukörper nennt das Ergebnis.
///
/// STR-14 · Freie Platten, Dachflächen und Kellerwände liest der Kern seit
/// STR-11 mit. Der Probelauf setzt sie weiterhin nicht an. Sie zählen deshalb
/// nicht als enthalten.
fn abgleich(doc: &Doc, book: &Book, p: &Gebaeude) -> R<Vec<String>> {
    use crate::baukoerper::Kind;
    use crate::tragangaben::{bauteile, Ziel};
    let mut fehlt = Vec::new();
    let mut offen = Vec::new();
    // BIM-36: Ein Dach fehlt als Ganzes, seine Sparren stehen nicht einzeln da.
    for t in bauteile(doc, book).into_iter().filter(|t| t.stab.is_none()) {
        if p.index(&t.key).is_some_and(|i| !p.teile[i].frei()) {
            continue;
        }
        match t.ziel {
            Ziel::Ort => offen.push(t.titel),
            _ => fehlt.push(t.titel),
        }
    }
    // Kellerkästen stehen nicht in der Liste der Tragangaben.
    let keller = book.volumes.bodies.iter();
    offen.extend(
        keller
            .filter(|k| k.kind == Kind::Basement)
            .map(|k| k.label.clone()),
    );
    let eigen = book.teilebenen.bereiche.values().any(|b| !b.art.gefuehrt());
    if eigen || !book.teilebenen.teile.is_empty() {
        fehlt.push("Galerien und Zwischenebenen".into());
    }
    if !book.erschliessung.is_empty() {
        fehlt.push("Rampen, Schächte und Aufzüge mit ihren Deckenöffnungen".into()); // BIM-16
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
