//! Lokale Wegsuche auf einem eingefrorenen Netz. Nur der UI-Thread schreibt.
use super::*;
mod leuchte;
mod sturz;
use leuchte::Shift;

pub(crate) struct Diversion {
    cfg: Config,
    way: Way,
    axis: Edge,
    original: Network,
    request: Option<Inquiry>,
    shift: Option<Box<Shift>>,
}

pub(crate) struct RouteUndo {
    pub order: u64,
    pub wall: Id,
    pub link: Id,
    old: Link,
    endpoints: [Node; 2],
    elbows: Vec<Node>,
    segments: Vec<Link>,
    pub before: f64,
    pub after: f64,
    request: Option<Inquiry>,
    shift: Option<Box<Shift>>,
}

impl Diversion {
    pub fn find(link: Id, doc: Doc, book: Book, italian: bool) -> Result<Self, String> {
        let g = &book.network;
        let l = g.links.get(&link).ok_or("Strecke fehlt.")?;
        if g.inquiries.iter().any(|q| q.link == link) {
            return Err("Für die Strecke liegt eine Durchbruchsanfrage vor.".into());
        }
        let (from, to) = g.ends(l);
        let mut cfg = Config {
            from,
            to,
            ..Default::default()
        };
        cfg.connect_pair(g);
        cfg.zone(g, &doc, &book);
        let axis = cfg.axis(g, &book)?;
        let way = route::paths(cfg, axis, g, &doc, &book)
            .into_iter()
            .next()
            .ok_or_else(|| {
                let mut reasons = Vec::new();
                for (id, p, z) in [(from, axis.a, axis.z0), (to, axis.b, axis.z1)] {
                    let end = Edge { a: p, b: p, z0: z, z1: z };
                    for hit in findings(end, cfg, g, &doc, &book).into_iter().take(3) {
                        if italian {
                            let conflict = if hit.hard { "Interferenza" } else { "Distanza di rispetto" };
                            reasons.push(format!("Attacco #{id} · {conflict} · {}", hit.title));
                        } else {
                            let conflict = if hit.hard { "Kollision" } else { "Abstandsreserve" };
                            reasons.push(format!("Anschluss #{id} · {conflict} · {}", hit.title));
                        }
                    }
                }
                if reasons.is_empty() {
                    let direct = findings(axis, cfg, g, &doc, &book);
                    for hit in direct.into_iter().take(3) {
                        let label = if italian { "Percorso diretto" } else { "Direktweg" };
                        reasons.push(format!("{label} · {}", hit.title));
                    }
                }
                let why = reasons.join(" / ");
                if italian {
                    format!("Nessun percorso libero trovato per la linea #{link}. Rete invariata. {why}")
                } else {
                    format!("Kein freier Weg für Leitung #{link} gefunden. Netz unverändert. {why}")
                }
            })?;
        Ok(Self {
            cfg,
            way,
            axis,
            original: book.network,
            request: None,
            shift: None,
        })
    }

    pub fn apply(mut self, p: &mut Plan, wall: Id) -> Result<RouteUndo, String> {
        p.route_available()?;
        let b = &p.book;
        let g = &b.network;
        if g != &self.original || self.axis != self.cfg.axis(g, b)? {
            return Err("Leitungsnetz geändert. Umleitung erneut berechnen.".into());
        }
        let link = self.cfg.link.ok_or("Strecke fehlt.")?;
        let old = g.links[&link].clone();
        // Auch wenn inzwischen auf einem anderen Geschoss gezeichnet wurde,
        // alle Hindernisse und Abstände am aktuellen Modell erneut prüfen.
        let (mut doc, mut book) = (p.doc.clone(), b.clone());
        let next = if let Some(s) = &mut self.shift {
            s.install(&mut doc, &mut book, wall, self.cfg, &self.way)?;
            State::stage_checked(
                self.cfg,
                &self.way,
                &book.network,
                &doc,
                &book,
                s.request.as_mut(),
            )?
        } else if let Some(q)=self.request.as_mut() {
            if !q.concerns_wall(b,wall) {
                return Err("Bezugswand geändert. Querung erneut planen.".into());
            }
            State::stage_checked(self.cfg,&self.way,g,&p.doc,b,Some(q))?
        } else {
            State::stage_way(self.cfg, &self.way, g, &p.doc, b)?
        };
        let elbows = next
            .points
            .values()
            .filter(|n| n.id > g.counter)
            .cloned()
            .collect();
        let segments: Vec<_> = next
            .links
            .values()
            .filter(|l| l.id > g.counter)
            .cloned()
            .collect();
        let after = segments.iter().map(|l| next.length(l, b)).sum();
        let endpoints = [next.points[&old.a].clone(), next.points[&old.b].clone()];
        book.network = next;
        if self.request.as_ref().is_some_and(|q|q.wall_request(&doc,&book).is_none()) {
            return Err("Wandquerung nicht mehr eindeutig.".into());
        }
        p.try_commit_all(doc, book, false)?;
        Ok(RouteUndo {
            order: p.revision.epoch(),
            wall,
            link,
            old,
            endpoints,
            elbows,
            segments,
            before: self.axis.length(),
            after,
            request: self.request,
            shift: self.shift,
        })
    }
}

impl RouteUndo {
    pub(crate) fn has_request(&self)->bool {
        self.request.is_some() || self.shift.as_ref().is_some_and(|s|s.request.is_some())
    }

