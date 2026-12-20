//! Bauabschnitte und Mengen. Geometrie, Schichten und Vorprüfung werden
//! aus den Projektparametern berechnet. Ergebnisse werden nicht fortgeschrieben.
use super::*;

pub(super) fn initial() -> u8 {
    1
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Flow {
    pub reuse: f64,
    pub haul: f64,
    pub supply: f64,
}
impl Flow {
    pub fn balance(&self, available: f64) -> R<f64> {
        if [self.reuse, self.haul, self.supply]
            .iter()
            .any(|q| !(0.0..=1e9).contains(q))
        {
            return Err("Für die Mengen nur nichtnegative, endliche Werte verwenden.".into());
        }
        let left = available - self.reuse - self.haul;
        if left < -1e-6 {
            return Err(format!(
                "Wiedereinbau und Abfuhr übersteigen den Vorrat um {:.3} m³.",
                -left
            ));
        }
        Ok(left.max(0.))
    }
    pub fn describe(&self) -> String {
        format!(
            "Wiedereinbau {:.3} · Abfuhr {:.3} · Zufuhr {:.3} m³",
            self.reuse, self.haul, self.supply
        )
    }
}
pub(super) struct Bill {
    pub phase: u8,
    pub volume: f64,
    pub materials: Vec<(String, f64)>,
    pub stored: f64,
}
pub(super) fn analyse(
    forms: &Forms,
    stock: &Terrain,
    cut: Option<&grube::Cut>,
) -> R<(boden::Model, Vec<Bill>)> {
    for (i, pit) in forms.pit.iter().enumerate() {
        if !(1..=16).contains(&pit.phase) {
            return Err("Bauabschnitt zwischen 1 und 16 wählen.".into());
        }
        if let Some(input) = &pit.proof {
            input
                .validate()
                .map_err(|e| format!("Grube {} · {e}", i + 1))?;
        }
    }
    if forms
        .flows
        .keys()
        .any(|id| !forms.pit.iter().any(|q| q.phase == *id))
    {
        return Err("Mengenansatz ohne Bauabschnitt. Zuordnung prüfen.".into());
    }
    let soil = boden::Model::build(stock, &forms.bores)?;
    let mut bills = Vec::new();
    let mut stored = 0.;
    if let Some(c) = cut {
        for step in &c.steps {
            let materials = soil.quantities(&step.pieces)?;
            let sum = materials.iter().map(|(_, n)| *n).sum::<f64>();
            if !sum.is_finite() || (sum - step.volume).abs() > 1e-5 * step.volume.max(1.) {
                return Err("Die Schichtmengen stimmen nicht mit dem Aushub überein.".into());
            }
            stored = forms
                .flows
                .get(&step.phase)
                .cloned()
                .unwrap_or_default()
                .balance(stored + step.volume)
                .map_err(|e| format!("Phase {} · {e}", step.phase))?;
            bills.push(Bill {
                phase: step.phase,
                volume: step.volume,
                stored,
                materials,
            });
        }
    }
    Ok((soil, bills))
}

impl Pit {
    pub(super) fn ring(&self) -> Vec<Pt> {
        if !self.outline.is_empty() {
            return self.outline.clone();
        }
        [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .map(|(x, y)| self.center + Pt::new(x * self.width * 0.5, y * self.length * 0.5))
            .to_vec()
    }
    pub(super) fn resize_bounds(&mut self) {
        if self.outline.is_empty() {
            return;
        }
        let mut a = self.outline[0];
        let mut b = a;
        for p in &self.outline {
            a.x = a.x.min(p.x);
            a.y = a.y.min(p.y);
            b.x = b.x.max(p.x);
            b.y = b.y.max(p.y);
        }
        self.center = (a + b) * 0.5;
        self.width = b.x - a.x;
        self.length = b.y - a.y;
    }
    pub(super) fn describe(&self, datum: f64) -> String {
        let shape = if self.outline.is_empty() {
            format!(
                "M ({:.3} / {:.3}) · {:.3} × {:.3} m",
                self.center.x, self.center.y, self.width, self.length
            )
        } else {
            format!(
                "{} Ecken · {:.2} m²\n{}",
                self.outline.len(),
                platte::flaeche(&self.outline),
                self.outline
                    .iter()
                    .enumerate()
                    .map(|(i, p)| format!("{} ({:.3} / {:.3})", i + 1, p.x, p.y))
                    .collect::<Vec<_>>()
                    .join(" · ")
            )
        };
        let proof = self
            .proof
            .as_ref()
            .map(|p| p.summary())
            .unwrap_or_else(|| "Keine Kennwerte hinterlegt".into());
        format!(
            "Phase {} · {shape}\nTiefe {:.3} m · Ausladung {:.3} m/m · Sohle {:.3} m\n{proof}",
            self.phase,
            self.depth,
            self.run,
            self.floor(datum)
        )
    }
}
impl Forms {
    pub(super) fn stages() -> Self {
        let mut f = Self::courtyard();
        f.pit[0].outline = vec![
            Pt::new(0., 0.),
            Pt::new(9., 0.),
            Pt::new(12., 2.),
            Pt::new(12., 7.),
            Pt::new(9., 9.),
            Pt::new(0., 9.),
        ];
        f.pit[0].resize_bounds();
        f.pit[0].proof = Some(nachweis::Input::example());
        f.pit[1] = Pit {
            phase: 2,
            center: Pt::new(12., 7.),
            width: 5.,
            length: 4.,
            depth: 3.8,
            run: 0.65,
            ..Default::default()
        };
        for (i, (x, y, z)) in [
            (-6., -6., 0.30),
            (17., -6., 0.50),
            (17., 16., 0.42),
            (-6., 16., 0.26),
        ]
        .into_iter()
        .enumerate()
        {
            f.bores.push(Bore {
                at: Pt::new(x, y),
                source: format!("Synthetische Aufnahme B{}", i + 2),
                date: "2026-12-14".into(),
                water: None,
                layers: vec![
                    ("Oberboden".into(), z),
                    ("Kies".into(), 1.7 + z * 2.),
                    ("Schluff".into(), 6. + z),
                ],
            });
        }
        f.flows.insert(
            1,
            Flow {
                reuse: 0.,
                haul: 150.,
                supply: 0.,
            },
        );
        f.flows.insert(
            2,
            Flow {
                reuse: 35.,
                haul: 0.,
                supply: 8.,
            },
        );
        f
    }
}
