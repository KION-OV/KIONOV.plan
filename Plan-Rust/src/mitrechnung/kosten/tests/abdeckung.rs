//! KOS-04 · Wie viele Bauteile der Referenzgebäude ohne Zutun einen
//! Preisvorschlag bekommen. Rechnet ohne Preisverzeichnis.
use super::*;
use crate::referenzgebaeude::{bauen, LISTE};

/// Bauteile, die zur Summe zählen, je Bauteiltyp mit Anzahl und Vorschlag.
fn typen(g: &Gebaeudekosten) -> Vec<(Typsumme, Option<Zuordnung>)> {
    g.typen().into_iter().map(|t| (t.clone(), g.bauteile[t.bauteile[0]].posten.offen.is_none().then(|| g.vorschlag(&t.typ)).flatten())).collect()
}

#[test]
fn referenzgebaeude_bekommen_preisvorschlaege() {
    for r in LISTE.iter() {
        let p = bauen(r).unwrap();
        let g = gebaeude(&mut Speicher::default(), &p.doc, &p.book, None, &Abbruch::default()).unwrap();
        let (mut mit, mut alle) = (0, 0);
        for (t, v) in typen(&g) {
            let b = &g.bauteile[t.bauteile[0]];
            let menge: f64 = t.bauteile.iter().map(|i| g.bauteile[*i].posten.menge).sum();
            println!(
                "TYP {}",
                json!({
                    "haus": r.name, "typ": t.typ, "zahl": t.bauteile.len(), "menge": menge,
                    "einheit": b.posten.einheit.kurz(), "dicke": b.posten.dicke, "offen": b.posten.offen,
                    "bezeichnung": b.posten.bezeichnung, "herleitung": b.posten.herleitung,
                    "weitere": b.posten.weitere.iter().map(|w| json!([w.0.kurz(), w.1])).collect::<Vec<_>>(),
                    "vorschlag": v,
                })
            );
            alle += t.bauteile.len();
            mit += if v.is_some() { t.bauteile.len() } else { 0 };
        }
        println!("HAUS {} · {mit} von {alle} Bauteilen mit Vorschlag", r.name);
        assert!(alle > 0 && mit * 10 >= alle * 9, "{}: nur {mit} von {alle}", r.name);
    }
}
