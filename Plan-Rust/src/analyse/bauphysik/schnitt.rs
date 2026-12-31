//! Editable section geometry in metres, independent of screen coordinates.
use bp::{
    engine::{fem::*, Cancel},
    model::Case,
};
use eframe::egui::{self, DragValue, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize)]
pub(super) struct Eingabe {
    pub schnitt: Section,
    pub schritt: f64,
    pub teilung: usize,
    pub bezug: String,
    pub leitwert: Option<f64>,
}
impl Eingabe {
    pub(super) fn aus(c: &Case) -> Self {
        let f = &c.fabric;
        let h = c.detail.height;
        let mut x = 0.;
        let regions = f
            .layers
            .iter()
            .map(|l| {
                let a = [x, 0.];
                x += l.mm / 1000.;
                Region {
                    id: l.name.clone(),
                    lambda: l.conductivity,
                    a,
                    b: [x, h],
                    below: None,
                }
            })
            .collect();
        Self {
            schnitt: Section {
                outside_c: f.outside,
                inside_c: f.inside,
                soil_c: None,
                regions,
                edges: vec![
                    Boundary {
                        a: [0., 0.],
                        b: [0., h],
                        side: Side::Outside,
                        r: f.rse,
                    },
                    Boundary {
                        a: [x, 0.],
                        b: [x, h],
                        side: Side::Inside,
                        r: f.rsi,
                    },
                    Boundary {
                        a: [0., 0.],
                        b: [x, 0.],
                        side: Side::Adiabatic,
                        r: 0.,
                    },
                    Boundary {
                        a: [0., h],
                        b: [x, h],
                        side: Side::Adiabatic,
                        r: 0.,
                    },
                ],
            },
            schritt: 0.04,
            teilung: 4,
            bezug: String::new(),
            leitwert: None,
        }
    }
    pub fn berechnen(&self, sp: bp::model::Lang, stop: &Cancel) -> Result<Value, String> {
        if self.bezug.trim().is_empty() {
            return Err(sp
                .t(
                    "Objekt und Maßbezug des Schnitts ergänzen.",
                    "Completare oggetto e dimensioni di riferimento della sezione.",
                )
                .into());
        }
        let (vergleich, feld) = self
            .schnitt
            .refine(self.schritt, self.teilung, stop)
            .map_err(|e| format!("{e:#}"))?;
        let psi = self
            .leitwert
            .filter(|x| *x >= 0. && vergleich.converged)
            .zip(vergleich.fine.flux)
            .map(|(h, q)| q.l2d_w_mk - h);
        Ok(
            json!({"vergleich":vergleich,"psi":psi,"bezug":self.bezug,"x":feld.x,"y":feld.y,"c":feld.c,"material":feld.material}),
        )
    }
}
fn punkt(ui: &mut Ui, name: &str, a: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for (k, v) in ["x", "y"].iter().zip(a) {
            ui.label(*k);
            ui.add(DragValue::new(v).speed(0.001).suffix(" m"));
        }
    });
}
pub(super) fn formular(
    sp: bp::model::Lang,
    ui: &mut Ui,
    c: &Case,
    wert: &mut Option<Value>,
    fehler: &mut String,
) {
    ui.label(sp.t("Freier 2D-Schnitt. Der Startaufbau übernimmt nur die durchgehenden Schichten. Rippen und Anschlüsse geometrisch ergänzen.","Sezione 2D libera. La stratigrafia iniziale include solo gli strati continui. Aggiungere nervature e nodi nella geometria."));
    if ui
        .button(sp.t(
            "Aus Referenzaufbau ableiten",
            "Deriva dalla stratigrafia di riferimento",
        ))
        .clicked()
    {
        *wert = serde_json::to_value(Eingabe::aus(c)).ok();
    }
    let Some(wert) = wert else { return };
    let mut eingabe: Eingabe = match serde_json::from_value(wert.clone()) {
        Ok(v) => v,
        Err(e) => {
            *fehler = e.to_string();
            return;
        }
    };
    let s = &mut eingabe.schnitt;
    ui.label(sp.t(
        "Kennung des Anschlusses und Maßbezug",
        "Identificativo del nodo e riferimento dimensionale",
    ));
    ui.text_edit_singleline(&mut eingabe.bezug);
    ui.horizontal_wrapped(|ui| {
        ui.label(sp.t("Innen", "Interno"));
        ui.add(DragValue::new(&mut s.inside_c).suffix(" °C").speed(0.1));
        ui.label(sp.t("Außen", "Esterno"));
        ui.add(DragValue::new(&mut s.outside_c).suffix(" °C").speed(0.1));
        let mut boden = s.soil_c.is_some();
        if ui
            .checkbox(&mut boden, sp.t("Erdreich", "Terreno"))
            .changed()
        {
            s.soil_c = boden.then_some(c.usage.ground);
        }
        if let Some(t) = &mut s.soil_c {
            ui.add(DragValue::new(t).suffix(" °C").speed(0.1));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(sp.t("Netzweite", "Passo della mesh"));
        ui.add(
            DragValue::new(&mut eingabe.schritt)
                .speed(0.001)
                .suffix(" m"),
        );
        ui.label(sp.t("Verfeinerung bis", "Raffinamento fino a"));
        for i in [2, 4, 8] {
            ui.selectable_value(&mut eingabe.teilung, i, format!("×{i}"));
        }
        let mut refwert = eingabe.leitwert.is_some();
        if ui.checkbox(&mut refwert, "Σ U × l").changed() {
            eingabe.leitwert = refwert.then_some(0.);
        }
        if let Some(v) = &mut eingabe.leitwert {
            ui.add(DragValue::new(v).suffix(" W/(mK)").speed(0.001));
        }
    });
    let mut weg = None;
    for (i, r) in s.regions.iter_mut().enumerate() {
        ui.push_id(("gebiet", i), |ui| {
            ui.collapsing(
                fachtext!(sp, "Gebiet {} · {}", "Regione {} · {}", i + 1, r.id),
                |ui| {
                    ui.text_edit_singleline(&mut r.id);
                    punkt(ui, "A", &mut r.a);
                    punkt(ui, "B", &mut r.b);
                    ui.add(DragValue::new(&mut r.lambda).speed(0.001).suffix(" W/(mK)"));
                    let mut diagonal = r.below.is_some();
                    if ui
                        .checkbox(
                            &mut diagonal,
                            sp.t(
                                "Zweites Material unter der Diagonale",
                                "Secondo materiale sotto la diagonale",
                            ),
                        )
                        .changed()
                    {
                        r.below = diagonal.then(|| Material {
                            id: String::new(),
                            lambda: r.lambda,
                        });
                    }
                    if let Some(m) = &mut r.below {
                        ui.text_edit_singleline(&mut m.id);
                        ui.add(DragValue::new(&mut m.lambda).speed(0.001).suffix(" W/(mK)"));
                    }
                    if ui
                        .button(sp.t("Gebiet löschen", "Elimina regione"))
                        .clicked()
                    {
                        weg = Some(i);
                    }
                },
            )
        });
    }
    if let Some(i) = weg {
        s.regions.remove(i);
    }
    if ui
        .button(sp.t("Gebiet ergänzen", "Aggiungi regione"))
        .clicked()
    {
        s.regions.push(Region {
            id: String::new(),
            a: [0.; 2],
            b: [0.; 2],
            lambda: 0.,
            below: None,
        });
    }
    let mut weg = None;
    for (i, r) in s.edges.iter_mut().enumerate() {
        ui.push_id(("rand", i), |ui| {
            ui.collapsing(fachtext!(sp, "Rand {}", "Bordo {}", i + 1), |ui| {
                punkt(ui, "A", &mut r.a);
                punkt(ui, "B", &mut r.b);
                ui.horizontal_wrapped(|ui| {
                    for (k, v) in [
                        (sp.t("Innen", "Interno"), Side::Inside),
                        (sp.t("Außen", "Esterno"), Side::Outside),
                        (sp.t("Erdreich", "Terreno"), Side::Soil),
                        (sp.t("Adiabatisch", "Adiabatico"), Side::Adiabatic),
                    ] {
                        ui.selectable_value(&mut r.side, v, k);
                    }
                });
                ui.add(DragValue::new(&mut r.r).speed(0.001).suffix(" m²K/W"));
                if ui.button(sp.t("Rand löschen", "Elimina bordo")).clicked() {
                    weg = Some(i);
                }
            })
        });
    }
    if let Some(i) = weg {
        s.edges.remove(i);
    }
    if ui.button(sp.t("Rand ergänzen", "Aggiungi bordo")).clicked() {
        s.edges.push(Boundary {
            a: [0.; 2],
            b: [0.; 2],
            side: Side::Adiabatic,
            r: 0.,
        });
    }
    *wert = json!(eingabe);
}

pub(super) fn ausgabe(sp: bp::model::Lang, ui: &mut Ui, x: &Value) {
    let vergleich = &x["vergleich"];
    let fein = &vergleich["fine"];
    ui.strong(x["bezug"].as_str().unwrap_or_default());
    ui.label(fachtext!(
        sp,
        "{} Elemente · {} Knoten · Rest {}",
        "{} elementi · {} nodi · residuo {}",
        fein["elements"],
        fein["nodes"],
        fein["residual"]
    ));
    ui.label(fachtext!(
        sp,
        "Oberfläche {} °C · fRsi {} · Änderung {} K",
        "Superficie {} °C · fRsi {} · variazione {} K",
        fein["surface"]["c"],
        fein["surface"]["factor"],
        vergleich["surface_delta_k"]
    ));
    if let Some(q) = fein["flux"].as_object() {
        ui.label(fachtext!(
            sp,
            "L₂D {} W/(mK) · Bilanzrest {} W/m",
            "L₂D {} W/(mK) · residuo del bilancio {} W/m",
            q["l2d_w_mk"],
            q["imbalance"]
        ));
    }
    if vergleich["converged"] != true {
        ui.colored_label(
            crate::app::RED,
            sp.t(
                "Netzvergleich offen. Netzweite und Randbedingungen prüfen.",
                "Confronto delle mesh in sospeso. Verificare passo e condizioni al contorno.",
            ),
        );
    }
    if let Some(psi) = x["psi"].as_f64() {
        ui.label(fachtext!(
            sp,
            "ψ {} W/(mK) · keine automatische Übernahme",
            "ψ {} W/(mK) · nessuna assegnazione automatica",
            sp.num(psi, 5)
        ));
    }
    let (Some(xs), Some(ys), Some(cs)) = (x["x"].as_array(), x["y"].as_array(), x["c"].as_array())
    else {
        return;
    };
    let (nx, ny) = (xs.len(), ys.len());
    if nx < 2 || ny < 2 || nx * ny != cs.len() {
        return;
    }
    let (a, b) = cs
        .iter()
        .filter_map(Value::as_f64)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
    super::ergebnis::legende(ui, a, b, "°C");
    let (r, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(920.), 275.),
        egui::Sense::hover(),
    );
    let xx = |i: usize| xs[i].as_f64().unwrap_or_default();
    let yy = |i: usize| ys[i].as_f64().unwrap_or_default();
    let k = (r.width() as f64 / (xx(nx - 1) - xx(0))).min(r.height() as f64 / (yy(ny - 1) - yy(0)));
    let pt = |i: usize, j: usize| {
        egui::pos2(
            r.left() + ((xx(i) - xx(0)) * k) as f32,
            r.bottom() - ((yy(j) - yy(0)) * k) as f32,
        )
    };
    let mut mesh = egui::Mesh::default();
    let mut probe = None;
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if x["material"][j * (nx - 1) + i] == 0 {
                continue;
            }
            let t = |n: usize| cs[n].as_f64().unwrap_or_default();
            let n = j * nx + i;
            let z = egui::Rect::from_two_pos(pt(i, j), pt(i + 1, j + 1));
            let mittel = (t(n) + t(n + 1) + t(n + nx) + t(n + nx + 1)) / 4.;
            mesh.add_colored_rect(z, super::ergebnis::farbe(mittel, a, b));
            if response.hover_pos().is_some_and(|p| z.contains(p)) {
                probe = Some(fachtext!(
                    sp,
                    "Zellmittel {} °C · x {} m · y {} m",
                    "Media della cella {} °C · x {} m · y {} m",
                    sp.num(mittel, 3),
                    sp.num(0.5 * (xx(i) + xx(i + 1)), 3),
                    sp.num(0.5 * (yy(j) + yy(j + 1)), 3)
                ));
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.label(probe.unwrap_or_else(|| {
        sp.t(
            "Für eine Temperaturprobe über das Feld fahren.",
            "Passare sul campo per leggere la temperatura.",
        )
        .into()
    }));
}
