//! Führt die Vorkommen nach jeder Projektänderung nach. Eine direkte Änderung
//! an einem Bauteil wird zur bewussten Abweichung, ein gelöschtes Bauteil gilt
//! als entfernt. Verschiebt jemand alle Wände gemeinsam, wandert das Vorkommen.
use super::lesen::{abbilden, mischen, unterschiede, Blick};
use super::*;
use std::collections::HashMap;

/// `alt` ist der Projektstand vor der Änderung. Der Aufruf steht vor dem
/// Eintrag in den Verlauf, damit alles ein Rücknahmeschritt bleibt.
pub(crate) fn nachfuehren(alt: &Book, d: &Doc, book: &mut Book) {
    if book.raumtypen.is_empty() {
        return;
    }
    let mut rt = std::mem::take(&mut book.raumtypen);
    rt.geschosse_festlegen(book);
    rt.abgleichen(alt, Blick { d, b: book });
    book.raumtypen = rt;
}

/// Kopiert ein Geschoss des Gebäudes. `nummern` ordnet jedem Bauteil der
/// Vorlage seine Kopie zu.
pub(crate) fn geschoss_kopieren(book: &mut Book, von: usize, nach: usize, nummern: &HashMap<u32, u32>) {
    if book.raumtypen.is_empty() {
        return;
    }
    let quelle = book.identity.part("storey", von);
    let rt = &mut book.raumtypen;
    let vorlagen: Vec<(u32, Vorkommen)> =
        rt.vorkommen.iter().filter(|(_, v)| v.geschoss == quelle).map(|(k, v)| (*k, v.clone())).collect();
    let kopien: HashMap<u32, u32> = vorlagen.iter().map(|(k, _)| (*k, rt.neues_vorkommen())).collect();
    for (k, mut v) in vorlagen {
        v.geschoss = format!("{NEU}{nach}");
        for b in v.teile.values_mut() {
            let ziel = match &b.ziel {
                Ziel::Bauteil(id) => nummern.get(id).map(|n| Ziel::Bauteil(*n)),
                Ziel::Raum(id) => kopien.get(id).map(|n| Ziel::Raum(*n)),
                // Möbel und Innenausbau kopiert das Gebäude nicht mit.
                _ => None,
            };
            match ziel {
                Some(z) => b.ziel = z,
                None => *b = Bindung::entfernt(),
            }
        }
        rt.vorkommen.insert(kopien[&k], v);
    }
}

impl Raumtypen {
    fn abgleichen(&mut self, alt: &Book, b: Blick) {
        self.vorkommen.retain(|_, v| ebene(b.b, &v.geschoss).is_some());
        self.bauteiltypen(alt, b);
        // Räume vor den Geschossen, die sie enthalten.
        let art = |rt: &Self, id: &u32| rt.typen.get(&rt.vorkommen[id].typ).map_or(Art::Raum, |t| t.art);
        for stufe in [Art::Raum, Art::Geschoss] {
            let ids: Vec<u32> = self.vorkommen.keys().filter(|id| art(self, id) == stufe).copied().collect();
            for id in ids {
                match self.nachziehen(b, id) {
                    Some(v) => self.vorkommen.insert(id, v),
                    None => self.vorkommen.remove(&id),
                };
            }
        }
    }

    /// Ändert jemand einen Bauteiltyp, folgen die gekoppelten Bauteile. Der
    /// Raumtyp übernimmt die neuen Werte, statt überall Abweichungen zu melden.
    fn bauteiltypen(&mut self, alt: &Book, b: Blick) {
        let folgt: Felder =
            [Feld::Breite, Feld::Hoehe, Feld::Bruestung, Feld::Dicke, Feld::Aufbau, Feld::Ausstattung].into();
        let mut neu = Vec::new();
        for (tid, typ) in &self.typen {
            for (nr, teil) in &typ.teile {
                let Teil::Bauteil(t) = teil else { continue };
                let Some(bezug) = t.bauteiltyp.filter(|z| !alt.types.gleiche_definition(&b.b.types, z.nummer)) else { continue };
                let wert = self.von(*tid).find_map(|(_, v)| {
                    let bindung = v.teile.get(nr).filter(|b| !b.anschluss && b.eigen.is_empty())?;
                    let Ziel::Bauteil(id) = bindung.ziel else { return None };
                    b.b.types.zuordnung(id).filter(|z| z.0 == bezug.nummer)?;
                    self.lesen(b, v, *nr)
                });
                let Some(wert) = wert else { continue };
                let felder: Felder = unterschiede(teil, &wert).intersection(&folgt).copied().collect();
                if !felder.is_empty() {
                    neu.push((*tid, *nr, mischen(teil, Some(&wert), &felder)));
                }
            }
        }
        for (tid, nr, teil) in neu {
            if let Some(t) = self.typen.get_mut(&tid) {
                t.teile.insert(nr, teil);
            }
        }
    }

