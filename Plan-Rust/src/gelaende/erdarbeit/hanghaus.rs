//! LAND-01 · Synthetisches Wohnhaus im lokalen Höhenbezug H1.
//! Das Projekt-Null ist der Fertigfußboden im EG. Die Straße und der Rand
//! des Grundstücks bleiben bei einem Wechsel der Höhenlage unverändert.
use super::*;
use crate::{baukoerper::giebelprobe, kern, raumdaten::RoomBook};
use std::sync::OnceLock;
pub(crate) mod formen;
mod panel;
#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Wohnhaus am Hang";
const SOURCE: &str = include_str!("../../../Test/LAND-01/Bestand.csv");
const CHECKS: &str = include_str!("../../../Test/LAND-01/Kontrolle.csv");
const ZERO: f64 = 640.;
const XS: [f64; 10] = [-10., -7., -3., 0., 8.18, 8.55, 10.1, 12., 16.5, 20.];
const YS: [f64; 8] = [-10., -2., 0., 2., 4., 8., 11.5, 20.];

fn survey() -> R<&'static Terrain> {
    static STOCK: OnceLock<R<Terrain>> = OnceLock::new();
    STOCK
        .get_or_init(|| Terrain::parse(SOURCE, "Hanghaus · Bestand H1".into()))
        .as_ref()
        .map_err(Clone::clone)
}

fn survey_tin() -> R<&'static Vec<[usize; 3]>> {
    static TIN: OnceLock<R<Vec<[usize; 3]>>> = OnceLock::new();
    TIN.get_or_init(|| survey()?.triangulate())
        .as_ref()
        .map_err(Clone::clone)
}

// Alle Ränder stammen aus der Messfläche. Innerhalb des Baufelds folgen
// die Höhen dem Haus. Dieselben Bruchlinien bleiben für alle Varianten bestehen.
fn design(cm: i16) -> R<Terrain> {
    if !(-40..=40).contains(&cm) {
        return Err("Höhenversatz zwischen −40 und +40 cm wählen.".into());
    }
    let base = survey()?;
    let tin = survey_tin()?;
    let mut t = Terrain {
        source: "Hanghaus · Außenanlagen H1".into(),
        ..Terrain::default()
    };
    let eg = ZERO + f64::from(cm) / 100.;
    for (j, &y) in YS.iter().enumerate() {
        for (i, &x) in XS.iter().enumerate() {
            let p = Pt::new(x, y);
            let z = if i == 0 || i == XS.len() - 1 || j == 0 || j == YS.len() - 1 {
                base.height(tin, p).ok_or("Fehlende Randhöhe.")?
            } else if x <= -3. {
                if y <= 4. {
                    eg - 0.04
                } else {
                    eg - 0.04 - (y - 4.) * 0.18
                }
            } else if x <= 8.18 && (0. ..=2.).contains(&y) {
                // Nördliche Außenkante. Die Wegeneigung darf die EG-Platte
                // des vorstehenden Gebäudeteils nicht durchschneiden.
                eg - 0.18
            } else if y <= 2. {
                // Durchgehendes Längsgefälle von der Straße zum Eingang.
                let street = base.height(tin, Pt::new(x, -10.)).ok_or("Straße fehlt.")?;
                street + (eg - 0.04 - street) * (y + 10.) / 12.
            } else if x >= 12. {
                // Vom Wintergarten in den Garten mit 2 % Gefälle.
                eg - 0.04 - (y - 8.).max(0.) * 0.02
            } else {
                eg - 0.04 - (y - 2.) * 0.20
            };
            t.points.push(terrain::Node {
                code: format!("Z{j}{i}"),
                p,
                z: (z * 1000.).round() / 1000.,
            });
        }
    }
    let nx = XS.len();
    let last = t.points.len() - 1;
    t.limits = vec![0, nx - 1, last, last + 1 - nx];
    for j in 1..YS.len() - 1 {
        t.breaks.push([j * nx, j * nx + nx - 1]);
    }
    for i in 1..nx - 1 {
        t.breaks.push([i, last + 1 - nx + i]);
    }
    Ok(t)
}

