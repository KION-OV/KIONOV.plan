//! Blickpunkte. BCF beschreibt sie in IFC-Koordinaten, also in Metern,
//! rechtshändig und mit Z nach oben. Der Grundriss zählt Y nach unten, deshalb
//! wechselt Y beim Übergang das Vorzeichen, genau wie im IFC-Export.
//!
//! Die 3D-Ansicht projiziert parallel, blickt von oben und rollt nicht. Was
//! ein Blickpunkt darüber hinaus verlangt, wird genähert und benannt.
use super::{baum::Element, V3};
use crate::{
    app::{Plan, Tool},
    kern::Pt,
};
use std::f64::consts::FRAC_PI_2;

/// Untere Grenze der Neigung in der 3D-Ansicht.
const FLACH: f64 = 0.06;
/// Ohne Bezugsobjekt angenommener Abstand einer perspektivischen Kamera.
const ABSTAND: f64 = 10.;
/// Seitenverhältnis Breite zu Höhe für neu geschriebene Kameras in BCF 3.0.
const SEITEN: f64 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Projektion {
    /// Sichtbare Höhe in Metern.
    Parallel { hoehe: f64 },
    /// Senkrechter Öffnungswinkel in Grad.
    Perspektive { winkel: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kamera {
    pub pos: V3,
    pub richtung: V3,
    pub oben: V3,
    pub art: Projektion,
}
/// Einstellung der 3D-Ansicht, Lage weiterhin in IFC-Koordinaten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ansicht {
    pub yaw: f64,
    pub pitch: f64,
    pub mitte: V3,
    pub hoehe: f64,
    pub hinweise: Vec<&'static str>,
}
fn punkt(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn einheit(v: V3) -> Option<V3> {
    let l = punkt(v, v).sqrt();
    (l.is_finite() && l > 1e-9).then(|| v.map(|x| x / l))
}
fn zahl(e: &Element, name: &str) -> Result<f64, String> {
    e.feld(name)
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 1e9)
        .ok_or_else(|| format!("Der Wert {name} im Blickpunkt ist keine brauchbare Zahl."))
}
fn vektor(e: &Element, name: &str) -> Result<V3, String> {
    let v = e
        .kind(name)
        .ok_or_else(|| format!("Im Blickpunkt fehlt {name}."))?;
    Ok([zahl(v, "X")?, zahl(v, "Y")?, zahl(v, "Z")?])
}
fn vektor_element(name: &str, v: V3) -> Element {
    let mut e = Element::neu(name);
    for (n, w) in ["X", "Y", "Z"].into_iter().zip(v) {
        e = e.mit_kind(Element::mit_text(n, &w.to_string()));
    }
    e
}
impl Kamera {
    /// `None`, wenn der Blickpunkt keine Kamera enthält. In 2.1 ist das erlaubt.
    pub(super) fn lesen(info: &Element) -> Result<Option<Self>, String> {
        let (e, art) = if let Some(e) = info.kind("OrthogonalCamera") {
            let hoehe = zahl(e, "ViewToWorldScale")?;
            if hoehe <= 0. {
                return Err("Die Bildhöhe im Blickpunkt muss größer als null sein.".into());
            }
            (e, Projektion::Parallel { hoehe })
        } else if let Some(e) = info.kind("PerspectiveCamera") {
            let winkel = zahl(e, "FieldOfView")?;
            if !(winkel > 0. && winkel < 180.) {
                return Err("Der Öffnungswinkel liegt nicht zwischen 0 und 180 Grad.".into());
            }
            (e, Projektion::Perspektive { winkel })
        } else {
            return Ok(None);
        };
        let k = Self {
            pos: vektor(e, "CameraViewPoint")?,
            richtung: vektor(e, "CameraDirection")?,
            oben: vektor(e, "CameraUpVector")?,
            art,
        };
        if einheit(k.richtung).is_none() || einheit(k.oben).is_none() {
            return Err("Blickrichtung oder Hochachse im Blickpunkt fehlt.".into());
        }
        Ok(Some(k))
    }
    /// BCF 3.0 verlangt zusätzlich das Seitenverhältnis.
    pub(super) fn schreiben(&self, seitenverhaeltnis: bool) -> Element {
        let (name, feld, wert) = match self.art {
            Projektion::Parallel { hoehe } => ("OrthogonalCamera", "ViewToWorldScale", hoehe),
            Projektion::Perspektive { winkel } => ("PerspectiveCamera", "FieldOfView", winkel),
        };
        let mut e = Element::neu(name)
            .mit_kind(vektor_element("CameraViewPoint", self.pos))
            .mit_kind(vektor_element("CameraDirection", self.richtung))
            .mit_kind(vektor_element("CameraUpVector", self.oben))
            .mit_kind(Element::mit_text(feld, &wert.to_string()));
        if seitenverhaeltnis {
            e = e.mit_kind(Element::mit_text("AspectRatio", &SEITEN.to_string()));
        }
        e
    }
    /// `fokus` ist die Mitte des Bezugsobjekts in IFC-Koordinaten.
    pub(crate) fn ansicht(&self, fokus: Option<V3>) -> Ansicht {
        let mut hinweise = Vec::new();
        let d = einheit(self.richtung).unwrap_or([0., 0., -1.]);
        let steil = (-d[2]).clamp(-1., 1.).asin();
        let pitch = steil.clamp(FLACH, FRAC_PI_2);
        if steil < FLACH - 0.01 {
            hinweise.push("Die 3D-Ansicht blickt nur von oben. Der Blickpunkt ist angehoben.");
        }
        // Bei senkrechtem Blick legt nur noch die Hochachse die Drehung fest.
        let yaw = if d[0].hypot(d[1]) > 1e-6 {
            (-d[0]).atan2(d[1])
        } else {
            (-self.oben[0]).atan2(self.oben[1])
        };
        let (s, c) = yaw.sin_cos();
        let soll = [-s * steil.sin(), c * steil.sin(), steil.cos()];
        let quer = punkt(self.oben, d);
        let hoch: V3 = std::array::from_fn(|i| self.oben[i] - d[i] * quer);
        if einheit(hoch).is_some_and(|u| punkt(u, soll) < 0.999) {
            hinweise.push("Die seitliche Neigung der Kamera entfällt.");
        }
        let weit = fokus
            .map(|f| {
                let strecke: V3 = std::array::from_fn(|i| f[i] - self.pos[i]);
                punkt(strecke, d)
            })
            .filter(|t| *t > 0.);
        let (hoehe, t) = match self.art {
            Projektion::Parallel { hoehe } => (hoehe, weit.unwrap_or(0.)),
            Projektion::Perspektive { winkel } => {
                hinweise.push(if weit.is_some() {
                    "Perspektive als Parallelansicht mit gleichem Ausschnitt am Bezugsobjekt."
                } else {
                    "Perspektive als Parallelansicht. Ohne Bezugsobjekt gilt der Ausschnitt in 10 m Abstand."
                });
                let t = weit.unwrap_or(ABSTAND);
                (2. * t * (winkel.to_radians() * 0.5).tan(), t)
            }
        };
        Ansicht {
            yaw,
            pitch,
            mitte: std::array::from_fn(|i| self.pos[i] + d[i] * t),
            hoehe: hoehe.max(0.05),
            hinweise,
        }
    }
    /// Umkehrung für neue Themen. `mitte` liegt in IFC-Koordinaten.
    pub(crate) fn aus_ansicht(yaw: f64, pitch: f64, mitte: V3, hoehe: f64) -> Self {
        let (s, c) = yaw.sin_cos();
        let (auf, flach) = pitch.clamp(FLACH, FRAC_PI_2).sin_cos();
        let auge: V3 = [s * flach, -c * flach, auf];
        // Weit genug vor dem Ausschnitt, damit auch eine Anwendung mit
        // Schnittebene an der Kamera das Bauteil ganz zeigt.
        let abstand = hoehe * 2. + ABSTAND;
        Self {
            pos: std::array::from_fn(|i| mitte[i] + auge[i] * abstand),
            richtung: auge.map(|v| -v),
            oben: [-s * auf, c * auf, flach],
            art: Projektion::Parallel { hoehe },
        }
    }
}
impl Plan {
    fn bcf_hoehe(&self) -> f64 {
        self.book.house.as_ref().map_or(0., |h| h.z(h.active))
    }
    /// Stellt die 3D-Ansicht auf den Blickpunkt. Das Modell bleibt unverändert.
    pub(super) fn bcf_blick(&mut self, k: &Kamera, fokus: Option<V3>) -> Vec<&'static str> {
        let a = k.ansicht(fokus);
        let z = self.bcf_hoehe();
        self.view.overview();
        self.view.single = false;
        self.view.yaw = a.yaw as f32;
        self.view.pitch = a.pitch as f32;
        // Auseinandergezogene Geschosse stünden nicht an der Lage im Paket.
        self.bau.gap = 0.;
        self.view.target = Some(crate::raum::Target {
            point: Pt::new(a.mitte[0], -a.mitte[1]),
            height: (a.mitte[2] - z) as f32,
            span: a.hoehe as f32,
            part: 1.,
        });
        self.perspective = true;
        a.hinweise
    }
    /// Blickrichtung der 3D-Ansicht mit dem Ausschnitt um die Auswahl.
    pub(super) fn bcf_kamera(&self) -> Option<Kamera> {
        let t = self.detail_target()?;
        Some(Kamera::aus_ansicht(
            self.view.yaw as f64,
            self.view.pitch as f64,
            [t.point.x, -t.point.y, self.bcf_hoehe() + t.height as f64],
            t.span as f64,
        ))
    }
    /// Wechselt ins Geschoss und wählt das Bauteil aus.
    pub(super) fn bcf_waehlen(&mut self, ort: &super::bezug::Ort) -> Result<(), String> {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.bau.inputs.is_some()
            || self.group_active()
        {
            return Err("Zuerst die laufende Bearbeitung im Plan abschließen.".into());
        }
        if self.book.index() != ort.ebene && !self.switch_floor(ort.ebene) {
            return Err("Das Geschoss des Bauteils lässt sich gerade nicht öffnen.".into());
        }
        self.tool(Tool::Select);
        self.select(ort.id);
        Ok(())
    }
}
