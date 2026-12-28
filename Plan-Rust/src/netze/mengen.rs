//! KOS-02 · Leitungen und Anschlüsse des Netzgraphen als Zahlen.
use super::*;

pub(crate) struct Netzmenge {
    /// Dauerhafte Nummer im Netz, etwa `netz/leitung/7`.
    pub kennung: String,
    pub ix: usize,
    /// Bauteilart für die Mengenliste.
    pub art: &'static str,
    /// Fach, etwa „Trinkwasser“.
    pub fach: &'static str,
    pub name: String,
    /// Wahre Länge einer Leitung in Metern. Ein Anschluss zählt als Stück.
    pub laenge: Option<f64>,
    /// Breite und Höhe oder Durchmesser in Millimetern.
    pub groesse: Option<[f64; 2]>,
}

impl Network {
    pub(crate) fn mengen(&self, b: &Book) -> Vec<Netzmenge> {
        let mut out = Vec::new();
        for (id, l) in &self.links {
            let (Some(a), Some(_)) = (self.points.get(&l.a), self.points.get(&l.b)) else {
                continue;
            };
            out.push(Netzmenge {
                kennung: format!("netz/leitung/{id}"),
                ix: a.ix,
                art: "technik/leitung",
                fach: a.s.title(),
                name: format!("{} · Leitung {id}", a.s.title()),
                laenge: Some(self.length(l, b)),
                groesse: Some(l.size),
            });
        }
        for (id, n) in &self.points {
            // Bögen und Abzweige gehören zur Leitung. Leuchten und Auslässe
            // aus dem Grundriss stehen dort schon als eigenes Bauteil.
            if n.anchor.is_some() || matches!(n.role, Junction | Riser | Elbow | Open) {
                continue;
            }
            out.push(Netzmenge {
                kennung: format!("netz/anschluss/{id}"),
                ix: n.ix,
                art: "technik/anschluss",
                fach: n.s.title(),
                name: format!("{} · {}", n.role.label(), n.name),
                laenge: None,
                groesse: None,
            });
        }
        out
    }
}
