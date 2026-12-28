//! Rechner mit erfundenen Werten für Prüfungen und Prüfbilder. In der Anwendung
//! kommen sie nie vor. Die Formeln stehen im Prüfblatt unter
//! `Test/LIVE-04/Pruefblatt.csv` und lassen sich von Hand nachrechnen.
use super::schritt::zeichnung;
use crate::{
    detail::Basis,
    kern::Kind,
    mitrechnung::{Abbruch, Fach, Guete, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe},
};
use std::sync::Arc;

/// Eine Wand mit mindestens einem Fenster. Wände ohne Fenster zählen nicht mit.
struct Fassade {
    ort: (usize, u32),
    netto: f64,
    glas: f64,
    /// Dämmdicke in Millimetern.
    daemmung: f64,
    holzfaser: bool,
    /// Ort, Breite und Fläche.
    fenster: Vec<((usize, u32), f64, f64)>,
}
fn fassaden(m: &Modellstand) -> Vec<Fassade> {
    let n = m.book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut v = Vec::new();
    for ix in 0..n {
        let Some(d) = zeichnung(&m.doc, &m.book, ix) else { continue };
        for w in d.items.iter().filter(|i| i.kind == Kind::Wall) {
            let fenster: Vec<_> = d
                .items
                .iter()
                .filter(|f| f.kind == Kind::Window && f.host == w.id)
                .map(|f| ((ix, f.id), f.a.dist(f.b), f.a.dist(f.b) * f.height))
                .collect();
            let Some(basis) = Basis::read(d, w.id).filter(|_| !fenster.is_empty()) else { continue };
            let s = m.book.spec(&basis);
            let glas: f64 = fenster.iter().map(|f| f.2).sum();
            v.push(Fassade {
                ort: (ix, w.id),
                netto: w.a.dist(w.b) * w.height - glas,
                glas,
                daemmung: s.insulation as f64,
                holzfaser: s.wood,
                fenster,
            });
        }
    }
    v
}
fn u_wand(f: &Fassade) -> f64 {
    1. / (1. + f.daemmung / 1000. / 0.04)
}

#[derive(Clone, Copy)]
struct Pruefrechner(Fach);
impl Rechner for Pruefrechner {
    fn fach(&self) -> Fach {
        self.0
    }
    fn rechne(&self, m: &Modellstand, halt: &Abbruch) -> Result<Option<Stand>, String> {
        if halt.gesetzt() {
            return Ok(None);
        }
        let alle = fassaden(m);
        let fenster = || alle.iter().flat_map(|f| &f.fenster);
        let mut s = Stand {
            guete: Guete::Ueberschlag,
            annahmen: vec!["Erfundene Prüfwerte ohne fachliche Bedeutung.".into()],
            ..Default::default()
        };
        let melden = |stufe, text: String, rat: &str, ort| Meldung { stufe, text, rat: Some(rat.into()), ort: Some(ort) };
        let (name, wert, einheit) = match self.0 {
            Fach::Kosten => {
                let mut summe = 0.;
                for f in &alle {
                    summe += 200. * f.netto + 600. * f.glas;
                    if f.holzfaser {
                        s.offen.push(format!("Preis für Holzfaser {:.0} mm", f.daemmung));
                    } else {
                        summe += 0.5 * f.daemmung * f.netto;
                    }
                }
                ("Baukosten", summe, "EUR")
            }
            Fach::Tragwerk => {
                let last = |b: f64| (b / 2.5).powi(2) * 100.;
                for (ort, breite, _) in fenster().filter(|f| last(f.1) > 100.001) {
                    s.meldungen.push(melden(
                        Stufe::Problem,
                        format!("Der Sturz über Fenster {} ist zu {:.0} % ausgelastet.", ort.1, last(*breite)),
                        "Das Fenster schmaler planen.",
                        *ort,
                    ));
                }
                ("Auslastung Sturz", fenster().map(|f| last(f.1)).fold(0., f64::max), "%")
            }
            Fach::Energie => {
                for f in alle.iter().filter(|f| u_wand(f) > 0.18) {
                    s.meldungen.push(melden(
                        Stufe::Info,
                        "Durch diese Wand geht viel Wärme verloren.".into(),
                        "Die Dämmung dicker planen.",
                        f.ort,
                    ));
                }
                let watt = alle.iter().map(|f| (f.netto * u_wand(f) + f.glas * 1.) * 30.).sum();
                ("Heizlast", watt, "W")
            }
            Fach::Raumluft => {
                for (ort, _, flaeche) in fenster().filter(|f| f.2 * 40. > 150.001) {
                    s.meldungen.push(melden(
                        Stufe::Warnung,
                        format!("Hinter Fenster {} ist es {:.0} h im Jahr zu warm.", ort.1, flaeche * 40.),
                        "Weniger Glas oder ein Sonnenschutz.",
                        *ort,
                    ));
                }
                ("Übertemperatur", fenster().map(|f| f.2 * 40.).sum(), "h")
            }
        };
        s.werte = vec![Kennwert { name: name.into(), wert, einheit: einheit.into() }];
        Ok(Some(s))
    }
}
pub(crate) fn alle() -> Vec<Arc<dyn Rechner>> {
    super::vergleich::FAECHER.into_iter().map(|f| Arc::new(Pruefrechner(f)) as Arc<dyn Rechner>).collect()
}
