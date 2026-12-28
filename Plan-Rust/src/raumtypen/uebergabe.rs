//! Übergabe an Wohnungen und Einheiten (BIM-34). Dort entstehen Einheiten aus
//! Räumen. Dieses Modul nennt je Vorkommen die Räume, die es umschließt, mit
//! ihrem dauerhaften Schlüssel aus dem Raumbuch. Eigene Angaben zu Einheiten
//! führt es nicht.
use super::*;

/// Ein Vorkommen eines Raumtyps mit seinen Räumen.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // Die Felder liest BIM-34.
pub(crate) struct Raumvorkommen {
    pub vorkommen: u32,
    pub name: String,
    pub typ: u32,
    pub typname: String,
    pub geschoss: usize,
    /// Schlüssel im Raumbuch und lichte Fläche in m².
    pub raeume: Vec<(String, f64)>,
    pub abweichend: bool,
}

/// Alle Raumvorkommen von unten nach oben. Ein Raum gehört zum Vorkommen, wenn
/// es alle seine Wände umfasst. Ein Flur, der nur eine gemeinsame Wand hat,
/// zählt nicht dazu.
#[allow(dead_code)]
pub(crate) fn raumvorkommen(d: &Doc, b: &Book) -> Vec<Raumvorkommen> {
    let rt = &b.raumtypen;
    let mut out = Vec::new();
    for ix in 0..ebenen(b) {
        let token = b.identity.part("storey", ix);
        let hier: Vec<(&u32, &Vorkommen)> = rt.vorkommen.iter().filter(|(_, v)| v.geschoss == token).collect();
        if hier.is_empty() {
            continue;
        }
        let raeume: Vec<_> = crate::raeume::mit_oeffnung(plan(d, b, ix), b.house.as_ref(), ix)
            .into_iter()
            .filter(|r| r.innen)
            .collect();
        let punkte: Vec<Pt> = raeume.iter().map(|r| r.mitte).collect();
        let stellen = crate::raumdaten::stelle::stellen(d, b, ix, &punkte);
        for (id, v) in hier {
            let Some(typ) = rt.typen.get(&v.typ).filter(|t| t.art == Art::Raum) else { continue };
            let gebunden = |w: &u32| v.teile.values().any(|b| b.ziel == Ziel::Bauteil(*w));
            let (lo, hi) = typ.rahmen();
            let darin = |p: Pt| {
                let q = v.lage.zurueck(p);
                q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y
            };
            let eigene = raeume.iter().zip(&stellen).filter(|(r, _)| darin(r.mitte) && r.waende.iter().all(gebunden));
            out.push(Raumvorkommen {
                vorkommen: *id,
                name: v.name.clone(),
                typ: v.typ,
                typname: typ.name.clone(),
                geschoss: ix,
                raeume: eigene.filter_map(|(r, s)| Some((s.as_ref()?.schluessel.clone(), r.flaeche))).collect(),
                abweichend: v.abweichend(),
            });
        }
    }
    out
}
