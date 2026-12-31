//! Lokale Suche. Orthogonale Versätze folgen den Hinderniskanten.
//! Alle Varianten einschließlich Benutzerpunkten durchlaufen dieselbe Prüfung.
use super::*;

pub(super) struct Resultat {
    pub length: f64,
    pub bends: usize,
    pub hits: Vec<Hit>,
    pub error: Option<String>,
    pub points: Vec<(Pt, f64)>,
}
impl Resultat {
    pub fn free(&self) -> bool {
        self.hits.is_empty() && self.error.is_none()
    }
}
impl Config {
    pub fn connect_pair(&mut self, g: &Network) {
        self.link = g
            .links
            .values()
            .find(|l| (l.a == self.from && l.b == self.to) || (l.b == self.from && l.a == self.to))
            .map(|l| l.id);
        if let Some(id) = self.link {
            let l = &g.links[&id];
            (self.from, self.to) = g.ends(l);
            self.size = l.size;
        } else if let Some(a) = g.points.get(&self.from) {
            self.size = a.s.size()
        }
    }
    fn contains(self, p: Pt) -> bool {
        let r = self.radius();
        p.x >= self.lo.x + r - EPS
            && p.y >= self.lo.y + r - EPS
            && p.x <= self.hi.x - r + EPS
            && p.y <= self.hi.y - r + EPS
    }
    pub fn zone(&mut self, g: &Network, d: &Doc, b: &Book) {
        let Some(a) = g.points.get(&self.from) else {
            return;
        };
        let Some(t) = g.points.get(&self.to) else {
            return;
        };
        let mut lo = Pt::new(a.p.x.min(t.p.x) - 0.8, a.p.y.min(t.p.y) - 0.8);
        let mut hi = Pt::new(a.p.x.max(t.p.x) + 0.8, a.p.y.max(t.p.y) + 0.8);
        if let Some(plan) = floor(d, b, a.ix) {
            for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
                for p in [w.a, w.b] {
                    lo.x = lo.x.min(p.x);
                    lo.y = lo.y.min(p.y);
                    hi.x = hi.x.max(p.x);
                    hi.y = hi.y.max(p.y);
                }
            }
        }
        self.lo = lo;
        self.hi = hi;
    }
}
// Die gewählte Steigung bleibt über die gesamte horizontale Lauflänge konstant.
pub(super) fn evaluate(
    via: &[Pt],
    axis: Edge,
    c: Config,
    g: &Network,
    d: &Doc,
    b: &Book,
) -> Resultat {
    auswerten(via, axis, c, g, d, b, &koerper::Modell::direkt(d, b))
}

