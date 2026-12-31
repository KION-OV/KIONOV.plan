//! KOD-05 · Prüfung aller Strecken und freier Räume am ganzen Modell.
//!
//! Wände, Platten, Treppen, Körper und Leitungen prüft unverändert
//! [`findings`](super::findings), dieselbe Rechnung wie bei den Varianten aus
//! KOD-01. Hier kommen Stützen, Träger und Möbel dazu, die nur die
//! Gesamtprüfung kennt, und der Fingerabdruck jedes beteiligten Bauteils.
use super::*;
pub(crate) use super::koerper::{hindernis, Modell};
use crate::kern::Item;
use serde_json::json;

/// Kleinste Unterschreitung, die als Mangel gilt, in Metern.
const RAND: f64 = 1e-5;

/// Kennung und Bezeichnung aller Leitungsnetze.
pub(crate) fn netze() -> Vec<(String, &'static str)> {
    SYSTEMS.iter().map(|s| (kennung(*s), s.title())).collect()
}
fn kennung(s: Service) -> String {
    serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

pub(crate) fn netz_der_strecke(b: &Book, id: u32) -> Option<String> {
    let l = b.network.links.get(&id)?;
    Some(kennung(b.network.points.get(&l.a)?.s))
}

/// Gerader Leitungsabschnitt mit Höhen im Gebäude.
#[derive(Clone, Debug)]
pub(crate) struct Strecke {
    pub id: u32,
    pub netz: String,
    pub titel: String,
    pub ix: usize,
    strang: (Service, u16),
    enden: [Id; 2],
    kante: Edge,
    size: [f64; 2],
}
/// KOD-06: Achse, Höhen im Gebäude und halbes Außenmaß einer Leitung in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rohr {
    pub a: Pt,
    pub b: Pt,
    pub z: [f64; 2],
    /// Halbe Breite und halbe Höhe.
    pub halb: [f64; 2],
}
impl Rohr {
    pub(super) fn neu(e: Edge, halb: [f64; 2]) -> Self {
        Self { a: e.a, b: e.b, z: [e.z0, e.z1], halb }
    }
}
/// Quader in Leserichtung `a` nach `b`, etwa ein Wartungsbereich.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Quader {
    /// Mitte der Vorderkante und der Rückseite im Grundriss.
    pub a: Pt,
    pub b: Pt,
    pub breite: f64,
    pub hoehe: f64,
    /// Unterkante über dem Gebäudenullpunkt.
    pub unten: f64,
}
impl Quader {
    fn kante(&self) -> Edge {
        let z = self.unten + self.hoehe * 0.5;
        Edge { a: self.a, b: self.b, z0: z, z1: z }
    }
    fn als_wand(&self) -> Item {
        Item { a: self.a, b: self.b, thick: self.breite, height: self.hoehe, ..Default::default() }
    }
    pub fn ecken(&self) -> [Pt; 4] {
        let n = normal(direction(self.a, self.b)) * (self.breite * 0.5);
        [self.a - n, self.b - n, self.b + n, self.a + n]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Treffer {
    /// Dauerhafte Kennung des getroffenen Bauteils.
    pub objekt: String,
    pub geschoss: Option<usize>,
    pub titel: String,
    pub p: Pt,
    pub z: f64,
    /// Kleinster gemessener Abstand in m, `None` bei einer Überschneidung.
    pub abstand: Option<f64>,
}
impl From<Hit> for Treffer {
    fn from(h: Hit) -> Self {
        Self { objekt: h.key, geschoss: h.geschoss, titel: h.title, p: h.p, z: h.z, abstand: h.abstand.filter(|_| !h.hard) }
    }
}

/// Lage eines Anschlusses: Geschoss, Grundriss, Höhe im Gebäude und Name.
pub(crate) fn anschluss(b: &Book, id: u32) -> Option<(usize, Pt, String)> {
    let n = b.network.points.get(&id).filter(|n| n.level_ok(b))?;
    Some((n.ix, n.p, format!("{} · {}", n.name, n.group_name())))
}
/// Anschlüsse des Geschosses für die Auswahl.
pub(crate) fn anschluesse(b: &Book, ix: usize) -> Vec<(u32, String)> {
    let punkte = b.network.points.values().filter(|n| n.ix == ix && n.level_ok(b));
    punkte.map(|n| (n.id, format!("{} · {}", n.name, n.group_name()))).collect()
}

/// Alle Strecken. Der zweite Wert nennt Strecken ohne gültigen Geschossbezug.
pub(crate) fn strecken(b: &Book) -> (Vec<Strecke>, Vec<u32>) {
    let g = &b.network;
    let (mut gut, mut offen) = (Vec::new(), Vec::new());
    for l in g.links.values() {
        let (a, t) = (&g.points[&l.a], &g.points[&l.b]);
        if !a.level_ok(b) || !t.level_ok(b) {
            offen.push(l.id);
            continue;
        }
        gut.push(Strecke {
            id: l.id,
            netz: kennung(a.s),
            titel: format!("{} · Strecke {}", a.group_name(), l.id),
            ix: a.ix,
            strang: (a.s, a.group),
            enden: [a.id, t.id],
            kante: Edge { a: a.p, b: t.p, z0: a.height(b), z1: t.height(b) },
            size: l.size,
        });
    }
    (gut, offen)
}

/// Halbe Breite und halbe Höhe in m.
fn halb(size: [f64; 2]) -> [f64; 2] {
    size.map(|v| v * 0.0005)
}
/// Rechteck aus vier Ecken als Prisma für [`wall_hit`].
fn prisma(k: &[Pt], unten: f64, oben: f64) -> Option<Item> {
    let [p, q, r, s] = <[Pt; 4]>::try_from(k).ok()?;
    (oben > unten).then(|| Item {
        a: (p + s) * 0.5,
        b: (q + r) * 0.5,
        thick: p.dist(s),
        height: oben - unten,
        ..Default::default()
    })
}
/// Umschließendes Rechteck eines Profils in seiner eigenen Lage.
fn huelle(s: &crate::stuetze::Stuetze) -> Vec<Pt> {
    use crate::stuetze::Querschnitt;
    let mut r = s.clone();
    r.querschnitt = Querschnitt::Rechteck { breite: s.querschnitt.breite(), tiefe: s.querschnitt.tiefe() };
    r.kontur()
}

/// Stützen, Träger und Möbel. `reserve` in m.
fn weitere(link: Option<Id>, e: Edge, size: [f64; 2], reserve: f64, d: &Doc, b: &Book) -> Vec<Treffer> {
    let [r, h] = halb(size);
    let mut out = Vec::new();
    let mut melden = |objekt: String, titel: String, hit: &dyn Fn(f64) -> Option<f64>| {
        if let Some((t, abstand)) = messen(hit, reserve, true) {
            out.push(Treffer { geschoss: None, objekt, titel, p: e.at(t), z: e.elevation(t), abstand });
        }
    };
    let hoehen = crate::stuetze::Hoehen::aus(b);
    for s in b.tragwerk.stuetzen.values() {
        let (unten, oben) = s.z(&hoehen);
        let objekt = format!("stuetze/{}", s.id);
        let titel = format!("Stütze {} · {}", s.kennung(), b.level_name(s.ebene));
        if let crate::stuetze::Querschnitt::Rund { durchmesser } = s.querschnitt {
            let achse = Edge { a: s.fuss, b: s.fuss, z0: unten, z1: oben };
            let radius = durchmesser * 0.5;
            melden(objekt, titel, &|c| pipe_hit(e, achse, r + radius + c, h + c));
        } else if let Some(k) = prisma(&huelle(s), unten, oben) {
            melden(objekt, titel, &|c| wall_hit(e, r, h, &k, unten, c));
        }
    }
    for t in b.tragwerk.traeger.values() {
        let (unten, oben) = t.z(&hoehen);
        if let Some(k) = prisma(&t.kontur(), unten, oben) {
            let titel = format!("Träger {} · {}", t.kennung(), b.level_name(t.ebene));
            melden(format!("traeger/{}", t.id), titel, &|c| wall_hit(e, r, h, &k, unten, c));
        }
    }
    for m in &b.volumes.furniture {
        let Some(ix) = m.ix(b).filter(|ix| floor(d, b, *ix).is_some()) else { continue };
        let unten = geschosshoehe(b, ix) + m.offset;
        if let Some(k) = prisma(&m.stellflaeche(), unten, unten + m.size[2]) {
            let titel = format!("{} · {}", m.name(), b.level_name(ix));
            melden(format!("moebel/{}", m.id), titel, &|c| wall_hit(e, r, h, &k, unten, c));
        }
    }
    let rohr = Rohr::neu(e, [r, h]);
    out.retain_mut(|t| {
        let Some(frei) = crate::durchbruch::frei(&t.objekt, link, &rohr, d, b) else { return true };
        t.abstand = Some(frei);
        frei + RAND < reserve
    });
    out
}
pub(crate) fn geschosshoehe(b: &Book, ix: usize) -> f64 {
    b.house.as_ref().map_or(0., |h| h.z(ix))
}

/// Wand mit dauerhafter Kennung und Geschoss.
pub(crate) fn wand<'a>(d: &'a Doc, b: &'a Book, objekt: &str) -> Option<(usize, &'a Doc, &'a Item)> {
    (0..b.house.as_ref().map_or(1, |h| h.levels.len())).find_map(|ix| {
        let plan = floor(d, b, ix)?;
        let gesucht = |w: &&Item| w.kind == Kind::Wall && b.identity.key(&format!("item/{}", w.id)) == objekt;
        plan.items.iter().find(gesucht).map(|w| (ix, plan, w))
    })
}

impl Strecke {
    /// Bezeichnung des Netzes, etwa „Zuluft“.
    pub fn gewerk(&self) -> &'static str {
        self.strang.0.title()
    }
    pub fn rohr(&self) -> Rohr {
        Rohr::neu(self.kante, halb(self.size))
    }
    /// Ein Anschluss auf der Wandoberfläche liegt halb in der Wand. Diese Wand
    /// ist sein Träger und kein Hindernis, solange die Strecke auf derselben
    /// Seite bleibt.
    fn an_der_wand(&self, b: &Book, w: &Item, objekt: &str) -> bool {
        let n = normal(direction(w.a, w.b));
        let seite = |p: Pt| dot(p - w.a, n);
        let [v0, v1] = [seite(self.kante.a), seite(self.kante.b)];
        let gebunden = |id: &Id| b.network.points[id].wall.as_ref().is_some_and(|m| m.key == objekt);
        let gleiche_seite = |fest: f64, frei: f64| frei * fest.signum() > -EPS;
        (gebunden(&self.enden[0]) && gleiche_seite(v0, v1)) || (gebunden(&self.enden[1]) && gleiche_seite(v1, v0))
    }
    /// Zwei Strecken eines Strangs, die nur ein kurzes Formstück trennt.
    fn benachbart(&self, andere: &Self, b: &Book) -> bool {
        let g = &b.network;
        let nah = self.size[0].max(self.size[1]) + andere.size[0].max(andere.size[1]);
        self.strang == andere.strang
            && g.links.values().any(|l| {
                let verbindet = |x: &[Id; 2], y: &[Id; 2]| x.contains(&l.a) && y.contains(&l.b);
                (verbindet(&self.enden, &andere.enden) || verbindet(&andere.enden, &self.enden))
                    && g.length(l, b) * 1000. <= nah
            })
    }

