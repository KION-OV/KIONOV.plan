//! Geometrische Annahmen des Vorentwurfs. Die Eingaben bleiben bis zur
//! Übernahme lokal. Beim Speichern zählen die gebauten Geschosse und Körper.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Settings {
    pub keller: bool,
    pub oben: usize,
    pub sattel: bool,
    pub ug: f64,
    pub og: f64,
    pub pitch: f64,
    pub edge: f64,
    pub rotate: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keller: true,
            oben: 1,
            sattel: true,
            ug: 2.55,
            og: 2.70,
            pitch: 30.,
            edge: 0.6,
            rotate: false,
        }
    }
}

impl Settings {
    fn grenze(self) -> usize {
        crate::gebaeude::MAX_LEVELS - 1 - usize::from(self.keller)
    }
    pub(crate) fn anzahl(self) -> R<usize> {
        if self.oben > self.grenze() {
            return Err(format!(
                "Mit diesem Aufbau sind bis zu {} Obergeschosse möglich.",
                self.grenze()
            ));
        }
        if self.keller && !(2.1..=5.).contains(&self.ug)
            || self.oben > 0 && !(2.1..=5.).contains(&self.og)
        {
            return Err(
                "Für die abgeleiteten Geschosse 2,10 bis 5,00 m lichte Höhe wählen.".into(),
            );
        }
        if self.sattel && (!(5.0..=65.).contains(&self.pitch) || !(0.2..=2.).contains(&self.edge)) {
            return Err(
                "Für das Satteldach 5 bis 65 Grad Neigung und 20 bis 200 cm Überstand wählen."
                    .into(),
            );
        }
        Ok(usize::from(self.keller) + 1 + self.oben)
    }
    pub(crate) fn eingabe(&mut self, ui: &mut Ui) {
        let mass = |ui: &mut Ui,
                    label: &str,
                    v: &mut f64,
                    range: std::ops::RangeInclusive<f64>,
                    suffix: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(v).range(range).speed(0.01).suffix(suffix));
                ui.label(label);
            });
        };
        ui.checkbox(&mut self.keller, "Keller");
        if self.keller {
            mass(ui, "Keller · lichte Höhe", &mut self.ug, 2.1..=5., " m");
        }
        let max = self.grenze();
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut self.oben).range(0..=max).speed(0.1));
            ui.label("Obergeschosse");
        });
        if self.oben > 0 {
            mass(
                ui,
                "Lichte Höhe je Obergeschoss",
                &mut self.og,
                2.1..=5.,
                " m",
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.sattel, false, "Flachdach");
            ui.selectable_value(&mut self.sattel, true, "Satteldach");
        });
        if self.sattel {
            mass(ui, "Dachneigung", &mut self.pitch, 5.0..=65., "°");
            mass(
                ui,
                "Überstand ab Achsrahmen",
                &mut self.edge,
                0.2..=2.,
                " m",
            );
            ui.checkbox(&mut self.rotate, "First um 90° drehen");
            ui.small(
                "Der First folgt zunächst der längeren Seite des Dachrahmens. Bei Rücksprüngen die Überdachung prüfen.",
            );
        } else {
            ui.small("Die obere Dachplatte folgt dem Umriss. Gefälle, Abdichtung und Attika noch planen.");
        }
    }
    pub(crate) fn umfang(self, ui: &mut Ui) {
        ui.small(if self.sattel {
            "Bodenplatte, Decken und Satteldach mit Giebel."
        } else {
            "Bodenplatte und Decken mit flacher Dachplatte. Gefälle und Dachaufbau noch planen."
        });
        if self.keller {
            ui.small("Der Keller übernimmt die Wände und Innentüren. Kellerbelichtung prüfen.");
        }
        if self.oben != 0 {
            ui.small("Obergeschosse übernehmen Wände, Innentüren und Fenster. Außentüren bleiben im Erdgeschoss.");
        }
        ui.small(if self.keller || self.oben > 0 {
            "Treppen, Gründung und Anschlüsse noch planen."
        } else {
            "Gründung und Anschlüsse noch planen."
        });
    }
}

/// Vergleicht die Achsrahmen der Außenkanten in einem lokalen Bezug.
/// So wächst das Dach bei einem auf dem Grundstück gedrehten Haus nicht
/// bis zum achsparallelen Begrenzungsrechteck des gesamten Entwurfs.
fn rahmen(ring: &[Pt], edge: f64) -> (Vec<Pt>, f64) {
    let ursprung = ring[0];
    let mut best = f64::INFINITY;
    let mut loesung = (vec![], 0.);
    let richtungen = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .filter_map(|(&a, &b)| {
            if a.dist(b) < 1e-8 {
                return None;
            }
            let v = b - a;
            let winkel = (v.y.atan2(v.x).to_degrees() + 45.).rem_euclid(90.) - 45.;
            Some(winkel)
        });
    for winkel in std::iter::once(0.).chain(richtungen) {
        let (s, c) = winkel.to_radians().sin_cos();
        let (mut x0, mut x1, mut y0, mut y1) = (0_f64, 0_f64, 0_f64, 0_f64);
        for &p in ring {
            let v = p - ursprung;
            let x = v.x * c + v.y * s;
            let y = v.y * c - v.x * s;
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        x0 -= edge;
        y0 -= edge;
        x1 += edge;
        y1 += edge;
        let a = (x1 - x0) * (y1 - y0);
        if a >= best - 1e-8 {
            continue;
        }
        let ort = |x: f64, y: f64| ursprung + Pt::new(c * x - s * y, s * x + c * y);
        best = a;
        loesung = (
            vec![ort(x0, y0), ort(x1, y0), ort(x1, y1), ort(x0, y1)],
            if y1 - y0 > x1 - x0 + 1e-8 {
                winkel + 90.
            } else {
                winkel
            },
        );
    }
    loesung
}

pub(super) fn dach(b: &mut Book, s: Settings, thick: f64) -> R<()> {
    let h = b.house.as_ref().ok_or("Das Haus fehlt.")?;
    let top = h.levels.len() - 1;
    let outline = &h.roof.outline;
    if !s.sattel {
        if !b.site.covers_roof(outline) {
            return Err("Die Dachplatte überschreitet die Grundstücksgrenze.".into());
        }
        return Ok(());
    }
    let (ring, winkel) = rahmen(outline, s.edge);
    if !b.site.covers_roof(&ring) {
        return Err("Dach überschreitet die Grundstücksgrenze. Überstand oder Lage prüfen.".into());
    }
    let mut roof = Body::new(Shape::Roof, ring, b);
    roof.level = Some(b.identity.part("storey", top));
    roof.label = "Satteldach · Wohnhaus".into();
    roof.angle = (winkel + if s.rotate { 90. } else { 0. }).rem_euclid(180.);
    roof.pitch = s.pitch;
    roof.gable = Some(thick);
    roof.z = h.levels[top].clear + h.roof.depth() + roof.depth * roof.area_factor() + 0.02;
    b.volumes.bodies.push(roof);
    Ok(())
}
