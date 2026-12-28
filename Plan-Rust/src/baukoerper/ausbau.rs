//! Verknüpfte Ergänzungen am Geschossmodell.
use super::*;
mod anschluss;
mod dach;
pub(crate) mod dialog;
mod schichten;
use crate::{gebaeude::House, kern::Kind as ItemKind, treppe::Stair};
pub(crate) use dialog::Editor;
type R<T> = Result<T, String>;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fit {
    landing: Option<Landing>,
    attic: Option<dach::Attic>,
    layers: Option<schichten::Layers>,
    /// BIM-13 · Dächer. Ihre Flächen stehen als Dachkörper in `bodies`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) daecher: Vec<super::dach::Dach>,
    /// BIM-23 · Begrünung je Dach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) gruendaecher: Vec<crate::gruendach::Gruendach>,
    /// BIM-13 · Fenster und Öffnungen im Giebel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) giebel: Vec<super::dach::giebel::Giebeloeffnung>,
    /// BIM-13 · Innenwände, die ein Dach über mehrere Flächen führt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) innenwaende: Vec<super::dach::innenwand::Innenwand>,
    /// BIM-36 · Eingaben zur Sparrenlage je Dach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sparrenlagen: Vec<super::dach::sparren::Sparrenlage>,
    /// BIM-36 · Belegte Angaben zur Shedverglasung je Dach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) shedglas: Vec<super::dach::shedglas::Shedglas>,
}
impl Fit {
    /// BIM-40: Weder Podest noch Dachausbau noch Dachschichten.
    pub(crate) fn nur_daecher(&self) -> bool {
        self.landing.is_none() && self.attic.is_none() && self.layers.is_none()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Landing {
    depth: f64,
    head: f64,
}
impl Landing {
    fn outline(&self, h: &House) -> R<[Pt; 4]> {
        let a = h.treppe(0).ok_or("Kellerlauf fehlt.")?;
        let b = h.treppe(1).ok_or("Obergeschosslauf fehlt.")?;
        if !(0.6..=2.).contains(&self.depth)
            || !(1.5..=3.).contains(&self.head)
            || a.end.x <= a.start.x
            || b.end.x >= b.start.x
            || (a.end.x - b.start.x).abs() > 1e-6
            || a.end.y + a.width * 0.5 + a.margin > b.start.y - b.width * 0.5 - b.margin
        {
            return Err("Läufe und Podest stimmen nicht überein.".into());
        }
        if a.air(h) + 1e-8 < self.head || b.air(h) + 1e-8 < self.head {
            return Err("Kopfhöhe unterschritten. Deckenöffnungen anpassen.".into());
        }
        let x = a.end.x;
        let y = a.end.y - a.width / 2.;
        let z = b.start.y + b.width / 2.;
        let ring = [
            Pt::new(x, y),
            Pt::new(x + self.depth, y),
            Pt::new(x + self.depth, z),
            Pt::new(x, z),
        ];
        platte::loch_ok(&h.levels[1].plate.outline, ring[0], ring[2])?;
        Ok(ring)
    }
}
impl Fit {
    pub(crate) fn check_doc(&self, d: &Doc, b: &Book) -> R<()> {
        if let Some(l) = &self.landing {
            let h = b.house.as_ref().ok_or("Podest ohne Haus.")?;
            let ring = l.outline(h)?;
            if h.doc(d, 1)
                .items
                .iter()
                .any(|w| w.kind == ItemKind::Wall && crate::treppe::hits(w, (ring[0], ring[2])))
            {
                return Err("EG-Podest kollidiert mit einer Wand.".into());
            }
        }
        super::dach::giebel::pruefen(d, b) // BIM-13
    }
    pub(super) fn spans(&self, b: &Book, a: Pt, end: Pt, out: &mut Vec<Span>) {
        if let Some(t) = &self.attic {
            t.spans(b, a, end, out);
        }
        for d in &self.daecher {
            let z = dach_z(b, d);
            for g in &d.gauben {
                g.spans(d, z, a, end, out);
            }
        }
    }

    pub(super) fn check(&self, b: &Book) -> R<()> {
        for d in &self.daecher {
            d.pruefen().map_err(|e| format!("{} · {e}", d.name))?;
            for id in &d.flaechen {
                if !b.volumes.bodies.iter().any(|v| &v.id == id && v.kind == Kind::Roof) {
                    return Err(format!("{} · Eine Dachfläche fehlt. Das Dach über das Dachwerkzeug neu erzeugen.", d.name));
                }
            }
        }
        crate::gruendach::pruefen(&self.gruendaecher, &self.daecher)?; // BIM-23
        super::dach::giebel::angaben_pruefen(&self.giebel, &self.daecher)?; // BIM-13
        super::dach::innenwand::pruefen(&self.innenwaende, &self.daecher)?; // BIM-13
        super::dach::sparren::pruefen(&self.sparrenlagen, &self.daecher)?; // BIM-36
        super::dach::shedglas::pruefen(&self.shedglas, &self.daecher)?; // BIM-36
        if let Some(a) = &self.attic {
            a.faces(b, 0.)?;
        }
        if let Some(s) = &self.layers {
            s.check(b)?;
        }
        if let Some(l) = &self.landing {
            let h = b.house.as_ref().ok_or("Geschosse für das Podest fehlen.")?;
            if h.levels.len() < 3 || h.datum.ground != 1 {
                return Err("Geschossbezug der Podesttreppe prüfen.".into());
            }
            l.outline(h)?;
        }
        Ok(())
    }
    pub(super) fn mesh(&self, b: &Book, gap: f64, _cap: bool) -> Vec<Face> {
        let mut faces = vec![];
        if let (Some(l), Some(h)) = (&self.landing, &b.house) {
            if let Ok(p) = l.outline(h) {
                for ids in [[0, 1, 2], [0, 2, 3]] {
                    faces.push(Face {
                        points: ids.map(|i| (p[i], h.z(1) + gap + 0.002)),
                        color: [190, 154, 112],
                    });
                }
            }
        }
        if _cap {
            if let Some(a) = &self.attic {
                faces.extend(a.faces(b, gap).unwrap_or_default());
            }
            for d in &self.daecher {
                let z = dach_z(b, d);
                for g in &d.gauben {
                    faces.extend(g.flaechen(d, z));
                }
                // BIM-36: Glas zwischen den Sheds.
                let hoch = z + gap * (super::dach::wand::ebene_von(b, d).unwrap_or(0) + 1) as f64;
                let glas = d.glasbaender();
                faces.extend(glas.iter().flat_map(|g| super::dach::wand::dreiecke(std::slice::from_ref(&g.kopf), hoch, [110, 166, 194])));
                // BIM-23: wandert beim Auseinanderziehen mit den Dachkörpern.
                let stufe = super::dach::wand::ebene_von(b, d).unwrap_or(0) + 1;
                faces.extend(crate::gruendach::flaechennetz(b, &self.gruendaecher, d, z + gap * stufe as f64));
                faces.extend(crate::flachdach::flaechennetz(b, d, z + gap * stufe as f64)); // BIM-25
            }
        }
        faces
    }
}
/// Höhe des Bezugsgeschosses eines Dachs.
fn dach_z(b: &Book, d: &super::dach::Dach) -> f64 {
    let h = b.house.as_ref();
    (0..h.map_or(1, |h| h.levels.len()))
        .find(|i| b.identity.part("storey", i) == d.level)
        .and_then(|i| h.map(|h| h.z(i)))
        .unwrap_or(0.)
}
pub(crate) fn flights(
    d: &Doc,
    b: &mut Book,
    width: f64,
    depth: f64,
    head: f64,
    dx: f64,
    dy: f64,
) -> R<Vec<String>> {
    let h = b.house.as_mut().ok_or("Geschosse fehlen.")?;
    if h.levels.len() != 3 || h.datum.ground != 1 || !h.stairs.is_empty() {
        return Err("Drei Geschosse ohne bestehende Treppen wählen.".into());
    }
    if !(0.7..=1.3).contains(&width) || !dx.is_finite() || !dy.is_finite() {
        return Err("Breite oder Lage prüfen.".into());
    }
    let ring = &h.levels[1].plate.outline;
    let x = ring.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) + 1.55 + dx;
    let y = ring.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) - 2.40 + dy;
    let mut notes = vec![];
    for lower in 0..2 {
        let mut s = Stair {
            lower,
            nr: 0,
            start: Pt::new(x, y),
            end: Pt::new(x + 4.5, y),
            rises: 16,
            covered: 0,
            width,
            margin: 0.05,
            art: Default::default(),
        };
        if lower == 1 {
            let yy = y + width + 0.20;
            s.start = Pt::new(x + 4.5, yy);
            s.end = Pt::new(x, yy);
            s.rises = 18;
        }
        s.optimize(h, head)?;
        s.check(h, d)?;
        notes.push(format!("{} · {} Steigungen à {:.1} mm · Auftritt {:.1} mm · Kopfhöhe {:.3} m · Öffnung {:.2} m²",h.name(lower),s.rises,s.rise(h)*1000.,s.going()*1000.,s.air(h),s.area()));
        h.set_stair(lower, Some(s));
    }
    h.check(d)?;
    let l = Landing { depth, head };
    let ring = l.outline(h)?;
    if h.doc(d, 1)
        .items
        .iter()
        .any(|w| w.kind == ItemKind::Wall && crate::treppe::hits(w, (ring[0], ring[2])))
    {
        return Err("EG-Podest kollidiert mit einer Wand.".into());
    }
    notes.push(format!(
        "EG-Podest {:.2} × {:.2} m auf der Geschossdecke",
        depth,
        ring[2].y - ring[0].y
    ));
    b.volumes.fit.get_or_insert_with(Default::default).landing = Some(l);
    Ok(notes)
}