    /// Bauteile, die überschnitten sind oder näher als `reserve` (m) liegen.
    pub fn gegen_bauteile(&self, modell: &Modell, reserve: f64, d: &Doc, b: &Book) -> Vec<Treffer> {
        let c = Config { link: Some(self.id), size: self.size, tray: 0., part: reserve * 1000., ..Config::default() };
        let leer = Network::default();
        let mut out: Vec<Treffer> = befunde(self.kante, c, &leer, d, b, true, modell).into_iter().map(Treffer::from).collect();
        out.retain(|t| {
            t.geschoss.is_some() || wand(d, b, &t.objekt).is_none_or(|(_, _, w)| !self.an_der_wand(b, w, &t.objekt))
        });
        out.extend(weitere(Some(self.id), self.kante, self.size, reserve, d, b));
        out.retain(|t| t.abstand.is_none_or(|a| a < reserve - RAND));
        out
    }
    /// Andere Leitung überschnitten oder näher als `reserve` (m). Innerhalb
    /// eines Strangs zählt nur die Überschneidung.
    pub fn gegen_leitung(&self, andere: &Self, reserve: f64, b: &Book) -> Option<Treffer> {
        let (a,t) = (self.kante,andere.kante);
        let rand = (self.size[0].max(self.size[1]) + andere.size[0].max(andere.size[1])) * 0.0005 + reserve;
        let getrennt = |a:f64,b:f64,c:f64,d:f64| a.max(b) + rand < c.min(d) || c.max(d) + rand < a.min(b);
        if getrennt(a.a.x,a.b.x,t.a.x,t.b.x) || getrennt(a.a.y,a.b.y,t.a.y,t.b.y)
            || getrennt(a.z0,a.z1,t.z0,t.z1) {
            return None;
        }
        if self.enden.iter().any(|e| andere.enden.contains(e)) || self.benachbart(andere, b) {
            return None;
        }
        let ([r, h], [s, k]) = (halb(self.size), halb(andere.size));
        let reserve = if self.strang == andere.strang { 0. } else { reserve };
        let hit = |c: f64| pipe_hit(self.kante, andere.kante, r + s + c, h + k + c);
        let (t, abstand) = messen(&hit, reserve, true)?;
        abstand.is_none_or(|a| a < reserve - RAND).then(|| Treffer {
            geschoss: None,
            objekt: format!("route/{}", andere.id),
            titel: andere.titel.clone(),
            p: self.kante.at(t),
            z: self.kante.elevation(t),
            abstand,
        })
    }
}

