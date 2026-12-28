//! Übergaben an Tragwerk und Solaranlage. Hier entstehen nur Angaben aus dem
//! Gründach, gerechnet und geprüft wird im jeweiligen Fachteil.
use super::*;
use crate::baukoerper::dach::wand::{ebene_von, und};
use crate::baukoerper::dach::{ccw, signed};

/// Eigenlast der Begrünung je Dach zum Ablesen vor der Übergabe.
pub(crate) fn eigenlasten(b: &Book) -> Vec<String> {
    let wert = |v: Option<f64>| v.map_or("offen".to_string(), |v| format!("{} kN", ergebnis::zahl(v, 2)));
    let zeile = |g: &Gruendach| match auswerten(b, g) {
        Err(e) => format!("Begrünung nicht prüfbar: {e}"),
        Ok(e) => {
            let mut t = format!("{} · Begrünung trocken {} · wassergesättigt {}", e.name, wert(e.last(false)), wert(e.last(true)));
            for f in &e.felder {
                if let Some(h) = f.schwellen.and_then(|s| s.hangabtrieb) {
                    t += &format!(" · {}: Hangabtrieb ohne Reibung {} kN/m je Schubschwelle", f.name, ergebnis::zahl(h, 2));
                }
            }
            t
        }
    };
    alle(b).iter().filter(|g| !g.felder.is_empty()).map(zeile).collect()
}

/// Begrünung auf der Dachplatte des Gebäudes als gleichmäßige Auflast.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Dachlast {
    /// kN/m², wassergesättigt, auf die ganze Dachplatte verteilt.
    pub flaechenlast: f64,
    /// Was darin steckt, je Dach.
    pub enthalten: Vec<String>,
    /// Begrünungen auf der Dachplatte ohne vollständige Lastangaben.
    pub offen: Vec<String>,
    /// Begrünungen, die nicht auf der Dachplatte liegen.
    pub fehlt: Vec<String>,
}
/// Nur ein Aufbau auf der Dachplatte gibt seine Last an sie ab. Dächer mit
/// eigener Tragschicht oder auf tieferen Geschossen stehen unter `fehlt`.
pub(crate) fn dachlast(b: &Book) -> Dachlast {
    let mut out = Dachlast::default();
    let platte = b.house.as_ref().map(|h| (h.levels.len(), crate::platte::flaeche(&h.roof.outline)));
    for g in alle(b).iter().filter(|g| !g.felder.is_empty()) {
        let (Ok(d), Ok(e)) = (dach(b, &g.dach), auswerten(b, g)) else {
            out.fehlt.push("Begrünung nicht prüfbar".into());
            continue;
        };
        let oben = |n: usize| d.typ == "gruendach-platte" && ebene_von(b, d).is_some_and(|i| i + 1 == n);
        let Some((_, flaeche)) = platte.filter(|p| oben(p.0) && p.1 > 0.) else {
            out.fehlt.push(format!("Begrünung auf {}", d.name));
            continue;
        };
        match e.last(true) {
            Some(kn) => {
                let q = kn / flaeche;
                out.flaechenlast += q;
                out.enthalten.push(format!(
                    "Begrünung auf {}: {} kN wassergesättigt, als {} kN/m² gleichmäßig auf {} m² Dachplatte",
                    d.name,
                    ergebnis::zahl(kn, 2),
                    ergebnis::zahl(q, 3),
                    ergebnis::zahl(flaeche, 2)
                ));
            }
            None => out.offen.push(format!("Begrünung auf {}, Eigenlast offen", d.name)),
        }
    }
    out
}

/// Durchdringungen eines Dachs mit Namen und Umriss, für die Solaranlage.
pub(crate) fn durchdringungen(b: &Book, dach: &str) -> Vec<(String, Vec<Pt>)> {
    let liste = finden(b, dach).map_or(&[][..], |g| g.durchdringungen.as_slice());
    liste.iter().map(|x| (x.name.clone(), x.ring(0.))).collect()
}
/// Dacheinbauten, Wartungswege und Anschlagpunkte mit Freiraum, die auf diesem
/// Dach schon Platz belegen.
pub(super) fn fremde(b: &Book, dach: &str) -> Vec<Fremd> {
    let einbauten = crate::dacheinbau::umrisse(b, dach).into_iter();
    let einbauten = einbauten.map(|x| Fremd { name: x.name, ring: ccw(x.ring), einbau: true });
    // Ohne belegten Freiraum hat ein Anschlagpunkt keine Fläche.
    let wege = crate::dachsicherheit::belegte_flaechen(b, dach).into_iter().filter(|x| x.ring.len() > 2);
    einbauten.chain(wege.map(|x| Fremd { name: x.name, ring: ccw(x.ring), einbau: false })).collect()
}
/// Größte senkrechte Höhe von Begrünung und Kies unter diesen Vierecken.
pub(crate) fn hoehe_unter<'a>(b: &Book, id: &str, ringe: impl Iterator<Item = &'a [Pt; 4]>) -> f64 {
    let (Ok(d), Some(g)) = (dach(b, id), finden(b, id)) else { return 0. };
    let Ok(a) = aufteilen(b, d, g) else { return 0. };
    let ringe: Vec<Vec<Pt>> = ringe.map(|r| ccw(r.to_vec())).collect();
    let belegt = |s: &&flaechen::Stueck| ringe.iter().any(|r| signed(&und(r.clone(), &s.ring)).abs() > 1e-6);
    a.stuecke.iter().filter(belegt).map(|s| ansicht::dicke(g, s.bereich) / a.cos(s)).fold(0., f64::max)
}
/// Solarfelder über der Begrünung: Name, Module, überdeckte Fläche in m² und
/// ob die Module parallel zum Dach liegen.
pub(super) fn solar_ueber(b: &Book, d: &Dach, a: &Aufteilung) -> Vec<(String, usize, f64, bool)> {
    if b.solar.felder.is_empty() {
        return Vec::new();
    }
    let gruen: Vec<_> = a.stuecke.iter().filter(|s| matches!(s.bereich, Bereich::Feld(_))).collect();
    let mut out = Vec::new();
    for f in crate::solar::auswerten(b).felder.iter().filter(|f| f.dach == d.id) {
        let (mut n, mut summe) = (0, 0.);
        for p in f.plaetze.iter().filter(|p| p.grund.is_none()) {
            let ring = ccw(p.ecken.to_vec());
            let x: f64 = gruen.iter().map(|s| signed(&und(ring.clone(), &s.ring)).abs()).sum();
            if x > 1e-4 {
                n += 1;
                summe += x;
            }
        }
        if n > 0 {
            out.push((f.name.clone(), n, summe, f.reihen.is_none()));
        }
    }
    out
}
