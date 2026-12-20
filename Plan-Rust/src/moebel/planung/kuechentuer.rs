//! Ein gemeinsamer Entwurf für Tür, Zeile, Kühlschrank und Anschlüsse.
use super::*;
use crate::{
    kern::{Item, Op},
    netze::Crossings,
    schichten,
};

impl Plan {
    fn kitchen_fridge(&self) -> Result<(usize, Vec<Pt>), String> {
        let b = &self.book;
        let ix = b.index();
        let rooms = spaces(&self.doc, b);
        let active = self.section_wall().map(|w| w.id);
        let key = active.and_then(|id| b.network.appliance_for(id, ix));
        let mut candidates = Vec::new();
        for room in rooms {
            let belongs = |f: &Piece| f.ix(b) == Some(ix) && room.contains(f.centre);
            if !b
                .volumes
                .furniture
                .iter()
                .any(|f| belongs(f) && f.family == Kitchen && key.is_none_or(|k| k == f.id))
            {
                continue;
            }
            for (j, f) in b
                .volumes
                .furniture
                .iter()
                .enumerate()
                .filter(|(_, f)| belongs(f) && f.family == Fridge)
            {
                if key.is_none()
                    && active.is_some()
                    && b.network.fridge_point(&f.id, ix)?.map(|(_, wall)| wall) != active
                {
                    continue;
                }
                candidates.push((j, room.room.punkte.clone()))
            }
        }
        if candidates.len() != 1 {
            return Err("Küchenwand mit genau einem Kühlschrank im Raum wählen.".into());
        }
        Ok(candidates.remove(0))
    }

    pub(crate) fn fridge_command(&mut self, cut: bool) -> Result<String, String> {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.group_active()
            || self.anchor.is_some()
            || self.section.panes.placing()
        {
            return Err("Zeichenschritt zuerst beenden.".into());
        }
        let (j, ring) = self.kitchen_fridge()?;
        let b = &self.book;
        let f = &b.volumes.furniture[j];
        if cut {
            let (socket, id) = b
                .network
                .fridge_point(&f.id, b.index())?
                .ok_or("Zuerst Kühlschrank anschließen.")?;
            let wall = self
                .doc
                .items
                .iter()
                .find(|i| i.id == id && i.kind == Kind::Wall)
                .ok_or("Rückwand fehlt.")?
                .clone();
            self.section_through(&wall, Some(socket));
            if !matches!(self.book.section_links.get(""),Some(crate::querschnitt::Link::Anschluss{id:w,point,..}) if *w==id && *point==socket)
            {
                return Err("Geräteschnitt konnte nicht gesetzt werden.".into());
            }
            return Ok(format!("Schnitt A–A · Kühlschrank #{socket} · Wand #{id}"));
        }
        let mut next = b.clone();
        let msg = next.network.fridge_supply(&self.doc, b, f, &ring)?;
        if b.network != next.network {
            self.try_commit_all(self.doc.clone(), next, false)?;
        }
        Ok(msg.trim_start_matches(" · ").into())
    }

