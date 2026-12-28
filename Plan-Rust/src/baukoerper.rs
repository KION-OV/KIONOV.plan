//! Frei gezeichnete Platten, Geschosse unter dem Projektbezug und geneigte Dächer.
//! Konturen sind in Grundrissmetern gespeichert. Die Materialstärke steht
//! senkrecht zur Fläche, die Stirnkanten bleiben lotrecht.
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Pt},
    platte,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
pub(crate) mod ausbau;
// BIM-13 · Dächer mit Dachteilen, Gauben und Abläufen.
pub(crate) mod dach;
mod dialog;
mod geometrie;
mod giebel;
pub(crate) mod giebelprobe;
pub(crate) mod gruendung;
// BIM-10 · Wandformen liegen im Projekt und ändern sich nur über die
// gemeinsame Fachoperation in wandform/vorgang.rs.
#[allow(dead_code, unused_imports)]
pub(crate) mod wandform;
mod mehrlauf;
// BIM-30 · Mehrere freie Platten in einem Schritt.
// Bisher nur in Tests benutzt, seit Balkone ein eigenes Bauteil sind.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod plattenserie;
mod treppenfenster;
pub(crate) use mehrlauf::{Form, Turn};
#[cfg(test)]
mod tests;
pub(crate) use dialog::overlay;
pub use dialog::Editor;
pub(crate) use geometrie::{ueberlappt, Face, Span};

