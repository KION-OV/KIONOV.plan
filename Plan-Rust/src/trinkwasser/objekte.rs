//! Abgleich der Sanitärobjekte aus der Möblierung mit den Entnahmestellen.
//! Vorschläge werden nur genannt, nie selbst zugeordnet.
use super::Netz;
use crate::detail::Book;
use crate::moebel::{sanitaerobjekte, Sanitaerobjekt};
use std::collections::{BTreeMap, BTreeSet};

/// Größter Abstand im Grundriss in m, bis zu dem eine Entnahmestelle als
/// möglicher Anschluss gilt. Reine Plausibilitätsgrenze der Zuordnung.
pub(super) const NAEHE: f64 = 1.;

/// Strangnummer und Punkt.
pub(super) type Stelle = (u16, u32);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Abgleich {
    pub objekt: Sanitaerobjekt,
    pub stellen: Vec<Stelle>,
    /// Einzige freie Entnahmestelle in der Nähe.
    pub vorschlag: Option<Stelle>,
}

/// Zuordnung je Entnahmestelle. Die eigene Angabe geht vor, danach gilt der
/// gebundene Spülenanschluss aus dem Leitungsnetz.
pub(super) fn zuordnung(b: &Book, netze: &BTreeMap<u16, Netz>) -> BTreeMap<Stelle, String> {
    let mut out = BTreeMap::new();
    for (nr, n) in netze {
        let angaben = b.trinkwasser.straenge.get(nr);
        for (id, p) in n.entnahmen() {
            let eigene = angaben
                .and_then(|a| a.entnahmen.get(&id))
                .and_then(|a| a.objekt.as_ref());
            if let Some(o) = eigene.or(p.objekt.as_ref()) {
                out.insert((*nr, id), o.clone());
            }
        }
    }
    out
}

pub(crate) fn abgleichen(b: &Book, netze: &BTreeMap<u16, Netz>) -> Vec<Abgleich> {
    let fest = zuordnung(b, netze);
    let objekte = sanitaerobjekte(b);
    let offen: BTreeSet<&str> = objekte
        .iter()
        .filter(|o| !fest.values().any(|v| *v == o.id))
        .map(|o| o.id.as_str())
        .collect();
    objekte
        .iter()
        .map(|o| {
            let stellen: Vec<Stelle> = fest
                .iter()
                .filter(|(_, v)| **v == o.id)
                .map(|(s, _)| *s)
                .collect();
            let nah: Vec<Stelle> = netze
                .iter()
                .flat_map(|(nr, n)| n.entnahmen().map(move |(id, p)| ((*nr, id), p)))
                .filter(|(s, p)| {
                    stellen.is_empty()
                        && !fest.contains_key(s)
                        && p.geschoss == o.ix
                        && o.abstand(p.ort) <= NAEHE
                        // Nur eindeutig, wenn kein anderes offenes Objekt gleich nah liegt.
                        && !objekte.iter().any(|x| {
                            x.id != o.id
                                && offen.contains(x.id.as_str())
                                && x.ix == o.ix
                                && x.abstand(p.ort) <= o.abstand(p.ort)
                        })
                })
                .map(|(s, _)| s)
                .collect();
            Abgleich {
                objekt: o.clone(),
                stellen,
                vorschlag: (nah.len() == 1).then(|| nah[0]),
            }
        })
        .collect()
}

/// Offene Punkte der Zuordnung als Text.
pub(super) fn meldungen(b: &Book, netze: &BTreeMap<u16, Netz>) -> Vec<String> {
    let mut out = Vec::new();
    for a in abgleichen(b, netze) {
        let ort = b.level_name(a.objekt.ix);
        if a.stellen.is_empty() {
            let mut t = format!("{} in {ort} ohne Entnahmestelle.", a.objekt.art);
            if let Some((nr, id)) = a.vorschlag {
                t.push_str(&format!(" Möglich ist Punkt {id} in Trinkwasser {nr:02}."));
            }
            out.push(t);
        }
        for (nr, id) in &a.stellen {
            let Some(p) = netze.get(nr).and_then(|n| n.punkte.get(id)) else {
                continue;
            };
            let abstand = a.objekt.abstand(p.ort);
            if p.geschoss != a.objekt.ix || abstand > NAEHE {
                out.push(format!(
                    "Entnahmestelle {id} liegt nicht mehr bei {} in {ort}.",
                    a.objekt.art
                ));
            }
        }
    }
    let vorhanden: BTreeSet<String> = sanitaerobjekte(b).into_iter().map(|o| o.id).collect();
    for ((nr, id), o) in zuordnung(b, netze) {
        if !vorhanden.contains(&o) {
            out.push(format!(
                "Entnahmestelle {id} in Trinkwasser {nr:02} verweist auf ein entferntes Sanitärobjekt."
            ));
        }
    }
    out
}
