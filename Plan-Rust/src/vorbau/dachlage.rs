//! BIM-47 · Dach und Wintergarten im selben Geschoss. Der Wintergarten hat
//! ein eigenes Glasdach und eine eigene Bodenplatte. Umriss, Platten und
//! geführte Wände des Hausdachs richten sich deshalb nur nach den Hauswänden.
use super::geometrie::auswerten;
use super::*;
use crate::baukoerper::dach::daecher;
use crate::brandschutz::formen;
use std::borrow::Cow;

/// Ab dieser gemeinsamen Grundfläche in m² überdeckt ein Dach den Wintergarten.
const DECKT: f64 = 0.01;
/// Ab dieser Tiefe in Metern schneidet ein Dach das Glasdach.
const SCHNEIDET: f64 = 0.005;

/// Gehört die Wand zu einem Wintergarten?
pub(crate) fn ist_vorbauwand(book: &Book, id: u32) -> bool {
    book.vorbauten.wintergaerten.iter().any(|w| w.waende.contains(&id))
}

/// Grundriss ohne die Wände der Wintergärten und ihre Öffnungen.
pub(crate) fn ohne_vorbau<'a>(doc: &'a Doc, book: &Book) -> Cow<'a, Doc> {
    if !doc.items.iter().any(|i| ist_vorbauwand(book, i.id)) {
        return Cow::Borrowed(doc);
    }
    let mut d = doc.clone();
    d.items.retain(|i| !ist_vorbauwand(book, i.id) && !(i.kind.is_opening() && ist_vorbauwand(book, i.host)));
    Cow::Owned(d)
}

/// Dächer, die im Geschoss des Wintergartens über ihm liegen oder in sein
/// Glasdach reichen. Ein Dachüberstand darüber mit Luft ist kein Hinweis.
pub(super) fn hinweise(doc: &Doc, book: &Book, w: &Wintergarten) -> Vec<String> {
    let Ok(m) = w.masse(doc, book) else { return Vec::new() };
    let ring = m.umriss();
    let grund = formen::aus(&ring);
    let steig = m.gefaelle(w.anschluss);
    // Oberkante des Glasdachs, die Profilhöhe lotrecht gemessen.
    let lotrecht = w.dicke * steig.hypot(1.);
    let oben = |p: Pt| w.anschluss - steig * m.flucht.lage(p)[1] + lotrecht;
    let mut out = Vec::new();
    for d in daecher(book) {
        if crate::baukoerper::dach::wand::ebene_von(book, d) != Some(m.flucht.ebene) {
            continue;
        }
        let ueber = formen::flaeche(&formen::schnitt(&grund, &formen::aus(&d.umriss)));
        if ueber > DECKT {
            out.push(format!(
                "Dach „{}“ überdeckt ihn auf {} m². Den Umriss des Dachs auf die Hauswände legen.",
                d.name,
                zahl(ueber, 2)
            ));
        }
        let tief = crate::baukoerper::dach::wand::eindringtiefe(d, &ring, oben);
        if tief > SCHNEIDET {
            out.push(format!(
                "Dach „{}“ schneidet das Glasdach bis zu {} cm tief. Überstand kürzen oder den Anschluss tiefer legen.",
                d.name,
                zahl(tief * 100., 0)
            ));
        }
    }
    out
}

/// Neue Hinweise nach einer Dachänderung, als Fortsetzung ihres Berichts.
pub(crate) fn dachhinweis(doc: &Doc, alt: &Book, neu: &Book) -> String {
    if neu.vorbauten.wintergaerten.is_empty() {
        return String::new();
    }
    let sammeln = |b: &Book| -> Vec<(String, String)> {
        auswerten(doc, b).into_iter().flat_map(|s| s.hinweise.into_iter().map(move |h| (s.name.clone(), h))).collect()
    };
    let bekannt = sammeln(alt);
    let neue = sammeln(neu).into_iter().filter(|x| !bekannt.contains(x));
    neue.map(|(name, h)| format!(" · Hinweis zu {name}: {h}")).collect()
}
