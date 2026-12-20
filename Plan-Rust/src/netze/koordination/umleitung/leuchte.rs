//! Sturzkonflikt eines gebundenen Lichtpunkts. Nur auf ausdrücklichen Auftrag
//! wandert die Leuchte. Weder Wand noch Öffnung werden verändert.
use super::*;
use crate::kern::Item;

pub(super) struct Shift {
    old: Node,
    symbol: Item,
    moved: Item,
    pub(super) request: Option<Inquiry>,
}

fn replace(d: &mut Doc, b: &mut Book, ix: usize, old: &Item, new: &Item) -> Result<(), String> {
    let current = b.index();
    if let Some(h) = b.house.as_mut() {
        h.switch(d, ix);
    }
    let item = d
        .items
        .iter_mut()
        .find(|i| i.id == old.id)
        .ok_or("Leuchte fehlt.")?;
    if item != old || b.types.label(old.id).is_some() {
        return Err("Leuchte geändert oder typgebunden.".into());
    }
    *item = new.clone();
    crate::kern::validate(d)?;
    if let Some(h) = b.house.as_mut() {
        h.switch(d, current);
        h.check(d)?;
    }
    Ok(())
}

fn in_room(d: &Doc, b: &Book, n: &Node) -> Result<Vec<Pt>, String> {
    let plan = floor(d, b, n.ix).ok_or("Geschoss fehlt.")?;
    let mut rooms = crate::raeume::erkennen(plan)
        .into_iter()
        .filter(|r| inside(n.p, &r.achsen));
    let r = rooms.next().ok_or("Raum der Leuchte ist offen.")?;
    if rooms.next().is_some() {
        return Err("Raumzuordnung unklar.".into());
    }
    Ok(r.punkte)
}

fn fits(p: Pt, symbol: &Item, room: &[Pt], c: Config, g: &Network, d: &Doc, b: &Book) -> bool {
    let n = &g.points[&c.to];
    let radius = symbol.thick * 0.5;
    let h = n.height(b);
    let point = Edge {
        a: p,
        b: p,
        z0: h,
        z1: h,
    };
    let size = [symbol.thick * 1000.; 2];
    let Some(plan) = floor(d, b, n.ix) else {
        return false;
    };
    inside(p, room)
        && findings(point, Config { size, ..c }, g, d, b).is_empty()
        && !plan.items.iter().any(|i| {
            i.id != symbol.id
                && matches!(i.kind, Kind::Light | Kind::Air)
                && p.dist(i.a) < radius + i.thick * 0.5 + 0.1
        })
}

// Ausschließlich eine bereits gekreuzte andere Wand kommt für eine
// Anfrage infrage. Die neue Querung muss rechtwinklig sein und nahe
// der alten Achse liegen. Ein Sturz ist nie eine Durchbruchsalternative.
fn crossing(
    q: &route::Resultat,
    c: Config,
    old: &[Hit],
    excluded: &str,
    plan: &Doc,
    b: &Book,
) -> Option<Option<Inquiry>> {
    if q.error.is_some() {
        return None;
    }
    match q.hits.as_slice() {
        [] => Some(None),
        [h] if h.key != excluded
            && old.iter().any(|x| {
                x.key == h.key
                    && x.hard
                    && x.p.dist(h.p) <= c.size[0] * 0.0005
                    && (x.z - h.z).abs() < EPS
            }) =>
        {
            let w = plan.items.iter().find(|w| {
                w.kind == Kind::Wall && b.identity.key(&format!("item/{}", w.id)) == h.key
            })?;
            let dir = direction(w.a, w.b);
            let station = dot(h.p - w.a, dir);
            let margin = c.radius();
            if station < margin
                || station + margin > w.a.dist(w.b)
                || plan.items.iter().any(|o| {
                    o.kind.is_opening() && o.host == w.id && {
                        let a = dot(o.a - w.a, dir);
                        let end = dot(o.b - w.a, dir);
                        station >= a.min(end) - margin && station <= a.max(end) + margin
                    }
                })
            {
                return None;
            }
            Some(Some(Inquiry::new(c, h)?))
        }
        _ => None,
    }
}

