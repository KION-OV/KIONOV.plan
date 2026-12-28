//! An die Wandoberfläche gebundene Elektro- und Sanitäranschlüsse.
//! Die Station wird vom ursprünglichen Anfang der Wand aus gemessen.
use super::*;
use crate::kern::Item;
mod spuele;
mod modul;
mod kuehlschrank;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mount {
    pub(super) id: u32,
    pub(super) key: String,
    station: f64,
    axis: Pt,
    left: bool,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(super) sink: Option<String>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(super) appliance: Option<String>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(super) fridge: Option<String>,
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn normal(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}

impl Mount {
    pub(super) fn supported(n: &Node) -> bool {
        matches!((n.s, n.role), (Power, Socket | Switch | Elbow) | (Water | Drain, Tap | Elbow))
    }
    /// SAN-01: Küchenmöbel, an dessen Spüle dieser Anschluss gebunden ist.
    pub(super) fn spuelenkennung(&self) -> Option<&str> {
        self.sink.as_deref()
    }
    pub(super) fn valid(&self, n: &Node) -> bool {
        self.id > 0
            && !self.key.is_empty()
            && self.key.len() <= 128
            && n.anchor.is_none()
            && Self::supported(n)
            && self.sink.as_ref().is_none_or(|key| n.role==Tap && !key.is_empty() && key.len()<=128)
            && self.appliance.as_ref().is_none_or(|key| n.role==Socket && !key.is_empty() && key.len()<=128)
            && self.fridge.as_ref().is_none_or(|key| n.role==Socket && self.appliance.is_none() && !key.is_empty() && key.len()<=128)
            && (0.0..=300000.).contains(&self.station)
            && (dot(self.axis, self.axis) - 1.).abs() < 1e-8
    }

