//! Welche Entscheidungen im Projekt auf einem Merkmal aufbauen.
//!
//! Gezählt wird nur, was im Projekt tatsächlich angelegt ist. Jeder Eintrag
//! nennt die Stelle beim Namen, damit sich die Reihenfolge nachprüfen lässt.
use super::*;
use crate::{aufmass::belege::auskunft::fertigungsmass, bestand};

/// Auswertungen, die für alle Lücken nur einmal nötig sind.
pub(super) struct Kontext {
    /// Trägerwand und Bezeichnung jedes geplanten Abbruchs.
    abbruch: Vec<(u32, String)>,
}
impl Kontext {
    pub fn neu(d: &Doc, b: &Book) -> Self {
        Self {
            abbruch: crate::phasen::demolition(d, b)
                .into_iter()
                .map(|(_, id, _, text, _)| (id, text))
                .collect(),
        }
    }
}

pub(super) fn betroffen(
    b: &Book,
    doc: &Doc,
    k: &Kontext,
    item: &Item,
    m: Merkmal,
) -> Vec<Entscheidung> {
    let mut out: Vec<Entscheidung> = Vec::new();
    let mut dazu = |stufe: Stufe, text: String| {
        let e = Entscheidung { stufe, text };
        if !out.contains(&e) {
            out.push(e);
        }
    };
    let id = item.id;
    let wand = item.kind == Kind::Wall;
    let traeger = if wand { id } else { item.host };
    // An der Wandstärke hängen auch die Einbausituationen der Öffnungen.
    let oeffnungen: Vec<&Item> = doc
        .items
        .iter()
        .filter(|o| m == Merkmal::Wandstaerke && o.kind.is_opening() && o.host == id)
        .collect();
    let name = bauteil(item);

    // Fertigung und Umbau
    if matches!(m, Merkmal::Laenge | Merkmal::Breite) && fertigungsmass(b, id) {
        dazu(
            Stufe::Ausfuehrung,
            format!("Fertigungsmaß {name} im Feldbuch"),
        );
    }
    for o in oeffnungen.iter().filter(|o| fertigungsmass(b, o.id)) {
        dazu(
            Stufe::Ausfuehrung,
            format!("Einbau von {} mit Fertigungsmaß im Feldbuch", bauteil(o)),
        );
    }
    for (_, text) in k.abbruch.iter().filter(|(n, _)| *n == traeger) {
        dazu(Stufe::Ausfuehrung, format!("Abbruch · {text}"));
    }
    if wand {
        for s in b
            .bestand
            .schaeden_an(id)
            .filter(|s| s.stand == bestand::Stand::Beauftragt)
        {
            dazu(
                Stufe::Ausfuehrung,
                format!(
                    "Beauftragte Instandsetzung S{} · {}",
                    s.id,
                    s.kategorie.titel()
                ),
            );
        }
    }

    // Detailplanung
    for teil in std::iter::once(id).chain(oeffnungen.iter().map(|o| o.id)) {
        for a in b.detailauftraege.fuer(teil) {
            dazu(
                Stufe::Detail,
                format!("Offener Detailauftrag {}", a.kennung()),
            );
        }
    }
    if m == Merkmal::Wandstaerke && b.walls.contains_key(&id) {
        dazu(Stufe::Detail, format!("Wandaufbau von {name}"));
    }
    if let Some(t) = b.types.label(id).filter(|_| m != Merkmal::Laenge) {
        dazu(Stufe::Detail, format!("Typ „{t}“ an {name}"));
    }
    let details = std::iter::once(item)
        .filter(|_| m != Merkmal::Wandstaerke)
        .chain(oeffnungen.iter().copied());
    for o in details {
        if b.windows.contains_key(&o.id) {
            dazu(Stufe::Detail, format!("Fensterdetail {}", bauteil(o)));
        }
        if b.oeffnungen.zu(o.id).is_some() {
            dazu(Stufe::Detail, format!("Ausstattung {}", bauteil(o)));
        }
    }
    if wand && m != Merkmal::Wandstaerke {
        for a in b.ausbau.liste.values().filter(|a| a.waende.contains(&id)) {
            dazu(Stufe::Detail, format!("Wandbekleidung {}", a.name()));
        }
    }

    // Pläne, Mengen und Kosten
    for z in b
        .sheets
        .affected_views(b, b.level(id), id, &oeffnungen)
        .into_iter()
        .filter(|z| z.direct)
    {
        dazu(
            Stufe::Unterlagen,
            format!("Planblatt {} · {}", z.nr, z.label),
        );
    }
    let kennung = b.identity.key(&format!("item/{id}"));
    let posten = if wand {
        format!("layer/{kennung}/")
    } else {
        format!("open/{kennung}")
    };
    let kosten = b.costs.rates().keys().any(|s| {
        if wand {
            s.starts_with(&posten)
        } else {
            *s == posten
        }
    });
    if kosten {
        dazu(Stufe::Unterlagen, format!("Bepreiste Position für {name}"));
    }
    dazu(Stufe::Unterlagen, format!("Mengen für {name}"));
    out
}
