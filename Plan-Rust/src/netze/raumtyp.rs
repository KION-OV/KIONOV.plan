//! BIM-35 · Netzpunkte und Leitungen in Raum- und Geschosstypen. Ein Typ hält
//! Punkte in seinen eigenen Koordinaten. Bindungen an Wand oder Leuchte
//! entstehen erst im Projekt, wenn die Kennungen der Bauteile feststehen.
use super::*;

/// Vorläufiger Geschossbezug bis [`Network::festlegen`].
const NEU: &str = "neu/";
/// Zusatz für Punkte, die noch an ihre Wandseite gebunden werden.
const WAND: &str = "/wand";
const TOL: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Netzpunkt {
    /// Ohne Kennung, Geschoss und Bindung. Ein leerer Name wird vergeben.
    punkt: Node,
    /// Teilnummer der Leuchte oder des Luftauslasses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anker: Option<u32>,
    /// Sitzt auf der Wandoberfläche.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    wand: bool,
}
impl Netzpunkt {
    pub fn titel(&self, nr: u32) -> String {
        if self.punkt.name.is_empty() {
            format!("{} {nr}", self.punkt.role.label())
        } else {
            self.punkt.name.clone()
        }
    }
    pub fn ort(&self) -> Pt {
        self.punkt.p
    }
    pub fn an(mut self, p: Pt) -> Self {
        self.punkt.p = p;
        self
    }
    pub fn anker(&self) -> Option<u32> {
        self.anker
    }
    /// Ohne seine Leuchte bleibt der Punkt frei stehen.
    pub fn anker_loesen(&mut self) {
        self.anker = None;
    }
    pub fn wand(&self) -> bool {
        self.wand
    }
    /// Unterschied in Lage und Ausführung.
    pub fn anders(&self, o: &Self) -> (bool, bool) {
        let (a, b) = (&self.punkt, &o.punkt);
        let lage = a.p.dist(b.p) > TOL || (a.z - b.z).abs() > TOL;
        let art = |n: &Node| (n.name.clone(), n.s, n.group, n.role, n.load, n.target, n.factor);
        (lage, art(a) != art(b))
    }
    /// Übernimmt Lage oder Ausführung von einem anderen Stand.
    pub fn mischen(&mut self, o: &Self, lage: bool, art: bool) {
        let (p, z) = if lage { (o.punkt.p, o.punkt.z) } else { (self.punkt.p, self.punkt.z) };
        if art {
            self.punkt = o.punkt.clone();
        }
        (self.punkt.p, self.punkt.z) = (p, z);
    }
}

/// Strecke zwischen zwei Netzpunkten. `a` und `b` sind Teilnummern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Leitung {
    pub a: u32,
    pub b: u32,
    pub mass: [f64; 2],
}

/// Wurde der Name nur aus Art und Nummer gebildet?
fn automatisch(n: &Node) -> bool {
    [n.role.label(), "Verteiler"].iter().any(|v| {
        n.name.strip_prefix(v).and_then(|r| r.strip_prefix(' ')).is_some_and(|r| r.parse::<u32>().is_ok())
    })
}
fn eigener_name(n: &Node, id: Id) -> String {
    let art = if n.role == Source && n.s == Power { "Verteiler" } else { n.role.label() };
    format!("{art} {id}")
}

