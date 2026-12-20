//! Schematische Verbindung vom Spülenschrank bis zu zwei definierten Übergabepunkten.
use super::*;

const PORTS: [(Service, f64, f64); 2] = [(Water, -0.10, 0.55), (Drain, 0.10, 0.45)];

impl Network {
    // Nur den eigenen senkrechten Abgang verschieben. Übergaben und Verteiler bleiben stehen.
    pub(crate) fn shift_kitchen_ports(&mut self,wall:u32,ix:usize,key:&str,step:Pt)->Result<(),String>{
        let mut moves=Vec::new();
        for tap in self.points.values().filter(|n|n.ix==ix &&
            n.wall.as_ref().is_some_and(|m|m.id==wall && (m.sink.as_deref()==Some(key)||m.appliance.as_deref()==Some(key)))){
            let neighbours=|id| self.links.values().filter_map(move |l|
                if l.a==id{Some(l.b)}else if l.b==id{Some(l.a)}else{None}).collect::<Vec<_>>();
            let ends=neighbours(tap.id);
            let &[id]=ends.as_slice() else{return Err("Verzweigten Spülenanschluss manuell verlegen.".into())};
            if tap.role==Socket && self.points.get(&id).is_some_and(|n|n.role==Source && n.wall.is_none()){
                moves.push(tap.id);
                continue;
            }
            let bend=self.points.get(&id).filter(|n|n.role==Elbow && n.s==tap.s && n.ix==ix &&
                n.p.dist(tap.p)<0.001 && n.wall.as_ref().is_some_and(|m|m.id==wall) && neighbours(id).len()==2)
                .ok_or("Kein eigener Bogen unter dem Spülenanschluss.")?;
            moves.extend([tap.id,bend.id]);
            // Den eigenen horizontalen Leitungsabschnitt mitnehmen, bis zum
            // letzten Wandbogen vor dem ortsfesten Zulauf. Keine Abzweige mitziehen.
            if tap.role==Socket{
                let mut last=tap.id;
                let mut current=bend.id;
                loop{
                    let Some(next)=neighbours(current).into_iter().find(|&v|v!=last) else{break};
                    let Some(n)=self.points.get(&next) else{break};
                    if n.role!=Elbow || n.ix!=ix || n.s!=Power || !n.wall.as_ref().is_some_and(|m|m.id==wall){break}
                    if moves.contains(&next) || neighbours(next).len()!=2{return Err("Verzweigten Stromkreis prüfen.".into())}
                    moves.push(next);
                    last=current;
                    current=next;
                }
            }
        }
        moves.sort_unstable();
        if moves.windows(2).any(|p|p[0]==p[1]){return Err("Gemeinsam genutzter Anschlussbogen.".into())}
        for id in moves{
            let m=self.points.get_mut(&id).and_then(|n|n.wall.as_mut()).ok_or("Wandanschluss fehlt.")?;
            m.station+=dot(step,m.axis);
        }
        Ok(())
    }
}

impl Plan {
    pub(crate) fn sink_at(&self, id: u32) -> Result<(Pt, Pt, String), String> {
        let w = find(&self.doc, id)
            .filter(|w| w.kind == Kind::Wall)
            .ok_or("Küchenwand auswählen.")?;
        let ix = self.book.index();
        let mut sinks = self
            .book
            .volumes
            .furniture
            .iter()
            .filter(|f| f.ix(&self.book) == Some(ix))
            .filter_map(|f| Some((f.sink_zone()?, &f.id)))
            .filter(|&((at, u, _, _, _), _)| {
                let a = dot(w.a - at, u);
                let b = dot(w.b - at, u);
                a.min(b) <= -0.10
                    && a.max(b) >= 0.10
                    && (dot(at - w.a, normal(u)) - w.thick * 0.5).abs() < 0.001
                    && dot(w.b - w.a, normal(u)).abs() < 1e-6
            });
        let ((at, u, half, low, high), key) = sinks
            .next()
            .ok_or("Spülenschrank an dieser Wand mit 20 mm Rückfuge erforderlich.")?;
        if sinks.next().is_some() {
            return Err("Mehrere Spülen an der Wand.".into());
        }
        if half < 0.15 || low > 0.45 || high < 0.55 {
            return Err("Anschlüsse passen nicht in das Spülenmodul.".into());
        }
        Ok((at, u, key.clone()))
    }

    pub(crate) fn sample_sink(&mut self, wall: u32) -> Result<(), String> {
        let (at, u, _) = self.sink_at(wall)?;
        let mut g = self.book.network.clone();
        for (s, offset, _) in PORTS {
            let fixed = at + u * offset + normal(u) * 1.6;
            let source = g.add(
                s,
                1,
                Source,
                self.book.index(),
                &self.book,
                fixed,
                if s == Drain { -0.032 } else { 0. },
            );
            g.points.get_mut(&source).unwrap().name = format!("{} · Übergabe Beispiel", s.title());
        }
        self.install_sink(wall, g).map(|_| ())
    }

