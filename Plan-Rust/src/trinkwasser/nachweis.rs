//! Rechenweg zum Aufklappen: je Schritt Ergebnis, Zwischenwerte und Eingaben
//! mit Einheit und Quelle. Dazu Befunde mit Grund und derselbe Inhalt als Text.
use super::bericht::zahl;
use super::block::{Meldung, Stufe};
use crate::app::{bold, txt, INK, RED, SUB, WARNUNG};
use crate::rechnung::{Lauf, Rechenstand, Zustand};
use eframe::egui::*;
use std::fmt::Write as _;

/// Mehr Zeilen stehen vollständig im Bericht.
const ZEILEN: usize = 120;

/// Zahl mit so vielen Stellen, dass kleine Werte lesbar bleiben.
pub(crate) fn wert(v: f64, einheit: &str) -> String {
    let a = v.abs();
    let t = if a == 0. || a >= 1000. {
        zahl(v, 0)
    } else if a >= 100. {
        zahl(v, 1)
    } else if a >= 1. {
        zahl(v, 2)
    } else if a >= 0.001 {
        zahl(v, 4)
    } else {
        format!("{v:.3e}").replace('.', ",")
    };
    if einheit == "1" {
        t
    } else {
        format!("{t} {einheit}")
    }
}
/// Ein offener Wert ist ein Strich, nie eine Null.
pub(crate) fn wert_oder_strich(v: Option<f64>, einheit: &str) -> String {
    match v {
        Some(v) => wert(v, einheit),
        None => "–".to_string(),
    }
}

/// Kennungen im Rechenstand stehen ohne Umlaute. „dauer“ und „quelle“ bleiben.
fn umlaute(key: &str) -> String {
    let z: Vec<char> = key.replace("groess", "größ").chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < z.len() {
        let neu = match (z[i], z.get(i + 1)) {
            ('a', Some('e')) => Some('ä'),
            ('o', Some('e')) => Some('ö'),
            ('u', Some('e')) if i == 0 || !matches!(z[i - 1], 'a' | 'e' | 'q') => Some('ü'),
            _ => None,
        };
        out.push(neu.unwrap_or(z[i]));
        i += if neu.is_some() { 2 } else { 1 };
    }
    out
}

/// Lesbarer Name eines Ergebnisses, `sohle_oben` wird zu „Sohle oben“.
fn name(key: &str) -> String {
    let mut t = umlaute(key).replace('_', " ");
    if let Some(erster) = t.chars().next() {
        let gross: String = erster.to_uppercase().collect();
        t.replace_range(..erster.len_utf8(), &gross);
    }
    t
}

fn zeilen(l: &Lauf) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for (n, (v, u)) in &l.werte {
        out.push((true, format!("Ergebnis · {}: {}", name(n), wert(*v, u))));
    }
    for (n, (v, u)) in &l.zwischenwerte {
        out.push((
            false,
            format!("Zwischenwert · {}: {}", name(n), wert(*v, u)),
        ));
    }
    for e in l.eingaben.values() {
        // Der Stand eines Zwischenergebnisses ist die Kennung seines Laufs.
        let stand: String = e.herkunft.stand.chars().take(80).collect();
        out.push((
            false,
            format!(
                "Eingabe · {}: {} · {stand}",
                e.herkunft.objekt,
                wert(e.wert, &e.einheit)
            ),
        ));
    }
    out
}

/// Aufklappbare Schritte. `titel` liefert `None` für Schritte, die hier nicht
/// gezeigt werden.
pub(crate) fn rechenweg(
    ui: &mut Ui,
    s: &Rechenstand,
    salz: &str,
    titel: &dyn Fn(&str) -> Option<String>,
) {
    let mut anzahl = 0;
    for (k, e) in &s.ergebnisse {
        let Some(name) = titel(k) else {
            continue;
        };
        anzahl += 1;
        if anzahl > ZEILEN {
            continue;
        }
        CollapsingHeader::new(name)
            .id_salt((salz, k.as_str()))
            .show(ui, |ui| {
                if let Zustand::Fehler { meldung } = &e.zustand {
                    ui.label(txt(meldung.as_str()).color(WARNUNG));
                }
                if let Some(l) = e.gueltig() {
                    for (ergebnis, t) in zeilen(l) {
                        let farbe = if ergebnis { INK } else { SUB };
                        ui.label(txt(t).color(farbe));
                    }
                    ui.label(txt(format!("Verfahren · {}", l.regel.regelwerk)));
                }
            });
    }
    if anzahl > ZEILEN {
        ui.label(txt(format!(
            "{} weitere Schritte stehen im Bericht.",
            anzahl - ZEILEN
        )));
    }
}

/// Befunde mit Grund. Ein Klick liefert den betroffenen Netzteil.
pub(crate) fn befunde(ui: &mut Ui, liste: &[Meldung], gewaehlt: Option<u32>) -> Option<u32> {
    let mut out = None;
    if liste.is_empty() {
        return out;
    }
    ui.add_space(6.);
    ui.label(bold(format!("Befunde ({})", liste.len()), 13.));
    for (i, m) in liste.iter().take(ZEILEN).enumerate() {
        let farbe = match m.stufe {
            Stufe::Offen => WARNUNG,
            Stufe::Warnung => RED,
            Stufe::Hinweis => SUB,
        };
        let text = txt(format!("{} · {}", m.stufe.name(), m.text)).color(farbe);
        ui.push_id(("befund", i), |ui| {
            if m.ort.is_some() {
                let an = gewaehlt == m.ort;
                if ui.selectable_label(an, text).clicked() {
                    out = m.ort;
                }
            } else {
                ui.label(text);
            }
        });
    }
    if liste.len() > ZEILEN {
        ui.label(txt(format!("{} weitere im Bericht", liste.len() - ZEILEN)));
    }
    out
}

/// Befunde und Rechenweg als Text für den Bericht.
pub(crate) fn text(s: Option<&Rechenstand>, liste: &[Meldung]) -> String {
    let mut t = String::new();
    for m in liste {
        let _ = writeln!(t, "{}: {}", m.stufe.name(), m.text);
    }
    let Some(s) = s else {
        return t;
    };
    for (k, e) in &s.ergebnisse {
        let _ = writeln!(t, "{k}");
        match e.gueltig() {
            Some(l) => {
                for (_, z) in zeilen(l) {
                    let _ = writeln!(t, "  {z}");
                }
            }
            None => {
                let _ = writeln!(t, "  nicht gerechnet");
            }
        }
    }
    t
}

#[cfg(test)]
mod tests {
    #[test]
    fn ergebnisnamen_mit_umlauten() {
        for (key, soll) in [
            ("laenge", "Länge"),
            ("dauer", "Dauer"),
            ("hoehe_ueber_kanal", "Höhe über kanal"),
            ("groesster_fehlbetrag", "Größter fehlbetrag"),
            ("ueberlauf", "Überlauf"),
        ] {
            assert_eq!(super::name(key), soll);
        }
    }
}
