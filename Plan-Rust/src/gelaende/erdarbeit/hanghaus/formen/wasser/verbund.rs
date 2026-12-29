//! REG-04 · Senken, Überlaufwege und Anlagen für die Grundstücksentwässerung.
//!
//! Gelesen wird der Stand aus LAND-11. Neu ist nur, was zum Verfolgen im
//! Lageplan fehlt: der Weg vom Tiefpunkt über die Überlaufstelle bis zum
//! nächsten Ziel und die Fläche, deren Wasser über volle Senken weiterläuft.
use super::{fluss::Senke, vorgang::Wasservorgang, *};

/// So nah liegt eine Überlaufstelle an einer Anlage.
const NAH: f64 = 1e-3;
/// Schritt neben die Überlaufstelle, um den Weg dahinter zu finden.
const VERSATZ: f64 = 0.02;

/// Wo Wasser aus einer vollen Senke ankommt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Endstelle {
    /// Kennung der Anlage.
    Anlage(String),
    /// Name der Öffnung am Haus.
    Oeffnung(String),
    Grenze,
    Aussparung,
    /// Nummer der Senke ab 1.
    Senke(usize),
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ueberlauf {
    pub stelle: [f64; 3],
    /// Vom Tiefpunkt über die Überlaufstelle bis zum nächsten Ziel.
    pub weg: Vec<Pt>,
    /// Ergänzt „läuft …“.
    pub wohin: String,
    /// Letztes Ziel, wenn auch die folgenden Senken voll sind.
    pub zuletzt: Endstelle,
}
impl Ueberlauf {
    /// Das Wasser erreicht eine geplante Anlage.
    pub fn kontrolliert(&self) -> bool {
        matches!(self.zuletzt, Endstelle::Anlage(_))
    }
}
/// Mengen in m³ für die Regenspende des Projekts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Menge {
    pub zulauf: f64,
    pub bleibt: f64,
    pub ueber: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Senkenweg {
    /// Nummer ab 1 wie im Geländemodell.
    pub nummer: usize,
    pub ort: [f64; 3],
    /// Wasserspiegel beim Überlaufen.
    pub spiegel: Option<f64>,
    pub tiefe: Option<f64>,
    pub volumen: f64,
    pub flaeche: f64,
    pub wasser: Vec<Vec<Pt>>,
    /// Einzugsgebiet in m².
    pub einzug: f64,
    pub ueber: Option<Ueberlauf>,
    /// Fehlt ohne Regenspende oder ohne Abflussbeiwerte.
    pub menge: Option<Menge>,
}
/// Wohin die Anlage nach LAND-11 abgibt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Weiter {
    Rueckhaltung,
    Versickerung,
    Einleitung(String),
}
/// Anlage mit ihrem Einzugsgebiet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fang {
    pub kennung: String,
    pub name: String,
    pub art: &'static str,
    pub punkte: Vec<Pt>,
    /// Abflusswirksame Fläche in m² samt der Anlage selbst.
    pub wirksam: Option<f64>,
    /// Beläge ohne Abflussbeiwert.
    pub offen: Vec<&'static str>,
    /// Aus vollen Senken: Fläche in m² und Volumen in m³. Fehlt, solange die
    /// Füllung der Senken nicht feststeht.
    pub ueber: Option<[f64; 2]>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Oberflaeche {
    pub senken: Vec<Senkenweg>,
    pub anlagen: Vec<Fang>,
    /// Beläge ohne Abflussbeiwert auf dem ganzen Grundstück.
    pub offen: Vec<&'static str>,
}

fn grund(p: &V) -> Pt {
    Pt::new(p[0], p[1])
}
/// Abstand zu einem Punkt, einer Linie oder einem Ring.
fn abstand(p: Pt, punkte: &[Pt]) -> f64 {
    let n = punkte.len();
    let strecke = |a: Pt, b: Pt| {
        let (d, q) = (b - a, p - a);
        let l2 = (d.x * d.x + d.y * d.y).max(1e-18);
        p.dist(a + d * ((q.x * d.x + q.y * d.y) / l2).clamp(0., 1.))
    };
    (0..n)
        .map(|i| strecke(punkte[i], punkte[(i + 1) % n]))
        .fold(f64::MAX, f64::min)
}
fn mitte(punkte: &[Pt]) -> Pt {
    let n = punkte.len().max(1) as f64;
    punkte.iter().fold(Pt::default(), |s, &p| s + p) * (1. / n)
}

