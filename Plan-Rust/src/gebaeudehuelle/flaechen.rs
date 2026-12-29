//! ENE-02 · Hüllflächen aus den Grenzflächen der thermischen Zonen.
//!
//! Die Zonen führen eine gemeinsame Fläche an beiden Räumen mit derselben
//! Kennung. Hier steht sie einmal, aus Sicht der beheizten Seite. Dazu kommen
//! Richtung und Neigung der Außenseite. Unter einem gedämmten Satteldach
//! bekommt jede Dachhälfte ihre eigene Fläche. Der U-Wert folgt derselben Regel
//! wie in der Heizlast. Fehlt er, bleibt er offen.
use super::stand::Raum;
use crate::analyse::raumhuelle::{Art, Aufbau, Glas, Zonenbasis};
use crate::baukoerper::dach::{clip, Ebene};
use crate::heizlast::{Groesse, Heizung};
use crate::kern::Pt;
use crate::zonen::stand::{Grenzart, Grenze, Zonenstand};
use std::collections::BTreeMap;

const KLEIN: f64 = 1e-6;
const FLACH_BIS: f64 = 5.;

/// U-Wert in W/(m²K) mit Herkunft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Uwert {
    pub wert: f64,
    pub quelle: String,
    /// Kennung und Version des Aufbaus, wenn das Modell einen kennt.
    pub aufbau: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flaeche {
    pub kennung: String,
    /// Art aus Sicht von `raum`.
    pub art: Art,
    pub bereich: Grenzart,
    /// Schlüssel der Bauteilbibliothek, etwa `W-3`.
    pub bauteil: String,
    pub name: String,
    pub objekt: String,
    pub geometrie: String,
    /// Position in der Raumhülle. Liegt ein beheizter Raum an, ist es dieser.
    pub raum: usize,
    pub gegenraum: Option<usize>,
    /// Netto in m², Öffnungen sind abgezogen.
    pub flaeche: f64,
    /// Richtung der Außenseite in Grad, ab Planoben rechtsherum.
    pub planwinkel: Option<f64>,
    /// Dasselbe ab Nord, nur mit Nordrichtung im Projekt.
    pub azimut: Option<f64>,
    /// 0° blickt nach oben, 90° zur Seite, 180° nach unten. `None` heißt offen.
    pub neigung: Option<f64>,
    /// `Err` nennt, was fehlt.
    pub u: Result<Uwert, String>,
    pub herkunft: String,
    pub annahme: bool,
    /// Trennt einen beheizten Raum von außen, Erdreich oder unbeheizt.
    pub huelle: bool,
}
impl Flaeche {
    /// Leitwert in W/K.
    pub fn leitwert(&self) -> Option<f64> {
        self.u.as_ref().ok().map(|u| u.wert * self.flaeche)
    }
}

pub(super) fn lesen(basis: &Zonenbasis, s: &Zonenstand, raeume: &[Raum], h: &Heizung, nord: Option<f64>) -> Vec<Flaeche> {
    // Unter der beheizten Seite steht, was die Hülle kostet.
    let mut je: BTreeMap<&str, &Grenze> = BTreeMap::new();
    for g in &s.grenzen {
        let alt = je.entry(&g.kennung).or_insert(g);
        if raeume[g.raum].beheizt && !raeume[alt.raum].beheizt {
            *alt = g;
        }
    }
    let mut out = Vec::new();
    for g in je.into_values() {
        let (planwinkel, neigung) = ausrichtung(basis, g);
        let f = Flaeche {
            kennung: g.kennung.clone(),
            art: g.teil,
            bereich: g.art,
            bauteil: g.bauteil.clone(),
            name: g.name.clone(),
            objekt: g.objekt.clone(),
            geometrie: g.geometrie.clone(),
            raum: g.raum,
            gegenraum: g.gegenraum,
            flaeche: g.flaeche,
            planwinkel,
            azimut: None,
            neigung,
            u: u_wert(g.aufbau.as_ref(), &g.bauteil, h),
            herkunft: g.herkunft.clone(),
            annahme: g.annahme,
            huelle: raeume[g.raum].beheizt && !matches!(g.art, Grenzart::Nachbarzone | Grenzart::Offen),
        };
        out.extend(dachhaelften(basis, f));
    }
    for f in &mut out {
        f.azimut = f.planwinkel.zip(nord).map(|(w, n)| (w - n).rem_euclid(360.));
    }
    // Geschoss, dann Bereich und Art. Die Kennung hält die Reihenfolge fest.
    out.sort_by(|a, b| {
        let rang = |f: &Flaeche| (!f.huelle, raeume[f.raum].ix, f.bereich, f.art);
        rang(a).cmp(&rang(b)).then_with(|| a.bauteil.cmp(&b.bauteil)).then_with(|| a.kennung.cmp(&b.kennung))
    });
    out
}

