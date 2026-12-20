//! Lesende Projektion einer Anfrage auf den aktuellen Wandkörper.
use super::*;

pub(crate) struct WallRequest {
    pub floor: usize,
    pub wall: u32,
    pub link: u32,
    pub center: Pt,
    pub tangent: Pt,
    pub normal: Pt,
    pub station: f64,
    pub z: f64,
    pub depth: f64,
    pub size: [f64; 2],
    pub service: [f64; 2],
    pub ends: [Pt; 2],
    pub span: [f64; 2],
}

impl Network {
    pub(crate) fn requests(&self) -> &[Inquiry] {
        &self.inquiries
    }
}

impl WallRequest {
    /// Nächste seitliche Sturzkante in Achsrichtung, bezogen auf die
    /// Anfragemitte. Nur für eine gerade neu geprüfte Wandquerung aufrufen.
    pub(crate) fn adjacent_edge(&self,d:&Doc,b:&Book)->Option<f64> {
        let plan=floor(d,b,self.floor)?;
        let wall=plan.items.iter().find(|w|w.id==self.wall && w.kind==Kind::Wall)?;
        let openings=plan.items.iter().filter(|o|o.kind.is_opening() && o.host==wall.id).collect::<Vec<_>>();
        let [rx,rz]=self.size.map(|v|v*0.0005);
        let mut nearest=None;
        for lintel in crate::schichten::stuerze(plan,b,wall,&openings) {
            if lintel.oben < self.z-rz-EPS || lintel.unten > self.z+rz+EPS { continue; }
            let x=lintel.polygon.map(|p|dot(p-self.center,self.tangent));
            let lo=x.into_iter().fold(f64::INFINITY,f64::min);
            let hi=x.into_iter().fold(f64::NEG_INFINITY,f64::max);
            let edge=if hi< -rx-EPS {hi} else if lo>rx+EPS {lo} else {return None;};
            if nearest.is_none_or(|old:f64|edge.abs()<old.abs()) {nearest=Some(edge);}
        }
        nearest
    }
}

impl Inquiry {
    // Eine spätere Änderung des Sturzbereichs kann eine zuvor passende
    // Anfrage ungültig machen, auch wenn Wandachse und -dicke gleich bleiben.
    pub(super) fn clear_of_lintels(&self, d:&Doc, b:&Book)->bool {
        for ix in 0..b.house.as_ref().map_or(1,|h| h.levels.len()) {
            let Some(plan)=floor(d,b,ix) else {return false;};
            let Some(w)=plan.items.iter().find(|w|w.kind==Kind::Wall && self.concerns_wall(b,w.id)) else {continue;};
            let u=direction(w.a,w.b);
            let station=dot(self.p-w.a,u);
            let z=self.z-b.house.as_ref().map_or(0.,|h|h.z(ix));
            let [rx,rz]=self.size.map(|v|v*0.0005);
            let openings=plan.items.iter().filter(|o|o.kind.is_opening() && o.host==w.id).collect::<Vec<_>>();
            let lintels=crate::schichten::stuerze(plan,b,w,&openings);
            if let Some(spec)=b.walls.get(&w.id) {
                if openings.iter().any(|o|spec.opening_lintel(o).is_some()
                    && !lintels.iter().any(|s|s.tuer==Some(o.id))) {
                    return false;
                }
            }
            return lintels.iter().all(|s|{
                let xs=s.polygon.map(|p|dot(p-w.a,u));
                s.oben < z-rz-EPS || s.unten > z+rz+EPS
                    || xs.iter().all(|&x|x<station-rx-EPS)
                    || xs.iter().all(|&x|x>station+rx+EPS)
            });
        }
        true
    }

    pub(crate) fn concerns_wall(&self, b: &Book, wall: u32) -> bool {
        self.object == b.identity.key(&format!("item/{wall}"))
    }

    pub(crate) fn wall_request(&self, d: &Doc, b: &Book) -> Option<WallRequest> {
        let g = &b.network;
        if !g.inquiries.contains(self) || !self.current(g, d, b) {
            return None;
        }
        let link = g.links.get(&self.link)?;
        let (a, t) = g.ends(link);
        let ends = [g.points.get(&a)?.p, g.points.get(&t)?.p];
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let plan = floor(d, b, ix)?;
            let Some(w) = plan.items.iter().find(|w| {
                w.kind == Kind::Wall && self.concerns_wall(b, w.id)
            }) else {
                continue;
            };
            let tangent = direction(w.a, w.b);
            let normal = normal(tangent);
            let station = dot(self.p - w.a, tangent);
            let z = self.z - b.house.as_ref().map_or(0., |h| h.z(ix));
            let [x, y] = self.size.map(|mm| mm * 0.0005);
            let span = ends.map(|p| dot(p - self.p, normal));
            // Auch die Reserve muss in die Wand passen. Ein in der Wand
            // endendes Teilstück ist keine durchgehende Querung.
            if station < x
                || station + x > w.a.dist(w.b)
                || z < y
                || z + y > w.height
                || dot(self.p - w.a, normal).abs() > 0.0001
                || span[0].min(span[1]) > -w.thick * 0.5 + EPS
                || span[0].max(span[1]) < w.thick * 0.5 - EPS
            {
                return None;
            }
            return Some(WallRequest {
                floor: ix,
                wall: w.id,
                link: self.link,
                center: self.p,
                tangent,
                normal,
                station,
                z,
                depth: w.thick,
                size: self.size,
                service: link.size,
                ends,
                span,
            });
        }
        None
    }
}
