//! Länge eines Wegs im gemeinsamen Rechenstand. Die Suche liefert den
//! Linienzug, der Rechenschritt summiert ihn. So ist jede Länge aus ihren
//! Eckpunkten nachrechenbar. Genutzt von BRA-03 und BAA-03.
use super::{Netz, Weg, R};
use crate::rechnung::{pruefsumme, Art, Eingabe, Rechenmodell, Werte};

/// Trägt alle Teilstrecken unter `name` ein und nennt ihre Schlüssel.
pub(crate) fn eingaben(m: &mut Rechenmodell, netz: &Netz, name: &str, w: &Weg) -> Vec<String> {
    let stand = pruefsumme(
        &w.punkte
            .iter()
            .map(|p| (p.ebene, p.ort))
            .collect::<Vec<_>>(),
    );
    let mut e = Vec::new();
    let mut dazu = |key: String, eingabe: Eingabe| {
        m.eingabe(key.clone(), eingabe);
        e.push(key);
    };
    for (i, a, b) in w.abschnitte() {
        let vor = format!("{name}/strecke/{i:04}");
        let objekt = b
            .verbindung
            .map_or("Wegsuche", |v| netz.verbindungen[v].titel.as_str());
        let geo = |v: f64| Eingabe::neu(Art::Geometrie, v, "m", objekt, &stand[..16]);
        if let Some(v) = b.verbindung {
            dazu(format!("{vor}/laenge"), geo(netz.verbindungen[v].laenge));
            continue;
        }
        for (n, v) in [
            ("x1", a.ort.x),
            ("y1", a.ort.y),
            ("x2", b.ort.x),
            ("y2", b.ort.y),
        ] {
            dazu(format!("{vor}/{n}"), geo(v));
        }
    }
    e
}

/// Summe der Teilstrecken aus den Eingaben eines Schritts.
pub(crate) fn laenge(w: &Werte) -> R<f64> {
    let mut summe = 0.;
    for k in w.schluessel() {
        if k.ends_with("/laenge") {
            summe += w.get(k, "m")?;
        } else if let Some(vor) = k.strip_suffix("/x1") {
            let v = |n: &str| w.get(&format!("{vor}/{n}"), "m");
            summe += (v("x2")? - v("x1")?).hypot(v("y2")? - v("y1")?);
        }
    }
    Ok(summe)
}
