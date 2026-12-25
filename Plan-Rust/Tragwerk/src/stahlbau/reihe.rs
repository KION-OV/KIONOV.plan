//! STR-07 · Warmgewalzte I- und H-Profile als Suchreihe. Hinterlegt sind nur
//! die Nennmaße. Alle Querschnittswerte rechnet `Profil::werte`.
use super::profil::{Form, Profil};
use crate::{bemessung::stahl::mm, bilanz::Rolle, system::Körper};

/// h, b, Steg, Gurt und Ausrundungsradius in mm.
type Masse = [f64; 5];

const IPE_QUELLE: &str = "IPE 80 bis 600 · Nennmaße nach EN 10365:2017, abgelesen bei eurocodeapplied.com/design/en1993/ipe-hea-heb-hem-design-properties. Lieferbarkeit und Produktnorm im Projekt klären.";
const HE_QUELLE: &str = "HE 100 bis 1000 A und B · Nennmaße nach DIN 1025-3 und DIN 1025-2, abgelesen bei boltsparts.github.io (HEAProfile, HEBProfile). Lieferbarkeit und Produktnorm im Projekt klären.";
const TORSION: &str = "Iₜ und Iω der Reihe · Näherung SCI P385 des vorhandenen Stahlnachweises, IPE 300 und HE 200 B mit den hinterlegten Tabellenwerten.";

const IPE: [(u16, Masse); 18] = [
    (80, [80., 46., 3.8, 5.2, 5.]),
    (100, [100., 55., 4.1, 5.7, 7.]),
    (120, [120., 64., 4.4, 6.3, 7.]),
    (140, [140., 73., 4.7, 6.9, 7.]),
    (160, [160., 82., 5., 7.4, 9.]),
    (180, [180., 91., 5.3, 8., 9.]),
    (200, [200., 100., 5.6, 8.5, 12.]),
    (220, [220., 110., 5.9, 9.2, 12.]),
    (240, [240., 120., 6.2, 9.8, 15.]),
    (270, [270., 135., 6.6, 10.2, 15.]),
    (300, [300., 150., 7.1, 10.7, 15.]),
    (330, [330., 160., 7.5, 11.5, 18.]),
    (360, [360., 170., 8., 12.7, 18.]),
    (400, [400., 180., 8.6, 13.5, 21.]),
    (450, [450., 190., 9.4, 14.6, 21.]),
    (500, [500., 200., 10.2, 16., 21.]),
    (550, [550., 210., 11.1, 17.2, 24.]),
    (600, [600., 220., 12., 19., 24.]),
];
const HEA: [(u16, Masse); 24] = [
    (100, [96., 100., 5., 8., 12.]),
    (120, [114., 120., 5., 8., 12.]),
    (140, [133., 140., 5.5, 8.5, 12.]),
    (160, [152., 160., 6., 9., 15.]),
    (180, [171., 180., 6., 9.5, 15.]),
    (200, [190., 200., 6.5, 10., 18.]),
    (220, [210., 220., 7., 11., 18.]),
    (240, [230., 240., 7.5, 12., 21.]),
    (260, [250., 260., 7.5, 12.5, 24.]),
    (280, [270., 280., 8., 13., 24.]),
    (300, [290., 300., 8.5, 14., 27.]),
    (320, [310., 300., 9., 15.5, 27.]),
    (340, [330., 300., 9.5, 16.5, 27.]),
    (360, [350., 300., 10., 17.5, 27.]),
    (400, [390., 300., 11., 19., 27.]),
    (450, [440., 300., 11.5, 21., 27.]),
    (500, [490., 300., 12., 23., 27.]),
    (550, [540., 300., 12.5, 24., 27.]),
    (600, [590., 300., 13., 25., 27.]),
    (650, [640., 300., 13.5, 26., 27.]),
    (700, [690., 300., 14.5, 27., 27.]),
    (800, [790., 300., 15., 28., 30.]),
    (900, [890., 300., 16., 30., 30.]),
    (1000, [990., 300., 16.5, 31., 30.]),
];
const HEB: [(u16, Masse); 24] = [
    (100, [100., 100., 6., 10., 12.]),
    (120, [120., 120., 6.5, 11., 12.]),
    (140, [140., 140., 7., 12., 12.]),
    (160, [160., 160., 8., 13., 15.]),
    (180, [180., 180., 8.5, 14., 15.]),
    (200, [200., 200., 9., 15., 18.]),
    (220, [220., 220., 9.5, 16., 18.]),
    (240, [240., 240., 10., 17., 21.]),
    (260, [260., 260., 10., 17.5, 24.]),
    (280, [280., 280., 10.5, 18., 24.]),
    (300, [300., 300., 11., 19., 27.]),
    (320, [320., 300., 11.5, 20.5, 27.]),
    (340, [340., 300., 12., 21.5, 27.]),
    (360, [360., 300., 12.5, 22.5, 27.]),
    (400, [400., 300., 13.5, 24., 27.]),
    (450, [450., 300., 14., 26., 27.]),
    (500, [500., 300., 14.5, 28., 27.]),
    (550, [550., 300., 15., 29., 27.]),
    (600, [600., 300., 15.5, 30., 27.]),
    (650, [650., 300., 16., 31., 27.]),
    (700, [700., 300., 17., 32., 27.]),
    (800, [800., 300., 17.5, 33., 30.]),
    (900, [900., 300., 18.5, 35., 30.]),
    (1000, [1000., 300., 19., 36., 30.]),
];

