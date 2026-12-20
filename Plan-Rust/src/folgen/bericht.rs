//! Kontrollauszug des gewählten Bereichs mit persistenten Objektkennungen.
use super::{berechnung::Analysis, *};
use crate::{ausgabe::Files, kosten::quote};
use std::fmt::Write as _;
fn n(v: f64) -> String {
    format!("{v:.9}").replace('.', ",")
}
pub(super) fn files(a: &Analysis) -> R<Files> {
    let mut list=String::from("\u{feff}Wand;Kennung;Geschoss;Teil;Stand;Status;Geometrie_neu;Preise_neu;Länge_m;Höhe_m;Brutto_m2;Abzug_m2;Netto_m2;Delta_netto_m2\r\n");
    let mut details=String::from("\u{feff}Wand;Kennung;Stand;Position;Bauteil;Material;mm;m2;m3;Abrechnung;Einheit;Grenze_m2;Einzelpreis;Summe;Währung;Datum;Quelle\r\n");
    let mut holes=String::from("\u{feff}Wand;Kennung;Stand;Öffnung;Öffnungskennung;Art;Links_m;Rechts_m;Brüstung_m;Höhe_m;Abzug_m2\r\n");
    let optional = |v: Option<f64>| v.map(n).unwrap_or_default();
    for row in &a.rows {
        let delta = row
            .current
            .as_ref()
            .zip(row.old())
            .map(|(x, y)| n(x.net - y.net))
            .unwrap_or_default();
        for (stage, s) in [("Vergleich", row.old()), ("Heute", row.current.as_ref())] {
            let Some(s) = s else { continue };
            let w = &s.shape.wall;
            let col = format!("{};{}", w.id, quote(&s.wall));
            let _ = writeln!(
                list,
                "{col};{};{};{stage};{};{};{};{};{};{};{};{};{}\r",
                quote(&s.at.name),
                quote(s.at.group.as_ref().map_or("", |x| x.1.as_str())),
                row.title(),
                row.calculated as u8,
                row.repriced as u8,
                n(w.a.dist(w.b)),
                n(w.height),
                n(s.gross),
                n(s.deductions),
                n(s.net),
                if stage == "Heute" { &delta } else { "" }
            );
            for p in &s.prices {
                let t = &p.rate;
                let _ = writeln!(
                    details,
                    "{col};{stage};{};{};{};{};{};{};{};{};{};{};{};{};{};{}\r",
                    quote(&p.key),
                    p.id,
                    quote(&p.label),
                    n(p.mm),
                    n(p.area),
                    n(p.volume),
                    n(p.billed),
                    if p.opening { "Stk." } else { "m³" },
                    n(t.threshold),
                    optional(t.unit),
                    optional(p.charge),
                    quote(&t.currency),
                    quote(&t.date),
                    quote(&t.source)
                );
            }
            for o in &s.shape.holes {
                let _ = writeln!(
                    holes,
                    "{col};{stage};{};{};{};{};{};{};{};{}\r",
                    o.item.id,
                    quote(&o.key),
                    crate::app::name(o.item.kind),
                    n(o.range[0]),
                    n(o.range[1]),
                    n(o.item.sill),
                    n(o.item.height),
                    n(o.area())
                );
            }
        }
    }
    let raw = serde_json::to_vec_pretty(&a).map_err(|e| e.to_string())?;
    Ok(vec![
        ("Vergleich.json".into(), raw),
        ("Wandflaechen.csv".into(), list.into_bytes()),
        ("Oeffnungen.csv".into(), holes.into_bytes()),
        ("Positionen.csv".into(), details.into_bytes()),
    ])
}
