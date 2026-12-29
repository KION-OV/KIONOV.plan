//! Zuordnung von IFC-GlobalIds zu Bauteilen des offenen Projekts. Die Kennung
//! wird wie im IFC-Export aus Projektkennung, Klasse und Objektschlüssel
//! gebildet. Nicht gefundene Kennungen bleiben im Paket und werden angezeigt.
use super::V3;
use crate::{
    app::{find, Plan},
    detail::Book,
    kern::{Doc, Kind},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ort {
    pub ebene: usize,
    /// Nur Wände, Öffnungen, Leuchten und Luftauslässe sind im Plan wählbar.
    pub id: Option<u32>,
    pub name: String,
    /// Mitte in IFC-Koordinaten.
    pub mitte: Option<V3>,
}
fn klasse(k: Kind) -> Option<(&'static str, &'static str)> {
    Some(match k {
        Kind::Wall => ("WALL", "Wand"),
        Kind::Window => ("WINDOW", "Fenster"),
        Kind::Door => ("DOOR", "Tür"),
        Kind::Light => ("LIGHTFIXTURE", "Leuchte"),
        Kind::Air => ("AIRTERMINAL", "Luftauslass"),
        Kind::Line | Kind::Circle | Kind::Dim => return None,
    })
}
pub(super) fn kennung(b: &Book, art: &str, schluessel: &str) -> String {
    crate::ifc::global_id(&b.meta.uid, art, &b.identity.key(schluessel))
}
pub(super) fn zuordnen(d: &Doc, b: &Book, gesucht: &BTreeSet<String>) -> BTreeMap<String, Ort> {
    let mut treffer = BTreeMap::new();
    if gesucht.is_empty() {
        return treffer;
    }
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    let mut merken = |guid: String, ort: Ort| {
        if gesucht.contains(&guid) {
            treffer.insert(guid, ort);
        }
    };
    let grob = |ebene: usize, name: String| Ort {
        ebene,
        id: None,
        name,
        mitte: None,
    };
    for ix in 0..ebenen {
        let geschoss = b.level_name(ix);
        merken(
            kennung(b, "BUILDINGSTOREY", &format!("storey/{ix}")),
            grob(ix, format!("Geschoss {geschoss}")),
        );
        let z = b.house.as_ref().map_or(0., |h| h.z(ix));
        for i in &b.house.as_ref().map_or(d, |h| h.doc(d, ix)).items {
            let Some((art, name)) = klasse(i.kind) else {
                continue;
            };
            let m = (i.a + i.b) * 0.5;
            merken(
                kennung(b, art, &format!("item/{}", i.id)),
                Ort {
                    ebene: ix,
                    id: Some(i.id),
                    name: format!("{name} {} · {geschoss}", i.id),
                    mitte: Some([m.x, -m.y, z + i.sill + i.height * 0.5]),
                },
            );
        }
    }
    if let Some(h) = &b.house {
        for ix in 0..ebenen {
            merken(
                kennung(b, "SLAB", &format!("slab/{ix}")),
                grob(ix, format!("Decke {}", b.level_name(ix))),
            );
        }
        merken(
            kennung(b, "ROOF", "roof"),
            grob(ebenen.saturating_sub(1), "Dach".into()),
        );
        for s in &h.stairs {
            merken(
                kennung(b, "STAIR", &format!("stair/{}", s.kennung().schluessel())),
                grob(s.lower, format!("{} ab {}", s.kennung().wort(), b.level_name(s.lower))),
            );
        }
    }
    treffer
}
impl Plan {
    /// GlobalId und Bezeichnung des gewählten Bauteils.
    pub(super) fn bcf_auswahl(&self) -> Option<(String, String)> {
        let i = find(self.current(), self.sel?)?;
        let (art, name) = klasse(i.kind)?;
        Some((
            kennung(&self.book, art, &format!("item/{}", i.id)),
            format!("{name} {}", i.id),
        ))
    }
}
