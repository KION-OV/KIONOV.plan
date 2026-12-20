//! Einen vorhandenen elektrischen Querverlauf neben den Sturz verschieben.
//! Nur das Netz und eine offene Anfrage werden geschrieben. Die Wand bleibt ganz.
use super::*;

impl Diversion {
    pub(crate) fn beside_lintel(
        wall: Id,
        link: Id,
        doc: Doc,
        book: Book,
        it: bool,
    ) -> Result<Self, String> {
        let fail = if it {
            "Nessuna deviazione con un solo foro laterale verificabile. Rete invariata."
        } else {
            "Kein Weg mit einer eindeutig prüfbaren Querung neben dem Sturz. Netz unverändert."
        };
        let g = &book.network;
        let l = g.links.get(&link).ok_or(fail)?;
        let (from, to) = g.ends(l);
        let ix = book.level(wall);
        if g.inquiries.iter().any(|q| q.link == link)
            || [from, to]
                .iter()
                .any(|id| g.points[id].ix != ix || g.points[id].s != Power)
        {
            return Err(fail.into());
        }
        let plan = floor(&doc, &book, ix).ok_or(fail)?;
        let w = plan
            .items
            .iter()
            .find(|w| w.id == wall && w.kind == Kind::Wall)
            .ok_or(fail)?;
        let openings = plan
            .items
            .iter()
            .filter(|o| o.kind.is_opening() && o.host == wall)
            .collect::<Vec<_>>();
        let lintels = crate::schichten::stuerze(plan, &book, w, &openings);
        let mut affected = lintels.iter().filter(|s| {
            oeffnungen::Crossings::lintel(&book, w, s)
                .hits
                .iter()
                .any(|h| h.link == link)
        });
        let lintel = affected.next().ok_or(fail)?;
        if affected.next().is_some() {
            return Err(fail.into());
        }
        let mut cfg = Config {
            from,
            to,
            ..Default::default()
        };
        cfg.connect_pair(g);
        cfg.zone(g, &doc, &book);
        let axis = cfg.axis(g, &book)?;
        let u = direction(w.a, w.b);
        let v = normal(u);
        let side = |p: Pt| dot(p - w.a, v);
        let station = |p: Pt| dot(p - w.a, u);
        let reserve = cfg.radius();
        if (axis.z0 - axis.z1).abs() > EPS
            || side(axis.a) * side(axis.b) >= 0.
            || [axis.a, axis.b]
                .iter()
                .any(|&p| side(p).abs() <= reserve + w.thick * 0.5)
        {
            return Err(fail.into());
        }
        // Exakte Wandrichtung auch bei gedrehtem Grundriss. Zwei Bögen,
        // senkrechte Querung, konstante Höhe, beide Anschlüsse unverändert.
        let bounds = lintel.polygon.map(station);
        let lo = bounds.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = bounds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut best: Option<(f64, Vec<Pt>, Inquiry)> = None;
        for i in 1..=20 {
            let distance = reserve + f64::from(i) * 0.05;
            for x in [lo - distance, hi + distance] {
                if x < reserve
                    || x + reserve > w.a.dist(w.b)
                    || openings.iter().any(|o| {
                        let (a, t) = (station(o.a), station(o.b));
                        x >= a.min(t) - reserve && x <= a.max(t) + reserve
                    })
                {
                    continue;
                }
                let via = [axis.a, axis.b].map(|p| w.a + u * x + v * side(p));
                let q = route::evaluate(&via, axis, cfg, g, &doc, &book);
                if q.error.is_some()
                    || q.bends != 2
                    || best.as_ref().is_some_and(|(len, _, _)| *len <= q.length)
                {
                    continue;
                }
                let [hit] = q.hits.as_slice() else {
                    continue;
                };
                let Some(ticket) = Inquiry::new(cfg, hit) else {
                    continue;
                };
                if !ticket.concerns_wall(&book, wall)
                    || !ticket.clear_of_lintels(&doc, &book)
                    || g.inquiries.iter().any(|q| q.object==ticket.object
                        && (q.z-ticket.z).abs() <= (q.size[1]+ticket.size[1])*0.0005 + EPS
                        && (station(q.p)-station(ticket.p)).abs() <= (q.size[0]+ticket.size[0])*0.0005 + EPS)
                    || (station(ticket.p) - x).abs() > 0.0001
                    || side(ticket.p).abs() > 0.0001
                {
                    continue;
                }
                best = Some((q.length, via.to_vec(), ticket));
            }
        }
        let (_, via, request) = best.ok_or(fail)?;
        Ok(Self {
            cfg,
            way: Way {
                title: "Sturz".into(),
                via,
                manual: false,
            },
            axis,
            original: book.network,
            request: Some(request),
            shift: None,
        })
    }
}
