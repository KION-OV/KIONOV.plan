//! Eine vorhandene Zeile mit ihrer realen Gerätenische an der Wand positionieren.
use super::*;

impl Piece {
    pub(crate) fn fridge_zone(&self)->Option<(Pt,Pt,f64,f64,f64)>{
        if self.family!=Fridge{return None}
        let axis=self.axis();
        let rear=self.centre-normal(axis)*(self.size[1]*0.5+0.02);
        Some((rear,axis,self.size[0]*0.5,self.offset+0.05,self.offset+self.size[2]-0.05))
    }
    pub(crate) fn along_worktop(&self,point:Pt, half:f64)->bool {
        dot(point-self.centre,self.axis()).abs()+half<=self.size[0]*0.5+1e-8
    }
    pub(crate) fn sink_zone(&self) -> Option<(Pt, Pt, f64, f64, f64)> {
        self.installation_zone(false)
    }

    pub(crate) fn installation_zone(&self, appliance:bool) -> Option<(Pt, Pt, f64, f64, f64)> {
        if self.family != Kitchen {
            return None;
        }
        let shop=self.shop.as_ref()?;
        let (_,center,width,low,high)=if appliance{shop.appliance_gap()?}else{shop.sink_bay()?};
        let axis = self.axis();
        let at = self.centre + axis * (center - self.size[0] * 0.5)
            - normal(axis) * (self.size[1] * 0.5 + 0.02);
        Some((at, axis, width * 0.5, self.offset + low, self.offset + high))
    }
}

// Erst beide Stellbereiche einzeln eingrenzen, dann nur erreichbare Paare übernehmen.
pub(super) fn slide_pair(
    (old, book): (&Doc, &Book),
    (room, d, b): (&Space, &Doc, &Book),
    original: &Piece,
    items: &mut [Piece],
    (k, f): (usize, usize),
    allowed: impl Fn(&[Piece]) -> bool,
) -> bool {
    let u = original.axis();
    let n = normal(u);
    if dot(items[f].axis(), u) < 0.999999 {
        return false;
    }
    let Some((_, center, width, low, high)) =
        original.shop.as_ref().and_then(|s| s.appliance_gap())
    else {
        return false;
    };
    let sockets = old
        .items
        .iter()
        .filter(|w| {
            w.kind == Kind::Wall
                && dot(w.b - w.a, n).abs() < 1e-6
                && (dot(original.centre - w.a, n) - (original.size[1] + w.thick) * 0.5 - 0.02).abs()
                    < 0.001
        })
        .flat_map(|w| book.network.wall_sockets(w.id, book.index()))
        .collect::<Vec<_>>();
    let &[(_, at, z)] = sockets.as_slice() else {
        return false;
    };
    let offset = dot(at - original.centre, u) + original.size[0] * 0.5 - center;
    let limit = width * 0.5 - 0.05 + 1e-8;
    if offset.abs() > limit || !(low..=high).contains(&(z - original.offset)) {
        return false;
    }
    let candidates = |i: usize, skip: usize, max: i32| {
        let mut solo = items.to_vec();
        solo.remove(skip);
        let mut candidate = items[i].clone();
        (0..=max)
            .flat_map(|cm| [cm, -cm])
            .filter_map(|cm| {
                let shift = f64::from(cm) / 100.;
                if i == k
                    && ((offset - shift).abs() > limit
                        || !book.network.sink_fits(original, u * shift))
                {
                    return None;
                }
                candidate.centre = items[i].centre + u * shift;
                room.fits(&candidate, d, b, &solo, true)
                    .then_some(candidate.centre)
            })
            .collect::<Vec<_>>()
    };
    let mut fridges = candidates(f, k, 120);
    fridges.dedup();
    if fridges.is_empty() {
        return false;
    }
    let mut rows = candidates(k, f, 25);
    rows.dedup();
    let mut checks = 0;
    for row in rows {
        items[k].centre = row;
        for &fridge in &fridges {
            if dot(fridge - row, u).abs()
                < (items[k].size[0] + items[f].size[0]) * 0.5 + 0.01 - 1e-8
            {
                continue;
            }
            items[f].centre = fridge;
            if [k, f]
                .iter()
                .all(|&i| room.fits(&items[i], d, b, items, true))
            {
                if allowed(items) {
                    return true;
                }
                checks += 1;
                if checks >= 12 {
                    return false;
                }
            }
        }
    }
    false
}

