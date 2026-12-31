//! Orthografische CAD-Ansicht. Alle Maße bis zur Projektion sind Meter.
//! Die sichtbaren Flächen, Öffnungen und Schatten stammen aus demselben Dokument.
use crate::kern::{Doc, Item, Kind, Pt};
use eframe::egui::ColorImage;
use std::collections::HashMap;
use ansicht3d::{mix, spans, Rgb, V};
mod aenderung;
mod boden;
pub(crate) mod umbau;
pub(crate) mod einstieg;
mod erstbild;
pub(crate) mod fassade;
mod fenster;
pub(crate) mod studio;
mod fokus;
mod luftraum; // BIM-11
mod holzdecke; // BIM-04
#[cfg(test)]
mod randfuss; // BIM-04
pub(crate) use fokus::Target;
mod gpu;
pub(crate) mod messfenster;
mod navigation;
mod umfeld; // LAND-13
mod wandform; // BIM-46
mod treffer;
pub(crate) use treffer::Hit3d;
pub(crate) mod werkstueck;
pub(crate) use fenster::check_cut_scene;
pub(crate) use fenster::Viewport;
pub(crate) use gpu::gpu_init;
pub(crate) use gpu::point_target;
pub(crate) mod profil;

const DARK: Rgb = [46, 67, 82];
const PETROL: Rgb = [0, 159, 179];
const WHITE: Rgb = [250, 249, 242];
const METAL: Rgb = [94, 114, 125];
const OAK: Rgb = [212, 165, 114];
const STEP: Rgb = [226, 179, 120];
const RISER: Rgb = [176, 122, 76];
const STRINGER: Rgb = [100, 79, 63];

impl From<Pt> for V {
    fn from(p: Pt) -> Self {
        Self(p.x as f32, p.y as f32, 0.)
    }
}
#[derive(Clone, Copy)]
struct Brick {
    owner: u32,
    /// Teil einer durchgehenden Wandoberfläche, keine Kante am Teilkörper.
    skin: bool,
    /// Einschichtige Wand. Im Schnitt erscheint ihr Baustoff statt des Putztons.
    massiv: bool,
    // Grundfläche im Uhrzeigersinn und Oberkante
    floor: [V; 4],
    top: f32,
    // Höhenunterschied in lokaler Laufrichtung, nur bei geneigten Wangen.
    rise: f32,
    color: Rgb,
}
impl Brick {
    fn upper(&self) -> [V; 4] {
        let [a, b, c, d] = self.floor;
        [
            a.z(self.top - self.rise),
            b.z(self.top),
            c.z(self.top),
            d.z(self.top - self.rise),
        ]
    }
}
#[derive(Clone, Copy)]
struct Segment {
    owner: u32,
    a: V,
    b: V,
    color: Rgb,
    weight: f32,
}
#[derive(Clone, Copy)]
struct Pane {
    owner: u32,
    corners: [V; 4],
    selected: bool,
}
#[derive(Default)]
struct Scene {
    marker_ids: Vec<u32>,
    parts: Vec<Part>,
    walls: Vec<aenderung::Span>,
    bricks: Vec<Brick>,
    volumes: Vec<([V; 3], Rgb)>,
    // Index in book.volumes.furniture, zusammenhängende Dreiecke in volumes.
    cabinets: Vec<(usize,std::ops::Range<usize>)>,
    /// BIM-48: Dreiecke in `volumes`, die zu einer Wand oder ihrer Öffnung gehören.
    freie: Vec<(u32, std::ops::Range<usize>)>,
    plans: Vec<[V; 4]>,
    panes: Vec<Pane>,
    lines: Vec<Segment>,
    markers: Vec<(V, Kind, bool)>,
    decks: Vec<Deck>,
    /// LAND-13 · So viele Dreiecke am Ende von `volumes` gehören zur Umgebung.
    umfeld: usize,
    umfeldbild: Vec<crate::grundstueck::umgebung::koerper::Ebenenbild>,
}

