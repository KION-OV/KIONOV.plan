//! Folgen einer Änderung in Heizlast, Analyse oder am Wintergarten.
//!
//! „Unbeheizt“ steht an der Zone, in der Heizlast und in den Randbedingungen
//! der Analyse. Es gilt die zuletzt geänderte Stelle. Wechseln alle Räume einer
//! Zone, wechselt die Zone. Wechselt nur ein Teil, verlassen diese Räume die
//! Zone und erscheinen als Raum ohne Zone, bis jemand sie neu zuordnet.
use super::Konditionierung;
use crate::detail::Book;

fn angaben(book: &Book, key: &str) -> [bool; 2] {
    [book.heizung.unbeheizt(key), book.analysis.unbeheizt(key)]
}

/// Läuft bei jeder Übernahme, nachdem Räume und Wintergärten nachgeführt sind.
pub(crate) fn nachfuehren(vorher: &Book, book: &mut Book) {
    if book.zonen.liste.is_empty() {
        return;
    }
    // Ein Auftrag für Zonen schreibt alle drei Stellen gleich. Dann weicht
    // hier nichts ab.
    let ids: Vec<u32> = book.zonen.liste.keys().copied().collect();
    for id in ids {
        let z = &book.zonen.liste[&id];
        let zone_kalt = !z.konditionierung.beheizt();
        let (mut gleich, mut anders) = (0, Vec::new());
        for (key, name) in z.raeume.iter().filter(|(k, _)| book.rooms.im_modell(k)) {
            let (damals, jetzt) = (angaben(vorher, key), angaben(book, key));
            let kalt = (0..2).find(|i| damals[*i] != jetzt[*i] && jetzt[*i] != zone_kalt).map(|i| jetzt[i]);
            match kalt {
                Some(kalt) => anders.push((key.clone(), name.clone(), kalt)),
                None => gleich += 1,
            }
        }
        if anders.is_empty() {
            continue;
        }
        if let Some(z) = book.zonen.liste.get_mut(&id) {
            if gleich == 0 {
                // A heating edit does not silently remove an existing cooling setpoint.
                z.konditionierung = match (zone_kalt, z.konditionierung.gekuehlt()) {
                    (true, true) => Konditionierung::BeheiztGekuehlt,
                    (true, false) => Konditionierung::Beheizt,
                    (false, true) => Konditionierung::Gekuehlt,
                    (false, false) => Konditionierung::Unbeheizt,
                };
            } else {
                for (key, ..) in &anders {
                    z.raeume.remove(key);
                }
            }
        }
        for (key, name, kalt) in anders {
            let name = if name.trim().is_empty() { "Raum" } else { name.trim() };
            book.heizung.unbeheizt_setzen(&key, name, kalt);
            if book.analysis.unbeheizt(&key) != kalt {
                book.analysis.unbeheizt_setzen(&key, kalt);
            }
        }
    }
}
