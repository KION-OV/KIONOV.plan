//! Reihenfolge der offenen Lücken.
//!
//! Zwei Lücken werden der Reihe nach verglichen, das erste ungleiche
//! Kriterium entscheidet:
//!
//! 1. Entscheidungen zu Fertigung und Umbau, die daran hängen
//! 2. Entscheidungen der Detailplanung
//! 3. Planblätter, Mengen und Kosten
//! 4. Stand: Widerspruch, veraltet, nicht eingeordnet, angenommen
//! 5. weitere Vorschläge, die dieselbe Messung klärt
//! 6. Bauteil- oder Kandidatennummer und Merkmal, nur für eine feste Reihenfolge
//!
//! [`Luecke::warum`] nennt dieses Kriterium im Klartext.
use super::{
    entscheidung::{am_kandidaten, betroffen, Kontext},
    *,
};
use std::cmp::Ordering;

pub(super) fn luecken(d: &Doc, b: &Book, alle: &[Vorschlag]) -> Vec<Luecke> {
    let kontext = Kontext::neu(d, b);
    let mut out: Vec<Luecke> = alle
        .iter()
        .filter(|v| v.stand.ungeklaert() && v.folgt_aus.is_none())
        .filter_map(|v| {
            let entscheidungen = match v.stelle.kandidat {
                Some(k) => am_kandidaten(b, k),
                None => {
                    let doc = b.plan(d, v.stelle.bauteil);
                    let item = find(doc, v.stelle.bauteil)?;
                    betroffen(b, doc, &kontext, item, v.stelle.merkmal)
                }
            };
            Some(Luecke {
                rang: 0,
                stelle: v.stelle.clone(),
                titel: v.titel(),
                stand: v.stand,
                kritisch: entscheidungen.iter().any(|e| e.stufe != Stufe::Unterlagen),
                entscheidungen,
                klaert_mit: alle
                    .iter()
                    .filter(|f| f.folgt_aus.as_ref() == Some(&v.stelle))
                    .map(Vorschlag::titel)
                    .collect(),
                schritt: v.schritt.clone(),
                warum: String::new(),
            })
        })
        .collect();
    out.sort_by(|a, b| reihenfolge(a, b).0);
    let warum: Vec<String> = out
        .iter()
        .zip(out.iter().skip(1))
        .map(|(a, b)| reihenfolge(a, b).1)
        .collect();
    for (i, l) in out.iter_mut().enumerate() {
        l.rang = i + 1;
        l.warum = warum.get(i).cloned().unwrap_or_else(|| {
            if i == 0 {
                "Einzige offene Lücke.".into()
            } else {
                "Letzte offene Lücke.".into()
            }
        });
    }
    out
}

/// Reihenfolge zweier Lücken und das Kriterium, das sie bestimmt.
pub(super) fn reihenfolge(a: &Luecke, b: &Luecke) -> (Ordering, String) {
    for s in Stufe::ALLE {
        let (x, y) = (a.anzahl(s), b.anzahl(s));
        if x != y {
            return (
                y.cmp(&x),
                format!(
                    "Vor {}, weil mehr Entscheidungen zu „{}“ daran hängen ({x} statt {y}).",
                    b.titel,
                    s.titel()
                ),
            );
        }
    }
    if a.stand != b.stand {
        return (
            a.stand.cmp(&b.stand),
            format!(
                "Gleich viele Entscheidungen wie {}, aber „{}“ wird vor „{}“ geklärt.",
                b.titel,
                a.stand.titel(),
                b.stand.titel()
            ),
        );
    }
    let (x, y) = (a.klaert_mit.len(), b.klaert_mit.len());
    if x != y {
        return (
            y.cmp(&x),
            format!(
                "Vor {}, weil dieselbe Messung {x} statt {y} weitere Vorschläge klärt.",
                b.titel
            ),
        );
    }
    (
        a.stelle.cmp(&b.stelle),
        format!("Gleichrangig mit {}, geordnet nach Nummer.", b.titel),
    )
}