    pub(super) fn nearest(n: &Node, d: &Doc, b: &Book) -> Result<Self, String> {
        let plan = floor(d, b, n.ix).ok_or("Geschoss fehlt.")?;
        let mut candidates = Vec::new();
        for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
            let len = w.a.dist(w.b);
            if len < 0.001 {
                continue;
            }
            let axis = (w.b - w.a) * (1. / len);
            let station = dot(n.p - w.a, axis);
            let side = dot(n.p - w.a, normal(axis));
            let gap = (side.abs() - w.thick * 0.5).abs();
            if (0.0..=len).contains(&station) && gap <= 0.15 && side.abs() > 0.001 {
                candidates.push((
                    gap,
                    Self {
                        id: w.id,
                        key: b.identity.key(&format!("item/{}", w.id)),
                        station,
                        axis,
                        left: side > 0.,
                        sink: None,
                        appliance: None,
                        fridge: None,
                    },
                ));
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some((dist, m)) = candidates.first() else {
            return Err("Punkt bis 15 cm an eine eindeutige Wandseite setzen.".into());
        };
        if candidates.get(1).is_some_and(|(v, _)| v - dist < 0.001) {
            return Err("Mehrere Wandseiten gleich nah. Anschluss verschieben.".into());
        }
        m.position(n, d, b)?;
        Ok(m.clone())
    }

    pub(super) fn position(&self, n: &Node, d: &Doc, b: &Book) -> Result<Pt, String> {
        let err = || {
            format!(
                "{} · Wand {} prüfen oder Bindung im Leitungsnetz lösen.",
                n.name, self.id
            )
        };
        if !self.valid(n)
            || !n.level_ok(b)
            || b.identity.key(&format!("item/{}", self.id)) != self.key
        {
            return Err(err());
        }
        let plan = floor(d, b, n.ix).ok_or_else(err)?;
        let w = find(plan, self.id)
            .filter(|w| w.kind == Kind::Wall)
            .ok_or_else(err)?;
        let len = w.a.dist(w.b);
        if len < 0.001 || self.station > len || n.z < 0. || n.z > w.height {
            return Err(err());
        }
        let mut axis = (w.b - w.a) * (1. / len);
        let same = dot(axis, self.axis);
        if same.abs() < 1e-6 {
            return Err(err());
        }
        let origin = if same < 0. {
            axis = axis * (-1.);
            w.b
        } else {
            w.a
        };
        let at = origin + axis * self.station;
        // Auch bei unbekannter Brüstung wird der gesamte Öffnungsbereich freigehalten.
        let spans = |o: &Item| {
            let s = dot(o.a - at, axis);
            let t = dot(o.b - at, axis);
            s.min(t) <= 0. && s.max(t) >= 0.
        };
        if let Some(o) = plan
            .items
            .iter()
            .find(|o| {
                if o.host != self.id || !o.kind.is_opening() || !spans(o) {
                    return false;
                }
                // Bei Sanitärpunkten unter dem Fenster zählt die Höhe.
                // Die Strecke zwischen Bogen und Auslass prüft check_run.
                !(matches!(n.s, Water | Drain) && o.kind == Kind::Window
                    && o.sill > 0. && o.height > 0. && n.z < o.sill)
            })
        {
            return Err(format!(
                "{} liegt in Öffnung {} von Wand {}.",
                n.name, o.id, w.id
            ));
        }
        let offset = if self.left { 0.5 } else { -0.5 };
        Ok(at + normal(axis) * (offset * w.thick))
    }
}

/// Prüft alle Punkte vor dem Schreiben ins Netz. Die Achse der Leitung
/// wird im lokalen Koordinatensystem der Wand gegen die Öffnung geschnitten.
pub(super) fn check_run(link: &Link, ends: [(&Node, Pt); 2], d: &Doc, b: &Book) -> Result<(), String> {
    let id=link.id;
    let [(a, p), (t, q)] = ends;
    let Some(m) = a.wall.as_ref().or(t.wall.as_ref()) else {
        return Ok(());
    };
    let plan = floor(d, b, if a.wall.is_some() { a.ix } else { t.ix }).ok_or("Geschoss fehlt.")?;
    let w = find(plan, m.id).ok_or("Wand fehlt.")?;
    let axis = (w.b - w.a) * (1. / w.a.dist(w.b));
    if a.wall
        .as_ref()
        .zip(t.wall.as_ref())
        .is_none_or(|(u, v)| u.id != v.id)
    {
        // Ein bisher rechtwinkliger Zulauf darf nicht den
        // festen Gegenpunkt überholen. Freie Schrägstrecken bleiben frei.
        let old = t.p - a.p;
        if old.dist(Pt::new(0., 0.)) > 1e-6 && dot(old, axis).abs() < 1e-6 && dot(old, q - p) <= 0.
        {
            return Err(format!(
                "Leitung {id} · Wand {} würde den Gegenpunkt überholen. Zulauf verlegen.",
                m.id
            ));
        }
        return Ok(());
    }
    if dot(p - w.a, normal(axis)) * dot(q - w.a, normal(axis)) < 0. {
        return Err(format!(
            "Leitung {id} wechselt die Seite von Wand {}. Durchgang prüfen.",
            m.id
        ));
    }
    let station = |x: Pt| dot(x - w.a, axis);
    for o in plan
        .items
        .iter()
        .filter(|o| o.host == w.id && o.kind.is_opening())
    {
        if matches!(a.s,Water|Drain) {
            if rohr::overlaps_opening([station(p),a.z],[station(q),t.z],
                [[station(o.a),o.sill],[station(o.b),o.sill+o.height]],link.size) {
                return Err(format!("{} · Rohrhülle #{id} trifft Öffnung {} in Wand {}.",a.s.title(),o.id,w.id));
            }
            continue;
        }
        let (mut lo, mut hi) = (0_f64, 1_f64);
        for (start, end, x, y) in [
            (station(p), station(q), station(o.a), station(o.b)),
            (a.z, t.z, o.sill, o.sill + o.height),
        ] {
            let delta = end - start;
            if delta.abs() < 1e-9 {
                if start < x.min(y) || start > x.max(y) {
                    hi = -1.;
                }
            } else {
                let (u, v) = ((x - start) / delta, (y - start) / delta);
                lo = lo.max(u.min(v));
                hi = hi.min(u.max(v));
            }
        }
        if lo <= hi {
            return Err(format!(
                "Leitung {id} trifft Öffnung {} in Wand {}. Bogen versetzen.",
                o.id, w.id
            ));
        }
    }
    Ok(())
}

pub(super) fn controls(ui: &mut Ui, n: &mut Node, d: &Doc, b: &Book) {
    if !Mount::supported(n) {
        return;
    }
    if let Some(m) = &n.wall {
        if m.sink.is_some() || m.appliance.is_some() || m.fridge.is_some(){
            if ui.button("Möbelbezug lösen").on_hover_text("Wandbindung beibehalten").clicked(){
                if let Some(binding)=n.wall.as_mut(){
                    binding.sink=None;
                    binding.appliance=None;
                    binding.fridge=None;
                }
                return;
            }
        }
        ui.label(txt(format!(
            "Wand {} · {:.0} mm ab Bezugspunkt",
            m.id,
            m.station * 1000.
        )));
        if ui.button("Wandbindung lösen").clicked() {
            n.wall = None;
        }
    } else {
        match Mount::nearest(n, d, b) {
            Ok(m) => {
                if ui
                    .button(format!("An Wand {} binden", m.id))
                    .on_hover_text("Auf die Wandoberfläche setzen und bei Änderungen mitführen")
                    .clicked()
                {
                    if let Ok(p) = m.position(n, d, b) {
                        n.p = p;
                        n.wall = Some(m);
                    }
                }
            }
            Err(reason) => {
                ui.add_enabled(false, Button::new("An Wand binden"))
                    .on_disabled_hover_text(reason);
            }
        }
    }
}

pub(crate) fn sample_wall_socket(p: &mut Plan, id: u32, bends: bool) -> Result<(), String> {
    let w = find(&p.doc, id).ok_or("Wand fehlt")?;
    let ix = p.book.index();
    let point = (w.a + w.b) * 0.5 + Pt::new(w.thick * 0.5, 0.);
    let mut g = p.book.network.clone();
    let start = point + Pt::new(0., if bends { 0.65 } else { 0. });
    let mut last = g.add(
        Power,
        1,
        Source,
        ix,
        &p.book,
        start + Pt::new(1.6, 0.),
        if bends { 1.15 } else { 0.35 },
    );
    let mut mounted = Vec::new();
    if bends {
        for at in [start, point] {
            let bend = g.add(Power, 1, Elbow, ix, &p.book, at, 1.15);
            g.connect(last, bend, &p.book)?;
            mounted.push(bend);
            last = bend;
        }
    }
    let t = g.add(Power, 1, Socket, ix, &p.book, point, 0.35);
    g.connect(last, t, &p.book)?;
    mounted.push(t);
    for key in mounted {
        let n = g.points.get_mut(&key).unwrap();
        let m = Mount::nearest(n, &p.doc, &p.book)?;
        if m.id != id {
            return Err("Küchenwand nicht eindeutig.".into());
        }
        n.wall = Some(m);
    }
    let mut book = p.book.clone();
    book.network = g;
    p.try_commit_all(p.doc.clone(), book, false)
}

impl Plan {
    pub(crate) fn show_socket_case(&mut self) -> Result<(), String> {
        self.kitchen_wall_case()?;
        self.open_network();
        let socket = self
            .book
            .network
            .points
            .values()
            .find(|n| n.role == Socket && n.wall.is_some())
            .ok_or("Steckdose fehlt.")?;
        self.network.select(socket.id);
        Ok(())
    }
}

impl Network {
    pub(crate) fn has_wall_mount(&self,id:u32)->bool{
        self.points.values().any(|p|p.wall.as_ref().is_some_and(|m|m.id==id))
    }
    pub(crate) fn section_service(&self,id:u32)->Option<&'static str>{
        self.points.get(&id).map(|p|p.s.title())
    }