    pub(crate) fn connect_sink(&mut self, wall: u32) -> Result<String, String> {
        self.install_sink(wall, self.book.network.clone())
    }

    fn install_sink(&mut self, wall: u32, mut g: Network) -> Result<String, String> {
        let (at, u, sink) = self.sink_at(wall)?;
        let ix = self.book.index();
        for (s, offset, height) in PORTS {
            let p = at + u * offset;
            if g.points.values().any(|n| {
                n.ix == ix
                    && n.s == s
                    && n.role == Tap
                    && (n.p.dist(p) < 0.20 || n.wall.as_ref().is_some_and(|m| m.id == wall))
            }) {
                return Err(format!(
                    "{} an der Küchenwand bereits vorhanden. Netz prüfen.",
                    s.title()
                ));
            }
            let mut sources = g.points.values().filter(|n| {
                n.s == s
                    && n.ix == ix
                    && n.level_ok(&self.book)
                    && n.role == Source
                    && !g.links.values().any(|l| l.a == n.id || l.b == n.id)
            });
            let message = format!(
                "{} benötigt genau einen freien Übergabepunkt im Geschoss.",
                s.title()
            );
            let first = sources.next().ok_or_else(|| message.clone())?;
            if sources.next().is_some() {
                return Err(message);
            }
            let (source, group) = (first.id, first.group);
            if s == Drain && first.z >= 0. {
                return Err(
                    "Abwasserübergabe muss unter dem Bogen am Fertigfußboden liegen.".into(),
                );
            }
            let bend = g.add(s, group, Elbow, ix, &self.book, p, 0.);
            let tap = g.add(s, group, Tap, ix, &self.book, p, height);
            for key in [bend, tap] {
                let n = g.points.get_mut(&key).unwrap();
                let mut m = Mount::nearest(n, &self.doc, &self.book)?;
                if key == tap {
                    m.sink = Some(sink.clone());
                }
                if m.id != wall {
                    return Err("Wandseite der Spüle prüfen.".into());
                }
                n.wall = Some(m);
                n.name = format!("Spüle · {} · {}", s.title(), n.role.label());
            }
            g.connect(source, bend, &self.book)?;
            g.connect(bend, tap, &self.book)?;
        }
        g.validate()?;
        let mut b = self.book.clone();
        b.network = g;
        self.try_commit_all(self.doc.clone(), b, false)?;
        Ok("Spüle · Trinkwasser 550 mm · Abwasser 450 mm · Entwurf ab FFB. Trasse und Querschnitte prüfen.".into())
    }
}

impl Network {
    // Der Wandversatz selbst bewegt beide Anschlüsse mit. Nur die
    // zusätzliche seitliche Ausweichbewegung verändert ihre Lage im Schrank.
    pub(crate) fn sink_fits(&self, piece: &crate::moebel::Piece, lateral: Pt) -> bool {
        self.points
            .values()
            .filter(|n| n.wall.as_ref().and_then(|m| m.sink.as_ref()) == Some(&piece.id))
            .all(|n| {
                piece.sink_zone().is_some_and(|(at, u, half, low, high)| {
                    let r = n.p - at - lateral;
                    dot(r, u).abs() + 0.05 <= half + 1e-8
                        && dot(r, normal(u)).abs() < 0.001
                        && (low..=high).contains(&n.z)
                })
            })
    }
    pub(super) fn pipe_report(
        &self,
        link: &Link,
        lengths: [f64; 2],
        b: &Book,
        it: bool,
        report: &mut String,
    ) {
        let a = &self.points[&link.a];
        let t = &self.points[&link.b];
        let label = match (a.s, it) {
            (Water, true) => "Acqua",
            (Drain, true) => "Scarico",
            _ => a.s.title(),
        };
        if (lengths[0] - lengths[1]).abs() > 1e-6 {
            let _ = write!(
                report,
                " · {label} #{} {:.2} → {:.2} m",
                link.id, lengths[0], lengths[1]
            );
            let length = a.p.dist(t.p);
            if a.s == Drain && length > 1e-6 {
                let slope = (a.height(b) - t.height(b)) * 100. / length;
                let _ = write!(report, " ({slope:.2} %)");
            }
        }
        for n in [a, t]
            .into_iter()
            .filter(|n| n.role == Tap && n.wall.is_some())
        {
            let Some(key) = n.wall.as_ref().and_then(|m| m.sink.as_ref()) else {
                continue;
            };
            if !b
                .volumes
                .furniture
                .iter()
                .filter(|f| &f.id == key && f.ix(b) == Some(n.ix))
                .any(|f| self.sink_fits(f, Pt::new(0., 0.)))
            {
                let msg = if it {
                    "Controllare il lavello"
                } else {
                    "Spülenmodul verfehlt"
                };
                let _ = write!(report, " · {msg} · {label} #{}", n.id);
            }
        }
    }
}
#[cfg(test)]
mod tests;
