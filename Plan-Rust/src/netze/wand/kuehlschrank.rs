//! Schematischer Abgang im Küchenraum. Anschlusswert bleibt am Gerät offen.
use super::*;

impl Network {
    pub(crate) fn fridge_point(&self, key: &str, ix: usize) -> Result<Option<(Id, Id)>, String> {
        let mut points = self
            .points
            .values()
            .filter(|n| n.ix == ix && n.role == Socket)
            .filter_map(|n| {
                n.wall
                    .as_ref()
                    .filter(|m| m.fridge.as_deref() == Some(key))
                    .map(|m| (n.id, m.id))
            });
        let first = points.next();
        if points.next().is_some() {
            return Err("Mehrere Steckdosen am selben Kühlschrank.".into());
        }
        Ok(first)
    }

    fn fridge_parent(&self, id: Id, role: Role) -> Result<Id, String> {
        let mut incoming = self.links.values().filter(|l| l.b == id);
        let parent = incoming
            .next()
            .and_then(|l| self.points.get(&l.a))
            .filter(|n| n.role == role && n.s == Power && n.ix == self.points[&id].ix)
            .ok_or("Bestehenden Kühlschrankabgang im Netz prüfen.")?;
        if incoming.next().is_some()
            || (role != Source
                && (parent.anchor.is_some()
                    || self.links.values().filter(|l| l.a == parent.id).count() != 1))
        {
            return Err("Verzweigten Kühlschrankabgang manuell prüfen.".into());
        }
        Ok(parent.id)
    }

    pub(crate) fn fridge_supply(
        &mut self,
        d: &Doc,
        b: &Book,
        f: &crate::moebel::Piece,
        ring: &[Pt],
    ) -> Result<String, String> {
        let ix = b.index();
        let (at, axis, half, low, high) = f.fridge_zone().ok_or("Kühlschrank fehlt.")?;
        if f.ix(b) != Some(ix) || half < 0.05 || low > high {
            return Err("Geräteabmessungen prüfen.".into());
        }
        let existing = self.fridge_point(&f.id, ix)?;
        let clear = b
            .house
            .as_ref()
            .and_then(|h| h.levels.get(ix))
            .ok_or("Lichte Höhe fehlt.")?
            .clear;
        let top = clear - 0.15;
        let (source, up, down, socket) = if let Some((socket, _)) = existing {
            let down = self.fridge_parent(socket, Elbow)?;
            let up = self.fridge_parent(down, Elbow)?;
            let source = self.fridge_parent(up, Source)?;
            if self.points[&up].wall.is_some()
                || self.points[&down]
                    .wall
                    .as_ref()
                    .is_none_or(|m| m.fridge.is_some() || m.appliance.is_some() || m.sink.is_some())
                || self.links.values().any(|l| l.a == socket)
            {
                return Err("Abgang wurde geändert. Leitungsnetz prüfen.".into());
            }
            (source, up, down, socket)
        } else {
            let mut candidates = self.points.values().filter(|n| {
                n.ix == ix && n.level_ok(b) && n.s == Power && n.role == Source && inside(n.p, ring)
            });
            let src = candidates
                .next()
                .ok_or("Kein Stromverteiler im Küchenraum.")?;
            if candidates.next().is_some() {
                return Err("Mehrere Verteiler im Küchenraum. Stromkreis manuell wählen.".into());
            }
            let (source, group, origin) = (src.id, src.group, src.p);
            let up = self.add(Power, group, Elbow, ix, b, origin, top);
            let down = self.add(Power, group, Elbow, ix, b, at, top);
            let socket = self.add(
                Power,
                group,
                Socket,
                ix,
                b,
                at,
                (f.offset + 0.35).clamp(low, high),
            );
            for (id, name) in [
                (up, "Steigleitung"),
                (down, "Wandbogen"),
                (socket, "Steckdose"),
            ] {
                self.points.get_mut(&id).unwrap().name = format!("Kühlschrank · {name}");
            }
            (source, up, down, socket)
        };
        let origin = self.points[&source].p;
        if top <= self.points[&socket].z + 0.05 || top <= self.points[&source].z + 0.05 {
            return Err("Zu wenig Höhe für die obere Leitungsführung.".into());
        }
        let up_node = self.points.get_mut(&up).unwrap();
        up_node.p = origin;
        up_node.z = top;
        for id in [down, socket] {
            let n = self.points.get_mut(&id).unwrap();
            n.p = at;
            if id == down {
                n.z = top;
            }
            let mut m = Mount::nearest(n, d, b)?;
            n.p = m.position(n, d, b)?;
            if n.p.dist(at) > 0.001 || dot(axis, m.axis).abs() < 0.99999 {
                return Err("Kühlschrank mit 20 mm Rückfuge parallel zur Wand ausrichten.".into());
            }
            if id == socket {
                m.fridge = Some(f.id.clone());
            }
            n.wall = Some(m);
        }
        let wall = self.points[&socket].wall.as_ref().unwrap().id;
        let target = self.points[&socket].p;
        if !crate::gelaende::contains_path(ring, &[origin, target + normal(axis) * 0.001]) {
            return Err("Leitungsweg verlässt die Küche. Abgang im Netz planen.".into());
        }
        if self.points.values().any(|n| {
            n.id != socket
                && n.ix == ix
                && n.role == Socket
                && n.p.dist(target) < 0.10
                && (n.z - self.points[&socket].z).abs() < 0.1
        }) {
            return Err("An der Geräteposition liegt bereits eine Steckdose.".into());
        }
        let mut length = 0.;
        for (a, z) in [(source, up), (up, down), (down, socket)] {
            let id = if existing.is_some() {
                self.links
                    .values()
                    .find(|l| l.a == a && l.b == z)
                    .ok_or("Leitungsabschnitt fehlt.")?
                    .id
            } else {
                self.connect(a, z, b)?
            };
            length += self.length(&self.links[&id], b);
        }
        self.update(d, b)?;
        self.validate()?;
        if let Some(reason) = self.module_problem(socket, b) {
            return Err(reason);
        }
        let load = self.points[&socket]
            .load
            .map_or_else(|| "Anschlusswert offen".into(), |v| format!("{v:.0} W"));
        Ok(format!(" · Kühlschrank #{socket} an Wand #{wall} · Verteiler #{source} · Leitung {length:.2} m · {load} · Entwurf"))
    }
}