    pub(crate) fn sections_on_wall(&self,id:u32,ix:usize)->Vec<(u32,String)>{
        self.points.values().filter(|n|n.ix==ix && matches!(n.role,Tap|Socket)
            && n.wall.as_ref().is_some_and(|m|m.id==id))
            .map(|n|(n.id,format!("{} #{}",if n.wall.as_ref().is_some_and(|m|m.fridge.is_some()){"Kühlschrank"}else{n.s.title()},n.id))).collect()
    }

    pub(crate) fn section_point(&self,id:u32,wall:u32,d:&Doc,b:&Book)->Option<Pt>{
        let n=self.points.get(&id)?;
        let m=n.wall.as_ref()?;
        if m.id!=wall || !matches!(n.role,Tap|Socket){return None;}
        m.position(n,d,b).ok()
    }

    pub(crate) fn wall_sockets(&self, wall: u32, ix: usize) -> impl Iterator<Item=(u32, Pt, f64)> + '_ {
        self.points.values().filter(move |n| n.ix == ix && n.role == Socket &&
            n.wall.as_ref().is_some_and(|m| m.id == wall && m.fridge.is_none())).map(|n| (n.id,n.p,n.z))
    }

    pub(crate) fn moved_runs(&self, before: &Self, b: &Book) -> String {
        let ids = self
            .points
            .values()
            .filter_map(|n| {
                let id = n.wall.as_ref()?.id;
                (before.points.get(&n.id)?.p.dist(n.p) > 1e-6).then_some(id)
            })
            .collect::<BTreeSet<_>>();
        if ids.len() == 1 {
            self.wall_report(before, b, *ids.first().unwrap(), false)
        } else {
            String::new()
        }
    }
    pub(crate) fn wall_report(&self, before: &Self, b: &Book, id: u32, it: bool) -> String {
        let mut report = String::new();
        let mut totals = [0., 0.];
        let mut count = 0;
        for link in self.links.values() {
            let Some(old) = before.links.get(&link.id) else {
                continue;
            };
            if ![link.a, link.b].into_iter().any(|key| {
                self.points
                    .get(&key)
                    .is_some_and(|n| n.wall.as_ref().is_some_and(|m| m.id == id))
            }) {
                continue;
            }
            let label = if it { "Linea" } else { "Leitung" };
            let lengths = [before.length(old, b), self.length(link, b)];
            if self.points[&link.a].s != Power {
                self.pipe_report(link, lengths, b, it, &mut report);
                continue;
            }
            count += 1;
            totals[0] += lengths[0];
            totals[1] += lengths[1];
            if (lengths[0] - lengths[1]).abs() < 1e-6 {
                continue;
            }
            let _ = write!(
                report,
                " · {label} #{} {:.2} → {:.2} m",
                link.id, lengths[0], lengths[1]
            );
        }
        if count > 1 {
            let label = if it {
                "Elettrico · Tratti interessati"
            } else {
                "Elektro · Betroffene Strecken"
            };
            let _ = write!(
                report,
                " · {label} ({count}) {:.2} → {:.2} m",
                totals[0], totals[1]
            );
        }
        report.replace('.', ",")
    }
}

#[cfg(test)]
mod tests;
