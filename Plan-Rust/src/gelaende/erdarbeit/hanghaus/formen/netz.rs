//! LAND-02 · Geländenetz bearbeiten: Punkte, Bruchkanten, Höhenlinien,
//! Aussparungen und Bearbeitungsgrenze.
//!
//! [`Eingriff`] ist die gemeinsame Fachoperation für die Hand und den
//! KI-Agenten. Sie ändert nur die Parameter der Studie. Das Netz entsteht
//! daraus jedes Mal neu, die Messung bleibt unverändert.
use super::*;
use std::collections::{BTreeSet, HashSet};
pub(super) mod diagonale;
mod schutz;
use diagonale::Diagonale;
use terrain::PUNKTE;

/// So nah an einem Punkt gilt eine Angabe als dieser Punkt.
const FANG: f64 = 0.01;
/// Höhenunterschied, bis zu dem eine Höhenlinie eine Kante kreuzen darf.
const KREUZHOEHE: f64 = 0.005;
/// Eigene Bruchkanten einer Studie, zusätzlich zu denen der Vermessung.
pub(super) const KANTEN: usize = 2000;

/// Bearbeitungsgrenze. Ihr Ring ist eine Zwangskante mit festen Höhen, damit
/// das Netz außerhalb von Änderungen im Inneren unberührt bleibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Zone {
    ring: Vec<usize>,
    /// Bruchkanten, die der Ring teilt, mit den festen Punkten dazwischen.
    cuts: Vec<([usize; 2], Vec<usize>)>,
    /// Nur H1: Die künstlichen Rasterlinien galten beim Setzen noch.
    raster: bool,
    /// Festgehaltener Stand außerhalb. Ältere Grenzen kennen ihn nicht und
    /// schützen nur das Geländenetz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fest: Option<schutz::Fest>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(super) enum Eingriff {
    PunktSetzen {
        x: f64,
        y: f64,
        #[serde(default)]
        hoehe: Option<f64>,
    },
    PunkteVersetzen {
        punkte: Vec<String>,
        #[serde(default)]
        dx: f64,
        #[serde(default)]
        dy: f64,
        #[serde(default)]
        dz: f64,
    },
    PunktLoeschen {
        punkt: String,
    },
    KanteErzwingen {
        von: String,
        bis: String,
        #[serde(default)]
        verbinden: bool,
    },
    KanteLoesen {
        von: String,
        bis: String,
    },
    /// Freie Netzkante von → bis durch die andere Diagonale ersetzen.
    DiagonaleDrehen {
        von: String,
        bis: String,
    },
    KanteVersetzen {
        von: String,
        bis: String,
        /// Meter quer zur Kante, positiv nach rechts in Richtung von → bis.
        #[serde(default)]
        quer: f64,
        #[serde(default)]
        dz: f64,
        /// Die geradeaus anschließenden Kanten mitnehmen.
        #[serde(default)]
        zug: bool,
    },
    Hoehenlinie {
        hoehe: f64,
        linie: Vec<[f64; 2]>,
        #[serde(default)]
        geschlossen: bool,
    },
    AussparungSetzen {
        ring: Vec<[f64; 2]>,
    },
    AussparungEntfernen {
        nummer: usize,
    },
    GrenzeSetzen {
        ring: Vec<[f64; 2]>,
    },
    GrenzeAufheben {},
}

/// Kreuzung einer neuen Kante mit einer vorhandenen.
pub(super) struct Kreuzung {
    ort: Pt,
    kante: String,
    vorhanden: f64,
    neu: f64,
}

/// Punkte auf einer Strecke in Laufrichtung, einschließlich der Enden.
fn auf_strecke(t: &Terrain, [a, b]: [usize; 2], bis: usize) -> Vec<usize> {
    let (p, q) = (t.points[a].p, t.points[b].p);
    let mut list = (0..bis.min(t.points.len()))
        .filter(|&i| i == a || i == b || terrain::on(t.points[i].p, p, q))
        .collect::<Vec<_>>();
    list.sort_by(|&i, &j| p.dist(t.points[i].p).total_cmp(&p.dist(t.points[j].p)));
    list
}
/// Höhe einer Kante an einem Ort. Zwischenpunkte zählen mit.
fn hoehe_auf(t: &Terrain, e: [usize; 2], q: Pt) -> f64 {
    let list = auf_strecke(t, e, t.points.len());
    let start = t.points[e[0]].p;
    let d = start.dist(q);
    let k = list
        .windows(2)
        .position(|w| start.dist(t.points[w[1]].p) >= d)
        .unwrap_or(list.len().saturating_sub(2));
    let (a, b) = (&t.points[list[k]], &t.points[list[k + 1]]);
    a.z + (b.z - a.z) * (a.p.dist(q) / a.p.dist(b.p)).clamp(0., 1.)
}
fn gleich(e: &[usize; 2], a: usize, b: usize) -> bool {
    *e == [a, b] || *e == [b, a]
}
pub(super) fn punkte(v: &[[f64; 2]]) -> R<Vec<Pt>> {
    if v.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e5) {
        return Err("Koordinaten in lokalen Metern bis ±100 km angeben.".into());
    }
    Ok(v.iter().map(|&[x, y]| Pt::new(x, y)).collect())
}
fn millimeter(dz: f64) -> R<i32> {
    if !dz.is_finite() || dz.abs() > 10. {
        return Err("Höhenversatz bis ±5 m angeben.".into());
    }
    Ok((dz * 1000.).round() as i32)
}
pub(super) fn meter(x: f64) -> String {
    format!("{:.2}", if x.abs() < 0.005 { 0. } else { x }).replace('.', ",")
}
fn ort(p: Pt) -> String {
    format!("X {} · Y {}", meter(p.x), meter(p.y))
}

