//! Nur für die kleine Orientierungsskizze im 3D-Inspektor. Der
//! Gebäudeschnitt und die eigentliche Zeichnung lesen weiterhin alle Wände.
use super::*;
use std::sync::Arc;

struct Overview {
    walls: Vec<[Pt; 2]>,
    outline: Vec<Pt>,
    size: Vec2,
    center: Pt,
    zoom: f32,
    image: TextureHandle,
}
fn wall_lines(doc: &Doc) -> impl Iterator<Item = [Pt; 2]> + '_ {
    doc.items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .map(|w| [w.a, w.b])
}
impl Overview {
    fn matches(&self, doc: &Doc, outline: &[Pt], size: Vec2) -> bool {
        self.size == size
            && self.outline == outline
            && self.walls.iter().copied().eq(wall_lines(doc))
    }
    fn create(ctx: &Context, doc: &Doc, outline: &[Pt], size: Vec2) -> Self {
        let walls: Vec<_> = wall_lines(doc).collect();
        let mut min = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut max = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in outline.iter().chain(walls.iter().flatten()) {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        let center = (min + max) * 0.5;
        let zoom = ((size.x - 16.).max(1.) / (max.x - min.x).max(0.1) as f32)
            .min((size.y - 14.).max(1.) / (max.y - min.y).max(0.1) as f32);
        let [w, h] = [size.x, size.y].map(|v| (v * 2.).round().clamp(2., 1024.) as usize);
        let at = |q: Pt| {
            vec2(w as f32 * 0.5, h as f32 * 0.5)
                + vec2((q.x - center.x) as f32, (q.y - center.y) as f32) * 2. * zoom
        };
        let mut raster = ColorImage::new([w, h], Color32::TRANSPARENT);
        for &[a, b] in &walls {
            let a = at(a);
            let d = at(b) - a;
            let steps = d.x.abs().max(d.y.abs()).ceil().max(1.) as usize;
            for step in 0..=steps {
                let p = a + d * (step as f32 / steps as f32);
                let x = p.x.floor() as usize;
                let y = p.y.floor() as usize;
                if x + 1 < w && y + 1 < h {
                    let i = y * w + x;
                    for k in [i, i + 1, i + w, i + w + 1] {
                        raster.pixels[k] = SUB;
                    }
                }
            }
        }
        let image = ctx.load_texture("Geschoss · Wandachsen", raster, TextureOptions::LINEAR);
        Self {
            walls,
            outline: outline.to_vec(),
            size,
            center,
            zoom,
            image,
        }
    }
}
pub(super) fn cached(
    ctx: &Context,
    doc: &Doc,
    outline: &[Pt],
    size: Vec2,
) -> Option<(Pt, f32, TextureHandle)> {
    if doc.items.len() < 2000 || outline.is_empty() {
        return None;
    }
    let id = Id::new("KIONOV.plan/Geschossstempel");
    let known = ctx.data(|d| d.get_temp::<Arc<Overview>>(id));
    let image = if let Some(o) = known.filter(|o| o.matches(doc, outline, size)) {
        o
    } else {
        let o = Arc::new(Overview::create(ctx, doc, outline, size));
        ctx.data_mut(|d| d.insert_temp(id, o.clone()));
        o
    };
    Some((image.center, image.zoom, image.image.clone()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stempel_folgt_wand_und_kontur_ohne_neuaufbau_beim_drehen() {
        let c = Context::default();
        let (mut d, b) = crate::messung::campus::example().unwrap();
        let mut pts = b.house.as_ref().unwrap().levels[0].plate.outline.clone();
        let r = vec2(112., 85.);
        let image = |d: &Doc, pts: &[Pt]| cached(&c, d, pts, r).unwrap().2.id();
        let old = image(&d, &pts);
        assert_eq!(old, image(&d, &pts));
        d.items
            .iter_mut()
            .find(|i| i.kind == Kind::Air)
            .unwrap()
            .a
            .x += 1.;
        assert_eq!(old, image(&d, &pts));
        d.items
            .iter_mut()
            .find(|i| i.kind == Kind::Wall)
            .unwrap()
            .a
            .x += 0.1;
        let changed = image(&d, &pts);
        assert_ne!(old, changed);
        pts[0].y += 0.3;
        assert_ne!(changed, image(&d, &pts));
    }
}
