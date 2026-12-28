//! Alle Abmessungen in mm. Ursprung hinten links unten, Front bei +Y.
//! U und V beziehen sich auf das fertige, bekantete Einzelteil.
use super::*;
mod ausgabe;
mod blatt;
mod editor;
pub(crate) mod kueche;
mod lieferanten;
mod bibliothek;
mod schubkasten;
use schubkasten::Drawer;
#[cfg(test)]
mod tests;
mod zuschnitt;
pub(super) use editor::{Action, Studio};
/// Küchenzeile aus der Vorlage, Spüle links außen.
#[cfg(test)]
pub(super) fn kuechenzeile() -> Design {
    Design::line()
}
use lieferanten::*;
// V liegt bei den Rückwänden in Faserrichtung. Dieselben Koordinaten wie
// beim Übergang vom 3D-Modell zur Werkstatt auf ganze Millimeter runden.
pub(super) fn back_format(garnica: bool, bottom:f64, top:f64, depth:f64) -> Result<(i32,i32),String> {
    let ply=if garnica {Ply::GarnicaPoplar} else {Ply::WisaPremium};
    let [x,y]=ply.size().unwrap();
    let trim=zuschnitt::Stock::default().trim;
    let height=work_mm(top)-work_mm(bottom);
    if height>x-2*trim || top-bottom>f64::from(x-2*trim) {
        return Err(format!("Höhe {height} mm überschreitet das Nutzmaß von {} mm.",x-2*trim));
    }
    let gauge=work_mm(depth);
    if (depth-f64::from(gauge)).abs()>1e-7 {
        return Err("Rückwandstärke in ganzen Millimetern festlegen.".into());
    }
    ply.check(gauge)?;
    Ok((y-2*trim,gauge))
}
pub(super) fn work_mm(mm:f64)->i32 {
    bibliothek::mm((1000.*mm).round() as i32)
}
type R<T> = Result<T, String>;
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hole {
    u: i32,
    v: i32,
    diam: i32,
    depth: i32,
    reverse: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Board {
    #[serde(default,skip_serializing_if="Option::is_none")]
    origin: Option<bibliothek::Origin>,
    name: String,
    pos: [i32; 3],
    dims: [i32; 3],
    axis: usize,
    substrate: String,
    decor: usize,
    grain: bool,
    // Zehntelmillimeter an U-, U+, V-, V+.
    edge: [i32; 4],
    holes: Vec<Hole>,
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 120 && !s.chars().any(char::is_control)
}
impl Board {
    fn new(name: &str, pos: [i32; 3], dims: [i32; 3], axis: usize, decor: usize) -> Self {
        Self {
            origin:None,
            name: name.into(),
            pos,
            dims,
            axis,
            substrate: "Spanplatte".into(),
            decor,
            grain: false,
            edge: [0; 4],
            holes: vec![],
        }
    }
    fn uv(&self) -> [i32; 3] {
        let [x, y, z] = self.dims;
        match self.axis {
            0 => [y, z, x],
            1 => [x, z, y],
            _ => [x, y, z],
        }
    }
    fn blank(&self) -> [i32; 2] {
        let [u, v, _] = self.uv();
        [
            10 * u - self.edge[0] - self.edge[1],
            10 * v - self.edge[2] - self.edge[3],
        ]
    }
    fn check(&self) -> R<()> {
        if !label(&self.name)
            || self.origin.as_ref().is_some_and(|o| !o.valid())
            || !label(&self.substrate)
            || self.axis > 2
            || self.decor >= DECORS.len()
            || self.holes.len() > 128
            || self.edge.iter().any(|e| !(0..=50).contains(e))
            || self.dims.iter().any(|x| !(1..=12000).contains(x))
            || self.pos.iter().any(|x| !(0..=12000).contains(x))
            || self.blank().iter().any(|v| *v <= 0)
        {
            return Err("Teilname, Material, Maße und Kanten prüfen.".into());
        }
        let [u, v, t] = self.uv();
        Ply::named(&self.substrate).check(t)?;
        for (i, h) in self.holes.iter().enumerate() {
            if !(1..=u).contains(&h.u)
                || !(1..=v).contains(&h.v)
                || !(1..=t).contains(&h.depth)
                || !(1..=120).contains(&h.diam)
                || [h.u, u - h.u, h.v, v - h.v]
                    .into_iter()
                    .zip(self.edge)
                    .any(|(n, e)| 10 * n <= e + 5 * h.diam)
                || self.holes[..i].iter().any(|q| {
                    (q.reverse == h.reverse || q.depth + h.depth >= t)
                        && 4 * ((q.u - h.u).pow(2) + (q.v - h.v).pow(2)) <= (q.diam + h.diam).pow(2)
                })
            {
                return Err(format!(
                    "{} · Bohrung {} kollidiert oder reicht über den Rohling.",
                    self.name,
                    i + 1
                ));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Front {
    Open,
    Left,
    Right,
    Pair,
    Drawer,
    Sink,
    Hob,
    Gap,
    Purchase,
}
impl Front {
    const ALL: [Self; 9] = [
        Self::Open,
        Self::Left,
        Self::Right,
        Self::Pair,
        Self::Drawer,
        Self::Sink,
        Self::Hob,
        Self::Gap,
        Self::Purchase,
    ];
    fn title(self) -> &'static str {
        use Front::*;
        match self {
            Open => "Regal",
            Left => "Tür links",
            Right => "Tür rechts",
            Pair => "Doppeltür",
            Drawer => "Auszüge",
            Sink => "Spülenschrank",
            Hob => "Kochfeld",
            Gap => "Gerätenische",
            Purchase => "IKEA METOD",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wood: Option<Drawer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decor: Option<usize>,
    kind: Front,
    width: i32,
    count: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct System {
    bays: Vec<Bay>,
    height: i32,
    depth: i32,
    toe: i32,
    top: i32,
    thick: i32,
    back: i32,
    front: i32,
    gap: i32,
    band: i32,
    finish: [usize; 4],
    hinge: usize,
    slide: usize,
    // Frei gewählte Entwurfsmaße für Fachbodenträger. Keine Beschlagvorgaben.
    supports: bool,
    drilling: [i32; 4],
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Design {
    name: String,
    kitchen: bool,
    system: Option<System>,
    boards: Vec<Board>,
    orders: Vec<String>,
}
impl System {
    fn draw(&self) -> R<(Vec<Board>, Vec<String>)> {
        use Front::*;
        let Self {
            height: h,
            depth: d,
            toe: z,
            thick: t,
            back: b,
            front: f,
            top,
            gap: g,
            band: e,
            finish: [body, face, rear, cover],
            ..
        } = *self;
        if self.bays.is_empty()
            || self.bays.iter().all(|b| b.kind == Gap)
            || self.bays.len() > 16
            || !(150..=3000).contains(&h)
            || !(100..=1400).contains(&d)
            || !(0..=300).contains(&z)
            || !(0..=100).contains(&top)
            || !(8..=50).contains(&t)
            || !(3..=30).contains(&b)
            || !(8..=50).contains(&f)
            || !(1..=12).contains(&g)
            || !(0..=50).contains(&e)
            || self.finish.iter().any(|id| *id >= DECORS.len())
            || self.hinge > 1
            || self.slide > 2
            || self.drilling.iter().any(|v| !(1..=1000).contains(v))
        {
            return Err("Korpusmaße, Materialien und Beschläge prüfen.".into());
        }
        let mut list = vec![];
        let mut orders = vec![];
        let mut x = 0;
        for (i, bay) in self.bays.iter().enumerate() {
            let Bay {
                kind,
                width: w,
                count: n,
                decor,
                wood,
            } = *bay;
            if wood.is_some() && (kind != Drawer || n < 1) {
                return Err("Holzschubkästen brauchen ein Auszugsmodul ohne Gerät.".into());
            }
            if decor.is_some_and(|id| id >= DECORS.len() || matches!(kind, Open | Gap | Purchase)) {
                return Err("Frontdekor und Modultyp prüfen.".into());
            }
            if !(120..=2400).contains(&w) || !(0..=12).contains(&n) || x + w > 12000 {
                return Err("Modulmaße oder Anzahl prüfen.".into());
            }
            let group = format!("M{:02}", i + 1);
            let first = list.len();
            let mut add = |name: &str, pos: [i32; 3], dims, axis, finish, edge| {
                let mut board = Board::new(
                    &format!("{group} {name}"),
                    [x + pos[0], pos[1], z + pos[2]],
                    dims,
                    axis,
                    finish,
                );
                board.edge = edge;
                list.push(board);
            };
            let l = d - b - f;
            let inside = w - 2 * t;
            if kind == Purchase {
                let code = metod(w).ok_or("METOD · Breite aus der Artikelliste wählen.")?;
                if h != 800 || d != 600 || top != 0 || z != 0 {
                    return Err(
                        "METOD · Nur 800 mm hoch und 600 mm Systemtiefe ohne Sockel oder Platte."
                            .into(),
                    );
                }
                orders.push(format!(
                    "{group} · IKEA METOD {code} · Korpus weiß · {w} × 600 × 800 mm"
                ));
            } else if kind == Gap {
                orders.push(format!(
                    "{group} · Gerätenische {w} × {d} × {h} mm · Gerät und Anschlüsse offen"
                ));
            } else {
                for (name, px) in [("Seite L", 0), ("Seite R", w - t)] {
                    add(name, [px, b, 0], [t, l, h], 0, body, [0, e, 0, 0]);
                }
                add("Boden", [t, b, 0], [inside, l, t], 2, body, [0, 0, 0, e]);
                if matches!(kind, Sink | Hob) {
                    let rail = (l / 5).min(65);
                    for y in [b, d - f - rail] {
                        add(
                            "Traverse",
                            [t, y, h - t],
                            [inside, rail, t],
                            2,
                            body,
                            [0; 4],
                        )
                    }
                    let device = if kind == Sink { "Spüle" } else { "Kochfeld" };
                    orders.push(format!(
                        "{group} · {device} · Gerät, Ausschnitt und Installation prüfen"
                    ));
                } else {
                    add(
                        "Deckel",
                        [t, b, h - t],
                        [inside, l, t],
                        2,
                        body,
                        [0, 0, 0, e],
                    );
                }
                if kind != Sink {
                    add("Rückwand", [0, 0, 0], [w, b, h], 1, rear, [0; 4]);
                    list.last_mut().unwrap().substrate = "HDF".into();
                }
                if !matches!(kind, Drawer | Sink | Hob) {
                    for k in 1..=n {
                        let y = t + (h - 2 * t - n * t) * k / (n + 1) + (k - 1) * t;
                        let mut a = Board::new(
                            &format!("{group} Fach {k}"),
                            [x + t + 1, b, z + y],
                            [inside - 2, l - 12, t],
                            2,
                            body,
                        );
                        a.edge[3] = e;
                        list.push(a);
                        if self.supports {
                            let [inset, drop, diam, depth] = self.drilling;
                            if depth >= t
                                || 2 * inset >= l
                                || 2 * (y - drop - t) <= diam
                                || inset <= 12
                            {
                                return Err(format!(
                                    "{group} · Bodenträger, Korpustiefe und Seitenstärke prüfen."
                                ));
                            }
                            for j in 0..2 {
                                for u in [inset, l - inset] {
                                    list[first + j].holes.push(Hole {
                                        u,
                                        v: y - drop,
                                        diam,
                                        depth,
                                        reverse: j == 1,
                                    });
                                }
                            }
                        }
                    }
                    if n > 0 {
                        let note = if self.supports {
                            "Bohrbild als Entwurf prüfen"
                        } else {
                            "Lochbild offen"
                        };
                        orders.push(format!("{group} · {} Bodenträger · {note}", 4 * n))
                    }
                }
                let (cols, rows) = match kind {
                    Open => (0, 0),
                    Pair | Sink => (2, 1),
                    Drawer | Hob => (1, n.max(1)),
                    _ => (1, 1),
                };
                for col in 0..cols {
                    for row in 0..rows {
                        let span = |len, k, total| (len - g) * k / total;
                        let a = span(w, col, cols) + g;
                        let c = span(h, row, rows) + g;
                        let mut panel = Board::new(
                            &format!("{group} Front {}.{}", col + 1, row + 1),
                            [x + a, d - f, z + c],
                            [span(w, col + 1, cols) - a, f, span(h, row + 1, rows) - c],
                            1,
                            decor.unwrap_or(face),
                        );
                        panel.edge = [e; 4];
                        list.push(panel);
                    }
                }
                if cols > 0 {
                    let item = if let Some(drawer) = wood {
                        for row in 0..n {
                            let body = drawer.body(self, i, row)?;
                            body.build(&mut list);
                        }
                        format!("{n} Holzschubkästen · je {} mm seitlich · Führungen, Befestigung und Bohrbild offen",drawer.play)
                    } else if matches!(kind, Drawer | Hob) {
                        format!(
                            "{rows} Auszüge · {} · Zargen und Einbaumaße offen",
                            SLIDES[self.slide].0
                        )
                    } else {
                        format!(
                            "{cols} Türflügel · {} · {} · Anzahl und Montageplatten offen",
                            kind.title(),
                            HINGES[self.hinge].0
                        )
                    };
                    orders.push(format!("{group} · {item}"))
                }
            }
            x += w;
        }
        if z > 0 {
            list.push(Board::new(
                "Sockelblende",
                [0, d - f - t - 20, 0],
                [x, t, z],
                1,
                body,
            ));
            orders.push("Sockelfüße · Lasten, Anzahl und Position offen".into())
        }
        if top > 0 {
            let mut a = Board::new("Abdeckung", [0, 0, z + h], [x, d, top], 2, cover);
            a.edge = [e; 4];
            a.substrate = "Arbeitsplatte".into();
            list.push(a)
        }
        Ok((list, orders))
    }
}
impl Design {
    fn limit(&self)->usize{
        // 10 Spalten mit jeweils 12 Böden, 12 Kästen und Tür plus Korpus.
        if self.boards.iter().any(|b|b.origin.is_some()){768}else{256}
    }
    fn check(&self) -> R<[i32; 3]> {
        if !label(&self.name)
            || self.boards.len() > self.limit()
            || self.orders.len() > 128
            || self.orders.iter().any(|s| !label(s))
        {
            return Err("Name, Zukauf oder Teilezahl prüfen.".into());
        }
        let mut outer = [0; 3];
        if let Some(s) = &self.system {
            if s.draw()? != (self.boards.clone(), self.orders.clone()) {
                return Err("Modul und Teileliste stimmen nicht überein.".into());
            }
            outer = [
                s.bays.iter().map(|b| b.width).sum(),
                s.depth,
                s.height + s.toe + s.top,
            ]
        } else if self.boards.is_empty() {
            return Err("Zuerst ein Teil ergänzen.".into());
        }
        for (i, a) in self.boards.iter().enumerate() {
            a.check()?;
            for j in 0..3 {
                outer[j] = outer[j].max(a.pos[j] + a.dims[j])
            }
            for b in &self.boards[..i] {
                if (0..3)
                    .all(|j| a.pos[j] < b.pos[j] + b.dims[j] && b.pos[j] < a.pos[j] + a.dims[j])
                {
                    return Err(format!("Kollision · {} und {}", a.name, b.name));
                }
            }
        }
        if outer.iter().any(|v| !(1..=12000).contains(v)) {
            return Err("Außenmaß größer als 12.000 mm.".into());
        }
        Ok(outer)
    }
    fn rebuild(&mut self) -> R<()> {
        if let Some(s) = &self.system {
            (self.boards, self.orders) = s.draw()?
        }
        self.check().map(|_| ())
    }
    pub(super) fn install(self, p: &mut Piece) -> R<()> {
        let size = self.check()?;
        if size.iter().any(|n| *n < 100) {
            return Err("Zum Platzieren muss das Möbel in jeder Richtung mindestens 100 mm messen. Einzelteile lassen sich bereits ausgeben.".into());
        }
        p.size = size.map(|n| n as f64 / 1000.);
        p.family = if self.kitchen {
            Family::Kitchen
        } else {
            Family::Joinery
        };
        p.shop = Some(Box::new(self));
        p.asset=None;
        Ok(())
    }
    pub(super) fn validate(&self, p: &Piece) -> R<()> {
        if p.size != self.check()?.map(|n| n as f64 / 1000.)
            || p.family
                != if self.kitchen {
                    Family::Kitchen
                } else {
                    Family::Joinery
                }
        {
            return Err("Möbelmaß weicht von der Konstruktion ab.".into());
        }
        Ok(())
    }
    pub(super) fn title(&self) -> &str {
        &self.name
    }
    pub(super) fn appliance_gap(&self) -> Option<(usize, f64, f64, f64, f64)> {
        self.unique_bay(Front::Gap)
    }
    // Nur ein Auszugsmodul hinter beiden fest versorgten Modulen anpassen.
    pub(super) fn shorten_drawer(&mut self, amount:i32)->R<usize>{
        let last=self.appliance_gap().ok_or("Gerätenische fehlt.")?.0
            .max(self.sink_bay().ok_or("Spülenschrank fehlt.")?.0);
        let (index,bay)=self.system.as_mut().ok_or("Modulaufbau fehlt.")?.bays.iter_mut()
            .enumerate().skip(last).find(|(_,b)| b.kind==Front::Drawer && b.width-amount>=450)
            .ok_or("Kein passender Auszugsschrank hinter der Spüle und Gerätenische.")?;
        bay.width-=amount;
        self.rebuild()?;
        Ok(index+1)
    }
    /// BIM-35 · Seitenverkehrte Konstruktion. Ein Modulaufbau ordnet seine
    /// Module um und leitet die Teile neu ab. Bei freien Teilen wechseln Lage,
    /// Bohrbild und Kanten die Seite.
    pub(super) fn spiegeln(&mut self) {
        let vorher = self.clone();
        if let Some(s) = &mut self.system {
            s.bays.reverse();
            for b in &mut s.bays {
                b.kind = match b.kind {
                    Front::Left => Front::Right,
                    Front::Right => Front::Left,
                    k => k,
                };
            }
            if self.rebuild().is_err() {
                *self = vorher;
            }
            return;
        }
        let breite = self.boards.iter().map(|b| b.pos[0] + b.dims[0]).max().unwrap_or(0);
        for b in &mut self.boards {
            b.pos[0] = breite - b.pos[0] - b.dims[0];
            let [u, _, _] = b.uv();
            for h in &mut b.holes {
                if b.axis == 0 {
                    h.reverse = !h.reverse;
                } else {
                    h.u = u - h.u;
                }
            }
            if b.axis != 0 {
                b.edge.swap(0, 1);
            }
            if let Some(o) = &mut b.origin {
                o.spiegeln(breite);
            }
        }
    }
    pub(super) fn sink_bay(&self) -> Option<(usize, f64, f64, f64, f64)> {
        self.unique_bay(Front::Sink)
    }
    fn unique_bay(&self, kind: Front) -> Option<(usize, f64, f64, f64, f64)> {
        let system = self.system.as_ref()?;
        let mut start = 0;
        let mut gap = None;
        for (i, bay) in system.bays.iter().enumerate() {
            if bay.kind == kind {
                if gap.is_some() { return None; }
                gap = Some((i + 1, (f64::from(start) + f64::from(bay.width) * 0.5) / 1000.,
                    f64::from(bay.width) / 1000., f64::from(system.toe) / 1000.,
                    f64::from(system.height + system.toe) / 1000.));
            }
            start += bay.width;
        }
        gap
    }
    pub(super) fn parts(&self, size: [f64; 3], mut emit: impl FnMut([f64; 4], f64, f64, [u8; 3])) {
        let [w, d, h] = size.map(|v| v * 1000.);
        let mut rect = |[x, y, z]: [i32; 3], [a, b, c]: [i32; 3], color| {
            emit(
                [
                    x as f64 / w,
                    y as f64 / d,
                    (x + a) as f64 / w,
                    (y + b) as f64 / d,
                ],
                z as f64 / h,
                (z + c) as f64 / h,
                color,
            )
        };
        if let Some(s) = &self.system {
            let mut x = 0;
            for b in &s.bays {
                if b.kind == Front::Purchase {
                    rect([x, 0, 0], [b.width, 600, 800], [225, 227, 225])
                }
                x += b.width
            }
        }
        for a in &self.boards {
            rect(a.pos, a.dims, a.surface().1)
        }
    }
}
