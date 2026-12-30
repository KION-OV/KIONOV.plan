use super::daten::Daten;
use bp::{
    engine::{light::Map, thermal::Field3},
    model::Fabric,
    study::{Method, Output, Study},
};
use eframe::egui::{self, vec2, Color32, Pos2, Rect, Ui};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn bericht(d: &Daten, ziel: &Path) -> Result<(), String> {
    let s = &d.studie;
    d.pruefen(s.selected)?;
    let roh = json!({"schema":"kionov.plan-bauphysik-bericht/1","projekt":s.project.uid,"index":s.case().model.revision,
        "eingabe":d.revision,"datei":d.datei,"letzte_dateipruefsumme":d.gespeichert,"entwurf":bp::store::hash(&d.original),"plan":s.project.source,"raum":s.case().model.zones[s.zone].id,
        "varianten":s.project.cases.iter().map(|c|&c.name).collect::<Vec<_>>(),
        "quelle":d.stand.quelle,"ausgabe":d.stand.ausgabe,"annahme":d.stand.annahme,
        "einheiten":"m, m², m³, °C, W, W/K, W/(m²K), W/(mK), kWh, lx, dB","zonen":d.zonen,
        "hinweise":d.hinweise,"energie_offen":d.energie_offen,
        "ergebnisse":s.records.iter().map(|r|json!({"id":r.id,"verfahren":r.version,"eingaben":r.stamp,
          "aktuell":s.active(r.result.method(),r.case,r.zone).is_some_and(|a|a.id==r.id)})).collect::<Vec<_>>(),
        "zusatz":d.zusatz.iter().map(|((i,v),(k,x))|json!({"variante":i,"verfahren":super::fenster::NAMEN.get(*v),"quelle":k,"aktuell":*k==super::fenster::kennung(d,*v,*i,s.zone),"werte":x})).collect::<Vec<_>>(),
        "historisch":d.historisch.iter().map(|(q,r)|json!({"quelle":q,"id":r.id,"verfahren":r.version,"eingaben":r.stamp,"aktuell":false})).collect::<Vec<_>>(),
        "freigabe":false});
    bp::report::export(s, ziel, s.lang).map_err(|e| format!("{e:#}"))?;
    std::fs::write(
        ziel.join("PLAN.json"),
        serde_json::to_vec_pretty(&roh).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn vergleich(ui: &mut Ui, s: &Study) {
    ui.heading("Variantenvergleich");
    let a = bp::report::metrics(s, 0, s.lang);
    let b = bp::report::metrics(s, 1, s.lang);
    egui::ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("bp_vergleich")
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Größe");
                ui.strong(&s.project.cases[0].name);
                ui.strong(&s.project.cases[1].name);
                ui.strong("A − B");
                ui.end_row();
                for (links, rechts) in a.iter().zip(&b) {
                    ui.label(format!("{} [{}]", links.name, links.unit));
                    ui.label(links.formatted(s.lang));
                    ui.label(rechts.formatted(s.lang));
                    ui.label(
                        bp::report::delta(s, 1, links, rechts)
                            .map_or_else(|| "–".into(), |x| s.lang.num(x, links.precision)),
                    );
                    ui.end_row();
                }
            });
    });
}