/// Alles, was in einem freizuhaltenden Raum steht.
pub(crate) fn im_raum(modell: &Modell, q: &Quader, leitungen: &[Strecke], d: &Doc, b: &Book) -> Vec<Treffer> {
    let e = q.kante();
    let size = [q.breite * 1000., q.hoehe * 1000.];
    let c = Config { size, tray: 0., part: 0., ..Config::default() };
    let mut out: Vec<Treffer> =
        befunde(e, c, &Network::default(), d, b, false, modell).into_iter().filter(|h| h.hard).map(Treffer::from).collect();
    // Der Quader hat gerade Enden. Gegen dünne Stäbe rechnet die Leitungsprüfung
    // mit runden Enden, deshalb hier die Gegenrichtung: Stab gegen Quader.
    let kasten = q.als_wand();
    for t in &b.volumes.turns {
        if t.guard.enabled {
            let frei = t.layout(&b.volumes, b).is_ok_and(|l| {
                l.rails.iter().all(|r| {
                    let stab = Edge { a: r.a, b: r.b, z0: r.z0, z1: r.z1 };
                    wall_hit(stab, 0.0225, 0.0225, &kasten, q.unten, 0.).is_none()
                })
            });
            out.retain(|x| x.objekt != t.guard.id || !frei);
        }
    }
    out.extend(weitere(None, e, size, 0., d, b));
    for l in leitungen {
        let [r, h] = halb(l.size);
        if let Some(t) = wall_hit(l.kante, r, h, &kasten, q.unten, 0.) {
            out.push(Treffer {
                geschoss: None,
                objekt: format!("route/{}", l.id),
                titel: l.titel.clone(),
                p: l.kante.at(t),
                z: l.kante.elevation(t),
                abstand: None,
            });
        }
    }
    out
}

