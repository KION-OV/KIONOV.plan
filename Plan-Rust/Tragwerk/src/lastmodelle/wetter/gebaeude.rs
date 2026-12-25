//! Lastbilder der Gebäudehülle in das Wetterbuch übernehmen. Die Rechnung,
//! Gruppen, Ausschlüsse und Kräftebilanz bleiben beim Wetterbuch.
use super::*;

/// Lastfelder einer tragenden Fläche. Werte sind Beiwerte zum Bezugsdruck des
/// Lastbilds und verlaufen linear von Ecke 0 nach Ecke 1.
#[derive(Clone, Debug, Default)]
pub(crate) struct Flaeche {
    pub aussen: Option<Punkt>,
    pub felder: Vec<([Punkt; 4], [f64; 2])>,
}
#[derive(Clone, Debug)]
pub(crate) struct Lastbild {
    pub fall: String,
    pub beleg: String,
    pub ansatz: Ansatz,
    /// Beiwert ohne resultierende Last, für Flächenteile außerhalb der Felder.
    pub null: f64,
    pub flaechen: BTreeMap<String, Flaeche>,
}
#[derive(Clone, Debug)]
pub(crate) struct Grundlage {
    pub ausgabe: String,
    pub abschnitt: String,
    pub quelle: String,
    pub aktion: Aktion,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Vorgabe {
    pub land: String,
    pub region: String,
    pub umfang: String,
    pub wind: Option<Grundlage>,
    pub schnee: Option<Grundlage>,
}
/// Kennung der gemeinsamen Einwirkung, an die der Katalogbeleg gebunden ist.
pub(crate) fn vorlage(wind: bool) -> &'static str {
    if wind {
        LUFT
    } else {
        DACH
    }
}
#[derive(Clone, Copy)]
struct Rechteck {
    von: [f64; 2],
    bis: [f64; 2],
    werte: [f64; 2],
    y: bool,
}
impl Rechteck {
    fn neu(g: &Geometrie, ecken: &[Punkt; 4], werte: [f64; 2]) -> R<Option<Self>> {
        let q = ecken.map(|p| g.xy(p));
        let rand =
            |i: usize, f: fn(f64, f64) -> f64| q[1..].iter().fold(q[0][i], |a, p| f(a, p[i]));
        let mut von = [rand(0, f64::min), rand(1, f64::min)];
        let mut bis = [rand(0, f64::max), rand(1, f64::max)];
        if q.iter()
            .any(|p| (0..2).any(|i| (p[i] - von[i]).abs() > 1e-6 && (p[i] - bis[i]).abs() > 1e-6))
        {
            return Err(
                "Lastfeld liegt schräg zu den Achsen der Fläche. Einzelnes Lastbild anlegen."
                    .into(),
            );
        }
        let d: [f64; 2] = std::array::from_fn(|i| q[1][i] - q[0][i]);
        let k = usize::from(d[1].abs() > d[0].abs());
        let [a, b] = if d[k] < 0. {
            [werte[1], werte[0]]
        } else {
            werte
        };
        let (l0, l1) = (von[k], bis[k]);
        let dim = g.dimension();
        for i in 0..2 {
            // Gleiches Raster für benachbarte Felder, sonst entstehen Scheinüberlappungen.
            von[i] = ((von[i] * 1e7).round() / 1e7).clamp(0., dim[i]);
            bis[i] = ((bis[i] * 1e7).round() / 1e7).clamp(0., dim[i]);
            if bis[i] - von[i] < 1e-5 {
                return Ok(None);
            }
        }
        let wert = |x: f64| a + (b - a) * ((x - l0) / (l1 - l0)).clamp(0., 1.);
        Ok(Some(Self {
            von,
            bis,
            werte: [wert(von[k]), wert(bis[k])],
            y: k == 1,
        }))
    }
    fn fest(&self) -> Option<f64> {
        ((self.werte[0] - self.werte[1]).abs() < 1e-9).then_some(self.werte[0])
    }
    fn flaeche(&self) -> f64 {
        (self.bis[0] - self.von[0]) * (self.bis[1] - self.von[1])
    }
    /// Zwei gleich belastete Nachbarn mit gemeinsamer voller Kante.
    fn vereinen(&self, o: &Self) -> Option<Self> {
        let (a, b) = (self.fest()?, o.fest()?);
        if (a - b).abs() > 1e-9 {
            return None;
        }
        (0..2).find_map(|i| {
            let j = 1 - i;
            if self.von[j] != o.von[j] || self.bis[j] != o.bis[j] {
                return None;
            }
            let mut neu = *self;
            if self.bis[i] == o.von[i] {
                neu.bis[i] = o.bis[i];
            } else if o.bis[i] == self.von[i] {
                neu.von[i] = o.von[i];
            } else {
                return None;
            }
            Some(neu)
        })
    }
}
/// Grundwert der Fläche und die davon abweichenden Zonen.
fn zonen(g: &Geometrie, f: &Flaeche, null: f64) -> R<(f64, Vec<Zone>)> {
    let mut v: Vec<Rechteck> = vec![];
    for (ecken, werte) in &f.felder {
        let Some(mut r) = Rechteck::neu(g, ecken, *werte)? else {
            continue;
        };
        while let Some((i, neu)) = v
            .iter()
            .enumerate()
            .find_map(|(i, o)| r.vereinen(o).map(|n| (i, n)))
        {
            v.swap_remove(i);
            r = neu;
        }
        v.push(r);
    }
    let dim = g.dimension();
    let ganz = dim[0] * dim[1];
    let belegt = v.iter().map(Rechteck::flaeche).sum::<f64>();
    let mut basis = null;
    if belegt >= ganz - 1e-5 * (1. + ganz) {
        if let Some(r) = v
            .iter()
            .filter(|r| r.fest().is_some())
            .max_by(|a, b| a.flaeche().total_cmp(&b.flaeche()))
        {
            basis = r.werte[0];
        }
    }
    v.retain(|r| r.fest().is_none_or(|w| (w - basis).abs() > 1e-9));
    v.sort_by(|a, b| {
        a.von[0]
            .total_cmp(&b.von[0])
            .then(a.von[1].total_cmp(&b.von[1]))
    });
    let zonen = v
        .iter()
        .enumerate()
        .map(|(i, r)| Zone {
            name: format!("Zone {}", i + 1),
            von: r.von,
            bis: r.bis,
            werte: r.werte.map(Some),
            entlang_y: r.y,
            ..Default::default()
        })
        .collect();
    Ok((basis, zonen))
}
/// Rechteckige Füllungen spannen über die kurze Seite auf die langen Ränder.
fn oeffnungen(t: &Körper) -> R<Vec<Loch>> {
    ringe(t)?[1..]
        .iter()
        .enumerate()
        .map(|(i, o)| {
            if o.len() != 4 {
                return Err(format!(
                    "{} · Öffnung {} ist kein Rechteck. Lastweg der Füllung einzeln festlegen.",
                    t.id,
                    i + 1
                ));
            }
            Ok(if norm(minus(o[1], o[0])) >= norm(minus(o[2], o[1])) {
                Loch::Rand13
            } else {
                Loch::Rand24
            })
        })
        .collect()
}
impl Buch {
    /// Erzeugt das Wetterbuch und übernimmt seine Lasten in eine Kopie.
    pub(crate) fn aus_gebaeude(
        s: &System,
        p: &Plan,
        v: &Vorgabe,
        bilder: &[Lastbild],
    ) -> R<System> {
        if s.wetter.is_some() {
            return Err("Vorhandene Wetterbilder zuerst lösen.".into());
        }
        let mut b = Self::neu(s);
        b.land = v.land.clone();
        b.region = v.region.clone();
        b.umfang = v.umfang.clone();
        for (ziel, quelle) in [(&mut b.wind, &v.wind), (&mut b.schnee, &v.schnee)] {
            if let Some(g) = quelle {
                *ziel = Beleg {
                    ausgabe: g.ausgabe.clone(),
                    abschnitt: g.abschnitt.clone(),
                    quelle: g.quelle.clone(),
                    aktion: g.aktion.clone(),
                };
            }
        }
        let mut geometrien = BTreeMap::new();
        for bild in bilder {
            let wind = matches!(bild.ansatz, Ansatz::Wind(_));
            for (id, f) in &bild.flaechen {
                let t = s
                    .teile
                    .iter()
                    .find(|t| &t.id == id)
                    .ok_or_else(|| format!("{id} · Lastempfänger fehlt."))?;
                if !geometrien.contains_key(id) {
                    geometrien.insert(id.clone(), Geometrie::neu(t)?);
                    b.empfaenger.insert(
                        id.clone(),
                        Empfaenger {
                            begruendung: "Lastfelder der Gebäudehülle. Füllungen der Öffnungen geben ihre Last an die langen Ränder ab.".into(),
                            oeffnungen: oeffnungen(t)?,
                            geometrie: stand(t),
                            ..Default::default()
                        },
                    );
                }
                let e = b.empfaenger.get_mut(id).unwrap();
                if wind {
                    if e.aussen.is_some() && e.aussen != f.aussen {
                        return Err(format!("{id} · Außenseite ist nicht eindeutig."));
                    }
                    e.wind = true;
                    e.aussen = f.aussen;
                } else {
                    e.schnee = true;
                }
            }
        }
        for bild in bilder {
            let wind = matches!(bild.ansatz, Ansatz::Wind(_));
            let mut felder = BTreeMap::new();
            for (id, e) in &b.empfaenger {
                if if wind { !e.wind } else { !e.schnee } {
                    continue;
                }
                let (wert, zonen) = match bild.flaechen.get(id) {
                    Some(f) => zonen(&geometrien[id], f, bild.null)
                        .map_err(|x| format!("{} · {id} · {x}", bild.fall))?,
                    None => (bild.null, vec![]),
                };
                let k = if zonen.is_empty() && (wert - bild.null).abs() < 1e-12 {
                    Korrektur {
                        auslassen: true,
                        grund: "In dieser Stellung ohne resultierende Last.".into(),
                        ..Default::default()
                    }
                } else {
                    Korrektur {
                        wert: Some(wert),
                        zonen,
                        grund: "Zonen aus dem Lastbild der Gebäudehülle.".into(),
                        ..Default::default()
                    }
                };
                felder.insert(id.clone(), k);
            }
            b.bilder.push(Bild {
                fall: bild.fall.clone(),
                beleg: bild.beleg.clone(),
                last: bild.ansatz.clone(),
                felder,
                ..Default::default()
            });
        }
        b.ableiten(s, p).map(|(_, neu)| neu)
    }
}