    fn lesen(&self, b: Blick, v: &Vorkommen, nr: u32) -> Option<Teil> {
        b.teil(self, self.typen.get(&v.typ)?, v, ebene(b.b, &v.geschoss)?, nr)
    }

    /// Neuer Stand eines Vorkommens. `None`, wenn nichts davon übrig ist.
    fn nachziehen(&self, b: Blick, id: u32) -> Option<Vorkommen> {
        let mut v = self.vorkommen.get(&id)?.clone();
        let typ = self.typen.get(&v.typ)?;
        let ix = ebene(b.b, &v.geschoss)?;
        if typ.art == Art::Raum {
            if let Some(neu) = self.verschoben(b, &v, typ, ix) {
                v.lage.ursprung = neu;
            }
        }
        let nummern: Vec<u32> = v.teile.keys().copied().collect();
        for nr in nummern {
            let soll = typ.teile.get(&nr)?;
            let bindung = &v.teile[&nr];
            if bindung.ziel == Ziel::Fehlt {
                continue;
            }
            let ist = b.teil(self, typ, &v, ix, nr);
            let neu = match (ist, bindung.anschluss) {
                (Some(_), true) => continue,
                (Some(ist), false) => {
                    let mut n = bindung.clone();
                    n.eigen.extend(unterschiede(soll, &ist));
                    n
                }
                (None, _) => ersatz(b, &v, ix, soll).unwrap_or_else(Bindung::entfernt),
            };
            v.teile.insert(nr, neu);
        }
        let fehlt = |b: &Bindung| b.ziel == Ziel::Fehlt;
        let eigene = v.teile.values().any(|b| !b.anschluss && !fehlt(b));
        (eigene || !v.teile.values().any(fehlt)).then_some(v)
    }

    /// Neuer Ursprung, wenn alle eigenen Wände um dasselbe Maß gewandert sind
    /// und die übrigen Wände dort noch passen.
    fn verschoben(&self, b: Blick, v: &Vorkommen, typ: &Typ, ix: usize) -> Option<Pt> {
        let mut weg: Option<Pt> = None;
        for (nr, bindung) in &v.teile {
            let soll = typ.teile.get(nr).filter(|t| t.wand()).and_then(Teil::item);
            let (Some(soll), Ziel::Bauteil(id)) = (soll, &bindung.ziel) else { continue };
            if bindung.anschluss || bindung.eigen.contains(&Feld::Lage) {
                continue;
            }
            let ist = finde(plan(b.d, b.b, ix), *id)?;
            let da = abbilden(soll, v.lage.gespiegelt, |p| v.lage.punkt(p));
            let (d, e) = (ist.a - da.a, ist.b - da.b);
            if d.dist(e) > TOL || weg.is_some_and(|w| w.dist(d) > TOL) {
                return None;
            }
            weg = Some(d);
        }
        let weg = weg.filter(|w| w.dist(Pt::default()) > TOL)?;
        let ursprung = v.lage.ursprung + weg;
        let neu = Lage { ursprung, ..v.lage };
        for (nr, bindung) in v.teile.iter().filter(|(_, b)| b.anschluss) {
            let soll = typ.teile.get(nr).filter(|t| t.wand()).and_then(Teil::item);
            let (Some(soll), Ziel::Bauteil(id)) = (soll, &bindung.ziel) else { continue };
            let ist = finde(plan(b.d, b.b, ix), *id)?;
            if !auf(ist, &abbilden(soll, neu.gespiegelt, |p| neu.punkt(p))) {
                return None;
            }
        }
        Some(ursprung)
    }
}

/// Liegt die Achse `soll` auf der Wand `da`?
fn auf(da: &Item, soll: &Item) -> bool {
    let (u, l) = (richtung(da), da.a.dist(da.b));
    da.kind == Kind::Wall
        && [soll.a, soll.b].into_iter().all(|p| {
            let t = skalar(p - da.a, u);
            (da.a + u * t).dist(p) <= TOL && t >= -TOL && t <= l + TOL
        })
}
/// Wurde eine Wand geteilt oder ersetzt, schließt das Vorkommen an die neue an.
fn ersatz(b: Blick, v: &Vorkommen, ix: usize, soll: &Teil) -> Option<Bindung> {
    let i = soll.item().filter(|_| soll.wand())?;
    let da = abbilden(i, v.lage.gespiegelt, |p| v.lage.punkt(p));
    let w = plan(b.d, b.b, ix).items.iter().find(|w| auf(w, &da))?;
    Some(Bindung { ziel: Ziel::Bauteil(w.id), anschluss: true, eigen: Felder::new() })
}
