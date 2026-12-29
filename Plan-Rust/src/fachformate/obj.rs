//! Ganzes Gebäude als Wavefront OBJ. Je Bauteil ein Objekt, je Geschoss eine
//! Gruppe. Z zeigt wie im Projekt in die Höhe.
use super::angaben::{Achsen, Angaben};
use super::modell::{ecken, Modell};
use std::fmt::Write;

/// Namen ohne Leerzeichen, weil viele Programme dort abschneiden.
fn name(t: &str) -> String {
    let n: String = t.chars().map(|c| if c.is_whitespace() || c.is_control() || c == '#' { '_' } else { c }).collect();
    if n.is_empty() {
        "_".into()
    } else {
        n
    }
}

pub(super) fn schreiben(m: &Modell, a: &Angaben) -> String {
    let mut out = String::new();
    for z in a.kopf(Achsen::Modell) {
        let _ = writeln!(out, "# {z}");
    }
    for h in &m.hinweise {
        let _ = writeln!(out, "# {}", super::klar(h));
    }
    let mut erste = 1;
    for t in &m.teile {
        let (punkte, flaechen) = ecken(&t.tri);
        if flaechen.is_empty() {
            continue;
        }
        let _ = writeln!(out, "o {}_{}", name(&t.name), name(&t.kennung));
        let _ = writeln!(out, "g {}", name(t.geschoss.and_then(|i| m.geschosse.get(i)).map_or("Site", |g| g)));
        let _ = writeln!(out, "usemtl {}", name(&t.klasse));
        for [x, y, z] in &punkte {
            let _ = writeln!(out, "v {x:.5} {y:.5} {z:.5}");
        }
        for f in &flaechen {
            let [i, j, k] = f.map(|n| n + erste);
            let _ = writeln!(out, "f {i} {j} {k}");
        }
        erste += punkte.len() as u32;
    }
    out
}