impl Network {
    /// Punkt in den Koordinaten eines Typs. `teil` nennt die Teilnummer eines
    /// Bauteils.
    pub(crate) fn typpunkt(&self, id: u32, lage: impl Fn(Pt) -> Pt, teil: impl Fn(u32) -> Option<u32>) -> Option<Netzpunkt> {
        let n = self.points.get(&id)?;
        let name = if automatisch(n) { String::new() } else { n.name.clone() };
        let punkt = Node { id: 0, name, ix: 0, level: String::new(), p: lage(n.p), anchor: None, wall: None, ..n.clone() };
        let anker = n.anchor.as_ref().and_then(|(i, _)| teil(*i));
        Some(Netzpunkt { punkt, anker, wand: n.wall.is_some() || n.level.ends_with(WAND) })
    }
    /// Enden und Querschnitt einer Strecke mit den Kennungen des Projekts.
    pub(crate) fn strecke(&self, id: u32) -> Option<Leitung> {
        self.links.get(&id).map(|l| Leitung { a: l.a, b: l.b, mass: l.size })
    }
    pub(crate) fn strecken(&self) -> impl Iterator<Item = (u32, Leitung)> + '_ {
        self.links.values().map(|l| (l.id, Leitung { a: l.a, b: l.b, mass: l.size }))
    }
    pub(crate) fn geschoss(&self, id: u32) -> Option<usize> {
        self.points.get(&id).map(|n| n.ix)
    }
    pub(crate) fn punkte_im(&self, ix: usize) -> impl Iterator<Item = (u32, Pt)> + '_ {
        self.points.values().filter(move |n| n.ix == ix).map(|n| (n.id, n.p))
    }
    /// Punkt gleicher Art an dieser Stelle.
    pub(crate) fn punkt_an(&self, soll: &Netzpunkt, ix: usize, p: Pt) -> Option<u32> {
        let s = &soll.punkt;
        let gleich = |n: &&Node| {
            n.ix == ix && n.s == s.s && n.group == s.group && n.role == s.role && n.p.dist(p) <= 1e-3 && (n.z - s.z).abs() <= 1e-3
        };
        self.points.values().find(gleich).map(|n| n.id)
    }

    /// Schreibt einen Punkt, `bauteil` ist die Leuchte oder der Auslass dazu.
    pub(crate) fn punkt_schreiben(&mut self, id: Option<u32>, soll: &Netzpunkt, ix: usize, p: Pt, bauteil: Option<u32>) -> u32 {
        let id = id.unwrap_or_else(|| {
            self.counter += 1;
            self.counter
        });
        let mut n = Node { id, ix, p, ..soll.punkt.clone() };
        if n.name.is_empty() {
            n.name = self.points.get(&id).filter(|n| automatisch(n)).map_or_else(|| eigener_name(&n, id), |n| n.name.clone());
        }
        n.anchor = bauteil.map(|i| (i, format!("{NEU}{i}")));
        let wand = soll.wand && n.anchor.is_none() && wand::Mount::supported(&n);
        n.level = format!("{NEU}{ix}{}", if wand { WAND } else { "" });
        self.points.insert(id, n);
        id
    }
    pub(crate) fn strecke_schreiben(&mut self, id: Option<u32>, l: Leitung) -> u32 {
        let id = id.unwrap_or_else(|| {
            self.counter += 1;
            self.counter
        });
        self.links.insert(id, Link { id, a: l.a, b: l.b, size: l.mass });
        id
    }
    /// Entfernt den Punkt mit seinen Strecken.
    pub(crate) fn punkt_entfernen(&mut self, id: u32) {
        self.detach(id);
        self.points.remove(&id);
    }
    pub(crate) fn strecke_entfernen(&mut self, id: u32) {
        self.links.remove(&id);
    }

    /// Kopiert Punkte und die Strecken dazwischen. `bauteil` nennt die Kopie
    /// eines Bauteils. Liefert die Paare aus alter und neuer Nummer.
    pub(crate) fn kopieren(
        &mut self,
        punkte: &[u32],
        ix: usize,
        delta: Pt,
        bauteil: impl Fn(u32) -> Option<u32>,
    ) -> (Vec<(u32, u32)>, Vec<(u32, u32)>) {
        let mut neu: BTreeMap<Id, Id> = BTreeMap::new();
        for alt in punkte {
            let Some(mut n) = self.points.get(alt).cloned() else { continue };
            self.counter += 1;
            n.id = self.counter;
            if automatisch(&n) {
                n.name = eigener_name(&n, n.id);
            }
            (n.ix, n.p, n.level) = (ix, n.p + delta, format!("{NEU}{ix}"));
            n.anchor = n.anchor.and_then(|(i, _)| bauteil(i)).map(|i| (i, format!("{NEU}{i}")));
            if let Some(mut m) = n.wall.take() {
                // Möbel bekommen in der Kopie neue Kennungen, die Wand genügt.
                (m.sink, m.appliance, m.fridge) = (None, None, None);
                match bauteil(m.id) {
                    Some(w) => {
                        m.id = w;
                        n.wall = Some(m);
                    }
                    None => n.level += WAND,
                }
            }
            neu.insert(*alt, n.id);
            self.points.insert(n.id, n);
        }
        let innen: Vec<Link> =
            self.links.values().filter(|l| neu.contains_key(&l.a) && neu.contains_key(&l.b)).cloned().collect();
        let mut strecken = Vec::new();
        for l in innen {
            let id = self.strecke_schreiben(None, Leitung { a: neu[&l.a], b: neu[&l.b], mass: l.size });
            strecken.push((l.id, id));
        }
        (neu.into_iter().collect(), strecken)
    }

    /// Setzt die dauerhaften Kennungen neuer Punkte und bindet sie an ihre
    /// Wandseite. Gibt Punkte zurück, die dort frei bleiben.
    pub(crate) fn festlegen(&mut self, d: &Doc, b: &Book) -> Vec<String> {
        let neu: Vec<Id> = self.points.values().filter(|n| n.level.starts_with(NEU)).map(|n| n.id).collect();
        let mut frei = Vec::new();
        for id in neu {
            let Some(mut n) = self.points.get(&id).cloned() else { continue };
            let wand = n.level.ends_with(WAND);
            let kennung = |i: u32| b.identity.key(&format!("item/{i}"));
            n.level = b.identity.key(&format!("storey/{}", n.ix));
            if let Some((i, k)) = &mut n.anchor {
                *k = kennung(*i);
            }
            if let Some(m) = &mut n.wall {
                m.key = kennung(m.id);
            }
            if wand {
                match wand::Mount::nearest(&n, d, b) {
                    Ok(m) => n.wall = Some(m),
                    Err(_) => frei.push(n.name.clone()),
                }
            }
            self.points.insert(id, n);
        }
        frei
    }
}