impl Plan {
    pub(crate) fn align_kitchen(&mut self, wall: u32) -> Result<String, String> {
        if self.proposal.is_some() || self.group_active(){
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        if self.furnishing.freeze {
            return Err("Mitführen ist ausgeschaltet.".into());
        }
        let (d, b) = (&self.doc, &self.book);
        let ix = b.index();
        let w = d
            .items
            .iter()
            .find(|w| w.id == wall && w.kind == Kind::Wall)
            .ok_or("Küchenwand auswählen.")?;
        let sockets = b.network.wall_sockets(wall, ix).collect::<Vec<_>>();
        let &[(socket, at, z)] = sockets.as_slice() else {
            return Err("Genau eine gebundene Steckdose an dieser Wand erforderlich.".into());
        };
        let axis = (w.b - w.a) * (1. / w.a.dist(w.b));
        let u = if dot(normal(axis), at - w.a) > 0. {
            axis
        } else {
            axis * (-1.)
        };
        let n = normal(u);
        let mut items = b.volumes.furniture.clone();
        let rooms = spaces(d, b);
        let room = rooms
            .iter()
            .find(|r| r.contains(at + n * 0.05) && r.room.waende.contains(&wall))
            .ok_or("Kein geschlossener Raum auf der Steckdosenseite.")?;
        let occupants = items
            .iter()
            .enumerate()
            .filter(|(_, f)| f.ix(b) == Some(ix) && room.contains(f.centre))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let family = |kind| {
            occupants
                .iter()
                .copied()
                .filter(|&i| items[i].family == kind)
                .collect::<Vec<_>>()
        };
        let kitchens = family(Kitchen);
        let &[k] = kitchens.as_slice() else {
            return Err("Genau eine Küchenzeile im Raum erforderlich.".into());
        };
        let fridges = family(Fridge);
        let original = &b.volumes.furniture[k];
        if !original.automatic {
            return Err("Küchenzeile ist fixiert.".into());
        }
        let (bay, center, width, low, high) = original
            .shop
            .as_ref()
            .and_then(|s| s.appliance_gap())
            .ok_or("Eine eindeutige Gerätenische fehlt.")?;
        if !(low..=high).contains(&(z - original.offset)) {
            return Err("Steckdosenhöhe außerhalb der Gerätenische.".into());
        }
        let grid = wege::Grid::new(room, d, b, 60)?;
        let base = at + n * (original.size[1] / 2. + 0.02) + u * (original.size[0] / 2. - center);
        let mut reason = "Kein freier Stellplatz mit erreichbaren Fronten.";
        let mut checks = 0;
        for cm in 0..=25 {
            if f64::from(cm) * 0.01 + 0.05 > width * 0.5 {
                break;
            }
            for sign in [1., -1.] {
                if cm == 0 && sign < 0. {
                    continue;
                }
                items[k].centre = base + u * (sign * f64::from(cm) / 100.);
                items[k].angle = u.y.atan2(u.x);
                if !b.network.sink_fits(&items[k], Pt::new(0., 0.)) {
                    reason = "Spülenanschlüsse liegen außerhalb des Moduls.";
                    continue;
                }
                let mut relocated = false;
                if let &[i] = fridges.as_slice() {
                    items[i] = b.volumes.furniture[i].clone();
                    if !room.fits(&items[i], d, b, &items, true) {
                        if !items[i].automatic {
                            reason = "Fixierter Kühlschrank blockiert die Zeile.";
                            continue;
                        }
                        let mut fridge = items[i].clone();
                        if !room.place(&mut fridge, d, b, &items) {
                            reason = "Kein freier Stellplatz für den Kühlschrank.";
                            continue;
                        }
                        items[i] = fridge;
                        relocated = true;
                    }
                }
                if let Err(e) = room.check(&items[k], d, b, &items, true) {
                    reason = e;
                    continue;
                }
                let placed = occupants
                    .iter()
                    .map(|&i| items[i].clone())
                    .collect::<Vec<_>>();
                let paths = grid.trace(room, &placed);
                if !paths.blocked.is_empty() {
                    reason = "Zugang zu den Möbeln blockiert.";
                    checks += 1;
                    if checks >= 12 {
                        return Err(reason.into());
                    }
                    continue;
                }
                let report=format!("Wand #{wall} · M{bay:02} · Nische {:.0} mm · Steckdose #{socket} · Rückfuge 20 mm{} · Anschlüsse prüfen.",
                    width*1000.,if relocated {" · Kühlschrank umgestellt"}else{""});
                let mut next=b.clone();
                next.network.link_appliance(socket,&items[k].id)?;
                if next.network!=b.network || items!=b.volumes.furniture {
                    next.volumes.furniture=items;
                    self.try_commit_all(self.doc.clone(),next,false)?;
                }
                return Ok(report);
            }
        }
        Err(reason.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanghaus_zeile_auftrag_und_fixierung() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.room_design_case()?;
        p.furnish_floor(false)?;
        crate::netze::sample_wall_socket(&mut p, 9, true)?;
        let before = p.book.volumes.furniture.clone();
        let k = before.iter().position(|f| f.family == Kitchen).unwrap();
        p.align_kitchen(9)?;
        let aligned = p.book.volumes.furniture.clone();
        assert_ne!(before[k].centre, aligned[k].centre);
        p.history(false);
        assert_eq!(before, p.book.volumes.furniture);
        p.select(Some(9));
        assert!(p.furniture_command("Küche an diese Wand"));
        assert_eq!(aligned, p.book.volumes.furniture);
        p.history(false);
        p.book.volumes.furniture[k].automatic = false;
        let fixed = p.book.volumes.furniture.clone();
        assert!(p.align_kitchen(9).unwrap_err().contains("fixiert"));
        assert_eq!(fixed, p.book.volumes.furniture);
        Ok(())
    }
    #[test]
    fn hanghaus_zeile_an_steckdose() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.room_design_case()?;
        p.furnish_floor(false)?;
        crate::netze::sample_wall_socket(&mut p, 9, true)?;
        let report = p.align_kitchen(9)?;
        assert!(report.contains("M02 · Nische 600 mm"));
        let items = p.book.volumes.furniture.clone();
        assert!(
            p.execute(&[crate::kern::Op::Move {
                id: 9,
                dx: 0.4,
                dy: 0.
            }]),
            "{:?}",
            p.notice
        );
        println!("{:?}", p.notice);
        let k = items.iter().position(|f| f.family == Kitchen).unwrap();
        let line = &p.book.volumes.furniture[k];
        for (old, new) in items
            .iter()
            .zip(&p.book.volumes.furniture)
            .filter(|(old, _)| matches!(old.family, Kitchen | Fridge))
        {
            println!("{} {:?} → {:?}", old.name(), old.centre, new.centre);
            assert!((new.centre.x - old.centre.x - 0.4).abs() < 1e-6);
        }
        let (_, socket, _) = p
            .book
            .network
            .wall_sockets(9, p.book.index())
            .next()
            .unwrap();
        assert!((dot(socket - line.centre, line.axis()) + 0.45).abs() <= 0.250001);
        assert!((line.centre.x - socket.x - line.size[1] / 2. - 0.02).abs() < 1e-6);
        assert_eq!(items[k].shop, line.shop);
        p.history(false);
        assert_eq!(items, p.book.volumes.furniture);
        Ok(())
    }
}