    pub(crate) fn kitchen_door(&mut self, width: u16) -> Result<String, String> {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.group_active()
            || self.anchor.is_some()
            || self.section.panes.placing()
            || self.furnishing.freeze
        {
            return Err("Zeichenschritt abschließen und Mitführen aktivieren.".into());
        }
        let wall = self.section_wall().ok_or("Küchenwand auswählen.")?.clone();
        let id = wall.id;
        let ix = self.book.index();
        if self
            .doc
            .items
            .iter()
            .any(|o| o.host == id && o.kind == Kind::Door)
        {
            return Err("Die Wand hat bereits eine Tür.".into());
        }
        if !self.book.walls.get(&id).is_some_and(|s| s.partition())
            || self.book.types.typed_wall(id).is_some()
        {
            return Err("Freie mehrschichtige Innenwand auswählen.".into());
        }
        let key = self
            .book
            .network
            .appliance_for(id, ix)
            .ok_or("Gebundene Gerätenische fehlt.")?;
        let items = &self.book.volumes.furniture;
        let k = items
            .iter()
            .position(|f| f.id == key && f.ix(&self.book) == Some(ix))
            .ok_or("Zeile fehlt.")?;
        let original = items[k].clone();
        if !original.automatic {
            return Err("Küchenzeile ist fixiert.".into());
        }
        let u = original.axis();
        let n = normal(u);
        let (sink, _, _, _, _) = original.sink_zone().ok_or("Spülenschrank fehlt.")?;
        let edge = if dot(wall.a - wall.b, u) < 0. {
            wall.a
        } else {
            wall.b
        };
        let span = f64::from(width) / 1000.;
        let mut reason = "Keine freie Türposition am Spülenende.".to_string();
        // Die Außenwand kann über 40 cm stark sein. Das Auflager beginnt erst
        // hinter ihrem tatsächlichen Anschnitt, nicht an der Achse.
        for setback in [
            0.17, 0.20, 0.23, 0.27, 0.30, 0.33, 0.35, 0.37, 0.40, 0.43, 0.46, 0.50,
        ] {
            let at = edge + u * (setback + span * 0.5);
            let Ok(mut door) = crate::kern::opening(&self.doc, id, at, Kind::Door, span) else {
                continue;
            };
            door.height = 2.10;
            if door.a.dist(edge) > door.b.dist(edge) {
                std::mem::swap(&mut door.a, &mut door.b);
            }
            // Band am Wandende, Flügel zuerst zum Nachbarraum.
            for inside in [false, true] {
                door.back_swing = false;
                door.back_swing = (dot(door.leaf() - door.a, n) > 0.) != inside;
                let candidate = self.door_layout(
                    &wall,
                    door.clone(),
                    k,
                    &original,
                    sink,
                    edge,
                    setback + span,
                );
                match candidate {
                    Err(e) => reason = e,
                    Ok((d, b, msg)) => {
                        let report = self.commit_floor_drawing(d, b, ix, Some((id, false)))?;
                        return Ok(format!("{msg} · Tür {width} × 2100 mm · Sturz 200 mm, Auflager je 150 mm, unbemessen. {report}"));
                    }
                }
            }
        }
        Err(format!("Küchentür · {reason} Keine Änderung."))
    }

