//! Alle Strecken und Höhen in m, Flächen in m². Eine Fläche je Seite und Nachbar.
use super::*;
use crate::{
    kern::{Item, Kind},
    platte,
    raeume::Raum,
};
const EPS: f64 = 1e-6;
mod schacht;
pub(super) use schacht::Abschnitt as Schachtabschnitt;

#[derive(Default, Serialize)]
pub(super) struct Model {
    pub shell:crate::library::joints::Shell,
    #[serde(skip)]
    pub joints:crate::library::joints::Graph,
    #[serde(skip)]
    pub parts:crate::library::components::Bindings,
    #[serde(skip)]
    pub explicit_parts:bool,
    #[serde(skip)]
    pub projekt: String,
    pub revision: String,
    pub fingerprint: String,
    #[serde(skip)]
    pub trace: folgen::Trace,
    pub zones: Vec<Zone>,
    pub faces: Vec<Face>,
    #[serde(skip)]
    pub(super) teilwaende: Vec<Face>,
    pub horizontal: Vec<Deck>,
    /// Schnitt der beiden Raumkonturen mit den Treppenöffnungen derselben Platte.
    #[serde(skip)]
    pub treppen: Vec<Treppenauge>,
    #[serde(skip)]
    pub schaechte: Vec<Schachtabschnitt>,
    pub gaps: Vec<Gap>,
    /// BIM-38: Zonen unter dem Glasdach eines Wintergartens.
    #[serde(skip)]
    pub vorbau: std::collections::BTreeMap<usize, crate::vorbau::Raumform>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Treppenauge {
    pub unten: usize,
    pub oben: usize,
    pub flaeche: f64,
}
#[derive(Serialize)]
pub(super) struct Gap {
    pub floor: usize,
    pub wall: Option<u32>,
    pub position: Pt,
    pub reason: String,
}
// LIVE-03: Offene Stellen, die beim Zeichnen ständig vorkommen. Nur der
// Überschlag darf darüber hinwegsehen, siehe `Raumhuelle::ueberschlag`.
const OHNE_ZONE: &str = "Keine geschlossene Zone.";
const WANDHOEHE: &str = "Wand reicht nicht exakt bis zur lichten Geschosshöhe.";
const WANDENDE: &str = "Freies Wandende. Hülle oder Teilwand prüfen.";
const WANDSTUECK: &str = "Wandabschnitt ohne geschlossene Zone.";
/// Etwa eine Wand mitten im Raum. Die Raumfläche reicht dann bis zu den
/// Wandachsen.
pub(super) const INNENFLAECHE: &str = "Lichte Innenfläche nicht eindeutig. Raumkontur prüfen.";
impl Gap {
    /// Für Fachmodell und Zeichnung dieselben zwei geometrisch geklärten
    /// Hinweise ausnehmen. Andere Lücken an derselben Wand bleiben sichtbar.
    pub(super) fn an_teilwand(&self, teile: &[Face], zonen: &[Zone]) -> bool {
        teile.iter().any(|f| {
            self.wall == Some(f.wall)
                && self.floor == zonen[f.from].floor
                && ((self.reason == WANDSTUECK && self.position.dist((f.a + f.b) * 0.5) < EPS)
                    || (self.reason == WANDENDE
                        && (self.position.dist(f.a) < EPS || self.position.dist(f.b) < EPS)))
        })
    }