pub(crate) fn uid() -> String {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{:x}",
        crate::ausgabe::uid(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    )
}
fn valid_id(id: &str) -> bool {
    (3..=72).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Slab,
    Basement,
    Roof,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Slab => "Platte",
            Self::Basement => "Untergeschoss",
            Self::Roof => "Satteldach",
        }
    }
}
/// Die Zugehörigkeit steht am Körper, jedes Loch ist ausschließlich Eigentum dieser Platte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cut {
    pub id: String,
    pub lo: Pt,
    pub hi: Pt,
    /// BIM-24: Konvexer Umriss einer runden oder schräg liegenden Öffnung.
    /// Leer beim achsparallelen Rechteck, `lo` und `hi` umschließen ihn sonst.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form: Vec<Pt>,
}
impl Cut {
    pub fn new(a: Pt, b: Pt) -> Self {
        Self {
            id: uid(),
            lo: Pt::new(a.x.min(b.x), a.y.min(b.y)),
            hi: Pt::new(a.x.max(b.x), a.y.max(b.y)),
            form: Vec::new(),
        }
    }
    /// BIM-24: Öffnung aus einem konvexen Umriss. Ein achsparalleles Rechteck
    /// bleibt ein einfaches Rechteck.
    pub fn aus_umriss(id: String, ring: Vec<Pt>) -> Self {
        let rand = |f: fn(f64, f64) -> f64, start: f64| {
            ring.iter().fold(Pt::new(start, start), |s, p| Pt::new(f(s.x, p.x), f(s.y, p.y)))
        };
        let (lo, hi) = (rand(f64::min, f64::INFINITY), rand(f64::max, f64::NEG_INFINITY));
        let ecke = |p: &Pt| {
            (p.x - lo.x).abs().min((p.x - hi.x).abs()) < 1e-9 && (p.y - lo.y).abs().min((p.y - hi.y).abs()) < 1e-9
        };
        let form = if ring.len() == 4 && ring.iter().all(ecke) { Vec::new() } else { ring };
        Self { id, lo, hi, form }
    }
    /// BIM-24: Tatsächlicher Rand der Öffnung.
    pub fn rand(&self) -> Vec<Pt> {
        if self.form.is_empty() {
            self.ring().to_vec()
        } else {
            self.form.clone()
        }
    }
    /// BIM-24: Prüft eine Öffnung mit eigenem Umriss gegen den Plattenrand.
    fn form_ok(&self, ring: &[Pt]) -> Result<(), String> {
        let f = &self.form;
        platte::pruefe(f)?;
        let kasten = Self::aus_umriss(String::new(), f.clone());
        if !dach::konvex(f) || kasten.lo.dist(self.lo) > 1e-6 || kasten.hi.dist(self.hi) > 1e-6 {
            return Err("Der Umriss der Öffnung ist ungültig.".into());
        }
        if dach::umschliesst(ring, f) {
            Ok(())
        } else {
            Err("Die Öffnung muss vollständig innerhalb der Fläche liegen.".into())
        }
    }
    pub fn ring(&self) -> [Pt; 4] {
        [
            self.lo,
            Pt::new(self.hi.x, self.lo.y),
            self.hi,
            Pt::new(self.lo.x, self.hi.y),
        ]
    }
    pub fn area(&self) -> f64 {
        if !self.form.is_empty() {
            return platte::flaeche(&self.form); // BIM-24
        }
        (self.hi.x - self.lo.x) * (self.hi.y - self.lo.y)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// Dauerhafte storey-Kennung, alternativ Projekt-Null.
    pub level: Option<String>,
    /// Oberseite Platte bzw. untere Traufe, ab gewähltem Bezug.
    pub z: f64,
    pub depth: f64,
    pub ring: Vec<Pt>,
    pub cuts: Vec<Cut>,
    pub pitch: f64,
    pub angle: f64,
    /// Firstlage als Anteil der projizierten Dachbreite.
    pub ridge: f64,
    pub clear: f64,
    pub wall: f64,
    /// Beidseitige Wanddicke an der oberen Plattenkante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gable: Option<f64>,
}
impl Body {
    pub(crate) fn new(kind: Kind, ring: Vec<Pt>, book: &Book) -> Self {
        let ix = book.index();
        let top = book
            .house
            .as_ref()
            .map_or(3.2, |h| h.levels[ix].clear + h.roof.depth());
        let level = if kind == Kind::Basement {
            None
        } else {
            Some(book.identity.part("storey", ix))
        };
        Self {
            id: uid(),
            label: kind.label().into(),
            kind,
            level,
            ring,
            cuts: Vec::new(),
            z: match kind {
                Kind::Slab => 0.,
                Kind::Basement => -2.95,
                Kind::Roof => top + 0.32,
            },
            pitch: 28.,
            angle: 0.,
            ridge: 0.5,
            depth: 0.24,
            clear: 2.60,
            wall: 0.24,
            gable: None,
        }
    }
    pub fn ix(&self, b: &Book) -> Option<usize> {
        let id = self.level.as_ref()?;
        (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
            .find(|i| b.identity.part("storey", i) == *id)
    }
    pub fn z(&self, b: &Book) -> f64 {
        self.z
            + self
                .ix(b)
                .and_then(|i| b.house.as_ref().map(|h| h.z(i)))
                .unwrap_or(0.)
    }
    pub fn area_factor(&self) -> f64 {
        if self.kind == Kind::Roof {
            self.pitch.to_radians().cos().recip()
        } else {
            1.
        }
    }
    pub fn gross(&self) -> f64 {
        platte::flaeche(&self.ring) * self.area_factor()
    }
    pub fn deduction(&self) -> f64 {
        self.cuts.iter().map(Cut::area).sum::<f64>() * self.area_factor()
    }
    pub fn net(&self) -> f64 {
        self.gross() - self.deduction()
    }
    pub fn check(&self) -> Result<(), String> {
        if self.label.trim().is_empty()
            || self.label.chars().count() > 56
            || self.label.chars().any(char::is_control)
        {
            return Err("Einen Namen mit maximal 56 Zeichen eingeben.".into());
        }
        if self.level.as_ref().is_some_and(|s| {
            s.is_empty() || s.len() > 48 || !s.bytes().all(|c| c.is_ascii_alphanumeric())
        }) {
            return Err("Der Höhenbezug ist ungültig.".into());
        }
        if !(-500.0..=2000.).contains(&self.z)
            || !(0.02..=3.).contains(&self.depth)
            || !(1.0..=80.).contains(&self.pitch)
            || !(0.0..=180.).contains(&self.angle)
            // 1 = First am Rand: ebene Dachfläche eines BIM-13-Dachs.
            || !(0.0..=1.).contains(&self.ridge)
            || !(0.3..=16.).contains(&self.clear)
            || !(0.05..=1.5).contains(&self.wall)
        {
            return Err("Höhe, Dicke und Dachparameter prüfen.".into());
        }
        if self.kind == Kind::Basement && (self.z >= 0. || self.level.is_some()) {
            return Err("Untergeschosse brauchen eine negative Kote ab Projekt-Null.".into());
        }
        // BIM-24: Dachflächen nehmen neben Gauben auch Dacheinbauten auf.
        let oeffnungen = if self.kind == Kind::Roof { 16 + crate::dacheinbau::JE_DACH } else { 16 };
        if self.ring.len() > 128
            || self
                .ring
                .iter()
                .any(|p| p.x.abs() > 100_000. || p.y.abs() > 100_000.)
            || self.cuts.len() > oeffnungen
        {
            return Err(format!(
                "Bis zu 128 Ecken, {oeffnungen} Aussparungen und ±100 km ab Ursprung sind möglich."
            ));
        }
        platte::pruefe(&self.ring)?;
        if platte::flaeche(&self.ring) < 0.001 {
            return Err("Die Platte ist zu klein.".into());
        }
        for (i, c) in self.cuts.iter().enumerate() {
            let lage = if c.form.is_empty() {
                platte::loch_ok(&self.ring, c.lo, c.hi)
            } else {
                c.form_ok(&self.ring) // BIM-24
            };
            lage.map_err(|e| format!("Aussparung {} · {e}", i + 1))?;
            if self.cuts[..i].iter().any(|p| {
                p.hi.x >= c.lo.x && c.hi.x >= p.lo.x && p.hi.y >= c.lo.y && c.hi.y >= p.lo.y
                    // BIM-24: Bei eigenem Umriss zählt dieser, nicht sein Kasten.
                    && ((p.form.is_empty() && c.form.is_empty()) || ueberlappt(&p.rand(), &c.rand()))
            }) {
                return Err("Aussparungen derselben Platte müssen Abstand halten.".into());
            }
        }
        if self.kind == Kind::Basement {
            let inner = self.inner()?;
            for c in &self.cuts {
                platte::loch_ok(&inner, c.lo, c.hi)
                    .map_err(|_| "Die Aussparung schneidet die Kellerwand.")?;
            }
        }
        Ok(())
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volumes {
    pub(crate) bodies: Vec<Body>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fit: Option<Box<ausbau::Fit>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turns: Vec<Turn>,
    #[serde(default, skip_serializing_if = "gruendung::Set::is_empty")]
    pub(crate) footings: gruendung::Set,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) furniture: Vec<crate::moebel::Piece>,
    /// Lokale Wandformen je Wandkennung: Bogen, Neigung, Enddicke, Endhöhe,
    /// Dachanschluss und schräge Laibungen.
    #[serde(default, skip_serializing_if = "wandform::Profiles::is_empty")]
    pub(crate) forms: wandform::Profiles,
}
impl Volumes {
    pub fn is_empty(&self) -> bool {
        self.fit.is_none()
            && self.forms.is_empty()
            && self.bodies.is_empty()
            && self.turns.is_empty()
            && self.footings.is_empty()
            && self.furniture.is_empty()
    }
    pub fn validate(&self) -> Result<(), String> {
        self.footings.check()?;
        crate::moebel::validate(&self.furniture, None)?;
        if self.bodies.len() > 96 {
            return Err("Maximal 96 freie Baukörper je Projekt.".into());
        }
        let mut keys = HashSet::new();
        for v in &self.bodies {
            for id in std::iter::once(&v.id).chain(v.cuts.iter().map(|c| &c.id)) {
                if !valid_id(id) || !keys.insert(id) {
                    return Err("Baukörper oder Aussparung ohne eindeutige Kennung.".into());
                }
            }
            v.check().map_err(|e| format!("{} · {e}", v.label))?;
        }
        if self.turns.len() > 24 {
            return Err("Maximal 24 Podesttreppen je Projekt.".into());
        }
        let mut linked = HashSet::new();
        for t in &self.turns {
            t.check()?;
            if !valid_id(&t.id)
                || !valid_id(&t.guard.id)
                || !keys.insert(&t.id)
                || !keys.insert(&t.guard.id)
                || !linked.insert(&t.cut)
            {
                return Err(
                    "Treppen, Geländer und Öffnungen brauchen eindeutige Kennungen.".into(),
                );
            }
            let plate = self
                .bodies
                .iter()
                .find(|v| v.id == t.host && v.kind == Kind::Slab)
                .ok_or("Die Austrittsplatte einer Treppe fehlt.")?;
            if !plate.cuts.contains(&t.opening()) {
                return Err(
                    "Die verknüpfte Öffnung lässt sich nur an der Podesttreppe ändern.".into(),
                );
            }
        }
        Ok(())
    }
    pub fn validate_levels(&self, b: &Book) -> Result<(), String> {
        crate::moebel::validate(&self.furniture, Some(b))?;
        if let Some(v) = self
            .bodies
            .iter()
            .find(|v| v.level.is_some() && v.ix(b).is_none())
        {
            return Err(format!(
                "{} verweist auf ein fehlendes Geschoss. In Baukörper den Höhenbezug wechseln.",
                v.label
            ));
        }
        if self.bodies.iter().filter(|v| v.gable.is_some()).count() > 1 {
            return Err("Es ist schon ein Abschluss an der oberen Dachplatte vorhanden.".into());
        }
        for v in &self.bodies {
            v.gable(b)?;
        }
        if let Some(f) = &self.fit {
            f.check(b)?;
        }
        self.footings.validate(b)?;
        if self
            .footings
            .items
            .iter()
            .any(|q| self.bodies.iter().any(|v| v.id == q.id))
        {
            return Err("Kennung des Fundaments bereits als Baukörper vergeben.".into());
        }
        self.check_turns(b)
    }
    fn sample(b: &Book) -> Self {
        let rect = |x, y, u, v| vec![Pt::new(x, y), Pt::new(u, y), Pt::new(u, v), Pt::new(x, v)];
        let mut basement = Body::new(Kind::Basement, rect(0., 0., 8., 8.), b);
        basement.label = "UG · Keller".into();
        basement
            .cuts
            .push(Cut::new(Pt::new(1.2, 3.8), Pt::new(2.2, 5.1)));
        let mut wing = Body::new(Kind::Slab, rect(12., 2., 16., 8.), b);
        wing.label = "EG · Seitenflügel".into();
        wing.level = Some(b.identity.part("storey", 0));
        wing.cuts
            .push(Cut::new(Pt::new(12.8, 3.2), Pt::new(13.6, 4.6)));
        wing.cuts
            .push(Cut::new(Pt::new(14., 3.2), Pt::new(15.15, 4.6)));
        let mut roof = Body::new(
            Kind::Roof,
            vec![
                Pt::new(-0.25, -0.25),
                Pt::new(8.25, -0.25),
                Pt::new(8.25, 1.75),
                Pt::new(16.25, 1.75),
                Pt::new(16.25, 8.25),
                Pt::new(-0.25, 8.25),
            ],
            b,
        );
        roof.label = "L-Dach · Haupthaus und Flügel".into();
        let ix = b.house.as_ref().map_or(0, |h| h.levels.len() - 1);
        roof.level = Some(b.identity.part("storey", ix));
        if let Some(h) = &b.house {
            roof.z = h.levels[ix].clear + h.roof.depth() + 0.32;
        }
        Self {
            fit: None,
            bodies: vec![basement, wing, roof],
            turns: Vec::new(),
            footings: Default::default(),
            furniture: Vec::new(),
            forms: Default::default(),
        }
    }
}
impl Plan {
    pub fn sample_volumes(&mut self) {
        if self.book.volumes.is_empty() {
            self.book.volumes = Volumes::sample(&self.book);
        }
    }
}