/// Prüfanlage: Leuchte mit Schalter und Steckdose in einem Zimmer und eine
/// Zentrale im Flur. Die Leuchte ist an ihr Bauteil gebunden.
#[cfg(test)]
pub(crate) fn probe_zimmer(d: &Doc, b: &mut Book, leuchte: u32, [licht, schalter, dose, flur]: [Pt; 4]) {
    let mut n = std::mem::take(&mut b.network);
    let l = n.add(Power, 1, Light, 0, b, licht, 2.40);
    let punkt = n.points.get_mut(&l).unwrap();
    punkt.anchor = Some((leuchte, b.identity.key(&format!("item/{leuchte}"))));
    let s = n.add(Power, 1, Switch, 0, b, schalter, 0.35);
    let t = n.add(Power, 1, Socket, 0, b, dose, 0.35);
    for id in [s, t] {
        let m = wand::Mount::nearest(&n.points[&id], d, b).unwrap();
        n.points.get_mut(&id).unwrap().wall = Some(m);
    }
    n.add(Power, 1, Source, 0, b, flur, 1.40);
    n.connect(t, s, b).unwrap();
    n.connect(s, l, b).unwrap();
    b.network = n;
}
/// Punkte, Leitungslänge und die x-Werte der Steckdosen.
#[cfg(test)]
pub(crate) fn probe_stand(b: &Book) -> (usize, f64, Vec<f64>) {
    let n = &b.network;
    let dosen = n.points.values().filter(|p| p.role == Socket).map(|p| p.p.x).collect();
    (n.points.len(), n.links.values().map(|l| n.length(l, b)).sum(), dosen)
}