impl Stand {
    fn endstelle(&self, z: Ziel) -> Endstelle {
        match z {
            Ziel::Anlage(k) => {
                let a = self.anlagen.get(k);
                Endstelle::Anlage(a.map_or(String::new(), |a| a.kennung.clone()))
            }
            Ziel::Oeffnung(i) => {
                let o = self.oeffnungen.get(i);
                Endstelle::Oeffnung(o.map_or(String::new(), |o| o.name.clone()))
            }
            Ziel::Grenze(_) => Endstelle::Grenze,
            Ziel::Loch => Endstelle::Aussparung,
            Ziel::Senke(i) => Endstelle::Senke(i + 1),
        }
    }
    fn ueberlauf(&self, s: &Senke) -> Option<Ueberlauf> {
        let (ziel, stelle) = s.ueber?;
        let p = grund(&stelle);
        let mut weg = vec![grund(&s.ort), p];
        let am_ziel = match ziel {
            Ziel::Anlage(k) => {
                let a = self.anlagen.get(k);
                a.is_some_and(|a| abstand(p, &a.punkte) < NAH)
            }
            _ => false,
        };
        if !am_ziel {
            // Hinter der Überlaufstelle auf der Seite weiter, die zum Ziel führt.
            let hoehe = |v: &Vec<V>| v.first().map_or(f64::MAX, |q| q[2]);
            let spur = (0..16)
                .filter_map(|i| {
                    let (s, c) = (f64::from(i) * std::f64::consts::TAU / 16.).sin_cos();
                    let (spur, z) = self.lauf.verlauf(p + Pt::new(c, s) * VERSATZ)?;
                    (z == ziel).then_some(spur)
                })
                .min_by(|a, b| hoehe(a).total_cmp(&hoehe(b)));
            weg.extend(spur.iter().flatten().map(grund));
        }
        Some(Ueberlauf {
            stelle,
            weg,
            wohin: self.wohin(ziel),
            zuletzt: self.endstelle(self.lauf.zuletzt(ziel)),
        })
    }
    /// Abflusswirksame Fläche, deren Wasser über diese volle Senke weiterläuft.
    /// Fließt nichts über, ist es keine.
    fn ueberflaeche(&self, b: &Bilanz, i: usize) -> Option<f64> {
        if b.senken[i].ueber <= 0. {
            return Some(0.);
        }
        let mut m2 = self.wirksam(&self.einzug(Ziel::Senke(i))).ok()?;
        for (j, s) in self.lauf.senken.iter().enumerate() {
            // Überläufe bilden keinen Kreis, das stellt LAND-11 sicher.
            if j != i && s.ueber.is_some_and(|u| u.0 == Ziel::Senke(i)) {
                m2 += self.ueberflaeche(b, j)?;
            }
        }
        Some(m2)
    }
    /// Zufluss einer Anlage aus vollen Senken: Fläche in m², Volumen in m³.
    fn aus_senken(&self, k: usize, bilanz: Option<&Bilanz>) -> Option<[f64; 2]> {
        let mut summe = [0., 0.];
        for (i, s) in self.lauf.senken.iter().enumerate() {
            if s.ueber.is_some_and(|x| x.0 == Ziel::Anlage(k)) {
                let b = bilanz?;
                summe[0] += self.ueberflaeche(b, i)?;
                summe[1] += b.senken[i].ueber;
            }
        }
        Some(summe)
    }
    fn oberflaeche(&self, regen: Option<&Ereignis>) -> Oberflaeche {
        let offen = self.wirksam(&self.summe(|_| true)).err().unwrap_or_default();
        let bilanz = regen.and_then(|r| self.mengen(r).ok());
        let mut out = Oberflaeche {
            offen: offen.into_iter().map(Belag::titel).collect(),
            ..Default::default()
        };
        for (i, s) in self.lauf.senken.iter().enumerate() {
            if s.spiegel.is_some() && s.flaeche < KLEIN {
                continue;
            }
            out.senken.push(Senkenweg {
                nummer: i + 1,
                ort: s.ort,
                spiegel: s.spiegel,
                tiefe: s.tiefe(),
                volumen: s.volumen,
                flaeche: s.flaeche,
                wasser: s.wasser.iter().map(|r| r.iter().map(grund).collect()).collect(),
                einzug: self.einzug(Ziel::Senke(i)).values().sum(),
                ueber: self.ueberlauf(s),
                menge: bilanz.as_ref().map(|b| Menge {
                    zulauf: b.senken[i].zulauf,
                    bleibt: b.senken[i].bleibt,
                    ueber: b.senken[i].ueber,
                }),
            });
        }
        for (k, u) in self.uebergabe().into_iter().enumerate() {
            out.anlagen.push(Fang {
                punkte: self.anlagen[k].punkte.clone(),
                kennung: u.kennung,
                name: u.name,
                art: u.art,
                wirksam: u.wirksam.map(|w| w[1]),
                offen: u.offen,
                ueber: self.aus_senken(k, bilanz.as_ref()),
            });
        }
        out
    }
}

