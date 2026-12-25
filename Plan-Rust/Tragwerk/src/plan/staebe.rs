//! STR-11 · Stützen und Träger aus PLAN CAD-13. Achse, Höhen und Querschnitt
//! kommen aus dem Projektkopf. Steifigkeit und Lasten bleiben zuzuordnen.
use super::{uebergabe::Meldung, Bauteil, Lage, Pt};
use crate::bilanz::{Quelle, Querschnitt};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
pub(super) struct Tragwerk {
    #[serde(default)]
    stuetzen: BTreeMap<u32, Value>,
    #[serde(default)]
    traeger: BTreeMap<u32, Value>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "form")]
enum Form {
    Rechteck { breite: f64, tiefe: f64 },
    Rund { durchmesser: f64 },
    Profil { reihe: String, nenn: u32 },
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bezug {
    Geschoss,
    DeckeDarueber,
}
#[derive(Clone, Copy, Deserialize)]
struct Kante {
    bezug: Bezug,
    #[serde(default)]
    versatz: f64,
}
#[derive(Deserialize)]
struct Stuetze {
    id: u32,
    ebene: usize,
    fuss: Pt,
    querschnitt: Form,
    #[serde(default)]
    drehung: f64,
    unten: Option<Kante>,
    oben: Option<Kante>,
    stoff: String,
}
#[derive(Deserialize)]
struct Traeger {
    id: u32,
    ebene: usize,
    a: Pt,
    b: Pt,
    querschnitt: Form,
    #[serde(default)]
    unter_decke: f64,
    stoff: String,
}
/// Höhe, Breite, Steg und Flansch wie in PLAN `stuetze::profilmasse`. Der
/// Walzradius ergänzt die Normreihe, PLAN zeichnet ohne Ausrundung.
fn profil(reihe: &str, nenn: u32) -> Option<[f64; 5]> {
    Some(match (reihe, nenn) {
        ("hea", 160) => [152., 160., 6., 9., 15.],
        ("hea", 200) => [190., 200., 6.5, 10., 18.],
        ("hea", 240) => [230., 240., 7.5, 12., 21.],
        ("hea", 300) => [290., 300., 8.5, 14., 27.],
        ("heb", 160) => [160., 160., 8., 13., 15.],
        ("heb", 200) => [200., 200., 9., 15., 18.],
        ("heb", 240) => [240., 240., 10., 17., 21.],
        ("heb", 300) => [300., 300., 11., 19., 27.],
        _ => return None,
    })
}
struct Schnitt {
    /// Quer zur Achse beziehungsweise in lokaler x-Richtung von PLAN.
    breite: f64,
    /// Trägerhöhe beziehungsweise lokale y-Richtung von PLAN.
    tiefe: f64,
    quelle: Querschnitt,
    rund: bool,
}
impl Form {
    fn lesen(&self, f: f64) -> Result<Schnitt, String> {
        let (breite, tiefe, name, profil_mm) = match self {
            Self::Rechteck { breite, tiefe } => (breite * f, tiefe * f, "Rechteck".into(), None),
            Self::Rund { durchmesser } => {
                let d = durchmesser * f;
                (d, d, format!("Rund Ø {:.0} mm", d * 1000.), None)
            }
            Self::Profil { reihe, nenn } => {
                let [h, b, steg, gurt, radius] = profil(reihe, *nenn)
                    .ok_or_else(|| format!("Stahlprofil {reihe} {nenn} nicht hinterlegt"))?;
                (
                    b / 1000.,
                    h / 1000.,
                    format!("{} {nenn}", reihe.to_uppercase()),
                    Some([steg, gurt, radius]),
                )
            }
        };
        if ![breite, tiefe].iter().all(|v| (0.001..=10.).contains(v)) {
            return Err("Querschnittsmaße ungültig".into());
        }
        Ok(Schnitt {
            breite,
            tiefe,
            quelle: Querschnitt {
                name,
                profil_mm,
                quer: false,
            },
            rund: matches!(self, Self::Rund { .. }),
        })
    }
}
fn gueltig(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs().max(p.y.abs()) <= 1e5
}
const RUND: &str = "Runder Vollquerschnitt · im Tragwerk nicht hinterlegt, Ersatzquerschnitt oder Kennwerte einzeln festlegen";
fn stuetze(v: &Value, id: u32, l: &Lage) -> Result<Bauteil, String> {
    let s = Stuetze::deserialize(v).map_err(|e| format!("Angaben unlesbar. {e}"))?;
    if s.id != id {
        return Err("Kennung und Eintrag widersprechen sich".into());
    }
    let mut q = s.querschnitt.lesen(l.f)?;
    let (ffb, licht) = l.geschoss(s.ebene)?;
    let z = |k: Option<Kante>, sonst: Bezug| {
        let k = k.unwrap_or(Kante {
            bezug: sonst,
            versatz: 0.,
        });
        let basis = match k.bezug {
            Bezug::Geschoss => ffb,
            Bezug::DeckeDarueber => ffb + licht,
        };
        basis + k.versatz * l.f
    };
    let unten = z(s.unten, Bezug::Geschoss);
    let oben = z(s.oben, Bezug::DeckeDarueber);
    let fuss = s.fuss.mal(l.f);
    if !gueltig(fuss) || !(0.01..=1000.).contains(&(oben - unten)) || !s.drehung.is_finite() {
        return Err("Fußpunkt, Stützenhöhe oder Drehung ungültig".into());
    }
    // Lotrechte Stäbe haben im Fachmodell feste Achsen, lokal z liegt in
    // Welt-x. Bei 90° und 270° liegt der Steg eines Profils dort. Bei 0° und
    // 180° liegt er in Welt-y, das Profil ist also um 90° gedreht.
    let viertel = (s.drehung / 90.).round();
    let gerade = (s.drehung - viertel * 90.).abs() < 1e-6;
    let quer = viertel.rem_euclid(2.) == 1.;
    let mut annahmen = vec![];
    let (dicke, hoehe) = if q.quelle.profil_mm.is_some() {
        q.quelle.quer = gerade && !quer;
        if !gerade {
            annahmen.push(format!("Profil {} mit Drehung {:.1}° · Hauptachsen im Tragwerk nur in 90°-Schritten drehbar, Querschnitt einzeln festlegen", q.quelle.name, s.drehung));
        }
        (q.breite, q.tiefe)
    } else {
        if q.rund {
            annahmen.push(RUND.into());
        } else if !gerade {
            annahmen.push(format!("Drehung {:.1}° · Hauptachsen im Tragwerk nicht drehbar, Querschnitt einzeln festlegen", s.drehung));
        }
        if quer {
            (q.breite, q.tiefe)
        } else {
            (q.tiefe, q.breite)
        }
    };
    Ok(Bauteil {
        token: format!("stuetze/{id}"),
        art: "Stütze".into(),
        geschoss: s.ebene,
        a: fuss,
        b: fuss,
        dicke,
        hoehe,
        bezug: None,
        fach: Quelle {
            linie: Some([[fuss.x, fuss.y, unten], [fuss.x, fuss.y, oben]]),
            material: Some(s.stoff),
            querschnitt: Some(q.quelle),
            titel: Some(format!("Stütze S-{id:02}")),
            annahmen,
            ..Default::default()
        },
    })
}
fn traeger(v: &Value, id: u32, l: &Lage) -> Result<Bauteil, String> {
    let t = Traeger::deserialize(v).map_err(|e| format!("Angaben unlesbar. {e}"))?;
    if t.id != id {
        return Err("Kennung und Eintrag widersprechen sich".into());
    }
    let q = t.querschnitt.lesen(l.f)?;
    let (ffb, licht) = l.geschoss(t.ebene)?;
    let (a, b) = (t.a.mal(l.f), t.b.mal(l.f));
    // Schwerachse. PLAN misst bis zur Oberkante des Trägers.
    let z = ffb + licht - t.unter_decke * l.f - q.tiefe / 2.;
    let laenge = (b.x - a.x).hypot(b.y - a.y);
    if !gueltig(a) || !gueltig(b) || !(0.01..=1000.).contains(&laenge) || !(z.abs() <= 1e5) {
        return Err("Endpunkte oder Höhenlage ungültig".into());
    }
    Ok(Bauteil {
        token: format!("traeger/{id}"),
        art: "Träger".into(),
        geschoss: t.ebene,
        a,
        b,
        dicke: q.breite,
        hoehe: q.tiefe,
        bezug: None,
        fach: Quelle {
            linie: Some([[a.x, a.y, z], [b.x, b.y, z]]),
            material: Some(t.stoff),
            annahmen: if q.rund { vec![RUND.into()] } else { vec![] },
            querschnitt: Some(q.quelle),
            titel: Some(format!("Träger T-{id:02}")),
            ..Default::default()
        },
    })
}
impl Tragwerk {
    pub(super) fn lesen(self, l: &Lage, teile: &mut Vec<Bauteil>, melden: &mut Vec<Meldung>) {
        let staebe = self
            .stuetzen
            .iter()
            .map(|(id, v)| {
                (
                    "stuetze",
                    format!("Stütze S-{id:02}"),
                    id,
                    stuetze(v, *id, l),
                )
            })
            .chain(self.traeger.iter().map(|(id, v)| {
                (
                    "traeger",
                    format!("Träger T-{id:02}"),
                    id,
                    traeger(v, *id, l),
                )
            }));
        for (art, titel, id, r) in staebe {
            match r {
                Ok(t) => teile.push(t),
                Err(grund) => melden.push(Meldung::neu(format!("{art}/{id}"), titel, grund)),
            }
        }
    }
}