/// Für diese Überschneidung liegt eine noch gültige Durchbruchsanfrage vor.
pub(crate) fn angefragt(strecke: u32, objekt: &str, d: &Doc, b: &Book) -> bool {
    let anfragen = b.network.inquiries.iter();
    anfragen.filter(|r| r.link == strecke && r.object == objekt).any(|r| r.current(&b.network, d, b))
}

/// KOD-06: Breite und Höhe dieser Anfrage in mm.
pub(crate) fn anfragemass(strecke: u32, objekt: &str, d: &Doc, b: &Book) -> Option<[f64; 2]> {
    let anfragen = b.network.inquiries.iter();
    let mut hier = anfragen.filter(|r| r.link == strecke && r.object == objekt);
    hier.find(|r| r.current(&b.network, d, b)).map(|r| r.size)
}
/// KOD-06: Alle Öffnungen der Platte unter Geschoss `ix` außer Treppen und
/// hergestellten Durchbrüchen.
pub(crate) fn plattenoeffnungen(b: &Book, ix: usize) -> Vec<Vec<Pt>> {
    let mut ringe = bereiche(b, ix);
    if let Some(h) = &b.house {
        if let Some(l) = h.levels.get(ix) {
            ringe.extend(koerper::zugoeffnungen(b,ix,h.z(ix),l.plate.depth()));
        }
    }
    ringe
}

