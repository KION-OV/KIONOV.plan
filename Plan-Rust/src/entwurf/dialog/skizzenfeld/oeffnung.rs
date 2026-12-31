//! Breiten und Abstände beziehen sich auf die gezeichnete Wand. Die
//! Übernahme prüft die tatsächliche Höhe der zugeordneten PLAN-Wand.
use super::*;
use crate::entwurf::skizze::Profil;

pub(super) fn feld(ui: &mut Ui, sketch: &mut Sketch, choice: usize) -> bool {
    let n = sketch.lines.ring.len();
    let max = n + sketch.lines.inside.len();
    let (mut host, mut t, mut w, mut fenster) = sketch.lines.cuts[choice];
    let frei = !sketch.locked || host >= n;
    let art = fenster;
    if frei {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut fenster, false, "Tür");
            ui.selectable_value(&mut fenster, true, "Fenster");
        });
        if art != fenster {
            sketch.profile.remove(&choice);
        }
        let mut h = host + 1;
        ui.add(
            egui::DragValue::new(&mut h)
                .range(if sketch.locked { n + 1 } else { 1 }..=max)
                .prefix("Wand "),
        );
        host = h - 1;
        ui.add(egui::Slider::new(&mut t, 0.0..=1.).text("Mitte"));
    } else {
        ui.label(format!(
            "{} an Wand {} · fixiert",
            if fenster { "Fenster" } else { "Tür" },
            host + 1
        ));
    }
    if let Some(e) = sketch.lines.edges().nth(host) {
        if let Ok(s) = sketch.wandmass(e) {
            let mut width = w * s;
            let laenge = dist(e[0], e[1]) * s;
            let mut mitte = t * laenge;
            if frei {
                if laenge > 0. && number(ui, "Mitte ab Anfang in m", &mut mitte, 0.0..=laenge) {
                    t = mitte / laenge;
                }
                if number(ui, "Breite in m", &mut width, 0.3..=8.) {
                    w = width / s;
                }
            } else {
                ui.label(
                    format!("Mitte ab Anfang {:.3} m · Breite {:.3} m", mitte, width)
                        .replace('.', ","),
                );
            }
        }
    }
    let mut m = sketch
        .profile
        .get(&choice)
        .copied()
        .unwrap_or_else(|| Profil::standard(fenster));
    if frei {
        let mut geaendert = false;
        if fenster {
            geaendert |= number(ui, "Brüstung in m", &mut m.bruestung, 0.0..=100.);
        }
        geaendert |= number(ui, "Höhe in m", &mut m.hoehe, 0.3..=100.);
        if !fenster {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Band wechseln").clicked() {
                    m.band_wechseln ^= true;
                    geaendert = true;
                }
                if ui.button("Aufschlag wechseln").clicked() {
                    m.richtung_wechseln ^= true;
                    geaendert = true;
                }
            });
        }
        if geaendert {
            sketch.profile.insert(choice, m);
        }
        if sketch.profile.contains_key(&choice) {
            if ui.small_button("Auf Standardwerte zurücksetzen").clicked() {
                sketch.profile.remove(&choice);
            }
        } else {
            ui.small("Standardwerte für die Vorschau. Am Bestand gilt die vorhandene Öffnung.");
        }
    } else {
        ui.small(
            format!("Unterkante {:.2} m · Höhe {:.2} m", m.bruestung, m.hoehe).replace('.', ","),
        );
    }
    sketch.lines.cuts[choice] = (host, t, w, fenster);
    frei && ui.button("Öffnung entfernen").clicked()
}

pub(super) fn tuer(p: &egui::Painter, o: &Item, bild: impl Fn(Pt) -> Pos2, farbe: Color32) {
    let u = o.b - o.a;
    let v = o.leaf() - o.a;
    let strich = Stroke::new(1.5_f32, farbe);
    p.line_segment([bild(o.a), bild(o.leaf())], strich);
    let bogen = (0..=16)
        .map(|k| {
            let (s, c) = (k as f64 * std::f64::consts::FRAC_PI_2 / 16.).sin_cos();
            bild(o.a + u * c + v * s)
        })
        .collect();
    p.add(egui::Shape::line(bogen, Stroke::new(1_f32, farbe)));
}
