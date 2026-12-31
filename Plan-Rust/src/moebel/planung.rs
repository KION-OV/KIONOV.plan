use super::*;
use crate::{raeume::Raum, raumdaten::Info};
use Family::*;
pub(super) mod nachfuehren;
pub(super) mod varianten;
pub(super) mod wege;
mod freiraum;
mod skizze;
mod kuechenwand;
mod kuechentuer;
pub(super) mod wohnhaus;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Use {
    #[default]
    Auto,
    Living,
    Sleep,
    Child,
    Work,
    Kitchen,
    Bath,
    Entry,
    Circulation,
    Eat,
    Storage,
    Laundry,
    Studio,
    Library,
}
impl Use {
    pub const ALL: [Self; 13] = [
        Self::Auto,
        Self::Living,
        Self::Sleep,
        Self::Child,
        Self::Work,
        Self::Kitchen,
        Self::Bath,
        Self::Entry,
        Self::Eat,
        Self::Storage,Self::Laundry,Self::Studio,Self::Library,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Laut Raumbuch",
            Self::Living => "Wohnen",
            Self::Sleep => "Schlafen",
            Self::Child => "Kinderzimmer",
            Self::Work => "Arbeiten",
            Self::Kitchen => "Küche",
            Self::Bath => "Bad",
            Self::Entry => "Eingang",
            Self::Circulation => "Verkehrsfläche",
            Self::Eat => "Essen",
            Self::Storage=>"Vorrat",
            Self::Laundry=>"Hauswirtschaft",
            Self::Studio=>"Werkstatt",
            Self::Library=>"Bibliothek",
        }
    }
    fn detect(info: &Info) -> Self {
        for text in [&info.name, &info.usage] {
            let t = text.to_lowercase();
            for (u, names) in [
                (Self::Child, &["kind", "cameretta", "jugend"][..]),
                (Self::Laundry,&["hauswirtschaft","waschküche","lavanderia"]),
                (Self::Storage,&["vorrat","lagerraum","dispensa","deposito"]),
                (Self::Studio,&["werkstatt","hobby","laboratorio"]),
                (Self::Library,&["bibliothek","lesezimmer","biblioteca"]),
                (
                    Self::Sleep,
                    &["schlaf", "eltern", "camera", "letto", "gast"],
                ),
                (Self::Work, &["büro", "arbeit", "studio", "ufficio"]),
                (Self::Bath, &["bad", "bagno", "bade", "dusche"]),
                (Self::Living, &["wohn", "soggiorno", "salotto", "living"]),
                (Self::Eat, &["essen", "esszimmer", "pranzo"]),
                (Self::Kitchen, &["küche", "kueche", "cucina"]),
                (Self::Entry, &["eingang", "diele", "garderobe", "ingresso"]),
                (Self::Circulation, &["flur", "gang", "corridoio"]),
            ] {
                if names.iter().any(|s| t.contains(s)) {
                    return u;
                }
            }
        }
        Self::Auto
    }
    fn program(self) -> &'static [Family] {
        match self {
            Self::Living => &[Sofa, Coffee, Dining, Chair, Shelf],
            Self::Sleep => &[Bed, Wardrobe, Night, Night],
            Self::Child => &[Single, Desk, Wardrobe],
            Self::Work => &[Desk, Shelf, Chair],
            Self::Kitchen => &[Kitchen, Fridge, Dining],
            Self::Bath => &[Shower, Basin, Toilet, Washer],
            Self::Entry => &[Bench, Wardrobe],
            Self::Eat => &[Dining, Shelf],
            Self::Storage=>&[Shelf,Shelf],
            Self::Laundry=>&[Washer,Basin,Shelf],
            Self::Studio=>&[Desk,Shelf,Bench],
            Self::Library=>&[Shelf,Chair,Coffee],
            Self::Auto | Self::Circulation => &[],
        }
    }
}