    fn door_layout(
        &self,
        wall: &Item,
        door: Item,
        k: usize,
        original: &Piece,
        sink: Pt,
        edge: Pt,
        end: f64,
    ) -> Result<(Doc, Book, String), String> {
        let id = wall.id;
        let ix = self.book.index();
        let draft = crate::anschluss::apply(&self.doc, &[Op::Add { item: door }], self.linked)?;
        let d = self.checked_plan(draft)?;
        let added = d
            .items
            .iter()
            .find(|o| o.host == id && o.kind == Kind::Door)
            .ok_or("Tür fehlt.")?;
        let mut b = self.book.clone();
        b.sync(&d);
        b.walls
            .get_mut(&id)
            .ok_or("Wandaufbau fehlt.")?
            .set_door_lintel(added.id, Some([200, 150]));
        let openings = d
            .items
            .iter()
            .filter(|o| o.host == id && o.kind.is_opening())
            .collect::<Vec<_>>();
        let parts = schichten::stuerze(&d, &b, wall, &openings);
        let part = parts
            .iter()
            .find(|t| t.tuer == Some(added.id))
            .ok_or("Kein Platz für den Sturz.")?;
        if openings.iter().any(|o| {
            b.walls[&id].opening_lintel(o).is_some() && !parts.iter().any(|t| t.tuer == Some(o.id))
        }) {
            return Err("Benachbarter Sturz verliert sein Auflager.".into());
        }
        let rooms = spaces(&d, &b);
        let room = rooms
            .iter()
            .find(|r| r.contains(original.centre) && r.room.waende.contains(&id))
            .ok_or("Küchenraum fehlt.")?;
        let in_room = |f: &Piece| f.ix(&b) == Some(ix) && room.contains(f.centre);
        let fridges = b
            .volumes
            .furniture
            .iter()
            .enumerate()
            .filter(|(_, f)| in_room(f) && f.family == Fridge)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if fridges.len() > 1 {
            return Err("Kühlschrank nicht eindeutig.".into());
        }
        let u = original.axis();
        let shift =
            (end + 0.115 - (dot(original.centre - edge, u) - original.size[0] * 0.5)).max(0.);
        let grid = wege::Grid::new(room, &d, &b, 60)?;
        let mut problem = "Zeile, Nische oder Bewegungsfläche blockiert.".to_string();
        for mm in [0, 50, 100, 150, 200, 250, 300, 350, 400, 450] {
            let mut items = b.volumes.furniture.clone();
            let mut module = String::new();
            if mm > 0 {
                let Some(mut design) = original.shop.clone() else {
                    break;
                };
                let Ok(index) = design.shorten_drawer(mm) else {
                    continue;
                };
                (*design).install(&mut items[k])?;
                module = format!(" · M{index:02} um {mm} mm schmaler");
            }
            items[k].centre =
                original.centre + u * (shift - (original.size[0] - items[k].size[0]) * 0.5);
            let mut fridge_move = false;
            if let Some(&j) = fridges.first() {
                if !room.fits(&items[j], &d, &b, &items, true) {
                    if !items[j].automatic {
                        return Err("Kühlschrank ist fixiert.".into());
                    }
                    let mut fridge = items[j].clone();
                    if !room.place(&mut fridge, &d, &b, &items) {
                        problem = "Kein freier Platz für den Kühlschrank.".into();
                        continue;
                    }
                    items[j] = fridge;
                    fridge_move = true;
                }
            }
            if let Err(e) = room.check(&items[k], &d, &b, &items, true) {
                problem = e.into();
                continue;
            }
            let placed = items
                .iter()
                .filter(|f| in_room(f))
                .cloned()
                .collect::<Vec<_>>();
            let paths = grid.trace(room, &placed);
            if !paths.blocked.is_empty() {
                problem = "Zugang zu Tür oder Möbelfront blockiert.".into();
                continue;
            }
            let step = items[k].sink_zone().ok_or("Spülenmodul fehlt.")?.0 - sink;
            let mut next = b.clone();
            next.volumes.furniture = items;
            let mut net = next.network.clone();
            net.shift_kitchen_ports(id, ix, &original.id, step)?;
            net.update(&d, &next)?;
            let supply = if let Some(&j) = fridges.first() {
                net.fridge_supply(&d, &next, &next.volumes.furniture[j], &room.room.punkte)?
            } else {
                String::new()
            };
            next.network = net;
            for (p, _) in next.network.sections_on_wall(id, ix) {
                if let Some(issue) = next.network.module_problem(p, &next) {
                    return Err(issue);
                }
            }
            for hits in [
                Crossings::scan(&next, wall, &[added]),
                Crossings::lintel(&next, wall, part),
            ] {
                if hits.count > 0 || hits.unresolved > 0 {
                    return Err("Leitung an Tür oder Sturz prüfen.".into());
                }
            }
            let msg=format!("Tür #{} · Zeile {:.0} → {:.0} mm{module} · Spüle und Steckdose {:.0} mm versetzt{} · {:.2} m² erreichbare Fläche bei 60 cm Wegbreite",
                added.id,original.size[0]*1000.,next.volumes.furniture[k].size[0]*1000.,step.dist(Pt::new(0.,0.))*1000.,
                if fridge_move{" · Kühlschrank umgestellt"}else{""},paths.area());
            return Ok((d, next, format!("{msg}{supply}")));
        }
        Err(problem)
    }
}
