//! Öffnungsfüllungen gegen die gespeicherten 3D-Netzstrecken prüfen.
//! Der Wegeditor verwendet denselben räumlichen Schnitttest.
use super::*;
use crate::kern::Item;

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Crossings {
    pub checked: usize,
    pub unresolved: usize,
    pub count: usize,
    pub hits: Vec<Crossing>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Crossing {
    pub link: Id,
    pub light: Option<Id>,
    opening: Id,
    kind: Kind,
    service: Service,
    pub x: f64,
    pub z: f64,
    size: [f64; 2],
}

impl Crossing {
    pub(crate) fn at_opening(&self,id:Id)->bool { self.opening==id }
    pub fn electric(&self) -> bool { self.service == Power }

    pub fn label(&self, it: bool) -> String {
        let name = match (it, self.kind) {
            (true, Kind::Wall) => "Architrave",
            (false, Kind::Wall) => "Sturz",
            (true, Kind::Door) => "Porta",
            (true, _) => "Finestra",
            (false, Kind::Door) => "Tür",
            _ => "Fenster",
        };
        let service = if it {
            match self.service {
                Power => "Elettrico",
                Supply => "Mandata",
                Extract => "Ripresa",
                Transfer => "Transito",
                Heat => "Riscaldamento M",
                Return => "Riscaldamento R",
                Cold => "Raffrescamento M",
                CoolingReturn => "Raffrescamento R",
                Water => "Acqua",
                Drain => "Scarico",
            }
        } else {
            self.service.title()
        };
        format!(
            "{name} #{} · {service} #{} · {:.0} × {:.0} mm · A +{:.0} mm · z {:+.0} mm",
            self.opening,
            self.link,
            self.size[0],
            self.size[1],
            self.x * 1000.,
            self.z * 1000.
        )
    }
}

impl Crossings {
    pub(crate) fn lintel(b: &Book, wall: &Item, part: &crate::schichten::Stueck) -> Self {
        let [a,b1,c,d]=part.polygon;
        let volume=Item {
            kind:Kind::Wall, id:part.tuer.unwrap_or(wall.id),
            a:(a+d)*0.5,b:(b1+c)*0.5,
            height:part.oben-part.unten,sill:part.unten,
            ..Default::default()
        };
        let mut core=wall.clone();
        core.thick=a.dist(d);
        Self::scan(b,&core,&[&volume])
    }

    pub fn scan(b: &Book, w: &Item, openings: &[&Item]) -> Self {
        let mut out = Self::default();
        if openings.is_empty() {
            return out;
        }
        let g = &b.network;
        let z = b.house.as_ref().map_or(0., |h| h.z(b.level(w.id)));
        let u = direction(w.a, w.b);
        for l in g.links.values() {
            let c = Config {
                from: l.a,
                to: l.b,
                ..Default::default()
            };
            let Ok(edge) = c.axis(g, b) else {
                out.unresolved += 1;
                continue;
            };
            out.checked += 1;
            let [r, h] = l.size.map(|v| v * 0.0005);
            if wall_hit(edge, r, h, w, z, 0.).is_none() {
                continue;
            }
            for o in openings {
                let prism = Item {
                    a: o.a,
                    b: o.b,
                    height: o.height,
                    thick: w.thick,
                    ..Default::default()
                };
                if let Some(t) = wall_hit(edge, r, h, &prism, z + o.sill, 0.) {
                    out.count += 1;
                    if out.hits.len() < 64 {
                        let a = dot(o.a - w.a, u);
                        let end = dot(o.b - w.a, u);
                        out.hits.push(Crossing {
                            link: l.id,
                            light: g.points.get(&g.ends(l).1)
                                .filter(|n| n.role == Light && n.s == Power)
                                .and_then(|n| n.anchor.as_ref().map(|(id,_)| *id)),
                            opening: o.id,
                            kind: o.kind,
                            service: g.points[&l.a].s,
                            x: dot(edge.at(t) - w.a, u).clamp(a.min(end), a.max(end)),
                            z: (edge.elevation(t) - z).clamp(o.sill, o.sill + o.height),
                            size: l.size,
                        });
                    }
                }
            }
        }
        out
    }

    pub fn status(&self, it: bool) -> String {
        if it {
            format!(
                "Impianti · {} tratti · {} interferenze · {} da verificare",
                self.checked, self.count, self.unresolved
            )
        } else {
            format!(
                "Haustechnik · {} {} · {} {} · {} ungeklärt",
                self.checked,
                if self.checked == 1 {
                    "Strecke"
                } else {
                    "Strecken"
                },
                self.count,
                if self.count == 1 {
                    "Kollision"
                } else {
                    "Kollisionen"
                },
                self.unresolved
            )
        }
    }
}

impl Plan {
    pub(crate) fn opening_route(&mut self, wall: Id, link: Id) -> Result<usize, String> {
        self.route_available()?;
        let b = &self.book;
        let d = b.plan(&self.doc, wall);
        let w = d
            .items
            .iter()
            .find(|i| i.id == wall && i.kind == Kind::Wall)
            .ok_or("Wand fehlt.")?;
        let openings = d
            .items
            .iter()
            .filter(|o| o.kind.is_opening() && o.host == wall)
            .collect::<Vec<_>>();
        if !Crossings::scan(b, w, &openings)
            .hits
            .iter()
            .any(|h| h.link == link)
            && !crate::schichten::stuerze(d,b,w,&openings).iter().any(|s|
                Crossings::lintel(b,w,s).hits.iter().any(|h| h.link == link))
        {
            return Err("Kollision nicht mehr aktuell. Anschluss erneut prüfen.".into());
        }
        let g = &b.network;
        let (from, to) = g.ends(&g.links[&link]);
        let mut coord = State::default();
        coord.cfg.from = from;
        coord.cfg.to = to;
        coord.cfg.zone(g, &self.doc, b);
        coord.initialized = true;
        coord.search(g, &self.doc, b, false)?;
        self.open_network();
        self.network.select(from);
        self.network.view = 3;
        let n = coord.study.as_ref().map_or(0, |s| s.ways.len());
        self.network.coord = coord;
        Ok(n)
    }

    pub(crate) fn route_available(&self) -> Result<(),String> {
        if self.network.open
            || self.network.pending()
            || self.tech.pending()
            || self.proposal.is_some()
            || self.job.is_some()
        {
            return Err("Offene Bearbeitung zuerst abschließen.".into());
        }
        Ok(())
    }
}

pub(crate) fn sample_link(b: &mut Book, ix: usize, x: f64, z: f64) -> Id {
    sample_crossing(b,ix,Pt::new(x,0.9),Pt::new(x,2.1),z).unwrap()
}

pub(crate) fn sample_crossing(b:&mut Book,ix:usize,from:Pt,to:Pt,z:f64)->Result<Id,String>{
    let mut g = std::mem::take(&mut b.network);
    let a = g.add(Power, 1, Source, ix, b, from, z);
    let t = g.add(Power, 1, Socket, ix, b, to, z);
    let link = g.connect(a, t, b);
    b.network = g;
    link
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_riser_and_clearances() {
        let mut b = Book::default();
        let w = Item {
            id: 1,
            kind: Kind::Wall,
            a: Pt::new(1., 1.5),
            b: Pt::new(5., 1.5),
            height: 3.,
            thick: 0.3,
            ..Default::default()
        };
        let o = Item {
            id: 2,
            host: 1,
            kind: Kind::Window,
            a: Pt::new(3.5, 1.5),
            b: Pt::new(2.5, 1.5),
            sill: 1.,
            height: 1.2,
            ..Default::default()
        };
        sample_link(&mut b, 0, 3., 0.98);
        sample_link(&mut b, 0, 3., 2.22);
        sample_link(&mut b, 0, 2.47, 1.5);
        assert_eq!(Crossings::scan(&b, &w, &[&o]).count, 0);
        let edge = sample_link(&mut b, 0, 2.48, 1.5);
        let mut g = std::mem::take(&mut b.network);
        let a = g.add(Supply, 2, Source, 0, &b, Pt::new(3., 1.5), 0.);
        let end = g.add(Supply, 2, Terminal, 0, &b, Pt::new(3., 1.5), 3.);
        let riser = g.connect(a, end, &b).unwrap();
        b.network = g;
        let result = Crossings::scan(&b, &w, &[&o]);
        assert_eq!(result.count, 2);
        assert_eq!(result.hits[0].link, edge);
        assert_eq!(result.hits[1].link, riser);
        assert!((result.hits[1].z - 1.6).abs() < 1e-8);
        assert!(result.hits[1].label(true).contains("Finestra #2 · Mandata"));
        b.network.points.get_mut(&end).unwrap().level.clear();
        let result = Crossings::scan(&b, &w, &[&o]);
        assert_eq!((result.count, result.unresolved), (1, 1));
    }
}