// Aufbau des Netzes aus den Parametern.
impl Forms {
    pub(super) fn raster_geloest(&self) -> bool {
        match &self.zone {
            Some(z) => !z.raster,
            None => !self.edges.is_empty(),
        }
    }
    /// Punkte des Ausgangsgeländes an ihre neue Lage setzen. Liegt ein Punkt
    /// auf einer Bruchkante, knickt sie dort ab.
    pub(super) fn punkte_umlegen(&self, t: &mut Terrain, plot: &[Pt]) -> R<()> {
        if self.moves.is_empty() && self.zone.is_none() {
            return Ok(());
        }
        t.breaks = t.elementar(&t.breaks, t.points.len());
        for (&k, &p) in &self.moves {
            if !movable(t, k) {
                return Err("Punkte auf der Grundstücksgrenze behalten ihre Lage.".into());
            }
            if !p.x.is_finite() || !p.y.is_finite() || !terrain::within(p, plot) {
                return Err(format!(
                    "Punkt {} innerhalb des Grundstücks halten.",
                    t.points[k].code
                ));
            }
            t.points[k].p = p;
        }
        Ok(())
    }
    /// Bearbeitungsgrenze und Aussparungen. `t` enthält bereits alle Punkte
    /// und Bruchkanten der Studie.
    pub(super) fn ringe_einsetzen(&self, t: &mut Terrain) -> R<()> {
        let n = t.points.len();
        if let Some(z) = &self.zone {
            if z.ring.len() > 64 || z.punkte().any(|i| i >= n) {
                return Err("Bearbeitungsgrenze verweist auf fehlende Punkte.".into());
            }
            let ring = z.ring.iter().map(|&i| t.points[i].p).collect::<Vec<_>>();
            platte::pruefe(&ring).map_err(|e| format!("Bearbeitungsgrenze · {e}"))?;
            if !terrain::enclosed(&ring, &t.plot()) {
                return Err("Die Bearbeitungsgrenze liegt außerhalb des Grundstücks.".into());
            }
            for (e, cuts) in &z.cuts {
                let k = t.breaks.iter().position(|b| b == e).ok_or(
                    "Eine Bruchkante läuft über die Bearbeitungsgrenze und fehlt jetzt. Zuerst die Grenze aufheben.",
                )?;
                t.breaks.remove(k);
                let mut a = e[0];
                for &b in cuts.iter().chain([&e[1]]) {
                    t.breaks.push([a, b]);
                    a = b;
                }
            }
            for (&a, &b) in z.ring.iter().zip(z.ring.iter().cycle().skip(1)) {
                if !t.breaks.iter().any(|e| gleich(e, a, b)) {
                    t.breaks.push([a, b]);
                }
            }
            if let Some(f) = &z.fest {
                let da = t.breaks.iter().copied().collect::<HashSet<_>>();
                t.breaks.extend(
                    f.kanten
                        .iter()
                        .filter(|&&[a, b]| !da.contains(&[a, b]) && !da.contains(&[b, a])),
                );
            }
        }
        for ring in &self.holes {
            if ring.iter().any(|&i| !movable(t, i)) {
                return Err("Aussparung innerhalb des Grundstücks setzen.".into());
            }
            t.holes.push(ring.clone());
        }
        Ok(())
    }
    /// Gemeinsame Punkte an Kreuzungen. Die Höhe gibt die vorhandene Kante vor.
    pub(super) fn schnittpunkte(&self, t: &mut Terrain) -> R<()> {
        let mut paare = Vec::new();
        for e in &self.joined {
            if !self.edges.contains(e) {
                return Err("Verbundene Bruchkante fehlt.".into());
            }
            let teile = self.stuecke(*e);
            for &neu in &teile {
                let andere = t.breaks.iter().filter(|b| !teile.contains(b));
                paare.extend(andere.map(|&b| (b, neu)));
            }
        }
        for h in &t.holes {
            for (&a, &b) in h.iter().zip(h.iter().cycle().skip(1)) {
                paare.extend(t.breaks.iter().map(|&k| (k, [a, b])));
            }
        }
        for (vorhanden, neu) in paare {
            let at = |i: usize| t.points[i].p;
            let Some(p) =
                terrain::crossing_point(at(vorhanden[0]), at(vorhanden[1]), at(neu[0]), at(neu[1]))
            else {
                continue;
            };
            if t.points.iter().any(|n| n.p.dist(p) < 1e-5) {
                continue;
            }
            if t.points.len() >= PUNKTE {
                return Err(format!(
                    "Zu viele Schnittpunkte. Höchstens {PUNKTE} Punkte."
                ));
            }
            let z = hoehe_auf(t, vorhanden, p);
            let code = frei("K", |s| t.points.iter().any(|n| n.code == s));
            t.points.push(terrain::Node { code, p, z });
        }
        Ok(())
    }
}
fn frei(vorsilbe: &str, belegt: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|k| format!("{vorsilbe}{k}"))
        .find(|s| !belegt(s))
        .unwrap()
}