/// Ein Profil mit Namen. `flaeche_mm2` bestimmt die Reihenfolge der Suche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Walzform {
    pub name: String,
    pub b: f64,
    pub h: f64,
    pub profil: Profil,
    pub flaeche_mm2: f64,
    masse: Masse,
}
impl Walzform {
    fn neu(name: String, masse: Masse) -> Option<Self> {
        let [h_mm, b_mm, steg_mm, gurt_mm, radius_mm] = masse;
        let profil = match name.as_str() {
            "IPE 300" => Profil::ipe300(),
            "HE 200 B" => Profil::heb200(),
            _ => Profil {
                form: Form::Walz,
                steg_mm,
                gurt_mm,
                radius_mm,
                innenradius_mm: 0.,
                quer: false,
                katalog: None,
            },
        };
        let (b, h) = (b_mm / 1000., h_mm / 1000.);
        let flaeche_mm2 = profil.werte(b, h).ok()?.a_mm2;
        Some(Self {
            name,
            b,
            h,
            profil,
            flaeche_mm2,
            masse,
        })
    }
    fn passt(&self, t: &Körper) -> bool {
        t.stahlprofil.as_ref().is_some_and(|p| {
            p.form == Form::Walz
                && [t.h * 1000., t.b * 1000., p.steg_mm, p.gurt_mm, p.radius_mm]
                    .iter()
                    .zip(self.masse)
                    .all(|(ist, soll)| (ist - soll).abs() < 0.05)
        })
    }
    /// Derselbe Stab mit diesem Profil in der vorhandenen Lage.
    pub fn einsetzen(&self, t: &Körper) -> Körper {
        let mut t = t.clone();
        (t.b, t.h) = (self.b, self.h);
        t.stahlprofil = Some(self.profil.clone().mit_lage(t.profil_quer()));
        t
    }
}
fn ipe() -> Vec<Walzform> {
    IPE.into_iter()
        .filter_map(|(n, m)| Walzform::neu(format!("IPE {n}"), m))
        .collect()
}
fn he() -> Vec<Walzform> {
    let reihe = |r: [(u16, Masse); 24], art: char| {
        r.into_iter()
            .filter_map(move |(n, m)| Walzform::neu(format!("HE {n} {art}"), m))
    };
    reihe(HEA, 'A').chain(reihe(HEB, 'B')).collect()
}