/// Senken, Überlaufwege und Anlagen des Projekts. `None` ohne Gelände.
pub(crate) fn oberflaeche(b: &Book) -> R<Option<Oberflaeche>> {
    if b.site.land.is_none() {
        return Ok(None);
    }
    let u = Umgebung::aus(b);
    let stand = Stand::von(&b.site, &u.gebaeude)?;
    // Der erste Eintrag ist die Regenspende der Dachentwässerung.
    let regen = u.regen.first().filter(|_| b.regenwasser.regen.is_some());
    Ok(Some(stand.oberflaeche(regen)))
}

/// Lage und Ziel einer Anlage, ohne Rechnung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anlagenort {
    pub kennung: String,
    pub name: String,
    pub art: &'static str,
    pub ort: Pt,
    pub weiter: Option<Weiter>,
}
pub(crate) fn anlagenorte(b: &Book) -> Vec<Anlagenort> {
    let anlagen = b.site.forms().wasser.map(|w| w.anlagen).unwrap_or_default();
    let zeile = |a: Anlage| Anlagenort {
        ort: mitte(&a.punkte),
        art: a.art.titel(),
        weiter: a.abgabe.map(|x| match x {
            Abgabe::Rueckhaltung {} => Weiter::Rueckhaltung,
            Abgabe::Versickerung {} => Weiter::Versickerung,
            Abgabe::Einleitung { name } => Weiter::Einleitung(name),
        }),
        kennung: a.kennung,
        name: a.name,
    };
    anlagen.into_iter().map(zeile).collect()
}

impl Site {
    /// Synthetischer Hang mit einer Senke und einer Rinne an deren
    /// Überlaufstelle. Maße und Beiwert stehen in der Handrechnung zu REG-04.
    pub(crate) fn entwaesserungsbeispiel() -> R<Self> {
        const CSV: &str = include_str!("../../../../../../Test/REG-04/Grundstueck.csv");
        let base = Self {
            land: Some(Terrain::parse(CSV, "Synthetisches Prüfgrundstück REG-04".into())?),
            datum: 101.,
            show_land: true,
            ..Default::default()
        };
        let forms = Forms::default();
        let vorgaenge = [
            Wasservorgang::AnlageSetzen {
                name: "Überlaufrinne".into(),
                art: Bauform::Rinne,
                punkte: vec![[3., 22.], [5., 22.]],
                abgabe: None,
            },
            Wasservorgang::BeiwertSetzen {
                belag: Belag::Gruen,
                wert: 0.3,
                quelle: "Synthetischer Prüfwert".into(),
            },
        ];
        let studie = Study::prepare(&base, &forms)?;
        let (_, studie, _) = studie.wasser_aendern(&base, &forms, &vorgaenge)?;
        Ok(studie.site)
    }
}