/// Fingerabdruck eines beteiligten Bauteils. Jede Änderung an Lage, Maß,
/// Aufbau, Öffnungen oder Höhe ergibt einen anderen Wert. `None`, wenn es das
/// Bauteil nicht mehr gibt.
pub(crate) fn fingerabdruck(objekt: &str, d: &Doc, b: &Book) -> Option<String> {
    let wert = if let Some((art, id)) = objekt.split_once('/').filter(|(a, _)| EIGENE.contains(a)) {
        eigener_stand(art, id, d, b)?
    } else if let Some((ix, plan, w)) = wand(d, b, objekt) {
        let offen: Vec<&Item> = plan.items.iter().filter(|o| o.host == w.id && o.kind.is_opening()).collect();
        json!([w, offen, b.walls.get(&w.id), geschosshoehe(b, ix)])
    } else {
        baukoerper(objekt, b)?
    };
    crate::folgen::checksum(&wert).ok()
}
pub(crate) fn eigener_koerper(key: &str) -> bool {
    matches!(key.split_once('/'), Some(("schornstein" | "schacht" | "rampe", _)))
}
const EIGENE: [&str; 7] = ["route", "stuetze", "traeger", "moebel", "schornstein", "schacht", "rampe"];
fn eigener_stand(art: &str, id: &str, d: &Doc, b: &Book) -> Option<serde_json::Value> {
    if art == "moebel" {
        let m = b.volumes.furniture.iter().find(|m| m.id == id)?;
        return Some(json!([m, geschosshoehe(b, m.ix(b)?)]));
    }
    let id: u32 = id.parse().ok()?;
    let hoehen = crate::stuetze::Hoehen::aus(b);
    Some(match art {
        "stuetze" => b.tragwerk.stuetzen.get(&id).map(|s| json!([s, s.z(&hoehen)]))?,
        "traeger" => b.tragwerk.traeger.get(&id).map(|t| json!([t, t.z(&hoehen)]))?,
        "schornstein" | "schacht" | "rampe" => koerper::stand(art, id, d, b)?, // KOD-06
        _ => {
            let l = b.network.links.get(&id)?;
            let ende = |id: Id| b.network.points.get(&id).filter(|n| n.level_ok(b)).map(|n| (n.p, n.height(b)));
            json!([l.size, ende(l.a)?, ende(l.b)?])
        }
    })
}
pub(super) fn plattenstand(objekt: &str, b: &Book) -> Option<String> {
    crate::folgen::checksum(&baukoerper(objekt, b)?).ok()
}