/// Richtung und Neigung der Außenseite.
fn ausrichtung(basis: &Zonenbasis, g: &Grenze) -> (Option<f64>, Option<f64>) {
    let lage = &basis.lage;
    let wand = || lage.richtung.get(&g.bauteil).copied();
    if let Some(Glas { neigung, planwinkel, .. }) = &g.glas {
        return (Some(*planwinkel), Some(*neigung));
    }
    match g.teil {
        Art::Aussenwand | Art::Fenster | Art::Tuer => {
            let normale = lage.normalen.get(&(g.raum, g.bauteil.clone()));
            (normale.map(|n| crate::analyse::raumhuelle::planwinkel(*n)).or_else(wand), Some(90.))
        }
        Art::Innenwand => (None, Some(90.)),
        // Zwei Dreiecke mit entgegengesetzter Richtung in einer Fläche.
        Art::Giebel => (None, Some(90.)),
        Art::Glasdach | Art::Lichtband => match lage.geneigt.get(&g.bauteil) {
            Some((neigung, richtung)) => (*richtung, Some(*neigung)),
            None => (None, None),
        },
        Art::Dach | Art::DeckeOben => (None, Some(0.)),
        Art::Boden | Art::DeckeUnten => (None, Some(180.)),
    }
}

/// Unter dem gedämmten Dach steht je Dachhälfte eine Fläche. Beide zusammen
/// sind genau so groß wie vorher.
fn dachhaelften(basis: &Zonenbasis, f: Flaeche) -> Vec<Flaeche> {
    let raum = &basis.huelle.zonen[f.raum];
    let Some(d) = (basis.lage.huelldach.as_ref()).filter(|d| {
        f.art == Art::Dach && f.bereich == Grenzart::Aussenluft && d.floor == Some(raum.ix) && d.pitch > 0.
    }) else {
        return vec![f];
    };
    let neigung = Some(d.pitch);
    let richtung = |s: f64| {
        let weg = Pt::new(d.normal[0] * s, d.normal[1] * s);
        (d.pitch > FLACH_BIS).then(|| crate::analyse::raumhuelle::planwinkel(weg))
    };
    let ganz = crate::platte::flaeche(&raum.kontur);
    // Behält die Seite, zu der die Normale zeigt.
    let seite = Ebene { gx: -d.normal[0], gy: -d.normal[1], c: d.ridge };
    let teil = crate::platte::flaeche(&clip(&raum.kontur, seite));
    let a = if ganz > KLEIN { (f.flaeche * teil / ganz).clamp(0., f.flaeche) } else { f.flaeche };
    let b = f.flaeche - a;
    if a <= KLEIN || b <= KLEIN {
        let s = if a <= KLEIN { -1. } else { 1. };
        return vec![Flaeche { neigung, planwinkel: richtung(s), ..f }];
    }
    [("a", a, 1.), ("b", b, -1.)]
        .map(|(zeichen, flaeche, s)| Flaeche {
            kennung: format!("{}{zeichen}", f.kennung),
            flaeche,
            neigung,
            planwinkel: richtung(s),
            ..f.clone()
        })
        .into()
}

/// Wie in der Heizlast: Der Aufbau im Modell geht der Eingabe vor.
fn u_wert(aufbau: Option<&Aufbau>, bauteil: &str, h: &Heizung) -> Result<Uwert, String> {
    match aufbau {
        Some(Aufbau::U { wert, kennung, version, quelle }) => {
            Ok(Uwert { wert: *wert, quelle: quelle.clone(), aufbau: Some((kennung.clone(), version.clone())) })
        }
        Some(Aufbau::Schichten { r, kennung, version, quelle }) => {
            let rs = h.projekt.get(&Groesse::Uebergang).ok_or("Der Übergangswiderstand innen fehlt in der Heizlast")?;
            Ok(Uwert {
                wert: 1. / (r + 2. * rs.wert),
                quelle: format!("{quelle}, Übergang {}", rs.stand()),
                aufbau: Some((kennung.clone(), version.clone())),
            })
        }
        Some(Aufbau::Unpassend(_)) | None => match h.bauteile.get(bauteil).and_then(|b| b.u.as_ref()) {
            Some(k) => Ok(Uwert { wert: k.wert, quelle: format!("Heizlast · {}", k.stand()), aufbau: None }),
            None => Err(match aufbau {
                Some(Aufbau::Unpassend(t)) => format!("Der zugeordnete Aufbau passt nicht. {t}"),
                _ => "Kein Aufbau zugeordnet und kein U-Wert in der Heizlast".into(),
            }),
        },
    }
}
