//! ELT-04 · Lesender Zugang zu den Elektropunkten des Leitungsnetzes.
//! Die Verteilung (`crate::elektro`) rechnet mit diesen Werten. Das Netz
//! bleibt die einzige Stelle, an der Punkte, Lasten und Wege geändert werden.
use super::*;

/// Verteiler oder Verbraucher aus dem Strang Elektro.
#[derive(Clone, Debug)]
pub(crate) struct Elektropunkt {
    pub id: u32,
    pub name: String,
    pub rolle: &'static str,
    pub strang: u16,
    pub ebene: usize,
    pub raum: Option<String>,
    /// Anschlusswert in W. `None` heißt nicht eingegeben.
    pub last: Option<f64>,
    pub faktor: f64,
    pub verteiler: bool,
    /// Gebundener Punkt der Zeichnung, falls er noch vorhanden ist.
    pub anker: Option<u32>,
    /// Zentrale am Anfang des Wegs.
    pub zentrale: Option<u32>,
    pub hinweis: Option<String>,
}

impl Network {
    /// Verteiler und Verbraucher. Abzweige, Schalter und offene Enden
    /// ohne Anschlusswert fehlen.
    pub(crate) fn elektropunkte(&self, d: &Doc, b: &Book) -> Vec<Elektropunkt> {
        if !self.points.values().any(|n| n.s == Power) {
            return vec![];
        }
        let q = self.analyze(d, b);
        self.points
            .values()
            .filter(|n| n.s == Power && (n.role == Source || n.role.demand()))
            .filter(|n| n.role != End || n.load.is_some())
            .map(|n| {
                let mut seen = BTreeSet::new();
                let mut at = n.id;
                while let Some(&vor) = q.parent.get(&at) {
                    if !seen.insert(at) {
                        break;
                    }
                    at = vor;
                }
                Elektropunkt {
                    id: n.id,
                    name: n.name.clone(),
                    rolle: n.role.label(),
                    strang: n.group,
                    ebene: n.ix,
                    raum: q.rooms.get(&n.id).cloned(),
                    last: n.load,
                    faktor: n.factor,
                    verteiler: n.role == Source,
                    anker: Self::anchor(n, d, b).map(|i| i.id),
                    zentrale: self
                        .points
                        .get(&at)
                        .filter(|r| r.role == Source)
                        .map(|r| r.id),
                    hinweis: q.errors.get(&n.id).map(|v| v.join(" ")),
                }
            })
            .collect()
    }
    /// Raum je Punkt einer Ebene, wie im Netz ermittelt.
    pub(crate) fn raumnamen(d: &Doc, b: &Book, ix: usize, punkte: &[Pt]) -> Vec<Option<String>> {
        let Some(plan) = floor(d, b, ix).filter(|_| !punkte.is_empty()) else {
            return vec![None; punkte.len()];
        };
        let areas = crate::raeume::mit_oeffnung(plan, b.house.as_ref(), ix);
        let stamps = crate::raumdaten::stamps(b, ix, &areas);
        punkte
            .iter()
            .map(|&p| {
                stamps
                    .iter()
                    .zip(&areas)
                    .find(|(_, r)| inside(p, &r.punkte))
                    .map(|(st, _)| st.info.label())
            })
            .collect()
    }
    /// Synthetischer Verbraucher ohne Leitungsweg für Rechenproben.
    #[cfg(test)]
    pub(crate) fn probe_verbraucher(
        &mut self,
        b: &Book,
        name: &str,
        ix: usize,
        p: Pt,
        last: Option<f64>,
        faktor: f64,
    ) -> u32 {
        let id = self.add(Power, 1, Load, ix, b, p, 0.5);
        let n = self.points.get_mut(&id).unwrap();
        n.name = name.into();
        n.load = last;
        n.factor = faktor;
        id
    }
    #[cfg(test)]
    pub(crate) fn probe_last(&mut self, id: u32, last: Option<f64>) {
        self.points.get_mut(&id).unwrap().load = last;
    }
}

impl Plan {
    /// Leitungsnetz öffnen und den Punkt im Grundriss auswählen.
    pub(crate) fn netzpunkt_zeigen(&mut self, id: u32) -> Result<(), String> {
        if !self.book.network.points.contains_key(&id) {
            return Err(format!("Netzpunkt {id} ist nicht mehr vorhanden."));
        }
        self.open_network();
        if !self.network.open {
            return Err("Zuerst die offene Planvorschau abschließen.".into());
        }
        self.network.select(id);
        self.network.view = 0;
        Ok(())
    }
}
