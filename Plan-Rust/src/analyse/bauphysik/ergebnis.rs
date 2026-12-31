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
    bericht_mit_tabellen(d, ziel, false)
}
pub(super) fn bericht_mit_tabellen(d: &Daten, ziel: &Path, voll: bool) -> Result<(), String> {
    let sp = d.studie.lang;
    let s = &d.studie;
    d.pruefen(s.selected)?;
    if s.records.iter().any(|r| {
        matches!(&r.result, Output::Hygro(h)
        if s.active(Method::Hygro,r.case,r.zone).is_some_and(|a| a.id == r.id)
        && { let local = bp::engine::hygro::Solver::local();
             h.solver != local.digest || !local.path.is_file() || local.checked().is_err() })
    }) {
        return Err(
            sp.t("Archiviertes Feuchtefeld · Solver prüfen und vor dem Bericht neu berechnen.","Campo igrotermico archiviato. Verificare il solutore e ricalcolare prima della relazione.").into(),
        );
    }
    if s.joint_runs.iter().any(|q| {
        s.survey(q.case).is_some_and(|a| std::ptr::eq(a, q))
            && super::dateien::solver().ok().as_deref() != Some(q.solver.as_str())
    }) {
        return Err(sp
            .t(
                "Archivierte Anschlussfeuchte · Solver vor dem Bericht prüfen.",
                "Umidità del nodo archiviata. Verificare il solutore prima della relazione.",
            )
            .into());
    }
    let roh = json!({"schema":"kionov.plan-bauphysik-bericht/1","projekt":s.project.uid,"index":s.case().model.revision,
        "eingabe":d.revision,"datei":d.datei,"letzte_dateipruefsumme":d.gespeichert,"entwurf":bp::store::hash(&d.original),"plan":s.project.source,"raum":s.case().model.zones[s.zone].id,
        "varianten":s.project.cases.iter().map(|c|&c.name).collect::<Vec<_>>(),
        "quelle":d.stand.quelle,"ausgabe":d.stand.ausgabe,"annahme":d.stand.annahme,
        "einheiten":"m, m², m³, °C, W, W/K, W/(m²K), W/(mK), kWh, lx, dB","zonen":d.zonen,
        "hinweise":d.hinweise,"energie_offen":d.energie_offen,
        "ergebnisse":s.records.iter().map(|r|json!({"id":r.id,"verfahren":r.version,"eingaben":r.stamp,
          "aktuell":s.active(r.result.method(),r.case,r.zone).is_some_and(|a|a.id==r.id)})).collect::<Vec<_>>(),
        "zusatz":d.zusatz.iter().map(|q|json!({"variante":q.i,"verfahren":super::fenster::NAMEN.get(q.v),"quelle":q.quelle,"eingabe":q.eingabe,"kennung":q.kennung,"objekt":q.objekt,"raum":q.raum,"aktuell":super::auswertung::aktuell(d,q.i,q.v).is_some_and(|x|std::ptr::eq(q,x)),"werte":q.werte})).collect::<Vec<_>>(),
        "historisch":d.historisch.iter().map(|(q,r)|json!({"quelle":q,"id":r.id,"verfahren":r.version,"eingaben":r.stamp,"aktuell":false})).collect::<Vec<_>>(),
        "freigabe":false});
    let tmp = ziel
        .parent()
        .ok_or(sp.t("Zielordner fehlt", "Manca la cartella di destinazione"))?
        .join(format!(".fach-{}", bp::store::unique()));
    bp::report::export(s, &tmp, s.lang).map_err(|e| format!("{e:#}"))?;
    std::fs::write(
        tmp.join("PLAN.json"),
        serde_json::to_vec_pretty(&roh).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    super::auswertung::tabellen(d, &tmp, voll)?;
    if d.zusatz.iter().any(|q| q.v == 9)
        && d.pruefung.vorlage != super::fenster::vorlagenschluessel(d.vorlage.as_deref()).ok()
    {
        return Err(sp
            .t(
                "Vorlage während der Ausgabe geändert. Bericht erneut erstellen.",
                "Modello cambiato durante l’esportazione. Rigenerare la relazione.",
            )
            .into());
    }
    let benutzt_solver = s.records.iter().any(|r| {
        matches!(&r.result, Output::Hygro(_))
            && s.active(Method::Hygro, r.case, r.zone)
                .is_some_and(|a| a.id == r.id)
    }) || (0..2).any(|i| {
        [7, 13]
            .iter()
            .any(|&v| super::auswertung::aktuell(d, i, v).is_some())
    });
    if benutzt_solver
        && !d
            .pruefung
            .passend(&super::dateien::solver_mit_sprache(d.studie.lang)?)
    {
        return Err(sp
            .t(
                "Solver während der Ausgabe geändert. Bericht erneut erstellen.",
                "Solutore cambiato durante l’esportazione. Rigenerare la relazione.",
            )
            .into());
    }
    std::fs::rename(tmp, ziel).map_err(|e| e.to_string())
}
pub(super) use super::auswertung::vergleich;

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
fn feld(sp: bp::model::Lang, ui: &mut Ui, feld: &Field3, f: &Fabric, ebene: &mut usize) {
    let [nx, ny, nz] = feld.shape();
    let [x, y, z] = &feld.axes;
    *ebene = (*ebene).min(nz - 1);
    if nz > 1 {
        ui.add(egui::Slider::new(ebene, 0..=nz - 1).text(sp.t("Schnittebene", "Piano di sezione")));
    }
    let (a, b) = feld
        .t
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    ui.label(fachtext!(
        sp,
        "Temperaturfeld · {} bis {} °C · {nx} × {ny} × {nz} Zellen · z = {} mm",
        "Campo di temperatura da {} a {} °C · {nx} × {ny} × {nz} celle · z = {} mm",
        sp.num(a, 2),
        sp.num(b, 2),
        sp.num(500. * (z[*ebene] + z[*ebene + 1]), 1)
    ));
    legende(ui, a, b, "°C");
    ui.label(sp.t(
        "Außen links · Innen rechts · Schnitt in der x/y-Ebene",
        "Esterno a sinistra · interno a destra · sezione sul piano x/y",
    ));
    let w = ui.available_width().min(920.);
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
        ui.label(fachtext!(
            sp,
            "Probe · x {} mm · y {} mm · {} °C · qx {} W/m² · qy {} W/m²",
            "Punto · x {} mm · y {} mm · {} °C · qx {} W/m² · qy {} W/m²",
            sp.num(500. * (x[i] + x[i + 1]), 2),
            sp.num(500. * (y[j] + y[j + 1]), 2),
            sp.num(feld.t[k], 3),
            sp.num(q(0), 3),
            sp.num(q(1), 3)
        ));
    } else {
        ui.label(sp.t(
            "Mit dem Zeiger Temperatur und Wärmestromdichte ablesen.",
            "Leggere temperatura e densità di flusso termico con il puntatore.",
        ));
    }
}

