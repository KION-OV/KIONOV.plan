//! Vorkommen als Gruppen für den IFC-Export. Jede Gruppe nennt ihre eigenen
//! Bauteile, eine gemeinsame Wand steht nur beim Vorkommen, dem sie gehört.
use super::*;

pub(crate) struct Gruppe {
    pub id: u32,
    pub name: String,
    pub lage: Lage,
    /// Bewusste Abweichungen vom Typ, leer ohne.
    pub abweichungen: Vec<String>,
    /// Schlüssel der Bauteile im Export. Endet einer auf `/`, gilt er für alle
    /// Abschnitte darunter, etwa die Geschosse eines Schachts.
    pub bauteile: Vec<String>,
    /// Räume eines Geschosstyps, wieder als Vorkommen.
    pub raeume: Vec<u32>,
}
pub(crate) struct Typgruppe {
    pub nr: u32,
    pub name: String,
    pub art: &'static str,
    pub vorkommen: Vec<Gruppe>,
}

fn schluessel(ix: Option<usize>, ziel: &Ziel) -> Vec<String> {
    match ziel {
        Ziel::Bauteil(id) => vec![format!("item/{id}")],
        Ziel::Moebel(id) => vec![format!("furniture/{id}")],
        Ziel::Stuetze(id) => vec![format!("column/{id}")],
        Ziel::Traeger(id) => vec![format!("beam/{id}")],
        Ziel::Ausbau(id) => vec![format!("ausbau/{id}")],
        Ziel::Schacht(id) => vec![format!("shaft/{id}/"), format!("lift/{id}")],
        Ziel::Treppe(nr) => {
            let kennung = ix.map(|lower| crate::treppe::Kennung { lower, nr: *nr }.schluessel());
            kennung.map(|k| format!("stair/{k}")).into_iter().collect()
        }
        // Netzpunkte und Leitungen stehen in ihrer Anlage.
        _ => Vec::new(),
    }
}

/// Raumtypen zuerst, damit ein Geschosstyp auf ihre Vorkommen verweisen kann.
pub(crate) fn gruppen(b: &Book) -> Vec<Typgruppe> {
    let rt = &b.raumtypen;
    let mut typen: Vec<(&u32, &Typ)> = rt.typen.iter().collect();
    typen.sort_by_key(|(nr, t)| (t.art == Art::Geschoss, **nr));
    let gruppe = |(id, v): (u32, &Vorkommen)| {
        let ix = ebene(b, &v.geschoss);
        let eigene = || v.teile.values().filter(|b| !b.anschluss);
        Gruppe {
            id,
            name: v.name.clone(),
            lage: v.lage,
            abweichungen: rt.abweichungen(id).into_iter().map(|(_, t)| t).collect(),
            bauteile: eigene().flat_map(|b| schluessel(ix, &b.ziel)).collect(),
            raeume: eigene().filter_map(|b| if let Ziel::Raum(id) = b.ziel { Some(id) } else { None }).collect(),
        }
    };
    typen
        .into_iter()
        .map(|(nr, t)| Typgruppe {
            nr: *nr,
            name: t.name.clone(),
            art: t.art.titel(),
            vorkommen: rt.von(*nr).map(gruppe).collect(),
        })
        .collect()
}
