//! SAN-01, SAN-04 · Zugang der Wasserrechnungen zum Leitungsnetz. Gelesen
//! werden nur Punkte und Strecken der Gewerke Trinkwasser und Abwasser.
use super::*;
use crate::trinkwasser::{Netz, Punkt, Punktart, Strecke};

/// Trinkwasserstränge nach Strangnummer.
pub(crate) fn straenge(d: &Doc, b: &Book) -> BTreeMap<u16, Netz> {
    gewerk(d, b, Water)
}
/// SAN-04: Abwasserstränge. Die Übergabe ist der Anschluss an den Kanal, die
/// Entnahmestellen sind die Entwässerungsgegenstände.
pub(crate) fn abwasser(d: &Doc, b: &Book) -> BTreeMap<u16, Netz> {
    gewerk(d, b, Drain)
}
fn gewerk(d: &Doc, b: &Book, s: Service) -> BTreeMap<u16, Netz> {
    let g = &b.network;
    let mut out: BTreeMap<u16, Netz> = BTreeMap::new();
    if !g.points.values().any(|n| n.s == s) {
        return out;
    }
    let q = g.analyze(d, b);
    for (&id, n) in g.points.iter().filter(|(_, n)| n.s == s) {
        let bezug = if n.level_ok(b) {
            n.wall.as_ref().and_then(|m| m.position(n, d, b).err())
        } else {
            Some("Geschoss fehlt.".to_string())
        };
        let netz = out.entry(n.group).or_insert_with(|| Netz {
            strang: n.group,
            name: n.group_name(),
            ..Default::default()
        });
        netz.punkte.insert(
            id,
            Punkt {
                name: n.name.clone(),
                art: match n.role {
                    Source => Punktart::Uebergabe,
                    Tap => Punktart::Entnahme,
                    Open => Punktart::Offen,
                    _ => Punktart::Abzweig,
                },
                geschoss: n.ix,
                ebene: b.level_name(n.ix),
                raum: q.rooms.get(&id).cloned(),
                ort: n.p,
                hoehe: n.height(b),
                menge: n.load.filter(|_| n.role == Tap),
                gleichzeitigkeit: n.factor,
                bezug,
                objekt: n
                    .wall
                    .as_ref()
                    .and_then(|m| m.spuelenkennung())
                    .map(String::from),
            },
        );
    }
    for (&id, l) in &g.links {
        let Some(n) = g.points.get(&l.a).filter(|n| n.s == s) else {
            continue;
        };
        let (von, nach) = g.ends(l);
        if let Some(netz) = out.get_mut(&n.group) {
            netz.strecken.insert(
                id,
                Strecke {
                    von,
                    nach,
                    laenge: g.length(l, b),
                    nennmass: l.size[0],
                },
            );
        }
    }
    out
}

impl Network {
    /// Neue Entnahmestelle mit gerader Anschlussstrecke. Der Durchfluss bleibt
    /// offen, bis er im Leitungsnetz eingetragen ist.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn entnahme_anschliessen(
        &mut self,
        b: &Book,
        strang: u16,
        von: u32,
        (ix, p, z): (usize, Pt, f64),
        name: &str,
    ) -> Result<u32, String> {
        let rolle = self
            .points
            .get(&von)
            .filter(|n| n.s == Water && n.group == strang)
            .map(|n| n.role)
            .ok_or_else(|| format!("Punkt {von} gehört nicht zu Trinkwasser {strang:02}."))?;
        if rolle == Open {
            return Err("Offenes Ende zuerst als Abzweig weiterführen.".into());
        }
        let id = self.add(Water, strang, Tap, ix, b, p, z);
        if let Some(n) = self.points.get_mut(&id) {
            n.name = name.chars().take(64).collect();
        }
        self.connect(von, id, b)?;
        self.validate()?;
        Ok(id)
    }

    /// Durchfluss in l/h und Gleichzeitigkeit einer Entnahmestelle.
    pub(crate) fn entnahme_menge(
        &mut self,
        id: u32,
        menge: f64,
        gleichzeitigkeit: f64,
    ) -> Result<(), String> {
        let n = self
            .points
            .get_mut(&id)
            .filter(|n| n.s == Water && n.role == Tap)
            .ok_or_else(|| format!("Entnahmestelle {id} fehlt im Leitungsnetz."))?;
        n.load = Some(menge);
        n.factor = gleichzeitigkeit;
        self.validate()
    }
}