impl Scene {
    fn add_pipes(&mut self, book:&crate::detail::Book, origin:Pt, gap:f32, single:Option<usize>){
        book.network.pipe_faces(book,single,gap as f64,None,|face,ink|{
            self.volumes.push((face.map(|(p,z)| V::from(p-origin).z(z as f32)),ink));
        });
    }
    fn add_volumes(&mut self, book: &crate::detail::Book, origin: Pt, explode: f32, cap: bool) {
        self.add_pipes(book,origin,explode.max(0.),None);
        let offset=self.volumes.len();
        for face in book
            .volumes
            .mesh_with_cabinets(book, explode.max(0.) as f64, cap,|index,r|{
                self.cabinets.push((index,offset+r.start..offset+r.end));
            })
            .into_iter()
            .chain(book.site.mesh())
            .chain(book.solids.mesh(book, explode.max(0.) as f64, None))
            .chain(book.blender.flaechen(book, explode.max(0.) as f64, None)) // CAD-12
        {
            let tri = face.points.map(|(p, z)| V::from(p - origin).z(z as f32));
            self.volumes.push((tri, face.color));
        }
        self.add_decken(book, origin, explode, None);
        self.add_tragwerk(book, origin, explode, None);
    }
    /// BIM-14: Flügel, Pfosten, Kasten, Schienen und Läden ausgestatteter Öffnungen.
    fn add_oeffnungen(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::oeffnung::ansicht::flaechen(doc, book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// CAD-13: Stützen und Träger.
    fn add_tragwerk(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::stuetze::ansicht::flaechen(book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-17: Fußbodenaufbauten, Wand- und Deckenbekleidungen.
    fn add_ausbau(&mut self, doc: &crate::kern::Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::ausbau::ansicht::flaechen(doc, book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-13: Außenwände, die ein Dach bis an seine Unterseite führt. Sie
    /// gehören zum Dach und rücken in der Geschossansicht mit ihm nach oben.
    fn add_dachwaende(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32) {
        use crate::baukoerper::dach::wand;
        for k in wand::koepfe(doc, book) {
            let z = wand::hoehe_von(book, k.ix) + gap.max(0.) as f64 * (k.ix + 1) as f64;
            for t in &k.teile {
                for f in wand::dreiecke(std::slice::from_ref(t), z, wand::farbe(t.lage)) {
                    self.volumes.push((f.points.map(|(p, z)| V::from(p - origin).z(z as f32)), f.color));
                }
            }
            // Fenster im Giebel, Glas wie an der Gaube.
            for (t, glas) in k.fenster.iter().flat_map(|e| &e.teile) {
                for f in wand::dreiecke(std::slice::from_ref(t), z, if *glas { [110, 166, 194] } else { METAL }) {
                    self.volumes.push((f.points.map(|(p, z)| V::from(p - origin).z(z as f32)), f.color));
                }
            }
        }
    }
    /// BIM-13: Rinnen, Fallrohre und Attikaabdeckung.
    fn add_dachrand(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32) {
        crate::baukoerper::dach::rand::flaechen3d(doc, book, gap.max(0.) as f64, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-22: Module auf dem Dach. Sie rücken mit ihrem Dach nach oben.
    fn add_solar(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32) {
        crate::solar::flaechen(book, gap.max(0.) as f64, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-24: Einbauten rücken mit ihrem Dach nach oben.
    fn add_dacheinbauten(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32) {
        crate::dacheinbau::flaechen(book, gap.max(0.) as f64, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-26: Anschlagpunkte, Seile, Geländer, Wege und Schneefänge.
    fn add_dachsicherheit(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32) {
        crate::dachsicherheit::flaechen(book, gap.max(0.) as f64, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-38: Vordächer und Glasdächer der Wintergärten. Ohne Dachdeckel
    /// bleibt der Blick in den Wintergarten frei.
    fn add_vorbauten(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>, cap: bool) {
        crate::vorbau::flaechen(doc, book, gap.max(0.) as f64, single, cap, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-40: Andere Häuser des Projekts und die Gebäudefugen.
    fn add_nachbarhaeuser(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, cap: bool) {
        crate::hausgruppe::ansicht::flaechen(doc, book, gap.max(0.) as f64, cap, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-16: Rampen, Schachtwände und Kabinen.
    fn add_erschliessung(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::erschliessung::flaechen(book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-33: Achslinien am Boden.
    fn add_achsen(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::achsen::ansicht::flaechen(book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-42: Wand- und Dachplatten der Hallen, Markierung der Stellplätze.
    fn add_hallenbau(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::halle::flaechen(book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-32: Balkonplatten, Aufbau und Geländer.
    fn add_balkone(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::balkon::flaechen(doc, book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// LAND-10: Rohre und Schächte im Außenbereich.
    fn add_aussenleitungen(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, single: Option<usize>) {
        crate::aussenleitungen::flaechen(doc, book, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-37: Abdichtung, Lichtschächte, Drainage, Schornstein und Feuerstätten.
    fn add_keller(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        let mut neu = |tri: [(Pt, f64); 3], farbe: [u8; 3]| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        };
        crate::keller::flaechen(doc, book, gap.max(0.) as f64, single, &mut neu);
        crate::schornstein::flaechen(doc, book, gap.max(0.) as f64, single, &mut neu);
    }
    /// HEI-03: Rohre und Verteiler der Fußbodenheizung.
    fn add_fussbodenheizung(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::fussbodenheizung::flaechen(doc, book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-15: Bekleidung, Unterkonstruktion, Pfosten und Riegel.
    fn add_fassaden(&mut self, doc: &Doc, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::fassade::ansicht::flaechen(doc, book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
    /// BIM-12: Schichten der mehrschichtigen Decken.
    fn add_decken(&mut self, book: &crate::detail::Book, origin: Pt, gap: f32, single: Option<usize>) {
        crate::platte::decke::ansicht::flaechen(book, gap.max(0.) as f64, single, |tri, farbe| {
            self.volumes.push((tri.map(|(p, z)| V::from(p - origin).z(z as f32)), farbe));
        });
    }
}

// Rand und Fläche bleiben getrennt. Nur echte Polygonkanten erhalten Stirnseiten.
struct Deck {
    outline: Vec<V>,
    /// Treppenlöcher der Platte, seit BIM-27 auch mehrere.
    wells: Vec<[V; 4]>,
    triangles: Vec<[V; 3]>,
    low: f32,
    joint: f32,
    top: f32,
    active: bool,
    roof: bool,
    footprints: Vec<[V; 4]>,
    finish: Option<std::sync::Arc<Vec<boden::Face>>>,
    /// BIM-11: Ränder an Lufträumen und Rücksprüngen. `true` zeigt in die Öffnung.
    luft: Vec<(Vec<V>, bool)>,
    /// BIM-04: Stirnbänder der Holzbalkendecke.
    holz: Option<[(f32, f32, Rgb); 3]>,
    /// Lagen über der Rohdecke von oben nach unten, für den Schnitt.
    aufbau: [(f32, f32, Rgb); 3],
}

impl Deck {
    fn new(
        plate: &crate::gebaeude::Plate,
        origin: Pt,
        elevation: f32,
        active: bool,
        roof: bool,
        loecher: &[(Pt, Pt)],
    ) -> Self {
        let structural = plate.slab as f32;
        let finish = plate.finish as f32;
        let joint = if roof {
            elevation + structural
        } else {
            elevation - finish
        };
        let low = if roof { elevation } else { joint - structural };
        let top = if roof { joint + finish } else { elevation };
        let local = |p: Pt| V::from(p - origin);
        let triangles = crate::platte::mit_loechern(&plate.outline, loecher);
        Self {
            outline: plate.outline.iter().copied().map(local).collect(),
            wells: loecher
                .iter()
                .map(|&(lo, hi)| [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(local))
                .collect(),
            triangles: triangles.into_iter().map(|t| t.map(local)).collect(),
            low,
            joint,
            top,
            active,
            roof,
            footprints: Vec::new(),
            finish: None,
            luft: Vec::new(),
            holz: if roof { None } else { holzdecke::stirn(plate, joint) },
            aufbau: if roof {
                let leer = (top, top, WHITE);
                [(joint, top, [217, 190, 144]), leer, leer]
            } else {
                boden::schichten(plate, top)
            },
        }
    }
}
#[derive(Clone, Copy)]
struct Axis {
    origin: V,
    u: V,
    v: V,
}
impl Axis {
    fn p(self, x: f32, y: f32, z: f32) -> V {
        (self.origin + self.u * x + self.v * y).z(z)
    }
    fn rect(self, x: f32, x1: f32, y: f32, y1: f32, z: f32) -> [V; 4] {
        [
            self.p(x, y, z),
            self.p(x1, y, z),
            self.p(x1, y1, z),
            self.p(x, y1, z),
        ]
    }
    fn brick(self, sc: &mut Scene, x: [f32; 2], y: [f32; 2], z: [f32; 2], color: Rgb) {
        if x[1] > x[0] + 0.0001 && y[1] > y[0] + 0.0001 && z[1] > z[0] + 0.0001 {
            sc.bricks.push(Brick {
                owner: 0,
                skin: color == WHITE,
                massiv: false,
                floor: self.rect(x[0], x[1], y[0], y[1], z[0]),
                top: z[1],
                rise: 0.,
                color,
            });
        }
    }
}

/// Prisma über einem konvexen Grundriss. Die Fläche wird in Vierecke
/// zerlegt, ein übriges Dreieck wiederholt seine letzte Ecke.
fn prism(sc: &mut Scene, pts: &[V], z: [f32; 2], color: Rgb) {
    if pts.len() < 3 || z[1] <= z[0] + 0.0001 {
        return;
    }
    let mut p = pts.to_vec();
    // Gegen den Uhrzeigersinn wie Axis::rect, sonst fehlen Seitenflächen.
    let area: f32 = (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    if area < 0. {
        p.reverse();
    }
    let n = p.len();
    let mut i = 1;
    while i + 1 < n {
        let d = p[if i + 2 < n { i + 2 } else { i + 1 }];
        sc.bricks.push(Brick {
            owner: 0,
            skin: false,
            massiv: false,
            floor: [p[0].z(z[0]), p[i].z(z[0]), p[i + 1].z(z[0]), d.z(z[0])],
            top: z[1],
            rise: 0.,
            color,
        });
        i += 2;
    }
}

/// BIM-16: L- und U-Treppen mit Podest sowie gewendelte Treppen entlang der
/// echten Lauflinie. Auftritte und Podest folgen den Stufenflächen, Setzstufen
/// den Vorderkanten und die Wangen beiden Seitenzügen mit gleichmäßiger
/// Steigung je Auftritt. Gerade Treppen bleiben im bisherigen Weg.
fn form_stairs(sc: &mut Scene, s: &crate::treppe::Stair, origin: Pt, height: f64) {
    let teile = s.abschnitte();
    if s.rises < 2 || teile.is_empty() || height <= 0. {
        return;
    }
    let rise = (height / s.rises as f64) as f32;
    let timber = 0.04_f32.min(rise * 0.48);
    let lage = |p: Pt| V::from(p - origin);
    // Senkrechte auf die Kante a→b, zur Stufenmitte m hin.
    let innen = |a: V, b: V, m: V| {
        let e = b - a;
        let n = e.side() * (1. / e.len().max(0.00001));
        if n.dot(m - a) < 0. { n * -1. } else { n }
    };
    let mut hoch = Vec::with_capacity(teile.len());
    for (j, t) in teile.iter().enumerate() {
        let z = (height * (j + 1) as f64 / s.rises as f64) as f32;
        hoch.push(z);
        let pts: Vec<V> = t.ecken.iter().map(|&p| lage(p)).collect();
        let mitte = pts.iter().fold(V::default(), |a, &b| a + b) * (1. / pts.len().max(1) as f32);
        let dicke = if t.podest {
            (s.art.bauart.laufplatte() as f32).max(timber)
        } else {
            timber
        };
        prism(sc, &pts, [(z - dicke).max(0.), z], STEP);
        // Setzstufe an der Vorderkante, darüber die lesbare Kante.
        let (a, b) = (lage(t.vorne.0), lage(t.vorne.1));
        let n = innen(a, b, mitte) * 0.02;
        prism(sc, &[a, b, b + n, a + n], [(z - rise).max(0.), z - dicke], RISER);
        sc.lines.push(Segment {
            owner: 0,
            a: a.z(z),
            b: b.z(z),
            color: [134, 90, 57],
            weight: 0.91,
        });
        // Wangen beidseits, die Unterkante am Fußboden abgeschnitten.
        for zug in [&t.links, &t.rechts] {
            let gesamt = crate::treppe::form::Abschnitt::laenge(zug) as f32;
            if gesamt < 0.0001 {
                continue;
            }
            let mut weg = 0.;
            for w in zug.windows(2) {
                let (p, q) = (lage(w[0]), lage(w[1]));
                let l = (q - p).len();
                let (f0, f1) = (weg / gesamt, (weg + l) / gesamt);
                weg += l;
                if l < 0.0001 {
                    continue;
                }
                let n = innen(p, q, mitte) * 0.045;
                // Am Podest läuft die Wange waagrecht, eine Steigung über dem
                // Podest, damit sie am Antritt des nächsten Laufs anschließt.
                let unten = |f: f32| {
                    if t.podest {
                        (z - rise - 0.10).max(0.)
                    } else {
                        (z - rise - 0.10 + rise * f).max(0.)
                    }
                };
                let (u0, u1) = (unten(f0), unten(f1));
                let gegen = {
                    let (e, d) = (q - p, n);
                    e.0 * d.1 - e.1 * d.0 < 0.
                };
                let (a, b, c, d) = if gegen {
                    (p + n, q + n, q, p)
                } else {
                    (p, q, q + n, p + n)
                };
                sc.bricks.push(Brick {
                    owner: 0,
                    skin: false,
                    massiv: false,
                    floor: [a.z(u0), b.z(u1), c.z(u1), d.z(u0)],
                    top: if t.podest { z + rise } else { z + rise * f1 },
                    rise: if t.podest { 0. } else { rise * (f1 - f0) },
                    color: STRINGER,
                });
            }
        }
    }
    // Letzte Steigung bis zur Oberkante des Austritts.
    if let Some(t) = teile.last() {
        let (a, b) = (lage(t.hinten.0), lage(t.hinten.1));
        let m = t.ecken.iter().fold(V::default(), |s, &p| s + lage(p)) * (1. / t.ecken.len().max(1) as f32);
        let n = innen(a, b, m) * -0.02;
        prism(sc, &[a, b, b + n, a + n], [height as f32 - rise, height as f32], RISER);
    }
    // Gewendelte Treppen: Pfosten an der Innenecke, wo die Keilstufen enden.
    if !s.art.form.podest() {
        for c in s.linie().innenecken() {
            let oben = teile
                .iter()
                .zip(&hoch)
                .filter(|(t, _)| t.ecken.iter().any(|p| p.dist(c) < 0.001))
                .map(|(_, z)| *z)
                .fold(0_f32, f32::max);
            if oben > 0. {
                let m = lage(c);
                let r = 0.05;
                let pts = [
                    V(m.0 - r, m.1 - r, 0.),
                    V(m.0 + r, m.1 - r, 0.),
                    V(m.0 + r, m.1 + r, 0.),
                    V(m.0 - r, m.1 + r, 0.),
                ];
                prism(sc, &pts, [0., oben + rise], STRINGER);
            }
        }
    }
}

// Die Treppe wird in den lokalen Höhen des unteren Geschosses aufgebaut.
// Erst add_level versetzt alles gemeinsam, auch in der Explosionsansicht.
fn stairs(sc: &mut Scene, s: &crate::treppe::Stair, origin: Pt, height: f64) {
    if !s.gerade() {
        form_stairs(sc, s, origin, height);
        return;
    }
    let path = V::from(s.end - s.start);
    let length = path.len();
    if s.rises < 2 || length < 0.001 || height <= 0. {
        return;
    }
    let u = path * (1. / length);
    let ax = Axis {
        origin: V::from(s.start - origin),
        u,
        v: u.side(),
    };
    let half = s.width as f32 * 0.5;
    let rise = (height / s.rises as f64) as f32;
    let run = length / (s.rises - 1) as f32;
    let timber = 0.04_f32.min(rise * 0.48);
    let xy = Axis {
        origin: V::default(),
        u: V(1., 0., 0.),
        v: V(0., 1., 0.),
    };
    for j in 0..s.rises - 1 {
        let (lo, hi) = s.tread(j);
        let (lo, hi) = (V::from(lo - origin), V::from(hi - origin));
        let z = (height * (j + 1) as f64 / s.rises as f64) as f32;
        let x = run * j as f32;
        xy.brick(sc, [lo.0, hi.0], [lo.1, hi.1], [z - timber, z], STEP);
        ax.brick(
            sc,
            [x, x + 0.02],
            [-half, half],
            [(z - rise).max(0.), z - timber],
            RISER,
        );
        // Die Vorderkante bleibt auch im senkrechten Blick durch das Loch lesbar.
        sc.lines.push(Segment {
            owner: 0,
            a: ax.p(x, -half, z),
            b: ax.p(x, half, z),
            color: [134, 90, 57],
            weight: 0.91,
        });
    }
    // Letzte Steigung bis zur Oberkante des Austritts, ohne zusätzlichen Auftritt.
    ax.brick(
        sc,
        [length - 0.02, length],
        [-half, half],
        [height as f32 - rise, height as f32],
        RISER,
    );

    // Seitliche Wangen mit schräger Ober- und Unterkante. Die Unterseite
    // wird am fertigen Fußboden abgeschnitten, statt in die Platte zu ragen.
    let slope = rise / run;
    let toe = (0.10 / slope).min(length);
    for (x0, x1) in [(0., toe), (toe, length)] {
        if x1 <= x0 + 0.0001 {
            continue;
        }
        for (y0, y1) in [(-half, -half + 0.045), (half - 0.045, half)] {
            let mut floor = ax.rect(x0, x1, y0, y1, (x0 * slope - 0.10).max(0.));
            let underside = (x1 * slope - 0.10).max(0.);
            floor[1].2 = underside;
            floor[2].2 = underside;
            sc.bricks.push(Brick {
                owner: 0,
                skin: false,
                massiv: false,
                floor,
                top: rise + x1 * slope,
                rise: (x1 - x0) * slope,
                color: STRINGER,
            });
        }
    }
}

/// Die Zeichnungsgeometrie bleibt vollständig. Nur der GPU-Pfad darf mehrere
/// Teilkörper einer Öffnung in einer gemeinsamen Vorlage zusammenfassen.
#[derive(Clone, Copy)]
struct Part {
    from: u32,
    to: u32,
    id: u32,
    axis: [f32; 2],
    key: u64,
}
impl Part {
    fn solid<'a>(&self, s: &'a Scene) -> &'a [Brick] {
        &s.bricks[self.from as usize..self.to as usize]
    }
    fn valid(&self) -> bool {
        (self.axis[0].hypot(self.axis[1]) - 1.).abs() < 1e-4
    }
}
struct Cutout {
    reversed: bool,
    lo: f32,
    hi: f32,
    base: f32,
    head: f32,
    kind: Kind,
    picked: bool,
    /// BIM-39: Tür mit gläsernem Blatt.
    glas: bool,
}
impl Cutout {
    fn build(
        &self,
        sc: &mut Scene,
        mut ax: Axis,
        half: f32,
        position: Option<crate::schichten::Rahmen>,
    ) {
        let gap = position.map_or(0., |p| p.fuge as f32);
        let offset = position.map_or(0., |p| p.mitte as f32);
        let projection = position.map_or(0.036, |p| p.vorsprung as f32);
        ax.origin = ax.origin + ax.v * offset;
        let (lo, hi, z, h) = (
            self.lo + gap,
            self.hi - gap,
            // DET-05: unten und oben mit ihrer eigenen Fuge.
            self.base + position.map_or(0., |p| p.unten as f32),
            self.head - position.map_or(0., |p| p.oben as f32),
        );
        let win = self.kind == Kind::Window;
        let frame = if self.picked {
            PETROL
        } else if win {
            METAL
        } else {
            [161, 115, 77]
        };
        let division = position.and_then(|p| p.division);
        let f = division.map_or(0.065_f32.min((hi - lo) * 0.20).min((h - z) * 0.19), |p| {
            p.rim as f32
        });
        let y = position.map_or(half.min(0.055), |p| p.halb as f32);
        let a = lo + f;
        let b = hi - f;
        let c = if win { z + f } else { z };
        let d = h - f;
        for span in [[lo, a], [b, hi]] {
            ax.brick(sc, span, [-y, y], [z, h], frame);
        }
        ax.brick(sc, [a, b], [-y, y], [d, h], frame);
        if win {
            ax.brick(sc, [a, b], [-y, y], [z, c], frame);
            if self.base + gap > 0.04 && z > self.base && position.is_some() {
                let edge = position.map_or(gap, |p| p.abschluss as f32);
                ax.brick(
                    sc,
                    [self.lo + edge, self.hi - edge],
                    [-half - projection - offset, half + 0.036 - offset],
                    [self.base, z],
                    [218, 223, 224],
                );
            } else if z > 0.04 && position.is_none() {
                ax.brick(
                    sc,
                    [lo, hi],
                    [-half - projection, -half],
                    [z - 0.035, z],
                    [218, 223, 224],
                );
            }
            if let Some(q) = division {
                let x = lo + q.from_frame as f32;
                let half = q.post as f32 * 0.5;
                ax.brick(sc, [x - half, x + half], [-y, y], [c, d], frame);
                for (a, b) in [(a, x - half), (x + half, b)] {
                    sc.panes.push(Pane {
                        owner: 0,
                        corners: [
                            ax.p(a, 0., c),
                            ax.p(b, 0., c),
                            ax.p(b, 0., d),
                            ax.p(a, 0., d),
                        ],
                        selected: self.picked,
                    })
                }
            } else {
                let panes = (((hi - lo) / 1.30).ceil() as usize).clamp(1, 20);
                for j in 1..panes {
                    let x = a + (b - a) * j as f32 / panes as f32;
                    ax.brick(sc, [x - f * 0.43, x + f * 0.43], [-y, y], [c, d], frame);
                }
                sc.panes.push(Pane {
                    owner: 0,
                    corners: [
                        ax.p(a, 0., c),
                        ax.p(b, 0., c),
                        ax.p(b, 0., d),
                        ax.p(a, 0., d),
                    ],
                    selected: self.picked,
                });
            }
        } else if self.glas {
            // BIM-39: Glasblatt der Trennwand mit Griff, ohne Holzfüllung.
            sc.panes.push(Pane {
                owner: 0,
                corners: [ax.p(a, 0., c), ax.p(b, 0., c), ax.p(b, 0., d), ax.p(a, 0., d)],
                selected: self.picked,
            });
            let x = if self.reversed { a + (b - a) * 0.08 } else { b - (b - a) * 0.08 };
            let h = c + (d - c).min(2.) * 0.49;
            ax.brick(sc, [x - 0.012, x + 0.012], [-0.05, 0.05], [h - 0.15, h + 0.15], frame);
        } else {
            let face = if self.picked { [87, 196, 202] } else { OAK };
            let t = half.min(0.024);
            ax.brick(sc, [a, b], [-t, t], [c, d], face);
            for side in [-1., 1.] {
                let v = side * (t + 0.001);
                for i in 1..5 {
                    let x = a + (b - a) * i as f32 / 5.;
                    sc.lines.push(Segment {
                        owner: 0,
                        a: ax.p(x, v, c),
                        b: ax.p(x, v, d),
                        color: mix(face, DARK, 0.17),
                        weight: 0.72,
                    });
                }
                let near = v + side * 0.04;
                let x = if self.reversed {
                    a + (b - a) * 0.10
                } else {
                    b - (b - a) * 0.10
                };
                let h = c + (d - c).min(2.) * 0.49;
                ax.brick(
                    sc,
                    [x - 0.018, x + 0.018],
                    [v.min(near), v.max(near)],
                    [h - 0.025, h + 0.025],
                    DARK,
                );
                ax.brick(
                    sc,
                    if self.reversed {
                        [x - 0.02, x + (b - a).min(0.74) * 0.18]
                    } else {
                        [x - (b - a).min(0.74) * 0.18, x + 0.02]
                    },
                    [near - 0.012, near + 0.012],
                    [h - 0.014, h + 0.014],
                    DARK,
                );
            }
        }
    }
}

fn wall(
    sc: &mut Scene,
    wall: &Item,
    openings: &[&Item],
    origin: Pt,
    selected: Option<u32>,
    schichten: &crate::schichten::Wand,
) {
    use crate::schichten::Lage;
    let a = V::from(wall.a - origin);
    let b = V::from(wall.b - origin);
    let length = (b - a).len();
    let begin = sc.clock();
    if length < 0.0001 {
        return;
    }
    let u = (b - a) * (1. / length);
    let ax = Axis {
        origin: a,
        u,
        v: u.side(),
    };
    let half = (wall.thick as f32 * 0.5).max(0.0005);
    let h = (wall.height as f32).max(0.001);
    sc.plans.push(ax.rect(0., length, -half, half, 0.));
    for t in &schichten.teile {
        // BIM-39: Glas der Trennwand als durchsichtige Fläche.
        if t.lage == Lage::Glas {
            let e = |i: usize, j: usize, z: f64| V::from((t.polygon[i] + t.polygon[j]) * 0.5 - origin).z(z as f32);
            sc.panes.push(Pane {
                owner: wall.id,
                corners: [e(0, 3, t.unten), e(1, 2, t.unten), e(1, 2, t.oben), e(0, 3, t.oben)],
                selected: selected == Some(wall.id),
            });
            continue;
        }
        let color = match t.lage {
            Lage::Aussen | Lage::Massiv => WHITE,
            Lage::Innen => [247, 248, 244],
            Lage::Kern | Lage::Randfuss => [164, 180, 189],
            Lage::Sturz => [198, 137, 69],
            Lage::Glas | Lage::Profil => [72, 84, 94], // BIM-39
            Lage::Daemmung => [230, 199, 139],
            Lage::Randbeton => [155, 166, 175],
            Lage::Randholz => holzdecke::HOLZ, // BIM-04
            Lage::Randdaemmung => [212, 184, 139],
            Lage::Randputz => {
                // BIM-13: Im eingeschossigen Haus trägt dieselbe Wand Sockel
                // und Dachrand. Grau ist nur der Sockel unter dem Fußboden.
                if schichten.sockel && t.unten < 0. {
                    [187, 197, 196]
                } else {
                    WHITE
                }
            }
        };
        sc.bricks.push(Brick {
            owner: wall.id,
            skin: true,
            massiv: t.lage == Lage::Massiv && selected != Some(wall.id),
            floor: t.polygon.map(|p| V::from(p - origin).z(t.unten as f32)),
            top: t.oben as f32,
            rise: 0.,
            color: if selected == Some(wall.id) {
                mix(color, PETROL, 0.64)
            } else {
                color
            },
        });
    }
    for o in openings {
        let x = V::from(o.a - wall.a).dot(u);
        let y = V::from(o.b - wall.a).dot(u);
        let lo = x.min(y).max(0.);
        let hi = x.max(y).min(length);
        let base = (o.sill as f32).max(0.);
        let head = (base + o.height as f32).min(h);
        if hi - lo > 0.0001 && head - base > 0.0001 {
            let start = sc.bricks.len() as u32;
            let lines = sc.lines.len();
            let glass = sc.panes.len();
            let frame = schichten.rahmen.get(&o.id).copied();
            Cutout {
                reversed: x > y,
                lo,
                hi,
                base,
                head,
                kind: o.kind,
                picked: selected == Some(o.id),
                glas: schichten.glastueren.contains(&o.id),
            }
            .build(sc, ax, half, frame);
            for b in &mut sc.bricks[start as usize..] {
                b.owner = o.id
            }
            for m in &mut sc.lines[lines..] {
                m.owner = o.id
            }
            for g in &mut sc.panes[glass..] {
                g.owner = o.id
            }
            if selected != Some(o.id) && sc.bricks.len() > start as usize {
                sc.parts.push(Part {
                    id: o.id,
                    from: start,
                    to: sc.bricks.len() as u32,
                    axis: [u.0, u.1],
                    key: gpu::instanzen::aperture(o, half, frame)
                        ^ if x > y && o.kind == Kind::Door {
                            1 << 63
                        } else {
                            0
                        }
                        ^ if schichten.glastueren.contains(&o.id) { 1 << 62 } else { 0 }, // BIM-39
                });
            }
        }
    }
    if !openings.is_empty() {
        sc.close_wall(wall.id, begin)
    }
}
/// BIM-10: Führt die Teile einer Wand, sie beginnen bei `ab`, bis an ihre schräge
/// Oberkante, etwa unter einer Dachfläche. Quer zur Wand bleibt jedes Teil
/// waagerecht und endet an seiner niedrigeren Seite, damit nichts durch das
/// Dach ragt. Gebogene und geneigte Wände haben keine ebenen Teile.
fn wandkopf(sc: &mut Scene, ab: usize, book: &crate::detail::Book, w: &Item, origin: Pt) {
    let Some(p) = book.volumes.forms.0.get(&w.id) else { return };
    if (p.head.is_none() && p.end_height.is_none()) || !p.straight() || p.lean != 0. {
        return;
    }
    let Ok(form) = p.am_dach(book, w, &[]) else { return };
    let len = w.a.dist(w.b);
    let t = (w.b - w.a) * len.recip();
    let oben = |c: V| {
        let d = Pt::new(c.0 as f64, c.1 as f64) + origin - w.a;
        let (s, q) = (d.x * t.x + d.y * t.y, d.y * t.x - d.x * t.y);
        form.top(s, q / w.thick + 0.5) as f32
    };
    for b in &mut sc.bricks[ab..] {
        // Im schnellen Erstbild haben Wandteile noch keine Nummer.
        if ![w.id, 0].contains(&b.owner) || (b.top - w.height as f32).abs() > 1e-3 {
            continue;
        }
        let [p0, p1, p2, p3] = b.floor;
        let von = oben(p0).min(oben(p3)).max(p0.2);
        let bis = oben(p1).min(oben(p2)).max(p1.2);
        b.top = bis;
        b.rise = bis - von;
    }
}
fn drawing_origin(doc: &Doc) -> Pt {
    // Vor der Konvertierung nach f32 auf ein lokales ganzzahliges Raster
    // beziehen. Millimeter bleiben so auch bei großen Weltkoordinaten erhalten.
    doc.items
        .iter()
        .find(|i| i.kind != Kind::Dim)
        .map(|i| Pt::new(i.a.x.round(), i.a.y.round()))
        .unwrap_or_default()
}
fn scene(doc: &Doc, selected: Option<u32>) -> Scene {
    scene_at(
        doc,
        selected,
        drawing_origin(doc),
        &crate::detail::Book::default(),
    )
}
fn scene_at(doc: &Doc, selected: Option<u32>, origin: Pt, book: &crate::detail::Book) -> Scene {
    let mut sc = Scene::default();
    let layers = crate::schichten::modell(doc, book);
    let mut openings: HashMap<u32, Vec<&Item>> = HashMap::new();
    for o in doc
        .items
        .iter()
        .filter(|o| matches!(o.kind, Kind::Window | Kind::Door))
    {
        openings.entry(o.host).or_default().push(o);
    }
    let ceiling = doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .map(|i| i.height as f32)
        .fold(0., f32::max);
    for o in &doc.items {
        let picked = Some(o.id) == selected;
        let color = if picked { PETROL } else { DARK };
        let weight = if picked { 3. } else { 1.65 };
        let a = V::from(o.a - origin).z(0.008);
        let b = V::from(o.b - origin).z(0.008);
        match o.kind {
            Kind::Wall => {
                if let Some(w) = layers.get(&o.id) {
                    let holes = openings.get(&o.id).map(Vec::as_slice).unwrap_or_default();
                    if wandform::zeichnen(&mut sc, o, holes, w, origin, selected) {
                        continue; // BIM-46
                    }
                    let ab = sc.bricks.len();
                    wall(
                        &mut sc,
                        o,
                        holes,
                        origin,
                        selected,
                        w,
                    );
                    wandkopf(&mut sc, ab, book, o, origin);
                }
            }
            Kind::Line => sc.lines.push(Segment {
                owner: o.id,
                a,
                b,
                color,
                weight,
            }),
            Kind::Circle => {
                let r = (b - a).len();
                let mut prev = a + V(r, 0., 0.);
                for i in 1..=192 {
                    let (s, c) = (std::f32::consts::TAU * i as f32 / 192.).sin_cos();
                    let p = a + V(r * c, r * s, 0.);
                    sc.lines.push(Segment {
                        owner: o.id,
                        a: prev,
                        b: p,
                        color,
                        weight,
                    });
                    prev = p;
                }
            }
            Kind::Light | Kind::Air => {
                sc.marker_ids.push(o.id);
                sc.markers
                    .push((a.z((ceiling - 0.08).max(0.06)), o.kind, picked))
            }
            Kind::Door | Kind::Window | Kind::Dim => {}
        }
    }
    sc
}

impl Scene {
    /// BIM-48: Nimmt die freien Dreiecke eines ausgeblendeten Bauteils heraus.
    fn ohne_freie(&mut self, id: u32) {
        while let Some(i) = self.freie.iter().position(|f| f.0 == id) {
            let weg = self.freie.remove(i).1;
            let n = weg.len();
            let nach = weg.end;
            self.volumes.drain(weg);
            let spaeter = self.freie.iter_mut().map(|f| &mut f.1).chain(self.cabinets.iter_mut().map(|c| &mut c.1));
            for r in spaeter.filter(|r| r.start >= nach) {
                *r = r.start - n..r.end - n;
            }
        }
    }
    fn add_level(&mut self, mut floor: Scene, mut deck: Deck, exploded: bool) {
        let offset = V(0., 0., deck.top);
        for brick in &mut floor.bricks {
            brick.floor = brick.floor.map(|p| p + offset);
            brick.top += deck.top;
            if exploded && !deck.active && brick.color == WHITE {
                brick.color = [210, 223, 230];
            }
        }
        for pane in &mut floor.panes {
            pane.corners = pane.corners.map(|p| p + offset);
        }
        for line in &mut floor.lines {
            line.a = line.a + offset;
            line.b = line.b + offset;
        }
        for (pt, _, _) in &mut floor.markers {
            *pt = *pt + offset;
        }
        // BIM-46: Geneigte Wände liegen als freie Dreiecke im Geschoss.
        let vorher = self.volumes.len();
        self.freie.extend(floor.freie.drain(..).map(|(id, r)| (id, r.start + vorher..r.end + vorher)));
        self.volumes
            .extend(floor.volumes.drain(..).map(|(tri, farbe)| (tri.map(|p| p + offset), farbe)));
        let starts = self.clock();
        self.walls
            .extend(floor.walls.into_iter().map(|w| w.lift(starts)));
        let offset = self.bricks.len() as u32;
        self.parts
            .extend(floor.parts.into_iter().map(|mut binding| {
                binding.from += offset;
                binding.to += offset;
                binding
            }));
        self.bricks.append(&mut floor.bricks);
        self.lines.append(&mut floor.lines);
        self.markers.append(&mut floor.markers);
        self.marker_ids.append(&mut floor.marker_ids);
        self.panes.append(&mut floor.panes);
        deck.footprints = floor.plans;
        self.decks.push(deck);
    }
}

#[cfg(test)]
fn building_scene(
    doc: &Doc,
    house: &crate::gebaeude::House,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
) -> Scene {
    building_scene_with_book(
        doc,
        house,
        selected,
        explode,
        cap,
        &crate::detail::Book::default(),
    )
}
fn building_scene_with_book(
    doc: &Doc,
    house: &crate::gebaeude::House,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
    book: &crate::detail::Book,
) -> Scene {
    storey_scene(doc, house, selected, explode, cap, book, false, scene_at)
}
fn storey_scene(
    doc: &Doc,
    house: &crate::gebaeude::House,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
    book: &crate::detail::Book,
    single: bool,
    content_at: fn(&Doc, Option<u32>, Pt, &crate::detail::Book) -> Scene,
) -> Scene {
    let sicht = if single { Ebenenwahl::Aktive } else { Ebenenwahl::Alle };
    geschoss_szene(doc, house, selected, explode, cap, book, sicht, content_at)
}

enum Ebenenwahl {
    Alle,
    Aktive,
    /// Nur im neuen Skizzenhaus. Der Keller hat dort Wände, Türen und
    /// eine Geschossplatte, aber keine unabhängigen Anbauten oder Leitungen.
    AbErdgeschoss,
}

fn geschoss_szene(
    doc: &Doc,
    house: &crate::gebaeude::House,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
    book: &crate::detail::Book,
    sicht: Ebenenwahl,
    content_at: fn(&Doc, Option<u32>, Pt, &crate::detail::Book) -> Scene,
) -> Scene {
    let single = matches!(sicht, Ebenenwahl::Aktive);
    let erste = match sicht {
        Ebenenwahl::AbErdgeschoss if house.datum.ground < house.levels.len() => house.datum.ground,
        _ => 0,
    };
    let Some(last) = house.levels.last() else {
        return scene(doc, selected);
    };
    // Ein gemeinsamer lokaler Ursprung verhindert Rundungsfehler und bewahrt
    // Rücksprünge, auch wenn jedes Geschoss an einer anderen Wand beginnt.
    let origin = house
        .levels
        .iter()
        .find_map(|f| f.plate.outline.first().copied())
        .map(|p| Pt::new(p.x.round(), p.y.round()))
        .unwrap_or_else(|| drawing_origin(doc));
    let gap = explode.max(0.);
    let mut result = Scene::default();
    if !single {
        result.add_volumes(book, origin, gap, cap);
        result.add_oeffnungen(doc, book, origin, gap, None); // BIM-14
        result.add_ausbau(doc, book, origin, gap, None); // BIM-17
        result.add_fassaden(doc, book, origin, gap, None); // BIM-15
        result.add_erschliessung(book, origin, gap, None); // BIM-16
        result.add_achsen(book, origin, gap, None); // BIM-33
        result.add_vorbauten(doc, book, origin, gap, None, cap); // BIM-38
        result.add_nachbarhaeuser(doc, book, origin, gap, cap); // BIM-40
        result.add_hallenbau(book, origin, gap, None); // BIM-42
        result.add_balkone(doc, book, origin, gap, None); // BIM-32
        result.add_aussenleitungen(doc, book, origin, None); // LAND-10
        result.add_keller(doc, book, origin, gap, None); // BIM-37
        result.add_fussbodenheizung(doc, book, origin, gap, None); // HEI-03
        if cap {
            result.add_dachwaende(doc, book, origin, gap); // BIM-13
            result.add_dachrand(doc, book, origin, gap); // BIM-13
            result.add_solar(book, origin, gap); // BIM-22
            result.add_dacheinbauten(book, origin, gap); // BIM-24
            result.add_dachsicherheit(book, origin, gap); // BIM-26
        }
    } else {
        let ix = house.active;
        result.add_pipes(book,origin,gap,Some(ix));
        let z = house.z(ix) + gap as f64 * ix as f64;
        for (index,item) in book.volumes.furniture.iter().enumerate().filter(|(_,v)| v.ix(book) == Some(ix)) {
            let first=result.volumes.len();
            for face in item.mesh(z) {
                let tri = face.points.map(|(p, z)| V::from(p - origin).z(z as f32));
                result.volumes.push((tri, face.color));
            }
            if item.library_item(){result.cabinets.push((index,first..result.volumes.len()));}
        }
        let varianten = book.blender.flaechen(book, gap as f64, Some(house.active)); // CAD-12
        for face in book.solids.mesh(book, gap as f64, Some(house.active)).into_iter().chain(varianten) {
            let tri = face.points.map(|(p, z)| V::from(p - origin).z(z as f32));
            result.volumes.push((tri, face.color))
        }
        result.add_decken(book, origin, gap, Some(ix));
        result.add_tragwerk(book, origin, gap, Some(ix));
        result.add_oeffnungen(doc, book, origin, gap, Some(ix)); // BIM-14
        result.add_ausbau(doc, book, origin, gap, Some(ix)); // BIM-17
        result.add_fassaden(doc, book, origin, gap, Some(ix)); // BIM-15
        result.add_erschliessung(book, origin, gap, Some(ix)); // BIM-16
        result.add_achsen(book, origin, gap, Some(ix)); // BIM-33
        result.add_vorbauten(doc, book, origin, gap, Some(ix), cap); // BIM-38
        result.add_hallenbau(book, origin, gap, Some(ix)); // BIM-42
        result.add_balkone(doc, book, origin, gap, Some(ix)); // BIM-32
        result.add_aussenleitungen(doc, book, origin, Some(ix)); // LAND-10
        result.add_keller(doc, book, origin, gap, Some(ix)); // BIM-37
        result.add_fussbodenheizung(doc, book, origin, gap, Some(ix)); // HEI-03
    }
    for (ix, floor) in house.levels.iter().enumerate() {
        if ix < erste || (single && ix != house.active) {
            continue;
        }
        let z = house.z(ix) as f32 + gap * ix as f32;
        let loecher = house.loecher(ix);
        let mut deck = Deck::new(&floor.plate, origin, z, ix == house.active, false, &loecher);
        let mut content = content_at(house.doc(doc, ix), selected, origin, book);
        holzdecke::balken(&mut content, &floor.plate, origin, &crate::platte::balken::im_geschoss(house, book, ix)); // BIM-04
        // Das grobe Erstbild enthält noch keine Schichtstöße.
        if !content.plans.is_empty() {
            deck.finish = crate::platte::boden::layout(house.doc(doc, ix), book, &floor.plate, &loecher)
                .map(|layout| {
                    let parts = crate::platte::boden::belag::split(house.doc(doc, ix), book, ix, &layout.floor);
                    std::sync::Arc::new(boden::mesh(layout, origin, &floor.plate, z, parts))
                });
        }
        // BIM-11: Lufträume und Rücksprünge öffnen auch die Geschossplatte.
        deck.oeffnen(&floor.plate, origin, &loecher, &crate::teilgeschoss::platte::loecher(book, ix));
        if ix + 1 < house.levels.len() {
            for s in house.laeufe(ix) {
                // BIM-16: Steighöhe, auch bis zu einem Teilgeschoss.
                stairs(&mut content, s, origin, s.height(house));
            }
        }
        result.add_level(content, deck, gap > 0.);
    }
    if cap && !single {
        let count = house.levels.len();
        let height = (house.z(count - 1) + last.clear) as f32 + gap * count as f32;
        let mut deck = Deck::new(&house.roof, origin, height, false, true, &[]);
        deck.oeffnen(&house.roof, origin, &[], &crate::dacheinbau::platte::ringe(book)); // BIM-24
        result.decks.push(deck);
    }
    result
}

// CAD lässt die Y-Achse nach unten zeigen. Die vorhandenen Blickwinkel und
// gespeicherten Ansichten bleiben erhalten. Nur die Kamerabasis spiegelt Y.
struct Camera(ansicht3d::Camera);
impl std::ops::Deref for Camera {
    type Target = ansicht3d::Camera;
    fn deref(&self) -> &Self::Target { &self.0 }
}
impl std::ops::DerefMut for Camera {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}
impl Camera {
    fn new(sc: &Scene, yaw: f32, pitch: f32, w: usize, h: usize) -> Self {
        let punkte = sc.eigene().iter().flat_map(|(tri, _)| *tri)
            .chain(sc.bricks.iter().flat_map(|b| b.floor.into_iter().chain(b.upper())))
            .chain(sc.decks.iter().flat_map(|d|
                d.outline.iter().flat_map(|p| [p.z(d.low),p.z(d.top)])))
            .chain(sc.lines.iter().flat_map(|s| [s.a, s.b]))
            .chain(sc.markers.iter().map(|(p, _, _)| *p));
        Self(ansicht3d::Camera::aus_punkten(punkte, -yaw, pitch.clamp(0.06, std::f32::consts::FRAC_PI_2),
            w, h, ansicht3d::Herkunft::PlanYAbwaerts))
    }
}
// Nur Boden und Schatten benötigen eine weiche Abtastung. Ihre Karten werden
// daher in einer niedrigeren Auflösung erzeugt als die z-gepufferten Bauteile.
struct Ground {
    w: usize,
    stride: usize,
    level: f32,
    room: Vec<u8>,
    sun: Vec<u8>,
    contact: Vec<u8>,
}
fn soften(values: &mut [u8], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; values.len()];
    let d = (2 * r + 1) as u32;
    for y in 0..h {
        let a = y * w;
        let mut sum: u32 = values[a..a + (r + 1).min(w)]
            .iter()
            .map(|&v| v as u32)
            .sum();
        for x in 0..w {
            tmp[a + x] = (sum / d) as u8;
            if x + r + 1 < w {
                sum += values[a + x + r + 1] as u32;
            }
            if x >= r {
                sum -= values[a + x - r] as u32;
            }
        }
    }
    for x in 0..w {
        let mut sum: u32 = (0..(r + 1).min(h)).map(|k| tmp[x + k * w] as u32).sum();
        for y in 0..h {
            values[y * w + x] = (sum / d) as u8;
            if y + r + 1 < h {
                sum += tmp[(y + r + 1) * w + x] as u32;
            }
            if y >= r {
                sum -= tmp[(y - r) * w + x] as u32;
            }
        }
    }
}
impl Ground {
    fn new(cam: &Camera, sc: &Scene, w: usize, h: usize, ss: usize) -> Self {
        let stride = ss;
        let (w, h) = (w / stride, h / stride);
        let level = sc.decks.first().map_or(0., |deck| deck.low);
        let to_ground = |p: V| cam.project(p.z(level)) * (1. / stride as f32);
        let mut room = vec![0u8; w * h];
        let mut sun = vec![0u8; w * h];
        let mut contact = vec![0u8; w * h];
        for q in &sc.plans {
            spans(q.map(to_ground), w, h, |y, a, b| {
                room[y * w + a..y * w + b].fill(1)
            });
        }
        // Die vom Rand aus erreichbare Fläche ist Außenraum. Im Grundriss
        // offene Wandzüge werden nicht stillschweigend mit Böden geschlossen.
        if !sc.plans.is_empty() {
            let mut queue = vec![0usize];
            room[0] = 2;
            while let Some(i) = queue.pop() {
                let mut visit = |n: usize| {
                    if room[n] == 0 {
                        room[n] = 2;
                        queue.push(n);
                    }
                };
                if i % w != 0 {
                    visit(i - 1);
                }
                if i % w + 1 < w {
                    visit(i + 1);
                }
                if i >= w {
                    visit(i - w);
                }
                if i + w < w * h {
                    visit(i + w);
                }
            }
        } else {
            room.fill(2);
        }
        // Die Schattierung der Bodenfläche bleibt beim Auseinanderziehen
        // der Ebenen am Gebäude. Die oberen Etagen schweben im Explosionsbild.
        if let Some(deck) = sc.decks.first() {
            for &[a, b, c] in &deck.triangles {
                let q = [a, b, c, c];
                spans(q.map(to_ground), w, h, |y, l, r| {
                    contact[y * w + l..y * w + r].fill(255)
                });
                let shadow = q.map(|p| to_ground(p + V(0.42, -0.56, 0.)));
                spans(shadow, w, h, |y, l, r| sun[y * w + l..y * w + r].fill(255));
            }
        }
        let cast = |p: V| to_ground(p + V(0.35, -0.46, 0.) * (p.2 - level));
        for b in &sc.bricks {
            if let Some(base) = sc.decks.first() {
                if b.floor[0].2 > base.top + 0.01 {
                    continue;
                }
            }
            if b.floor[0].2 <= level + 0.01 {
                spans(b.floor.map(to_ground), w, h, |y, l, r| {
                    contact[y * w + l..y * w + r].fill(255)
                });
            }
            let low = b.floor.map(cast);
            let high = b.upper().map(cast);
            let mut mask =
                |q: [V; 4]| spans(q, w, h, |y, l, r| sun[y * w + l..y * w + r].fill(255));
            mask(low);
            mask(high);
            for k in 0..4 {
                let n = (k + 1) % 4;
                mask([low[k], low[n], high[n], high[k]]);
            }
        }
        let r = (cam.scale / stride as f32 * 0.06).round().clamp(1., 9.) as usize;
        if !sc.bricks.is_empty() || !sc.decks.is_empty() {
            soften(&mut sun, w, h, r);
            soften(&mut sun, w, h, r);
            soften(&mut contact, w, h, 3 * r);
        }
        Self {
            w,
            stride,
            level,
            room,
            sun,
            contact,
        }
    }
    fn rgb(&self, x: usize, y: usize, height: usize, cam: &Camera) -> Rgb {
        let i = (y / self.stride) * self.w + x / self.stride;
        let dh = self.contact[i] as f32 / 255.;
        let shadow = self.sun[i] as f32 / 255.;
        let base = if self.room[i] != 2 {
            [238, 232, 218]
        } else {
            let u = (x as f32 + 0.5 - cam.ox) / cam.scale;
            let v = (y as f32 + 0.5 - cam.oy - self.level * cam.down.2 * cam.scale)
                / (cam.scale * cam.eye.2);
            let xw = cam.right.0 * u - cam.right.1 * v;
            let yw = cam.right.1 * u + cam.right.0 * v;
            let d = (xw - xw.round()).abs().min((yw - yw.round()).abs()) * cam.scale * cam.eye.2;
            let intensity = if cam.scale * cam.eye.2 < 6. {
                0.
            } else {
                (1. - d / self.stride as f32).clamp(0., 1.)
            };
            let bg = mix([229, 236, 241], [248, 250, 251], y as f32 / height as f32);
            mix(bg, [143, 165, 180], intensity * 0.21)
        };
        mix(base, [47, 72, 93], 0.21 * shadow + 0.53 * dh)
    }
}

struct Canvas {
    clip_overlays: bool,
    raster: ansicht3d::Canvas,
}
impl std::ops::Deref for Canvas {
    type Target = ansicht3d::Canvas;
    fn deref(&self) -> &Self::Target { &self.raster }
}
impl std::ops::DerefMut for Canvas {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.raster }
}
impl Canvas {
    fn new(w: usize, h: usize, ss: usize, cam: &Camera, ground: &Ground) -> Self {
        let mut color = Vec::with_capacity(w * h);
        for y in (0..h).step_by(ss) {
            for x in (0..w).step_by(ss) {
                let c = ground.rgb(x, y, h, cam);
                color.push(c);
                if ss == 2 {
                    color.push(c);
                }
            }
            if ss == 2 {
                color.extend_from_within(color.len() - w..);
            }
        }
        Self::hintergrund(w, h, ss, cam, color)
    }
    fn hintergrund(w: usize, h: usize, ss: usize, cam: &Camera, color: Vec<Rgb>) -> Self {
        Self {
            clip_overlays: true,
            raster: ansicht3d::Canvas::mit_hintergrund(w, h, ss, cam, color),
        }
    }
    fn face(&mut self, q: [V; 4], color: Rgb, normal: u8, glass: bool) {
        if glass {
            self.raster.glas(q, color);
        } else {
            self.raster.face(q, color, normal, 0);
        }
    }
    fn deck(&mut self, d: &Deck, cam: &Camera) {
        if d.triangles.is_empty() || d.outline.len() < 3 {
            return;
        }
        let (surface, concrete, trim) = if d.roof {
            ([164, 184, 194], [104, 128, 144], [71, 97, 114])
        } else if d.active {
            ([241, 232, 212], [88, 155, 167], PETROL)
        } else {
            ([232, 231, 222], [146, 166, 178], [185, 193, 192])
        };
        // Ein einziges Flächennormal für alle Dreiecke verhindert sichtbare
        // Diagonalen bei der nachfolgenden Kantenerkennung im Tiefenpuffer.
        if let Some(faces) = &d.finish {
            for face in faces.iter() {
                let [a,b,c] = face.triangle;
                let q = [a,b,c,c].map(|p| cam.project(p));
                self.face(q, face.color(surface), if face.horizontal {255} else {128}, false);
            }
        } else {
            for &[a, b, c] in &d.triangles {
                let q = [a, b, c, c].map(|p| cam.project(p.z(d.top)));
                self.face(q, surface, 255, false);
            }
        }
        // Kontaktschatten auf der jeweiligen Belagsoberfläche. Nur an Stellen
        // auf exakt dieser Ebene abdunkeln, auch an einspringenden Ecken.
        for f in &d.footprints {
            let along = f[1] - f[0];
            let side = along.side() * (1. / along.len().max(0.0001));
            for width in [0.19, 0.095, 0.04] {
                let n = side * width;
                let q = [f[0] - n, f[1] - n, f[2] + n, f[3] + n].map(|p| cam.project(p.z(d.top)));
                spans(q, self.w, self.h, |y, x0, x1| {
                    let sy = (y as f32 + 0.5 - cam.oy) / cam.scale;
                    let z = (d.top - sy * cam.down.2) / cam.eye.2;
                    for x in x0..x1 {
                        let i = y * self.w + x;
                        if self.normal[i] == 255 && (self.depth[i] - z).abs() < 0.008 {
                            self.color[i] = mix(self.color[i], DARK, 0.083);
                        }
                    }
                });
            }
        }
        // Laibungen zeigen in das Treppenloch, die äußeren Stirnflächen vom
        // Plattenrand weg. Beide Konturen sind unabhängig vom Umlaufsinn.
        for (ring, inside) in [
            (d.outline.as_slice(), false),
        ]
        .into_iter()
        .chain(d.wells.iter().map(|q| (q.as_slice(), true)))
        .chain(d.luft.iter().map(|(r, i)| (r.as_slice(), *i))) // BIM-11
        {
            let boundary = || {
                ring.iter()
                    .copied()
                    .zip(ring.iter().copied().cycle().skip(1))
            };
            let sign = boundary()
                .map(|(a, b)| a.side().dot(b))
                .sum::<f32>()
                .signum()
                * if inside { -1. } else { 1. };
            for (a, b) in boundary() {
                let e = b - a;
                if e.len() < 0.00001 {
                    continue;
                }
                let normal = e.side() * (-sign / e.len());
                if normal.dot(cam.eye) <= 0.00001 {
                    continue;
                }
                let key = (128. + normal.1.atan2(normal.0) * 39.) as u8;
                let light = normal.dot(V(-0.49, 0.81, 0.));
                let rohdecke = d.holz.unwrap_or([(d.low, d.joint, concrete), (d.joint, d.joint, concrete), (d.joint, d.joint, concrete)]); // BIM-04
                for (lo, hi, rgb) in rohdecke.into_iter().chain([(d.joint, d.trim_top(), trim)]) {
                    if hi <= lo {
                        continue;
                    }
                    let quad = [a.z(lo), b.z(lo), b.z(hi), a.z(hi)].map(|p| cam.project(p));
                    self.face(quad, mix(rgb, DARK, 0.22 - light * 0.16), key, false);
                }
                if d.active {
                    self.segment(
                        &Segment {
                            owner: 0,
                            a: a.z(d.top),
                            b: b.z(d.top),
                            color: [0, 125, 144],
                            weight: 1.55,
                        },
                        cam,
                    );
                }
            }
        }
    }

    fn brick(&mut self, b: &Brick, cam: &Camera) {
        let upper = b.upper().map(|p| cam.project(p));
        let lower = b.floor.map(|p| cam.project(p));
        for k in 0..4 {
            let n = (k + 1) % 4;
            let e = (b.floor[n] - b.floor[k]).z(0.);
            let normal = e.side() * (-1. / e.len().max(0.00001));
            if normal.dot(cam.eye) <= 0.00001 {
                continue;
            }
            let key = (128. + normal.1.atan2(normal.0) * 39.) as u8;
            let light = normal.dot(V(-0.49, 0.81, 0.));
            let paint = mix(b.color, [58, 82, 106], 0.255 - light * 0.176);
            self.face([lower[k], lower[n], upper[n], upper[k]], paint, key, false);
        }
        self.face(upper, b.color, 255, false);
        // Bei sehr langen Wänden oder stark verkürzter Projektion eine
        // minimale Silhouette erhalten, auch wenn kein Pixelzentrum trifft.
        let u = b.floor[1] - b.floor[0];
        let v = b.floor[3] - b.floor[0];
        let d = if u.len() > v.len() { u } else { v };
        let projected = d - cam.eye * d.dot(cam.eye);
        let extent = (u.len().min(v.len()) + b.top - b.floor[0].2) * cam.scale;
        if extent < 1.6 * self.ss as f32 && projected.len() * cam.scale > 2. * self.ss as f32 {
            let a = (b.floor[0] + (u + v - d) * 0.5).z(b.top);
            self.segment(
                &Segment {
                    owner: 0,
                    a,
                    b: a + d,
                    color: if b.color == WHITE { DARK } else { b.color },
                    weight: 1.55,
                },
                cam,
            );
        }
    }
    fn segment(&mut self, line: &Segment, cam: &Camera) {
        let a = cam.project(line.a);
        let b = cam.project(line.b);
        let d = b - a;
        let r = (line.weight * self.ss as f32 * 0.5).max(0.55);
        let l2 = d.0 * d.0 + d.1 * d.1;
        if !l2.is_finite() {
            return;
        }
        let x0 = (a.0.min(b.0) - r).floor() as usize;
        let x1 = ((a.0.max(b.0) + r).ceil() as usize).min(self.w);
        let y0 = (a.1.min(b.1) - r).floor() as usize;
        let y1 = ((a.1.max(b.1) + r).ceil() as usize).min(self.h);
        for y in y0..y1 {
            let v = y as f32 + 0.5 - a.1;
            let (left, right) = if d.1.abs() > r * 2. {
                let k = d.0 / d.1;
                let x = a.0 + v * k;
                let dr = r * (1. + k.abs()) + 1.;
                (x0.max((x - dr) as usize), x1.min((x + dr) as usize + 1))
            } else {
                (x0, x1)
            };
            for x in left..right {
                let u = x as f32 + 0.5 - a.0;
                let t = ((u * d.0 + v * d.1) / l2.max(0.00001)).clamp(0., 1.);
                let (dx, dy) = (u - d.0 * t, v - d.1 * t);
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let i = y * self.w + x;
                let z = a.2 + t * d.2;
                if z + 0.001 >= self.depth[i]
                    && !self.covered(i, y, line.a.2 + t * (line.b.2 - line.a.2), cam)
                {
                    self.depth[i] = z;
                    self.color[i] = line.color;
                }
            }
        }
    }
    // Ein Symbol oder Profilstrich ist mehrere Pixel breit. Bei geringer Vergrößerung kann sein
    // Rand im Tiefenbild vor dem schräg betrachteten Dach liegen, obwohl sein
    // Anker darunter sitzt. Die Welt-Höhe der sichtbaren Decke gilt pro Pixel.
    fn covered(&self, i: usize, y: usize, height: f32, cam: &Camera) -> bool {
        self.clip_overlays
            && self.normal[i] == 255
            && self.depth[i] * cam.eye.2 + (y as f32 + 0.5 - cam.oy) / cam.scale * cam.down.2
                > height + 0.001
    }
    fn marker(&mut self, p: V, kind: Kind, picked: bool, cam: &Camera, compact: bool) {
        let height = p.2;
        let p = cam.project(p);
        let s = self.ss as f32;
        let r = if compact && !picked {
            (0.155 * self.scale).clamp(2.6 * s, 9. * s)
        } else {
            (0.155 * self.scale).clamp(7. * s, 14. * s)
        };
        let power = kind == Kind::Light;
        let col = if picked {
            PETROL
        } else if power {
            [165, 85, 11]
        } else {
            [11, 100, 121]
        };
        let bg = if power {
            [255, 240, 185]
        } else {
            [207, 244, 249]
        };
        for y in (p.1 - r - 3. * s) as usize..((p.1 + r + 3. * s) as usize).min(self.h) {
            for x in (p.0 - r - 3. * s) as usize..((p.0 + r + 3. * s) as usize).min(self.w) {
                let u = (x as f32 + 0.5 - p.0).abs();
                let v = (y as f32 + 0.5 - p.1).abs();
                let d = if power {
                    (u * u + v * v).sqrt()
                } else {
                    u.max(v)
                };
                if d > r + 2. * s {
                    continue;
                }
                let i = y * self.w + x;
                if p.2 < self.depth[i] || self.covered(i, y, height, cam) {
                    continue;
                }
                let glyph = if power {
                    (u - v).abs() < s * 1.17
                } else {
                    (d - r * 0.5).abs() < s * 0.68
                };
                self.color[i] = if d > r {
                    [255; 3]
                } else if d > r - s * (if picked { 2.8 } else { 1.5 }) || glyph {
                    col
                } else {
                    bg
                };
            }
        }
    }

}

/// Blickrichtung und Neigung in Radiant. Null bei der Drehung blickt von Süden
/// nach Norden. Die Szene wird auch bei nur einem Element mittig eingepasst.
#[cfg(test)]
pub fn render(
    doc: &Doc,
    selected: Option<u32>,
    yaw: f32,
    pitch: f32,
    width: usize,
    height: usize,
) -> ColorImage {
    render_scene(scene(doc, selected), yaw, pitch, width, height)
}

/// Gemeinsame axonometrische Darstellung. Der zusätzliche Geschossabstand
/// verändert ausschließlich die Ansicht. Das letzte Bauteil ist optional das Dach.
#[cfg(test)]
pub fn gebaeude(
    doc: &Doc,
    book: &crate::detail::Book,
    selected: Option<u32>,
    yaw: f32,
    pitch: f32,
    w: usize,
    h: usize,
    explode: f32,
    cap: bool,
) -> ColorImage {
    render_scene(prepare(doc, book, selected, explode, cap), yaw, pitch, w, h)
}
fn prepare(
    doc: &Doc,
    book: &crate::detail::Book,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
) -> Scene {
    let Some(house) = book.house.as_ref() else {
        if book.walls.is_empty()
            && book.windows.is_empty()
            && book.volumes.is_empty()
            && book.solids.is_empty()
            && book.blender.is_empty() // CAD-12
            && book.site.is_empty()
            && !book.network.has_pipes()
            && book.decken.is_empty()
            && book.oeffnungen.is_empty()
            && book.fassaden.is_empty() // BIM-15
            && book.vorbauten.is_empty() // BIM-38
            && book.glaswaende.is_empty() // BIM-39
            && book.ausbau.is_empty()
            && book.fussbodenheizung.is_empty() // HEI-03
            && book.tragwerk.is_empty()
            && book.hausgruppe.is_empty() // BIM-40
            && book.hallenbau.is_empty() // BIM-42
            && book.durchbrueche.leer() // KOD-06
        {
            return scene(doc, selected);
        }
        let origin = drawing_origin(doc);
        let mut sc = scene_at(doc, selected, origin, book);
        sc.add_volumes(book, origin, 0., cap);
        sc.add_oeffnungen(doc, book, origin, 0., None); // BIM-14
        sc.add_fassaden(doc, book, origin, 0., None); // BIM-15
        sc.add_ausbau(doc, book, origin, 0., None); // BIM-17
        sc.add_fussbodenheizung(doc, book, origin, 0., None); // HEI-03
        sc.add_vorbauten(doc, book, origin, 0., None, cap); // BIM-38
        sc.add_nachbarhaeuser(doc, book, origin, 0., cap); // BIM-40
        if cap {
            sc.add_hallenbau(book, origin, 0., None); // BIM-42
            sc.add_dachwaende(doc, book, origin, 0.); // BIM-13
            sc.add_dachrand(doc, book, origin, 0.); // BIM-13
            sc.add_solar(book, origin, 0.); // BIM-22
            sc.add_dacheinbauten(book, origin, 0.); // BIM-24
            sc.add_dachsicherheit(book, origin, 0.); // BIM-26
        }
        return sc;
    };
    building_scene_with_book(doc, house, selected, explode, cap, book)
}

#[cfg(test)]
fn render_scene(sc: Scene, yaw: f32, pitch: f32, width: usize, height: usize) -> ColorImage {
    detail_image(&sc, yaw, pitch, width, height, 1., [0., 0.])
}
fn detail_image(
    sc: &Scene,
    yaw: f32,
    pitch: f32,
    width: usize,
    height: usize,
    zoom: f32,
    pan: [f32; 2],
) -> ColorImage {
    render_layers::<true>(sc, yaw, pitch, width, height, zoom, pan)
}
// Nur die isolierte Vergleichsmessung rekonstruiert zusätzlich die alte
// Symbolzeichnung, um andere Bildänderungen gegen 0.9.2 zu erkennen.
fn render_layers<const CLIP: bool>(
    sc: &Scene,
    yaw: f32,
    pitch: f32,
    width: usize,
    height: usize,
    zoom: f32,
    pan: [f32; 2],
) -> ColorImage {
    if width == 0 || height == 0 {
        return ColorImage::from_rgb([width, height], &[]);
    }
    let ss = if width.saturating_mul(height) <= 1_100_000 {
        2
    } else {
        1
    };
    let (w, h) = (width * ss, height * ss);
    let mut cam = Camera::new(sc, yaw, pitch, w, h);
    cam.adjust(w, h, zoom, pan);
    let ground = Ground::new(&cam, sc, w, h, ss);
    let mut image = Canvas::new(w, h, ss, &cam, &ground);
    image.clip_overlays = CLIP;
    drop(ground);
    for deck in &sc.decks {
        image.deck(deck, &cam);
    }
    for b in &sc.bricks {
        image.brick(b, &cam);
    }
    for &([a, b, c], rgb) in &sc.volumes {
        let u = b - a;
        let v = c - a;
        let normal = V(
            u.1 * v.2 - u.2 * v.1,
            u.2 * v.0 - u.0 * v.2,
            u.0 * v.1 - u.1 * v.0,
        );
        let n = normal * (1. / normal.len().max(1e-8));
        let shade = (0.17 - 0.2 * n.dot(V(-0.49, 0.53, 0.69))).clamp(0., 0.4);
        let color = if matches!(rgb, WHITE | [247, 248, 244]) {
            mix(
                rgb,
                [58, 82, 106],
                (1. - n.2.abs()) * (0.255 - n.dot(V(-0.49, 0.81, 0.)) * 0.176),
            )
        } else {
            mix(rgb, DARK, shade)
        };
        let key = if n.2.abs() > 0.995 {
            254
        } else {
            (128. + n.1.atan2(n.0) * 39.) as u8
        };
        image.face([a, b, c, c].map(|p| cam.project(p)), color, key, false);
    }
    image.edges();
    for line in &sc.lines {
        image.segment(line, &cam);
    }
    // Verglasung getrennt von den deckenden Körpern, von hinten nach vorn.
    let mut panes = sc.panes.clone();
    let dist = |p: &Pane| (p.corners[0] + p.corners[2]).dot(cam.eye);
    panes.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
    for pane in panes {
        let tint = if pane.selected {
            [30, 179, 197]
        } else {
            [87, 162, 193]
        };
        image.face(pane.corners.map(|p| cam.project(p)), tint, 0, true);
    }
    let compact = !sc.decks.is_empty();
    let mut markers = sc.markers.clone();
    if compact {
        markers.sort_by(|a, b| a.0.dot(cam.eye).total_cmp(&b.0.dot(cam.eye)));
    }
    for (p, kind, picked) in markers {
        image.marker(p, kind, picked, &cam, compact);
    }
    image.image()
}

// BIM-16: Formtreppen in 3D.
#[cfg(test)]
#[path = "treppe/raumtest.rs"]
mod treppe_raumtest;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        detail::Book,
        gebaeude::{House, Plate},
        treppe::Stair,
    };

    /// BIM-10 · Kniestock und Giebel des Referenzumbaus enden unter dem Dach.
    #[test]
    fn schraege_wandkoepfe_folgen_in_3d_dem_dach() {
        let mut p = crate::referenzgebaeude::bauen(&crate::referenzumbau::GEBAEUDE).unwrap();
        (p.bau.gap, p.bau.cap) = (0., true);
        let h = p.book.house.as_ref().unwrap();
        // Aufbau wie im 3D-Fenster, das nur einen Auszug des Projekts kennt.
        let sc = fenster::umfeldprobe(&p);
        let origin = h.levels.iter().find_map(|f| f.plate.outline.first()).unwrap();
        let origin = Pt::new(origin.x.round(), origin.y.round());
        let ix = h.levels.len() - 1;
        let ffb = h.z(ix) as f32;
        let mut hoechste = 0f32;
        let mut koepfe = 0;
        for w in h.doc(&p.doc, ix).items.iter().filter(|w| w.kind == Kind::Wall) {
            let Some(form) = p.book.volumes.forms.0.get(&w.id).filter(|f| f.head.is_some()) else { continue };
            koepfe += 1;
            let form = form.from_plan(&p.doc, &p.book, w.id).unwrap();
            let t = (w.b - w.a) * w.a.dist(w.b).recip();
            for b in sc.bricks.iter().filter(|b| b.owner == w.id && b.skin) {
                for c in b.upper() {
                    let d = Pt::new(c.0 as f64, c.1 as f64) + origin - w.a;
                    let (s, q) = (d.x * t.x + d.y * t.y, d.y * t.x - d.x * t.y);
                    let soll = form.top(s, q / w.thick + 0.5) as f32;
                    assert!(c.2 - ffb <= soll + 1e-3, "Wand {} ragt bei {s:.2} m durch das Dach", w.id);
                    hoechste = hoechste.max(c.2 - ffb);
                }
            }
        }
        // Unterkante Dach 1,00 m in der Außenflucht, bei 45 Grad 5,25 m weiter der First.
        assert!(koepfe >= 6);
        assert!((hoechste - 6.25).abs() < 0.01, "Giebel endet bei {hoechste:.2} m");
    }
    #[test]
    fn oak_steps_match_tread_bounds_and_heights_in_all_directions() {
        for dir in [
            Pt::new(1., 0.),
            Pt::new(-1., 0.),
            Pt::new(0., 1.),
            Pt::new(0., -1.),
        ] {
            let mut s = Stair::sample();
            let length = s.start.dist(s.end);
            s.end = s.start + dir * length;
            let origin = Pt::new(2., -3.);
            let mut sc = Scene::default();
            stairs(&mut sc, &s, origin, 3.33);
            let steps = sc
                .bricks
                .iter()
                .filter(|b| b.color == STEP)
                .collect::<Vec<_>>();
            assert_eq!(steps.len(), s.rises - 1);
            for (j, step) in steps.iter().enumerate() {
                let (lo, hi) = s.tread(j);
                assert!((step.floor[0].z(0.) - V::from(lo - origin)).len() < 1e-5);
                assert!((step.floor[2].z(0.) - V::from(hi - origin)).len() < 1e-5);
                assert!((step.top - 3.33 * (j + 1) as f32 / s.rises as f32).abs() < 1e-5);
            }
            assert!(sc.bricks.iter().any(|b| b.color == STRINGER && b.rise > 0.));
            assert!(sc.bricks.iter().all(|b| b.floor.iter().all(|p| p.2 >= 0.)));
        }
    }

    #[test]
    fn looking_through_opening_reveals_treads_without_cutting_the_roof() {
        let doc = crate::beispiel::haus();
        let mut h = House::new(&doc).unwrap();
        h.add(&doc, true).unwrap();
        h.stairs.push(Stair::sample());
        let sc = building_scene(&doc, &h, None, 0., true);
        assert!(sc.decks[0].wells.is_empty() && sc.decks[2].wells.is_empty());
        let upper = &sc.decks[1];
        let hole = upper.wells[0];
        let area = upper
            .triangles
            .iter()
            .map(|[a, b, c]| (*b - *a).side().dot(*c - *a).abs() * 0.5)
            .sum::<f32>();
        let full = crate::platte::flaeche(&h.levels[1].plate.outline) as f32;
        assert!(
            (area + (hole[1] - hole[0]).len() * (hole[3] - hole[0]).len() - full).abs() < 0.001
        );
        let cam = Camera::new(&sc, 0., std::f32::consts::FRAC_PI_2, 480, 360);
        let ground = Ground::new(&cam, &sc, 480, 360, 1);
        let mut canvas = Canvas::new(480, 360, 1, &cam, &ground);
        canvas.deck(upper, &cam);
        let mid = cam.project(((hole[0] + hole[2]) * 0.5).z(upper.top));
        let i = mid.1 as usize * 480 + mid.0 as usize;
        assert!(!canvas.depth[i].is_finite());
        for b in &sc.bricks {
            canvas.brick(b, &cam);
        }
        assert!(canvas.color.contains(&STEP));
        canvas.deck(&sc.decks[2], &cam);
        assert!(!canvas.color.contains(&STEP));
    }

    #[test]
    fn exploded_flight_stays_with_its_lower_floor() {
        let doc = crate::beispiel::haus();
        let mut h = House::new(&doc).unwrap();
        h.add(&doc, true).unwrap();
        h.add(&doc, true).unwrap();
        let mut s = Stair::sample();
        s.lower = 1;
        h.stairs.push(s);
        let model = building_scene(&doc, &h, None, 0., false);
        let apart = building_scene(&doc, &h, None, 1.25, false);
        assert!(apart.decks[1].wells.is_empty() && apart.decks[2].wells.len() == 1);
        let first = |sc: &Scene| sc.bricks.iter().find(|b| b.color == STEP).unwrap().top;
        assert!((first(&apart) - first(&model) - 1.25).abs() < 1e-5);
        assert!((apart.decks[2].top - model.decks[2].top - 2.5).abs() < 1e-5);
    }
    fn example(a: Pt, b: Pt) -> Doc {
        Doc {
            items: vec![Item {
                id: 1,
                kind: Kind::Wall,
                a,
                b,
                ..Item::default()
            }],
        }
    }

    #[test]
    fn empty_frame_and_extreme_walls() {
        let empty = render(&Doc::default(), None, -0.65, 0.69, 162, 94);
        assert_eq!(empty.size, [162, 94]);
        for doc in [
            example(Pt::new(0., 0.), Pt::new(5000., 0.)),
            example(Pt::new(98000., 98000.), Pt::new(98000.001, 98000.)),
        ] {
            let plain = render(&doc, None, -0.65, 0.69, 162, 94);
            let selected = render(&doc, Some(1), -0.65, 0.69, 162, 94);
            assert_ne!(selected.pixels, plain.pixels);
        }
    }

    #[test]
    fn lintel_in_reversed_wall_is_a_single_core_solid() {
        let mut doc=example(Pt::new(5.,1.),Pt::new(0.,1.));
        doc.items[0].thick=0.28;
        doc.items.push(Item{id:2,kind:Kind::Door,host:1,a:Pt::new(2.,1.),b:Pt::new(3.,1.),height:2.1,sill:0.,..Default::default()});
        let mut book=crate::detail::Book::default();
        book.walls.insert(1,crate::detail::Spec{lintel_mm:Some([220,150]),inside:15.,outside:15.,core:250.,insulation:0.,..Default::default()});
        let sc=scene_at(&doc,None,Pt::default(),&book);
        let pieces=sc.bricks.iter().filter(|b|b.owner==1 && b.color==[198,137,69]).collect::<Vec<_>>();
        assert_eq!(pieces.len(),1);
        assert!((pieces[0].top-2.32).abs()<0.0001);
        assert!((pieces[0].floor[0].2-2.1).abs()<0.0001);
    }
    #[test]
    fn opening_in_reversed_wall_has_a_pane_and_solid_sill() {
        let mut doc = example(Pt::new(5., 1.), Pt::new(0., 1.));
        doc.items.push(Item {
            id: 2,
            kind: Kind::Window,
            a: Pt::new(2., 1.),
            b: Pt::new(4., 1.),
            host: 1,
            height: 1.5,
            sill: 0.9,
            ..Item::default()
        });
        let sc = scene(&doc, Some(2));
        assert_eq!(sc.panes.len(), 1);
        assert!(sc.panes[0].selected);
        assert!(sc
            .bricks
            .iter()
            .any(|b| b.floor[0].2 == 0. && (b.top - 0.9).abs() < 0.0001));
        assert!(sc
            .bricks
            .iter()
            .any(|b| (b.floor[0].2 - 2.4).abs() < 0.0001));
        assert_ne!(
            render(&doc, None, 0., 0.5, 160, 100).pixels,
            render(&doc, Some(2), 0., 0.5, 160, 100).pixels
        );
    }

    #[test]
    fn device_pixels_below_the_roof_are_hidden_at_oblique_angles() {
        let plate = Plate::from_outline(
            vec![
                Pt::new(0., 0.),
                Pt::new(180., 0.),
                Pt::new(180., 120.),
                Pt::new(0., 120.),
            ],
            true,
        );
        let mut sc = Scene::default();
        sc.decks
            .push(Deck::new(&plate, Pt::default(), 0., true, false, &[]));
        sc.decks
            .push(Deck::new(&plate, Pt::default(), 3., false, true, &[]));
        let roof = sc.decks.last().unwrap();
        let [a, b, c] = roof.triangles[0];
        let pos = ((a + b + c) * (1. / 3.)).z(roof.low - 0.08);
        let paint = |sc: &Scene| detail_image(sc, -0.4, 0.65, 128, 96, 1., [0.; 2]);
        let plain = paint(&sc);
        sc.lines.push(Segment {
            owner: 0,
            a: pos,
            b: pos + V(12., 0., 0.),
            weight: 3.,
            color: WHITE,
        });
        assert!(
            paint(&sc).pixels == plain.pixels,
            "Ein verdecktes Profil darf nicht durch das Dach scheinen"
        );
        assert!(
            render_layers::<false>(&sc, -0.4, 0.65, 128, 96, 1., [0.; 2]).pixels != plain.pixels
        );
        sc.lines.clear();
        sc.markers.push((pos, Kind::Light, false));
        assert!(
            paint(&sc).pixels == plain.pixels,
            "Die geschlossene Dachfläche darf keine Symbole zeigen"
        );
        sc.decks.pop();
        let open = paint(&sc);
        sc.markers.clear();
        assert!(
            paint(&sc).pixels != open.pixels,
            "Ohne Dach muss die Leuchte sichtbar sein"
        );
    }

    #[test]
    fn devices_are_distinguishable_without_walls() {
        let mut doc = Doc {
            items: vec![Item {
                id: 1,
                kind: Kind::Light,
                ..Item::default()
            }],
        };
        let lamp = render(&doc, None, 0., 0.7, 64, 64);
        doc.items[0].kind = Kind::Air;
        assert_ne!(lamp.pixels, render(&doc, None, 0., 0.7, 64, 64).pixels);
    }

    #[test]
    fn building_preserves_offsets_and_separates_roof() {
        let doc = crate::beispiel::haus();
        let mut house = House::new(&doc).unwrap();
        house.add(&doc, true).unwrap();
        let upper = &mut house.levels[1];
        let shift = Pt::new(1.75, -0.65);
        for i in &mut upper.plan.items {
            i.a = i.a + shift;
            i.b = i.b + shift;
        }
        for p in &mut upper.plate.outline {
            *p = *p + shift;
        }
        for p in &mut house.roof.outline {
            *p = *p + shift;
        }
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.0001, "{a} != {b}");
        let plain = building_scene(&doc, &house, None, 0., false);
        assert_eq!(plain.decks.len(), 2);
        close(plain.decks[0].top, 0.);
        close(plain.decks[1].low, house.levels[0].clear as f32);
        close(plain.decks[1].top, house.z(1) as f32);
        let lifted = building_scene(&doc, &house, None, 1.15, true);
        assert_eq!(lifted.decks.len(), 3);
        let deck = &lifted.decks[1];
        let roof = &lifted.decks[2];
        close(deck.low, plain.decks[1].low + 1.15);
        close(deck.top - deck.joint, house.levels[1].plate.finish as f32);
        close(roof.low, deck.top + house.levels[1].clear as f32 + 1.15);
        close(roof.top, house.top() as f32 + 2.3);
        let d = deck.outline[0] - lifted.decks[0].outline[0];
        close(d.0, 1.75);
        close(d.1, -0.65);
        let count = doc.items.iter().filter(|i| i.kind == Kind::Window).count();
        assert_eq!(lifted.panes.len(), count * 2);
        let glass = lifted.panes[count].corners[0] - lifted.panes[0].corners[0];
        close(glass.0, d.0);
        close(glass.1, d.1);
        close(glass.2, deck.top);
    }

    #[test]
    fn concave_plate_has_no_fill_in_the_recess_or_visible_diagonals() {
        let pts = vec![
            Pt::new(0., 0.),
            Pt::new(6., 0.),
            Pt::new(6., 2.),
            Pt::new(3., 2.),
            Pt::new(3., 5.),
            Pt::new(0., 5.),
        ];
        let plate = Plate::from_outline(pts, false);
        let mut sc = Scene::default();
        sc.decks
            .push(Deck::new(&plate, Pt::default(), 0., true, false, &[]));
        let cam = Camera::new(&sc, 0., std::f32::consts::FRAC_PI_2, 180, 160);
        let ground = Ground::new(&cam, &sc, 180, 160, 1);
        let mut image = Canvas::new(180, 160, 1, &cam, &ground);
        image.deck(&sc.decks[0], &cam);
        image.edges();
        let index = |x, y| {
            let p = cam.project(V(x, y, 0.));
            p.1 as usize * 180 + p.0 as usize
        };
        assert!(!image.depth[index(4., 4.)].is_finite());
        for x in 1..=11 {
            for y in 1..=9 {
                if x <= 5 || y <= 3 {
                    let i = index(x as f32 * 0.5, y as f32 * 0.5);
                    assert_eq!(image.normal[i], 255);
                    assert_eq!(image.color[i], [241, 232, 212]);
                }
            }
        }
    }

    #[test]
    fn building_render_fallback_active_floor_explosion_and_cap() {
        let mut doc = crate::beispiel::haus();
        let mut book = Book::default();
        let image = |doc: &Doc, book: &Book, gap, cap| {
            gebaeude(doc, book, None, -0.6, 0.55, 210, 164, gap, cap).pixels
        };
        assert_eq!(
            image(&doc, &book, 1.15, true),
            render(&doc, None, -0.6, 0.55, 210, 164).pixels
        );
        let mut house = House::new(&doc).unwrap();
        house.add(&doc, true).unwrap();
        book.house = Some(house);
        let exploded = image(&doc, &book, 1.15, true);
        assert_ne!(exploded, image(&doc, &book, 1.15, false));
        assert_ne!(exploded, image(&doc, &book, 0., true));
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        assert_ne!(exploded, image(&doc, &book, 1.15, true));
    }
}
