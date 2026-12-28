//! LIVE-03 · Rechenzeit des Überschlags an allen Referenzgebäuden.
//!
//! Drei Fälle zählen: ein neu geöffnetes Projekt, das zweite Fach mit fertigem
//! Ergebnis und ein Schritt, der nur ein Fenster ändert.
use super::entwurf::Speicher;
use crate::{
    kern::Kind,
    mitrechnung::{Abbruch, Modellstand},
    referenzgebaeude::{bauen, LISTE},
};
use serde_json::{json, Value};
use std::time::Instant;

/// Ziel aus LIVE-01 für einen Überschlag in Millisekunden.
pub(crate) const ZIEL: f64 = 2000.;

pub(crate) fn messen() -> Result<Value, String> {
    let mut gebaeude = vec![];
    for g in LISTE {
        let p = bauen(g)?;
        let mut m = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [1, 0] };
        let speicher = Speicher::neu();
        let lauf = |m: &Modellstand| {
            let t = Instant::now();
            let e = speicher.hole(m, &Abbruch::default())?.ok_or("Der Überschlag brach ohne Anlass ab.")?;
            Ok::<_, String>(((t.elapsed().as_secs_f64() * 1e5).round() / 100., e))
        };
        let (erst, e) = lauf(&m)?;
        let (fertig, _) = lauf(&m)?;
        if let Some(f) = m.doc.items.iter_mut().find(|i| i.kind == Kind::Window) {
            f.height -= 0.01;
        }
        let (schritt, danach) = lauf(&m)?;
        gebaeude.push(json!({
            "name": g.name,
            "raeume_gerechnet": e.raeume.len(),
            "offen": e.offen_waerme,
            "neues_projekt_ms": erst,
            "zweites_fach_ms": fertig,
            "ein_fenster_geaendert_ms": schritt,
            "rechenschritte_neu": [e.gerechnet, danach.gerechnet],
            "ziel_ms": ZIEL,
            "erreicht": erst.max(schritt) <= ZIEL,
        }));
    }
    Ok(json!({"optimiert": !cfg!(debug_assertions), "gebaeude": gebaeude}))
}

/// Schreibt den Bericht neben die übrigen Prüfunterlagen.
pub(crate) fn run() -> Result<(), String> {
    let v = messen()?;
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/LIVE-03");
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    std::fs::write(ordner.join("Messung.json"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    let zu_langsam: Vec<&str> = (v["gebaeude"].as_array().into_iter().flatten())
        .filter(|g| g["erreicht"] != true)
        .filter_map(|g| g["name"].as_str())
        .collect();
    if zu_langsam.is_empty() {
        Ok(())
    } else {
        Err(format!("Zeitziel für Energie und Raumluft verfehlt: {}.", zu_langsam.join(", ")))
    }
}