pub(super) fn farbe(x: f64, min: f64, max: f64) -> Color32 {
    let v = ((x - min) / (max - min).max(1e-10)).clamp(0., 1.);
    let pal = [
        [21., 55., 116.],
        [0., 147., 192.],
        [45., 194., 167.],
        [246., 194., 68.],
        [204., 58., 36.],
    ];
    let i = ((v * 4.) as usize).min(3);
    let f = v * 4. - i as f64;
    let kanal = |k: usize| (pal[i][k] * (1. - f) + pal[i + 1][k] * f) as u8;
    Color32::from_rgb(kanal(0), kanal(1), kanal(2))
}
fn feld(ui: &mut Ui, feld: &Field3, f: &Fabric, ebene: &mut usize) {
    let [nx, ny, nz] = feld.shape();
    let [x, y, z] = &feld.axes;
    *ebene = (*ebene).min(nz - 1);
    if nz > 1 {
        ui.add(egui::Slider::new(ebene, 0..=nz - 1).text("Schnittebene"));
    }
    let (a, b) = feld
        .t
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    ui.label(format!(
        "Temperaturfeld · {a:.2} bis {b:.2} °C · {nx} × {ny} × {nz} Zellen · z = {:.1} mm",
        500. * (z[*ebene] + z[*ebene + 1])
    ));
    let w = ui.available_width().min(680.);
    let (rect, r) = ui.allocate_exact_size(vec2(w, 245.), egui::Sense::hover());
    let mass = (rect.width() as f64 / (x[nx] - x[0])).min(rect.height() as f64 / (y[ny] - y[0]));
    let pt = |i: usize, j: usize| {
        Pos2::new(
            rect.left() + ((x[i] - x[0]) * mass) as f32,
            rect.bottom() - ((y[j] - y[0]) * mass) as f32,
        )
    };
    let mut probe = None;
    let mut mesh = egui::Mesh::default();
    for j in 0..ny {
        for i in 0..nx {
            let k = (*ebene * ny + j) * nx + i;
            let zelle = Rect::from_two_pos(pt(i, j), pt(i + 1, j + 1));
            mesh.add_colored_rect(zelle, farbe(feld.t[k], a, b));
            if r.hover_pos().is_some_and(|p| zelle.contains(p)) {
                probe = Some((k, i, j, zelle));
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if let Some((k, i, j, zelle)) = probe {
        let q = |a| feld.flux(k, a, f.inside, f.outside, f.rsi, f.rse);
        ui.painter()
            .circle_stroke(zelle.center(), 4., egui::Stroke::new(2_f32, Color32::WHITE));
        ui.label(format!(
            "Probe · x {:.2} mm · y {:.2} mm · {:.3} °C · qx {:.3} W/m² · qy {:.3} W/m²",
            500. * (x[i] + x[i + 1]),
            500. * (y[j] + y[j + 1]),
            feld.t[k],
            q(0),
            q(1)
        ));
    } else {
        ui.label("Mit dem Zeiger Temperatur und Wärmestromdichte ablesen.");
    }
}

fn raster(ui: &mut Ui, m: &Map, einheit: &str) {
    let (min, mittel, max) = m.stats();
    ui.label(format!(
        "Minimum {min:.2} · Mittel {mittel:.2} · Maximum {max:.2} {einheit}"
    ));
    let seite = (ui.available_width().min(580.) / m.cols as f32).min(230. / m.rows as f32);
    let (r, response) = ui.allocate_exact_size(
        vec2(seite * m.cols as f32, seite * m.rows as f32),
        egui::Sense::hover(),
    );
    let mut probe = None;
    for (i, v) in m.values.iter().enumerate() {
        if let Some(v) = v {
            let pos =
                r.left_bottom() + vec2((i % m.cols) as f32, -((i / m.cols + 1) as f32)) * seite;
            let zelle = Rect::from_min_size(pos, vec2(seite, seite));
            ui.painter().rect_filled(zelle, 0., farbe(*v, min, max));
            if response.hover_pos().is_some_and(|p| zelle.contains(p)) {
                probe = Some((i, v));
            }
        }
    }
    if let Some((i, v)) = probe {
        ui.label(format!("Messpunkt {} · {v:.2} {einheit}", i + 1));
    }
}
pub(super) fn zeigen(
    ui: &mut Ui,
    d: &Daten,
    v: usize,
    schnitt: &mut usize,
    zeit: &mut usize,
    extra: Option<&Value>,
) {
    let s = &d.studie;
    if v == 7 {
        if let Some(r) = s.survey(s.selected) {
            for e in &r.issues {
                ui.label(e);
            }
            for a in &r.rows {
                ui.label(format!(
                    "{} · {:.3} m · {}",
                    a.line.label(),
                    a.line.metres,
                    a.state(s.lang)
                ));
                if let Some(x) = a.reading() {
                    ui.label(format!(
                        "{:.2} °C · {:.2} % · Δm {:.4} kg · Rest {:.4} kg · {:.2} J",
                        x.t, x.rh, x.delta_kg, x.balance_kg, x.balance_j
                    ));
                }
            }
        } else {
            ui.label("Anschlussfeuchte neu berechnen.");
        }
        return;
    }
    let Some(&m) = Method::ALL.get(v) else {
        if let Some(x) = extra {
            match v {
                13 => {
                    ui.label(format!(
                        "{} h · {} Zellen · Maximum {} Masse-% · {}",
                        x["hours"], x["cells"], x["peak"], x["when"]
                    ));
                    ui.label(format!(
                        "Bilanzrest {} kg · {} J",
                        x["mass_error_kg"], x["heat_error_j"]
                    ));
                    if let Ok(run) = serde_json::from_value::<bp::expertise::Run>(x.clone()) {
                        if let Some(q) = run.refinement {
                            ui.label(q.summary(s.lang));
                            ui.label(q.details(s.lang));
                        }
                    }
                }
                10 => super::schnitt::ausgabe(ui, x),
                11 => {
                    let r = &x["ergebnis"];
                    ui.label(format!(
                        "{} m · ψ {} W/(mK) · L₂D {} W/(mK)",
                        x["linie"]["metres"], r["psi"], r["l2d"]
                    ));
                    ui.label(format!(
                        "{} Zellen · Δψ {} W/(mK) · Rest {} · fRsi {}",
                        r["cells"], r["delta"], r["imbalance"], r["factor"]
                    ));
                    ui.label(
                        "Idealisierter Schnitt. Kennwert und Maßbezug vor der Zuordnung prüfen.",
                    );
                }
                12 => {
                    if let Ok(licht) = serde_json::from_value::<bp::engine::light::Light>(x.clone())
                    {
                        raster(ui, &licht.total, "%");
                    }
                }
                6 => {
                    let monat = &x["monat"];
                    ui.label(format!(
                        "Monat {} · Kondensat {} kg/m²",
                        monat["month"], monat["condensed"]
                    ));
                    for (i, p) in x["profil"]["nodes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        ui.label(format!(
                            "{} mm · sd {} m · {} °C · {} Pa",
                            p["mm"], p["sd"], monat["temperature"][i], monat["pressure"][i]
                        ));
                    }
                }
                8 => {
                    ui.label(format!(
                        "Heizen {} kWh · Kühlen {} kWh",
                        x["heating_kwh"], x["cooling_kwh"]
                    ));
                    for m in x["months"].as_array().into_iter().flatten() {
                        ui.label(format!(
                            "{} · Außen {} °C · Wärme {} kWh · Kälte {} kWh",
                            m["month"], m["outdoor_c"], m["heating_kwh"], m["cooling_kwh"]
                        ));
                    }
                }
                _ => {
                    ui.label(format!(
                        "{} Zellen gerechnet · Version {}",
                        x["evaluated"], x["version"]
                    ));
                }
            }
            for e in x["issues"].as_array().into_iter().flatten() {
                ui.label(e.to_string());
            }
            ui.collapsing("Alle Werte und Quellen", |ui| {
                ui.monospace(serde_json::to_string_pretty(x).unwrap_or_default());
            });
        } else {
            ui.label("Noch kein aktuelles Ergebnis.");
        }
        return;
    };
    for ((quelle, ausgabe, _), r) in d
        .historisch
        .iter()
        .filter(|(_, r)| r.case == s.selected && r.result.method() == m)
    {
        ui.push_id(&r.id, |ui| {
            ui.collapsing(
                format!("Historisch · {quelle} · {ausgabe} · {}", r.version),
                |ui| {
                    ui.label(&r.stamp);
                    if let Output::Heat(h) = &r.result {
                        ui.label(format!("{:.4} W/K", h.h));
                    }
                    ui.monospace(serde_json::to_string_pretty(&r.result).unwrap_or_default());
                },
            );
        });
    }
    let Some(r) = s.active(m, s.selected, s.zone) else {
        ui.label("Neu berechnen · kein aktuelles Ergebnis für diese Eingaben.");
        for r in s
            .records
            .iter()
            .filter(|r| r.case == s.selected && r.result.method() == m)
        {
            ui.label(format!("Historisch · {} · {}", r.version, r.stamp));
            if let Output::Heat(h) = &r.result {
                ui.label(format!("Früherer Leitwert {:.4} W/K", h.h));
            }
        }
        return;
    };
    ui.label(format!("{} · {} ms · {}", r.version, r.elapsed_ms, r.stamp));
    match &r.result {
        Output::Heat(h) => {
            ui.heading(format!("{:.4} W/K · {:.3} m² Hülle", h.h, h.envelope));
            ui.label(format!(
                "U {:.4} W/(m²K) · opak {:.4} m² · Öffnungen {:.4} m²",
                h.u, h.opaque, h.openings
            ));
            ui.label(format!(
                "Referenzaufbau · R {:.4} m²K/W · sd {:.3} m · q {:.3} W/m²",
                h.resistance, h.sd, h.flux
            ));
            for (i, t) in h.interfaces.iter().enumerate() {
                ui.label(format!("Grenzfläche {} · {t:.3} °C", i + 1));
            }
            for c in &h.components {
                ui.label(format!(
                    "{} · {:.4} m² × {:.4} W/(m²K) = {:.4} W/K",
                    c.key, c.area, c.u, c.h
                ));
            }
        }
        Output::Bridge(b) => {
            ui.heading(format!("ψ {:.5} W/(mK) · fRsi {:.4}", b.psi, b.factor));
            if let Some(x) = b.chi {
                ui.label(format!("χ {x:.6} W/K"));
            }
            ui.label(format!(
                "Oberfläche min. {:.2} °C · {} Schritte · Rest {:.3e}",
                b.field.surface_min, b.field.steps, b.field.residual
            ));
            if let Some(c) = &b.change {
                ui.label(format!(
                    "Netzvergleich mit {} Zellen · Δψ {:.6} W/(mK) · ΔTmin {:.3} K",
                    c.cells, c.delta_psi, c.delta_min
                ));
            }
            feld(ui, &b.field, &s.case().fabric, schnitt);
        }
        Output::Energy(e) => {
            ui.heading(format!(
                "Heizen {:.2} kWh · Kühlen {:.2} kWh",
                e.heat, e.cool
            ));
            ui.label(format!(
                "Spitzen {:.3} / {:.3} kW · Rest {:.3e} Wh · keine Endenergie",
                e.peak_heat, e.peak_cool, e.imbalance_wh
            ));
            if let Some(reihe) = e.zones.get(s.zone) {
                *zeit = (*zeit).min(e.hours - 1);
                ui.add(egui::Slider::new(zeit, 0..=e.hours - 1).text("Stunde ab Beginn"));
                let h = &reihe[*zeit];
                ui.label(format!("{} · Luft {:.2} °C · operativ {:.2} °C · {:.1} % · CO₂ {:.0} ppm · Kondensat {:.2} g",s.case().model.zones[s.zone].name,h.air,h.operative,h.rh,h.co2,h.condensate_g));
            }
            for m in &e.monthly {
                ui.label(format!(
                    "{:02}/{} · {} h · Heizen {:.2} kWh · Kühlen {:.2} kWh · Solar {:.2} kWh",
                    m.month, m.year, m.hours, m.heat, m.cool, m.solar
                ));
            }
        }
        Output::Light(l) => {
            ui.heading("Beleuchtungsstärke auf der Nutzebene [lx]");
            raster(ui, &l.total, "lx");
            for (name, m) in [
                ("Direkt", &l.direct),
                ("Diffus", &l.diffuse),
                ("Reflektiert", &l.reflected),
            ] {
                ui.collapsing(name, |ui| raster(ui, m, "lx"));
            }
        }
        Output::Sound(a) => {
            ui.heading("Nachhall und Übertragungswege");
            let wert = |x: Option<f64>| x.map_or("offen".into(), |v| format!("{v:.2}"));
            for b in &a.bands {
                ui.label(format!(
                    "{} Hz · T {} s · Luft {} dB · Trittschall {} dB · Anlage {} dB · außen {} dB",
                    b.hz,
                    wert(b.rt),
                    wert(b.air),
                    wert(b.impact),
                    wert(b.plant),
                    wert(b.outdoor)
                ));
            }
            raster(ui, &a.map, "dB");
        }
        Output::Hygro(h) => {
            let f = &h.result;
            ui.label(format!(
                "{} Schritte · Wasserrest {:.5} kg · Wärmerest {:.3} J",
                f.accepted_steps, f.water_balance_kg, f.heat_balance_j
            ));
            if !f.frames.is_empty() {
                *zeit = (*zeit).min(f.frames.len() - 1);
                ui.add(egui::Slider::new(zeit, 0..=f.frames.len() - 1).text("Ausgabe"));
                let a = &f.frames[*zeit];
                ui.label(format!("{} · Wasser {:.4} kg", a.time, a.water_kg));
                if !a.fields.is_empty() {
                    *schnitt = (*schnitt).min(a.fields.len() - 1);
                    ui.add(egui::Slider::new(schnitt, 0..=a.fields.len() - 1).text("Zelle"));
                    if let Some(p) = &a.fields[*schnitt] {
                        ui.label(format!(
                            "{:.2} °C · {:.2} % · {:.3} kg/m³",
                            p.t, p.rh, p.water
                        ));
                    }
                }
            }
        }
    }
}