impl Site {
    // Die Verknüpfung gilt nur für den unveränderten Übungsdatensatz.
    // Ein separat importiertes oder manuell geändertes Netz hat Vorrang.
    fn hill_cm(&self) -> Option<i16> {
        let w = self.work.as_ref()?;
        let Target::Points(t) = &w.design else {
            return None;
        };
        if t.source != "Hanghaus · Außenanlagen H1" || self.land.as_ref()? != survey().ok()? {
            return None;
        }
        let cm = ((self.datum - ZERO) * 100.).round() as i16;
        let wanted = match w.forms.as_deref() {
            Some(forms) => forms.surface(cm).ok()?,
            None => design(cm).ok()?,
        };
        ((self.datum - ZERO - f64::from(cm) / 100.).abs() < 1e-8 && t == &wanted).then_some(cm)
    }
    fn hill_variant(&self, cm: i16) -> R<Self> {
        let t = self.land.as_ref().ok_or("Bestandsmessung fehlt.")?;
        if t != survey()? {
            return Err("Bestandsmessung hat sich geändert.".into());
        }
        if self.work.as_ref().is_some_and(|w| w.forms.is_some()) {
            return Err(
                "Für einen neuen Höhenbezug zuerst die Geländeformen im Editor zurücksetzen."
                    .into(),
            );
        }
        let target = Target::Points(design(cm)?);
        let q = Calculation::build(t, &target)?;
        let mut next = self.clone();
        next.datum = ZERO + f64::from(cm) / 100.;
        next.show_land = true;
        next.work = Some(Box::new(Work {
            version: VER,
            source: code(t),
            design: target,
            origin: None,
            forms: None,
            interval: self.work.as_ref().map_or(0.5, |w| w.interval),
            lines: true,
            display: Stage::Earth,
            design_3d: true,
            totals: q.result.totals,
        }));
        Ok(next)
    }
    fn masses(&self) -> R<Totals> {
        self.work
            .as_ref()
            .map(|w| w.totals)
            .ok_or_else(|| "Keine Erdbilanz.".into())
    }
    fn balance_height(&self) -> R<i16> {
        // Bei fester Triangulierung ist der Saldo das Integral der linearen
        // Höhenänderung. Rundung auf Millimeter durch Nachrechnung absichern.
        let a = self.hill_variant(-40)?.masses()?.surplus;
        let b = self.hill_variant(40)?.masses()?.surplus;
        if (a - b).abs() < 1e-8 {
            return Err("Höhe hat keinen Einfluss auf die Bilanz.".into());
        }
        let guess = (-40. + 80. * a / (a - b)).clamp(-40., 40.).round() as i16;
        let mut best = (f64::INFINITY, 0);
        for cm in (guess - 1).max(-40)..=(guess + 1).min(40) {
            let err = self.hill_variant(cm)?.masses()?.surplus.abs();
            if err < best.0 {
                best = (err, cm)
            }
        }
        Ok(best.1)
    }
    pub(in crate::gelaende) fn hill_cover(&self) -> bool {
        self.work.as_ref().is_some_and(|w| w.design_3d) && self.hill_cm().is_some()
    }
}

// Flächen liegen auf dem Geländenetz. Die Bruchkanten begrenzen die Beläge.
pub(in crate::gelaende) fn cover(p: [V; 3]) -> Option<[u8; 3]> {
    let [x, y] = [0, 1].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.);
    if (-7. ..-3.).contains(&x) && y < -2. {
        Some([145, 155, 161])
    } else if (8.55..10.1).contains(&x) && y < 2. {
        Some([217, 209, 187])
    } else if (12. ..16.5).contains(&x) && (8. ..11.5).contains(&y) {
        Some([196, 159, 117])
    } else {
        None
    }
}

