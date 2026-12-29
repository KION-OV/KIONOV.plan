//! Kopien außerhalb der Raumtypen: ein ganzes Geschoss oder eine Gruppe von
//! Bauteilen. Möbel, Innenausbau, Stützen und Träger gehen mit, ein kopiertes
//! Zimmer bleibt ein Vorkommen seines Typs.
use super::*;
use crate::gelaende::contains_path;
use std::collections::HashMap;

/// Welches Bauteil des Vorbilds zu welcher Kopie wurde.
type Paare = BTreeMap<Ziel, Ziel>;

fn bauteil(paare: &Paare, id: u32) -> Option<u32> {
    match paare.get(&Ziel::Bauteil(id)) {
        Some(Ziel::Bauteil(n)) => Some(*n),
        _ => None,
    }
}

/// Stürze stehen an der Wand unter der Nummer ihrer Öffnung.
fn stuerze(book: &mut Book, paare: &Paare) {
    for ziel in paare.values() {
        let Ziel::Bauteil(wand) = ziel else { continue };
        let Some(spec) = book.walls.get_mut(wand) else { continue };
        let Some(alt) = spec.lintels.take() else { continue };
        let neu: BTreeMap<_, _> = alt.iter().filter_map(|(id, mm)| Some((bauteil(paare, *id)?, *mm))).collect();
        spec.lintels = (!neu.is_empty()).then(|| Box::new(neu));
    }
}
/// BIM-47: Glastrennwände nehmen ihr Raster mit.
fn glasraster(book: &mut Book, paare: &Paare) {
    for (von, nach) in paare {
        if let (Ziel::Bauteil(von), Ziel::Bauteil(nach)) = (von, nach) {
            book.glaswaende.kopieren(*von, *nach);
        }
    }
}
fn moebel(book: &mut Book, paare: &mut Paare, quelle: &str, ziel: &str, delta: Pt, waehlen: impl Fn(&Piece) -> bool) {
    let vorbild: Vec<Piece> =
        book.volumes.furniture.iter().filter(|m| m.level == quelle && waehlen(m)).cloned().collect();
    for m in vorbild {
        let neu = m.an_stelle(crate::baukoerper::uid(), ziel.to_owned(), m.mitte() + delta, m.winkel());
        paare.insert(Ziel::Moebel(m.id.clone()), Ziel::Moebel(neu.id.clone()));
        book.volumes.furniture.push(neu);
    }
}
fn ausbau(book: &mut Book, paare: &mut Paare, von: usize, nach: usize, delta: Pt, waehlen: impl Fn(&Ort) -> bool) {
    let vorbild: Vec<_> = book.ausbau.auf_ebene(von).filter(|a| waehlen(&a.ort)).cloned().collect();
    for mut a in vorbild {
        // Ohne ihre Wände hätte die Bekleidung keinen Träger.
        let Some(waende) = a.waende.iter().map(|w| bauteil(paare, *w)).collect::<Option<Vec<_>>>() else { continue };
        let ort = match a.ort {
            Ort::Raum { punkt } => Ort::Raum { punkt: punkt + delta },
            Ort::Bereich { kontur } => Ort::Bereich { kontur: kontur.into_iter().map(|p| p + delta).collect() },
        };
        for r in &mut a.revision {
            r.punkt = r.punkt + delta;
        }
        a.verlegung = a.verlegung.map(|v| v.bewegt(|p| p + delta, |w| w));
        let id = book.ausbau.naechste_id();
        paare.insert(Ziel::Ausbau(a.id), Ziel::Ausbau(id));
        book.ausbau.liste.insert(id, crate::ausbau::Ausbau { id, ebene: nach, ort, waende, ..a });
    }
}
fn tragwerk(book: &mut Book, paare: &mut Paare, von: usize, nach: usize, delta: Pt, waehlen: impl Fn(&Ziel) -> bool) {
    let t = &mut book.tragwerk;
    let stuetzen: Vec<Stuetze> =
        t.stuetzen.values().filter(|s| s.ebene == von && waehlen(&Ziel::Stuetze(s.id))).cloned().collect();
    for s in stuetzen {
        let id = t.naechste_stuetze();
        paare.insert(Ziel::Stuetze(s.id), Ziel::Stuetze(id));
        t.stuetzen.insert(id, Stuetze { id, ebene: nach, fuss: s.fuss + delta, ..s });
    }
    let traeger: Vec<Traeger> =
        t.traeger.values().filter(|s| s.ebene == von && waehlen(&Ziel::Traeger(s.id))).cloned().collect();
    for s in traeger {
        let id = t.naechster_traeger();
        let stuetze = |nr: Option<u32>| match paare.get(&Ziel::Stuetze(nr?)) {
            Some(Ziel::Stuetze(n)) => Some(*n),
            _ => None,
        };
        let (anfang, ende) = (stuetze(s.von), stuetze(s.bis));
        paare.insert(Ziel::Traeger(s.id), Ziel::Traeger(id));
        t.traeger.insert(id, Traeger { id, ebene: nach, a: s.a + delta, b: s.b + delta, von: anfang, bis: ende, ..s });
    }
}
/// Wandfüße, Stromkreise und Leitungen gehen mit den Vorkommen.
fn angaben(book: &mut Book, paare: &mut Paare, vorlagen: &[(u32, Vorkommen)], nach: usize, delta: Pt) {
    let mut punkte = Vec::new();
    for b in vorlagen.iter().flat_map(|(_, v)| v.teile.values()).filter(|b| !b.anschluss) {
        match &b.ziel {
            Ziel::Bauteil(id) => {
                let Some(neu) = bauteil(paare, *id) else { continue };
                if let Some(f) = book.feet.get(id).copied() {
                    book.feet.insert(neu, f);
                }
                if let Some(k) = book.tech.kreis(*id, |p| p, false) {
                    book.tech.kreis_setzen(neu, Some(&k), |p| p + delta, false);
                }
            }
            Ziel::Netzpunkt(id) => punkte.push(*id),
            _ => {}
        }
    }
    let (neu, strecken) = book.network.kopieren(&punkte, nach, delta, |id| bauteil(paare, id));
    paare.extend(neu.into_iter().map(|(a, n)| (Ziel::Netzpunkt(a), Ziel::Netzpunkt(n))));
    paare.extend(strecken.into_iter().map(|(a, n)| (Ziel::Leitung(a), Ziel::Leitung(n))));
}
/// Trägt die kopierten Vorkommen ein.
fn eintragen(book: &mut Book, paare: &mut Paare, vorlagen: Vec<(u32, Vorkommen)>, mut anpassen: impl FnMut(&Raumtypen, &mut Vorkommen)) {
    let rt = &mut book.raumtypen;
    let nummern: HashMap<u32, u32> = vorlagen.iter().map(|(k, _)| (*k, rt.neues_vorkommen())).collect();
    paare.extend(nummern.iter().map(|(a, n)| (Ziel::Raum(*a), Ziel::Raum(*n))));
    for (k, mut v) in vorlagen {
        for b in v.teile.values_mut() {
            if let Some(z) = paare.get(&b.ziel) {
                b.ziel = z.clone();
                continue;
            }
            *b = match &b.ziel {
                Ziel::Fehlt => b.clone(),
                // Die Wand steht dort vielleicht schon. Der Abgleich sucht sie.
                Ziel::Bauteil(_) if b.anschluss => Bindung { ziel: Ziel::Bauteil(0), ..b.clone() },
                // Über einem kopierten Geschoss liegt noch keines.
                Ziel::Treppe(_) | Ziel::Schacht(_) => Bindung::offen(),
                _ if b.anschluss => Bindung::offen(),
                _ => Bindung::entfernt(),
            };
        }
        anpassen(rt, &mut v);
        rt.vorkommen.insert(nummern[&k], v);
    }
}