pub(super) struct Space {
    pub room: Raum,
    pub key: String,
    pub info: Info,
}
pub(super) fn spaces(d: &Doc, b: &Book) -> Vec<Space> {
    let rooms = crate::raeume::im_projekt(d, b, b.index());
    let stamps = crate::raumdaten::stamps(b, b.index(), &rooms);
    rooms
        .into_iter()
        .zip(stamps)
        .filter(|(r, _)| r.innen)
        .map(|(room, s)| Space {
            room,
            key: s.key,
            info: s.info,
        })
        .collect()
}
pub(super) fn conflicts<'a>(d: &Doc, b: &'a Book, spaces: &[Space]) -> Vec<&'a Piece> {
    let ix = b.index();
    b.volumes
        .furniture
        .iter()
        .filter(|f| {
            f.ix(b) == Some(ix)
                && !spaces.iter().any(|r| {
                    (r.info.offset - f.offset).abs() < 0.001
                        && r.fits(f, d, b, &b.volumes.furniture, false)
                })
        })
        .collect()
}
fn edges(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn inside(poly: &[Pt], p: Pt) -> bool {
    edges(poly)
        .filter(|(a, b)| {
            (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) > p.x
        })
        .count()
        % 2
        == 1
}
#[derive(Clone, Copy)]
struct Box2 {
    c: Pt,
    u: Pt,
    w: f64,
    d: f64,
}
impl Box2 {
    // Viertelkreis um den Bandpunkt. Erst an den beiden Strahlen beschneiden,
    // dann den kleinsten Abstand der verbleibenden Kanten zum Band bestimmen.
    fn in_swing(self, door: &crate::kern::Item) -> bool {
        let r = door.a.dist(door.b);
        if self.distance2(door.a) > (r + 0.02).powi(2) {
            return false;
        }
        let x = self.u * self.w;
        let y = normal(self.u) * self.d;
        let mut poly = vec![
            self.c - x - y,
            self.c + x - y,
            self.c + x + y,
            self.c - x + y,
        ];
        for dir in [door.b - door.a, door.leaf() - door.a] {
            let mut inside = Vec::new();
            for (p, q) in edges(&poly) {
                let a = dot(p - door.a, dir);
                let b = dot(q - door.a, dir);
                if a >= 0. {
                    inside.push(p)
                }
                if (a >= 0.) != (b >= 0.) {
                    inside.push(p + (q - p) * (a / (a - b)))
                }
            }
            poly = inside;
        }
        let hits = edges(&poly)
            .any(|(a, b)| Self::segment(a, b, 0.).distance2(door.a) < (r + 0.02).powi(2));
        hits
    }
    fn new(f: &Piece, front: f64) -> Self {
        let u = f.axis();
        Self {
            c: f.centre + normal(u) * (front / 2.),
            u,
            w: f.size[0] / 2.,
            d: (f.size[1] + front) / 2.,
        }
    }
    fn drawers(f:&Piece)->impl Iterator<Item=Self>+'_{
        f.shop.iter().flat_map(|s|s.sweeps()).map(move|(x,w,d)|{
            let u=f.axis();
            Self{c:f.centre+u*(x-f.size[0]/2.)+normal(u)*((f.size[1]+d)/2.),u,w:w/2.,d:d/2.}
        })
    }
    fn radius(self, a: Pt) -> f64 {
        dot(self.u, a).abs() * self.w + dot(normal(self.u), a).abs() * self.d
    }
    fn overlaps(self, b: Self, gap: f64) -> bool {
        [self.u, normal(self.u), b.u, normal(b.u)]
            .into_iter()
            .all(|u| dot(self.c - b.c, u).abs() < self.radius(u) + b.radius(u) + gap)
    }
    fn segment(a: Pt, b: Pt, d: f64) -> Self {
        let len = a.dist(b);
        Self {
            c: (a + b) * 0.5,
            u: if len > 1e-8 {
                (b - a) * (1. / len)
            } else {
                Pt::new(1., 0.)
            },
            w: len / 2.,
            d,
        }
    }
}
impl Space {
    pub fn contains(&self, p: Pt) -> bool {
        inside(&self.room.punkte, p)
    }
    pub fn title(&self) -> String {
        format!("{} {}", self.info.number, self.info.name)
            .trim()
            .to_owned()
    }
    pub fn fits(&self, f: &Piece, d: &Doc, b: &Book, items: &[Piece], auto: bool) -> bool {
        self.check(f, d, b, items, auto).is_ok()
    }
    pub fn check(
        &self,
        f: &Piece,
        d: &Doc,
        b: &Book,
        items: &[Piece],
        auto: bool,
    ) -> Result<(), &'static str> {
        if !self.contains(f.centre) {
            return Err("Der Mittelpunkt liegt außerhalb des Raums.");
        }
        let ix = b.index();
        if let Some(h) = &b.house {
            if f.size[2] + f.offset > h.levels[ix].clear {
                return Err("Das Möbel ist höher als die lichte Raumhöhe.");
            }
        }
        let reach = |p: &Piece| match p.family {
            Coffee | Dining | Night => 0.,
            Sofa | Chair => 0.34,
            _ => 0.55,
        };
        let body = Box2::new(f, 0.);
        let zone = Box2::new(f, if auto { reach(f) } else { 0. });
        for sweep in Box2::drawers(f){
            if edges(&self.room.punkte).any(|(a,b)|sweep.overlaps(Box2::segment(a,b,0.),0.0001))
                || d.items.iter().any(|i|match i.kind{
                    Kind::Wall=>sweep.overlaps(Box2::segment(i.a,i.b,i.thick*0.5),0.001),
                    Kind::Door=>sweep.in_swing(i)||sweep.overlaps(Box2::segment(i.a,i.b,0.),0.001),
                    _=>false,
                }){
                return Err("Holzschubkasten kollidiert mit Raumkante, Wand oder Tür.");
            }
        }
        if items.iter().filter(|o|o.level==f.level && o.id!=f.id).any(|o|
            Box2::drawers(f).any(|a|a.overlaps(Box2::new(o,0.),0.01))
            ||Box2::drawers(o).any(|a|a.overlaps(body,0.01))){
            return Err("Auszug vor dem Holzschubkasten freihalten.");
        }
        // Auch einspringende Ecken müssen außerhalb des Stellplatzes bleiben.
        if edges(&self.room.punkte).any(|(a, b)| zone.overlaps(Box2::segment(a, b, 0.), 0.0001)) {
            return Err("Die Stellfläche reicht über die Raumkante.");
        }
        if items
            .iter()
            .filter(|o| o.level == f.level && o.id != f.id)
            .any(|o| {
                zone.overlaps(Box2::new(o, 0.), 0.01)
                    || auto && body.overlaps(Box2::new(o, reach(o)), 0.01)
            })
        {
            return Err("Hier steht schon ein anderes Möbel.");
        }
        for i in &d.items {
            let depth = match i.kind {
                Kind::Wall => i.thick * 0.5,
                Kind::Door => {
                    if body.in_swing(i) {
                        return Err("Das Möbel liegt im Schwenkbereich des Türflügels.");
                    }
                    0.70
                }
                Kind::Window if f.size[2] + f.offset + 0.03 > i.sill => {
                    // Maßgebend ist nur der Teilkörper oberhalb der Brüstung.
                    let window = Box2::segment(i.a, i.b, 0.5);
                    if body.overlaps(window, 0.001) {
                        let mut blocked = false;
                        f.parts(|rect, _, high, _| {
                            if f.offset + f.size[2] * high + 0.03 > i.sill {
                                let [a, b, c, _] = f.rect(rect);
                                let part = Box2 {
                                    c: (a + c) * 0.5,
                                    u: f.axis(),
                                    w: a.dist(b) * 0.5,
                                    d: b.dist(c) * 0.5,
                                };
                                blocked |= part.overlaps(window, 0.001);
                            }
                        });
                        if blocked {
                            return Err("Das Möbel versperrt das Fenster oberhalb der Brüstung.");
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let mut r = Box2::segment(i.a, i.b, depth);
            if i.kind == Kind::Door {
                r.w += 0.1
            }
            if body.overlaps(r, 0.001) {
                return Err(if i.kind == Kind::Door {
                    "Den Bereich vor der Tür freihalten."
                } else {
                    "Die Stellfläche schneidet eine Wand."
                });
            }
        }
        if let Some(h) = &b.house {
            for (a,z) in h.laeufe(ix).map(|s|s.landing(false)).chain(h.treppen_in(ix).map(|s|s.landing(true))){
                let area=Box2{c:(a+z)*0.5,u:Pt::new(1.,0.),w:(z.x-a.x)*0.5,d:(z.y-a.y)*0.5};
                if zone.overlaps(area,0.01)||Box2::drawers(f).any(|s|s.overlaps(area,0.01)){
                    return Err("Antritt und Austritt der Treppe freihalten.");
                }
            }
            for (lo, hi) in h.laeufe(ix).map(|s| s.bounds()).chain(h.loecher(ix)) {
                let r = Box2 {
                    c: (lo + hi) * 0.5,
                    u: Pt::new(1., 0.),
                    w: (hi.x - lo.x).abs() / 2.,
                    d: (hi.y - lo.y).abs() / 2.,
                };
                if zone.overlaps(r, 0.15) || Box2::drawers(f).any(|a|a.overlaps(r,0.15)) {
                    return Err("Abstand zum Treppenlauf oder zur Treppenöffnung einhalten.");
                }
            }
        }
        if let Some(problem)=self.opening_conflict(f,d,b,items) {
            return Err(problem.brief());
        }
        Ok(())
    }

    fn place(&self, f: &mut Piece, d: &Doc, b: &Book, items: &[Piece]) -> bool {
        self.arrange(f, d, b, items, 0)
    }
    fn arrange(&self, f: &mut Piece, d: &Doc, b: &Book, items: &[Piece], seed: usize) -> bool {
        let poly = &self.room.punkte;
        let sign = edges(poly)
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum::<f64>()
            .signum();
        let paired = match f.family {
            Coffee if !items.iter().any(|i|i.family==Sofa && i.level==f.level && self.contains(i.centre))=>Some(Chair),
            Coffee => Some(Sofa),
            Night => Some(Bed),
            Fridge => Some(Kitchen),
            _ => None,
        }
        .and_then(|kind| {
            items
                .iter()
                .find(|i| i.family == kind && i.level == f.level && self.contains(i.centre))
        });
        let mut best = None;
        let [w, depth, _] = f.size;
        let family = f.family;
        let mut test = |c: Pt, u: Pt, score: f64| {
            if best.is_some_and(|(s, _, _)| s <= score) {
                return;
            }
            f.centre = c;
            f.angle = u.y.atan2(u.x);
            if self.fits(f, d, b, items, true) {
                best = Some((score, c, f.angle))
            }
        };
        if let Some(o) = paired {
            let u = o.axis();
            if family == Coffee {
                test(
                    o.centre + normal(u) * ((o.size[1] + depth) * 0.5 + 0.42),
                    u,
                    -2.,
                );
            } else {
                for side in [-1., 1.] {
                    test(
                        o.centre
                            + u * (side * ((o.size[0] + w) * 0.5 + 0.035))
                            + normal(u) * ((depth - o.size[1]) * 0.5),
                        u,
                        -2.,
                    );
                }
            }
        }
        if !matches!(family, Coffee | Night) {
            for (side, (a, b)) in edges(poly).enumerate() {
                let len = a.dist(b);
                if len < w + 0.04 {
                    continue;
                }
                let u = (b - a) * (sign / len);
                let n = normal(u);
                if family == Dining {
                    for x in [0., -0.65, 0.65] {
                        for y in [0., -0.65, 0.65] {
                            let bias = if seed == 0 {
                                0.
                            } else {
                                ((side + seed) % poly.len()) as f64 * 0.5
                            };
                            test(self.room.mitte + u * x + n * y, u, x * x + y * y + bias)
                        }
                    }
                }
                let span = (len - w) * 0.5 - 0.02;
                for t in [0., -1., 1., -0.5, 0.5, -0.75, 0.75, -0.25, 0.25] {
                    let off = if family == Dining { 0.45 } else { 0.02 };
                    let c = (a + b) * 0.5 + u * (t * span) + n * (depth * 0.5 + off);
                    let edge = matches!(family, Shower | Fridge | Shelf | Wardrobe);
                    let mut score = 2. + if edge { 1. - t.abs() } else { t.abs() } + 1. / len;
                    if seed != 0 {
                        let favour = match (seed - 1) / poly.len() {
                            0 => 0.,
                            1 => -1.,
                            2 => 1.,
                            3 => -0.5,
                            _ => 0.5,
                        };
                        score = 2.
                            + ((side + seed - 1) % poly.len()) as f64 * 1.6
                            + (t - favour).abs()
                            + 0.1 / len;
                    }
                    test(c, u, score);
                }
            }
        }
        if let Some((_, c, a)) = best {
            f.centre = c;
            f.angle = a;
            true
        } else {
            false
        }
    }
}

impl Piece {
    pub(super) fn accepts_finish(&self, source: &Piece, room: Option<&Space>) -> bool {
        self.level == source.level
            && self.shop.is_none() && source.shop.is_none()
            && self.family == source.family
            && self.finish != source.finish
            && room.is_none_or(|r| {
                r.contains(self.centre) && (self.offset - r.info.offset).abs() < 0.001
            })
    }
}
impl Plan {
    pub(super) fn copy_finish(
        &mut self,
        source: &Piece,
        room: Option<&Space>,
    ) -> Result<String, String> {
        let mut items = self.book.volumes.furniture.clone();
        if source.ix(&self.book) != Some(self.book.index())
            || !items.contains(source)
            || room.is_some_and(|r| !r.contains(source.centre))
        {
            return Err("Auswahl hat sich geändert.".into());
        }
        let mut count = 0;
        for item in items.iter_mut().filter(|v| v.accepts_finish(source, room)) {
            item.finish = source.finish;
            count += 1;
        }
        self.set_pieces(items)?;
        Ok(format!(
            "{} · {} · {count} Oberflächen geändert",
            source.name(),
            source.material()
        ))
    }
    pub(super) fn set_pieces(&mut self, items: Vec<Piece>) -> Result<(), String> {
        if self.proposal.is_some() || self.group_active() {
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        if items != self.book.volumes.furniture {
            let mut book = self.book.clone();
            super::sanitaer::anschluesse(&mut book, &items)?;
            book.volumes.furniture = items;
            self.try_commit_all(self.doc.clone(), book, false)?;
        }
        Ok(())
    }
    pub(super) fn furnish(
        &mut self,
        key: Option<&str>,
        usage: Use,
        it: bool,
    ) -> Result<String, String> {
        let mut items = self.book.volumes.furniture.clone();
        let report=Self::plan_furniture(&self.doc,&self.book,&mut items,key,usage,it,false)?;
        self.set_pieces(items)?;
        Ok(report)
    }
    fn plan_furniture(d:&Doc,b:&Book,items:&mut Vec<Piece>,key:Option<&str>,usage:Use,it:bool,paths:bool)->Result<String,String>{
        let spaces=spaces(d,b);
        Self::plan_spaces(d,b,items,key,usage,it,paths,&spaces,None)
    }
    fn plan_spaces(
        d: &Doc,
        b: &Book,
        items: &mut Vec<Piece>,
        key: Option<&str>,
        usage: Use,
        it: bool,
        paths: bool,
        spaces: &[Space],
        teile: Option<&[Family]>,
    ) -> Result<String, String> {
        let level=b.identity.part("storey",b.index());
        let (mut count, mut done, mut missing, mut unknown) = (0, 0, 0, 0);
        let mut detail = Vec::new();
        for r in spaces.iter().filter(|r| key.is_none_or(|k| k == r.key)) {
            let use_case = if key.is_none() || usage == Use::Auto {
                Use::detect(&r.info)
            } else {
                usage
            };
            if use_case == Use::Circulation {
                continue;
            }
            let program = if let Some(teile) = teile {
                teile
            } else if use_case == Use::Kitchen && r.room.flaeche < 16. {
                &[Kitchen, Fridge][..]
            } else {
                use_case.program()
            };
            if program.is_empty() {
                unknown += 1;
                continue;
            }
            // Bereits platzierte Stücke nie ungefragt verschieben. Nur fehlende Typen ergänzen.
            let mut present: Vec<_> = items
                .iter()
                .filter(|v| v.level == level && r.contains(v.centre))
                .map(|v| v.family)
                .collect();
            let grid=if paths{Some(wege::Grid::new(r,d,b,60)?)}else{None};
            if let Some(grid)=&grid{
                if present.is_empty(){
                    let (trial,omitted)=wohnhaus::arrange_room(r,d,b,items,program,&level,grid)?;
                    count+=trial.len();
                    missing+=omitted.len();
                    for name in omitted{detail.push(format!("{} · {name}",r.title()));}
                    items.extend(trial);
                    done+=1;
                    continue;
                }
            }
            for &kind in program {
                if let Some(i) = present.iter().position(|k| *k == kind) {
                    present.swap_remove(i);
                    continue;
                }
                let mut piece = Piece::new(kind, level.clone());
                piece.use_default_asset();
                if kind==Kitchen {werkstatt::Design::line().install(&mut piece)?}
                piece.offset = r.info.offset;
                piece.automatic = true;
                if wohnhaus::place(r,&mut piece,d,b,items,grid.as_ref()) {
                    items.push(piece);
                    count += 1;
                } else {
                    missing += 1;
                    detail.push(format!("{} · {}", r.title(), piece.name()))
                }
            }
            done += 1;
        }
        if done == 0 && !paths {
            return Err(if it {
                "Seleziona un locale e indica l'uso."
            } else {
                "Geschlossenen Raum auswählen und Nutzung festlegen."
            }
            .into());
        }
        let summary = if it {
            format!("{count} nuovi arredi · {done} locali · {missing} senza spazio · {unknown} senza uso")
        } else {
            format!(
                "{count} neue Möbel · {} · {missing} ohne Platz · {unknown} ohne Nutzung",
                crate::text::anzahl(done, "Raum", "Räume")
            )
        };
        if !detail.is_empty() && !it {
            Ok(format!("{summary}\n{}", detail.join("\n")))
        } else {
            Ok(summary)
        }
    }
    pub(crate) fn furnish_floor(&mut self, it: bool) -> Result<String, String> {
        self.furnish(None, Use::Auto, it)
            .map(|s| s.lines().next().unwrap_or_default().into())
    }
}
