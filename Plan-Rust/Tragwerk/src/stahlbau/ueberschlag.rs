//! LIVE-05 · Zugang des Überschlags zum Stahlstab.
//!
//! Gerechnet wird mit [`Tragfaehigkeit::pruefen`]. Stahlsorte, Lagerung und
//! seitliche Haltung sind feste Startannahmen. Es entsteht nie ein Nachweis
//! und kein bestätigter Stand.
use super::*;
use crate::ueberschlag::stab::Stab;
use stabilitaet::Haltung;

const FAELLE: [[f64; 2]; 2] = [[1.35, 0.], [1.35, 1.5]];
/// Übliche Grenze l/300 für die Durchbiegung. Die Norm legt keine fest.
const DURCHBIEGUNG: f64 = 300.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Werte {
    pub trag: f64,
    pub verformung: f64,
}

fn koerper(p: &Profil, [b, h]: [f64; 2], laenge: f64) -> Körper {
    Körper {
        b,
        h,
        e_gpa: 210.,
        nu: Some(0.3),
        rolle: Rolle::Tragend,
        stahlprofil: Some(p.clone()),
        punkte: Some([[0.; 3], [laenge, 0., 0.]]),
        ..Default::default()
    }
}
fn vorlage(laenge: f64, kippen: Kippen) -> Eingabe {
    Eingabe {
        land: "DE".into(),
        region: "Überschlag".into(),
        norm: "DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2015-08".into(),
        anwendung: "Überschlag beim Zeichnen".into(),
        quelle: "Startannahmen des Überschlags".into(),
        national: NationaleWerte::din(),
        stahl: Stahl {
            sorte: "S235".into(),
            nenn: 235,
            fy_mpa: 235.,
            fu_mpa: 360.,
            abgedeckt_bis_mm: 40.,
            produkt: "Walzprofil, Annahme".into(),
        },
        knicklaenge_m: [laenge; 3],
        stabilitaet: "Beidseitig gelenkig gehalten, Gebäude ausgesteift".into(),
        kippen,
        ungeschwaecht: true,
        ausgesteift: true,
        regeln: true,
        manuell: true,
        schnitte: vec![Handwert {
            fall: "Überschlag".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}
fn trag(m: &Modell, v: &Eingabe, proben: &[stabschnitt::Probe]) -> R<f64> {
    let r = Tragfaehigkeit::pruefen(m, v, "Überschlag", proben)?;
    match r.stab {
        Some(_) => Ok(r.ausnutzung),
        None => Err(r.offen.into_iter().next_back().unwrap_or_default()),
    }
}
fn probe(x_m: f64, values: [f64; 6]) -> stabschnitt::Probe {
    stabschnitt::Probe {
        x_m,
        element_index: 0,
        side: "manuell",
        values,
    }
}

/// Eigengewicht in kN/m, Maße in m.
pub(crate) fn gewicht(p: &Profil, [b, h]: [f64; 2]) -> R<f64> {
    Ok(78.5 * p.fem(b, h)?[0])
}
/// Auslastung einer Stütze unter mittiger Last G und Q in kN.
pub(crate) fn druckstab(p: &Profil, masse: [f64; 2], laenge: f64, n: [f64; 2]) -> R<f64> {
    let kippen = Kippen {
        art: Haltung::Gehalten,
        beleg: "Mittige Last ohne Biegung".into(),
        ..Default::default()
    };
    let v = vorlage(laenge, kippen);
    let t = koerper(p, masse, laenge);
    let s = System::default();
    let m = v.modell(&s, &t)?;
    let nd = FAELLE[1][0] * n[0] + FAELLE[1][1] * n[1];
    trag(&m, &v, &[probe(0., [-nd, 0., 0., 0., 0., 0.])])
}
/// Bemisst ein Feld mit zwei Auflagern samt Überständen.
pub(crate) fn traeger(p: &Profil, masse: [f64; 2], feld: &Stab) -> R<Werte> {
    let mut w = Werte::default();
    let s = System::default();
    for stab in [feld.clone(), feld.ohne_ueberstand()] {
        let kippen = Kippen {
            // Die Last greift oben an und hält den Träger nicht seitlich.
            art: Haltung::Gabel,
            laenge_m: stab.spannweite(),
            k: 1.,
            kw: 1.,
            c1: 1.127,
            c2: 0.454,
            zg_mm: masse[1] * 500.,
            beleg: "Gabellager an beiden Auflagern, Gleichlast am Obergurt".into(),
            ..Default::default()
        };
        let v = vorlage(stab.laenge, kippen);
        let t = koerper(p, masse, stab.laenge);
        let m = v.modell(&s, &t)?;
        for f in FAELLE {
            let mut proben = vec![];
            for a in stab.verlauf(f) {
                let null = a.v[0] / (a.v[0] - a.v[1]);
                for t in [0., if null > 0. && null < 1. { null } else { 0.5 }, 1.] {
                    let [q, my] = a.wert(t);
                    proben.push(probe(a.a + t * (a.b - a.a), [0., 0., q, 0., my, 0.]));
                }
            }
            w.trag = w.trag.max(trag(&m, &v, &proben)?);
        }
        let ei = E * 1000. * m.q.iy_mm4 * 1e-12;
        let durch = stab.durchbiegung([1., 1.], ei);
        w.verformung = w.verformung.max(durch * DURCHBIEGUNG / stab.spannweite());
    }
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sollwert: Plan-Rust/Test/LIVE-05/Handrechnung.md, Abschnitt 6.
    #[test]
    fn stuetze_heb_200() {
        let p = Profil::heb200();
        // 1,35 · 400 + 1,5 · 306,667 = 1000 kN.
        let eta = druckstab(&p, [0.2, 0.2], 3., [400., 306.667]).unwrap();
        assert!((eta - 0.78).abs() <= 0.01, "{eta}");
        assert!((gewicht(&p, [0.2, 0.2]).unwrap() - 0.613).abs() < 0.005);
    }
}