fn garage(d: &mut Doc, b: &mut Book) -> R<()> {
    let old = d.clone();
    let prior = b.clone();
    let corners = [
        Pt::new(-7., -2.),
        Pt::new(-3., -2.),
        Pt::new(-3., 4.),
        Pt::new(-7., 4.),
    ];
    for i in 0..4 {
        d.items.push(Item {
            id: 201 + i as u32,
            kind: Kind::Wall,
            a: corners[i],
            b: corners[(i + 1) % 4],
            height: 2.65,
            thick: 0.24,
            ..Item::default()
        });
    }
    for (id, kind, host, p, width, sill, h) in [
        (205, Kind::Door, 201, Pt::new(-5., -2.), 3., 0., 2.30),
        (206, Kind::Door, 202, Pt::new(-3., 2.9), 0.95, 0., 2.10),
        (207, Kind::Window, 203, Pt::new(-5., 4.), 1.8, 1.35, 0.8),
    ] {
        let mut cut = kern::opening(d, host, p, kind, width)?;
        cut.id = id;
        cut.height = h;
        cut.sill = sill;
        d.items.push(cut);
    }
    kern::validate(d)?;
    crate::identitaet::reconcile(&old, &prior, d, b);
    for (name, z, over) in [
        ("Bodenplatte Garage", 0., 0.12),
        ("Flachdach Garage", 2.89, 0.24),
    ] {
        let ring = corners.map(|p| {
            Pt::new(
                p.x + (p.x + 5.).signum() * over,
                p.y + (p.y - 1.).signum() * over,
            )
        });
        let mut slab = Body::new(Form::Slab, ring.to_vec(), b);
        slab.label = name.into();
        slab.z = z;
        slab.depth = 0.24;
        b.volumes.bodies.push(slab);
    }
    b.volumes.validate_levels(b)?;
    b.sync(d);
    b.rooms = RoomBook::residence(d, b)?;
    Ok(())
}
pub(crate) fn project() -> R<(Doc, Book)> {
    let (mut d, mut b) = giebelprobe::demo()?;
    b.meta.project = NAME.into();
    b.meta.code = "WH-H1".into();
    garage(&mut d, &mut b)?;
    let h = b.house.as_mut().ok_or("Haus fehlt.")?;
    h.datum.planes[0].offset = -0.04;
    h.check(&d)?;
    b.site = Site {
        land: Some(survey()?.clone()),
        ..Site::default()
    }
    .hill_variant(0)?;
    b.site.validate()?;
    crate::modellkern::BuildingModel::new(&d, &b)?;
    Ok((d, b))
}
impl Plan {
    pub(crate) fn show_hill(&mut self, d: Doc, b: Book) {
        self.load_project(d, b, NAME);
        self.select(None);
        self.perspective = true;
        self.bau.gap = 0.;
        self.bau.cap = true;
        self.ng.stamps = true;
        self.ng.agenda = false;
        self.view.pitch = 0.59;
        self.view.yaw = -2.87;
        self.workspace.inspector = Some(true);
    }
}

pub(super) struct Control {
    pub(super) id: String,
    pub(super) measured: f64,
    pub(super) calculated: f64,
}
impl Control {
    pub(super) fn error_mm(&self) -> f64 {
        (self.calculated - self.measured) * 1000.
    }
}
pub(super) fn check_points(base: &Terrain, text: &str) -> R<Vec<Control>> {
    let tin = base.triangulate()?;
    let mut list = Vec::new();
    let mut ids = HashSet::new();
    let mut seen: Vec<Pt> = Vec::new();
    for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split(';').map(str::trim).collect();
        let ["K", id, x, y, z] = fields.as_slice() else {
            return Err(format!("Zeile {} · K;ID;X;Y;Z in Metern erwartet.", n + 1));
        };
        if list.len() >= 256
            || id.is_empty()
            || id.len() > 40
            || id.chars().any(char::is_control)
            || !ids.insert(*id)
        {
            return Err("Maximal 256 Kontrollpunkte mit eindeutiger Kennung.".into());
        }
        let num = |s: &str| {
            s.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 1e5)
                .ok_or_else(|| format!("{id} · Ungültiges Maß."))
        };
        let p = Pt::new(num(x)?, num(y)?);
        if base
            .points
            .iter()
            .any(|v| v.code == *id || v.p.dist(p) < 1e-5)
            || seen.iter().any(|s| s.dist(p) < 1e-5)
        {
            return Err(format!(
                "{id} · Bereits verwendeter Punkt. Unabhängige Kontrolle wählen."
            ));
        }
        seen.push(p);
        list.push(Control {
            id: id.to_string(),
            measured: num(z)?,
            calculated: base
                .height(&tin, p)
                .ok_or_else(|| format!("{id} · Außerhalb des Bestands. Lage und Achsen prüfen."))?,
        });
    }
    if list.is_empty() {
        return Err("Kontrollpunkte fehlen.".into());
    }
    Ok(list)
}
