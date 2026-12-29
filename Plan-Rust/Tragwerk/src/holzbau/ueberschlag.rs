//! LIVE-05 · Zugang des Überschlags zur Holzbemessung.
//!
//! Gerechnet wird mit [`tragfaehigkeit`] und [`verformung`] und den deutschen
//! Regeln in Nutzungsklasse 1. Festigkeitsklasse und Kipphaltung sind feste
//! Startannahmen. Es entsteht nie ein Nachweis und kein bestätigter Stand.
use super::*;
use crate::ueberschlag::stab::Stab;

pub(crate) const NORM: &str = "DIN EN 1995-1-1:2010-12 mit A2:2014-07 und NA:2013-08";
/// Mittlere Wichte von Nadelholz in kN/m³.
pub(crate) const WICHTE: f64 = 5.;

/// Rechteckiger Holzquerschnitt, Maße in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Holz {
    pub b: f64,
    pub h: f64,
    /// Brettschichtholz GL24h, sonst Vollholz C24.
    pub bsh: bool,
}
/// Dauer der veränderlichen Last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dauerlast {
    /// Schnee unter 1000 m Höhe wirkt kurz, Nutzlast mittellang.
    pub kurz: bool,
    pub psi2: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Werte {
    pub biegung: f64,
    pub schub: f64,
    pub verformung: f64,
}

/// DIN EN 1990/NA: nur ständig und ständig mit einer veränderlichen Last.
const FAELLE: [[f64; 2]; 2] = [[1.35, 0.], [1.35, 1.5]];
/// Nenner der Grenzdurchbiegung für Anfang, Ende und Netto nach
/// DIN EN 1995-1-1/NA zu 7.2, Feld und Kragarm.
const FELD: [f64; 3] = [300., 200., 300.];
const KRAG: [f64; 3] = [150., 100., 150.];

fn vorlage(bsh: bool, q: Dauerlast) -> Eingabe {
    // DIN EN 1995-1-1/NA Tabelle NA.1: Schnee kurz, Lagerräume lang, sonst mittel.
    let kled = if q.kurz {
        Kled::Kurz
    } else if q.psi2 >= 0.8 {
        Kled::Lang
    } else {
        Kled::Mittel
    };
    let dauer = |kled| Dauer {
        kled,
        quelle: "Überschlag".into(),
    };
    Eingabe {
        land: "DE".into(),
        regelwerk: DE.into(),
        holz: if bsh { Stoff::gl24h() } else { Stoff::c24() },
        nk: 1,
        dauer: BTreeMap::from([
            ("G".to_owned(), dauer(Kled::Staendig)),
            ("Q".to_owned(), dauer(kled)),
        ]),
        stabil: Stabil {
            kippen: Kippform::Gehalten,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn fall(name: &str, kind: &'static str, [g, q]: [f64; 2]) -> Fall {
    Fall {
        case: name.into(),
        kind,
        leading: None,
        factors: BTreeMap::from([("G".to_owned(), g), ("Q".to_owned(), q)]),
        formel: "",
    }
}
fn profil(holz: &Holz, laenge: f64) -> Profil {
    Profil::neu(&Körper {
        b: holz.b,
        h: holz.h,
        punkte: Some([[0.; 3], [laenge, 0., 0.]]),
        ..Default::default()
    })
}
fn segmente(stab: &Stab, f: [f64; 2]) -> R<Vec<Segment>> {
    stab.verlauf(f)
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let ufer = |k: usize| [0., 0., a.v[k], 0., a.m[k], 0.];
            Segment::aus(a.a, a.b, i, ufer(0), ufer(1))
        })
        .collect()
}

/// Biegung, Schub und Durchbiegung eines Felds mit zwei Auflagern. Lasten
/// wirken quer zum Stab, das Kippen gilt durch die Beplankung als gehalten.
pub(crate) fn biegestab(holz: &Holz, feld: &Stab, q: Dauerlast) -> R<Werte> {
    let v = vorlage(holz.bsh, q);
    let p = v.parameter()?;
    let mut w = Werte::default();
    let ohne = feld.ohne_ueberstand();
    // Überstände entlasten das Feld. Beide Lagen zählen, die größere gilt.
    let lagen = if ohne == *feld { vec![ohne] } else { vec![feld.clone(), ohne] };
    for stab in &lagen {
        let profil = profil(holz, stab.laenge);
        for f in FAELLE {
            let z = tragfaehigkeit::bemessen(
                &v,
                &profil,
                &p,
                &fall("GZT", "ULS_STR", f),
                &segmente(stab, f)?,
                &Netz::default(),
                &[],
                &mut BTreeSet::new(),
            )?;
            let eta = |name: &str| z.vergleiche.get(name).map_or(0., |s| s.eta);
            w.biegung = w.biegung.max(eta("N und Biegung y · 6.1.6 und 6.2.3/4"));
            w.schub = w.schub.max(eta("Schub z · 6.1.7"));
        }
        let (kurz, lang) = ([1., 1.], [1., q.psi2]);
        let (inst, quasi) = (segmente(stab, kurz)?, segmente(stab, lang)?);
        let [a, b] = [stab.lager[0], stab.lager[1]];
        for (von, bis, system, grenzen) in [
            (a, b, Systemart::Sehne, FELD),
            (0., a, Systemart::KragarmB, KRAG),
            (b, stab.laenge, Systemart::KragarmA, KRAG),
        ] {
            if bis - von < 0.05 {
                continue;
            }
            let teil = Feld {
                anfang_m: von,
                ende_m: bis,
                system,
                grenzen: [grenzen; 2],
                ..Default::default()
            };
            let z = verformung::bemessen(
                &v,
                &profil,
                &p,
                &fall("GZG", "SLS_CHAR", kurz),
                &inst,
                Some(&fall("GZG quasi-ständig", "SLS_QP", lang)),
                Some(&quasi),
                &teil,
                None,
            )?;
            w.verformung = z.richtungen[1].iter().map(|d| d.eta).fold(w.verformung, f64::max);
        }
    }
    Ok(w)
}

/// Auslastung einer beidseitig gelenkig gehaltenen Holzstütze unter
/// mittiger Last G und Q in kN.
pub(crate) fn druckstab(holz: &Holz, laenge: f64, n: [f64; 2]) -> R<f64> {
    let mittel = Dauerlast { kurz: false, psi2: 0.3 };
    let mut v = vorlage(holz.bsh, mittel);
    v.stabil.knicklaenge_m = [laenge; 2];
    let p = v.parameter()?;
    let profil = profil(holz, laenge);
    let mut eta = 0_f64;
    for f in FAELLE {
        let ufer = [-(f[0] * n[0] + f[1] * n[1]), 0., 0., 0., 0., 0.];
        let z = tragfaehigkeit::bemessen(
            &v,
            &profil,
            &p,
            &fall("GZT", "ULS_STR", f),
            &[Segment::aus(0., laenge, 0, ufer, ufer)?],
            &Netz::default(),
            &[],
            &mut BTreeSet::new(),
        )?;
        eta = eta.max(z.maximal);
    }
    Ok(eta)
}
