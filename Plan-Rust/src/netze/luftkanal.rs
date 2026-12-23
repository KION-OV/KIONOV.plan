//! LUE-04 · Lesender Zugang der Kanalrechnung zu Zu- und Abluftsträngen des
//! Leitungsnetzes. Das Netz bleibt die einzige Stelle, an der Verlauf und
//! Punkte geändert werden.
use super::*;
use crate::lueftung::kanaele::{Kanalnetz, Punkt, Punktart, Strecke};

/// Zu- und Abluftstränge. Überströmung führt keinen Kanal zum Gerät und fehlt
/// deshalb.
pub(crate) fn kanalnetze(d: &Doc, b: &Book) -> Vec<Kanalnetz> {
    let g = &b.network;
    let mut out: BTreeMap<(Service, u16), Kanalnetz> = BTreeMap::new();
    for (&id, n) in &g.points {
        if !matches!(n.s, Supply | Extract) {
            continue;
        }
        let hinweis = if !n.level_ok(b) {
            Some("Geschoss fehlt.")
        } else if n.anchor.is_some() && Network::anchor(n, d, b).is_none() {
            Some("Zeichenpunkt fehlt oder wurde ersetzt.")
        } else {
            None
        };
        let netz = out.entry((n.s, n.group)).or_insert_with(|| Kanalnetz {
            kennung: format!("{}-{}", if n.s == Supply { "zu" } else { "ab" }, n.group),
            name: n.group_name(),
            zuluft: n.s == Supply,
            punkte: BTreeMap::new(),
            strecken: BTreeMap::new(),
        });
        netz.punkte.insert(
            id,
            Punkt {
                name: n.name.clone(),
                art: match n.role {
                    Source => Punktart::Geraet,
                    Terminal => Punktart::Auslass,
                    Open => Punktart::Offen,
                    _ => Punktart::Formteil,
                },
                bogen: n.role == Elbow,
                geschoss: n.ix,
                ort: n.p,
                hoehe: n.height(b),
                menge: n.load.filter(|_| n.role == Terminal),
                hinweis: hinweis.map(String::from),
            },
        );
    }
    for (&id, l) in &g.links {
        let Some(n) = g.points.get(&l.a) else {
            continue;
        };
        if let Some(netz) = out.get_mut(&(n.s, n.group)) {
            // `ends` nennt das geräteseitige Ende zuerst, auch bei Abluft.
            let (von, nach) = g.ends(l);
            netz.strecken.insert(
                id,
                Strecke {
                    von,
                    nach,
                    laenge: g.length(l, b),
                    aussen: l.size,
                },
            );
        }
    }
    out.into_values().collect()
}

/// Synthetischer Zuluftstrang der Prüffälle: Gerät 1, Abzweig 2 und je ein
/// Auslass an den genannten Stellen ab Punkt 3. Danach folgen die Strecken
/// in derselben Ordnung.
#[cfg(test)]
pub(crate) fn pruefstrang(b: &Book, geraet: Pt, abzweig: Pt, auslaesse: &[Pt]) -> Network {
    let mut g = Network::default();
    let quelle = g.add(Supply, 1, Source, 0, b, geraet, 2.5);
    let mitte = g.add(Supply, 1, Junction, 0, b, abzweig, 2.5);
    let enden: Vec<Id> = auslaesse
        .iter()
        .map(|p| g.add(Supply, 1, Terminal, 0, b, *p, 2.5))
        .collect();
    g.connect(quelle, mitte, b).unwrap();
    for id in enden {
        g.connect(mitte, id, b).unwrap();
    }
    g
}
#[cfg(test)]
impl Network {
    /// Strecke entfernen, ihre Punkte bleiben.
    pub(crate) fn probe_strecke_entfernen(&mut self, id: u32) {
        self.links.remove(&id).unwrap();
    }
}