    pub fn vorlaeufig(&self) -> bool {
        [OHNE_ZONE, WANDHOEHE, WANDENDE, WANDSTUECK, INNENFLAECHE].contains(&self.reason.as_str())
    }
}
#[derive(Serialize)]
pub(super) struct Zone {
    pub id: String,
    pub floor: usize,
    pub name: String,
    pub usage: String,
    pub z: f64,
    pub height: f64,
    /// Bodenfläche aus dem Raumbuch, ohne Treppenöffnungen und Schornsteine.
    pub area: f64,
    /// Luftvolumen. Über einer Treppenöffnung steht weiter Raumluft.
    /// Unter einem gedämmten Dach wird das Volumen bis zur Schräge integriert.
    pub volume: f64,
    pub center: Pt,
    pub contour: Vec<Pt>,
    pub axes: Vec<Pt>,
    pub inside: bool,
    /// Öffnungen aller Treppen im Boden (BIM-27).
    pub stair_openings: Vec<(Pt, Pt)>,
}
#[derive(Serialize)]
pub(super) struct Face {
    pub wall: u32,
    pub token: String,
    pub from: usize,
    pub to: Option<usize>,
    pub a: Pt,
    pub b: Pt,
    pub outward: Pt,
    pub plan_angle_deg: f64,
    pub thickness: f64,
    pub gross: f64,
    pub opaque: f64,
    pub openings: Vec<Opening>,
}
#[derive(Serialize)]
pub(super) struct Deck {
    /// Überdeckung durch die Wandzone der Nachbarebene. Keine Außenfläche.
    pub junction: bool,
    pub from: usize,
    pub to: Option<usize>,
    pub top: bool,
    pub area: f64,
}
#[derive(Serialize)]
pub(super) struct Opening {
    pub id: u32,
    pub token: String,
    pub kind: Kind,
    pub a: Pt,
    pub b: Pt,
    pub sill: f64,
    pub height: f64,
    pub area: f64,
}

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn edges(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn interval(a: f64, b: f64, lo: f64, hi: f64) -> Option<(f64, f64)> {
    let start = a.min(b).max(lo);
    let end = a.max(b).min(hi);
    (end - start > EPS).then_some((start, end))
}

/// Only a full-height straight segment with its *entire* open interval
/// inside one closed room can be a free partition. Reject a crossing,
/// overlapping boundary or tangency in the interval, even for concave rooms.
fn innenstueck(a: Pt, b: Pt, polygon: &[Pt]) -> bool {
    let v=b-a;
    let mid=(a+b)*0.5;
    let mut innen=false;
    for (p,q) in edges(polygon){
        let e=q-p;
        let den=cross(v,e);
        if den.abs()<1e-10 {
            if cross(v,p-a).abs()<EPS {
                let t=dot(p-a,v)/dot(v,v);
                let u=dot(q-a,v)/dot(v,v);
                if t.min(u)<1.-EPS && t.max(u)>EPS {return false;}
            }
        } else {
            let t=cross(p-a,e)/den;
            let u=cross(p-a,v)/den;
            if t>EPS && t<1.-EPS && (-EPS..=1.+EPS).contains(&u){return false;}
        }
        if (p.y>mid.y)!=(q.y>mid.y) && mid.x<p.x+(mid.y-p.y)*e.x/e.y {innen=!innen;}
    }
    innen
}

impl Model {
    /// Preserve the original diagnostics for PLAN's other analyses. The
    /// physics projection resolves just the two messages for this exact span.
    pub(super) fn teilwaende_zuordnen(&mut self) {
        self.gaps.retain(|g| !g.an_teilwand(&self.teilwaende, &self.zones));
    }

    pub fn from_plan(doc: &Doc, book: &Book) -> Self {
        let mut d = doc.clone();
        let mut house = book.house.clone();
        if let Some(h) = &mut house {
            h.switch(&mut d, 0);
        }
        let fingerprint = hash(&(
            &d,
            &house,
            &book.meta.revision,
            &book.meta.uid,
            &book.walls,
            &book.windows,
            &book.volumes,
            &book.rooms,
            &book.site,
            &book.network,
            book.identity.entries(doc, book),
        ));
        let mut m = Self {
            projekt: book.meta.uid.clone(),
            revision: book.meta.revision.clone(),
            fingerprint,
            ..Self::default()
        };
        let formen = crate::vorbau::raumformen(doc, book); // BIM-38
        if !book.vorbauten.is_empty() {
            m.fingerprint = hash(&(&m.fingerprint, &book.vorbauten));
        }
        let h = book.house.as_ref();
        if book.rooms.pending() > 0 {
            m.gap(0, None, Pt::default(), "Raumzuordnung prüfen.");
        }
        for ix in 0..h.map_or(1, |h| h.levels.len()) {
            let plan = h.map_or(doc, |h| h.doc(doc, ix));
            let walls: Vec<_> = plan.items.iter().filter(|w| w.kind == Kind::Wall).collect();
            let height = h.map_or_else(
                || walls.iter().map(|w| w.height).fold(0., f64::max),
                |h| h.levels[ix].clear,
            );
            let rooms = crate::raeume::im_projekt(plan, book, ix);
            let labels = crate::raumdaten::stamps(book, ix, &rooms);
            let start = m.zones.len();
            if rooms.is_empty() {
                m.gap(
                    ix,
                    None,
                    walls.first().map_or_else(Pt::default, |w| w.a),
                    OHNE_ZONE,
                );
            }
            let treppen = h.map_or_else(Vec::new, |h| h.loecher(ix));
            for (r, label) in rooms.iter().zip(labels) {
                let label_text = label.info.label();
                // BIM-38: Unter dem Glasdach gilt die mittlere Raumhöhe.
                let form = formen.iter().find(|f| f.ebene == ix && f.waende.iter().all(|w| r.waende.contains(w)));
                let height = form.map_or(height, |f| f.mittlere(&r.punkte));
                if let Some(f) = form {
                    m.vorbau.insert(m.zones.len(), f.clone());
                }
                if r.flaeche < EPS {
                    m.gap(ix, None, r.mitte, "Raum ohne Fläche. Raumkontur prüfen.");
                } else if !r.innen {
                    m.gap(ix, None, r.mitte, INNENFLAECHE);
                }
                // Im Raumbuch wird die Schnittfläche der Treppen von der
                // Bodenfläche abgezogen. Nur diesen Anteil zurückrechnen.
                // Die gesamte Kontur würde auch massive Schornsteine füllen.
                let ueber_treppen = ausgeschnitten(&r.punkte, &treppen);
                m.zones.push(Zone {
                    id: label.key,
                    floor: ix,
                    name: format!("{} · {label_text}", book.level_name(ix)),
                    usage: label.info.usage,
                    z: h.map_or(0., |h| h.z(ix)),
                    height,
                    area: r.flaeche,
                    volume: (r.flaeche + ueber_treppen) * height,
                    center: r.mitte,
                    contour: r.punkte.clone(),
                    axes: r.achsen.clone(),
                    inside: r.innen,
                    stair_openings: treppen.clone(),
                });
            }
            if walls.len() > 1000 {
                m.gap(
                    ix,
                    None,
                    Pt::default(),
                    "Mehr als 1 000 Wände in einer Ebene. Analyse ausgesetzt.",
                );
                continue;
            }
            for &w in &walls {
                let vorbau = formen.iter().any(|f| f.ebene == ix && f.waende.contains(&w.id)); // BIM-38
                if !vorbau && (w.height - height).abs() > EPS {
                    m.gap(
                        ix,
                        Some(w.id),
                        w.a,
                        WANDHOEHE,
                    );
                }
                for p in [w.a, w.b] {
                    if !walls.iter().any(|e| {
                        if e.id == w.id {
                            return false;
                        }
                        let v = e.b - e.a;
                        (e.a + v * (dot(p - e.a, v) / dot(v, v)).clamp(0., 1.)).dist(p) < EPS
                    }) {
                        m.gap(
                            ix,
                            Some(w.id),
                            p,
                            WANDENDE,
                        );
                    }
                }
                m.wall(ix, start, &rooms, w, book, plan);
            }
        }
        if m.zones.iter().any(|z| (z.volume - z.area * z.height).abs() > EPS) {
            // Stände mit dem früheren Bezug auf die Bodenfläche müssen nach
            // dem Öffnen desselben Gebäudes neu berechnet werden.
            m.fingerprint = hash(&(&m.fingerprint, "Treppenluft/1"));
        }
        if !book.teilebenen.is_empty() || !book.erschliessung.schaechte.is_empty() {
            m.fingerprint = hash(&(&m.fingerprint, "Schachtplatten/1", &book.teilebenen, &book.erschliessung.schaechte));
        }
        m.decks();
        let streifen = m.vorbau_huelle(); // BIM-38
        if let Some(parts)=&book.physics{
            m.fingerprint=hash(&(&m.fingerprint,parts));
            m.parts=parts.clone();m.explicit_parts=true;
        }else{
            for (&id,s) in &book.walls{
                if let Some(e)=s.library_entry(){
                    let k=crate::library::components::wall(id,true);
                    if m.faces.iter().chain(&streifen).any(|f|f.wall==id&&f.to.is_none()){
                        if let Err(reason)=m.parts.set(&k,&crate::library::components::Spec::old(e)){
                            m.gap(0,Some(id),Pt::default(),&reason);
                        }
                    }
                }
            }
        }
        m.envelope(book);
        m.schachtabzug(book);
        // Erst nach den Anschlüssen: Der Streifen endet am Glasdach und nicht
        // an den Knoten des Grundrisses.
        m.faces.extend(streifen);
        m.trace = folgen::Trace::from_plan(doc, book, &m);
        m
    }
    /// BIM-38: Glasdach mit Giebeln statt flacher Decke. Die Hauswand trennt
    /// die Räume nur bis zum Anschluss, darüber liegt sie an der Außenluft.
    /// Diese Streifen gibt die Funktion zurück.
    fn vorbau_huelle(&mut self) -> Vec<Face> {
        let mut streifen = Vec::new();
        for (&i, form) in &self.vorbau {
            for d in self.horizontal.iter_mut().filter(|d| d.from == i && d.top && d.to.is_none() && !d.junction) {
                d.area = form.dach(d.area) + form.giebel;
            }
            for f in self.faces.iter_mut().filter(|f| f.wall == form.hauswand) {
                let Some(to) = f.to.filter(|to| *to == i || f.from == i) else { continue };
                let laenge = f.a.dist(f.b);
                let frei = f.gross - laenge * form.anschluss;
                if frei <= EPS {
                    continue;
                }
                f.gross -= frei;
                f.opaque = (f.opaque - frei).max(0.);
                if to == i {
                    streifen.push(Face {
                        wall: f.wall,
                        token: f.token.clone(),
                        from: f.from,
                        to: None,
                        a: f.a,
                        b: f.b,
                        outward: f.outward,
                        plan_angle_deg: f.plan_angle_deg,
                        thickness: f.thickness,
                        gross: frei,
                        opaque: frei,
                        openings: vec![],
                    });
                }
            }
        }
        streifen
    }
    pub(super) fn gap(&mut self, ix: usize, wall: Option<u32>, position: Pt, reason: &str) {
        self.gaps.push(Gap {
            floor: ix,
            wall,
            position,
            reason: reason.into(),
        });
    }
    fn wall(&mut self, ix: usize, start: usize, rooms: &[Raum], w: &Item, book: &Book, plan: &Doc) {
        let len = w.a.dist(w.b);
        if len < EPS {
            return;
        }
        let u = (w.b - w.a) * (1. / len);
        let t = |p: Pt| dot(p - w.a, u);
        let at = |s: f64| w.a + u * s;
        let mut ends = vec![0., len];
        let mut owners = Vec::new();
        for (i, r) in rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.waende.contains(&w.id))
        {
            let sign = edges(&r.achsen)
                .map(|(a, b)| cross(a - w.a, b - w.a))
                .sum::<f64>()
                .signum();
            for (a, b) in edges(&r.achsen) {
                if cross(u, a - w.a).abs() > EPS || cross(u, b - w.a).abs() > EPS {
                    continue;
                }
                if let Some((lo, hi)) = interval(t(a), t(b), 0., len) {
                    ends.extend([lo, hi]);
                    owners.push((start + i, lo, hi, sign * (t(b) - t(a)).signum()));
                }
            }
        }
        ends.sort_by(f64::total_cmp);
        ends.dedup_by(|a, b| (*a - *b).abs() < EPS);
        for span in ends.windows(2) {
            let (lo, hi) = (span[0], span[1]);
            let mid = (lo + hi) / 2.;
            let mut sides: Vec<_> = owners.iter().filter(|v| v.1 < mid && v.2 > mid).collect();
            let innen;
            let teilwand=sides.is_empty();
            if teilwand {
                self.gap(
                    ix,
                    Some(w.id),
                    at(mid),
                    WANDSTUECK,
                );
                let mut ids=rooms.iter().enumerate().filter(|(_,r)|
                    r.innen && innenstueck(at(lo),at(hi),&r.achsen)
                ).map(|(i,_)|start+i);
                let Some(i)=ids.next() else{continue};
                if ids.next().is_some() || (self.zones[i].height-w.height).abs()>EPS ||
                    book.volumes.forms.0.get(&w.id).is_some_and(|p|p.bow!=0. || p.lean!=0. || p.end_depth.is_some() || p.end_height.is_some() || p.head.is_some()) {continue}
                innen=(i,lo,hi,1.);
                sides.push(&innen);
            }
            if sides.len() > 2
                || sides.len() == 2 && (sides[0].3 == sides[1].3 || sides[0].0 == sides[1].0)
            {
                self.gap(ix, Some(w.id), at(mid), "Mehrdeutige Zonengrenze.");
                continue;
            }
            for &(from, _, _, side) in &sides {
                let outward = Pt::new(u.y, -u.x) * *side;
                let openings: Vec<_> = plan
                    .items
                    .iter()
                    .filter(|i| i.kind.is_opening() && i.host == w.id)
                    .filter_map(|i| {
                        let (l, r) = interval(t(i.a), t(i.b), lo, hi)?;
                        Some(Opening {
                            id: i.id,
                            token: book.identity.part("item", i.id),
                            kind: i.kind,
                            a: at(l),
                            b: at(r),
                            sill: i.sill,
                            height: i.height,
                            area: (r - l) * i.height,
                        })
                    })
                    .collect();
                let gross = (hi - lo) * w.height;
                let opaque = gross - openings.iter().map(|o| o.area).sum::<f64>();
                if opaque < -EPS {
                    self.gap(ix, Some(w.id), at(mid), "Öffnungen übersteigen Wandfläche.");
                }
                let ziel=if teilwand {&mut self.teilwaende}else{&mut self.faces};
                ziel.push(Face {
                    wall: w.id,
                    token: book.identity.part("item", w.id),
                    from: *from,
                    to: if teilwand {Some(*from)} else {sides.iter().find(|s| s.0 != *from).map(|s| s.0)},
                    a: at(lo),
                    b: at(hi),
                    outward,
                    plan_angle_deg: outward.x.atan2(-outward.y).to_degrees().rem_euclid(360.),
                    thickness: w.thick,
                    gross,
                    opaque: opaque.max(0.),
                    openings,
                });
            }
        }
    }

    fn decks(&mut self) {
        let tris: Vec<_> = self
            .zones
            .iter()
            .map(|r| platte::dreiecke(&r.contour))
            .collect();
        let axes: Vec<_> = self
            .zones
            .iter()
            .map(|r| platte::dreiecke(&r.axes))
            .collect();
        let mut above = vec![0.; self.zones.len()];
        let mut below = above.clone();
        let mut covered_above = above.clone();
        let mut covered_below = above.clone();
        let mut budget = 2_000_000usize;
        for (i, r) in self.zones.iter().enumerate() {
            if tris[i].is_empty() || axes[i].is_empty() {
                self.gaps.push(Gap {
                    floor: r.floor,
                    wall: None,
                    position: r.center,
                    reason: "Raumkontur nicht aufteilbar.".into(),
                });
            }
            for (j, s) in self
                .zones
                .iter()
                .enumerate()
                .filter(|(_, z)| z.floor == r.floor + 1)
            {
                let work = tris[i].len() * tris[j].len()
                    + tris[i].len() * axes[j].len()
                    + axes[i].len() * tris[j].len();
                let Some(next) = budget.checked_sub(work) else {
                    self.gap(
                        0,
                        None,
                        Pt::default(),
                        "Zu viele Deckenfragmente. Analyse ausgesetzt.",
                    );
                    return;
                };
                budget = next;
                let (area, offen) = deckenanteile(&tris[i], &tris[j], &s.stair_openings);
                if offen > EPS {
                    self.treppen.push(Treppenauge { unten: i, oben: j, flaeche: offen });
                }
                // Eine anders gesetzte Trennwand über dem Raum ist kein Dach.
                covered_above[i] += intersect(&tris[i], &axes[j], &s.stair_openings);
                covered_below[j] += intersect(&axes[i], &tris[j], &s.stair_openings);
                above[i] += area;
                below[j] += area;
                if area > EPS {
                    self.horizontal.push(Deck {
                        from: i,
                        to: Some(j),
                        junction: false,
                        top: true,
                        area,
                    });
                    self.horizontal.push(Deck {
                        from: j,
                        to: Some(i),
                        junction: false,
                        top: false,
                        area,
                    });
                }
            }
        }
        for (i, r) in self.zones.iter().enumerate() {
            let ceiling = platte::flaeche(&r.contour)
                - self
                    .zones
                    .iter()
                    .find(|z| z.floor == r.floor + 1)
                    .map_or(0., |z| ausgeschnitten(&r.contour, &z.stair_openings));
            for (top, total, covered, shared) in [
                (true, ceiling, covered_above[i], above[i]),
                (false, r.area, covered_below[i], below[i]),
            ] {
                let protected = covered.max(shared).min(total);
                let area = total - protected;
                let joint = protected - shared;
                if joint > EPS {
                    self.horizontal.push(Deck {
                        from: i,
                        to: None,
                        junction: true,
                        top,
                        area: joint,
                    });
                }
                if area > EPS {
                    self.horizontal.push(Deck {
                        from: i,
                        to: None,
                        junction: false,
                        top,
                        area,
                    });
                }
            }
        }
    }
}

/// Anteil der Treppenöffnungen an einer Kontur. Die Öffnungen einer Platte
/// überlagern sich nie, ihre Flächen lassen sich addieren.
fn ausgeschnitten(kontur: &[Pt], loecher: &[(Pt, Pt)]) -> f64 {
    loecher.iter().map(|l| crate::mengen::room_cut(kontur, *l)).sum()
}
pub(super) fn intersect(left: &[[Pt; 3]], right: &[[Pt; 3]], loecher: &[(Pt, Pt)]) -> f64 {
    deckenanteile(left, right, loecher).0
}

/// Erst die Räume miteinander schneiden. Zwei gleich große Teilflächen im
/// selben Treppenloch können auf gegenüberliegenden Seiten liegen. Die
/// kleinere Einzelfläche ist dann keine gemeinsame Öffnung.
fn deckenanteile(left: &[[Pt; 3]], right: &[[Pt; 3]], loecher: &[(Pt, Pt)]) -> (f64, f64) {
    // Sutherland-Hodgman auf disjunkten Dreiecken auch für konkave Raumkonturen.
    let mut total = 0.;
    let mut offen = 0.;
    for a in left {
        for b in right {
            let mut p = a.to_vec();
            let sign = cross(b[1] - b[0], b[2] - b[0]).signum();
            for (u, v) in edges(b) {
                let mut out = Vec::with_capacity(6);
                for (s, t) in edges(&p) {
                    let h = cross(v - u, s - u) * sign;
                    let k = cross(v - u, t - u) * sign;
                    if h >= 0. {
                        out.push(s);
                    }
                    if (h > 0. && k < 0.) || (h < 0. && k > 0.) {
                        out.push(s + (t - s) * (h / (h - k)));
                    }
                }
                p = out;
                if p.len() < 3 {
                    break;
                }
            }
            if p.len() >= 3 {
                let brutto = platte::flaeche(&p);
                let anteil = ausgeschnitten(&p, loecher).min(brutto);
                total += brutto - anteil;
                offen += anteil;
            }
        }
    }
    (total, offen)
}

#[test]
fn treppenloch_nur_bei_ueberdeckung() {
    let feld = |a, b| {
        platte::dreiecke(&[Pt::new(a, 0.), Pt::new(b, 0.), Pt::new(b, 4.), Pt::new(a, 4.)])
    };
    let loch = [(Pt::new(1., 1.), Pt::new(3., 3.))];
    let links = feld(0., 2.);
    let rechts = feld(2., 4.);
    let (decke, oeffnung) = deckenanteile(&links, &rechts, &loch);
    assert!(oeffnung.abs() < EPS && decke.abs() < EPS);
    // Die Trennwand oben ist um einen halben Meter versetzt. Lediglich
    // 0,50 m × 2 m verbinden links unten und rechts oben.
    let rechts_oben = feld(1.5, 4.);
    let links_oben = feld(0., 1.5);
    let (decke, oeffnung) = deckenanteile(&links, &rechts_oben, &loch);
    assert!((decke - 1.).abs() < EPS && (oeffnung - 1.).abs() < EPS);
    let mut boden = 0.;
    let mut luft = 0.;
    for unten in [&links, &rechts] {
        for oben in [&links_oben, &rechts_oben] {
            let (fest, frei) = deckenanteile(unten, oben, &loch);
            boden += fest;
            luft += frei;
        }
    }
    assert!((boden - 12.).abs() < EPS && (luft - 4.).abs() < EPS);
}
