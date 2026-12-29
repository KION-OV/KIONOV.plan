use super::*;
pub(crate) struct Product {
    pub ix: usize,
    pub tag: String,
    pub key: String,
    pub name: String,
    pub system: String,
    pub kind: &'static str,
    pub color: u32,
    pub status: String,
    pub p: [f64; 3],
    pub axis: Option<[f64; 3]>,
    pub size: [f64; 2],
    pub ends: Option<[u32; 2]>,
    pub anchor: Option<u32>,
    pub value: Option<f64>,
    pub unit: &'static str,
}
impl Service {
    pub(super) fn segment(self) -> &'static str {
        match self {
            Power => "CABLECARRIERSEGMENT",
            Supply | Extract | Transfer => "DUCTSEGMENT",
            _ => "PIPESEGMENT",
        }
    }
    fn device(self, r: Role) -> &'static str {
        match r {
            Light => "LIGHTFIXTURE",
            Socket => "OUTLET",
            Switch => "SWITCHINGDEVICE",
            Terminal => "AIRTERMINAL",
            Source if self == Power => "ELECTRICDISTRIBUTIONBOARD",
            Elbow | Junction | Riser => match self {
                Power => "CABLECARRIERFITTING",
                Supply | Extract | Transfer => "DUCTFITTING",
                _ => "PIPEFITTING",
            },
            Tap => "SANITARYTERMINAL",
            _ => "BUILDINGELEMENTPROXY",
        }
    }
    fn rgb(self) -> u32 {
        let c = self.color();
        (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
    }
}
impl Network {
    pub(crate) fn products(&self, d: &Doc, b: &Book) -> Result<Vec<Product>, String> {
        if self.points.is_empty() {
            return Ok(vec![]);
        }
        self.validate()?;
        let q = self.analyze(d, b);
        let mut out = vec![];
        for (&id, n) in &self.points {
            // IFC-10: Leitungsenden ohne eigenes Bauteil in der Quelldatei.
            if b.fachbauteile.hilfspunkte.contains(&id) {
                continue;
            }
            if !n.level_ok(b)
                || n.anchor.is_some() && !Self::anchor(n, d, b).is_some_and(|v| v.a == n.p)
            {
                return Err(format!("Leitungsnetz · Punkt {id} neu zuordnen. Der Raum- oder Höhenbezug ist veraltet."));
            }
            let size = match n.role {
                Light => 0.2,
                Terminal => 0.3,
                Source => 0.32,
                _ => 0.08,
            };
            out.push(Product {
                ix: n.ix,
                tag: format!("N-{id}"),
                key: n
                    .anchor
                    .as_ref()
                    .map_or_else(|| format!("net/{id}"), |(v, _)| format!("item/{v}")),
                name: n.name.clone(),
                system: n.group_name(),
                kind: n.s.device(n.role),
                color: n.s.rgb(),
                status: q.status(id),
                p: [n.p.x, -n.p.y, n.z],
                axis: None,
                size: [size, size],
                ends: None,
                anchor: n.anchor.as_ref().map(|(i, _)| *i),
                value: n.load,
                unit: n.s.unit(),
            });
        }
        for (&id, l) in &self.links {
            let (a, t) = (&self.points[&l.a], &self.points[&l.b]);
            if self.length(l, b) < 0.001 {
                return Err(format!("Leitungsnetz · Strecke {id} ohne Länge."));
            }
            let axis = [t.p.x - a.p.x, a.p.y - t.p.y, t.height(b) - a.height(b)];
            let load = q
                .sums
                .get(&self.ends(l).1)
                .filter(|v| v.missing == 0)
                .map(|v| v.load);
            out.push(Product {
                ix: a.ix,
                tag: format!("S-{id}"),
                key: format!("net/{id}"),
                name: format!("{} · {} → {}", a.group_name(), l.a, l.b),
                system: a.group_name(),
                kind: a.s.segment(),
                color: a.s.rgb(),
                status: q.status(id),
                p: [a.p.x, -a.p.y, a.z],
                axis: Some(axis),
                size: l.size.map(|v| v / 1000.),
                ends: Some([a.id, t.id]),
                anchor: None,
                value: load,
                unit: a.s.unit(),
            });
        }
        Ok(out)
    }
    pub(crate) fn delivery(&self, d: &Doc, b: &Book) -> Result<ausgabe::Files, String> {
        if self.points.is_empty() {
            let mut files = crate::regenwasser::dateien(d, b); // REG-02, auch ohne Leitungsnetz
            files.extend(crate::gruendach::dateien(b)); // BIM-23
            files.extend(crate::flachdach::dateien(b)); // BIM-25
            return Ok(files);
        }
        let products = self.products(d, b)?;
        let q = self.analyze(d, b);
        let mut files = self.files(&q, b);
        let mut bill =
            String::from("\u{feff}Strang;Bauteil;IFC_Klasse;GlobalId;Einheit;Menge;Status\r\n");
        for row in &products {
            let guid = crate::ifc_fach::kennung(b, row.kind, &row.key);
            let (unit, amount) = if let Some([x, y, z]) = row.axis {
                ("m", x.hypot(y).hypot(z))
            } else {
                ("Stk.", 1.)
            };
            let _ = write!(
                bill,
                "{};{};IFC{};{};{};{};{}\r\n",
                row.system,
                row.tag,
                row.kind,
                guid,
                unit,
                format!("{amount:.4}").replace('.', ","),
                row.status
            );
        }
        files.push(("Leistungsverzeichnis.csv".into(), bill.into_bytes()));
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let plan = floor(d, b, ix).unwrap();
            let walls = plan.items.iter().filter(|v| v.kind == Kind::Wall);
            let mut r = Rect::NOTHING;
            let at = |p: Pt| pos2(p.x as f32, p.y as f32);
            for v in walls.clone() {
                r.extend_with(at(v.a));
                r.extend_with(at(v.b));
            }
            for n in self.points.values().filter(|n| n.ix == ix) {
                r.extend_with(at(n.p));
            }
            if !r.is_finite() {
                continue;
            }
            let scale = 1000_f32 / (r.width() + 1.).max((r.height() + 1.) * 1.6);
            let map = |v: Pt| pos2(550., 376.) + (at(v) - r.center()) * scale;
            let mut svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="760"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" font-size="13"><text x="35" y="32" font-size="21">KIONOV  /  {}  ·  Netzplan  ·  {} offene Prüfpositionen im Projekt</text>"##,
                b.level_xml(ix),
                q.errors.len()
            );
            for v in walls {
                let (a, t) = (map(v.a), map(v.b));
                let _ = write!(
                    svg,
                    r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="#d7dfe4" stroke-width="{}"/>"##,
                    a.x,
                    a.y,
                    t.x,
                    t.y,
                    v.thick * scale as f64
                );
            }
            for l in self.links.values() {
                let (a, t) = (&self.points[&l.a], &self.points[&l.b]);
                if a.ix != ix && t.ix != ix {
                    continue;
                }
                let color = a.s.rgb();
                let (x, y) = (map(a.p), map(t.p));
                if a.ix != t.ix {
                    let n = if a.ix == ix { x } else { y };
                    let _ = write!(
                        svg,
                        r##"<circle cx="{}" cy="{}" r="13" stroke="#{color:06x}" fill="none"/><text x="{}" y="{}">S-{} · {}</text>"##,
                        n.x,
                        n.y,
                        n.x + 13.,
                        n.y + 16.,
                        l.id,
                        b.level_xml(if a.ix == ix { t.ix } else { a.ix })
                    );
                } else {
                    let mid = x + (y - x) * 0.5;
                    let _ = write!(
                        svg,
                        r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="#{color:06x}" stroke-width="4"/><text x="{}" y="{}">S-{}</text>"##,
                        x.x,
                        x.y,
                        y.x,
                        y.y,
                        mid.x + 5.,
                        mid.y - 5.,
                        l.id
                    );
                }
            }
            for n in self.points.values().filter(|v| v.ix == ix) {
                let a = map(n.p);
                let _ = write!(
                    svg,
                    r##"<circle cx="{}" cy="{}" r="6" fill="#{:06x}"/><text x="{}" y="{}">N-{}</text>"##,
                    a.x,
                    a.y,
                    n.s.rgb(),
                    a.x + 5.,
                    a.y - 8.,
                    n.id
                );
            }
            svg.push_str("<text x=\"35\" y=\"736\">Entwurf · Kürzel wie im Leistungsverzeichnis · ohne Druckmaßstab</text></g></svg>");
            files.push((format!("Netz-{ix:02}.svg"), svg.into_bytes()));
        }
        files.extend(crate::trinkwasser::dateien(d, b)); // SAN-01
        files.extend(crate::abwasser::dateien(d, b)); // SAN-04
        files.extend(crate::strangschema::dateien(d, b)); // SAN-06
        files.extend(crate::regenwasser::dateien(d, b)); // REG-02, REG-04
        files.extend(crate::gruendach::dateien(b)); // BIM-23
        files.extend(crate::flachdach::dateien(b)); // BIM-25
        Ok(files)
    }
}