    pub fn revert(&self, p: &Plan) -> Result<(Doc, Book), String> {
        p.route_available()?;
        let g = &p.book.network;
        if g.links.contains_key(&self.link)
            || self
                .elbows
                .iter()
                .chain(&self.endpoints)
                .any(|n| g.points.get(&n.id) != Some(n) || !n.level_ok(&p.book))
            || self.segments.iter().any(|l| g.links.get(&l.id) != Some(l))
            || g.links.values().any(|l| {
                self.elbows.iter().any(|n| n.id == l.a || n.id == l.b) && !self.segments.contains(l)
            })
        {
            return Err("Umleitung geändert oder weiterverbunden. Keine Rücknahme.".into());
        }
        let mut b = p.book.clone();
        let mut d = p.doc.clone();
        let requests: Vec<_> = g
            .inquiries
            .iter()
            .filter(|q| self.segments.iter().any(|l| l.id == q.link))
            .collect();
        if requests
            != self
                .shift
                .iter()
                .filter_map(|s| s.request.as_ref())
                .chain(self.request.iter())
                .collect::<Vec<_>>()
        {
            return Err("Durchbruchsanfrage geändert. Keine Rücknahme.".into());
        }
        if let Some(s) = &self.shift {
            s.restore(&mut d, &mut b, &self.segments)?;
        }
        if let Some(q)=&self.request {
            if q.wall_request(&d,&b).is_none() {
                return Err("Querung geändert. Keine Rücknahme.".into());
            }
            b.network.inquiries.retain(|i|i!=q);
        }
        let next = &mut b.network;
        for l in &self.segments {
            next.links.remove(&l.id);
        }
        for n in &self.elbows {
            next.points.remove(&n.id);
        }
        next.links.insert(self.link, self.old.clone());
        // Kennungen gelöschter Bögen werden nicht wiederverwendet.
        next.validate()?;
        Ok((d, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_rejects_replaced_symbol_or_modified_source() -> Result<(), String> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let original = p.doc.clone();
        assert!(Diversion::move_light(208, 140, p.doc.clone(), p.book.clone(), false).is_err());
        let job = Diversion::move_light(208, 30, p.doc.clone(), p.book.clone(), false)?;
        p.doc.items.iter_mut().find(|i| i.id == 31).unwrap().thick += 0.1;
        let changed = p.doc.clone();
        let before = p.book.network.clone();
        assert!(job.apply(&mut p, 208).is_err());
        assert_eq!(p.doc, changed);
        assert_eq!(p.book.network, before);
        p.doc = original;
        let job = Diversion::move_light(208, 30, p.doc.clone(), p.book.clone(), false)?;
        p.book.network.points.get_mut(&28).unwrap().z += 0.15;
        let changed = p.book.network.clone();
        assert!(job.apply(&mut p, 208).is_err());
        assert_eq!(p.book.network, changed);
        Ok(())
    }

    #[test]
    fn light_and_inquiry_round_trip() -> Result<(), String> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let way = Diversion::find(140, p.doc.clone(), p.book.clone(), false)?;
        way.apply(&mut p, 208)?;
        let eg = p.doc.clone();
        let g = p.book.network.clone();
        let way = Diversion::move_light(208, 30, p.doc.clone(), p.book.clone(), false)?;
        let step = way.apply(&mut p, 208)?;
        let node = &p.book.network.points[&7];
        let item = Network::anchor(node, &p.doc, &p.book).unwrap();
        assert_eq!(node.p, item.a);
        assert_ne!(node.p, g.points[&7].p);
        eprintln!(
            "{:?} → {:?} · {} → {} m · {}",
            g.points[&7].p,
            node.p,
            step.before,
            step.after,
            step.light_note(false, false)
        );
        let raw = crate::detail::encode(&p.doc, &p.book);
        let (d, b) = crate::detail::decode(raw.as_bytes())?;
        let [q] = b.network.inquiries.as_slice() else {
            panic!("Querung fehlt")
        };
        assert!(q.label.contains("W-09") && q.current(&b.network, &d, &b));
        assert_eq!(b.network.points[&7].p, node.p);
        let (d, b) = step.revert(&p)?;
        assert_eq!(d, eg);
        assert_eq!(b.network.points, g.points);
        assert_eq!(b.network.links, g.links);
        assert_eq!(b.network.inquiries, g.inquiries);
        let moved = p.doc.clone();
        p.doc.items.iter_mut().find(|i| i.id == 31).unwrap().thick += 0.1;
        assert!(step.revert(&p).is_err());
        p.doc = moved;
        p.book.network.inquiries.clear();
        assert!(step.revert(&p).is_err());
        Ok(())
    }
    #[test]
    fn route_undo_preserves_new_branches_and_checks_touched_parts() -> Result<(), String> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let link = *p.book.network.links.keys().nth_back(2).unwrap();
        let way = Diversion::find(link, p.doc.clone(), p.book.clone(), false)?;
        let delta = way.apply(&mut p, 208)?;
        let clean = p.book.network.clone();
        let segment = delta.segments[0].id;
        p.book.network.links.get_mut(&segment).unwrap().size = [80., 40.];
        assert!(delta.revert(&p).is_err());
        p.book.network = clean.clone();
        let mut g = clean.clone();
        let socket = g.add(Power, 1, Socket, 1, &p.book, Pt::new(0.3, 1.), 1.);
        g.connect(delta.elbows[0].id, socket, &p.book)?;
        p.book.network = g;
        assert!(delta.revert(&p).is_err());
        p.book.network = clean;
        let extra = crate::netze::sample_link(&mut p.book, 1, 7., 1.8);
        let (_, b) = delta.revert(&p)?;
        assert_eq!(
            b.network.links.get(&extra),
            p.book.network.links.get(&extra)
        );
        assert_eq!(b.network.links.get(&link), Some(&delta.old));
        assert!(!b.network.links.contains_key(&segment));
        Ok(())
    }
}
