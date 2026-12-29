//! Die Schichtvolumen kommen aus demselben Körper wie die 3D-Ansicht.
//! Der Sturz ist ein eigener, konstruktiv noch zu prüfender Bereich.
use super::*;
use crate::schichten::{self, Lage, Wand};

#[derive(Default)]
pub(super) struct Body {
    pub layers: [f64; 4],
    lintel: f64,
}
impl Body {
    fn read(w: Wand, spec: &Spec, openings: &[&Item]) -> Option<Self> {
        // Zu breite oder kollidierende Stürze erzeugen keinen Körper.
        // In diesem Fall darf die fehlende Reserve nicht als Ziegel zählen.
        if spec.partition()
            && openings.iter().any(|o| {
                spec.opening_lintel(o).is_some()
                    && !w
                        .teile
                        .iter()
                        .any(|part| part.lage == Lage::Sturz && part.tuer == Some(o.id))
            })
        {
            return None;
        }
        let mut b = Self::default();
        let masse = w.masse(); // BIM-48: nach der Wandform
        for (part, (v, _)) in w.teile.iter().zip(masse) {
            if !v.is_finite() || v < 0. {
                return None;
            }
            match part.lage {
                Lage::Aussen => b.layers[0] += v,
                Lage::Daemmung => b.layers[1] += v,
                Lage::Kern => b.layers[2] += v,
                Lage::Innen => b.layers[3] += v,
                Lage::Sturz => b.lintel += v,
                Lage::Massiv | Lage::Glas | Lage::Profil => return None,
                Lage::Randbeton | Lage::Randfuss | Lage::Randholz | Lage::Randputz | Lage::Randdaemmung => {}
            }
        }
        (b.layers[2] > 0.).then_some(b)
    }
}
pub(super) fn collect(d: &Doc, b: &Book, out: &mut BTreeMap<u32, Body>) {
    // Bei großen Geschossen bleibt die Einzelabfrage verfügbar.
    if d.items.len() > 8192
        || !d.items.iter().any(|w| {
            w.kind == Kind::Wall
                && b.walls
                    .get(&w.id)
                    .is_some_and(|s| s.interior.is_some() || s.catalogue.is_some())
        })
    {
        return;
    }
    schichten::for_each(d, b, |reference| {
        let id = reference.wall().id;
        if let Some(spec) = b
            .walls
            .get(&id)
            .filter(|s| s.interior.is_some() || s.catalogue.is_some())
        {
            if let Some(body) = Body::read(reference.build(), spec, reference.openings) {
                out.insert(id, body);
            }
        }
    })
}
impl Plan {
    pub(crate) fn layer_report(&self, w: &Item, it: bool) -> R<String> {
        let missing = if it {
            "Stratigrafia mancante o incoerente."
        } else {
            "Wandaufbau fehlt oder passt nicht zur Geometrie."
        };
        let s = self.book.walls.get(&w.id).ok_or(missing)?;
        let d = self.book.plan(&self.doc, w.id);
        if w.kind != Kind::Wall
            || !d.items.contains(w)
            || s.range().is_err()
            || (w.thick * 1000. - s.total() as f64).abs() >= 0.05
        {
            return Err(missing.into());
        }
        let openings = d
            .items
            .iter()
            .filter(|o| o.kind.is_opening() && o.host == w.id)
            .collect::<Vec<_>>();
        let mut body = schichten::einzelwand(d, &self.book, w, &openings)
            .and_then(|body| Body::read(body, s, &openings))
            .ok_or(if it {
                "Verificare aperture, architravi e stratigrafia."
            } else {
                "Öffnungen, Sturzbereiche und Wandaufbau prüfen."
            })?;
        let names = if it {
            ["Intonaco esterno", "Isolante", "Nucleo", "Intonaco interno"]
        } else {
            ["Außenputz", "Dämmung", "Kern", "Innenputz"]
        };
        if s.partition() {
            body.layers[3] += body.layers[0];
            body.layers[0] = 0.;
        }
        let mut parts = vec![];
        for (i, &v) in body.layers.iter().enumerate() {
            if v <= 0. {
                continue;
            }
            let role = if i == 3 && s.partition() {
                if it {
                    "Intonaco sui due lati"
                } else {
                    "Putz beidseitig"
                }
            } else {
                names[i]
            };
            let volume = format!("{v:.4}");
            let volume = volume
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",");
            let mut line = format!("{role} · {volume} m³");
            if let Some(m) = s.layer_material(i) {
                let name = if it {
                    m.name
                        .split_once(" / ")
                        .map_or(m.name.as_str(), |(_, it)| it)
                } else {
                    m.name.split(" / ").next().unwrap_or(&m.name)
                };
                line.push_str(&format!(" · {name} · {} kg", fmt(v * m.rho)));
            } else {
                line.push_str(if it {
                    " · materiale da definire"
                } else {
                    " · Baustoff offen"
                });
            }
            parts.push(line);
        }
        if body.lintel > 0. {
            let label = if it {
                "Zona architrave da verificare"
            } else {
                "Sturzbereich ungeprüft"
            };
            parts.push(format!("{label} · {} m³", fmt(body.lintel)));
        }
        Ok(parts.join(". "))
    }
}
