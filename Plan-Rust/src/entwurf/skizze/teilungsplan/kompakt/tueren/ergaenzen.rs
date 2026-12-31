//! Stellen an neuen Innenwänden suchen, von denen bislang nicht
//! angeschlossene Räume über gezeichnete Türen erreichbar werden.
use super::*;
use zugang::{Tuerort, Verbindung};

impl Sketch {
    pub(in crate::entwurf) fn innentueren(
        &self,
        d: &Doc,
        alt: &Doc,
        raeume: &[crate::raeume::Raum],
        namen: &[&str],
        breite: f64,
    ) -> R<Vec<Tuerort>> {
        if self.room || self.innen || self.lines.inside.is_empty() || !self.lines.luecken.is_empty()
        {
            return Err("Zuerst die Innenwände und die offenen Stellen prüfen.".into());
        }
        if !(0.3..=8.).contains(&breite) || namen.len() != raeume.len() {
            return Err("Breite und Raumzuordnung prüfen.".into());
        }
        let v = self.placement()?;
        let zuvor = zugang::verbindungen(d, raeume);
        let offen = |w: &&Verbindung| **w != Verbindung::Zugang;
        let ungeklaert = zuvor.iter().filter(offen).count();
        if ungeklaert == 0 {
            return Ok(Vec::new());
        }
        if ungeklaert == raeume.len() {
            return Err("Auf diesem Geschoss zuerst einen Eingang einzeichnen oder den Anschluss an die Treppe prüfen.".into());
        }
        let auswahl = orte(self, &v, d, raeume, breite, Aufgabe::Ergaenzen(alt))?;
        let mut geeignet = auswahl
            .optionen
            .into_iter()
            .filter_map(|z| {
                let [a, b] = z.raeume;
                let (von, nach) = match (zuvor[a], zuvor[b]) {
                    (Verbindung::Zugang, Verbindung::Zugang) => return None,
                    (Verbindung::Zugang, _) => (a, b),
                    (_, Verbindung::Zugang) => (b, a),
                    _ => return None,
                };
                let (start, ziel) = (prio(namen[von]), prio(namen[nach]));
                if start >= ENDPUNKT || (ziel >= ENDPUNKT && zuvor[nach] == Verbindung::NurInnen) {
                    return None;
                }
                // Ein Nebenraum eignet sich als Ziel. Der Zugang zu weiteren Räumen soll an ihm vorbeiführen.
                let rang = start + 0.2 * ziel + 0.001 / z.laenge + 0.00005 * z.seitlich;
                Some((rang, z, von, nach))
            })
            .collect::<Vec<_>>();
        geeignet.sort_by(|a, b| a.0.total_cmp(&b.0));
        let id = d
            .items
            .iter()
            .map(|w| w.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Keine freie Kennung.")?;
        let mut aenderungen = Vec::<Tuerort>::new();
        let mut paar = std::collections::BTreeSet::new();
        for (_, z, von, nach) in geeignet {
            // Pro Raumpaar genügt der erste technisch mögliche Ort.
            if paar.contains(&(von, nach)) {
                continue;
            }
            let [a, b] = self.lines.inside[z.wand - self.lines.ring.len()].map(|p| v.world(p));
            let m = a + (b - a) * z.mitte;
            let Ok(mut t) = kern::opening_at(d, z.id, m, Kind::Door, breite, None) else {
                continue;
            };
            if ((t.a + t.b) * 0.5).dist(m) > 1e-6
                || (t.a.dist(t.b) - breite).abs() > 1e-6
                || d.items.iter().any(|w| {
                    w.kind == Kind::Wall
                        && w.id != z.id
                        && quelle::intersects_opening(t.a, t.b, w.a, w.b)
                })
            {
                continue;
            }
            t.id = id;
            let fluegel = [t.a, t.b, t.leaf()];
            let mut probe = d.clone();
            probe.items.push(t);
            if kern::validate(&probe).is_err() {
                continue;
            }
            // Türen ändern keine Raumgrenze. Deshalb dieselben Räume und
            // dieselbe Reihenfolge vor und nach dem Einsetzen benutzen.
            let wege = zugang::wege(&probe, raeume);
            let rest = wege.iter().filter(|w| w.art != Verbindung::Zugang).count();
            if rest >= ungeklaert
                || wege[nach].art != Verbindung::Zugang
                || zuvor
                    .iter()
                    .zip(&wege)
                    .any(|(a, b)| *a == Verbindung::Zugang && b.art != Verbindung::Zugang)
            {
                continue;
            }
            // Bei gleicher Zahl zusätzlich erreichbarer Räume etwa den Weg
            // über die Küche dem Umweg durch eine kleine Nebenkammer vorziehen.
            // Die Vorgänger stammen aus der Breitensuche ab den Eingängen.
            let mut laengster = 0;
            let mut summe = 0;
            for (i, w) in wege.iter().enumerate() {
                if zuvor[i] == Verbindung::Zugang || w.art != Verbindung::Zugang {
                    continue;
                }
                let mut n = 1;
                let mut schritt = w;
                while let Some(k) = schritt.von {
                    schritt = &wege[k];
                    n += 1;
                }
                laengster = laengster.max(n);
                summe += n;
            }
            paar.insert((von, nach));
            aenderungen.push(Tuerort {
                schnitt: (z.wand, z.mitte, z.pixel, false),
                von,
                nach,
                zusaetzlich: ungeklaert - rest,
                fluegel,
                laengster,
                summe,
            });
        }
        // Bei gleichem Nutzen bleibt die Reihenfolge der Raumprioritäten bestehen.
        aenderungen.sort_by_key(|t| (std::cmp::Reverse(t.zusaetzlich), t.laengster, t.summe));
        Ok(aenderungen)
    }
}
