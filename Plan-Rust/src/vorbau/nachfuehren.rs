//! Folgen von Planänderungen: Bodenplatte und Stützen gehen mit, die Angabe
//! beheizt oder unbeheizt gilt überall gleich.
use super::geometrie::{bauteil, grundriss};
use super::vorgang::{stuetzen_setzen, stuetzenlage};
use super::*;
use crate::raumdaten::auftrag::{Angabe, Auftrag, Bezug};

/// Raum eines Wintergartens im Plan.
pub(super) struct Raumbezug {
    pub key: String,
    pub name: String,
}
pub(super) fn raum(doc: &Doc, book: &Book, w: &Wintergarten) -> Option<Raumbezug> {
    let (ix, _) = bauteil(doc, book, w.waende[1])?;
    let raeume = crate::raeume::mit_oeffnung(grundriss(doc, book, ix), book.house.as_ref(), ix);
    let i = raeume.iter().position(|r| w.waende.iter().all(|x| r.waende.contains(x)))?;
    let s = crate::raumdaten::stamps(book, ix, &raeume).into_iter().nth(i)?;
    Some(Raumbezug { key: s.key, name: s.info.name })
}

/// Was Heizlast und Analyse zu einem Raum sagen.
fn angaben(book: &Book, key: &str) -> [bool; 2] {
    [book.heizung.unbeheizt(key), book.analysis.unbeheizt(key)]
}

/// Läuft bei jeder Übernahme, nachdem die Räume neu zugeordnet sind.
pub(crate) fn nachfuehren(vorher_doc: &Doc, vorher: &Book, doc: &Doc, book: &mut Book) {
    if book.vorbauten.is_empty() {
        return;
    }
    for w in book.vorbauten.wintergaerten.clone() {
        // Wer alle drei Wände löscht, meint den ganzen Wintergarten.
        if w.waende.iter().all(|x| bauteil(doc, book, *x).is_none()) {
            book.volumes.bodies.retain(|b| b.id != w.platte);
            book.vorbauten.wintergaerten.retain(|x| x.id != w.id);
            if let Some(r) = raum(vorher_doc, vorher, &w) {
                book.rooms.vergessen(&r.key);
                book.heizung.raum_vergessen(&r.key);
                book.analysis.unbeheizt_setzen(&r.key, false);
            }
            continue;
        }
        if let Ok(m) = w.masse(doc, book) {
            let ring = m.umriss();
            if let Some(b) = book.volumes.bodies.iter_mut().find(|b| b.id == w.platte) {
                let gleich =
                    b.ring.len() == ring.len() && ring.iter().all(|p| b.ring.iter().any(|q| q.dist(*p) < 1e-6));
                if !gleich {
                    b.ring = ring;
                }
            }
        }
        benennen(vorher, doc, book, &w);
        beheizung(vorher_doc, vorher, doc, book, &w);
    }
    for v in book.vorbauten.vordaecher.clone() {
        if v.tragart.stuetzen().iter().any(|id| !book.tragwerk.stuetzen.contains_key(id)) {
            continue;
        }
        let alt = vorher.vorbauten.vordach(&v.id).and_then(|x| stuetzenlage(vorher_doc, vorher, x));
        let neu = stuetzenlage(doc, book, &v);
        // Von Hand versetzte Stützen bleiben, solange das Vordach bleibt.
        if alt.is_some() && neu.is_some() && alt != neu {
            // Passt eine Stütze nicht mehr, meldet das die Auswertung.
            let mut b = book.clone();
            let passt = stuetzen_setzen(doc, &mut b, &v.id)
                .and_then(|_| b.tragwerk.pruefe(&crate::stuetze::Hoehen::aus(&b)));
            if passt.is_ok() {
                *book = b;
            }
        }
    }
}

/// Der neue Raum heißt wie sein Wintergarten. Später folgt der Name nur, solange
/// ihn niemand im Raumbuch geändert hat. Der Eintrag hängt an den Kennungen der
/// Wände, deshalb entsteht er erst hier.
fn benennen(vorher: &Book, doc: &Doc, book: &mut Book, w: &Wintergarten) {
    let Some(r) = raum(doc, book, w) else { return };
    let Some((ebene, _)) = bauteil(doc, book, w.wand) else { return };
    let alt = vorher.vorbauten.wintergarten(&w.id);
    let folgt = match alt {
        None => r.name.trim().is_empty(),
        Some(a) => a.name != w.name && r.name == a.name,
    };
    if !folgt {
        return;
    }
    let angabe = Angabe {
        name: Some(w.name.clone()),
        nutzung: alt.is_none().then(|| "Wintergarten".into()),
        ..Angabe::neu(ebene, Bezug::Schluessel(r.key))
    };
    // Ohne gültigen Eintrag behält der Raum seine Nummer.
    let neu = Auftrag::Benennen { raeume: vec![angabe] }.anwenden(doc, book);
    if let Ok((rooms, _)) = neu {
        book.rooms = rooms;
    }
}

/// Dieselbe Angabe steht am Wintergarten, in der Heizlast und in den
/// Randbedingungen der Analyse. Es gilt die zuletzt geänderte Stelle.
fn beheizung(vorher_doc: &Doc, vorher: &Book, doc: &Doc, book: &mut Book, w: &Wintergarten) {
    let Some(neu) = raum(doc, book, w) else { return };
    let alt = vorher.vorbauten.wintergarten(&w.id);
    let key = alt.and_then(|a| raum(vorher_doc, vorher, a)).map(|r| r.key);
    if let Some(k) = key.as_ref().filter(|k| **k != neu.key) {
        book.heizung.umschluesseln(k, &neu.key);
        if book.analysis.unbeheizt(k) {
            book.analysis.unbeheizt_setzen(k, false);
            book.analysis.unbeheizt_setzen(&neu.key, true);
        }
    }
    let jetzt = angaben(book, &neu.key);
    let damals = key.as_ref().map(|k| angaben(vorher, k));
    let gilt = match (alt, damals) {
        (Some(a), _) if a.beheizt != w.beheizt => w.beheizt,
        (Some(_), Some(d)) => match (0..2).find(|i| jetzt[*i] != d[*i]) {
            Some(i) => Some(!jetzt[i]),
            None => w.beheizt,
        },
        // Neu angebaut: Die Angabe am Wintergarten zählt, sonst eine schon
        // vorhandene zum Raum.
        _ => w.beheizt.or(jetzt.contains(&true).then_some(false)),
    };
    if gilt != w.beheizt {
        if let Some(x) = book.vorbauten.wintergaerten.iter_mut().find(|x| x.id == w.id) {
            x.beheizt = gilt;
        }
    }
    let kalt = gilt == Some(false);
    if jetzt[0] != kalt {
        let name = if neu.name.trim().is_empty() { w.name.trim() } else { neu.name.trim() };
        book.heizung.unbeheizt_setzen(&neu.key, name, kalt);
    }
    if jetzt[1] != kalt {
        book.analysis.unbeheizt_setzen(&neu.key, kalt);
    }
}