// Eingriffe.
impl Forms {
    pub(super) fn zonenring(&self, t: &Terrain) -> Option<Vec<Pt>> {
        let z = self.zone.as_ref()?;
        z.ring
            .iter()
            .map(|&i| t.points.get(i).map(|n| n.p))
            .collect()
    }
    /// Grund, warum ein Punkt fest bleibt.
    pub(super) fn gesperrt(&self, s: &Study, k: usize) -> Option<&'static str> {
        if k >= s.ansprechbar {
            return Some("ist ein berechneter Schnittpunkt");
        }
        if !movable(&s.surface, k) {
            return Some("liegt auf der Grundstücksgrenze und bleibt fest");
        }
        let grund = self.hang_sperrt(s, k).or_else(|| self.verkehr_sperrt(s, k));
        if grund.is_some() {
            return grund;
        }
        let ring = self.zonenring(&s.surface)?;
        (!terrain::within(s.surface.points[k].p, &ring))
            .then_some("liegt nicht innerhalb der Bearbeitungsgrenze")
    }
    pub(super) fn finde(s: &Study, code: &str) -> R<usize> {
        let k = s.surface.points.iter().position(|n| n.code == code.trim());
        match k {
            Some(k) if k < s.ansprechbar => Ok(k),
            Some(_) => Err(format!(
                "{code} ist ein berechneter Schnittpunkt und lässt sich nicht ansprechen."
            )),
            None => Err(format!("Punkt {code} gibt es in diesem Gelände nicht.")),
        }
    }
    /// Neue Lage eines Punktes. Auch das Ziehen im Lageplan läuft hierüber.
    pub(super) fn lege(&mut self, grund: &Terrain, k: usize, p: Pt) {
        let n = grund.points.len();
        if k >= n {
            if let Some(node) = self.nodes.get_mut(k - n) {
                node.p = p;
            }
        } else if grund.points[k].p.dist(p) < 1e-9 {
            self.moves.remove(&k);
        } else {
            self.moves.insert(k, p);
        }
    }
    pub(super) fn hebe(&mut self, k: usize, mm: i32) -> R<()> {
        let neu = self.changes.get(&k).copied().unwrap_or(0) + mm;
        if neu.abs() > 5000 {
            return Err("Je Punkt ist ein Höhenversatz bis ±5 m möglich.".into());
        }
        if neu == 0 {
            self.changes.remove(&k);
        } else {
            self.changes.insert(k, neu);
        }
        Ok(())
    }
    /// Vorhandener Punkt am selben Ort.
    pub(super) fn fang(&self, s: &Study, p: Pt) -> Option<usize> {
        let n = s.grund.points.len();
        (0..n)
            .map(|i| (i, s.surface.points[i].p))
            .chain(self.nodes.iter().enumerate().map(|(i, q)| (n + i, q.p)))
            .filter(|(_, q)| q.dist(p) < FANG)
            .min_by(|a, b| a.1.dist(p).total_cmp(&b.1.dist(p)))
            .map(|(i, _)| i)
    }
    pub(super) fn neuer_punkt(
        &mut self,
        s: &Study,
        vorsilbe: &str,
        p: Pt,
        z: Option<f64>,
    ) -> R<usize> {
        let t = &s.surface;
        if !terrain::within(p, &t.plot()) {
            return Err(format!("{} liegt nicht innerhalb des Grundstücks.", ort(p)));
        }
        if self
            .zonenring(t)
            .is_some_and(|ring| !terrain::within(p, &ring))
        {
            return Err(format!(
                "{} liegt nicht innerhalb der Bearbeitungsgrenze.",
                ort(p)
            ));
        }
        let z = match z {
            Some(z) if z.is_finite() && z.abs() <= 1e5 => z,
            Some(_) => return Err("Höhe in Metern prüfen.".into()),
            None => t
                .height(&s.tin, p)
                .ok_or_else(|| format!("{} liegt in einer Aussparung.", ort(p)))?,
        };
        let k = s.grund.points.len() + self.nodes.len();
        if k >= PUNKTE {
            return Err(format!("Das Netz fasst höchstens {PUNKTE} Punkte."));
        }
        let code = frei(vorsilbe, |c| {
            t.points.iter().chain(&self.nodes).any(|n| n.code == c)
        });
        self.nodes.push(terrain::Node { code, p, z });
        Ok(k)
    }
    /// Ringpunkte aus vorhandenen und neuen Punkten.
    fn ring(&mut self, s: &Study, vorsilbe: &str, ring: &[[f64; 2]]) -> R<Vec<usize>> {
        if !(3..=64).contains(&ring.len()) {
            return Err("3 bis 64 Eckpunkte angeben.".into());
        }
        let ids = punkte(ring)?
            .into_iter()
            .map(|p| match self.fang(s, p) {
                Some(k) => Ok(k),
                None => self.neuer_punkt(s, vorsilbe, p, None),
            })
            .collect::<R<Vec<_>>>()?;
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err("Zwei Ecken fallen auf denselben Punkt.".into());
        }
        Ok(ids)
    }
    pub(super) fn stelle(&self, s: &Study, k: usize) -> Pt {
        let n = s.grund.points.len();
        if k < n {
            s.surface.points[k].p
        } else {
            self.nodes[k - n].p
        }
    }
    pub(super) fn hoehe(&self, s: &Study, k: usize) -> f64 {
        match s.surface.points.get(k) {
            Some(n) if k < s.ansprechbar => n.z,
            _ => self.nodes[k - s.grund.points.len()].z,
        }
    }
    /// Vorhandene Kanten, die nach dem Eintragen einer eigenen Kante noch
    /// gelten. Bei H1 entfallen dann die künstlichen Rasterlinien.
    fn bleibende<'a>(&self, s: &'a Study) -> &'a [[usize; 2]] {
        if s.hill && self.zone.is_none() && !s.site.forms().raster_geloest() {
            &[]
        } else {
            &s.surface.breaks
        }
    }
    /// Eine Kante eintragen. Kreuzungen sind nur mit gemeinsamem Punkt möglich.
    pub(super) fn kante(
        &mut self,
        s: &Study,
        [a, b]: [usize; 2],
        erlaubt: impl Fn(&Kreuzung) -> bool,
    ) -> R<usize> {
        let t = &s.surface;
        let (p, q) = (self.stelle(s, a), self.stelle(s, b));
        let breaks = self.bleibende(s);
        if a == b {
            return Err("Zwei verschiedene Punkte wählen.".into());
        }
        if self.edges.iter().chain(breaks).any(|e| gleich(e, a, b)) {
            return Err("Diese Kante gibt es bereits.".into());
        }
        if !terrain::enclosed(&[p, q], &t.plot()) || !t.clear_of_holes(&[p, q]) {
            return Err("Die Kante verlässt das Gelände oder führt durch eine Aussparung.".into());
        }
        if self
            .zonenring(t)
            .is_some_and(|ring| !terrain::enclosed(&[p, q], &ring))
        {
            return Err("Die Kante liegt nicht innerhalb der Bearbeitungsgrenze.".into());
        }
        let laenge = p.dist(q);
        let kreuzungen = breaks
            .iter()
            .filter(|e| !e.contains(&a) && !e.contains(&b))
            .filter_map(|&e| {
                let k = terrain::crossing_point(p, q, t.points[e[0]].p, t.points[e[1]].p)?;
                let (z0, z1) = (self.hoehe(s, a), self.hoehe(s, b));
                Some(Kreuzung {
                    ort: k,
                    kante: format!("{}–{}", t.points[e[0]].code, t.points[e[1]].code),
                    vorhanden: hoehe_auf(t, e, k),
                    neu: z0 + (z1 - z0) * p.dist(k) / laenge,
                })
            })
            .collect::<Vec<_>>();
        if let Some(k) = kreuzungen.iter().find(|k| !erlaubt(k)) {
            return Err(format!(
                "Kreuzt die Kante {} bei {}. Dort liegt sie auf {} m, die neue Kante auf {} m.",
                k.kante,
                ort(k.ort),
                meter(k.vorhanden),
                meter(k.neu)
            ));
        }
        if self.edges.len() >= KANTEN {
            return Err(format!("Höchstens {KANTEN} eigene Bruchkanten."));
        }
        self.edges.push([a, b]);
        if !kreuzungen.is_empty() {
            self.joined.insert([a, b]);
        }
        Ok(kreuzungen.len())
    }
    fn benutzt(&self, k: usize) -> Option<&'static str> {
        if self.edges.iter().any(|e| e.contains(&k)) {
            Some("eine Bruchkante")
        } else if self.slope.iter().any(|b| b.a == k || b.b == k) {
            Some("eine Böschung")
        } else if self.holes.iter().any(|h| h.contains(&k)) {
            Some("eine Aussparung")
        } else if self
            .zone
            .as_ref()
            .is_some_and(|z| z.punkte().any(|i| i == k))
        {
            Some("die Bearbeitungsgrenze")
        } else if self
            .hang
            .as_ref()
            .is_some_and(|h| h.anschluesse.iter().any(|a| a.punkte.contains(&k)))
        {
            Some("einen Anschluss")
        } else {
            None
        }
    }
    /// Entfernt einen unbenutzten Planungspunkt und rückt die Indizes nach.
    fn entferne(&mut self, grund: usize, k: usize) {
        let nach = |i: usize| if i > k { i - 1 } else { i };
        self.nodes.remove(k - grund);
        self.changes = std::mem::take(&mut self.changes)
            .into_iter()
            .filter(|(i, _)| *i != k)
            .map(|(i, mm)| (nach(i), mm))
            .collect();
        for b in &mut self.slope {
            (b.a, b.b) = (nach(b.a), nach(b.b));
        }
        self.joined = self.joined.iter().map(|e| e.map(nach)).collect();
        for i in self
            .edges
            .iter_mut()
            .flatten()
            .chain(self.holes.iter_mut().flatten())
        {
            *i = nach(*i);
        }
        if let Some(z) = &mut self.zone {
            z.entferne(k);
        }
        if let Some(h) = &mut self.hang {
            h.entferne(k);
        }
    }
    /// Entfernt die Punkte eines Rings, die nur für ihn entstanden sind.
    fn aufraeumen(&mut self, grund: usize, mut ids: Vec<usize>, vorsilbe: &str) {
        ids.sort_unstable();
        ids.dedup();
        for k in ids.into_iter().rev() {
            if k >= grund
                && self.nodes[k - grund].code.starts_with(vorsilbe)
                && self.benutzt(k).is_none()
            {
                self.entferne(grund, k);
            }
        }
    }
    fn ohne_grenze(&self, grund: usize) -> Self {
        let mut f = self.clone();
        if let Some(z) = f.zone.take() {
            f.aufraeumen(grund, z.punkte().collect(), "BG");
        }
        f
    }

    /// Führt einen Eingriff aus und beschreibt ihn. Das Netz ist danach neu zu
    /// bilden, erst dabei zeigen sich Folgen für Mauern und Gruben.
    pub(super) fn eingriff(&self, s: &Study, e: &Eingriff) -> R<(Self, String)> {
        let grund = s.grund.points.len();
        if s.ansprechbar != grund + self.nodes.len() {
            return Err("Zuerst die Eingaben der Vorschau korrigieren.".into());
        }
        let code = |k: usize| s.surface.points[k].code.clone();
        let mut f = self.clone();
        let text = match e {
            Eingriff::PunktSetzen { x, y, hoehe } => {
                let p = punkte(&[[*x, *y]])?[0];
                if let Some(k) = f.fang(s, p) {
                    return Err(format!(
                        "An dieser Stelle liegt bereits Punkt {}. Diesen Punkt bearbeiten.",
                        code(k)
                    ));
                }
                f.neuer_punkt(s, "NEU", p, *hoehe)?;
                let n = f.nodes.last().unwrap();
                format!("{} bei {} auf {} m gesetzt", n.code, ort(p), meter(n.z))
            }
            Eingriff::PunkteVersetzen {
                punkte: namen,
                dx,
                dy,
                dz,
            } => {
                let ids = namen
                    .iter()
                    .map(|n| Self::finde(s, n))
                    .collect::<R<BTreeSet<_>>>()?;
                let ids = ids.into_iter().collect::<Vec<_>>();
                f.versetze(s, &ids, punkte(&[[*dx, *dy]])?[0], millimeter(*dz)?)?;
                format!(
                    "{} versetzt um X {} · Y {} · Höhe {} m",
                    ids.iter().map(|&k| code(k)).collect::<Vec<_>>().join(", "),
                    meter(*dx),
                    meter(*dy),
                    meter(*dz)
                )
            }
            Eingriff::PunktLoeschen { punkt } => {
                let k = Self::finde(s, punkt)?;
                if k < grund {
                    return Err(format!(
                        "{punkt} gehört zum Ausgangsgelände und bleibt erhalten."
                    ));
                }
                if let Some(wer) = f.benutzt(k) {
                    return Err(format!("{punkt} trägt {wer}. Diese zuerst entfernen."));
                }
                f.entferne(grund, k);
                format!("{punkt} gelöscht")
            }
            Eingriff::KanteErzwingen {
                von,
                bis,
                verbinden,
            } => {
                let e = [Self::finde(s, von)?, Self::finde(s, bis)?];
                let n = f.kante(s, e, |_| *verbinden)?;
                format!(
                    "Kante {von}–{bis} erzwungen{}",
                    if n > 0 {
                        format!(
                            ", {n} {} mit gemeinsamem Punkt",
                            if n == 1 { "Kreuzung" } else { "Kreuzungen" }
                        )
                    } else {
                        String::new()
                    }
                )
            }
            Eingriff::KanteLoesen { von, bis } => {
                let (a, b) = (Self::finde(s, von)?, Self::finde(s, bis)?);
                let k = f.edges.iter().position(|e| gleich(e, a, b)).ok_or_else(|| {
                    if s.surface.breaks.iter().any(|e| gleich(e, a, b)) {
                        format!("Kante {von}–{bis} gehört zum Ausgangsgelände oder zur Bearbeitungsgrenze.")
                    } else {
                        format!("Zwischen {von} und {bis} liegt keine Bruchkante.")
                    }
                })?;
                f.joined.remove(&f.edges[k]);
                f.edges.remove(k);
                format!("Kante {von}–{bis} gelöst")
            }
            Eingriff::DiagonaleDrehen { von, bis } => {
                let d = f.drehen(s, [Self::finde(s, von)?, Self::finde(s, bis)?])?;
                let [a, b] = d.gegen.map(code);
                format!("Diagonale {von}–{bis} gedreht, jetzt gilt {a}–{b}")
            }
            Eingriff::KanteVersetzen {
                von,
                bis,
                quer,
                dz,
                zug,
            } => {
                let (a, b) = (Self::finde(s, von)?, Self::finde(s, bis)?);
                let alle = f.kantenzug(s, a, b, *zug)?;
                let (frei, fest): (Vec<_>, Vec<_>) =
                    alle.into_iter().partition(|&k| f.gesperrt(s, k).is_none());
                if frei.is_empty() {
                    return Err(format!(
                        "{} {}.",
                        code(fest[0]),
                        f.gesperrt(s, fest[0]).unwrap()
                    ));
                }
                let d = s.surface.points[b].p - s.surface.points[a].p;
                let n =
                    Pt::new(-d.y, d.x) * (1. / s.surface.points[a].p.dist(s.surface.points[b].p));
                if !quer.is_finite() {
                    return Err("Versatz in Metern angeben.".into());
                }
                f.versetze(s, &frei, n * *quer, millimeter(*dz)?)?;
                let liste = |v: &[usize]| v.iter().map(|&k| code(k)).collect::<Vec<_>>().join(", ");
                let mut text = format!(
                    "Kante {von}–{bis} um {} m quer und {} m in der Höhe versetzt: {}",
                    meter(*quer),
                    meter(*dz),
                    liste(&frei)
                );
                if !fest.is_empty() {
                    text.push_str(&format!(" · fest bleiben {}", liste(&fest)));
                }
                text
            }
            Eingriff::Hoehenlinie {
                hoehe,
                linie,
                geschlossen,
            } => {
                let orte = punkte(linie)?;
                if !(2..=64).contains(&orte.len()) || *geschlossen && orte.len() < 3 {
                    return Err("2 bis 64 Punkte angeben, für einen Ring mindestens drei.".into());
                }
                let nr = (1..)
                    .map(|k| format!("H{k}."))
                    .find(|v| {
                        !s.surface
                            .points
                            .iter()
                            .any(|n| n.code.starts_with(v.as_str()))
                    })
                    .unwrap();
                let mut ids = Vec::new();
                for p in orte {
                    let k = match f.fang(s, p) {
                        Some(k) if (f.hoehe(s, k) - hoehe).abs() > KREUZHOEHE => {
                            let n = s.surface.points.get(k).map_or("", |n| &n.code);
                            return Err(format!(
                                "Die Höhenlinie {} m trifft Punkt {n} mit {} m.",
                                meter(*hoehe),
                                meter(f.hoehe(s, k))
                            ));
                        }
                        Some(k) => k,
                        None => f.neuer_punkt(s, &nr, p, Some(*hoehe))?,
                    };
                    ids.push(k);
                }
                if *geschlossen {
                    ids.push(ids[0]);
                }
                for w in ids.windows(2) {
                    let da = f
                        .bleibende(s)
                        .iter()
                        .chain(&f.edges)
                        .any(|e| gleich(e, w[0], w[1]));
                    if !da {
                        f.kante(s, [w[0], w[1]], |k| {
                            (k.vorhanden - hoehe).abs() <= KREUZHOEHE
                        })?;
                    }
                }
                format!(
                    "Höhenlinie {} m mit {} Punkten gesetzt",
                    meter(*hoehe),
                    linie.len()
                )
            }
            Eingriff::AussparungSetzen { ring } => {
                let nr = (1..)
                    .map(|k| format!("L{k}."))
                    .find(|v| {
                        !s.surface
                            .points
                            .iter()
                            .any(|n| n.code.starts_with(v.as_str()))
                    })
                    .unwrap();
                let ids = f.ring(s, &nr, ring)?;
                let orte = ids.iter().map(|&k| f.stelle(s, k)).collect::<Vec<_>>();
                if f.zonenring(&s.surface)
                    .is_some_and(|z| !terrain::enclosed(&orte, &z))
                {
                    return Err(
                        "Die Aussparung liegt nicht innerhalb der Bearbeitungsgrenze.".into(),
                    );
                }
                let darin = (0..s.ansprechbar)
                    .filter(|&i| terrain::within(s.surface.points[i].p, &orte))
                    .map(code)
                    .collect::<Vec<_>>();
                f.holes.push(ids);
                let mut text = format!(
                    "Aussparung {} mit {} m² gesetzt",
                    s.grund.holes.len() + f.holes.len(),
                    meter(platte::flaeche(&orte))
                );
                if !darin.is_empty() {
                    text.push_str(&format!(" · ohne Gelände darin {}", darin.join(", ")));
                }
                text
            }
            Eingriff::AussparungEntfernen { nummer } => {
                let fest = s.grund.holes.len();
                if (1..=fest).contains(nummer) {
                    return Err(format!("Aussparung {nummer} gehört zum Ausgangsgelände."));
                }
                if *nummer == 0 || *nummer > fest + f.holes.len() {
                    return Err(format!("Aussparung {nummer} gibt es nicht."));
                }
                let ids = f.holes.remove(nummer - fest - 1);
                f.aufraeumen(grund, ids, "L");
                format!("Aussparung {nummer} entfernt")
            }
            Eingriff::GrenzeSetzen { ring } => {
                f.grenze(s, ring)?;
                let orte = f
                    .zone
                    .as_ref()
                    .unwrap()
                    .ring
                    .iter()
                    .map(|&k| f.stelle(s, k));
                format!(
                    "Bearbeitungsgrenze um {} m² gesetzt",
                    meter(platte::flaeche(&orte.collect::<Vec<_>>()))
                )
            }
            Eingriff::GrenzeAufheben {} => {
                if f.zone.is_none() {
                    return Err("Es gibt keine Bearbeitungsgrenze.".into());
                }
                f = f.ohne_grenze(grund);
                "Bearbeitungsgrenze aufgehoben".into()
            }
        };
        Ok((f, text))
    }
    fn versetze(&mut self, s: &Study, ids: &[usize], um: Pt, mm: i32) -> R<()> {
        if ids.is_empty() || um.dist(Pt::default()) < 1e-9 && mm == 0 {
            return Err("Punkte und einen Versatz angeben.".into());
        }
        let ring = self.zonenring(&s.surface);
        for &k in ids {
            let n = &s.surface.points[k];
            if let Some(grund) = self.gesperrt(s, k) {
                return Err(format!("{} {grund}.", n.code));
            }
            let ziel = n.p + um;
            if ring.as_ref().is_some_and(|r| !terrain::within(ziel, r)) {
                return Err(format!(
                    "{} würde die Bearbeitungsgrenze verlassen.",
                    n.code
                ));
            }
            self.lege(&s.grund, k, ziel);
            self.hebe(k, mm)?;
        }
        Ok(())
    }
    /// Punkte einer Bruchkante, auf Wunsch mit den geradeaus anschließenden.
    pub(super) fn kantenzug(&self, s: &Study, a: usize, b: usize, zug: bool) -> R<Vec<usize>> {
        let t = &s.surface;
        let kanten = self.bruchkanten(t);
        let segmente = t.elementar(&kanten, s.ansprechbar);
        let kante = kanten
            .iter()
            .map(|&e| auf_strecke(t, e, s.ansprechbar))
            .find(|v| a != b && v.contains(&a) && v.contains(&b))
            .ok_or_else(|| {
                format!(
                    "Zwischen {} und {} liegt keine Bruchkante.",
                    t.points[a].code, t.points[b].code
                )
            })?;
        let lage = |k| kante.iter().position(|&i| i == k).unwrap();
        let (i, j) = (lage(a).min(lage(b)), lage(a).max(lage(b)));
        let mut kette = kante[i..=j].to_vec();
        if zug {
            for _ in 0..2 {
                loop {
                    let n = kette.len();
                    let (vor, ende) = (t.points[kette[n - 2]].p, t.points[kette[n - 1]].p);
                    let r = ende - vor;
                    let weiter = segmente
                        .iter()
                        .filter_map(|e| {
                            let k = match *e {
                                [x, y] if x == kette[n - 1] => y,
                                [x, y] if y == kette[n - 1] => x,
                                _ => return None,
                            };
                            let q = t.points[k].p - ende;
                            let cos = (r.x * q.x + r.y * q.y)
                                / (vor.dist(ende) * ende.dist(t.points[k].p));
                            (!kette.contains(&k) && cos > 0.707).then_some((cos, k))
                        })
                        .max_by(|x, y| x.0.total_cmp(&y.0));
                    let Some((_, k)) = weiter else { break };
                    kette.push(k);
                }
                kette.reverse();
            }
        }
        Ok(kette)
    }
    fn grenze(&mut self, s: &Study, ring: &[[f64; 2]]) -> R<()> {
        let raster = s.hill && !self.raster_geloest();
        // Eine neue Grenze hält den Stand fest, wie er mit der alten war.
        let alt = self.zone.take();
        let vorher = s.grund.points.len() + self.nodes.len();
        let ids = self.ring(s, "BG", ring)?;
        let orte = ids.iter().map(|&k| self.stelle(s, k)).collect::<Vec<_>>();
        platte::pruefe(&orte).map_err(|e| format!("Bearbeitungsgrenze · {e}"))?;
        if !terrain::enclosed(&orte, &s.surface.plot()) {
            return Err("Die Bearbeitungsgrenze innerhalb des Grundstücks zeichnen.".into());
        }
        for (i, loch) in s.surface.hole_rings().iter().enumerate() {
            let innen =
                loch.iter().all(|&p| terrain::within(p, &orte)) && terrain::enclosed(loch, &orte);
            if !innen && !s.surface.clear_of_holes(&orte)
                || loch.iter().any(|&p| terrain::on_ring(p, &orte))
            {
                return Err(format!(
                    "Die Bearbeitungsgrenze schneidet Aussparung {}.",
                    i + 1
                ));
            }
        }
        let mut kanten = if s.hill && !raster {
            vec![]
        } else {
            s.grund.elementar(&s.grund.breaks, s.grund.points.len())
        };
        for &e in &self.edges {
            if !kanten.iter().any(|k| gleich(k, e[0], e[1])) {
                kanten.push(e);
            }
        }
        // An der alten Grenze können Kanten geknickt sein. Der Verlauf bleibt.
        let wege = kanten
            .into_iter()
            .map(|e| {
                let mitte = alt
                    .iter()
                    .flat_map(|z| &z.cuts)
                    .find(|(k, _)| *k == e)
                    .map_or(&[][..], |(_, v)| v);
                (e, [&e[..1], mitte, &e[1..]].concat())
            })
            .collect::<Vec<_>>();
        let zwang = Terrain {
            breaks: wege
                .iter()
                .flat_map(|(_, w)| w.windows(2).map(|w| [w[0], w[1]]))
                .collect(),
            ..s.surface.clone()
        }
        .zwangskanten();
        let fest = self.einfrieren(s, &ids, &zwang)?;
        let n = orte.len();
        let mut cuts = Vec::new();
        for (e, weg) in wege {
            let mut neu = vec![e[0]];
            for w in weg.windows(2) {
                let [a, b] = [w[0], w[1]].map(|k| self.stelle(s, k));
                let mut teile = ids
                    .iter()
                    .copied()
                    .filter(|&k| !weg.contains(&k) && terrain::on(self.stelle(s, k), a, b))
                    .collect::<Vec<_>>();
                for i in 0..n {
                    let Some(p) = terrain::crossing_point(a, b, orte[i], orte[(i + 1) % n]) else {
                        continue;
                    };
                    let da = |k: &usize| self.stelle(s, *k).dist(p) < 1e-5;
                    if weg.iter().any(da) || teile.iter().any(da) {
                        continue;
                    }
                    let alle = s.grund.points.len() + self.nodes.len();
                    let k = match (0..alle).find(da) {
                        Some(k) => k,
                        None => {
                            let z = hoehe_auf(&s.surface, [w[0], w[1]], p);
                            self.neuer_punkt(s, "BG", p, Some(z))?
                        }
                    };
                    teile.push(k);
                }
                teile.sort_by(|&i, &j| {
                    a.dist(self.stelle(s, i))
                        .total_cmp(&a.dist(self.stelle(s, j)))
                });
                neu.extend(teile);
                neu.push(w[1]);
            }
            if neu.len() > 2 {
                cuts.push((e, neu[1..neu.len() - 1].to_vec()));
            }
        }
        // Auch die Punkte der alten Grenze behalten ihre Höhe.
        // Was davon nur noch innerhalb liegt, entfällt.
        let grund = s.grund.points.len();
        let mut zone = Zone {
            ring: ids,
            cuts,
            raster,
            fest: Some(fest),
        };
        let gebraucht = zone.punkte().collect::<HashSet<_>>();
        let punkte = alt
            .iter()
            .flat_map(Zone::punkte)
            .filter(|k| gebraucht.contains(k))
            .filter(|&k| k >= grund && self.nodes[k - grund].code.starts_with("BG"))
            .chain(vorher..grund + self.nodes.len())
            .collect::<BTreeSet<_>>();
        if let Some(f) = &mut zone.fest {
            f.punkte = punkte.into_iter().collect();
        }
        self.zone = Some(zone);
        if let Some(z) = alt {
            self.aufraeumen(grund, z.punkte().collect(), "BG");
        }
        Ok(())
    }
}

