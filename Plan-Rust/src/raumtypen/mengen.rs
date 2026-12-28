//! Tabelle der Vorkommen. Die Bauteilmengen selbst stehen in den vorhandenen
//! Listen, jede gemeinsame Wand nur beim Vorkommen, dem sie gehört.
use super::*;
use crate::{ausgabe::Meta, mengen::Table};

/// Eigene Bauteile eines Vorkommens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Eigenmenge {
    /// Länge der Wandachsen in m.
    pub waende: f64,
    /// Rohbauöffnungen in m².
    pub tueren: f64,
    pub fenster: f64,
}
pub(super) fn eigenmenge(d: &Doc, b: &Book, v: &Vorkommen) -> Eigenmenge {
    let mut m = Eigenmenge::default();
    let Some(ix) = ebene(b, &v.geschoss) else { return m };
    let doc = plan(d, b, ix);
    for bindung in v.teile.values().filter(|b| !b.anschluss) {
        match &bindung.ziel {
            Ziel::Bauteil(id) => {
                let Some(i) = finde(doc, *id) else { continue };
                let l = i.a.dist(i.b);
                match i.kind {
                    Kind::Wall => m.waende += l,
                    Kind::Door => m.tueren += l * i.height,
                    Kind::Window => m.fenster += l * i.height,
                    _ => {}
                }
            }
            Ziel::Raum(id) => {
                if let Some(r) = b.raumtypen.vorkommen.get(id) {
                    let n = eigenmenge(d, b, r);
                    m.waende += n.waende;
                    m.tueren += n.tueren;
                    m.fenster += n.fenster;
                }
            }
            _ => {}
        }
    }
    m
}

pub(crate) fn tabelle(d: &Doc, b: &Book, m: &Meta) -> Option<Table> {
    let rt = &b.raumtypen;
    if rt.vorkommen.is_empty() {
        return None;
    }
    let n = |v: f64| if m.lang == 2 { format!("{v:.2}") } else { zahl(v, 2) };
    let mut folge: Vec<(&u32, &Vorkommen)> = rt.vorkommen.iter().collect();
    folge.sort_by_key(|(id, v)| (v.typ, ebene(b, &v.geschoss), **id));
    let rows = folge.into_iter().filter_map(|(id, v)| {
        let typ = rt.typen.get(&v.typ)?;
        let ix = ebene(b, &v.geschoss)?;
        let menge = eigenmenge(d, b, v);
        let w = v.lage.winkel.rem_euclid(360.);
        let mut lage = Vec::new();
        if w != 0. {
            lage.push(format!("{}°", if m.lang == 2 { format!("{w}") } else { format!("{w}").replace('.', ",") }));
        }
        if v.lage.gespiegelt {
            lage.push(m.t("gespiegelt", "specchiato", "mirrored", "en miroir").into());
        }
        Some(vec![
            typ.name.clone(),
            format!("RT-{:02}.{id:03}", v.typ),
            v.name.clone(),
            b.level_label(ix, m.lang, false),
            lage.join(" · "),
            n(menge.waende),
            n(menge.tueren),
            n(menge.fenster),
            v.teile.values().filter(|b| !b.eigen.is_empty()).count().to_string(),
        ])
    });
    Some(Table {
        title: m
            .t("Raum- und Geschosstypen", "Tipi di locale e di piano", "Room and storey types", "Types de pièce et d’étage")
            .into(),
        columns: [
            m.t("Typ", "Tipo", "Type", "Type"),
            m.t("Kennung", "Codice", "ID", "Code"),
            m.t("Vorkommen", "Occorrenza", "Instance", "Occurrence"),
            m.t("Geschoss", "Piano", "Storey", "Étage"),
            m.t("Lage", "Posizione", "Placement", "Position"),
            m.t("Eigene Wandachsen m", "Assi pareti proprie m", "Own wall axes m", "Axes des murs propres m"),
            m.t("Türen m²", "Porte m²", "Doors m²", "Portes m²"),
            m.t("Fenster m²", "Finestre m²", "Windows m²", "Fenêtres m²"),
            m.t("Abweichende Teile", "Elementi modificati", "Overridden parts", "Éléments modifiés"),
        ]
        .map(String::from)
        .to_vec(),
        rows: rows.collect(),
        info: m
            .t(
                "Gemeinsame Wände stehen einmal, beim Vorkommen, dem sie gehören. Öffnungen als Rohbaumaß.",
                "Le pareti comuni compaiono una sola volta, nell’occorrenza a cui appartengono. Aperture al grezzo.",
                "Shared walls appear once, with the instance that owns them. Openings as structural sizes.",
                "Les murs communs figurent une seule fois, dans l’occurrence à laquelle ils appartiennent. Ouvertures en gros œuvre.",
            )
            .into(),
    })
}