fn baukoerper(objekt: &str, b: &Book) -> Option<serde_json::Value> {
    if let Some(h) = &b.house {
        let gleich = |k: String| b.identity.key(&k) == objekt;
        if let Some(ix) = (0..h.levels.len()).find(|ix| gleich(format!("slab/{ix}"))) {
            let mut stand = vec![json!(h.levels[ix].plate), json!(h.z(ix)), json!(h.loecher(ix)), json!(plattenoeffnungen(b, ix))];
            let gefuehrt: Vec<_> = b.teilebenen.bereiche.values().filter(|l| l.art.gefuehrt() && l.offen_auf(ix)).collect();
            if !gefuehrt.is_empty() {
                stand.push(json!(gefuehrt));
            }
            return Some(json!(stand));
        }
        if gleich("roof-slab".into()) {
            let letzte = h.levels.len() - 1;
            let mut ringe = dachloecher(b);
            ringe.extend(koerper::zugoeffnungen(b,h.levels.len(),h.top(),h.roof.depth()));
            return Some(json!([h.roof, h.z(letzte) + h.levels[letzte].clear, ringe]));
        }
        if let Some(s) = h.stairs.iter().find(|s| gleich(format!("stair/{}", s.kennung().schluessel()))) {
            return Some(json!([s, h.z(s.lower), s.rise(h)]));
        }
    }
    if let Some(v) = b.volumes.bodies.iter().find(|v| v.id == objekt) {
        return Some(json!([v, v.z(b)]));
    }
    let t = b.volumes.turns.iter().find(|t| t.id == objekt || t.guard.id == objekt)?;
    Some(json!([t, t.layout(&b.volumes, b).ok().map(|l| l.height)]))
}

/// Versuchsnetz für Tests und Prüfbilder: gerade Strecke eines Netzes.
pub(crate) fn beispielstrecke(
    b: &mut Book,
    netz: &str,
    gruppe: u16,
    ix: usize,
    [von, nach]: [Pt; 2],
    z: f64,
    size: [f64; 2],
) -> Result<[u32; 3], String> {
    verbinden(b, netz, gruppe, [(ix, von), (ix, nach)], z, size)
}
/// KOD-06: Steigleitung von Höhe `z` in Geschoss `ix` bis `z` darüber.
pub(crate) fn beispielsteig(b: &mut Book, netz: &str, p: Pt, ix: usize, z: f64, size: [f64; 2]) -> Result<[u32; 3], String> {
    verbinden(b, netz, 1, [(ix, p), (ix + 1, p)], z, size)
}
fn verbinden(
    b: &mut Book,
    netz: &str,
    gruppe: u16,
    [(ix, von), (jx, nach)]: [(usize, Pt); 2],
    z: f64,
    size: [f64; 2],
) -> Result<[u32; 3], String> {
    let s = SYSTEMS.into_iter().find(|s| kennung(*s) == netz).ok_or("Netz unbekannt.")?;
    let ende = *Role::roles(s).iter().find(|r| r.demand()).unwrap_or(&Open);
    let mut g = std::mem::take(&mut b.network);
    let x = g.add(s, gruppe, Source, ix, b, von, z);
    let y = g.add(s, gruppe, ende, jx, b, nach, z);
    let id = g.connect(x, y, b);
    if let Some(l) = id.as_ref().ok().and_then(|id| g.links.get_mut(id)) {
        l.size = size;
    }
    b.network = g;
    Ok([x, y, id?])
}
/// Ändert die Größe einer Strecke, in mm.
#[cfg(test)]
pub(crate) fn groesse(b: &mut Book, strecke: u32, size: [f64; 2]) {
    b.network.links.get_mut(&strecke).expect("Strecke").size = size;
}