/// Folgen eines Eingriffs für die Oberfläche.
#[derive(Clone, Debug)]
pub(super) struct Wirkung {
    pub abtrag: f64,
    pub auftrag: f64,
    pub tiefer: f64,
    pub hoeher: f64,
    /// Freie Diagonalen neben den geänderten Punkten.
    pub diagonalen: Vec<Diagonale>,
}
/// Vergleicht zwei Stände. Bei unveränderter Bearbeitungsgrenze darf sich
/// außerhalb nichts ändern, weder in der Höhe noch in der Ausdehnung.
pub(super) fn bewacht(alt: &Study, neu: &Study) -> R<Wirkung> {
    let ring = alt.site.forms().zonenring(&alt.surface);
    let ring = ring.filter(|r| neu.site.forms().zonenring(&neu.surface).as_ref() == Some(r));
    vergleich(alt, neu, ring.map(|r| (r, "Die Änderung wirkt über die Bearbeitungsgrenze hinaus. Punkte innerhalb halten oder die Grenze neu setzen.")))
}
fn vergleich(alt: &Study, neu: &Study, schutz: Option<(Vec<Pt>, &str)>) -> R<Wirkung> {
    let q = Earthwork::compare(&surface(&alt.surface)?, &surface(&neu.surface)?).map_err(fault)?;
    if let Some((ring, wo)) = schutz {
        for p in &q.pieces {
            let hoch = p.rim.iter().map(|r| r.rise().abs()).fold(0., f64::max);
            let m = p
                .rim
                .iter()
                .fold(Pt::default(), |m, r| m + Pt::new(r.at.x, r.at.y))
                * (1. / p.rim.len() as f64);
            if hoch > 1e-6 && p.area > 1e-7 && !terrain::inside(m, &ring) {
                return Err(wo.into());
            }
        }
        let (a, b) = (alt.surface.hole_rings(), neu.surface.hole_rings());
        let anders = a
            .iter()
            .filter(|h| !b.contains(h))
            .chain(b.iter().filter(|h| !a.contains(h)));
        if anders.into_iter().any(|h| !terrain::enclosed(h, &ring)) {
            return Err(wo.into());
        }
    }
    let t = q.totals;
    Ok(Wirkung {
        abtrag: t.cut,
        auftrag: t.fill,
        tiefer: t.min_rise.min(0.),
        hoeher: t.max_rise.max(0.),
        diagonalen: diagonale::neben(alt, neu),
    })
}
impl Study {
    /// Ein Eingriff mit Netz, Grenze und Folgen. Gemeinsamer Weg von Hand
    /// und Agent.
    pub(super) fn mit(
        &self,
        base: &Site,
        forms: &Forms,
        e: &Eingriff,
    ) -> R<(Forms, Self, String, Wirkung)> {
        let (neu, text) = forms.eingriff(self, e)?;
        let studie = Self::prepare(base, &neu)?;
        // Auch das Setzen selbst lässt das Gelände außerhalb unberührt.
        let neue_grenze = matches!(e, Eingriff::GrenzeSetzen { .. })
            .then(|| neu.zonenring(&studie.surface))
            .flatten();
        let wirkung = match neue_grenze {
            Some(ring) => vergleich(self, &studie, Some((ring, "Die Grenze lässt sich hier nicht setzen, ohne das Gelände außerhalb zu ändern. Ihre Ecken etwas versetzen.")))?,
            None => bewacht(self, &studie)?,
        };
        Ok((neu, studie, text, wirkung))
    }
    /// Dreiecke, deren Ecken alle auf derselben Höhenlinie liegen. Dort fehlt
    /// die Form von Kuppe, Mulde oder Rinne.
    pub(super) fn waagrechte(&self) -> usize {
        let linie = |k: usize| {
            let c = &self.surface.points[k].code;
            c.split_once('.')
                .filter(|(v, _)| {
                    v.len() > 1 && v[1..].bytes().all(|b| b.is_ascii_digit()) && v.starts_with('H')
                })
                .map(|(v, _)| v.to_owned())
        };
        self.tin
            .iter()
            .filter(|t| {
                let v = t.map(linie);
                v[0].is_some() && v[0] == v[1] && v[1] == v[2]
            })
            .count()
    }
}