/// Suchbereich eines Stabs mit dem vorhandenen Profil an seinem Platz.
pub(crate) struct Suchreihe {
    pub profile: Vec<Walzform>,
    /// Name des vorhandenen Profils.
    pub jetzt: String,
    pub quellen: Vec<String>,
    /// Es gibt keine Reihe mit Quelle. Nur das vorhandene Profil zählt.
    pub ohne_reihe: bool,
}
/// Ein IPE bleibt ein IPE, ein HE-Profil bleibt in den Reihen A und B. Sonst
/// passen Breite und Anschlüsse nicht mehr zum Entwurf. Ein gewalztes Profil
/// mit anderen Maßen sucht in allen Reihen. Für Rohre, Vollprofile und
/// geschweißte Träger ist keine Reihe hinterlegt. Dort kommen nur Profile in
/// Frage, die im Modell mit demselben Werkstoff schon vorkommen.
pub(crate) fn suchreihe(t: &Körper, teile: &[Körper]) -> Option<Suchreihe> {
    let p = t.stahlprofil.as_ref()?;
    p.werte(t.b, t.h).ok()?;
    let jetzt = bezeichnung(t);
    let eigen = |t: &Körper| -> Option<Walzform> {
        let p = t.stahlprofil.as_ref()?;
        Some(Walzform {
            name: bezeichnung(t),
            b: t.b,
            h: t.h,
            profil: p.clone(),
            flaeche_mm2: p.werte(t.b, t.h).ok()?.a_mm2,
            masse: [t.h * 1000., t.b * 1000., p.steg_mm, p.gurt_mm, p.radius_mm],
        })
    };
    let quelle = |q: &[&str]| q.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let ohne_reihe = p.form != Form::Walz;
    let (mut profile, quellen) = if ohne_reihe {
        let andere = teile.iter().filter(|x| {
            x.rolle == Rolle::Tragend
                && !x.flaeche
                && x.material == t.material
                && x.stahlprofil.as_ref().is_some_and(|y| y.form == p.form)
        });
        (andere.filter_map(eigen).collect(), vec![])
    } else if ipe().iter().any(|x| x.name == jetzt) {
        (ipe(), quelle(&[IPE_QUELLE, TORSION]))
    } else if he().iter().any(|x| x.name == jetzt) {
        (he(), quelle(&[HE_QUELLE, TORSION]))
    } else {
        let alle: Vec<_> = ipe().into_iter().chain(he()).collect();
        (alle, quelle(&[IPE_QUELLE, HE_QUELLE, TORSION]))
    };
    // Das vorhandene Profil behält seine eigenen Kennwerte.
    profile.retain(|x| x.name != jetzt);
    profile.push(eigen(t)?);
    profile.sort_by(|a, b| {
        a.flaeche_mm2
            .total_cmp(&b.flaeche_mm2)
            .then_with(|| a.name.cmp(&b.name))
    });
    profile.dedup_by(|a, b| a.name == b.name);
    Some(Suchreihe {
        profile,
        jetzt,
        quellen,
        ohne_reihe,
    })
}
/// Name aus der Reihe, sonst Form und Maße in mm.
pub(crate) fn bezeichnung(t: &Körper) -> String {
    let Some(p) = &t.stahlprofil else {
        return format!("{} × {}", mm(t.h * 1000.), mm(t.b * 1000.));
    };
    if let Some(x) = ipe().into_iter().chain(he()).find(|x| x.passt(t)) {
        return x.name;
    }
    let mut name = format!(
        "{} {} × {}",
        p.form.titel(),
        mm(t.h * 1000.),
        mm(t.b * 1000.)
    );
    for x in [p.steg_mm, p.gurt_mm] {
        if x > 0. {
            name.push_str(&format!(" × {}", mm(x)));
        }
    }
    name
}
/// Art des Profils, damit nur Gleiches mit Gleichem getauscht wird.
pub(crate) fn form(p: &Profil) -> &'static str {
    p.form.titel()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fläche in mm², Iy und Iz in cm⁴ aus der Tabelle. Ein Zahlendreher in
    /// den Nennmaßen fiele hier auf.
    #[test]
    fn nennmasse_ergeben_die_tabellenwerte() {
        for (name, a, iy, iz) in [
            ("IPE 80", 764., 80.14, 8.489),
            ("IPE 100", 1032., 171., 15.92),
            ("IPE 120", 1321., 317.8, 27.67),
            ("IPE 140", 1643., 541.2, 44.92),
            ("IPE 160", 2009., 869.3, 68.31),
            ("IPE 180", 2395., 1317., 100.9),
            ("IPE 200", 2848., 1943., 142.4),
            ("IPE 220", 3337., 2772., 204.9),
            ("IPE 240", 3912., 3892., 283.6),
            ("IPE 270", 4595., 5790., 419.9),
            ("IPE 300", 5381., 8356., 603.8),
            ("IPE 330", 6261., 11770., 788.1),
            ("IPE 360", 7273., 16270., 1043.),
            ("IPE 400", 8446., 23130., 1318.),
            ("IPE 450", 9882., 33740., 1676.),
            ("IPE 500", 11552., 48200., 2142.),
            ("IPE 550", 13442., 67120., 2668.),
            ("IPE 600", 15598., 92080., 3387.),
            ("HE 100 A", 2120., 349., 134.),
            ("HE 100 B", 2600., 450., 167.),
        ] {
            let x = ipe()
                .into_iter()
                .chain(he())
                .find(|x| x.name == name)
                .unwrap_or_else(|| panic!("{name} fehlt"));
            let q = x.profil.werte(x.b, x.h).unwrap();
            for (ist, soll) in [(q.a_mm2, a), (q.iy_mm4 / 1e4, iy), (q.iz_mm4 / 1e4, iz)] {
                assert!(
                    (ist / soll - 1.).abs() < 0.004,
                    "{name} · {ist} statt {soll}"
                );
            }
        }
    }
    #[test]
    fn jede_reihe_ist_vollstaendig_und_steigt() {
        let he = he();
        assert_eq!(ipe().len(), IPE.len());
        assert_eq!(he.len(), HEA.len() + HEB.len());
        let (a, b) = he.split_at(HEA.len());
        for r in [&ipe()[..], a, b] {
            for w in r.windows(2) {
                assert!(w[0].flaeche_mm2 < w[1].flaeche_mm2, "{}", w[1].name);
                assert!(w[0].h < w[1].h, "{}", w[1].name);
            }
        }
    }
}
