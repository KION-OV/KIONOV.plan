use super::*;
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Select,
    #[default]
    Line,
    Arc,
    Cubic,
    Circle,
}
impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Select => "Auswahl",
            Self::Line => "Linie",
            Self::Arc => "Bogen",
            Self::Cubic => "Spline",
            Self::Circle => "Kreis",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handle {
    Start,
    End,
    Via,
    First,
    Last,
}
impl Handle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "Anfang",
            Self::End => "Ende",
            Self::Via => "Bogenpunkt",
            Self::First => "Griff 1",
            Self::Last => "Griff 2",
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Sketch {
    pub geom: Option<Profile>,
    pub ring: usize,
    pub selected: Option<Index>,
    pub pending: Vec<Point>,
    pub tool: Tool,
}
pub(super) fn edge_name(q: Edge) -> &'static str {
    match q {
        Edge::Line { .. } => "Linie",
        Edge::Arc { .. } => "Bogen",
        Edge::Cubic { .. } => "Spline",
    }
}
impl Sketch {
    pub fn existing(g: Profile) -> Self {
        Self {
            geom: Some(g),
            ring: 0,
            selected: Some(Index::new(0, 0)),
            pending: vec![],
            tool: Tool::Select,
        }
    }
    pub fn current(&self) -> Option<&Path> {
        self.geom.as_ref()?.get(self.ring)
    }
    pub fn hint(&self) -> &'static str {
        match (self.tool, self.current(), self.pending.len()) {
            (Tool::Select, _, _) => "Kante wählen oder Griff verschieben",
            (Tool::Circle, _, 0) => "Kreismittelpunkt setzen",
            (Tool::Circle, _, _) => "Punkt auf dem Kreis setzen",
            (_, None, _) => "Anfang setzen",
            (_, Some(r), _) if r.closed() => "Rand geschlossen. Kante wählen oder Öffnung ergänzen",
            (Tool::Line, _, _) => "Nächsten Eckpunkt setzen",
            (Tool::Arc, _, 0) => "Punkt auf dem Kreisbogen setzen",
            (Tool::Arc, _, _) => "Ende des Bogens setzen",
            (Tool::Cubic, _, 0) => "Ersten Splinegriff setzen",
            (Tool::Cubic, _, 1) => "Zweiten Splinegriff setzen",
            (Tool::Cubic, _, _) => "Ende des Splines setzen",
        }
    }
    pub fn choose(&mut self, tool: Tool) -> R<()> {
        if tool != Tool::Select && self.current().is_some_and(Path::closed) {
            return Err("Rand bereits geschlossen. Eine Öffnung beginnen oder einen bestehenden Rand bearbeiten.".into());
        }
        if tool == Tool::Circle && self.current().is_some() {
            return Err(
                "Ein Kreis braucht einen neuen Rand. Erst die begonnene Kante abschließen.".into(),
            );
        }
        self.tool = tool;
        self.pending.clear();
        Ok(())
    }
    pub fn select(&mut self, index: Option<Index>) {
        self.tool = Tool::Select;
        self.pending.clear();
        self.selected = index;
        if let Some(ix) = index {
            self.ring = ix.ring
        }
    }
    pub fn add_hole(&mut self) -> R<()> {
        let g = self.geom.as_ref().ok_or("Erst die Außenkontur zeichnen.")?;
        if self.ring > g.holes.len() || !self.pending.is_empty() {
            return Err("Erst die begonnene Kontur abschließen.".into());
        }
        g.measure().map_err(cause)?;
        if g.holes.len() + 1 >= geometriekern::MAX_RINGS {
            return Err("Zu viele Öffnungen in einem Profil.".into());
        }
        self.ring = g.holes.len() + 1;
        self.tool = Tool::Line;
        self.selected = None;
        Ok(())
    }
    fn put_path(&mut self, path: Path) -> R<()> {
        if self.ring == 0 && self.geom.is_none() {
            self.geom = Some(Profile::new(path))
        } else if let Some(g) = self
            .geom
            .as_mut()
            .filter(|v| self.ring == v.holes.len() + 1)
        {
            g.holes.push(path)
        } else {
            return Err("Kontur bereits begonnen.".into());
        }
        Ok(())
    }
    pub fn append(&mut self, q: Point) -> R<()> {
        if !q.valid() {
            return Err("Punkt liegt außerhalb des Zeichenbereichs.".into());
        }
        if self.tool == Tool::Select {
            return Err("Zuerst ein Zeichenwerkzeug wählen.".into());
        }
        if self.tool == Tool::Circle {
            let Some(&center) = self.pending.first() else {
                self.pending.push(q);
                return Ok(());
            };
            let radius = q.dist(center);
            let d = q - center;
            let mut ring = Path::circle(center, radius).map_err(cause)?;
            ring.start = q;
            ring.edges = vec![
                Edge::arc(center + d.normal(), center - d),
                Edge::arc(center - d.normal(), q),
            ];
            ring.trace().map_err(cause)?;
            self.put_path(ring)?;
            self.select(Some(Index::new(self.ring, 0)));
            return Ok(());
        }
        if self.current().is_none() {
            self.put_path(Path::new(q))?;
            return Ok(());
        }
        if self.current().is_some_and(Path::closed) {
            return Err("Rand bereits geschlossen.".into());
        }
        let need = match self.tool {
            Tool::Arc => 1,
            Tool::Cubic => 2,
            _ => 0,
        };
        if self.pending.len() < need {
            if self.pending.is_empty() && self.current().unwrap().end().dist(q) < geometriekern::GAP
            {
                return Err("Zweiten Punkt weiter entfernt setzen.".into());
            }
            self.pending.push(q);
            return Ok(());
        }
        let edge = match self.tool {
            Tool::Arc => Edge::arc(self.pending[0], q),
            Tool::Cubic => Edge::cubic(self.pending[0], self.pending[1], q),
            _ => Edge::line(q),
        };
        let path = self.geom.as_mut().unwrap().get_mut(self.ring).unwrap();
        if path.edges.len() >= geometriekern::MAX_EDGES {
            return Err("Zu viele Kanten.".into());
        }
        Curve::new(path.end(), edge).map_err(cause)?;
        self.selected = Some(Index::new(self.ring, path.edges.len()));
        path.edges.push(edge);
        self.pending.clear();
        if path.closed() {
            self.tool = Tool::Select
        }
        Ok(())
    }
    pub fn close(&mut self) -> R<()> {
        let r = self.current().ok_or("Startpunkt fehlt.")?;
        if r.closed() {
            return Err("Die Kontur ist bereits geschlossen.".into());
        }
        let first = r.start;
        if self.pending.is_empty() {
            if r.edges.len() == 1 && matches!(r.edges[0], Edge::Line { .. }) {
                return Err("Mindestens eine weitere Kante zeichnen.".into());
            }
            self.tool = Tool::Line;
        }
        if (self.tool == Tool::Cubic && self.pending.len() != 2)
            || (self.tool == Tool::Arc && self.pending.len() != 1)
        {
            return Err("Zuerst die fehlenden Griffe setzen.".into());
        }
        self.append(first)
    }
    pub fn remove_hole(&mut self) -> R<()> {
        let g = self.geom.as_mut().ok_or("Kontur fehlt.")?;
        if self.ring == 0 {
            return Err("Zuerst die innere Kontur auswählen.".into());
        }
        if self.ring <= g.holes.len() {
            g.holes.remove(self.ring - 1);
        }
        self.select(Some(Index::new(0, 0)));
        Ok(())
    }
    pub fn reopen(&mut self) -> R<()> {
        let r = self
            .geom
            .as_mut()
            .and_then(|g| g.get_mut(self.ring))
            .ok_or("Kein Rand ausgewählt.")?;
        if !r.closed() {
            return Err("Die Kontur ist bereits offen.".into());
        }
        r.edges.pop();
        self.tool = Tool::Line;
        self.pending.clear();
        self.selected = r
            .edges
            .len()
            .checked_sub(1)
            .map(|k| Index::new(self.ring, k));
        Ok(())
    }
    pub fn handles(&self, ix: Index) -> Vec<(Handle, Point)> {
        let Some(r) = self.geom.as_ref().and_then(|g| g.get(ix.ring)) else {
            return vec![];
        };
        let Some(&edge) = r.edges.get(ix.edge) else {
            return vec![];
        };
        let mut v = vec![(Handle::Start, r.begin(ix.edge))];
        match edge {
            Edge::Line { .. } => {}
            Edge::Arc { through, .. } => v.push((Handle::Via, through)),
            Edge::Cubic { first, last, .. } => {
                v.extend([(Handle::First, first), (Handle::Last, last)])
            }
        }
        v.push((Handle::End, edge.end()));
        v
    }
    pub fn reposition(&mut self, ix: Index, h: Handle, q: Point) -> R<()> {
        let r = self
            .geom
            .as_mut()
            .and_then(|g| g.get_mut(ix.ring))
            .ok_or("Keine Kante gewählt.")?;
        if ix.edge >= r.edges.len() || !q.valid() {
            return Err("Punkt ungültig.".into());
        }
        let closed = r.closed();
        let k = ix.edge;
        match (h, &mut r.edges[k]) {
            (Handle::Via, Edge::Arc { through, .. }) => *through = q,
            (Handle::First, Edge::Cubic { first, .. }) => *first = q,
            (Handle::Last, Edge::Cubic { last, .. }) => *last = q,
            (Handle::Start, _) | (Handle::End, _) => {
                let j = if h == Handle::End { k + 1 } else { k };
                let n = r.edges.len();
                let old = if j == 0 {
                    r.start
                } else {
                    r.edges[j - 1].end()
                };
                let delta = q - old;
                if j == 0 || j == n && closed {
                    r.start = q
                }
                if j > 0 || closed {
                    let i = if j == 0 { n - 1 } else { j - 1 };
                    *r.edges[i].end_mut() = q;
                    if let Edge::Cubic { last, .. } = &mut r.edges[i] {
                        *last = *last + delta
                    }
                }
                if j < n || closed {
                    let i = if j == n { 0 } else { j };
                    if let Edge::Cubic { first, .. } = &mut r.edges[i] {
                        *first = *first + delta
                    }
                }
            }
            _ => return Err("Griff passt nicht zur Kante.".into()),
        }
        Ok(())
    }
    pub fn split(&mut self) -> R<()> {
        let i = self.selected.ok_or("Kante wählen.")?;
        let r = self
            .geom
            .as_mut()
            .and_then(|g| g.get_mut(i.ring))
            .ok_or("Kontur fehlt.")?;
        r.split(i.edge, 0.5).map_err(cause)
    }
    pub fn result(&self) -> Result<Measure, Issue> {
        if !self.pending.is_empty() || self.ring > 0 && self.current().is_none() {
            return Err(Issue {
                at: Some(Index::new(self.ring, 0)),
                why: Problem::Open,
                other: None,
            });
        }
        let g = self
            .geom
            .as_ref()
            .ok_or_else(|| Issue::new(Problem::Empty))?;
        inspect(g)
    }
}
