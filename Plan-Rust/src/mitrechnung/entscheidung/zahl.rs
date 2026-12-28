//! Zahlen für Menschen: passende Einheit, sinnvolle Rundung, deutsches Komma.
use super::vergleich::Wertvergleich;
use crate::mitrechnung::Fach;

pub(crate) fn euro(einheit: &str) -> bool {
    matches!(einheit.trim(), "€" | "EUR" | "Euro")
}

/// Zahl mit Tausenderpunkt und Komma, ohne Vorzeichen.
fn gruppiert(v: f64, stellen: usize) -> String {
    let t = format!("{:.stellen$}", v.abs());
    let (ganz, rest) = t.split_once('.').map_or((t.as_str(), None), |(g, r)| (g, Some(r)));
    let mut out = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if let Some(r) = rest {
        out.push(',');
        out.push_str(r);
    }
    out
}

/// Betrag und Einheit in der gezeigten Genauigkeit.
fn form(v: f64, einheit: &str) -> (String, String) {
    let e = einheit.trim();
    let (v, e) = match e {
        _ if euro(e) => (v, "€"),
        "kW" if v.abs() < 1. => (v * 1000., "W"),
        "W" if v.abs() >= 9999.5 => (v / 1000., "kW"),
        _ => (v, e),
    };
    let stellen = match e {
        "€" | "W" | "%" | "ppm" | "kWh" | "kWh/a" | "h" | "h/a" | "kg" => 0,
        "kW" | "°C" | "K" | "kWh/(m²a)" | "kWh/(m²·a)" => 1,
        _ if v.abs() < 10. => 2,
        _ if v.abs() < 100. => 1,
        _ => 0,
    };
    (gruppiert(v, stellen), e.to_owned())
}
fn mit_einheit(zahl: &str, einheit: &str) -> String {
    if einheit.is_empty() {
        zahl.to_owned()
    } else {
        format!("{zahl} {einheit}")
    }
}
/// Der Wert erscheint gerundet als null.
pub(crate) fn null(v: f64, einheit: &str) -> bool {
    form(v, einheit).0.chars().all(|c| matches!(c, '0' | ',' | '.'))
}
/// Wert mit Einheit, etwa „5.760 €“ oder „162 W“.
pub(crate) fn betrag(v: f64, einheit: &str) -> String {
    let (z, e) = form(v, einheit);
    let minus = if v < 0. && !null(v, einheit) { "−" } else { "" };
    format!("{minus}{}", mit_einheit(&z, &e))
}
/// Differenz mit Vorzeichen, etwa „+640 €“. Gleiches heißt „unverändert“.
pub(crate) fn differenz(v: f64, einheit: &str) -> String {
    if null(v, einheit) {
        return "unverändert".into();
    }
    let (z, e) = form(v, einheit);
    // Unterschiede von Prozentwerten sind Prozentpunkte.
    let e = if e == "%" { "Prozentpunkte" } else { &e };
    format!("{}{}", if v < 0. { "−" } else { "+" }, mit_einheit(&z, e))
}
/// Teil des kurzen Satzes zu einem Fach.
pub(crate) fn teil(fach: Fach, w: &Wertvergleich) -> String {
    let (Some(d), Some(n)) = (w.delta, w.nachher) else {
        return w.name.clone();
    };
    if fach == Fach::Tragwerk && w.einheit == "%" {
        // „Auslastung Sturz“ wird zu „Sturz jetzt zu 82 % ausgelastet“.
        let teil = ["Auslastung", "Ausnutzung"]
            .iter()
            .find_map(|a| w.name.strip_prefix(a))
            .unwrap_or(&w.name)
            .trim();
        let teil = if teil.is_empty() { "Tragwerk" } else { teil };
        return format!("{teil} jetzt zu {} ausgelastet", betrag(n, "%"));
    }
    if fach == Fach::Kosten {
        return differenz(d, &w.einheit);
    }
    format!("{} {}", differenz(d, &w.einheit), w.name)
}
/// Länge in Metern mit zwei Nachkommastellen.
pub(crate) fn meter(v: f64) -> String {
    format!("{} m", gruppiert(v, 2))
}
/// Länge in Millimetern ohne Nachkommastellen.
pub(crate) fn mm(v: f64) -> String {
    format!("{} mm", gruppiert(v, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn werte_und_differenzen_sind_lesbar() {
        for (v, e, soll) in [
            (412_000., "EUR", "412.000 €"),
            (5760., "€", "5.760 €"),
            (0.162, "kW", "162 W"),
            (6.24, "kW", "6,2 kW"),
            (81.6, "%", "82 %"),
            (0.2, "W/(m²K)", "0,20 W/(m²K)"),
            (-0.2, "€", "0 €"),
        ] {
            assert_eq!(betrag(v, e), soll);
        }
        for (v, e, soll) in [
            (640., "EUR", "+640 €"),
            (-1240., "€", "−1.240 €"),
            (0.045, "kW", "+45 W"),
            (0.3, "€", "unverändert"),
            (28., "%", "+28 Prozentpunkte"),
        ] {
            assert_eq!(differenz(v, e), soll);
        }
        assert_eq!(meter(0.5), "0,50 m");
    }
}