/// Synthetisches Netz der Prüffälle im Modell: Übergabe, zwei Abzweige und
/// drei Entnahmestellen. Punkte 1 bis 6, Strecken 7 bis 11.
#[cfg(test)]
pub(crate) fn pruefnetz(b: &Book) -> Network {
    let mut g = Network::default();
    let uebergabe = g.add(Water, 1, Source, 0, b, Pt::new(0., 0.), 0.);
    let erster = g.add(Water, 1, Junction, 0, b, Pt::new(10., 0.), 0.);
    let zweiter = g.add(Water, 1, Junction, 0, b, Pt::new(25., 0.), 0.);
    let nah = g.add(Water, 1, Tap, 0, b, Pt::new(10., 2.), 0.);
    let fern = g.add(Water, 1, Tap, 0, b, Pt::new(30., 0.), 0.);
    let hoch = g.add(Water, 1, Tap, 0, b, Pt::new(25., 0.), 4.);
    for (id, menge) in [(nah, 360.), (fern, 720.), (hoch, 360.)] {
        g.points.get_mut(&id).unwrap().load = Some(menge);
    }
    for (x, y) in [
        (uebergabe, erster),
        (erster, nah),
        (erster, zweiter),
        (zweiter, fern),
        (zweiter, hoch),
    ] {
        g.connect(x, y, b).unwrap();
    }
    g
}
/// SAN-04: Synthetisches Abwassernetz in Fließrichtung gezeichnet. Kanal 1,
/// Zusammenfluss 2, Fuß 3 und Kopf 4 der Falleitung, WC 5, Waschtisch 6,
/// Dusche 7, Lüftung über Dach 8. Strecken 9 (1-2), 10 (2-3), 11 (3-4),
/// 12 (4-5), 13 (4-6), 14 (2-7) und 15 (4-8).
#[cfg(test)]
pub(crate) fn abwassernetz(b: &Book) -> Network {
    let mut g = Network::default();
    for (rolle, name, x, y, z) in [
        (Source, "Kanal", 0., 0., -1.),
        (Junction, "Zusammenfluss", 4., 0., -0.92),
        (Junction, "Fuß", 8., 0., -0.84),
        (Junction, "Kopf", 8., 0., 2.8),
        (Tap, "WC", 10., 0., 2.84),
        (Tap, "Waschtisch", 8., 3., 2.89),
        (Tap, "Dusche", 6., 2., -0.84),
        (Open, "Lüftung über Dach", 8., 0., 6.),
    ] {
        let id = g.add(Drain, 1, rolle, 0, b, Pt::new(x, y), z);
        g.points.get_mut(&id).unwrap().name = name.into();
    }
    for (x, y) in [(1, 2), (2, 3), (3, 4), (4, 5), (4, 6), (2, 7), (4, 8)] {
        g.connect(x, y, b).unwrap();
    }
    g
}
#[cfg(test)]
impl Network {
    /// Höhe eines Punkts über dem Fertigfußboden seines Geschosses.
    pub(crate) fn probe_hoehe(&mut self, id: u32, z: f64) {
        self.points.get_mut(&id).unwrap().z = z;
    }
    pub(crate) fn probe_ort(&mut self, id: u32, p: Pt) {
        self.points.get_mut(&id).unwrap().p = p;
    }
    pub(crate) fn probe_menge(&mut self, id: u32, menge: Option<f64>) {
        self.points.get_mut(&id).unwrap().load = menge;
    }
    pub(crate) fn probe_gewicht(&self, id: u32) -> (Option<f64>, f64) {
        let n = &self.points[&id];
        (n.load, n.factor)
    }
    pub(crate) fn probe_verbinden(&mut self, a: u32, b: u32, book: &Book) -> u32 {
        self.connect(a, b, book).unwrap()
    }
    pub(crate) fn probe_entfernen(&mut self, id: u32) {
        self.detach(id);
        self.points.remove(&id);
    }
}
