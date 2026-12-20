//! Übergang vom aktuellen CAD-Modell in eine Auswahl geometrischer Flächen.
//! Unabhängig von Markierung, temporärer Explosionsdarstellung und GPU-LOD.
use super::*;
use crate::{app::Plan, detail::Book};
use bildkern::{Model, Recipe, Role, R, V as Point};
use std::sync::atomic::AtomicBool;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Scope {
    House,
    Open,
    Level,
}
impl Scope {
    pub const ALL: [Self; 3] = [Self::House, Self::Open, Self::Level];
    pub fn label(self) -> &'static str {
        match self {
            Self::House => "Gebäude",
            Self::Open => "Ohne Dach",
            Self::Level => "Geschoss",
        }
    }
}
#[derive(Clone)]
pub(crate) struct Source {
    pub doc: Doc,
    pub book: Book,
}
impl Source {
    pub fn new(p: &Plan) -> R<Self> {
        let d = p.current();
        let b = &p.book;
        // Begrenzung vor der Kopie. Auch beim Abbruch behält der Editor
        // seine Daten, Bildaufträge verändern niemals die Auswahl.
        if d.items.len() > 65_536
            || b.house.as_ref().is_some_and(|h| {
                (0..h.levels.len())
                    .map(|i| h.doc(d, i).items.len())
                    .sum::<usize>()
                    > 65_536
            })
        {
            return Err(
                "Für ein Renderbild werden aktuell Modelle bis 65.536 Bauteile unterstützt.".into(),
            );
        }
        let (doc, book) = super::fenster::render_source(p);
        Ok(Self { doc, book })
    }
    pub(crate) fn origin(&self) -> Pt {
        self.book
            .house
            .as_ref()
            .and_then(|h| {
                h.levels
                    .iter()
                    .find_map(|f| f.plate.outline.first().copied())
            })
            .map(|p| Pt::new(p.x.round(), p.y.round()))
            .unwrap_or_else(|| super::drawing_origin(&self.doc))
    }
    pub fn count(&self, which: Scope) -> usize {
        if let Some(h) = &self.book.house {
            if which != Scope::Level {
                return (0..h.levels.len())
                    .map(|i| h.doc(&self.doc, i).items.len())
                    .sum();
            }
        }
        self.doc.items.len()
    }
    pub fn geometry(&self, which: Scope, stop: &AtomicBool) -> R<Model> {
        use bildkern::active;
        active(stop)?;
        let b = &self.book;
        b.volumes.validate_levels(b)?;
        let d = &self.doc;
        if self.count(which) > 65_536 {
            return Err("Für dieses große Modell zuerst „Geschoss“ wählen.".into());
        }
        let scene = if let (Scope::Level, Some(h)) = (which, &b.house) {
            super::storey_scene(d, h, None, 0., false, b, true, super::scene_at)
        } else {
            super::prepare(d, b, None, 0., which == Scope::House)
        };
        active(stop)?;
        let mut m = Model::default();
        for (i, x) in scene.bricks.iter().enumerate() {
            if i % 1024 == 0 {
                active(stop)?
            }
            solid(&mut m, x)?;
        }
        for g in &scene.panes {
            m.quad(g.corners.map(unity), Role::Glass, g.owner)?;
        }
        for d in &scene.decks {
            slab(&mut m, d)?
        }
        for (i, ([a, b, c], rgb)) in scene.volumes.iter().copied().enumerate() {
            if i % 4096 == 0 {
                active(stop)?
            }
            let role = volume_role(rgb);
            m.push([a, c, b].map(unity), role, 0)?;
        }
        m.validate()?;
        Ok(m)
    }
    pub fn setup(&self, which: Scope, opts: &mut Recipe) {
        if let Some(h) = &self.book.house {
            if which == Scope::Level {
                opts.grade = (h.z(h.active) - h.levels[h.active].plate.depth() - 0.05) as f32;
                opts.paint.site = bildkern::licht::Site::Studio;
                opts.camera.lens = bildkern::Lens::Aerial;
                opts.camera.pitch = 58.;
                return;
            }
        }
        // Ein Wandzug ohne Geschossplatte steht direkt auf dem Bildboden.
        opts.grade = if self.book.house.is_some() { -0.18 } else { 0. };
        if which == Scope::Open {
            opts.camera.lens = bildkern::Lens::Aerial;
            opts.camera.pitch = 48.;
        }
    }
}
fn unity(p: V) -> Point {
    Point(p.0, -p.1, p.2)
}
fn surface(b: &Brick) -> Role {
    if b.skin {
        return match b.color {
            WHITE => Role::Wall,
            [247, 248, 244] => Role::Inside,
            [187, 197, 196] => Role::Edge,
            _ => Role::Construction,
        };
    }
    match b.color {
        METAL | [161, 115, 77] => Role::Frame,
        [218, 223, 224] => Role::Sill,
        OAK => Role::Door,
        STEP | RISER | STRINGER => Role::Stair,
        _ => Role::Metal,
    }
}
fn volume_role(rgb: Rgb) -> Role {
    match rgb {
        WHITE => Role::Wall,
        [247, 248, 244] => Role::Inside,
        [112, 147, 162] | [139, 174, 184] => Role::Roof,
        [54, 91, 111] => Role::Metal,
        [106, 122, 135] => Role::Soffit,
        [223, 221, 207] | [125, 151, 167] => Role::Slab,
        [128, 150, 159] | [185, 194, 191] | [215, 219, 210] => Role::Edge,
        [a, b, c]
            if a.abs_diff(177) <= 13 && a as i16 + 19 == b as i16 && a as i16 - 18 == c as i16 =>
        {
            Role::Terrain
        }
        _ => Role::Construction,
    }
}
fn solid(m: &mut Model, b: &Brick) -> R<()> {
    let low = b.floor.map(unity);
    let high = b.upper().map(unity);
    let material = surface(b);
    let mut push = |mut pts: [Point; 4]| {
        if (low[1] - low[0]).cross(low[3] - low[0]).2 < 0. {
            pts.reverse();
        }
        m.quad(pts, material, b.owner)
    };
    push(high)?;
    let [a, b, c, d] = low;
    push([a, d, c, b])?;
    for j in 0..4 {
        let k = (j + 1) % 4;
        push([low[j], low[k], high[k], high[j]])?;
    }
    Ok(())
}
fn slab(m: &mut Model, d: &Deck) -> R<()> {
    if let Some([a, _, b, _]) = d.well {
        m.well(unity(a), unity(b), d.low, d.top)?
    }
    for tri in &d.triangles {
        let mut p = tri.map(|a| unity(a.z(d.top)));
        if (p[1] - p[0]).cross(p[2] - p[0]).2 < 0. {
            p.swap(1, 2)
        }
        if d.finish.is_none() {
            m.push(p, if d.roof { Role::Slab } else { Role::Floor }, 0)?;
        }
        p.swap(1, 2);
        m.push(p.map(|a| Point(a.0, a.1, d.low)), Role::Inside, 0)?;
    }
    if let Some(faces) = &d.finish {
        for face in faces.iter() {
            let [a,b,c] = face.triangle.map(unity);
            m.push([a,c,b], if face.wall {Role::Construction} else {Role::Floor}, 0)?;
        }
    }
    for (ring, hole) in [
        (d.outline.as_slice(), false),
        (
            d.well.as_ref().map(|x| x.as_slice()).unwrap_or_default(),
            true,
        ),
    ]
    .into_iter()
    .chain(d.luft.iter().map(|(r, i)| (r.as_slice(), *i))) // BIM-11
    {
        let edges = || {
            ring.iter()
                .copied()
                .zip(ring.iter().copied().cycle().skip(1))
        };
        let reverse = (edges()
            .map(|(a, b)| unity(a).cross(unity(b)).2)
            .sum::<f32>()
            < 0.)
            != hole;
        for (u, v) in edges() {
            let (a, b) = if reverse { (v, u) } else { (u, v) };
            for (lo, hi, role) in [(d.low, d.joint, Role::Slab), (d.joint, d.trim_top(), Role::Floor)] {
                if hi > lo {
                    m.quad([a.z(lo), b.z(lo), b.z(hi), a.z(hi)].map(unity), role, 0)?
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bildboden_laesst_die_oeffnung_der_kellertreppe_frei() {
        let (doc, book) = crate::baukoerper::giebelprobe::demo().unwrap();
        let m = Source { doc, book }
            .geometry(Scope::House, &AtomicBool::new(false))
            .unwrap();
        let [a, b, x, y] = m.well_at(-0.18);
        assert!(x - a > 0.8 && y - b > 2.5);
        assert_eq!(m.well_at(-1.85), [0.; 4]);
        let s =
            bildkern::Shot::new(&m, Recipe::default(), 600, bildkern::Quality::Preview).unwrap();
        assert_eq!(s.params.well, [a, b, x, y]);
    }
    #[test]
    fn ausschnitt_ist_unabhaengig_von_selektion_und_explosion() {
        let mut p = Plan::new(&eframe::egui::Context::default());
        let (d, b) = crate::baukoerper::giebelprobe::demo().unwrap();
        p.show_residence(d, b);
        let stop = AtomicBool::new(false);
        let model = Source::new(&p)
            .unwrap()
            .geometry(Scope::House, &stop)
            .unwrap();
        p.select(Some(125));
        p.bau.gap = 2.2;
        p.bau.cap = false;
        p.view.single = true;
        let src = Source::new(&p).unwrap();
        assert_eq!(
            model.hash(),
            src.geometry(Scope::House, &stop).unwrap().hash()
        );
        assert_eq!(
            model.counts[Role::Glass as usize],
            model
                .faces
                .iter()
                .filter(|f| f.material == Role::Glass)
                .count()
        );
        for r in [
            Role::Glass,
            Role::Door,
            Role::Sill,
            Role::Frame,
            Role::Roof,
            Role::Wall,
            Role::Inside,
            Role::Stair,
        ] {
            assert!(model.counts[r as usize] > 0, "{r:?}")
        }
        assert!(model.hi.2 > 9.6 && model.lo.2 < -3.);
        let open = src.geometry(Scope::Open, &stop).unwrap();
        assert_eq!(open.counts[8], 0);
        let level = src.geometry(Scope::Level, &stop).unwrap();
        assert!(level.faces.len() < open.faces.len());
        assert!(level.lo.2 > -0.5 && level.hi.2 < 3.6);
        for id in [125, 126] {
            assert!(model.faces.iter().any(|f| f.object == id));
        }
        let window: Vec<_> = model
            .faces
            .iter()
            .filter(|f| f.object == 125 && f.material == Role::Glass)
            .collect();
        assert_eq!(window.len(), 2);
        let lo = window
            .iter()
            .flat_map(|f| f.p)
            .fold(Point::ONE * 1e6, Point::min);
        let hi = window
            .iter()
            .flat_map(|f| f.p)
            .fold(Point::ONE * -1e6, Point::max);
        assert!(((hi - lo).1 - 2.632).abs() < 0.0001);
        assert!((lo.2 - 0.804).abs() < 0.0001);
    }
}