fn auswerten(via: &[Pt], axis: Edge, c: Config, g: &Network, d: &Doc, b: &Book, modell: &koerper::Modell) -> Resultat {
    let mut list = vec![axis.a];
    list.extend_from_slice(via);
    list.push(axis.b);
    let xy: f64 = list.windows(2).map(|p| p[0].dist(p[1])).sum();
    let mut res = Resultat {
        length: xy.hypot(axis.z1 - axis.z0),
        bends: 0,
        hits: vec![],
        error: None,
        points: vec![],
    };
    if list.iter().any(|&p| !c.contains(p)) {
        res.error = Some("Die Trasse mit Reserve liegt außerhalb der Freigabezone.".into())
    }
    if g.points[&c.from].s == Drain && axis.z0 >= axis.z1 - EPS {
        res.error = Some("Abwasser braucht Gefälle in Flussrichtung.".into())
    }
    if g.points[&c.to].role == Source
        || matches!(g.points[&c.from].role, Open | Tap | End | Terminal)
    {
        res.error = Some("Anschlussrichtung prüfen. An der Zentrale beginnen.".into())
    }
    if g.links
        .values()
        .any(|l| c.link != Some(l.id) && g.ends(l).1 == c.to)
    {
        res.error = Some("Das Ziel besitzt bereits eine Zuleitung.".into())
    }
    let mut x = 0.;
    let mut prev = axis.z0;
    let mut edges = Vec::new();
    for (i, pair) in list.windows(2).enumerate() {
        let a = pair[0];
        let t = pair[1];
        x += a.dist(t);
        let z = if xy < EPS {
            axis.z1
        } else {
            axis.elevation(x / xy)
        };
        let e = Edge {
            a,
            b: t,
            z0: prev,
            z1: z,
        };
        if e.length() < 0.001 || (!via.is_empty() && a.dist(t) < 0.001) {
            res.error = Some("Zwei Wegpunkte fallen zusammen.".into())
        }
        if i > 0 {
            let angle = dot(direction(list[i - 1], a), direction(a, t));
            if angle < -1. + EPS {
                res.error = Some("Der Weg läuft auf sich selbst zurück.".into())
            }
            if angle < 1. - EPS {
                res.bends += 1
            }
        }
        for &earlier in edges.iter().take(i.saturating_sub(1)) {
            if pipe_hit(earlier, e, c.radius() * 2., c.size[1] * 0.001).is_some() {
                res.error = Some("Der Weg kreuzt sich oder ist zu eng.".into())
            }
        }
        edges.push(e);
        for hit in befunde(e, c, g, d, b, false, modell) {
            if let Some(old) = res.hits.iter_mut().find(|h| h.key == hit.key) {
                if hit.hard && !old.hard {
                    *old = hit
                }
            } else {
                res.hits.push(hit)
            }
        }
        if i < via.len() {
            res.points.push((t, z))
        }
        prev = z;
    }
    res
}
pub(super) fn candidates(c: Config, e: Edge, d: &Doc, b: &Book, g: &Network) -> Vec<Vec<Pt>> {
    let (a, t) = (e.a, e.b);
    let mut pool = vec![vec![]];
    let mut xs = vec![];
    let mut ys = vec![];
    if (a.x - t.x).abs() > EPS && (a.y - t.y).abs() > EPS {
        pool.push(vec![Pt::new(a.x, t.y)]);
        pool.push(vec![Pt::new(t.x, a.y)])
    }
    let mut add = |p: Pt, extra: f64| {
        for sign in [-1., 1.] {
            let delta = sign * (c.radius() + extra + 0.05);
            xs.push(p.x + delta);
            ys.push(p.y + delta);
        }
    };
    add(c.lo, 0.);
    add(c.hi, 0.);
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        for w in floor(d, b, ix)
            .unwrap()
            .items
            .iter()
            .filter(|v| v.kind == Kind::Wall)
        {
            add(w.a, w.thick * 0.5);
            add(w.b, w.thick * 0.5);
        }
    }
    for v in &b.volumes.bodies {
        for &p in &v.ring {
            add(p, 0.)
        }
    }
    for n in g.points.values() {
        add(n.p, 0.2)
    }
    for k in 1..16 {
        let p = c.lo + (c.hi - c.lo) * (k as f64 / 16.);
        xs.push(p.x);
        ys.push(p.y);
    }
    let sort = |v: &mut Vec<f64>, lo: f64, hi: f64, mid: f64| {
        v.retain(|n| *n >= lo + c.radius() - EPS && *n <= hi - c.radius() + EPS);
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        v.sort_by(|x, y| (x - mid).abs().total_cmp(&(y - mid).abs()));
        v.truncate(56)
    };
    sort(&mut xs, c.lo.x, c.hi.x, (a.x + t.x) * 0.5);
    sort(&mut ys, c.lo.y, c.hi.y, (a.y + t.y) * 0.5);
    if (a.y - t.y).abs() > EPS {
        for &x in &xs {
            pool.push(vec![Pt::new(x, a.y), Pt::new(x, t.y)])
        }
    }
    if (a.x - t.x).abs() > EPS {
        for &y in &ys {
            pool.push(vec![Pt::new(a.x, y), Pt::new(t.x, y)])
        }
    }
    // Drei Bögen zum Umfahren versetzt stehender Hindernisse.
    for &x in xs.iter().take(7) {
        for &y in ys.iter().take(7) {
            pool.push(vec![Pt::new(x, a.y), Pt::new(x, y), Pt::new(t.x, y)]);
            pool.push(vec![Pt::new(a.x, y), Pt::new(x, y), Pt::new(x, t.y)]);
        }
    }
    pool
}
pub(super) fn paths(c: Config, e: Edge, g: &Network, d: &Doc, b: &Book) -> Vec<Way> {
    let mut valid = vec![];
    let modell = koerper::Modell::direkt(d, b);
    for via in candidates(c, e, d, b, g) {
        let q = auswerten(&via, e, c, g, d, b, &modell);
        if q.free() && q.bends == via.len() {
            let v = normal(direction(e.a, e.b));
            let offset =
                via.iter().map(|&p| dot(p - e.a, v)).sum::<f64>() / (via.len().max(1) as f64);
            valid.push((q.length, q.bends, offset, via));
        }
    }
    valid.sort_by(|x, y| {
        let l = x.0.total_cmp(&y.0);
        let k = x.1.cmp(&y.1);
        if c.priority == 0 {
            l.then(k)
        } else {
            k.then(l)
        }
    });
    let mut out = vec![];
    if !valid.is_empty() {
        let best = valid.remove(0);
        out.push(Way {
            title: "A".into(),
            via: best.3,
            manual: false,
        });
        let alt = valid
            .iter()
            .position(|v| v.2 * best.2 < -EPS)
            .or_else(|| {
                valid
                    .iter()
                    .position(|v| (v.2 - best.2).abs() > c.radius() * 2.)
            })
            .or_else(|| (!valid.is_empty()).then_some(0));
        if let Some(i) = alt {
            out.push(Way {
                title: "B".into(),
                via: valid.remove(i).3,
                manual: false,
            })
        }
    }
    out
}
impl State {
    pub fn pick(&mut self, g: &Network, d: &Doc, b: &Book, selected: Option<Id>) {
        *self = Self::default();
        self.initialized = true;
        if let Some(l) = selected
            .and_then(|id| g.links.get(&id))
            .or_else(|| g.links.values().next())
        {
            (self.cfg.from, self.cfg.to) = g.ends(l);
        } else if let Some(a) = selected
            .and_then(|id| g.points.get(&id))
            .or_else(|| g.points.values().next())
        {
            self.cfg.from = a.id;
            self.cfg.to = g
                .points
                .values()
                .find(|n| n.id != a.id && n.group == a.group && n.s == a.s)
                .map_or(0, |n| n.id);
        }
        self.cfg.connect_pair(g);
        self.cfg.zone(g, d, b);
    }
    pub fn stale(&self, g: &Network, d: &Doc, b: &Book) -> bool {
        self.study
            .as_ref()
            .is_some_and(|s| s.d != *d || s.b != *b || s.g != *g || s.cfg != self.cfg)
    }
    pub fn search(&mut self, g: &Network, d: &Doc, b: &Book, manual: bool) -> Result<(), String> {
        self.cfg.connect_pair(g);
        let c = self.cfg;
        let axis = c.axis(g, b)?;
        if manual && !self.stale(g, d, b) {
            if let Some(study) = &mut self.study {
                if let Some(i) = study.ways.iter().position(|w| w.title == "Manuell") {
                    self.index = i;
                } else {
                    self.index = study.ways.len();
                    study.ways.push(Way {
                        title: "Manuell".into(),
                        via: vec![],
                        manual: true,
                    });
                }
                self.drag = None;
                self.manual = true;
                self.message.clear();
                return Ok(());
            }
        }
        let ways = if manual {
            vec![Way {
                title: "Manuell".into(),
                via: vec![],
                manual: true,
            }]
        } else {
            paths(c, axis, g, d, b)
        };
        self.message = if ways.is_empty() {
            "Kein freier Weg gefunden. Die Verbindung bleibt unverändert.".into()
        } else {
            String::new()
        };
        self.study = Some(Study {
            cfg: c,
            g: g.clone(),
            d: d.clone(),
            b: b.clone(),
            ways,
        });
        self.index = 0;
        self.drag = None;
        self.manual = manual;
        self.finding = 0;
        Ok(())
    }
    // Nach einer Modelländerung die Suche mit neuer Geometrie wiederholen.
    // Gezeichnete Varianten bleiben erhalten, müssen aber die neue Prüfung
    // vollständig bestehen, bevor sie in den Netzentwurf gelangen können.
    pub fn refresh(&mut self, g: &Network, d: &Doc, b: &Book) -> Result<(), String> {
        let Some(old) = &self.study else {
            return Ok(());
        };
        let drawings = old
            .ways
            .iter()
            .filter(|v| v.manual)
            .cloned()
            .collect::<Vec<_>>();
        let focus = old
            .ways
            .get(self.index)
            .filter(|v| v.manual)
            .map(|v| v.title.clone());
        self.search(g, d, b, false)?;
        let study = self.study.as_mut().unwrap();
        for drawing in drawings {
            let i = study
                .ways
                .iter()
                .position(|v| v.title == drawing.title)
                .unwrap_or(study.ways.len());
            if focus.as_ref() == Some(&drawing.title) {
                self.index = i
            }
            if i == study.ways.len() {
                study.ways.push(drawing)
            } else {
                study.ways[i] = drawing
            }
        }
        Ok(())
    }
    pub fn reject(&mut self) {
        if let Some(study) = &mut self.study {
            if self.index < study.ways.len() {
                study.ways.remove(self.index);
            }
            self.index = self.index.min(study.ways.len().saturating_sub(1));
            self.manual = false;
            self.drag = None;
            self.message = "Variante verworfen. Netz unverändert.".into()
        }
    }
    pub fn stage(&self, g: &Network, d: &Doc, b: &Book) -> Result<Network, String> {
        if self.stale(g, d, b) {
            return Err("Modell oder Vorgaben geändert. Wege neu berechnen.".into());
        }
        let way = self
            .study
            .as_ref()
            .and_then(|s| s.ways.get(self.index))
            .ok_or("Zuerst einen Weg wählen.")?;
        Self::stage_way(self.cfg, way, g, d, b)
    }

