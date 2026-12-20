//! Der Bezug gilt dem konkreten Möbel, unabhängig von seiner Position oder Bezeichnung.
use super::*;

#[derive(PartialEq)]
enum Deviation {
    MissingPiece,
    MissingBay,
    Rear(f64),
    Side(f64),
    Height(f64),
}

impl Network {
    pub(crate) fn appliance_for(&self,wall:Id,ix:usize)->Option<&str>{
        let mut keys=self.points.values().filter(|n|n.ix==ix && n.role==Socket)
            .filter_map(|n|n.wall.as_ref().filter(|m|m.id==wall)?.appliance.as_deref());
        let first=keys.next()?;
        keys.next().is_none().then_some(first)
    }
    pub(crate) fn link_appliance(&mut self, socket: Id, key: &str) -> Result<(), String> {
        if self.points.values().any(|n| {
            n.id != socket && n.wall.as_ref().and_then(|m| m.appliance.as_deref()) == Some(key)
        }) {
            return Err("Diese Zeile ist bereits einer anderen Steckdose zugeordnet. Möbelbezug im Leitungsnetz prüfen.".into());
        }
        let m = self
            .points
            .get_mut(&socket)
            .filter(|n| n.role == Socket)
            .and_then(|n| n.wall.as_mut())
            .ok_or("Wandgebundene Steckdose fehlt.")?;
        if m.fridge.is_some() || m.appliance.as_deref().is_some_and(|id| id != key) {
            return Err("Steckdose gehört zu einer anderen Küchenzeile.".into());
        }
        m.appliance = Some(key.to_owned());
        Ok(())
    }

    pub(crate) fn module_problem(&self, id: Id, b: &Book) -> Option<String> {
        self.module_deviation(id, b).map(|(_, text)| text)
    }

    fn module_deviation(&self, id: Id, b: &Book) -> Option<(Deviation, String)> {
        let n = self.points.get(&id)?;
        let m = n.wall.as_ref()?;
        let key = m.sink.as_ref().or(m.appliance.as_ref()).or(m.fridge.as_ref())?;
        let title = if m.fridge.is_some() {
            "Kühlschrank"
        } else if n.role == Socket {
            "Gerätenische"
        } else {
            "Spülenmodul"
        };
        let label = || format!("{} #{} · {title}", n.s.title(), n.id);
        let Some(f) = b
            .volumes
            .furniture
            .iter()
            .find(|f| &f.id == key && f.ix(b) == Some(n.ix))
        else {
            return Some((
                Deviation::MissingPiece,
                format!("{} · {} fehlt im Geschoss", label(),if m.fridge.is_some(){"Kühlschrank"}else{"Küchenzeile"}),
            ));
        };
        let zone=if m.fridge.is_some(){f.fridge_zone()}else{f.installation_zone(n.role==Socket)};
        let Some((at, u, half, low, high)) = zone else {
            return Some((
                Deviation::MissingBay,
                format!("{} fehlt oder ist mehrdeutig", label()),
            ));
        };
        let r = n.p - at;
        let gap = dot(r, normal(u)).abs();
        let outside = dot(r, u).abs() + 0.05 - half;
        let dz = (low - n.z).max(n.z - high);
        let fixed = if f.automatic { "" } else if m.fridge.is_some() {" · Gerät fixiert"} else { " · Zeile fixiert" };
        let (kind, reason, delta) = if gap >= 0.001 {
            (Deviation::Rear(gap), "Versatz zur Rückwand", gap)
        } else if outside > 1e-8 {
            (Deviation::Side(outside), "seitlich fehlen", outside)
        } else if dz > 1e-8 {
            (Deviation::Height(dz), "Höhe korrigieren um", dz)
        } else {
            return None;
        };
        Some((
            kind,
            format!("{} · {reason} {:.0} mm{fixed}", label(), delta * 1000.),
        ))
    }

    pub(crate) fn new_module_problems(&self, b: &Book, before: &Book, floor: usize) -> Vec<String> {
        self.points
            .values()
            .filter(|n| n.ix == floor && n.wall.is_some())
            .filter_map(|n| {
                let (kind, issue) = self.module_deviation(n.id, b)?;
                let previous = before.network.module_deviation(n.id, before);
                (previous.map(|(k, _)| k) != Some(kind)).then_some(issue)
            })
            .collect()
    }
}
