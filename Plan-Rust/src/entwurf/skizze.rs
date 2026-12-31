//! ENT-03. Aus der Vorschau wird ein einziger, rein ergänzender Modellschritt.
use super::kontrollmass::{Abgleich, Wahl};
use super::linien::{dist, Lines};
use super::*;
use crate::raumdaten::auftrag::{Angabe, Auftrag, Bezug};
mod bezug;
mod profil;
pub(super) use profil::Profil;
mod innenmass;
mod rechteck;
pub(super) mod masskette;
mod teilungsplan;
pub(super) mod zugang;
use base64::{engine::general_purpose::STANDARD, Engine};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Vorlage {
    pub level: usize,
    pub origin: XY,
    pub scale: f64,
    pub angle: f64,
    pub png: String,
    pub stroke: Vec<XY>,
    pub assumed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub innen: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) abgleich: Option<Abgleich>,
}
impl Vorlage {
    pub fn validate(layers: &[Self]) -> R<()> {
        if layers.len() > 64 || layers.iter().map(|l| l.png.len()).sum::<usize>() > 32 * 1024 * 1024
        {
            return Err("Zu viele Skizzen im Projekt. Kleinere Ausschnitte wählen.".into());
        }
        for layer in layers {
            if let Some(k) = layer.abgleich {
                k.pruefen(layer.scale)?;
            }
            if layer.level >= crate::gebaeude::MAX_LEVELS
                || !(0.0..=100.).contains(&layer.scale)
                || layer.scale == 0.
                || !layer.angle.is_finite()
                || layer.origin.iter().any(|v| !v.is_finite())
                || layer.stroke.len() > 50000
                || layer
                    .stroke
                    .iter()
                    .flatten()
                    .any(|v| !(0.0..=1440.).contains(v))
                || (!layer.png.is_empty()
                    && (!layer.png.starts_with("iVBORw0KGgo") || layer.png.len() > 4 * 1024 * 1024))
            {
                return Err("Skizzenbild, Lage und Bezugsmaß prüfen.".into());
            }
        }
        Ok(())
    }
    pub fn world(&self, p: XY) -> Pt {
        let [x, y] = self
            .abgleich
            .map_or(p, |k| k.transform(self.scale, p, false));
        let (s, c) = self.angle.to_radians().sin_cos();
        point(self.origin) + Pt::new(c * x - s * y, s * x + c * y) * self.scale
    }
    pub(super) fn bildpunkt(&self, a: Pt) -> XY {
        let p = a - point(self.origin);
        let (s, c) = self.angle.to_radians().sin_cos();
        let q = [
            (c * p.x + s * p.y) / self.scale,
            (c * p.y - s * p.x) / self.scale,
        ];
        self.abgleich
            .map_or(q, |k| k.transform(self.scale, q, true))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sketch {
    pub lines: Lines,
    pub profile: std::collections::BTreeMap<usize, Profil>,
    pub stroke: Vec<XY>,
    pub reference: Vec<XY>,
    pub length: f64,
    pub kontrollpunkte: Vec<XY>,
    pub querlaenge: f64,
    pub wahl: Option<Wahl>,
    pub assumed: bool,
    pub labels: Vec<(XY, String)>,
    /// Räume in der Reihenfolge der Stempel. Fehlende Ziele bleiben leer.
    pub soll: Vec<f64>,
    pub widths: XY,
    pub height: f64,
    pub angle: f64,
    pub shift: XY,
    pub room: bool,
    pub innen: bool,
    pub hausaufbau: Option<crate::ebenen::aufbau::Settings>,
    pub level: usize,
    pub locked: bool,
}
impl Default for Sketch {
    fn default() -> Self {
        Self {
            lines: Default::default(),
            profile: Default::default(),
            stroke: vec![],
            reference: vec![],
            length: 0.,
            kontrollpunkte: vec![],
            querlaenge: 0.,
            wahl: None,
            assumed: false,
            labels: vec![],
            soll: vec![],
            widths: default_widths(),
            height: 2.8,
            angle: 0.,
            shift: [0.; 2],
            room: false,
            innen: false,
            hausaufbau: None,
            level: 0,
            locked: false,
        }
    }
}
impl Sketch {
    pub fn neues_haus(&self, p: &Plan) -> bool {
        !self.room
            && self.level == 0
            && p.doc.items.is_empty()
            && p.book.house.is_none()
            && p.book.volumes.is_empty()
            && p.book.skizzen.is_empty()
    }

    pub fn scale(&self) -> R<f64> {
        let [a, b] = self.reference.as_slice() else {
            return Err("Zwei Punkte für das Bezugsmaß setzen.".into());
        };
        if !dist(*a, *b).is_finite() || dist(*a, *b) < 5. || !(0.01..=500.).contains(&self.length) {
            return Err("Längere Strecke wählen und ihre Länge in Metern eingeben.".into());
        }
        Ok(self.length / dist(*a, *b))
    }
    pub(super) fn auswahl_ausrichten(&mut self, neue: &Lines) {
        if let (Ok(v), Some(&ecke)) = (self.placement(), neue.ring.first()) {
            let neu = v.world(ecke);
            self.shift = [neu.x, neu.y];
        }
    }
    pub fn placement(&self) -> R<Vorlage> {
        let mut view = Vorlage {
            level: self.level,
            origin: [0.; 2],
            scale: self.scale()?,
            abgleich: self.abgleich()?,
            angle: self.angle,
            png: String::new(),
            stroke: self.stroke.clone(),
            assumed: self.assumed,
            innen: self.innen,
        };
        let o = view.world(*self.lines.ring.first().ok_or("Erste Ecke setzen.")?);
        view.origin = [self.shift[0] - o.x, self.shift[1] - o.y];
        Ok(view)
    }
    fn floor(&self, view: &Vorlage) -> R<(Floor, Pt)> {
        let ring = self.wandachsen(view)?;
        let min = ring
            .iter()
            .fold(ring[0], |a, p| Pt::new(a.x.min(p.x), a.y.min(p.y)));
        let local = |v: XY| {
            let a = view.world(v) - min;
            [a.x, a.y]
        };
        let mut f = Floor {
            hull: ring.iter().map(|a| [a.x - min.x, a.y - min.y]).collect(),
            walls: self.lines.inside.iter().map(|e| e.map(local)).collect(),
            height: self.height,
            wall_widths_m: self.widths,
            rooms: self
                .labels
                .iter()
                .map(|(p, n)| (local(*p), n.clone()))
                .collect(),
            note: "Handskizze · Höhen und Stärken prüfen".into(),
            ..Floor::rectangular(0., 0.)
        };
        for &(i, t, w, window) in &self.lines.cuts {
            let [a, b] = self
                .lines
                .edges()
                .nth(i)
                .ok_or("Öffnung einer Wand zuordnen.")?;
            let mass = self.wandmass([a, b])?;
            let width = w * mass;
            let (mitte, length) = self.lage(view, &ring, i, [a, b], t)?;
            if self.room && !self.innen && (t.min(1. - t) * length - width * 0.5) < 0.06 {
                return Err(format!("Öffnung an Wand {} reicht bis an die Ecke. Lichte Raummaße wählen oder Laibungen prüfen.",i+1));
            }
            if !(0.0..=1.0).contains(&t)
                || mitte + 1e-8 < width / 2.
                || length - mitte + 1e-8 < width / 2.
                || !(0.3..=8.).contains(&width)
            {
                return Err(format!(
                    "Öffnung an Wand {} prüfen. Lage oder Breite passt nicht.",
                    i + 1
                ));
            }
            let cuts = if window { &mut f.windows } else { &mut f.doors };
            cuts.push((i + 1, mitte, width));
        }
        f.validate()?;
        Ok((f, min))
    }
}

impl Sketch {
    pub fn prepare(
        &self,
        p: &Plan,
        img: Option<&quelle::Photo>,
        plot: Option<&quelle::Plot>,
    ) -> R<Proposal> {
        p.floor_change_ready()?;
        if !self.lines.luecken.is_empty() {
            return Err("Stelle A prüfen. Als Tür oder Fenster übernehmen oder die Wand ohne Öffnung belassen.".into());
        }
        if self.hausaufbau.is_some() && !self.neues_haus(p) {
            return Err("Für den Hausaufbau im leeren Projekt das Erdgeschoss zeichnen.".into());
        }
        let mut view = self.placement()?;
        let (f, delta) = self.floor(&view)?;
        let (mut d, mut b) = (p.doc.clone(), p.book.clone());
        let ix = self.level;
        let n = b.house.as_ref().map_or(1, |h| h.levels.len());
        if ix > n {
            return Err("Zuerst das Geschoss darunter anlegen.".into());
        }
        if ix == n {
            if b.house.is_none() {
                let mut house = crate::gebaeude::House::new(&crate::vorbau::ohne_vorbau(&d, &b))?;
                if let Some(first) = b.walls.values().next() {
                    house.levels[0].plate.assign(first);
                }
                b.house = Some(house);
                b.section
                    .get_or_insert_with(|| crate::querschnitt::Axis::middle(&d, false));
            }
            let h = b.house.as_mut().unwrap();
            h.add(&d, false)?;
            h.levels[ix].clear = f.height;
        }
        let at = |q: XY| point(q) + delta;
        let ring: Vec<_> = f.hull.iter().copied().map(at).collect();
        for (q, name) in &f.rooms {
            if !crate::gelaende::contains_path(&ring, &[at(*q)]) {
                return Err(format!(
                    "Raumname „{name}“ liegt außerhalb der Skizze. Den Punkt in den Raum ziehen."
                ));
            }
        }
        if !b.site.covers_roof(&ring) {
            return Err("Die Kontur überschreitet die Grundstücksgrenze. Lage prüfen.".into());
        }
        if let Some(site) = plot {
            if !b.site.is_empty() {
                return Err(
                    "Das bestehende Grundstück bleibt erhalten. Die zusätzliche Vorlage lösen."
                        .into(),
                );
            }
            if !crate::gelaende::contains_path(&site.ring, &ring)
                || f.edges().take(ring.len()).any(|[a, b]| {
                    !quelle::clearance(&site.ring, at(a), at(b), f.wall_widths_m[0] / 2.)
                })
            {
                return Err("Lage der Skizze an der Grundstücksgrenze prüfen.".into());
            }
            b.site = match &site.survey {
                Some(s) => s.site()?,
                None => crate::gelaende::Site::from_outline(&site.ring, &site.source)?,
            };
        }
        let id = d
            .items
            .iter()
            .chain(
                b.house
                    .iter()
                    .flat_map(|h| h.levels.iter().flat_map(|l| l.plan.items.iter())),
            )
            .map(|w| w.id)
            .max()
            .unwrap_or(0);
        let height = b.house.as_ref().map_or(f.height, |h| h.levels[ix].clear);
        let target = match b.house.as_mut().filter(|h| h.active != ix) {
            Some(h) => &mut h.levels[ix].plan,
            None => &mut d,
        };
        insert(target, &f, delta, id, height, self)?;
        if crate::raeume::erkennen(target).is_empty() {
            return Err("Keine geschlossene Raumgrenze. Ecken und Anschlüsse prüfen.".into());
        }
        if let Some(h) = &b.house {
            h.check(&d)?
        }
        crate::identitaet::reconcile(&p.doc, &p.book, &d, &mut b);
        crate::raumtypen::kopie::festlegen(&d, &mut b);
        if !f.rooms.is_empty() {
            let raeume = f
                .rooms
                .iter()
                .enumerate()
                .map(|(nr, (q, name))| Angabe {
                    name: Some(name.clone()),
                    sollflaeche: self.soll.get(nr).copied().filter(|v| *v > 0.),
                    ..Angabe::neu(ix, Bezug::Punkt(at(*q)))
                })
                .collect();
            b.rooms = Auftrag::Benennen { raeume }.anwenden(&d, &b)?.0;
        }
        if let Some(img) = img {
            view.png = STANDARD.encode(&img.png);
        }
        // Bei mehreren aufeinanderfolgenden Auswahlen genügt eine einzige
        // Bildkopie. In anderen Geschossen oder in anderer Lage bleibt sie
        // eigenständig, ebenso eine zusätzlich gezeichnete Stiftspur.
        let bekannt = !view.png.is_empty()
            && view.stroke.is_empty()
            && b.skizzen.iter().any(|alt| {
                alt.level == view.level
                    && alt.stroke.is_empty()
                    && alt.scale == view.scale
                    && alt.angle == view.angle
                    && alt.abgleich == view.abgleich
                    && alt.assumed == view.assumed
                    && alt.innen == view.innen
                    && dist(alt.origin, view.origin) < 1e-8
                    && alt.png == view.png
            });
        if !bekannt {
            b.skizzen.push(view);
        }
        if self.hausaufbau.is_some() {
            let mut platte = Body::new(Shape::Slab, ring, &b);
            platte.label = "Bodenplatte · Entwurf".into();
            b.volumes.bodies.push(platte);
        }
        b.sync(&d);
        let b = Plan::checked_identified(&p.doc, &p.book, &d, b)?;
        let (d, b) = if let Some(optionen) = self.hausaufbau {
            let (haus, buch) = crate::ebenen::aufbau::prepare(&d, &b, optionen)?;
            let geprueft = Plan::checked_identified(&p.doc, &p.book, &haus, buch)?;
            (haus, geprueft)
        } else {
            (d, b)
        };
        crate::modellkern::BuildingModel::new(&d, &b)?;
        Ok(Proposal {
            doc: d,
            book: b,
            epoch: p.revision.epoch(),
            offset: delta,
        })
    }
}

pub(crate) fn overlay(p: &eframe::egui::Painter, b: &Book, map: impl Fn(Pt) -> eframe::egui::Pos2) {
    use eframe::egui::{self, pos2, Color32, Id, Mesh, Stroke, TextureHandle};
    let ctx = p.ctx();
    let level = b.index();
    if ctx
        .data(|d| d.get_temp::<bool>(Id::new("Skizzen aus")))
        .unwrap_or(false)
    {
        return;
    }
    for v in b.skizzen.iter().filter(|v| v.level == level) {
        let pos = |a| map(v.world(a));
        if v.png.is_empty() {
            for pair in v.stroke.windows(2) {
                p.line_segment(
                    [pos(pair[0]), pos(pair[1])],
                    Stroke::new(2_f32, Color32::from_black_alpha(95)),
                );
            }
            continue;
        }
        let key = Id::new(("Handskizze", &v.png));
        let cached = ctx.data(|d| d.get_temp::<TextureHandle>(key));
        let tex = if let Some(t) = cached {
            t
        } else {
            let Ok(bytes) = STANDARD.decode(&v.png) else {
                continue;
            };
            let Ok(photo) = quelle::Photo::load(&bytes) else {
                continue;
            };
            let g = photo.gray;
            let tex = ctx.load_texture(
                "Handskizze",
                egui::ColorImage::from_gray([g.width() as usize, g.height() as usize], g.as_raw()),
                Default::default(),
            );
            ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
            tex
        };
        let [w, h] = tex.size().map(|n| n as f64);
        let mut mesh = Mesh::with_texture(tex.id());
        for [x, y] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pos([x * w, y * h]),
                uv: pos2(x as f32, y as f32),
                color: Color32::from_white_alpha(145),
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        p.add(mesh);
    }
}
pub(crate) fn toggle(ui: &mut eframe::egui::Ui, b: &Book) {
    use eframe::egui::Id;
    if !b.skizzen.iter().any(|v| v.level == b.index()) {
        return;
    }
    let id = Id::new("Skizzen aus");
    let mut hide = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if ui.checkbox(&mut hide, "Handskizzen ausblenden").changed() {
        ui.ctx().data_mut(|d| d.insert_temp(id, hide));
    }
    if b.skizzen.iter().any(|v| v.level == b.index() && v.assumed) {
        ui.small("Skizze mit angenommenem Maßstab");
    }
    for (i, v) in b
        .skizzen
        .iter()
        .enumerate()
        .filter(|(_, v)| v.level == b.index())
    {
        if v.innen {
            ui.small(format!("Skizze {} · lichte Raummaße", i + 1));
        }
        if let Some(k) = v.abgleich {
            ui.small(format!("Skizze {} · {}", i + 1, k.hinweis(v.scale)));
        }
    }
}

// Dieselbe Operation für Vorschau, Bestandsanschluss und Bildprüfung.
pub(super) fn insert(
    target: &mut Doc,
    f: &Floor,
    delta: Pt,
    mut id: u32,
    height: f64,
    skizze: &Sketch,
) -> R<()> {
    let at = |q: XY| point(q) + delta;
    let first = target.items.len();
    let mut hosts = vec![];
    for (i, [x, y]) in f.edges().enumerate() {
        let (a, z) = (at(x), at(y));
        let len = a.dist(z);
        let u = (z - a) * (1. / len);
        let coord = |p: Pt| {
            let v = p - a;
            (u.x * v.x + u.y * v.y, (u.x * v.y - u.y * v.x).abs())
        };
        let mut same = None;
        for w in target.items[..first].iter() {
            if w.kind.is_opening() && quelle::intersects_opening(w.a, w.b, a, z) {
                if coord(w.a).1 > 0.001 || coord(w.b).1 > 0.001 {
                    return Err(format!(
                        "Wand {} trifft die bestehende Öffnung {}.",
                        i + 1,
                        w.id
                    ));
                }
            }
            if w.kind != Kind::Wall {
                continue;
            }
            let ((s, o), (t, r)) = (coord(w.a), coord(w.b));
            if o.max(r) < 0.08 && t.max(s).min(len) - t.min(s).max(0.) > 0.02 {
                if o.max(r) < 0.001 && s.min(t) <= 0.001 && s.max(t) >= len - 0.001 {
                    same = Some(w.id);
                } else {
                    return Err(format!("Wand {} überlagert Wand {} teilweise. Endpunkte an der Bestandsachse ausrichten oder die Kante teilen.",i+1,w.id));
                }
            }
        }
        if let Some(existing) = same {
            hosts.push(existing);
            continue;
        }
        id = id.checked_add(1).ok_or("Keine freie Kennung.")?;
        target.items.push(Item {
            id,
            kind: Kind::Wall,
            a,
            b: z,
            thick: f.wall_widths_m[usize::from(i >= f.hull.len())],
            height,
            ..Default::default()
        });
        hosts.push(id);
    }
    for (kind, cuts) in [(Kind::Door, &f.doors), (Kind::Window, &f.windows)] {
        let mut reihe = skizze
            .lines
            .cuts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.3 == (kind == Kind::Window));
        for &(nr, pos, width) in cuts {
            let (j, _) = reihe.next().ok_or("Öffnungszuordnung fehlt.")?;
            let mass = skizze.profile.get(&j).copied();
            if let Some(m) = mass {
                m.pruefen(kind == Kind::Window)?;
            }
            let [a, z] = f.edges().nth(nr - 1).unwrap().map(at);
            let center = a + (z - a) * (pos / a.dist(z));
            let host = hosts[nr - 1];
            if let Some(o) = target.items[..first].iter().find(|o| {
                o.kind == kind
                    && o.host == host
                    && ((o.a + o.b) * 0.5).dist(center) < 0.001
                    && (o.a.dist(o.b) - width).abs() < 0.001
            }) {
                if let Some(m) = mass {
                    let wall = target
                        .items
                        .iter()
                        .find(|w| w.id == host)
                        .ok_or("Bezugswand fehlt.")?;
                    if !m.vertraeglich(o, wall) {
                        return Err(format!("Öffnung {} weicht in Höhe oder Anschlag vom Bestand {} ab. Maße prüfen oder Standardwerte wählen, um den Bestand beizubehalten.",j+1,o.id));
                    }
                }
                continue;
            }
            let mut o = kern::opening_at(
                target,
                host,
                center,
                kind,
                width,
                mass.map(|m| (m.hoehe, m.bruestung)),
            )
            .map_err(|e| format!("Öffnung {} an Wand {nr} · {e}", j + 1))?;
            if let Some(m) = mass {
                m.anschlag(&mut o);
            }
            if ((o.a + o.b) * 0.5).dist(center) > 0.001
                || target.items.iter().any(|w| {
                    w.kind == Kind::Wall
                        && w.id != host
                        && quelle::intersects_opening(o.a, o.b, w.a, w.b)
                })
            {
                return Err(format!(
                    "Öffnung auf Wand {nr} verschieben oder verkleinern."
                ));
            }
            id = id.checked_add(1).ok_or("Keine freie Kennung.")?;
            o.id = id;
            target.items.push(o);
        }
    }
    kern::validate(target)?;

    Ok(())
}

/// Reproduzierbares Flurstück für den örtlichen Vergleich von zwei
/// Aufteilungen derselben Außenwände und der Fensterprobe in PLAN.
pub(in crate::entwurf) fn grundstueck_l() -> (Sketch, quelle::Plot) {
    let grund = quelle::Plot {
        ring: vec![
            Pt::new(0., 0.),
            Pt::new(13., 0.7),
            Pt::new(15., 10.5),
            Pt::new(-1., 11.5),
        ],
        source: "ENT-03 · schräges Grundstück".into(),
        survey: None,
    };
    let s = Sketch {
        lines: linien::Lines {
            ring: vec![
                [80., 60.],
                [880., 60.],
                [880., 360.],
                [580., 360.],
                [580., 660.],
                [80., 660.],
            ],
            cuts: vec![
                (0, 0.5, 120., true),
                (5, 0.4, 100., false),
                (2, 0.35, 100., true),
            ],
            ..Default::default()
        },
        length: 8.,
        reference: vec![[80., 60.], [880., 60.]],
        locked: true,
        shift: [3., 2.],
        angle: 12.,
        ..Default::default()
    };

    (s, grund)
}
