//! Zeigt bereits bewertete Positionen des PLAN-Kostenkerns. Eine andere
//! Abdeckung ist kein Mehrpreis. Beträge bleiben in den Cent des Fachs.
use super::*;
use crate::{
    detail::Book,
    kern::Doc,
    mitrechnung::{
        kosten::{self, Bauteil, Herkunft},
        Abbruch,
    },
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Basis {
    positionen: BTreeMap<String, Bauteil>,
    abdeckung: String,
    verzeichnis: Option<String>,
}
pub(crate) fn lesen(doc: &Doc, book: &Book, ids: &BTreeSet<u32>) -> Option<Basis> {
    let k = kosten::katalog::fuer(book);
    let g = kosten::gebaeude(
        &mut Default::default(),
        doc,
        book,
        k.as_deref(),
        &Abbruch::default(),
    )?;
    let abdeckung = format!(
        "{} von {} vollständig · {} offen · {} Phasen ungeklärt",
        g.gezaehlt.saturating_sub(g.offen),
        g.gezaehlt,
        g.offen,
        g.ungeklaert
    );
    let positionen = g
        .bauteile
        .into_iter()
        .filter(|b| {
            b.ort()
                .is_some_and(|(ix, id)| ix == book.index() && ids.contains(&id))
        })
        .map(|b| (b.posten.kennung.clone(), b))
        .collect();
    Some(Basis {
        positionen,
        abdeckung,
        verzeichnis: g.quelle,
    })
}
fn vergleichbar(a: &Bauteil, b: &Bauteil) -> bool {
    a.zaehlt()
        && b.zaehlt()
        && a.posten.zustand == b.posten.zustand
        && a.posten.zustand != crate::mitrechnung::mengenliste::Zustand::Ungeklaert
        && a.vollstaendig()
        && b.vollstaendig()
        && a.herkunft == b.herkunft
        && matches!(a.herkunft, Herkunft::Einzelpreis | Herkunft::Gewaehlt)
        && a.typ == b.typ
        && !a.zeilen.is_empty()
        && a.zeilen.len() == b.zeilen.len()
        && a.zeilen.iter().zip(&b.zeilen).all(|(x, y)| {
            x.kodex == y.kodex
                && x.leistung == y.leistung
                && x.einheit == y.einheit
                && x.preis == y.preis
                && x.quelle == y.quelle
                && x.fremd == y.fremd
        })
}
pub(crate) fn zeigen(ui: &mut Ui, a: &Basis, b: &Basis) {
    ui.label(bold("Preisbasis · Baukosten netto", 13.));
    ui.label(txt(format!("Gebäude vorher · {}", a.abdeckung)));
    ui.label(txt(format!("Danach · {}", b.abdeckung)));
    let keys: BTreeSet<_> = a.positionen.keys().chain(b.positionen.keys()).collect();
    let mut treffend = 0;
    let mut betrag = 0;
    for k in &keys {
        if let Some((alt, neu)) = a.positionen.get(*k).zip(b.positionen.get(*k)) {
            if a.verzeichnis == b.verzeichnis && vergleichbar(alt, neu) {
                treffend += 1;
                betrag += neu.cent() - alt.cent();
            }
        }
    }
    if treffend == 0 {
        ui.label(txt("Keine durchgehend vergleichbare Preisposition.").color(WARNUNG));
    } else {
        ui.label(
            bold(
                format!(
                    "{} · {treffend}/{} Positionen mit gleicher Preisbasis",
                    kosten::geld(betrag),
                    keys.len()
                ),
                12.,
            )
            .color(TEAL),
        );
    }
    if treffend != keys.len() || keys.is_empty() {
        ui.label(txt("Keine Gesamtdifferenz. Offene, anders zugeordnete und unbestätigte Positionen bleiben getrennt.").color(WARNUNG));
    }
    ui.collapsing("Positionen und Quellen", |ui| {
        for (titel, basis) in [("Vorher", a), ("Danach", b)] {
            ui.label(bold(titel, 12.));
            if let Some(q) = &basis.verzeichnis {
                ui.label(txt(q));
            }
            for p in basis.positionen.values() {
                ui.label(txt(format!(
                    "#{} · {} · {} · {}",
                    p.posten.objekt.unwrap_or_default(),
                    p.posten.bezeichnung,
                    p.posten.zustand.titel(),
                    p.herkunft.titel()
                )));
                if let Some(grund) = p.grund().or(p.ohne.as_deref()) {
                    ui.label(txt(grund).color(WARNUNG));
                }
                for z in &p.zeilen {
                    let preis = z.preis.map_or("offen".into(), |v| {
                        format!("{v:.2} EUR/{}", z.einheit.kurz()).replace('.', ",")
                    });
                    ui.label(txt(format!(
                        "{} · {preis} · {} · {}",
                        z.leistung,
                        z.cent.map_or("Betrag offen".into(), kosten::geld),
                        z.quelle
                    )));
                }
            }
        }
    });
}
