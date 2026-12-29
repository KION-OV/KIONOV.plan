//! Gemeinsame Wandkörper für Grundriss, 3D, Detailvorschau und Materialauszug.
//! Meter. Außen liegt wie im Gebäudeschnitt links der Achse von a nach b.
//! Einfache L-Stöße auf Gehrung, T-Stöße bis an die durchgehende Wand.
use crate::{
    anschlusskante::{einbaulage, Einbaulage},
    detail::{Basis, Book, Spec},
    kern::{Doc, Item, Kind, Pt},
};
use std::collections::{BTreeMap, HashMap};

pub(crate) mod kopf;
pub(crate) mod wandform;

const EPS: f64 = 1e-7;
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lage {
    Aussen,
    Daemmung,
    Kern,
    Sturz,
    Innen,
    Massiv,
    Randbeton,
    /// BIM-04: Wandkern zwischen OK Rohdecke und OK FFB vor der Plattenkante.
    /// Gehört zur Wand, liegt aber außerhalb des Bodenaufbaus der Platte.
    Randfuss,
    /// BIM-04: Randbohle der Holzbalkendecke zwischen UK Balken und OK Rohdecke.
    Randholz,
    Randputz,
    Randdaemmung,
    /// BIM-39: Füllung einer Glastrennwand.
    Glas,
    /// BIM-39: Pfosten und Riegel einer Glastrennwand.
    Profil,
}
#[derive(Clone, Copy)]
pub(crate) struct Stueck {
    pub tuer: Option<u32>,
    pub polygon: [Pt; 4],
    pub unten: f64,
    pub oben: f64,
    pub lage: Lage,
    pub im_plan: bool,
    pub laibung: bool,
}
impl Stueck {
    pub(crate) fn volumen(&self) -> f64 {
        let [a, b, c, d] = self.polygon;
        cross(c - a, d - b).abs() * 0.5 * (self.oben - self.unten)
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Rahmen {
    pub mitte: f64,
    pub halb: f64,
    /// Seitlicher Abstand zwischen Rohbau und Stock.
    pub fuge: f64,
    /// DET-05: Rohbau bis Stock am Sturz samt Aufsatzkasten und an der Sohlbank.
    pub oben: f64,
    pub unten: f64,
    pub vorsprung: f64,
    pub abschluss: f64,
    pub division: Option<crate::typen::familie::Division>,
}
impl Rahmen {
    fn am_fenster(
        wand: &Spec,
        dicke: f64,
        profil: &Spec,
        e: &Einbaulage,
        breite: f64,
        hoehe: f64,
    ) -> Option<Self> {
        let r = profil.recess as f64 / 1000.;
        // Ein Rahmenprofil, das über die Innenfläche hinausragt, meldet DET-02
        // als Konflikt. Das Wandmodell behält dann den Rahmen aus dem Aufbau.
        let f = if r + e.rahmentiefe > dicke - EPS {
            profil.frame as f64 / 1000.
        } else {
            e.rahmentiefe
        };
        let g = e.fuge_seitlich;
        let (oben, unten) = (e.fuge_oben + e.aufsatz, e.fuge_unten);
        if r + f > dicke - EPS || breite <= 2. * (g + 0.065) || hoehe <= oben + unten + 0.13 {
            return None;
        }
        Some(Self {
            mitte: r + 0.5 * (f - dicke),
            halb: f * 0.5,
            fuge: g,
            oben,
            unten,
            vorsprung: profil.projection as f64 / 1000.,
            abschluss: (g + e.anschlag_seitlich).max(wand.inside as f64 / 1000.),
            division: None,
        })
    }
    /// Teilung der Fensterfamilie. Sie rechnet mit einer umlaufenden Fuge,
    /// abweichende Fugen oben und unten ändern nur die Glashöhe.
    fn teilung(&self, o: &Item, book: &Book) -> Option<crate::typen::familie::Division> {
        let mut d = book.types.division(o, self.fuge)?;
        let mehr = self.oben + self.unten - 2. * self.fuge;
        if mehr != 0. {
            d.height -= mehr;
        }
        (d.height > 0.).then_some(d)
    }
}
/// Auch beim IFC-Export gilt die im Wandmodell wirksame Fuge. Zu kleine
/// Ausschnitte oder ungeklärte Schichten erhalten kein fiktives Anschlussdetail.
pub(crate) fn rahmen_an(w: &Item, b: &Book, o: &Item) -> Option<Rahmen> {
    if o.kind != Kind::Window || o.host != w.id {
        return None;
    }
    let achse = Achse::neu(w, b)?;
    let spec = achse.spec.as_ref()?;
    let profil = b.windows.get(&o.id).unwrap_or(spec);
    let e = einbaulage(b, o.id, w.id, profil);
    let mut r = Rahmen::am_fenster(spec, w.thick, profil, &e, o.a.dist(o.b), o.height)?;
    r.division = r.teilung(o, b);
    Some(r)
}
#[derive(Default)]
pub(crate) struct Wand {
    pub teile: Vec<Stueck>,
    pub rahmen: HashMap<u32, Rahmen>,
    pub sockel: bool,
    pub(crate) lagen: Vec<(Lage, &'static str, f64)>,
    /// BIM-39: Raster einer Glastrennwand.
    pub(crate) glas: Option<crate::glaswand::Raster>,
    /// BIM-39: Türen dieser Wand mit gläsernem Blatt.
    pub(crate) glastueren: Vec<u32>,
    /// BIM-21: Lagen des Dachrands mit eigener Mengenzeile. Im eingeschossigen
    /// Haus liegen dort Sockel und Dachrand mit verschiedener Dicke.
    dachlagen: Vec<(Lage, &'static str, f64)>,
    gespeichert: bool,
    rand: Option<bool>,
}
#[derive(Debug)]
pub struct Menge {
    pub wall: u32,
    pub material: &'static str,
    pub mm: f64,
    /// Rechnerische Bezugsfläche bei der Nennstärke, kein Putzaufmaß.
    pub area: f64,
    pub volume: f64,
    pub confirmed: bool,
    pub edge: Option<bool>,
    pub edge_band: bool,
}

struct Achse<'a> {
    wand: &'a Item,
    u: Pt,
    v: Pt,
    len: f64,
    spec: Option<Spec>,
    gespeichert: bool,
    /// BIM-39: Diese Wand ist eine Glastrennwand.
    glas: bool,
}
impl<'a> Achse<'a> {
    fn neu(wand: &'a Item, book: &Book) -> Option<Self> {
        let len = wand.a.dist(wand.b);
        if !(len > EPS && wand.thick > EPS && wand.height > EPS) {
            return None;
        }
        let u = (wand.b - wand.a) * len.recip();
        let v = Pt::new(-u.y, u.x);
        let mm = (wand.thick * 1000.) as f32;
        let stored = book.walls.get(&wand.id);
        let s = stored.cloned().unwrap_or_else(|| Spec::for_wall(mm));
        // Widersprüche niemals durch Skalieren oder Erfinden von Schichten kaschieren.
        let glas = book.glaswaende.zu(wand.id).is_some(); // BIM-39
        let spec = (!glas && (s.total() - mm).abs() < 0.05 && s.range().is_ok()).then_some(s);
        let gespeichert = glas || (stored.is_some() && spec.is_some());
        Some(Self {
            wand,
            u,
            v,
            len,
            spec,
            gespeichert,
            glas,
        })
    }
    fn pos(&self, x: f64, d: f64) -> Pt {
        self.wand.a + self.u * x + self.v * (d - self.wand.thick * 0.5)
    }
    fn schichten(&self) -> Vec<(Lage, &'static str, f64)> {
        let Some(s) = &self.spec else {
            return vec![(Lage::Massiv, "Ungeschichtet", self.wand.thick)];
        };
        vec![
            (Lage::Aussen, if s.partition() { "Innenputz" } else { "Außenputz" }, s.outside as f64 / 1000.),
            (
                Lage::Daemmung,
                s.insulation_name(),
                s.insulation as f64 / 1000.,
            ),
            (Lage::Kern, s.core_name(), s.core as f64 / 1000.),
            (Lage::Innen, "Innenputz", s.inside as f64 / 1000.),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Anschluss {
    partner: usize,
    ende: i8,
} // +1 Anfang, -1 Ende, 0 T-Stoß
type Knoten = [Vec<Anschluss>; 2];

// Über die jeweils kleinere Trefferliste der X- und Y-Intervalle suchen.
// So bleibt auch bei vielen unabhängigen Wänden die Vorschau bedienbar.
fn anschluesse(a: &[Achse<'_>]) -> Vec<Knoten> {
    let mut result: Vec<Knoten> = (0..a.len()).map(|_| Default::default()).collect();
    let mut x = Vec::with_capacity(2 * a.len());
    let mut y = Vec::with_capacity(2 * a.len());
    for (i, w) in a.iter().enumerate() {
        for (j, p) in [w.wand.a, w.wand.b].into_iter().enumerate() {
            x.push((p.x, i, j, p));
            y.push((p.y, i, j, p));
        }
    }
    x.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    y.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    fn zwischen(v: &[(f64, usize, usize, Pt)], a: f64, b: f64) -> &[(f64, usize, usize, Pt)] {
        &v[v.partition_point(|p| p.0 < a.min(b) - EPS)
            ..v.partition_point(|p| p.0 <= a.max(b) + EPS)]
    }
    for (k, w) in a.iter().enumerate() {
        let xs = zwischen(&x, w.wand.a.x, w.wand.b.x);
        let ys = zwischen(&y, w.wand.a.y, w.wand.b.y);
        for &(_, i, j, p) in if xs.len() < ys.len() { xs } else { ys } {
            if i == k || result[i][j].len() > 3 {
                continue;
            }
            let d = p - w.wand.a;
            let t = dot(d, w.u);
            if t < -EPS || t > w.len + EPS || dot(d, w.v).abs() > EPS {
                continue;
            }
            let ende = if t < EPS {
                1
            } else if t > w.len - EPS {
                -1
            } else {
                0
            };
            result[i][j].push(Anschluss { partner: k, ende });
        }
    }
    result
}

// Die Schnittlinie der fertigen Flächen und diejenige jeder Materialgrenze
// werden an einem L jeweils von beiden Seiten aus demselben Punkt erzeugt.
fn versatz(
    a: &[Achse<'_>],
    idx: usize,
    seite: usize,
    knoten: &[Anschluss],
    d: f64,
    grenze: usize,
) -> f64 {
    let w = &a[idx];
    let richtung = if seite == 0 { 1. } else { -1. };
    let mut partner = None;
    let mut gerade = false;
    for k in knoten {
        let n = &a[k.partner];
        if cross(w.u, n.u).abs() < 1e-5 {
            if dot(w.u, n.u) * richtung * (k.ende as f64) < -0.99999 {
                gerade = true
            }
        } else if k.ende == 0 {
            partner = Some(*k);
            break;
        } else if partner.is_none_or(|old: Anschluss| a[old.partner].wand.thick < n.wand.thick) {
            partner = Some(*k)
        }
    }
    let Some(k) = partner else { return 0. };
    let n = &a[k.partner];
    let mut t = k.ende == 0;
    // BIM-39: An einer Glastrennwand gibt es keine Gehrung. Die massive Wand
    // läuft an der Ecke gerade bis zur Außenkante der Glaswand.
    if n.glas && !w.glas && !t && knoten.len() == 1 {
        let offset = d - w.wand.thick * 0.5;
        let q = -dot(w.u * richtung, n.v).signum() * n.wand.thick * 0.5;
        let x = cross(n.v * q - w.v * offset, n.u) / cross(w.u, n.u);
        return x.clamp(-w.len * 0.49, w.len * 0.49);
    }
    if knoten.len() > 1 && !t {
        if gerade {
            // Bei einem Rücksprung hat die durchgehende dickere Hülle Vorrang.
            if w.wand.thick + EPS < n.wand.thick {
                t = true
            } else if knoten.iter().any(|q| {
                cross(w.u, a[q.partner].u).abs() < 1e-5
                    && a[q.partner].wand.thick + EPS >= w.wand.thick
            }) {
                return 0.;
            }
        } else if knoten.len() == 2 {
            let other = knoten.iter().find(|q| q.partner != k.partner).unwrap();
            if cross(n.u, a[other.partner].u).abs() < 1e-5
                && (n.wand.thick - a[other.partner].wand.thick).abs() < EPS
            {
                t = true
            }
        } else {
            return 0.;
        }
    }
    let offset = d - w.wand.thick * 0.5;
    let q = if t {
        dot(w.u * richtung, n.v).signum() * n.wand.thick * 0.5
    } else {
        let sign = -richtung * k.ende as f64;
        if let (Some(_), Some(s)) = (&w.spec, &n.spec) {
            // Wenn beide Achsen am selben Ende beginnen, treffen Außen- und
            // Innenseite aufeinander. Die Gehrung bleibt dann geometrisch gerade.
            if sign > 0. && !s.partition() && !w.spec.as_ref().is_some_and(Spec::partition) {
                match grenze {
                    0 => -n.wand.thick * 0.5,
                    1 => s.outside as f64 / 1000. - n.wand.thick * 0.5,
                    2 => (s.outside + s.insulation) as f64 / 1000. - n.wand.thick * 0.5,
                    3 => n.wand.thick * 0.5 - s.inside as f64 / 1000.,
                    _ => n.wand.thick * 0.5,
                }
            } else {
                sign * offset * n.wand.thick / w.wand.thick
            }
        } else {
            sign * offset * n.wand.thick / w.wand.thick
        }
    };
    let x = cross(n.v * q - w.v * offset, n.u) / cross(w.u, n.u);
    // Bei fast parallelen Stummeln keine überlangen Gehrungsspitzen erzeugen.
    if x.abs() > 4. * (w.wand.thick + n.wand.thick) {
        0.
    } else {
        x.clamp(-w.len * 0.49, w.len * 0.49)
    }
}

struct Ausschnitt<'a> {
    item: &'a Item,
    links: f64,
    rechts: f64,
    unten: f64,
    oben: f64,
}

impl Wand {
    fn neu(
        achsen: &[Achse<'_>],
        i: usize,
        knoten: &Knoten,
        oeffnungen: &[&Item],
        book: &Book,
    ) -> Self {
        let w = &achsen[i];
        let lagen = w.schichten();
        let mut r = Self {
            teile: Vec::new(),
            lagen,
            gespeichert: w.gespeichert,
            rand: None,
            rahmen: HashMap::new(),
            sockel: false,
            dachlagen: Vec::new(),
            glas: None,
            glastueren: Vec::new(),
        };
        let mut ausschnitte = Vec::new();
        for &item in oeffnungen {
            let x = dot(item.a - w.wand.a, w.u);
            let y = dot(item.b - w.wand.a, w.u);
            let links = x.min(y).max(0.);
            let rechts = x.max(y).min(w.len);
            let unten = item.sill.max(0.);
            let oben = (item.sill + item.height).min(w.wand.height);
            if rechts > links + EPS && oben > unten + EPS {
                ausschnitte.push(Ausschnitt {
                    item,
                    links,
                    rechts,
                    unten,
                    oben,
                });
            }
        }
        ausschnitte.sort_by(|a, b| a.links.total_cmp(&b.links));
        r.glastueren = oeffnungen
            .iter()
            .filter(|o| book.oeffnungen.zu(o.id).is_some_and(crate::tuer::glasblatt))
            .map(|o| o.id)
            .collect(); // BIM-39
        let grenze = |d, ix| {
            [
                versatz(achsen, i, 0, &knoten[0], d, ix),
                w.len + versatz(achsen, i, 1, &knoten[1], d, ix),
            ]
        };
        // BIM-39: Pfosten, Riegel und Glas anstelle der Schichten.
        if let Some(g) = book.glaswaende.zu(w.wand.id) {
            let (p, q) = (grenze(0., 0), grenze(w.wand.thick, r.lagen.len()));
            // An der Ecke zweier Glaswände läuft die erste durch.
            let vorrang = |s: usize| {
                matches!(knoten[s].as_slice(), [k] if k.ende != 0 && achsen[k.partner].glas && i < k.partner)
            };
            let von = if vorrang(0) { p[0].min(q[0]) } else { p[0].max(q[0]) };
            let bis = if vorrang(1) { p[1].max(q[1]) } else { p[1].min(q[1]) };
            let cuts: Vec<_> = ausschnitte.iter().map(|o| ([o.links, o.rechts], [o.unten, o.oben])).collect();
            let raster = crate::glaswand::Raster::neu(g, [von, bis], w.wand.height, w.wand.thick, &cuts);
            r.lagen = vec![(Lage::Glas, "Trennwandglas", g.glas), (Lage::Profil, "Trennwandprofil", raster.tiefe)];
            r.teile.extend(raster.teile.iter().map(|t| {
                let (lage, halb) = match t.art {
                    crate::glaswand::Teilart::Glas => (Lage::Glas, g.glas / 2.),
                    _ => (Lage::Profil, raster.tiefe / 2.),
                };
                let (a, b) = (w.wand.thick / 2. - halb, w.wand.thick / 2. + halb);
                Stueck {
                    tuer: None,
                    polygon: [w.pos(t.x[0], a), w.pos(t.x[1], a), w.pos(t.x[1], b), w.pos(t.x[0], b)],
                    unten: t.z[0],
                    oben: t.z[1],
                    lage,
                    im_plan: raster.im_plan(t),
                    laibung: false,
                }
            }));
            r.glas = Some(raster);
            return r;
        }
        let mut d = 0.;
        let mut a = grenze(d, 0);
        for (j, &(lage, _, staerke)) in r.lagen.iter().enumerate() {
            if staerke <= EPS { continue; }
            let e = if j + 1 == r.lagen.len() {
                w.wand.thick
            } else {
                d + staerke
            };
            let b = grenze(e, j + 1);
            // Jede Öffnung erhält einen eigenen Bereich. Bei überschneidenden
            // Auflagern bleibt die betroffene Geometrie bis zur Klärung offen.
            let mut headers = Vec::new();
            if let Some(spec) = w.spec.as_ref().filter(|s| lage == Lage::Kern && s.partition()) {
                for (i,o) in ausschnitte.iter().enumerate() {
                    let Some([h,side]) = spec.opening_lintel(o.item) else { continue; };
                    let left = o.links - f64::from(side) / 1000.;
                    let right = o.rechts + f64::from(side) / 1000.;
                    let top = o.oben + f64::from(h) / 1000.;
                    if left < a[0].max(b[0]).max(0.) - EPS
                        || right > a[1].min(b[1]).min(w.len) + EPS
                        || top > w.wand.height + EPS
                        || (i > 0 && ausschnitte[i-1].rechts > left + EPS)
                        || ausschnitte.get(i+1).is_some_and(|next| next.links < right - EPS) {
                        continue;
                    }
                    headers.push((i,left,right,top));
                }
            }
            let mut streifen = |links: f64, rechts: f64, unten: f64, oben: f64, im_plan: bool| {
                if rechts - links <= EPS || oben - unten <= EPS {
                    return;
                }
                // Ein nahes Fenster darf die Gehrung nicht umkehren. Die
                // Randlinien werden an den beiden realen Endpunkten gekappt.
                let l = links.clamp(a[0], a[1]);
                let u = rechts.clamp(a[0], a[1]);
                let v = links.clamp(b[0], b[1]);
                let z = rechts.clamp(b[0], b[1]);
                if u - l <= EPS && z - v <= EPS {
                    return;
                }
                r.teile.push(Stueck {
                    tuer: None,
                    polygon: [w.pos(l, d), w.pos(u, d), w.pos(z, e), w.pos(v, e)],
                    unten,
                    oben,
                    lage,
                    im_plan,
                    laibung: false,
                });
            };
            let mut cursor = f64::NEG_INFINITY;
            let mut bodies = Vec::new();
            let mut next = 0;
            for (i,o) in ausschnitte.iter().enumerate() {
                if let Some(&(ix,left,right,top)) = headers.get(next) {
                    if ix == i {
                        next += 1;
                        let overlap = (next >= 2 && headers[next-2].2 > left + EPS)
                            || headers.get(next).is_some_and(|h| h.1 < right - EPS);
                        if !overlap {
                            streifen(cursor, left, 0., w.wand.height, true);
                            streifen(left, o.links, 0., o.oben, true);
                            streifen(o.rechts, right, 0., o.oben, true);
                            streifen(o.links, o.rechts, 0., o.unten, false);
                            streifen(left, right, top, w.wand.height, false);
                            bodies.push(Stueck {
                                tuer: Some(o.item.id),
                                polygon: [w.pos(left,d),w.pos(right,d),w.pos(right,e),w.pos(left,e)],
                                unten: o.oben, oben: top, lage: Lage::Sturz, im_plan: false, laibung: false,
                            });
                            cursor = right;
                            continue;
                        }
                    }
                }
                streifen(cursor, o.links, 0., w.wand.height, true);
                streifen(o.links, o.rechts, 0., o.unten, false);
                streifen(o.links, o.rechts, o.oben, w.wand.height, false);
                cursor = o.rechts;
            }
            streifen(cursor, f64::INFINITY, 0., w.wand.height, true);
            r.teile.extend(bodies);
            d = e;
            a = b;
        }
        if let Some(s) = &w.spec {
            for o in ausschnitte.iter().filter(|o| o.item.kind == Kind::Window) {
                let profil = book.windows.get(&o.item.id).unwrap_or(s);
                r.anschlag(w, o, profil, &einbaulage(book, o.item.id, w.wand.id, profil));
                if let Some(q) = r.rahmen.get_mut(&o.item.id) {
                    q.division = q.teilung(o.item, book);
                }
            }
        }
        r
    }
    fn anschlag(&mut self, w: &Achse<'_>, o: &Ausschnitt<'_>, s: &Spec, einbau: &Einbaulage) {
        let Some(wand) = &w.spec else { return };
        let r = s.recess as f64 / 1000.;
        let Some(rahmen) = Rahmen::am_fenster(
            wand,
            w.wand.thick,
            s,
            einbau,
            o.rechts - o.links,
            o.oben - o.unten,
        ) else {
            return;
        };
        let f = 2. * rahmen.halb;
        self.rahmen.insert(o.item.id, rahmen);
        // Wie im D02/D03: 3 mm Dichtband am Rahmen bleiben frei. Die beiden
        // Wangen enden unter dem Sturz, dessen Material nur einmal zählt.
        // DET-05: Seiten und Sturz mit ihrer eigenen Fuge und ihrem Anschlag.
        let streifen = |g: f64, anschlag: f64| {
            let h = g + anschlag;
            let putz = (wand.outside as f64 / 1000.).min(h * 0.46).min(0.009);
            let innen = (wand.inside as f64 / 1000.).min(g + 0.010);
            [(0., h - putz, h), (h - putz, h, h), (0., innen, innen)]
        };
        let seiten = streifen(einbau.fuge_seitlich, einbau.anschlag_seitlich);
        let sturz = streifen(einbau.fuge_oben, einbau.anschlag_oben);
        let lagen = [
            (Lage::Daemmung, 0., r - 0.003),
            (Lage::Aussen, 0., r - 0.003),
            (Lage::Innen, r + f, w.wand.thick),
        ];
        for (i, (lage, d, e)) in lagen.into_iter().enumerate() {
            let (von, bis, _) = seiten[i];
            let (sturz_von, sturz_bis, max) = sturz[i];
            let mut teil = |x: f64, y: f64, unten: f64, oben: f64, im_plan: bool| {
                // Ohne Fuge und Anschlag bleibt kein Streifen.
                if y - x <= EPS || oben - unten <= EPS {
                    return;
                }
                self.teile.push(Stueck {
                    tuer: None,
                    polygon: [w.pos(x, d), w.pos(y, d), w.pos(y, e), w.pos(x, e)],
                    lage,
                    unten,
                    oben,
                    im_plan,
                    laibung: true,
                })
            };
            teil(o.links + von, o.links + bis, o.unten, o.oben - max, true);
            teil(o.rechts - bis, o.rechts - von, o.unten, o.oben - max, true);
            teil(o.links, o.rechts, o.oben - sturz_bis, o.oben - sturz_von, false);
        }
    }
    // Außenbänder vor einer vorhandenen Plattenkante. Die Plattengeometrie
    // bleibt maßgebend. An der Achse endet das zusätzliche Material exakt.
    fn randlage(
        w: &Achse<'_>,
        p: &crate::gebaeude::Plate,
        eg: bool,
    ) -> (Option<bool>, Option<(f64, f64)>) {
        let Some(s) = &w.spec else {
            return (None, None);
        };
        let ring = &p.outline;
        if ring.len() < 3 {
            return (None, None);
        }
        let half = w.wand.thick * 0.5;
        let kern = half - (s.outside + s.insulation) as f64 / 1000.;
        let daemmung = if eg { s.perimeter } else { s.insulation } as f64 / 1000.;
        let putz = s.outside as f64 / 1000.;
        let ausladung = (kern + daemmung + putz).max(0.);
        // Randversatz an der Winkelhalbierenden. Die Plattenkante trägt
        // nur dann eine Fassade, wenn die Achse nach außen orientiert ist.
        let base = ring[0];
        let clockwise = ring
            .iter()
            .enumerate()
            .map(|(i, &a)| cross(a - base, ring[(i + 1) % ring.len()] - base))
            .sum::<f64>()
            > 0.;
        let edge = |i: usize| {
            if clockwise {
                ring[i % ring.len()]
            } else {
                ring[(ring.len() - i % ring.len()) % ring.len()]
            }
        };
        let mut slopes = None;
        for i in 0..ring.len() {
            let a = edge(i);
            let local = |v: Pt| dot(v - w.wand.a, w.u);
            let on_axis = |q: Pt| dot(q - w.wand.a, w.v).abs() <= EPS;
            // Die erste Ecke der durchgehenden Kante bestimmt die Gehrung.
            // Ein Zwischenpunkt in der importierten Kontur ist kein Wandstoß.
            if !on_axis(a) || on_axis(edge(i + ring.len() - 1)) {
                continue;
            }
            let mut end = i + 1;
            if !on_axis(edge(end)) {
                continue;
            }
            while end < i + ring.len() && on_axis(edge(end + 1)) {
                end += 1;
            }
            let b = edge(end);
            if local(a).min(local(b)) > EPS
                || local(a).max(local(b)) < w.len - EPS
            {
                continue;
            }

            if local(a) > local(b) {
                return (Some(false), None);
            }
            let slope = |u: Pt, v: Pt| {
                cross(u, v) / (u.dist(Pt::default()) * v.dist(Pt::default()) + dot(u, v))
            };
            let l = if a.dist(w.wand.a) < EPS {
                slope(a - edge(i + ring.len() - 1), w.u)
            } else {
                0.
            };
            let r = if b.dist(w.wand.b) < EPS {
                slope(w.u, edge(end + 1) - b)
            } else {
                0.
            };
            if !l.is_finite()
                || !r.is_finite()
                || l.abs().max(r.abs()) > 4.
                || w.len + (l + r) * ausladung <= EPS
            {
                return (Some(false), None);
            }
            slopes = Some((l, r));
            break;
        }
        (
            if slopes.is_some() {
                Some(true)
            } else {
                w.gespeichert.then_some(false)
            },
            slopes,
        )
    }
    fn platte(&mut self, w: &Achse<'_>, p: &crate::gebaeude::Plate, eg: bool) {
        let Some(s) = &w.spec else { return };
        let (edge, slopes) = Self::randlage(w, p, eg);
        self.rand = edge;
        let Some((l, r)) = slopes else { return };
        let half = w.wand.thick * 0.5;
        let kern = half - (s.outside + s.insulation) as f64 / 1000.;
        let daemmung = if eg { s.perimeter } else { s.insulation } as f64 / 1000.;
        let putz = s.outside as f64 / 1000.;
        let ausladung = (kern + daemmung + putz).max(0.);
        let mut streifen = |lage, material: &'static str, innen: f64, aussen: f64, unten: f64, oben: f64| {
            let i = innen.max(0.);
            if aussen <= i + EPS || oben <= unten + EPS {
                return;
            }
            let band = |d: f64| [w.pos(-l * d, half - d), w.pos(w.len + r * d, half - d)];
            let [a, b] = band(aussen);
            let [d, c] = band(i);
            self.teile.push(Stueck {
                tuer: None,
                polygon: [a, b, c, d],
                unten,
                oben,
                lage,
                im_plan: false,
                laibung: false,
            });
            // Der Wandkern kann unter und über der Randbohle stehen. Eine Lage,
            // eine Mengenzeile.
            if !self.lagen.iter().any(|l| l.0 == lage) {
                self.lagen.push((lage, material, aussen - innen));
            }
        };
        // Der Randbeton endet an OK Rohdecke. Darüber steht die Wand: Ihr Kern
        // reicht wie innerhalb der Platte bis auf die Rohdecke. Dämmung und
        // Putz laufen bis OK FFB durch.
        let rohdecke = -p.finish;
        if let Some(holz) = &p.holz {
            // Holzbalkendecke: Die Wand trägt die Balken. Ihr Kern reicht bis
            // UK Balken, die Randbohle schließt die Balkenlage bis OK Rohdecke.
            let auflager = holz.uk_balken(p.finish);
            streifen(Lage::Randfuss, s.core_name(), 0., kern, -p.depth(), auflager);
            streifen(Lage::Randholz, "Randbohle", 0., kern, auflager, rohdecke);
        } else {
            streifen(Lage::Randbeton, "Plattenrand", 0., kern, -p.depth(), rohdecke);
        }
        streifen(Lage::Randfuss, s.core_name(), 0., kern, rohdecke, 0.);
        streifen(
            Lage::Randdaemmung,
            if eg {
                "Perimeterdämmung"
            } else if s.wood {
                "Rand · Holzfaser"
            } else {
                "Rand · Mineralwolle"
            },
            kern,
            kern + daemmung,
            -p.depth(),
            0.,
        );
        if eg {
            self.sockel = true;
            // Am Sockel endet der Putz an der Geländekote.
            let tiefe = (s.ground as f64 / 1000.).min(p.depth());
            if tiefe > EPS && ausladung > EPS {
                let i = (kern + daemmung).max(0.);
                let band = |d: f64| [w.pos(-l * d, half - d), w.pos(w.len + r * d, half - d)];
                let [a, b] = band(ausladung);
                let [d, c] = band(i);
                self.teile.push(Stueck {
                    tuer: None,
                    polygon: [a, b, c, d],
                    unten: -tiefe,
                    oben: 0.,
                    lage: Lage::Randputz,
                    im_plan: false,
                    laibung: false,
                });
                self.lagen.push((Lage::Randputz, "Sockelputz", putz));
            }
        } else {
            streifen(
                Lage::Randputz,
                "Deckenrandputz",
                kern + daemmung,
                ausladung,
                -p.depth(),
                0.,
            );
        }
        self.rand = Some(true);
    }
    /// BIM-21: Dachrand über der obersten Wand. Die Dachplatte endet wie
    /// jede Geschossplatte an der Wandachse. Davor laufen Plattenrand,
    /// Randdämmung und Putz bis OK Dachplatte, die Fassade schließt bündig.
    /// `unten` ist UK Dachplatte über OK FFB des Geschosses.
    fn dachrand(&mut self, w: &Achse<'_>, p: &crate::gebaeude::Plate, unten: f64) {
        let Some(s) = &w.spec else { return };
        let (_, slopes) = Self::randlage(w, p, false);
        let Some((l, r)) = slopes else { return };
        let half = w.wand.thick * 0.5;
        let kern = half - (s.outside + s.insulation) as f64 / 1000.;
        let daemmung = s.insulation as f64 / 1000.;
        let putz = s.outside as f64 / 1000.;
        let oben = unten + p.depth();
        for (lage, material, innen, aussen) in [
            (Lage::Randbeton, "Dachrand", 0., kern),
            (
                Lage::Randdaemmung,
                if s.wood { "Dachrand · Holzfaser" } else { "Dachrand · Mineralwolle" },
                kern,
                kern + daemmung,
            ),
            (Lage::Randputz, "Dachrandputz", kern + daemmung, kern + daemmung + putz),
        ] {
            let i = innen.max(0.);
            if aussen <= i + EPS {
                continue;
            }
            let band = |d: f64| [w.pos(-l * d, half - d), w.pos(w.len + r * d, half - d)];
            let [a, b] = band(aussen);
            let [d, c] = band(i);
            self.teile.push(Stueck {
                tuer: None,
                polygon: [a, b, c, d],
                unten,
                oben,
                lage,
                im_plan: false,
                laibung: false,
            });
            if !self.dachlagen.iter().any(|q| q.0 == lage) {
                self.dachlagen.push((lage, material, aussen - i));
            }
        }
    }

    pub(crate) fn mengen(&self, wall: u32) -> Vec<Menge> {
        // BIM-21: Der Dachrand liegt über OK FFB, alle übrigen Randkörper darunter.
        let dachrand = |p: &Stueck| {
            matches!(p.lage, Lage::Randbeton | Lage::Randdaemmung | Lage::Randputz) && p.unten > EPS
        };
        let zeilen = self.lagen.iter().map(|l| (l, false)).chain(self.dachlagen.iter().map(|l| (l, true)));
        let mut result: Vec<Menge> = zeilen
            .filter(|((_, _, t), _)| *t > EPS)
            .map(|(&(lage, material, t), dach)| {
                let volume = self
                    .teile
                    .iter()
                    .filter(|p| p.lage == lage && dachrand(p) == dach)
                    .map(Stueck::volumen)
                    .sum::<f64>();
                Menge {
                    wall,
                    material,
                    mm: t * 1000.,
                    area: volume / t,
                    volume,
                    confirmed: self.gespeichert,
                    edge: self.rand,
                    edge_band: matches!(
                        lage,
                        Lage::Randbeton
                            | Lage::Randfuss
                            | Lage::Randholz
                            | Lage::Randputz
                            | Lage::Randdaemmung
                    ),
                }
            })
            .collect();
        for sturz in self.teile.iter().filter(|s| s.lage == Lage::Sturz) {
            let volume = sturz.volumen();
            let depth = sturz.polygon[0].dist(sturz.polygon[3]);
            result.push(Menge {
                wall, material: "Sturzbereich (Entwurf)", mm: depth * 1000.,
                volume, area: volume / depth, confirmed: false, edge: None, edge_band: false,
            });
        }
        result
    }
}

// Genau derselbe Anschlusszustand dient der Ableitung und dem Vollaufbau.
pub(crate) struct Bezug<'a> {
    achsen: &'a [Achse<'a>],
    knoten: &'a Knoten,
    i: usize,
    pub openings: &'a [&'a Item],
    deck: Option<(&'a crate::gebaeude::Plate, bool)>,
    /// BIM-21: Dachplatte über dem obersten Geschoss und ihre Unterkante
    /// über OK FFB des Geschosses.
    dach: Option<(&'a crate::gebaeude::Plate, f64)>,
    book: &'a Book,
}
impl<'a> Bezug<'a> {
    pub fn wall(&self) -> &'a Item {
        self.achsen[self.i].wand
    }
    pub fn spec(&self) -> Option<&'a Spec> {
        self.achsen[self.i].spec.as_ref()
    }
    pub fn neighbours(&self) -> [Vec<u32>; 2] {
        std::array::from_fn(|s| {
            self.knoten[s]
                .iter()
                .map(|j| self.achsen[j.partner].wand.id)
                .collect()
        })
    }
    pub fn limits(&self) -> Vec<[f64; 2]> {
        // Offsets der realen Schichtgrenzen. Geänderte Nachbarhöhe oder eine
        // verschobene Öffnung an der Nebenwand ändern diese Werte nicht.
        let w = &self.achsen[self.i];
        let layers = w.schichten();
        let mut d = 0.;
        let mut out = Vec::with_capacity(layers.len() + 1);
        for j in 0..=layers.len() {
            if j == layers.len() {
                d = w.wand.thick
            }
            out.push(std::array::from_fn(|s| {
                versatz(self.achsen, self.i, s, &self.knoten[s], d, j)
            }));
            if let Some(q) = layers.get(j) {
                d += q.2
            }
        }
        out
    }
    pub fn band(&self) -> (Option<bool>, Option<([f64; 3], bool)>) {
        let Some((p, eg)) = self.deck else {
            return (None, None);
        };
        let (edge, slope) = Wand::randlage(&self.achsen[self.i], p, eg);
        (edge, slope.map(|(l, r)| ([l, r, p.depth()], eg)))
    }
    pub fn build(&self) -> Wand {
        let mut wand = Wand::neu(self.achsen, self.i, self.knoten, self.openings, self.book);
        if wand.glas.is_some() {
            return wand; // BIM-39
        }
        if let Some((p, eg)) = self.deck.filter(|_| !self.spec().is_some_and(Spec::partition)) {
            wand.platte(&self.achsen[self.i], p, eg);
            crate::balkon::rand_oeffnen(&mut wand.teile, self.book, self.wall()); // BIM-32
        }
        if let Some((p, unten)) = self.dach.filter(|_| !self.spec().is_some_and(Spec::partition)) {
            wand.dachrand(&self.achsen[self.i], p, unten)
        }
        crate::durchbruch::stanzen(&mut wand.teile, self.book, self.wall()); // KOD-06
        wand
    }
}
pub(crate) fn for_each(doc: &Doc, book: &Book, mut visit: impl FnMut(Bezug<'_>)) {
    let mut fenster = HashMap::<u32, Vec<&Item>>::new();
    let mut achsen = Vec::new();
    for w in &doc.items {
        if w.kind == Kind::Wall {
            if let Some(a) = Achse::neu(w, book) {
                achsen.push(a)
            }
        } else if w.kind.is_opening() {
            fenster.entry(w.host).or_default().push(w);
        }
    }
    let knoten = anschluesse(&achsen);
    let deck = book.house.as_ref().and_then(|h| {
        let ix = h.position(achsen.first()?.wand.id);
        h.levels.get(ix).map(|f| (&f.plate, ix == 0))
    });
    let dach = achsen.first().and_then(|a| dachbezug(book, a.wand.id));
    for (i, w) in achsen.iter().enumerate() {
        visit(Bezug {
            achsen: &achsen,
            i,
            knoten: &knoten[i],
            openings: fenster.get(&w.wand.id).map_or(&[], Vec::as_slice),
            deck,
            dach,
            book,
        });
    }
}
fn erzeugen(doc: &Doc, book: &Book, nur: Option<u32>) -> BTreeMap<u32, Wand> {
    let mut model = BTreeMap::new();
    for_each(doc, book, |v| {
        let id = v.wall().id;
        if nur.is_none_or(|n| n == id) {
            model.insert(id, v.build());
        }
    });
    model
}
/// Für einen unveränderten Wandzug kommen als Nachbarn nur Achsen in Frage,
/// die einen der beiden Endpunkte schneiden. Die Anschlussregel ist identisch
/// zur vollständigen Ableitung und behält die ursprüngliche Reihenfolge.
pub(crate) fn einzelwand(doc: &Doc, book: &Book, w: &Item, openings: &[&Item]) -> Option<Wand> {
    let fits = |v: &Item, p: Pt| {
        p.x >= v.a.x.min(v.b.x) - 2. * EPS
            && p.x <= v.a.x.max(v.b.x) + 2. * EPS
            && p.y >= v.a.y.min(v.b.y) - 2. * EPS
            && p.y <= v.a.y.max(v.b.y) + 2. * EPS
    };
    let axes = doc
        .items
        .iter()
        .filter(|v| v.kind == Kind::Wall && (v.id == w.id || fits(v, w.a) || fits(v, w.b)))
        .filter_map(|v| Achse::neu(v, book))
        .collect::<Vec<_>>();
    let index = axes.iter().position(|v| v.wand.id == w.id)?;
    let connections = anschluesse(&axes);
    let deck = book.house.as_ref().and_then(|h| {
        let ix = h.position(w.id);
        h.levels.get(ix).map(|f| (&f.plate, ix == 0))
    });
    Some(
        Bezug {
            achsen: &axes,
            knoten: &connections[index],
            i: index,
            openings,
            deck,
            dach: dachbezug(book, w.id),
            book,
        }
        .build(),
    )
}
pub(crate) fn stuerze(doc: &Doc, book: &Book, w: &Item, openings: &[&Item]) -> Vec<Stueck> {
    if !book.walls.get(&w.id).is_some_and(|s| s.lintel_mm.is_some() || s.lintels.is_some()) {
        return Vec::new();
    }
    einzelwand(doc, book, w, openings).into_iter().flat_map(|wall| wall.teile)
        .filter(|t| t.lage == Lage::Sturz).collect()
}

/// Eine achsgleiche Außenwand endet teils am Randkörper der nächsten Ebene.
pub(crate) fn target_height(doc: &Doc, book: &Book, w: &Item) -> Result<f64, String> {
    let h = book.house.as_ref().ok_or("Geschoss fehlt.")?;
    if w.kind != Kind::Wall || w.a.dist(w.b) < 1e-6 {
        return Err("Wand wählen.".into());
    }
    let ix = book.level(w.id);
    let plate = h
        .levels
        .get(ix + 1)
        .map_or(&h.roof, |upper| &upper.plate);
    let u = (w.b - w.a) * (0.5 * w.thick / w.a.dist(w.b));
    let n = Pt::new(-u.y, u.x);
    if !crate::gelaende::contains_path(&plate.outline, &[w.a + n, w.b + n, w.b - n, w.a - n]) {
        if !passender_rand(doc, book, w)
            || !crate::gelaende::contains_path(&plate.outline, &[w.a, w.b, w.b + n, w.a + n])
        {
            return Err("Platte oder passender Randaufbau fehlt am Wandkopf.".into());
        }
    }
    if h.laeufe(ix).any(|s| crate::treppe::hits(w, s.hole())) {
        return Err("Wandkopf trifft die Treppenöffnung.".into());
    }
    Ok(h.levels[ix].clear)
}
/// Versetzte, geteilte oder anders geschichtete Gegenstücke brauchen eine eigene Prüfung.
pub(crate) fn passender_rand(doc: &Doc, book: &Book, wall: &Item) -> bool {
    let Some(h) = &book.house else { return false };
    let upper_ix = book.level(wall.id) + 1;
    let Some(upper) = h.levels.get(upper_ix) else { return false };
    let Some(lower) = Achse::neu(wall, book) else { return false };
    let Some(s) = &lower.spec else { return false };
    if s.partition() || s.insulation <= 0. {
        return false;
    }
    h.doc(doc, upper_ix).items.iter().any(|other| {
        if other.kind != Kind::Wall || other.a.dist(wall.a) > EPS
            || other.b.dist(wall.b) > EPS || (wall.thick - other.thick).abs() > EPS {
            return false;
        }
        let Some(axis) = Achse::neu(other, book) else { return false };
        let Some(top) = &axis.spec else { return false };
        if s.outside != top.outside || s.insulation != top.insulation
            || s.inside != top.inside || s.core != top.core || s.wood != top.wood {
            return false;
        }
        let mut rim = Wand::default();
        rim.platte(&axis, &upper.plate, false);
        rim.rand == Some(true) && rim.teile.iter().any(|t| t.lage == Lage::Randdaemmung)
    })
}

/// Dieselben Prismen wie im Wandmodell, ohne den Aufbau der Fenster und Wandstöße.
/// Die Platte gehört zum gerade geschnittenen Geschoss, auch wenn ein anderes aktiv ist.
pub(crate) fn randkoerper(
    doc: &Doc,
    book: &Book,
    plate: &crate::gebaeude::Plate,
    base: bool,
) -> Vec<Stueck> {
    let mut rim = Wand::default();
    for wall in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
        let Some(axis) = Achse::neu(wall, book) else { continue };
        if axis.spec.as_ref().is_some_and(|s| !s.partition()) {
            let mut teile = Wand::default();
            teile.platte(&axis, plate, base);
            crate::balkon::rand_oeffnen(&mut teile.teile, book, wall); // BIM-32
            rim.teile.append(&mut teile.teile);
        }
    }
    rim.teile
}

/// BIM-21: Dachplatte über einer Wand des obersten Geschosses. Eine Wand,
/// die BIM-10 bis an eine Dachfläche führt, läuft selbst weiter und braucht
/// keinen Dachrand.
fn dachbezug(book: &Book, wand: u32) -> Option<(&crate::gebaeude::Plate, f64)> {
    let h = book.house.as_ref()?;
    let ix = h.position(wand);
    if ix + 1 != h.levels.len() || book.volumes.forms.0.get(&wand).is_some_and(|f| f.head.is_some()) {
        return None;
    }
    Some((&h.roof, h.levels[ix].clear))
}

/// BIM-21: Dachrand des obersten Geschosses, dieselben Prismen wie im
/// Wandmodell. Höhen über OK FFB des Geschosses.
pub(crate) fn dachrandkoerper(doc: &Doc, book: &Book) -> Vec<Stueck> {
    let mut rim = Wand::default();
    for wall in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
        let Some(axis) = Achse::neu(wall, book) else { continue };
        if axis.spec.as_ref().is_some_and(|s| !s.partition()) {
            if let Some((p, unten)) = dachbezug(book, wall.id) {
                rim.dachrand(&axis, p, unten);
            }
        }
    }
    rim.teile
}

pub(crate) fn modell(doc: &Doc, book: &Book) -> BTreeMap<u32, Wand> {
    erzeugen(doc, book, None)
}
pub fn mengen(doc: &Doc, book: &Book) -> Vec<Menge> {
    let modell = modell(doc, book);
    // BIM-13: Was ein Dach über die Wandkrone hinaus führt, zählt zur Schicht.
    let koepfe = dachkoepfe(doc, book);
    modell
        .into_iter()
        .flat_map(|(id, w)| {
            let mut zeilen = w.mengen(id);
            for t in koepfe.iter().filter(|k| k.wand == id).flat_map(|k| &k.teile) {
                let Some(name) = w.lagen.iter().find(|l| l.0 == t.lage).map(|l| l.1) else { continue };
                if let Some(z) = zeilen.iter_mut().find(|z| z.material == name && !z.edge_band) {
                    let v = t.volumen();
                    z.volume += v;
                    z.area += v / (z.mm / 1000.);
                }
            }
            zeilen
        })
        .collect()
}
/// Wandköpfe unter den Dächern über diesem Geschossplan.
pub(crate) fn dachkoepfe(doc: &Doc, book: &Book) -> Vec<crate::baukoerper::dach::wand::Wandkopf> {
    use crate::baukoerper::dach::{daecher, wand};
    if !daecher(book).iter().any(|d| d.waende) {
        return Vec::new();
    }
    let Some(w) = doc.items.iter().find(|w| w.kind == Kind::Wall) else { return Vec::new() };
    let ix = book.house.as_ref().map_or(0, |h| h.position(w.id));
    wand::koepfe_ebene(doc, book, ix)
}
/// Vorschau als lokaler Entwurf. Die unveränderten Nachbarn bestimmen die Stöße.
pub(crate) fn vorschau(doc: &Doc, book: &Book, b: &Basis, s: &Spec) -> Vec<Menge> {
    let mut d = book.plan(doc, b.wall).clone();
    let mut details = Book::default();
    details.walls = book.walls.clone();
    details.windows = book.windows.clone();
    details.house = book.house.clone();
    details.oeffnungen = book.oeffnungen.clone(); // DET-05
    details.freiraeume = book.freiraeume.clone();
    details.glaswaende = book.glaswaende.clone(); // BIM-39
    details.durchbrueche = book.durchbrueche.clone(); // KOD-06
    if let Some(w) = d.items.iter_mut().find(|v| v.id == b.wall) {
        w.thick = s.total() as f64 / 1000.
    }
    details.store(b, s);
    erzeugen(&d, &details, Some(b.wall))
        .get(&b.wall)
        .map(|w| w.mengen(b.wall))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
