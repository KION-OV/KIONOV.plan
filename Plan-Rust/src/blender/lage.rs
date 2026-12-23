//! Einheit und Achsen. Der Bezugskörper ist ein Keil mit 1 m, 2 m und 3 m
//! Kantenlänge entlang X, Y und Z. Jede Skalierung, Drehung und Spiegelung
//! der ganzen Datei lässt sich an ihm eindeutig ablesen.
use super::netz::{grenzen, kreuz, laenge, minus, skalar};
use super::*;

pub(super) const BEZUG_FLAECHEN: [[u32; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];

pub(super) fn nach_blender(u: V, p: V) -> V {
    [p[0] - u[0], u[1] - p[1], p[2] - u[2]]
}
pub(super) fn ins_projekt(u: V, q: V) -> V {
    [q[0] + u[0], u[1] - q[1], q[2] + u[2]]
}
fn grenzen_blender(a: &Abgabe) -> [V; 2] {
    let [lo, hi] = grenzen(a.teile.iter().flat_map(|t| &t.netz.punkte));
    let (p, q) = (nach_blender(a.ursprung, lo), nach_blender(a.ursprung, hi));
    [[p[0], q[1], p[2]], [q[0], p[1], q[2]]]
}
/// Steht neben den Teilen, damit er in Blender nichts verdeckt.
pub(super) fn bezug(a: &Abgabe) -> [V; 4] {
    let [lo, _] = grenzen_blender(a);
    let o = [lo[0].floor() - 4., lo[1].floor() - 4., lo[2].floor()];
    [
        o,
        [o[0] + 1., o[1], o[2]],
        [o[0], o[1] + 2., o[2]],
        [o[0], o[1], o[2] + 3.],
    ]
}
/// Blender rechnet mit einfacher Genauigkeit und schreibt sechs
/// Nachkommastellen. Bis 20 m Abstand vom Ursprung gelten 0,01 mm.
pub(super) fn toleranz(a: &Abgabe) -> f64 {
    let weit = grenzen_blender(a)
        .iter()
        .flatten()
        .fold(0f64, |m, v| m.max(v.abs()));
    (weit * 5e-7).max(1e-5)
}

fn einheit(s: f64) -> String {
    let bekannt = [
        (1000., "Werte in Millimetern statt Metern"),
        (100., "Werte in Zentimetern statt Metern"),
        (39.370_078_74, "Werte in Zoll statt Metern"),
        (3.280_839_895, "Werte in Fuß statt Metern"),
        (0.01, "Meter wurden als Zentimeter gelesen"),
        (0.001, "Meter wurden als Millimeter gelesen"),
    ];
    let grund = bekannt
        .iter()
        .find(|(k, _)| (s / k - 1f64).abs() < 1e-3)
        .map_or("Skalierung in Blender geändert", |(_, t)| *t);
    format!(
        "Einheit geändert, Faktor {} · {grund}. In Blender mit Skalierung 1 exportieren.",
        zahl(s, if s < 0.1 { 5 } else { 3 })
    )
}

/// Vergleicht den zurückgegebenen Bezugskörper mit dem abgegebenen.
/// Eine leere Liste bedeutet: Einheit, Achsen und Lage stimmen.
pub(super) fn abweichungen(soll: &[V; 4], ist: &[V], tol: f64) -> Vec<String> {
    let veraendert = || {
        vec![
            "Der Bezugskörper wurde verändert. Einheit und Achsen lassen sich nicht ablesen."
                .to_owned(),
        ]
    };
    let &[a, b, c, d] = ist else {
        return veraendert();
    };
    let ist = [a, b, c, d];
    let weit = (0..4)
        .map(|i| laenge(minus(ist[i], soll[i])))
        .fold(0f64, f64::max);
    if weit <= tol {
        return Vec::new();
    }
    let achsen: [V; 3] = std::array::from_fn(|i| {
        let v = minus(ist[i + 1], ist[0]);
        v.map(|x| x / (i + 1) as f64)
    });
    let l = achsen.map(laenge);
    let klein = l[0].min(l[1]).min(l[2]);
    let gross = l[0].max(l[1]).max(l[2]);
    if klein < 1e-6 || !gross.is_finite() {
        return veraendert();
    }
    let e: [V; 3] = std::array::from_fn(|i| achsen[i].map(|x| x / l[i]));
    if [(0, 1), (0, 2), (1, 2)]
        .iter()
        .any(|&(i, j)| skalar(e[i], e[j]).abs() > 2e-3)
    {
        return veraendert();
    }
    let mut out = Vec::new();
    if gross / klein > 1.002 {
        out.push(format!(
            "Achsen ungleich skaliert · X {}, Y {}, Z {}. In Blender mit Skalierung 1 exportieren.",
            zahl(l[0], 4),
            zahl(l[1], 4),
            zahl(l[2], 4)
        ));
    } else {
        let s = (l[0] + l[1] + l[2]) / 3.;
        if (s - 1.).abs() > 1e-4 {
            out.push(einheit(s));
        }
    }
    if skalar(e[0], kreuz(e[1], e[2])) < 0. {
        out.push("Das Modell kommt gespiegelt zurück.".to_owned());
    }
    if (0..3).any(|i| e[i][i] < 1. - 1e-6) {
        let ziel = |v: V| -> String {
            let i = (0..3usize)
                .max_by(|&a, &b| v[a].abs().total_cmp(&v[b].abs()))
                .unwrap_or(0);
            if v[i].abs() < 0.999 {
                "schräg".to_owned()
            } else {
                format!("{}{}", if v[i] < 0. { "−" } else { "" }, ["X", "Y", "Z"][i])
            }
        };
        out.push(format!(
            "Achsen geändert · X liegt auf {}, Y auf {}, Z auf {}. In Blender mit Vorwärts Y und Oben Z exportieren.",
            ziel(e[0]),
            ziel(e[1]),
            ziel(e[2])
        ));
    }
    if out.is_empty() {
        out.push(format!(
            "Der Bezugskörper ist um {} mm verschoben. Einheit und Lage sind damit nicht belegt.",
            zahl(weit * 1000., 2)
        ));
    }
    out
}

/// Ersatznachweis ohne Bezugskörper: vier nicht in einer Ebene liegende
/// Punkte mit gleicher Nummer an unveränderter Stelle legen Einheit,
/// Achsen und Lage der Datei fest.
pub(super) fn belegt(punkte: &[V], zu: &[Option<u32>]) -> bool {
    let fest = zu
        .iter()
        .enumerate()
        .filter(|(i, z)| **z == Some(*i as u32))
        .filter_map(|(i, _)| punkte.get(i).copied())
        .collect::<Vec<V>>();
    let Some(&a) = fest.first() else {
        return false;
    };
    let weiteste = |wert: &dyn Fn(V) -> f64| -> V {
        fest.iter()
            .copied()
            .max_by(|p, q| wert(*p).total_cmp(&wert(*q)))
            .unwrap_or(a)
    };
    let u = minus(weiteste(&|p| laenge(minus(p, a))), a);
    let v = minus(weiteste(&|p| laenge(kreuz(u, minus(p, a)))), a);
    let n = kreuz(u, v);
    let w = minus(weiteste(&|p| skalar(n, minus(p, a)).abs()), a);
    // Mindestens 1 mm Abstand von der Ebene der ersten drei Punkte.
    laenge(u) > 1e-2 && laenge(n) > 1e-4 && skalar(n, w).abs() > laenge(n) * 1e-3
}