    pub(super) fn stage_way(c: Config, way: &Way, g: &Network, d: &Doc, b: &Book) -> Result<Network,String> {
        if c.link.is_some() && way.via.is_empty() {
            return Err("Die direkte Strecke ist bereits vorhanden.".into());
        }
        Self::stage_checked(c, way, g, d, b, None)
    }

    // Eine offene Durchbruchsanfrage wird nur an der tatsächlich geprüften
    // Teilstrecke eingetragen. Die reguläre Wegsuche toleriert keine Treffer.
    pub(super) fn stage_checked(c: Config, way: &Way, g: &Network, d: &Doc, b: &Book,
        mut request: Option<&mut Inquiry>) -> Result<Network,String> {
        let axis = c.axis(g, b)?;
        let q = evaluate(&way.via, axis, c, g, d, b);
        if let Some(err) = q.error {
            return Err(err);
        }
        let expected = match q.hits.as_slice() {
            [] => request.is_none(),
            [h] => request.is_some() && Inquiry::new(c,h).as_ref() == request.as_deref(),
            _ => false,
        };
        if !expected {
            return Err("Weg mit Restkonflikt. Abstand oder Verlauf ändern.".into());
        }
        let n = &g.points[&c.from];
        let mut next = g.clone();
        if let Some(id) = c.link {
            next.links.remove(&id);
        }
        let mut start = c.from;
        let mut chain = Vec::new();
        for (pt, z) in q.points {
            chain.push(next.add(n.s, n.group, Elbow, n.ix, b, pt, z - axis.z0 + n.z))
        }
        chain.push(c.to);
        for end in chain {
            let id = next.connect(start, end, b)?;
            next.links.get_mut(&id).unwrap().size = c.size;
            start = end;
        }
        if let Some(ticket) = request.as_mut() {
            let mut matched = false;
            for l in next.links.values().filter(|l| l.id > g.counter) {
                let (from,to) = next.ends(l);
                let part = Config { from, to, link: Some(l.id), ..c };
                let hits = findings(part.axis(&next,b)?,part,&next,d,b);
                if hits.is_empty() { continue; }
                if matched || hits.len()!=1 || Inquiry::new(c,&hits[0]).as_ref()!=Some(&**ticket) {
                    return Err("Querung nicht mehr eindeutig.".into());
                }
                ticket.link = l.id;
                matched = true;
            }
            if !matched || !ticket.current(&next,d,b) {
                return Err("Anfrage passt nicht zum neuen Verlauf.".into());
            }
            next.inquiries.push((**ticket).clone());
        }
        next.validate()?;
        let report = next.analyze(d, b);
        if [c.from, c.to]
            .iter()
            .any(|id| !report.sums.contains_key(id))
        {
            return Err("Die Strecke würde einen Ring erzeugen.".into());
        }
        Ok(next)
    }
}
impl Inquiry {
    pub(super) fn new(c: Config, h: &Hit) -> Option<Self> {
        if !h.hard || !h.structure {
            return None;
        }
        Some(Self {
            link: c.link?,
            object: h.key.clone(),
            label: h.title.clone(),
            p: h.p,
            z: h.z,
            size: c.size.map(|v| v + (c.tray + c.part) * 2.),
            depth: h.depth,
            tray_mm: c.tray,
            part_mm: c.part,
            plattenstand: h.plattenstand.clone(),
        })
    }
    pub fn current(&self, g: &Network, d: &Doc, b: &Book) -> bool {
        let Some(l) = g.links.get(&self.link) else {
            return false;
        };
        let (from, to) = g.ends(l);
        let c = Config {
            from,
            to,
            link: Some(l.id),
            size: l.size,
            tray: self.tray_mm,
            part: self.part_mm,
            ..Config::default()
        };
        let Ok(axis) = c.axis(g, b) else { return false };
        findings(axis, c, g, d, b).iter().any(|h| {
            h.hard
                && h.structure
                && h.key == self.object
                && h.plattenstand == self.plattenstand
                && h.p.dist(self.p) < 0.0001
                && (h.z - self.z).abs() < 0.0001
                && (h.depth - self.depth).abs() < 0.0001
                && c.size.map(|v| v + (c.tray + c.part) * 2.) == self.size
        }) && self.clear_of_lintels(d,b)
    }
}
impl Plan {
    pub fn sample_coordination(&mut self) {
        let mut d = Doc::default();
        for (a, y, x, t) in [
            (0., 0., 12., 0.),
            (12., 0., 12., 8.),
            (12., 8., 0., 8.),
            (0., 8., 0., 0.),
            (2., 2.2, 2., 5.8),
            (4., 2.2, 4., 5.8),
            (6., 2.2, 6., 5.8),
            (8., 2.1, 8., 3.81),
            (10., 4.19, 10., 6.3),
        ] {
            d.items.push(crate::kern::Item {
                kind: Kind::Wall,
                id: d.items.len() as u32 + 1,
                thick: 0.16,
                height: 3.,
                a: Pt::new(a, y),
                b: Pt::new(x, t),
                ..Default::default()
            });
        }
        self.replace(d, "Zuluft · Trassenprüfung");
        self.open_network();
        let e = &mut self.network;
        let g = &mut e.draft;
        let b = &self.book;
        let start = g.add(Supply, 1, Source, 0, b, Pt::new(0.8, 4.), 2.45);
        let end = g.add(Supply, 1, Terminal, 0, b, Pt::new(11.2, 4.), 2.45);
        g.points.get_mut(&end).unwrap().load = Some(160.);
        let route = g.connect(start, end, b).unwrap();
        e.selected = Some(route);
        e.view = 3;
        e.s = Supply;
        e.coord.pick(g, &self.doc, b, e.selected);
        e.coord.search(g, &self.doc, b, false).unwrap();
    }
}