/// Kopiert, was zu einem Geschoss gehört. `nummern` ordnet jedem Bauteil der
/// Zeichnung seine Kopie zu.
pub(crate) fn geschoss(book: &mut Book, von: usize, nach: usize, nummern: &HashMap<u32, u32>) {
    let quelle = book.identity.part("storey", von);
    let ziel = format!("{NEU}{nach}");
    let mut paare: Paare = nummern.iter().map(|(a, n)| (Ziel::Bauteil(*a), Ziel::Bauteil(*n))).collect();
    stuerze(book, &paare);
    glasraster(book, &paare);
    moebel(book, &mut paare, &quelle, &ziel, Pt::default(), |_| true);
    ausbau(book, &mut paare, von, nach, Pt::default(), |_| true);
    tragwerk(book, &mut paare, von, nach, Pt::default(), |_| true);
    let da = book.raumtypen.vorkommen.iter().filter(|(_, v)| v.geschoss == quelle);
    let vorlagen: Vec<(u32, Vorkommen)> = da.map(|(k, v)| (*k, v.clone())).collect();
    angaben(book, &mut paare, &vorlagen, nach, Pt::default());
    eintragen(book, &mut paare, vorlagen, |_, v| v.geschoss.clone_from(&ziel));
}

/// Eine Gruppe von Bauteilen des aktiven Geschosses wurde um `delta` versetzt
/// kopiert. Räume, deren Wände alle dabei sind, nehmen ihren Inhalt mit. Ein
/// Vorkommen, dessen Wände und Öffnungen alle dabei sind, wird mitkopiert.
pub(crate) fn gruppe(book: &mut Book, alt: &Doc, delta: Pt, ids: &BTreeMap<u32, u32>) {
    let ix = book.index();
    let token = book.identity.part("storey", ix);
    let mut paare: Paare = ids.iter().map(|(a, n)| (Ziel::Bauteil(*a), Ziel::Bauteil(*n))).collect();
    stuerze(book, &paare);
    glasraster(book, &paare);
    let ganz = |v: &Vorkommen| {
        let mut eigene = v.teile.values().filter(|b| !b.anschluss).filter_map(|b| match b.ziel {
            Ziel::Bauteil(id) => Some(id),
            _ => None,
        });
        eigene.clone().next().is_some() && eigene.all(|id| ids.contains_key(&id))
    };
    let rt = &book.raumtypen;
    let da = rt.vorkommen.iter().filter(|(_, v)| v.geschoss == token && ganz(v));
    let raeume = da.filter(|(_, v)| rt.typen.get(&v.typ).is_some_and(|t| t.art == Art::Raum));
    let vorlagen: Vec<(u32, Vorkommen)> = raeume.map(|(k, v)| (*k, v.clone())).collect();
    let mit: BTreeSet<Ziel> =
        vorlagen.iter().flat_map(|(_, v)| v.teile.values().filter(|b| !b.anschluss).map(|b| b.ziel.clone())).collect();
    let innen: Vec<Vec<Pt>> = crate::raeume::im_modell(alt, book)
        .into_iter()
        .filter(|r| r.innen && r.waende.iter().all(|w| ids.contains_key(w)))
        .map(|r| r.punkte)
        .collect();
    let darin = |p: Pt| innen.iter().any(|r| contains_path(r, &[p]));
    moebel(book, &mut paare, &token, &token, delta, |m| darin(m.mitte()) || mit.contains(&Ziel::Moebel(m.id.clone())));
    ausbau(book, &mut paare, ix, ix, delta, |o| match o {
        Ort::Raum { punkt } => darin(*punkt),
        Ort::Bereich { kontur } => kontur.iter().all(|p| darin(*p)),
    });
    tragwerk(book, &mut paare, ix, ix, delta, |z| mit.contains(z));
    anlagen(book, &mut paare, &mit, ix, delta);
    angaben(book, &mut paare, &vorlagen, ix, delta);
    eintragen(book, &mut paare, vorlagen, |rt, v| {
        v.lage.ursprung = v.lage.ursprung + delta;
        v.name = rt.freier_name(v.typ);
    });
}
/// Treppen und Schächte der kopierten Vorkommen. Passt ein Schacht dort nicht,
/// bleibt er im neuen Vorkommen offen.
fn anlagen(book: &mut Book, paare: &mut Paare, mit: &BTreeSet<Ziel>, ix: usize, delta: Pt) {
    use crate::{erschliessung::Auftrag as Schachtauftrag, treppe::Kennung};
    for z in mit {
        match z {
            Ziel::Treppe(nr) => {
                let Some(h) = &mut book.house else { continue };
                let Some(s) = h.treppe(Kennung { lower: ix, nr: *nr }).cloned() else { continue };
                let mut n = weitere::treppe_abbilden(&s, false, |p| p + delta);
                n.nr = h.freie_nr(ix);
                paare.insert(z.clone(), Ziel::Treppe(n.nr));
                h.set_stair(Kennung { lower: ix, nr: n.nr }, Some(n));
            }
            Ziel::Schacht(id) => {
                let Some(s) = book.erschliessung.schaechte.get(id) else { continue };
                let angabe = weitere::schacht_abbilden(&s.angabe, 0, |p| p + delta);
                let Ok(e) = (Schachtauftrag::Schacht { bauteil: None, angabe }).anwenden(book) else { continue };
                e.eintragen(book);
                if let Some(neu) = book.erschliessung.schaechte.keys().next_back() {
                    paare.insert(z.clone(), Ziel::Schacht(*neu));
                }
            }
            _ => {}
        }
    }
}

/// Ersetzt vorläufige Bezüge durch dauerhafte Kennungen, sobald diese
/// vergeben sind. Liefert Hinweise zu Anschlüssen ohne eindeutige Wandseite.
pub(crate) fn festlegen(d: &Doc, book: &mut Book) -> Vec<String> {
    for i in 0..book.volumes.furniture.len() {
        let ix = book.volumes.furniture[i].level.strip_prefix(NEU).and_then(|n| n.parse::<usize>().ok());
        if let Some(ix) = ix {
            book.volumes.furniture[i].level = book.identity.part("storey", ix);
        }
    }
    let mut netz = std::mem::take(&mut book.network);
    let frei = netz.festlegen(d, book);
    book.network = netz;
    let satz = |n: String| format!("{n} sitzt an keiner eindeutigen Wandseite und bleibt als freier Punkt im Netz.");
    frei.into_iter().map(satz).collect()
}