impl Diversion {
    pub(crate) fn move_light(
        wall: Id,
        link: Id,
        doc: Doc,
        book: Book,
        it: bool,
    ) -> Result<Self, String> {
        let g = &book.network;
        let l = g.links.get(&link).ok_or("Strecke fehlt.")?;
        let (from, to) = g.ends(l);
        let mut c = Config {
            from,
            to,
            ..Default::default()
        };
        c.connect_pair(g);
        c.zone(g, &doc, &book);
        let axis = c.axis(g, &book)?;
        let n = &g.points[&to];
        let msg = if it {
            "Serve un punto luce collegato a una sola linea sul piano della parete."
        } else {
            "Eine gebundene Leuchte mit einer Zuleitung im Wandgeschoss erforderlich."
        };
        let symbol = Network::anchor(n, &doc, &book).ok_or(msg)?;
        if n.role != Light
            || n.s != Power
            || g.points[&from].ix != n.ix
            || n.ix != book.level(wall)
            || symbol.a != n.p
            || symbol.b != n.p
            || symbol.host != 0
            || book.types.label(symbol.id).is_some()
            || g.links.values().filter(|x| x.a == to || x.b == to).count() != 1
            || g.inquiries.iter().any(|i| i.link == link)
        {
            return Err(msg.into());
        }
        let plan = floor(&doc, &book, n.ix).ok_or(msg)?;
        let w = find(plan, wall)
            .filter(|i| i.kind == Kind::Wall)
            .ok_or(msg)?;
        let room = in_room(&doc, &book, n)?;
        let excluded = book.identity.key(&format!("item/{wall}"));
        let old = findings(axis, c, g, &doc, &book);
        let point = Edge {
            a: n.p,
            b: n.p,
            z0: axis.z1,
            z1: axis.z1,
        };
        if !findings(point, c, g, &doc, &book)
            .iter()
            .any(|h| h.key == excluded)
        {
            return Err(if it {
                "Punto luce libero. Devia solo la linea."
            } else {
                "Lichtpunkt frei. Nur Leitung umlegen."
            }
            .into());
        }
        let u = direction(w.a, w.b);
        let mut v = normal(u);
        let side = dot(n.p - w.a, v);
        if side.abs() < EPS {
            return Err(if it {
                "Lato della parete incerto."
            } else {
                "Wandseite der Leuchte unklar."
            }
            .into());
        }
        if side < 0. {
            v = v * -1.;
        }
        let mut offsets = vec![];
        for i in 1..=10 {
            for j in -9..=9 {
                if i * i + j * j <= 100 {
                    offsets.push((i * i + j * j, i, j))
                }
            }
        }
        offsets.sort_unstable();
        let mut best = None;
        // Kleinste Verschiebung zuerst, bei gleichem Abstand hat ein
        // vollständig freier Weg Vorrang vor einer offenen Anfrage.
        let mut score = (i32::MAX, true, f64::INFINITY);
        for (r, i, j) in offsets {
            if r > score.0 {
                break;
            }
            let p = n.p + v * (i as f64 * 0.1) + u * (j as f64 * 0.1);
            if !fits(p, symbol, &room, c, g, &doc, &book) {
                continue;
            }
            let edge = Edge { b: p, ..axis };
            for via in route::candidates(c, edge, &doc, &book, g) {
                let q = route::evaluate(&via, edge, c, g, &doc, &book);
                if q.bends != via.len() {
                    continue;
                }
                let Some(request) = crossing(&q, c, &old, &excluded, plan, &book) else {
                    continue;
                };
                let rank = (r, request.is_some(), q.length);
                if rank >= score {
                    continue;
                }
                score = rank;
                let moved = Item {
                    a: p,
                    b: p,
                    ..symbol.clone()
                };
                let shift = Shift {
                    old: n.clone(),
                    symbol: symbol.clone(),
                    moved,
                    request,
                };
                best = Some((
                    Way {
                        title: "Leuchte".into(),
                        via,
                        manual: false,
                    },
                    shift,
                ));
            }
        }
        let (way, shift) = best.ok_or(if it {
            "Nessuna posizione adatta entro un metro. Rete invariata."
        } else {
            "Kein geeigneter Lichtpunkt im Umkreis von einem Meter. Netz unverändert."
        })?;
        Ok(Self {
            cfg: c,
            way,
            axis,
            original: book.network,
            request: None,
            shift: Some(Box::new(shift)),
        })
    }
}
impl Shift {
    pub(super) fn install(
        &self,
        d: &mut Doc,
        b: &mut Book,
        wall: Id,
        c: Config,
        way: &Way,
    ) -> Result<(), String> {
        let n = &self.old;
        if Network::anchor(n, d, b) != Some(&self.symbol)
            || b.level(wall) != n.ix
            || !fits(
                self.moved.a,
                &self.symbol,
                &in_room(d, b, n)?,
                c,
                &b.network,
                d,
                b,
            )
        {
            return Err("Lichtpunkt oder Raum geändert. Erneut prüfen.".into());
        }
        let axis = c.axis(&b.network, b)?;
        let old = findings(axis, c, &b.network, d, b);
        let excluded = b.identity.key(&format!("item/{wall}"));
        let plan = floor(d, b, n.ix).ok_or("Geschoss fehlt.")?;
        let q = route::evaluate(
            &way.via,
            Edge {
                b: self.moved.a,
                ..axis
            },
            c,
            &b.network,
            d,
            b,
        );
        if crossing(&q, c, &old, &excluded, plan, b).as_ref() != Some(&self.request) {
            return Err("Querung geändert. Erneut prüfen.".into());
        }
        replace(d, b, n.ix, &self.symbol, &self.moved)?;
        b.network.points.get_mut(&n.id).unwrap().p = self.moved.a;
        Ok(())
    }
    pub(super) fn restore(
        &self,
        d: &mut Doc,
        b: &mut Book,
        segments: &[Link],
    ) -> Result<(), String> {
        let n = &self.old;
        if Network::anchor(n, d, b) != Some(&self.moved)
            || b.network
                .links
                .values()
                .any(|l| (l.a == n.id || l.b == n.id) && !segments.contains(l))
        {
            return Err("Leuchte geändert oder weiterverbunden. Keine Rücknahme.".into());
        }
        if let Some(q) = &self.request {
            if !q.current(&b.network, d, b) {
                return Err("Querung geändert. Keine Rücknahme.".into());
            }
            b.network.inquiries.retain(|i| i != q);
        }
        replace(d, b, n.ix, &self.moved, &self.symbol)?;
        b.network.points.insert(n.id, n.clone());
        Ok(())
    }
}
impl RouteUndo {
    pub(crate) fn light_note(&self, it: bool, undo: bool) -> String {
        if let Some(q)=&self.request {
            return match (it,undo) {
                (true,true)=>format!(" Richiesta rimossa per {}.",q.label),
                (false,true)=>format!(" Anfrage für {} entfernt.",q.label),
                (true,false)=>format!(" Foro da verificare su {}. Nessun taglio.",q.label),
                (false,false)=>format!(" Durchbruchsanfrage für {} offen. Kein Ausschnitt.",q.label),
            };
        }
        let Some(s) = &self.shift else {
            return String::new();
        };
        let id = s.symbol.id;
        let dist = (s.symbol.a.dist(s.moved.a) * 1000.).round() as u32;
        let mut out = match (it, undo) {
            (true, true) => format!(" Punto luce #{id} ripristinato."),
            (true, false) => format!(" Punto luce #{id} spostato di {dist} mm."),
            (false, true) => format!(" Leuchte #{id} zurückgesetzt."),
            (false, false) => format!(" Leuchte #{id} um {dist} mm versetzt."),
        };
        if let Some(q) = &s.request {
            out.push_str(&match (it, undo) {
                (true, true) => format!(" Richiesta rimossa per {}.", q.label),
                (false, true) => format!(" Anfrage für {} entfernt.", q.label),
                (true, false) => format!(" Foro da verificare su {}. Nessun taglio.", q.label),
                (false, false) => format!(
                    " Durchbruchsanfrage für {} offen. Kein Ausschnitt.",
                    q.label
                ),
            });
        }
        out
    }
}
