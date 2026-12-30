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

/// SAN-06: Synthetisches Beispiel zum Strangschema im Wohnhaus mit UG, EG und
/// OG. Prüffall und Fensterprobe nutzen dasselbe Netz. Punkte und Strecken
/// tragen feste Nummern, siehe Bericht `Test/SAN-06/Strangschema.md`.
pub(crate) fn strangbeispiel(b: &Book) -> Result<Network, String> {
    let mut g = Network::default();
    for (s, nr, rolle, name, ix, x, y, z) in [
        (Water, 1, Source, "Hausanschluss", 0, 7.4, 2.6, 1.6),
        (Water, 1, Riser, "Fuß A", 0, 7.4, 1.6, 1.6),
        (Water, 1, Riser, "Strang A EG", 1, 7.4, 1.6, 0.3),
        (Water, 1, Riser, "Strang A OG", 2, 7.4, 1.6, 0.3),
        (Water, 1, Riser, "Fuß B", 0, 10.4, 1.6, 1.6),
        (Water, 1, Riser, "Strang B EG", 1, 10.4, 1.6, 0.3),
        (Water, 1, Junction, "Verzug B", 1, 11.4, 1.6, 0.3),
        (Water, 1, Riser, "Strang B OG", 2, 11.4, 1.6, 0.3),
        (Water, 1, Tap, "Ausgussbecken", 0, 7.4, 0.8, 1.0),
        (Water, 1, Tap, "Waschtisch EG", 1, 6.6, 1.6, 0.6),
        (Water, 1, Tap, "WC EG", 1, 8.2, 1.6, 0.5),
        (Water, 1, Tap, "Spüle", 1, 11.4, 0.8, 0.6),
        (Water, 1, Tap, "Dusche", 2, 6.6, 1.6, 1.1),
        (Water, 1, Tap, "Waschtisch OG", 2, 11.4, 0.8, 0.6),
        (Water, 1, Tap, "Außenzapfstelle", 1, 8.9, 3.0, 0.5),
        (Water, 2, Source, "Warmwasserbereiter", 0, 6.9, 2.6, 1.6),
        (Water, 2, Riser, "Fuß W", 0, 6.9, 1.6, 1.6),
        (Water, 2, Riser, "Strang W EG", 1, 6.9, 1.6, 0.3),
        (Water, 2, Riser, "Strang W OG", 2, 6.9, 1.6, 0.3),
        (Water, 2, Tap, "Waschtisch EG", 1, 6.6, 1.4, 0.6),
        (Water, 2, Tap, "Dusche", 2, 6.6, 1.4, 1.1),
        (Drain, 1, Source, "Kanal", 0, 12.4, 3.0, -0.8),
        (Drain, 1, Riser, "Fuß S", 0, 8.0, 3.0, -0.7),
        (Drain, 1, Riser, "Strang S EG", 1, 8.0, 3.0, 0.1),
        (Drain, 1, Junction, "Verzug S", 1, 9.0, 3.0, 0.12),
        (Drain, 1, Riser, "Strang S OG", 2, 9.0, 3.0, 0.1),
        (Drain, 1, Open, "Lüftung über Dach", 2, 9.0, 3.0, 4.0),
        (Drain, 1, Tap, "WC EG", 1, 8.0, 3.8, 0.2),
        (Drain, 1, Tap, "WC OG", 2, 9.0, 3.8, 0.2),
        (Drain, 1, Tap, "Bodenablauf UG", 0, 10.0, 3.6, -0.1),
        (Drain, 1, Junction, "Zusammenfluss", 0, 10.0, 3.0, -0.75),
    ] {
        let id = g.add(s, nr, rolle, ix, b, Pt::new(x, y), z);
        if let Some(n) = g.points.get_mut(&id) {
            n.name = name.into();
        }
    }
    let kalt = [(1, 2), (2, 3), (3, 4), (2, 5), (5, 6), (6, 7), (7, 8)];
    let stellen = [(2, 9), (3, 10), (6, 11), (7, 12), (4, 13), (8, 14)];
    let warm = [(16, 17), (17, 18), (18, 19), (18, 20), (19, 21)];
    let kanal = [(22, 31), (31, 23), (23, 24), (24, 25), (25, 26), (26, 27)];
    let gegenstaende = [(24, 28), (26, 29), (31, 30)];
    for (x, y) in kalt.into_iter().chain(stellen).chain(warm).chain(kanal).chain(gegenstaende) {
        g.connect(x, y, b)?;
    }
    g.validate()?;
    Ok(g)
}
/// Synthetisches Netz der Prüffälle im Modell: Übergabe, zwei Abzweige und
/// drei Entnahmestellen. Punkte 1 bis 6, Strecken 7 bis 11.
/// PLN-16: Trinkwasser und Abwasser eines Waschtischs, jeweils mit einer
/// Strecke vom Schacht. Höhen über OK Fertigfußboden.
pub(crate) fn badanschluss(b: &Book, ix: usize, ort: Pt, [wasser, abwasser]: [f64; 2]) -> Result<Network, String> {
    let mut g = Network::default();
    for (s, name, z) in [(Water, "Waschtisch", wasser), (Drain, "Waschtisch", abwasser)] {
        let schacht = g.add(s, 1, Source, ix, b, ort + Pt::new(-1.1, 0.), 0.3);
        let id = g.add(s, 1, Tap, ix, b, ort, z);
        if let Some(n) = g.points.get_mut(&id) {
            n.name = name.into();
        }
        g.connect(schacht, id, b)?;
    }
    g.validate()?;
    Ok(g)
}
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
    /// Punkt im Grundriss und in der Höhe versetzen.
    pub(crate) fn probe_versetzen(&mut self, id: u32, x: f64, y: f64, z: f64) {
        let n = self.points.get_mut(&id).unwrap();
        (n.p, n.z) = (Pt::new(x, y), z);
    }
    pub(crate) fn probe_entfernen(&mut self, id: u32) {
        self.detach(id);
        self.points.remove(&id);
    }
}

impl Network {
    /// ENT-01. Der automatisch erzeugte Anschlusspunkt liegt mittig am Rücken
    /// des Objekts. Manuell versetzte und an eine Wand gebundene Punkte schützen.
    pub(crate) fn entnahme_mitfuehren(
        &mut self, b: &Book, strang: u16, id: u32, ix: usize, alt: Pt, nach: Pt,
    ) -> Result<bool, String> {
        let Some(n) = self.points.get_mut(&id) else { return Ok(false) };
        if n.s != Water || n.role != Tap || n.group != strang || n.ix != ix || !n.level_ok(b)
            || n.wall.is_some() || n.anchor.is_some() || n.p.dist(alt) > 1e-6
        {
            return Ok(false);
        }
        n.p = nach;
        if self.links.values().filter(|l| l.a == id || l.b == id).any(|l| self.length(l, b) < 0.001) {
            return Err(format!("Trinkwasser {strang} · Anschluss {id} würde auf den Nachbarpunkt fallen. Lage prüfen."));
        }
        Ok(true)
    }
}
