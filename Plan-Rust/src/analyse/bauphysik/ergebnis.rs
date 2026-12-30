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
    if s.records.iter().any(|r| {
        matches!(&r.result, Output::Hygro(h)
        if s.active(Method::Hygro,r.case,r.zone).is_some_and(|a| a.id == r.id)
        && { let local = bp::engine::hygro::Solver::local();
             h.solver != local.digest || local.checked().is_err() })
    }) {
        return Err(
            "Archiviertes Feuchtefeld · Solver prüfen und vor dem Bericht neu berechnen.".into(),
        );
    }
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
                9 => {
                    ui.label(format!(
                        "{} Zellen gerechnet · Version {} · {}",
                        x["evaluated"], x["version"], x["vorlage"]
                    ));
                    ui.label(format!("SHA-256 · {}", x["vorlage_sha256"]));
                    if let Some(errors) = x["errors"].as_object() {
                        for (k, msg) in errors {
                            ui.colored_label(crate::app::RED, format!("{k} · {msg}"));
                        }
                    }
                    for m in bp::klimahaus::static137::metrics() {
                        let wert = &x["values"][m.id];
                        let text = match wert {
                            serde_json::Value::Null => "offen".into(),
                            serde_json::Value::String(s) => s.clone(),
                            _ => wert.to_string(),
                        };
                        ui.label(format!(
                            "{} · {} {} · {}",
                            m.label(s.lang),
                            text,
                            m.unit,
                            m.addr()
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
    ui.small(format!(
        "{} · {} ms · Eingabestand",
        r.version, r.elapsed_ms
    ))
    .on_hover_text(&r.stamp);
    match &r.result {
        Output::Heat(h) => {
            ui.heading(format!(
                "Leitwert {:.4} W/K · {:.3} m² Hülle",
                h.h, h.envelope
            ));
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
            ui.separator();
            let labels = s.case().model.deck_labels();
            if s.case().parts.is_empty() {
                ui.label("Einzelbeiträge aus den Vorgaben der Variante · keine Bauteilzuordnungen");
            }
            let anteil = h.h - h.components.iter().map(|q| q.h).sum::<f64>();
            let anteil = if anteil.abs() < 0.00005 { 0. } else { anteil };
            ui.label(format!(
                "Anschlüsse und Zuschläge {} W/K",
                s.lang.num(anteil, 4)
            ));
            let mut rows = h.components.iter().collect::<Vec<_>>();
            rows.sort_by_cached_key(|q| labels.get(&q.key).unwrap_or(&q.key).clone());
            egui::ScrollArea::horizontal()
                .id_salt("leitwerte")
                .show(ui, |ui| {
                    egui::Grid::new("bp-anteile")
                        .striped(true)
                        .spacing([28., 6.])
                        .show(ui, |ui| {
                            for titel in ["Bauteil", "Fläche [m²]", "U [W/(m²K)]", "H [W/K]"] {
                                ui.strong(titel);
                            }
                            ui.end_row();
                            for c in rows {
                                ui.label(labels.get(&c.key).unwrap_or(&c.key))
                                    .on_hover_text(&c.key);
                                for x in [c.area, c.u, c.h] {
                                    ui.label(s.lang.num(x, 4));
                                }
                                ui.end_row();
                            }
                        });
                });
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
                ui.label(format!("Start {} UTC · Stunde +{} · Heizen {:.3} kWh · Kühlen {:.3} kWh · Sonne {:.3} kWh",e.start.format("%d.%m.%Y %H:%M"), *zeit,h.heat,h.cool,h.solar));
                ui.label(format!("Mittlere Oberflächentemperatur {:.2} °C · Raumluftkondensat ist kein Oberflächennachweis",h.surface));
                ui.label(format!("{} · Luft {:.2} °C · operativ {:.2} °C · {:.1} % · CO₂ {:.0} ppm · Kondensat {:.2} g",s.case().model.zones[s.zone].name,h.air,h.operative,h.rh,h.co2,h.condensate_g));
            }
            ui.label(format!(
                "Freier Betrieb {} Raumstunden · Über Kühlsoll während Nutzung {} Raumstunden",
                e.free_zone_hours, e.summer_hours
            ));
            ui.collapsing("Monatswerte des Raums",|ui|{
                let mut start=0;
                for m in &e.monthly{
                    let ende=start+m.hours as usize;
                    if let Some(werte)=e.zones.get(s.zone).and_then(|v|v.get(start..ende)){
                        ui.label(format!("{:02}/{} · Wärme {:.3} kWh · Kälte {:.3} kWh · Solar {:.3} kWh · CO₂ maximal {:.0} ppm",m.month,m.year,werte.iter().map(|h|h.heat).sum::<f64>(),werte.iter().map(|h|h.cool).sum::<f64>(),werte.iter().map(|h|h.solar).sum::<f64>(),werte.iter().map(|h|h.co2).fold(0.,f64::max)));
                    }
                    start=ende;
                }
            });
            ui.strong("Gesamtgebäude");
            for m in &e.monthly {
                ui.label(format!(
                    "{:02}/{} · {} h · Heizen {:.2} kWh · Kühlen {:.2} kWh · Solar {:.2} kWh",
                    m.month, m.year, m.hours, m.heat, m.cool, m.solar
                ));
            }
        }
        Output::Light(l) => {
            ui.heading("Beleuchtungsstärke auf der Nutzebene [lx]");
            ui.label(format!(
                "Sonnenhöhe {:.2}° · {} Messpunkte · {} Strahlen · {} Reflexionen",
                l.altitude, l.points, l.rays, l.bounces
            ));
            if let Some(area) = l.direct_area_m2 {
                ui.label(format!(
                    "Direkt beleuchtet · Rasterabschätzung {area:.3} m²"
                ));
            }
            raster(ui, &l.total, "lx");
            if let Some(e) = &l.electric {
                ui.label(format!(
                    "Mit Kunstlicht {:.1} lx im Mittel · {:.1} W · {:.1} %",
                    e.mean_lux,
                    e.power_w,
                    e.dim * 100.
                ));
                ui.collapsing("Leuchten", |ui| raster(ui, &e.artificial, "lx"));
                ui.collapsing("Tages- und Kunstlicht", |ui| raster(ui, &e.combined, "lx"));
            }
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
            let raum = |idx: Option<usize>| {
                idx.and_then(|i| s.case().model.zones.get(i))
                    .map_or_else(|| "offen".to_owned(), |z| z.name.clone())
            };
            ui.label(format!(
                "Luftschall mit Flanken aus {} · Trittschall von {} · jeweils größte Kontaktfläche",
                raum(a.adjacent),
                raum(a.above)
            ));
            ui.collapsing("Direktschall und erste Reflexionen bei 500 Hz", |ui| {
                ui.label(format!(
                    "Quelle {:?} m · Empfänger {:?} m · {:.2} m³",
                    a.source, a.receiver, a.volume
                ));
                for p in &a.paths {
                    let ort = p.via.map_or_else(
                        || "Direkt".to_owned(),
                        |[x, y, z]| format!("Über ({x:.3}, {y:.3}, {z:.3}) m"),
                    );
                    ui.label(format!(
                        "{ort} · {:.3} m · {:.2} ms · {:.2} dB",
                        p.length, p.arrival_ms, p.strength_db
                    ));
                }
            });
            ui.collapsing("Absorption und Abklingen", |ui| {
                for b in &a.bands {
                    ui.collapsing(
                        format!(
                            "{} Hz · {:.2} m² · diffus {:.3} s · Raum {} dB",
                            b.hz,
                            b.area,
                            b.diffuse_s,
                            wert(b.room_db)
                        ),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt(b.hz)
                                .max_height(172.)
                                .show_rows(ui, 22., b.decay.len(), |ui, range| {
                                    for n in range {
                                        ui.label(format!(
                                            "{:.3} s · {:.3} dB",
                                            n as f64 * 0.01,
                                            b.decay[n]
                                        ));
                                    }
                                });
                        },
                    );
                }
            });
            for b in &a.bands {
                let mit = |x: Option<f64>, u: &str| {
                    x.map_or_else(|| "offen".into(), |v| format!("{v:.2} {u}"))
                };
                ui.label(format!(
                    "{} Hz · T {} · Luft {} · Trittschall {} · Anlage {} · außen {}",
                    b.hz,
                    mit(b.rt, "s"),
                    mit(b.air, "dB"),
                    mit(b.impact, "dB"),
                    mit(b.plant, "dB"),
                    mit(b.outdoor, "dB")
                ));
            }
            ui.collapsing("Oktavbeiträge und Flanken",|ui|{
                for band in &a.bands{
                    ui.label(format!("{} Hz · Fassade {} dB · Glas {} dB · Anlage Luft {} dB · Körperschall {} dB",band.hz,wert(band.composite),wert(band.glass),wert(band.plant_air),wert(band.plant_solid)));
                    if let Some(p)=band.path_share{ui.label(format!("Direkt {:.2} · Flanken {:.2} / {:.2} / {:.2} / {:.2}",p[0],p[1],p[2],p[3],p[4]));}
                }
            });
            let labels = s.case().model.deck_labels();
            ui.collapsing("Luftschall nach Sender und Übertragungsweg",|ui|{
                ui.label("Energetische Summe für denselben Senderpegel. Enthält nur die erfassten Wege. Die pauschale Flankenabschätzung wird hier nicht addiert.");
                for (j,pair) in a.pairs.iter().enumerate() {
                    let name = pair.sender.as_ref().and_then(|id| s.case().model.zones.iter().find(|z| &z.id == id)).map_or("Außen", |z| z.name.as_str());
                    ui.push_id(j,|ui|{
                        ui.collapsing(format!("{name} · {} indirekte Wege",pair.indirect.len()),|ui|{
                            for (i,hz) in bp::model::BANDS.iter().enumerate() {
                                ui.strong(format!("{hz} Hz · D direkt {} dB · D zusammen {} dB",wert(pair.direct_db[i]),wert(pair.combined_db[i])));
                                for q in &pair.indirect {
                                    ui.label(format!("{} · D {} dB · {}",q.route,wert(q.difference_db[i]),q.source));
                                }
                            }
                        });
                    });
                }
            });
            ui.label("Direkter Luftschall je Trennelement · ohne Flankenzuschlag");
            for (idx, q) in a.contacts.iter().enumerate() {
                let name = q
                    .sender
                    .as_ref()
                    .and_then(|id| s.case().model.zones.iter().find(|z| &z.id == id))
                    .map_or("Außen", |z| z.name.as_str());
                ui.push_id(idx, |ui| {
                    ui.collapsing(
                        format!(
                            "{} · {} · {:.3} m² · {}",
                            labels.get(&q.key).unwrap_or(&q.key),
                            name,
                            q.area,
                            if q.r_db.is_some() {
                                q.source.as_str()
                            } else {
                                "Daten offen"
                            }
                        ),
                        |ui| {
                            if let (Some(r), Some(delta)) = (q.r_db, q.difference_db) {
                                for (i, hz) in bp::model::BANDS.iter().enumerate() {
                                    ui.label(format!(
                                        "{hz} Hz · R {:.2} dB · D {:.2} dB",
                                        r[i], delta[i]
                                    ));
                                }
                            } else {
                                ui.label("Schalldämmmaß und Quelle am Bauteil ergänzen.");
                            }
                        },
                    );
                });
            }
            raster(ui, &a.map, "dB");
        }
        Output::Hygro(h) => {
            let f = &h.result;
            ui.small(format!(
                "Solver {:.12} · Wetter {:.12}",
                h.solver, h.weather_hash
            ))
            .on_hover_text(format!(
                "SHA-256\nSolver {}\nWetter {}",
                h.solver, h.weather_hash
            ));
            let solver = bp::engine::hygro::Solver::local();
            if h.solver != solver.digest || !solver.path.is_file() {
                ui.label("Archiviertes Feld · Lokaler Solver fehlt oder hat sich geändert.");
            } else if !solver.integrated() {
                ui.label(
                    "Archiviertes Feld · Externer Solver wird beim Start und beim Bericht geprüft.",
                );
            }
            ui.label(format!(
                "{} Schritte · Wasserrest {:.5} kg · Wärmerest {:.3} J",
                f.accepted_steps, f.water_balance_kg, f.heat_balance_j
            ));
            if !f.frames.is_empty() {
                *zeit = (*zeit).min(f.frames.len() - 1);
                ui.add(egui::Slider::new(zeit, 0..=f.frames.len() - 1).text("Ausgabe"));
                let a = &f.frames[*zeit];
                ui.label(format!("{} · Wasser {:.4} kg", a.time, a.water_kg));
                feuchtefeld(ui, f, a, schnitt);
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

fn feuchtefeld(
    ui: &mut Ui,
    f: &bp::engine::hygro::Outcome,
    a: &bp::engine::hygro::Frame,
    probe: &mut usize,
) {
    let [nx, ny, nz] = f.shape();
    if nx * ny * nz == 0 || nx * ny * nz != a.fields.len() {
        return;
    }
    *probe = (*probe).min(a.fields.len() - 1);
    let mut ebene = *probe / (nx * ny);
    if nz > 1
        && ui
            .add(egui::Slider::new(&mut ebene, 0..=nz - 1).text("z-Ebene"))
            .changed()
    {
        *probe = ebene * nx * ny + *probe % (nx * ny);
    }
    let unit = ui.make_persistent_id("feuchtefeld");
    let mut art = ui.data(|d| d.get_temp::<usize>(unit).unwrap_or(0));
    ui.horizontal_wrapped(|ui| {
        for (i, n) in ["Temperatur [°C]", "Relative Feuchte [%]", "Wasser [kg/m³]"]
            .iter()
            .enumerate()
        {
            ui.selectable_value(&mut art, i, *n);
        }
    });
    ui.data_mut(|d| d.insert_temp(unit, art));
    let wert = |k: usize| {
        a.fields[k].as_ref().map(|q| match art {
            0 => q.t,
            1 => q.rh,
            _ => q.water,
        })
    };
    let start = nx * ny * ebene;
    let (min, max) = (start..start + nx * ny)
        .filter_map(wert)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
    if !min.is_finite() {
        ui.label("Keine Materialzellen auf dieser Ebene.");
        return;
    }
    ui.label(format!(
        "{nx} × {ny} × {nz} Zellen · {min:.3} bis {max:.3} · Messpunkt anklicken"
    ));
    let axis = |k: usize, j: usize| f.project["axes"][k][j].as_f64().unwrap_or_default();
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width().min(610.), 206.),
        egui::Sense::click(),
    );
    let pos = |x: usize, y: usize| {
        Pos2::new(
            rect.left()
                + rect.width() * ((axis(0, x) - axis(0, 0)) / (axis(0, nx) - axis(0, 0))) as f32,
            rect.bottom()
                - rect.height() * ((axis(1, y) - axis(1, 0)) / (axis(1, ny) - axis(1, 0))) as f32,
        )
    };
    let mut mesh = egui::Mesh::default();
    for y in 0..ny {
        for x in 0..nx {
            let k = start + y * nx + x;
            if let Some(v) = wert(k) {
                let r = Rect::from_two_pos(pos(x, y), pos(x + 1, y + 1));
                mesh.add_colored_rect(r, farbe(v, min, max));
                if response.clicked()
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|p| r.contains(p))
                {
                    *probe = k;
                }
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    let (i, j) = (*probe % nx, (*probe / nx) % ny);
    ui.painter().circle_stroke(
        Rect::from_two_pos(pos(i, j), pos(i + 1, j + 1)).center(),
        4.,
        egui::Stroke::new(1.5_f32, Color32::WHITE),
    );
    ui.label(format!(
        "Zellmitte [mm] · x {:.2} · y {:.2} · z {:.2}",
        500. * (axis(0, i) + axis(0, i + 1)),
        500. * (axis(1, j) + axis(1, j + 1)),
        500. * (axis(2, ebene) + axis(2, ebene + 1))
    ));
}
