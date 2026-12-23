//! Welche Entscheidungen im Projekt auf einem Merkmal aufbauen.
//!
//! Gezählt wird nur, was im Projekt tatsächlich angelegt ist. Jeder Eintrag
//! nennt die Stelle beim Namen, damit sich die Reihenfolge nachprüfen lässt.
use super::*;
use crate::{aufmass::belege::auskunft::fertigungsmass, bestand, stuetze::Teil};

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

/// Entscheidungen an einem Scankandidaten. Erst ein daraus angelegtes
/// Bauteil trägt welche, ein offener Kandidat noch keine.
pub(super) fn am_kandidaten(b: &Book, kandidat: u32) -> Vec<Entscheidung> {
    let eintrag = b.kandidaten.eintraege.get(&kandidat);
    let Some(teil) = eintrag.and_then(|e| bauteilscan::lesen(e).teil) else {
        return Vec::new();
    };
    let t = &b.tragwerk;
    let auflager = |traeger: u32, stuetze: u32| Entscheidung {
        stufe: Stufe::Detail,
        text: format!("Auflager von T-{traeger:02} auf S-{stuetze:02}"),
    };
    let mut out: Vec<Entscheidung> = match teil {
        Teil::Stuetze(id) if t.stuetzen.contains_key(&id) => t
            .traeger
            .values()
            .filter(|x| x.von == Some(id) || x.bis == Some(id))
            .map(|x| auflager(x.id, id))
            .collect(),
        Teil::Stuetze(_) => return Vec::new(),
        Teil::Traeger(id) => match t.traeger.get(&id) {
            Some(x) => x
                .von
                .into_iter()
                .chain(x.bis)
                .map(|s| auflager(id, s))
                .collect(),
            None => return Vec::new(),
        },
    };
    out.push(Entscheidung {
        stufe: Stufe::Unterlagen,
        text: format!("Grundriss und IFC-Übergabe von {}", teil.kennung()),
    });
    out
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