pub(super) fn legende(ui: &mut Ui, a: f64, b: f64, e: &str) {
    if !a.is_finite() || !b.is_finite() {
        return;
    }
    let w = ui.available_width().min(860.);
    let (r, _) = ui.allocate_exact_size(vec2(w, 36.), egui::Sense::hover());
    let p = ui.painter();
    for j in 0..96 {
        let at = |j: i32| r.left() + r.width() * j as f32 / 96.;
        let q = Rect::from_min_max(
            egui::pos2(at(j), r.top()),
            egui::pos2(at(j + 1) + 0.4, r.top() + 10.),
        );
        p.rect_filled(q, 0., farbe(a + (b - a) * j as f64 / 95., a, b));
    }
    let count = if b == a {
        0
    } else if w >= 505. {
        4
    } else {
        2
    };
    for j in 0..=count {
        let t = j as f64 / count.max(1) as f64;
        let align = if j == 0 {
            egui::Align2::LEFT_TOP
        } else if j == count {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };
        p.text(
            egui::pos2(r.left() + t as f32 * w, r.top() + 13.),
            align,
            format!("{} {e}", bp::model::Lang::De.num(a + t * (b - a), 2)),
            egui::FontId::proportional(13.),
            ui.visuals().text_color(),
        );
    }
}
fn raster(ui: &mut Ui, s: &Study, m: &Map, einheit: &str) {
    let sp = s.lang;
    if m.cols == 0 || m.rows == 0 || m.cols.checked_mul(m.rows) != Some(m.values.len()) {
        ui.label(sp.t("Raster nicht verfügbar", "Griglia non disponibile"));
        return;
    }
    let (min, mittel, max) = m.stats();
    let z = &s.case().model.zones[s.zone];
    let (lo, hi) = z.bounds();
    let size = hi - lo;
    if size.min_element() <= 0. {
        return;
    }
    let scale = ((ui.available_width() - 66.).max(60.) as f64 / size.x).min(300. / size.y);
    let extent = vec2((size.x * scale) as f32, (size.y * scale) as f32);
    let height = if einheit == "dB" {
        s.case().sound.receiver[2] * z.height
    } else {
        s.case().optics.workplane
    };
    ui.label(fachtext!(
        sp,
        "{} · {} × {} m · Ebene {} m · Mittel {} {einheit}",
        "{} · {} × {} m · Piano {} m · Media {} {einheit}",
        z.name,
        s.lang.num(size.x, 2),
        s.lang.num(size.y, 2),
        s.lang.num(height, 2),
        s.lang.num(mittel, 2)
    ));
    let (r, response) = ui.allocate_exact_size(extent, egui::Sense::click());
    let cell = vec2(extent.x / m.cols as f32, extent.y / m.rows as f32);
    let pos = |i: usize| {
        r.left_bottom()
            + vec2(
                (i % m.cols) as f32 * cell.x,
                -((i / m.cols + 1) as f32) * cell.y,
            )
    };
    let key = ui.make_persistent_id(("punkt", &z.id, einheit, m.cols, m.rows));
    let mut selected = ui
        .data(|d| d.get_temp::<usize>(key))
        .filter(|&j| m.values.get(j).is_some_and(Option::is_some));
    let mut pick = None;
    let mut mesh = egui::Mesh::default();
    for (i, v) in m.values.iter().enumerate() {
        if let Some(v) = v {
            let rect = Rect::from_min_size(pos(i), cell);
            mesh.add_colored_rect(rect, farbe(*v, min, max));
            if response.hover_pos().is_some_and(|p| rect.contains(p)) {
                pick = Some(i);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    let a = s.project.site.north.to_radians();
    let center = r.right_top() + vec2(34., 38.);
    let dir = vec2(a.sin() as f32, -a.cos() as f32);
    ui.painter().arrow(
        center - 12. * dir,
        24. * dir,
        egui::Stroke::new(1.8_f32, ui.visuals().text_color()),
    );
    ui.painter().text(
        center + 23. * dir,
        egui::Align2::CENTER_CENTER,
        if s.project.site.oriented { "N" } else { "?" },
        egui::FontId::proportional(13.),
        ui.visuals().text_color(),
    );
    if let Some(i) = pick.filter(|_| response.clicked()) {
        selected = Some(i);
        ui.data_mut(|d| d.insert_temp(key, i));
    }
    legende(ui, min, max, einheit);
    if let Some(i) = pick.or(selected) {
        let q = Rect::from_min_size(pos(i), cell).center();
        ui.painter()
            .circle_stroke(q, 4., egui::Stroke::new(1.6_f32, Color32::WHITE));
        let x = lo.x + size.x * ((i % m.cols) as f64 + 0.5) / m.cols as f64;
        let y = lo.y + size.y * ((i / m.cols) as f64 + 0.5) / m.rows as f64;
        ui.label(fachtext!(
            sp,
            "Punkt {} · Plan x {} m · y {} m · {} {einheit}",
            "Punto {} · Pianta x {} m · y {} m · {} {einheit}",
            i + 1,
            s.lang.num(x, 3),
            s.lang.num(-y, 3),
            s.lang.num(m.values[i].unwrap(), 2)
        ));
    } else {
        ui.small(sp.t(
            "Messpunkt anklicken · Koordinaten im Grundriss",
            "Fare clic su un punto · coordinate in pianta",
        ));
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
    let sp = d.studie.lang;
    let s = &d.studie;
    if v == 7 {
        if let Some(x) = extra {
            super::auswertung::details(ui, v, x, s.lang);
        }
        if let Some(r) = s.survey(s.selected) {
            if extra.is_none() || !d.pruefung.passend(&r.solver) {
                ui.colored_label(
                    crate::app::RED,
                    fachtext!(
                        sp,
                        "Archiviert · {}",
                        "Archiviato · {}",
                        d.pruefung.programm
                    ),
                );
                return;
            }
            for e in &r.issues {
                ui.label(e);
            }
            for a in &r.rows {
                ui.label(format!(
                    "{} · {} m · {}",
                    a.line.label(),
                    sp.num(a.line.metres, 3),
                    a.state(s.lang)
                ));
                if let Some(x) = a.reading() {
                    ui.label(fachtext!(
                        sp,
                        "{} °C · {} % · Δm {} kg · Rest {} kg · {} J",
                        "{} °C · {} % · Δm {} kg · residuo {} kg · {} J",
                        sp.num(x.t, 2),
                        sp.num(x.rh, 2),
                        sp.num(x.delta_kg, 4),
                        sp.num(x.balance_kg, 4),
                        sp.num(x.balance_j, 2)
                    ));
                }
            }
        } else {
            ui.label(sp.t(
                "Anschlussfeuchte neu berechnen.",
                "Ricalcolare l’umidità del nodo.",
            ));
        }
        return;
    }
    let Some(&m) = Method::ALL.get(v) else {
        if let Some(x) = extra {
            match v {
                13 => {
                    for w in std::iter::once(x).chain(x["weitere"].as_array().into_iter().flatten())
                    {
                        if let Ok(run) = serde_json::from_value::<bp::expertise::Run>(w.clone()) {
                            ui.strong(fachtext!(
                                sp,
                                "{} · {} h · {} Zellen · Maximum {} Masse-% · {}",
                                "{} · {} h · {} celle · massimo {} Masse-% · {}",
                                run.name,
                                run.hours,
                                run.cells,
                                s.lang.num(run.peak, 4),
                                run.when
                            ));
                            ui.label(fachtext!(
                                sp,
                                "Bilanzrest {} kg · {} J",
                                "Residuo del bilancio {} kg · {} J",
                                s.lang.num(run.mass_error_kg, 7),
                                s.lang.num(run.heat_error_j, 4)
                            ));
                            if let Some(q) = run.refinement {
                                ui.label(q.summary(s.lang));
                                ui.label(q.details(s.lang));
                            }
                        }
                    }
                }
                10 => super::schnitt::ausgabe(sp, ui, x),
                11 => {
                    let r = &x["ergebnis"];
                    ui.label(format!(
                        "{} m · ψ {} W/(mK) · L₂D {} W/(mK)",
                        x["linie"]["metres"], r["psi"], r["l2d"]
                    ));
                    ui.label(fachtext!(
                        sp,
                        "{} Zellen · Δψ {} W/(mK) · Rest {} · fRsi {}",
                        "{} celle · Δψ {} W/(mK) · residuo {} · fRsi {}",
                        r["cells"],
                        r["delta"],
                        r["imbalance"],
                        r["factor"]
                    ));
                    ui.label(
                        sp.t("Idealisierter Schnitt. Kennwert und Maßbezug vor der Zuordnung prüfen.","Sezione idealizzata. Verificare valore e dimensioni di riferimento prima dell’assegnazione."),
                    );
                }
                12 => {
                    if let Ok(licht) = serde_json::from_value::<bp::engine::light::Light>(x.clone())
                    {
                        raster(ui, s, &licht.total, "%");
                    }
                }
                6 => {
                    let id = ui.make_persistent_id("tiefe");
                    let mut tiefe = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                    if let (Ok(profil), Ok(monat)) = (
                        serde_json::from_value::<bp::klimahaus::static137::review::moisture::Section>(
                            x["profil"].clone(),
                        ),
                        serde_json::from_value::<bp::klimahaus::static137::review::moisture::Month>(
                            x["monat"].clone(),
                        ),
                    ) {
                        ui.label(fachtext!(
                            sp,
                            "Monat {} · Kondensat {} kg/m²",
                            "Mese {} · Condensa {} kg/m²",
                            monat.month,
                            s.lang.num(monat.condensed, 5)
                        ));
                        if !bauphysik_formulare::pressure(ui, s.lang, &profil, &monat, &mut tiefe) {
                            ui.colored_label(
                                crate::app::RED,
                                sp.t(
                                    "Knotenwerte unvollständig. Neu berechnen.",
                                    "Valori nodali incompleti. Ricalcolare.",
                                ),
                            );
                        }
                    } else {
                        ui.colored_label(
                            crate::app::RED,
                            sp.t(
                                "Profil unvollständig. Neu berechnen.",
                                "Profilo incompleto. Ricalcolare.",
                            ),
                        );
                    }
                    ui.data_mut(|d| d.insert_temp(id, tiefe));
                }
                8 => {
                    ui.label(fachtext!(
                        sp,
                        "Heizen {} kWh · Kühlen {} kWh",
                        "Riscaldamento {} kWh · Raffrescamento {} kWh",
                        x["heating_kwh"],
                        x["cooling_kwh"]
                    ));
                    for m in x["months"].as_array().into_iter().flatten() {
                        ui.label(fachtext!(
                            sp,
                            "{} · Außen {} °C · Wärme {} kWh · Kälte {} kWh",
                            "{} · Esterno {} °C · Calore {} kWh · Freddo {} kWh",
                            m["month"],
                            m["outdoor_c"],
                            m["heating_kwh"],
                            m["cooling_kwh"]
                        ));
                    }
                }
                9 => {
                    if let Ok(r) =
                        serde_json::from_value::<bp::klimahaus::static137::ResultSet>(x.clone())
                    {
                        let l = s.lang;
                        ui.small(l.t("Jahreswerte · Heizen Oktober bis April · Kühlen Mai bis September","Valori annui · riscaldamento da ottobre ad aprile · raffrescamento da maggio a settembre"));
                        if !r.annual_complete() {
                            ui.colored_label(crate::app::RED,l.t("Jahreswerte unvollständig · Eingaben und Zellfehler prüfen.","Risultati annuali incompleti · controllare i dati e gli errori nelle celle."));
                        }
                        ui.label(format!(
                            "{} · {} · {} · {}",
                            r.variant,
                            r.version,
                            l.t("Stand der Eingaben", "Impronta dei dati"),
                            &r.input_sha256.chars().take(12).collect::<String>()
                        ))
                        .on_hover_text(&r.input_sha256);
                        for key in ["heat", "cool", "primary", "co2"] {
                            if let Some(m) = bp::klimahaus::static137::metrics()
                                .iter()
                                .find(|m| m.id == key)
                            {
                                ui.strong(format!(
                                    "{} · {} {} · {}",
                                    m.label(l),
                                    r.num(key)
                                        .map(|w| l.num(w, 3))
                                        .unwrap_or_else(|| l.t("offen", "aperto").to_owned()),
                                    m.unit,
                                    m.addr()
                                ));
                            }
                        }
                    }
                    ui.label(format!(
                        "{} {} · {}",
                        x["evaluated"],
                        s.lang.t("berechnete Zellen", "celle calcolate"),
                        x["vorlage"].as_str().unwrap_or_default()
                    ))
                    .on_hover_text(format!(
                        "SHA-256 · {}",
                        x["vorlage_sha256"].as_str().unwrap_or_default()
                    ));
                    if let Some(offen) = x["aussen_offen"].as_array().filter(|v| !v.is_empty()) {
                        ui.collapsing(
                            fachtext!(
                                sp,
                                "{} offene Oberflächenwerte · unter Eingabezellen prüfen",
                                "{} valori superficiali mancanti · verificare le celle di ingresso",
                                offen.len()
                            ),
                            |ui| {
                                for n in offen {
                                    if let Some(cell) = n.as_str() {
                                        let (left, right) =
                                            cell.rsplit_once(" · ").unwrap_or((cell, ""));
                                        let text = if let Some((id, k)) = left.rsplit_once(" · ") {
                                            let label = match k {
                                                "Absorption" => sp.t("Absorption", "Assorbimento"),
                                                "Emissionsgrad" => {
                                                    sp.t("Emissionsgrad", "Emissività")
                                                }
                                                "Winter" => sp.t("Winter", "Inverno"),
                                                "Sommer" => sp.t("Sommer", "Estate"),
                                                "Himmelsanteil" => sp.t(
                                                    "Himmelsanteil",
                                                    "Frazione di cielo visibile",
                                                ),
                                                _ => k,
                                            };
                                            format!("{id} · {label} · {right}")
                                        } else {
                                            cell.to_owned()
                                        };
                                        ui.colored_label(crate::app::RED, text);
                                    }
                                }
                            },
                        );
                    }
                    if let Some(w) = x.pointer("/review/water").filter(|w| !w.is_null()) {
                        if let (Some(raw), Some(shown)) =
                            (w["improvement_pct"].as_f64(), w["displayed_pct"].as_f64())
                        {
                            ui.label(fachtext!(
                                sp,
                                "Wasser · vor Rundung {} % · B83 {} %",
                                "Acqua · prima dell’arrotondamento {} % · B83 {} %",
                                sp.num(raw, 4),
                                sp.num(shown, 2)
                            ));
                            if w["confirmed"] != true {
                                ui.label(sp.t("Wasserangaben unbestätigt. Der Zellwert G83 allein ist keine Freigabe.","Dati idrici non confermati. Il valore della cella G83 da solo non costituisce un’approvazione."));
                            }
                        }
                    }
                    if let Some(errors) = x["errors"].as_object() {
                        for (k, msg) in errors {
                            let name = bp::klimahaus::static137::metrics()
                                .iter()
                                .find(|m| m.id == k.as_str())
                                .map(|m| format!("{} · {}", m.label(s.lang), m.addr()))
                                .unwrap_or_else(|| k.clone());
                            ui.colored_label(
                                crate::app::RED,
                                format!("{name} · {}", msg.as_str().unwrap_or("—")),
                            );
                        }
                    }
                    ui.collapsing(
                        sp.t(
                            "Kennwerte und Zellbezug",
                            "Indicatori e riferimenti alle celle",
                        ),
                        |ui| {
                            for m in bp::klimahaus::static137::metrics() {
                                let wert = &x["values"][m.id];
                                let text = match wert {
                                    serde_json::Value::Null => s.lang.t("offen", "aperto").into(),
                                    serde_json::Value::Number(n) => {
                                        n.as_f64().map(|w| s.lang.num(w, 4)).unwrap_or_default()
                                    }
                                    serde_json::Value::String(s) => {
                                        super::auswertung::blatttext(sp, s).to_owned()
                                    }
                                    serde_json::Value::Bool(b) => if *b {
                                        sp.t("Ja", "Sì")
                                    } else {
                                        sp.t("Nein", "No")
                                    }
                                    .into(),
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
                        },
                    );
                }
                _ => {
                    ui.label(fachtext!(
                        sp,
                        "{} Zellen gerechnet · Version {}",
                        "{} celle calcolate · Versione {}",
                        x["evaluated"],
                        x["version"]
                    ));
                }
            }
            for e in x["issues"].as_array().into_iter().flatten() {
                let e = e
                    .as_str()
                    .unwrap_or(sp.t("Eingaben prüfen", "Verificare i dati"));
                ui.label(if v == 9 {
                    bp::klimahaus::static137::issue(s.lang, e)
                } else {
                    e.to_string()
                });
            }
            super::auswertung::details(ui, v, x, s.lang);
        } else {
            ui.label(sp.t(
                "Noch kein aktuelles Ergebnis.",
                "Nessun risultato aggiornato.",
            ));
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
                fachtext!(
                    sp,
                    "Historisch · {quelle} · {ausgabe} · {}",
                    "Storico · {quelle} · {ausgabe} · {}",
                    r.version
                ),
                |ui| {
                    super::auswertung::alt(ui, d, r);
                },
            );
        });
    }
    let Some(r) = s.active(m, s.selected, s.zone) else {
        ui.label(sp.t(
            "Neu berechnen · kein aktuelles Ergebnis für diese Eingaben.",
            "Ricalcolare. Non ci sono risultati aggiornati per questi dati.",
        ));
        for r in s
            .records
            .iter()
            .filter(|r| r.case == s.selected && r.result.method() == m)
        {
            ui.push_id(&r.id, |ui| {
                ui.collapsing(
                    fachtext!(
                        sp,
                        "Archiv · {} · {:.12}",
                        "Archivio · {} · {:.12}",
                        r.version,
                        r.stamp
                    ),
                    |ui| super::auswertung::alt(ui, d, r),
                )
            });
        }
        return;
    };
    ui.small(fachtext!(
        sp,
        "{} · {} ms · Eingabestand",
        "{} · {} ms · Dati di ingresso",
        r.version,
        r.elapsed_ms
    ))
    .on_hover_text(&r.stamp);
    match &r.result {
        Output::Heat(h) => {
            ui.heading(fachtext!(
                sp,
                "Leitwert {} W/K · {} m² Hülle",
                "Conduttanza {} W/K · {} m² di involucro",
                s.lang.num(h.h, 4),
                s.lang.num(h.envelope, 3)
            ));
            ui.label(fachtext!(
                sp,
                "U {} W/(m²K) · opak {} m² · Öffnungen {} m²",
                "U {} W/(m²K) · opaco {} m² · aperture {} m²",
                s.lang.num(h.u, 4),
                s.lang.num(h.opaque, 4),
                s.lang.num(h.openings, 4)
            ));
            ui.label(fachtext!(
                sp,
                "Referenzaufbau · R {} m²K/W · sd {} m · q {} W/m²",
                "Stratigrafia di riferimento · R {} m²K/W · sd {} m · q {} W/m²",
                s.lang.num(h.resistance, 4),
                s.lang.num(h.sd, 3),
                s.lang.num(h.flux, 3)
            ));
            for (i, t) in h.interfaces.iter().enumerate() {
                ui.label(fachtext!(
                    sp,
                    "Grenzfläche {} · {} °C",
                    "Interfaccia {} · {} °C",
                    i + 1,
                    s.lang.num(*t, 3)
                ));
            }
            ui.separator();
            let labels = s.case().model.deck_labels();
            if s.case().parts.is_empty() {
                ui.label(sp.t("Einzelbeiträge aus den Vorgaben der Variante · keine Bauteilzuordnungen","Contributi dalle impostazioni della variante · nessuna assegnazione ai componenti"));
            }
            let anteil = h.h - h.components.iter().map(|q| q.h).sum::<f64>();
            let anteil = if anteil.abs() < 0.00005 { 0. } else { anteil };
            ui.label(fachtext!(
                sp,
                "Anschlüsse und Zuschläge {} W/K",
                "Nodi e maggiorazioni {} W/K",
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
                            for titel in [
                                sp.t("Bauteil", "Componente"),
                                sp.t("Fläche [m²]", "Area [m²]"),
                                "U [W/(m²K)]",
                                "H [W/K]",
                            ] {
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
            ui.heading(format!(
                "ψ {} W/(mK) · fRsi {}",
                s.lang.num(b.psi, 5),
                s.lang.num(b.factor, 4)
            ));
            if let Some(x) = b.chi {
                ui.label(format!("χ {} W/K", s.lang.num(x, 6)));
            }
            ui.label(fachtext!(
                sp,
                "Oberfläche min. {} °C · {} Schritte · Rest {}",
                "Superficie min. {} °C · {} passi · residuo {}",
                sp.num(b.field.surface_min, 2),
                b.field.steps,
                format!("{:.3e}", b.field.residual).replace('.', ",")
            ));
            if let Some(c) = &b.change {
                ui.label(fachtext!(
                    sp,
                    "Netzvergleich mit {} Zellen · Δψ {} W/(mK) · ΔTmin {} K",
                    "Confronto delle mesh con {} celle · Δψ {} W/(mK) · ΔTmin {} K",
                    c.cells,
                    sp.num(c.delta_psi, 6),
                    sp.num(c.delta_min, 3)
                ));
            }
            feld(sp, ui, &b.field, &s.case().fabric, schnitt);
        }
        Output::Energy(e) => {
            ui.heading(fachtext!(
                sp,
                "Heizen {} kWh · Kühlen {} kWh",
                "Riscaldamento {} kWh · Raffrescamento {} kWh",
                s.lang.num(e.heat, 2),
                s.lang.num(e.cool, 2)
            ));
            ui.label(fachtext!(
                sp,
                "Spitzen {} / {} kW · Rest {} Wh · keine Endenergie",
                "Picchi {} / {} kW · residuo {} Wh · esclusa energia finale",
                s.lang.num(e.peak_heat, 3),
                s.lang.num(e.peak_cool, 3),
                format!("{:.3e}", e.imbalance_wh).replace('.', ",")
            ));
            let solar = |n: f64| {
                if e.solar_available {
                    format!("{} kWh", s.lang.num(n, 3))
                } else {
                    sp.t("offen", "da verificare").into()
                }
            };
            if let Some(reihe) = e
                .zones
                .get(s.zone)
                .filter(|v| e.hours > 0 && v.len() == e.hours)
            {
                *zeit = (*zeit).min(e.hours - 1);
                ui.add(
                    egui::Slider::new(zeit, 0..=e.hours - 1)
                        .text(sp.t("Stunde ab Beginn", "Ora dall’inizio")),
                );
                let h = &reihe[*zeit];
                if let Some(w) = s.project.weather.hours.get(*zeit) {
                    ui.label(fachtext!(sp,"Stundenende {} UTC · Heizen {} kWh · Kühlen {} kWh · Solar {}","Fine ora {} UTC · Riscaldamento {} kWh · Raffrescamento {} kWh · Solare {}",
                        w.time.format("%d.%m.%Y %H:%M"),
                        s.lang.num(h.heat, 3),
                        s.lang.num(h.cool, 3),
                        solar(h.solar)
                    ));
                }
                ui.label(fachtext!(sp,"Mittlere Oberflächentemperatur {} °C · Raumluftkondensat ist kein Oberflächennachweis","Temperatura superficiale media {} °C · la condensa in aria non verifica la superficie",s.lang.num(h.surface,2)));
                ui.label(fachtext!(
                    sp,
                    "{} · Luft {} °C · operativ {} °C · {} % · CO₂ {:.0} ppm · Kondensat {} g",
                    "{} · Aria {} °C · operante {} °C · {} % · CO₂ {:.0} ppm · condensa {} g",
                    s.case().model.zones[s.zone].name,
                    s.lang.num(h.air, 2),
                    s.lang.num(h.operative, 2),
                    s.lang.num(h.rh, 1),
                    h.co2,
                    s.lang.num(h.condensate_g, 2)
                ));
            }
            ui.label(fachtext!(sp,"Freier Betrieb {} Raumstunden · Über Kühlsoll während Nutzung {} Raumstunden","Funzionamento libero {} ore per locale · sopra la temperatura di raffrescamento durante l’uso {} ore per locale",
                e.free_zone_hours, e.summer_hours
            ));
            ui.collapsing(sp.t("Monatswerte des Raums","Valori mensili del locale"),|ui|{
                let mut start=0;
                for m in &e.monthly{
                    let ende=start+m.hours as usize;
                    if let Some(werte)=e.zones.get(s.zone).and_then(|v|v.get(start..ende)){
                        ui.label(fachtext!(sp,"{:02}/{} · Wärme {} kWh · Kälte {} kWh · Solar {} · CO₂ maximal {:.0} ppm","{:02}/{} · Calore {} kWh · Freddo {} kWh · Solare {} · CO₂ massimo {:.0} ppm",m.month,m.year,s.lang.num(werte.iter().map(|h|h.heat).sum(),3),s.lang.num(werte.iter().map(|h|h.cool).sum(),3),solar(werte.iter().map(|h|h.solar).sum()),werte.iter().map(|h|h.co2).fold(0.,f64::max)));
                    }
                    start=ende;
                }
            });
            ui.strong(sp.t("Gesamtgebäude", "Intero edificio"));
            for m in &e.monthly {
                ui.label(format!(
                    "{:02}/{} · {} h · Heizen {} kWh · Kühlen {} kWh · Solar {}",
                    m.month,
                    m.year,
                    m.hours,
                    s.lang.num(m.heat, 2),
                    s.lang.num(m.cool, 2),
                    solar(m.solar)
                ));
            }
        }
        Output::Light(l) => {
            ui.heading(sp.t(
                "Beleuchtungsstärke auf der Nutzebene [lx]",
                "Illuminamento sul piano di lavoro [lx]",
            ));
            ui.label(fachtext!(
                sp,
                "Sonnenhöhe {}° · {} Messpunkte · {} Strahlen · {} Reflexionen",
                "Altezza solare {}° · {} punti di misura · {} raggi · {} riflessioni",
                s.lang.num(l.altitude, 2),
                l.points,
                l.rays,
                l.bounces
            ));
            if let Some(area) = l.direct_area_m2 {
                ui.label(fachtext!(
                    sp,
                    "Direkt beleuchtet · Rasterabschätzung {} m²",
                    "Illuminazione diretta · stima su griglia {} m²",
                    s.lang.num(area, 3)
                ));
            }
            raster(ui, s, &l.total, "lx");
            if let Some(e) = &l.electric {
                ui.label(fachtext!(
                    sp,
                    "Mit Kunstlicht {} lx im Mittel · {} W · {} %",
                    "Con luce artificiale {} lx medi · {} W · {} %",
                    s.lang.num(e.mean_lux, 1),
                    s.lang.num(e.power_w, 1),
                    s.lang.num(e.dim * 100., 1)
                ));
                ui.collapsing(sp.t("Leuchten", "Apparecchi"), |ui| {
                    raster(ui, s, &e.artificial, "lx")
                });
                ui.collapsing(
                    sp.t("Tages- und Kunstlicht", "Luce naturale e artificiale"),
                    |ui| raster(ui, s, &e.combined, "lx"),
                );
            }
            for (name, m) in [
                (sp.t("Direkt", "Diretta"), &l.direct),
                (sp.t("Diffus", "Diffusa"), &l.diffuse),
                (sp.t("Reflektiert", "Riflessa"), &l.reflected),
            ] {
                ui.collapsing(name, |ui| raster(ui, s, m, "lx"));
            }
        }
        Output::Sound(a) => {
            ui.heading(sp.t(
                "Nachhall und Übertragungswege",
                "Riverberazione e percorsi di trasmissione",
            ));
            let wert =
                |x: Option<f64>| x.map_or(s.lang.t("offen", "aperto").into(), |v| s.lang.num(v, 2));
            let raum = |idx: Option<usize>| {
                idx.and_then(|i| s.case().model.zones.get(i)).map_or_else(
                    || sp.t("offen", "da verificare").to_owned(),
                    |z| z.name.clone(),
                )
            };
            ui.label(fachtext!(sp,"Luftschall mit Flanken aus {} · Trittschall von {} · jeweils größte Kontaktfläche","Rumore aereo con fiancheggiamento da {} · calpestio da {} · superficie di contatto maggiore",
                raum(a.adjacent),
                raum(a.above)
            ));
            ui.collapsing(
                sp.t(
                    "Direktschall und erste Reflexionen bei 500 Hz",
                    "Suono diretto e prime riflessioni a 500 Hz",
                ),
                |ui| {
                    let pos = |x: [f64; 3]| format!("({})", x.map(|v| sp.num(v, 3)).join(" / "));
                    ui.label(fachtext!(
                        sp,
                        "Quelle {} m · Empfänger {} m · {} m³",
                        "Sorgente {} m · Ricevitore {} m · {} m³",
                        pos(a.source),
                        pos(a.receiver),
                        sp.num(a.volume, 2)
                    ));
                    for p in &a.paths {
                        let ort = p.via.map_or_else(
                            || sp.t("Direkt", "Diretta").to_owned(),
                            |[x, y, z]| {
                                fachtext!(
                                    sp,
                                    "Über ({} / {} / {}) m",
                                    "Via ({} / {} / {}) m",
                                    sp.num(x, 3),
                                    sp.num(y, 3),
                                    sp.num(z, 3)
                                )
                            },
                        );
                        ui.label(format!(
                            "{ort} · {} m · {} ms · {} dB",
                            sp.num(p.length, 3),
                            sp.num(p.arrival_ms, 2),
                            sp.num(p.strength_db, 2)
                        ));
                    }
                },
            );
            ui.collapsing(
                sp.t("Absorption und Abklingen", "Assorbimento e decadimento"),
                |ui| {
                    for b in &a.bands {
                        ui.collapsing(
                            fachtext!(
                                sp,
                                "{} Hz · {} m² · diffus {} s · Raum {} dB",
                                "{} Hz · {} m² · diffuso {} s · locale {} dB",
                                b.hz,
                                sp.num(b.area, 2),
                                sp.num(b.diffuse_s, 3),
                                wert(b.room_db)
                            ),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt(b.hz)
                                    .max_height(172.)
                                    .show_rows(ui, 22., b.decay.len(), |ui, range| {
                                        for n in range {
                                            ui.label(format!(
                                                "{} s · {} dB",
                                                sp.num(n as f64 * 0.01, 3),
                                                sp.num(b.decay[n], 3)
                                            ));
                                        }
                                    });
                            },
                        );
                    }
                },
            );
            egui::ScrollArea::horizontal()
                .id_salt("oktaven-bp")
                .show(ui, |ui| {
                    egui::Grid::new("frequenzwerte")
                        .min_col_width(94.)
                        .striped(true)
                        .spacing([14., 5.])
                        .show(ui, |ui| {
                            for label in [
                                "Hz",
                                "T [s]",
                                sp.t("Luft [dB]", "Aereo [dB]"),
                                sp.t("Tritt [dB]", "Calpestio [dB]"),
                                sp.t("Anlage [dB]", "Impianto [dB]"),
                                sp.t("Außen [dB]", "Esterno [dB]"),
                            ] {
                                if label == "Hz" {
                                    ui.strong(label);
                                } else {
                                    ui.allocate_ui_with_layout(
                                        vec2(86., 18.),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.set_min_width(86.);
                                            ui.strong(label);
                                        },
                                    );
                                }
                            }
                            ui.end_row();
                            for b in &a.bands {
                                ui.label(b.hz.to_string());
                                for x in [b.rt, b.air, b.impact, b.plant, b.outdoor] {
                                    ui.allocate_ui_with_layout(
                                        vec2(86., 18.),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.set_min_width(86.);
                                            ui.label(wert(x));
                                        },
                                    );
                                }
                                ui.end_row();
                            }
                        });
                });
            ui.collapsing(sp.t("Oktavbeiträge und Flanken","Contributi per ottava e percorsi laterali"),|ui|{
                for band in &a.bands{
                    ui.label(fachtext!(sp,"{} Hz · Fassade {} dB · Glas {} dB · Anlage Luft {} dB · Körperschall {} dB","{} Hz · Facciata {} dB · Vetro {} dB · Impianto per via aerea {} dB · strutturale {} dB",band.hz,wert(band.composite),wert(band.glass),wert(band.plant_air),wert(band.plant_solid)));
                    if let Some(p)=band.path_share{ui.label(fachtext!(sp,"Direkt {} · Flanken {} / {} / {} / {}","Diretto {} · Laterali {} / {} / {} / {}",sp.num(p[0],2),sp.num(p[1],2),sp.num(p[2],2),sp.num(p[3],2),sp.num(p[4],2)));}
                }
            });
            let labels = s.case().model.deck_labels();
            ui.collapsing(sp.t("Luftschall nach Sender und Übertragungsweg","Rumore aereo per sorgente e percorso di trasmissione"),|ui|{
                ui.label(sp.t("Energetische Summe für denselben Senderpegel. Enthält nur die erfassten Wege. Die pauschale Flankenabschätzung wird hier nicht addiert.","Somma energetica a parità di livello della sorgente. Include solo i percorsi inseriti. Esclude la stima forfettaria del contributo laterale."));
                for (j,pair) in a.pairs.iter().enumerate() {
                    let name = pair.sender.as_ref().and_then(|id| s.case().model.zones.iter().find(|z| &z.id == id)).map_or(sp.t("Außen","Esterno"), |z| z.name.as_str());
                    ui.push_id(j,|ui|{
                        ui.collapsing(fachtext!(sp,"{name} · {} indirekte Wege","{name} · {} percorsi indiretti",pair.indirect.len()),|ui|{
                            for (i,hz) in bp::model::BANDS.iter().enumerate() {
                                ui.strong(fachtext!(sp,"{hz} Hz · D direkt {} dB · D zusammen {} dB","{hz} Hz · D diretto {} dB · D complessivo {} dB",wert(pair.direct_db[i]),wert(pair.combined_db[i])));
                                for q in &pair.indirect {
                                    ui.label(format!("{} · D {} dB · {}",q.route,wert(q.difference_db[i]),q.source));
                                }
                            }
                        });
                    });
                }
            });
            ui.label(sp.t(
                "Direkter Luftschall je Trennelement · ohne Flankenzuschlag",
                "Rumore aereo diretto per divisorio · senza contributo laterale",
            ));
            for (idx, q) in a.contacts.iter().enumerate() {
                let name = q
                    .sender
                    .as_ref()
                    .and_then(|id| s.case().model.zones.iter().find(|z| &z.id == id))
                    .map_or(sp.t("Außen", "Esterno"), |z| z.name.as_str());
                ui.push_id(idx, |ui| {
                    ui.collapsing(
                        format!(
                            "{} · {} · {} m² · {}",
                            labels.get(&q.key).unwrap_or(&q.key),
                            name,
                            sp.num(q.area, 3),
                            if q.r_db.is_some() {
                                q.source
                                    .split_once(" / ")
                                    .map_or(q.source.as_str(), |(de, it)| {
                                        if s.lang == bp::model::Lang::It {
                                            it
                                        } else {
                                            de
                                        }
                                    })
                            } else {
                                sp.t("Daten offen", "Dati mancanti")
                            }
                        ),
                        |ui| {
                            if let (Some(r), Some(delta)) = (q.r_db, q.difference_db) {
                                for (i, hz) in bp::model::BANDS.iter().enumerate() {
                                    ui.label(format!(
                                        "{hz} Hz · R {} dB · D {} dB",
                                        sp.num(r[i], 2),
                                        sp.num(delta[i], 2)
                                    ));
                                }
                            } else {
                                ui.label(sp.t(
                                    "Schalldämmmaß und Quelle am Bauteil ergänzen.",
                                    "Completare potere fonoisolante e fonte nel componente.",
                                ));
                            }
                        },
                    );
                });
            }
            raster(ui, s, &a.map, "dB");
        }
        Output::Hygro(h) => {
            let f = &h.result;
            ui.small(fachtext!(
                sp,
                "Solver {:.12} · Wetter {:.12}",
                "Solutore {:.12} · Meteo {:.12}",
                h.solver,
                h.weather_hash
            ))
            .on_hover_text(fachtext!(
                sp,
                "SHA-256\nSolver {}\nWetter {}",
                "SHA-256\nSolutore {}\nMeteo {}",
                h.solver,
                h.weather_hash
            ));
            if !d.pruefung.passend(&h.solver) {
                ui.colored_label(
                    crate::app::RED,
                    fachtext!(
                        sp,
                        "Archiviertes Feld · Solver fehlt, weicht ab oder wird geprüft. {}",
                        "Campo archiviato · solutore assente, diverso o in verifica. {}",
                        d.pruefung.programm
                    ),
                );
            }
            ui.label(fachtext!(
                sp,
                "{} Schritte · Wasserrest {} kg · Wärmerest {} J",
                "{} passi · residuo idrico {} kg · residuo termico {} J",
                f.accepted_steps,
                format!("{:.3e}", f.water_balance_kg).replace('.', ","),
                format!("{:.3e}", f.heat_balance_j).replace('.', ",")
            ));
            if !f.frames.is_empty() {
                *zeit = (*zeit).min(f.frames.len() - 1);
                ui.add(
                    egui::Slider::new(zeit, 0..=f.frames.len() - 1).text(sp.t("Ausgabe", "Uscita")),
                );
                let a = &f.frames[*zeit];
                ui.label(fachtext!(
                    sp,
                    "{} · Wasser {} kg",
                    "{} · Acqua {} kg",
                    a.time,
                    s.lang.num(a.water_kg, 4)
                ));
                feuchtefeld(sp, ui, f, a, schnitt);
                if !a.fields.is_empty() {
                    *schnitt = (*schnitt).min(a.fields.len() - 1);
                    ui.add(
                        egui::Slider::new(schnitt, 0..=a.fields.len() - 1)
                            .text(sp.t("Zelle", "Cella")),
                    );
                    if let Some(p) = &a.fields[*schnitt] {
                        ui.label(format!(
                            "{} °C · {} % · {} kg/m³",
                            s.lang.num(p.t, 2),
                            s.lang.num(p.rh, 2),
                            s.lang.num(p.water, 3)
                        ));
                    }
                }
            }
        }
    }
}

fn feuchtefeld(
    sp: bp::model::Lang,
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
            .add(egui::Slider::new(&mut ebene, 0..=nz - 1).text(sp.t("z-Ebene", "Piano z")))
            .changed()
    {
        *probe = ebene * nx * ny + *probe % (nx * ny);
    }
    let unit = ui.make_persistent_id("feuchtefeld");
    let mut art = ui.data(|d| d.get_temp::<usize>(unit).unwrap_or(0));
    ui.horizontal_wrapped(|ui| {
        for (i, n) in [
            sp.t("Temperatur [°C]", "Temperatura [°C]"),
            sp.t("Relative Feuchte [%]", "Umidità relativa [%]"),
            sp.t("Wasser [kg/m³]", "Acqua [kg/m³]"),
        ]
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
        ui.label(sp.t(
            "Keine Materialzellen auf dieser Ebene.",
            "Nessuna cella di materiale su questo piano.",
        ));
        return;
    }
    ui.label(fachtext!(
        sp,
        "{nx} × {ny} × {nz} Zellen · Messpunkt anklicken",
        "{nx} × {ny} × {nz} celle · fare clic su un punto"
    ));
    let axis = |k: usize, j: usize| f.project["axes"][k][j].as_f64().unwrap_or_default();
    let dx = axis(0, nx) - axis(0, 0);
    let dy = axis(1, ny) - axis(1, 0);
    if dx <= 0. || dy <= 0. {
        return;
    }
    let scale = (ui.available_width() as f64 / dx)
        .min(((ui.clip_rect().height() - 347.).clamp(128., 390.) as f64) / dy);
    ui.label(fachtext!(
        sp,
        "Außen links · Innen rechts · Schnitt z {} mm · x × y {} × {} mm",
        "Esterno a sinistra · interno a destra · sezione z {} mm · x × y {} × {} mm",
        bp::model::Lang::De.num(500. * (axis(2, ebene) + axis(2, ebene + 1)), 1),
        bp::model::Lang::De.num(dx * 1000., 1),
        bp::model::Lang::De.num(dy * 1000., 1)
    ));
    legende(ui, min, max, ["°C", "%", "kg/m³"][art]);
    let (rect, response) = ui.allocate_exact_size(
        vec2((dx * scale) as f32, (dy * scale) as f32),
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
    ui.label(fachtext!(
        sp,
        "Zellmitte [mm] · x {} · y {} · z {}",
        "Centro della cella [mm] · x {} · y {} · z {}",
        sp.num(500. * (axis(0, i) + axis(0, i + 1)), 2),
        sp.num(500. * (axis(1, j) + axis(1, j + 1)), 2),
        sp.num(500. * (axis(2, ebene) + axis(2, ebene + 1)), 2)
    ));
}
