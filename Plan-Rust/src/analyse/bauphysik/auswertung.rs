//! Fachlich beschriftete Ergebnisse für die Oberfläche, A/B, PDF und Tabellen.
use super::{
    dateien,
    daten::{Daten, Zusatz},
    ergebnis,
    fenster::{sichtkennung, NAMEN},
};
use bp::{
    klimahaus::static137 as kh,
    model::Lang,
    study::{Method, Output, Record},
};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
type R<T> = Result<T, String>;
pub(super) fn eintragen(d: &mut Daten, r: Record) -> bool {
    let m = r.result.method();
    let alt = d
        .studie
        .records
        .iter()
        .find(|q| {
            q.case == r.case && q.zone == r.zone && q.result.method() == m && q.stamp != r.stamp
        })
        .cloned();
    if !d.studie.insert(r) {
        return false;
    }
    if let Some(q) = alt {
        d.historisch.push((d.stand.herkunft(q.case), q));
    }
    true
}
pub(super) fn anschluss(q: &bp::engine::joint_hygro::Survey, l: Lang) -> Value {
    json!({"solver":q.solver,"weather":q.weather,"issues":q.issues,"rows":q.rows.iter().map(|r|json!({
        "key":bp::store::fingerprint(&r.line),"label":r.line.label(),"metres":r.line.metres,
        "state":r.state(l),"reading":r.reading()})).collect::<Vec<_>>()})
}
pub(super) fn aktuell(d: &Daten, i: usize, v: usize) -> Option<&Zusatz> {
    if v < 6 || !d.konflikte.is_empty() {
        return None;
    }
    let stamp = sichtkennung(d, v, i, d.studie.zone);
    if stamp.is_empty() {
        return None;
    }
    d.zusatz.iter().rev().find(|q| {
        q.passt(d, i, v)
            && q.kennung == stamp
            && match v {
                7 | 13 => q.werte[if v == 7 { "solver" } else { "worker" }]
                    .as_str()
                    .is_some_and(|s| d.pruefung.passend(s)),
                _ => true,
            }
    })
}
pub(super) fn archiv(ui: &mut Ui, d: &Daten, i: usize, v: usize) {
    let teil = aktuell(d, i, v);
    let s = &d.studie;
    let c = &s.project.cases[i];
    let ort = match v {
        3 | 4 | 12 => format!(
            "Raum {} · Nordrichtung {}°",
            c.model.zones[s.zone].name,
            s.lang.num(s.project.site.north, 1)
        ),
        2 => format!("Gebäude und Raum {}", c.model.zones[s.zone].name),
        1 | 5 | 6 | 13 => format!(
            "Bauteil · {}",
            c.section.as_deref().unwrap_or("Referenzaufbau")
        ),
        7 | 11 => "Modellanschlüsse".to_owned(),
        10 => "FEM-Schnitt".to_owned(),
        _ => format!("Gebäude · {}", s.project.name),
    };
    ui.strong(format!("{} · {}", c.name, ort));
    if v < 6 {
        return;
    }
    for (n, q) in d
        .zusatz
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, q)| q.i == i && q.v == v)
    {
        if teil.is_some_and(|k| std::ptr::eq(k, q)) {
            ui.small(format!(
                "Eingabe {} · {} · {} · {:.12}",
                q.eingabe, q.quelle.0, q.quelle.1, q.kennung
            ))
            .on_hover_text(&q.kennung);
            continue;
        }
        ui.push_id(n, |ui| {
            ui.collapsing(
                format!(
                    "Archiv · {} · {} · {} · {:.12}",
                    q.objekt, q.quelle.0, q.quelle.1, q.kennung
                ),
                |ui| {
                    ui.label(
                        "Außerhalb des aktuellen Vergleichs · Eingaben und Datenquellen prüfen.",
                    );
                    ui.monospace(&q.kennung);
                    tabelle(ui, &werte(v, &q.werte, s.lang), s.lang);
                },
            );
        });
    }
}
#[derive(Default)]
pub(super) struct Liste(Vec<(String, String, Option<f64>)>, BTreeMap<usize, String>);
impl Liste {
    fn wert(&mut self, n: impl Into<String>, u: &str, a: impl Into<Option<f64>>) {
        self.0
            .push((n.into(), u.into(), a.into().filter(|x| x.is_finite())));
    }
    fn gruppe(&mut self, v: &Value, p: &str, felder: &[(&str, &str, &str)]) {
        for (k, name, unit) in felder {
            self.wert(
                format!("{p}{name}"),
                unit,
                v.pointer(k).and_then(Value::as_f64),
            );
        }
    }
}
fn werte(v: usize, x: &Value, l: Lang) -> Liste {
    let mut r = Liste::default();
    if v == 13 && x["weitere"].as_array().is_some_and(|q| !q.is_empty()) {
        for q in std::iter::once(x).chain(x["weitere"].as_array().into_iter().flatten()) {
            let mut einzel = q.clone();
            if let Some(m) = einzel.as_object_mut() {
                m.remove("weitere");
            }
            let name = q["name"].as_str().unwrap_or("Szenario");
            for (n, u, w) in werte(13, &einzel, l).0 {
                r.wert(format!("{name} · {n}"), &u, w);
            }
        }
        return r;
    }
    let items = |x: &Value| x.as_array().cloned().unwrap_or_default();
    match v {
        6 => {
            r.gruppe(
                x,
                "",
                &[
                    ("/monat/condensed", "Kondensat", "kg/m²"),
                    ("/monat/month", "Monat", ""),
                ],
            );
            for (j, p) in items(&x["profil"]["nodes"]).iter().enumerate() {
                let n = format!("Grenze {} · ", j + 1);
                r.gruppe(p, &n, &[("/mm", "Lage", "mm"), ("/sd", "sd", "m")]);
                r.wert(
                    format!("{n}Temperatur"),
                    "°C",
                    x["monat"]["temperature"][j].as_f64(),
                );
                r.wert(
                    format!("{n}Dampfdruck"),
                    "Pa",
                    x["monat"]["pressure"][j].as_f64(),
                );
            }
        }
        7 => {
            for q in items(&x["rows"]) {
                let ort = format!(
                    "{} · {:.10} · ",
                    q["label"].as_str().unwrap_or("Anschluss"),
                    q["key"].as_str().unwrap_or("")
                );
                r.gruppe(
                    &q,
                    &ort,
                    &[
                        ("/metres", "Länge", "m"),
                        ("/reading/t", "Temperatur", "°C"),
                        ("/reading/rh", "Feuchte", "%"),
                        ("/reading/peak_hour", "Zeitpunkt", "h"),
                        ("/reading/delta_kg", "Wasseränderung", "kg"),
                        ("/reading/balance_kg", "Wasserrest", "kg"),
                        ("/reading/balance_j", "Wärmerest", "J"),
                    ],
                );
            }
        }
        8 => {
            r.gruppe(
                x,
                "",
                &[
                    ("/heating_kwh", "Heizen", "kWh"),
                    ("/cooling_kwh", "Kühlen", "kWh"),
                    ("/plant/nonrenewable_kwh", "Nicht erneuerbar", "kWh"),
                    ("/plant/renewable_kwh", "Erneuerbar", "kWh"),
                    ("/plant/co2_kg", "CO₂", "kg"),
                    ("/plant/cost_eur", "Kosten", "EUR"),
                ],
            );
            for m in items(&x["months"]) {
                r.gruppe(
                    &m,
                    &format!(
                        "{} · {:02} · ",
                        x["year"],
                        m["month"].as_u64().unwrap_or_default()
                    ),
                    &[
                        ("/hours", "Dauer", "h"),
                        ("/outdoor_c", "Außen", "°C"),
                        ("/solar_kwh", "Solar", "kWh"),
                        ("/internal_kwh", "Innen", "kWh"),
                        ("/heating_loss_kwh", "Heizverluste", "kWh"),
                        ("/cooling_loss_kwh", "Kühlverluste", "kWh"),
                        ("/heating_kwh", "Heizen", "kWh"),
                        ("/cooling_kwh", "Kühlen", "kWh"),
                        ("/services/electric_kwh", "Strom", "kWh"),
                        ("/services/grid_kwh", "Netz", "kWh"),
                        ("/services/pv_used_kwh", "PV genutzt", "kWh"),
                        ("/services/co2_kg", "CO₂", "kg"),
                    ],
                );
            }
        }
        9 => {
            if let Ok(result) = serde_json::from_value::<kh::ResultSet>(x.clone()) {
                for m in kh::metrics() {
                    let label = format!("{} · {}", m.label(l), m.addr());
                    // Preserve text, flags and explicit cell errors. Never turn
                    // a failed or blank formula into a numeric comparison.
                    let text = result.errors.get(m.id).cloned().or_else(|| {
                        match result.values.get(m.id)? {
                            kh::Input::Text(s) if !s.trim().is_empty() => Some(match s.as_str() {
                                "Non soddisfatto" => l.t("nicht erfüllt", "Non soddisfatto").into(),
                                "Soddisfatto" => l.t("erfüllt", "Soddisfatto").into(),
                                _ => s.clone(),
                            }),
                            kh::Input::Flag(v) => Some(
                                if *v {
                                    l.t("Ja", "Sì")
                                } else {
                                    l.t("Nein", "No")
                                }
                                .into(),
                            ),
                            _ => None,
                        }
                    });
                    if let Some(text) = text {
                        r.1.insert(r.0.len(), text);
                        r.wert(label, m.unit, None);
                    } else {
                        r.wert(label, m.unit, result.num(m.id));
                    }
                }
                for m in result.months {
                    for (n, w) in [
                        ("Heizen", m.heating),
                        ("Kühlen", m.cooling),
                        ("Heizen Referenz", m.heating_ref),
                        ("Kühlen Referenz", m.cooling_ref),
                        ("Warmwasser", m.hot_water),
                        ("PV", m.pv),
                    ] {
                        let sommer = kh::production::summer(m.month as u8);
                        let info = match n {
                            "Heizen" | "Heizen Referenz" if sommer => " · außerhalb der Heizzeit",
                            "Kühlen" | "Kühlen Referenz" if !sommer => {
                                " · außerhalb der Kühlzeit"
                            }
                            _ => "",
                        };
                        r.wert(format!("{:02} · {n}{info}", m.month), "kWh", w);
                    }
                }
            }
        }
        10 => r.gruppe(
            x,
            "",
            &[
                ("/psi", "ψ", "W/(mK)"),
                ("/vergleich/fine/surface/c", "Oberfläche", "°C"),
                ("/vergleich/fine/surface/factor", "fRsi", "–"),
                ("/vergleich/fine/flux/l2d_w_mk", "L₂D", "W/(mK)"),
                ("/vergleich/fine/flux/imbalance", "Bilanzrest", "W/m"),
                ("/vergleich/fine/elements", "Elemente", ""),
                ("/vergleich/surface_delta_k", "Netzvergleich", "K"),
            ],
        ),
        11 => r.gruppe(
            x,
            "",
            &[
                ("/linie/metres", "Länge", "m"),
                ("/ergebnis/psi", "ψ", "W/(mK)"),
                ("/ergebnis/l2d", "L₂D", "W/(mK)"),
                ("/ergebnis/factor", "fRsi", "–"),
                ("/ergebnis/cells", "Zellen", ""),
                ("/ergebnis/delta", "Netzvergleich", "W/(mK)"),
                ("/ergebnis/imbalance", "Rest", ""),
            ],
        ),
        12 => {
            if let Ok(m) = serde_json::from_value::<bp::engine::light::Map>(x["total"].clone()) {
                let (lo, avg, hi) = m.stats();
                for (k, v) in [("Minimum", lo), ("Mittel", avg), ("Maximum", hi)] {
                    r.wert(k, "%", v)
                }
                for (i, q) in m.values.iter().enumerate() {
                    if q.is_some() {
                        r.wert(
                            format!("Raster {} × {} · Punkt {}", m.cols, m.rows, i + 1),
                            "%",
                            *q,
                        )
                    }
                }
            }
        }
        13 => {
            r.gruppe(
                x,
                "",
                &[
                    ("/hours", "Dauer", "h"),
                    ("/cells", "Zellen", ""),
                    ("/peak", "Maximum", "Masse-%"),
                    ("/mean", "Mittel", "Masse-%"),
                    ("/last", "Endwert", "Masse-%"),
                    ("/rolling", "Höchstes Mittel über 720 h", "Masse-%"),
                    ("/h95", "Grenzfläche über 95 % r. F.", "h"),
                    ("/control/steps", "Adaptive Schritte", ""),
                    ("/control/min_s", "Kleinster Zeitschritt", "s"),
                    ("/control/max_s", "Größter Zeitschritt", "s"),
                    ("/mass_error_kg", "Wasserrest", "kg"),
                    ("/heat_error_j", "Wärmerest", "J"),
                ],
            );
            for (i, q) in items(&x["maxima"]).iter().enumerate() {
                r.wert(
                    format!(
                        "{} · Maximum",
                        x["climates"][i][0].as_str().unwrap_or("Messung")
                    ),
                    "Masse-%",
                    q.as_f64(),
                );
            }
        }
        _ => {}
    }
    r
}
fn daten(d: &Daten, i: usize, v: usize) -> Liste {
    let s = &d.studie;
    let r = Liste::default();
    if !d.konflikte.is_empty() {
        return r;
    }
    let Some(&m) = Method::ALL.get(v) else {
        return aktuell(d, i, v).map_or_else(Liste::default, |q| werte(v, &q.werte, s.lang));
    };
    let Some(q) = s.active(m, i, s.zone) else {
        return r;
    };
    basis(d, q, false)
}
fn basis(d: &Daten, q: &Record, archiv: bool) -> Liste {
    let mut r = Liste::default();
    let s = &d.studie;
    match &q.result {
        Output::Heat(h) => {
            r.wert("Leitwert", "W/K", h.h);
            r.wert("Hülle", "m²", h.envelope);
            r.wert("Wand", "W/(m²K)", h.u);
            r.wert("Grenzschichten", "m", h.sd);
            let labels = s.project.cases[q.case].model.deck_labels();
            for w in &h.components {
                let id = if archiv {
                    &w.key
                } else {
                    labels.get(&w.key).unwrap_or(&w.key)
                };
                r.wert(format!("{id} · Fläche"), "m²", w.area);
                r.wert(format!("{id} · U"), "W/(m²K)", w.u);
                r.wert(format!("{id} · Leitwert"), "W/K", w.h);
            }
        }
        Output::Bridge(b) => {
            r.wert("ψ", "W/(mK)", b.psi);
            r.wert("χ", "W/K", b.chi);
            r.wert("Oberfläche minimal", "°C", b.field.surface_min);
            r.wert("fRsi", "–", b.factor);
            r.wert("Rest", "–", b.field.residual);
        }
        Output::Energy(e) => {
            r.wert("Heizen", "kWh", e.heat);
            r.wert("Kühlen", "kWh", e.cool);
            r.wert("Spitze Heizen", "kW", e.peak_heat);
            r.wert("Spitze Kühlen", "kW", e.peak_cool);
            for m in &e.monthly {
                for (n, x) in [("Heizen", m.heat), ("Kühlen", m.cool), ("Solar", m.solar)] {
                    r.wert(
                        format!("{:02}/{} · {n}", m.month, m.year),
                        "kWh",
                        (n != "Solar" || e.solar_available).then_some(x),
                    )
                }
            }
            if let Some(hours) = e.zones.get(s.zone).filter(|h| !archiv && !h.is_empty()) {
                let z = &s.project.cases[q.case].model.zones[s.zone].name;
                for (n, x) in [
                    ("Heizen", hours.iter().map(|h| h.heat).sum::<f64>()),
                    ("Kühlen", hours.iter().map(|h| h.cool).sum::<f64>()),
                    ("Solar", hours.iter().map(|h| h.solar).sum::<f64>()),
                ] {
                    r.wert(
                        format!("{z} · {n}"),
                        "kWh",
                        (n != "Solar" || e.solar_available).then_some(x),
                    )
                }
            }
        }
        Output::Light(o) => {
            r.wert("Direkt beleuchtet", "m²", o.direct_area_m2);
            for (n, x) in [
                ("Gesamt", &o.total),
                ("Direkt", &o.direct),
                ("Diffus", &o.diffuse),
                ("Reflektiert", &o.reflected),
            ] {
                let (min, avg, max) = x.stats();
                for (t, w) in [("Minimum", min), ("Mittel", avg), ("Maximum", max)] {
                    r.wert(format!("{n} · {t}"), "lx", w)
                }
            }
            if let Some(e) = &o.electric {
                r.wert("Mit Kunstlicht", "lx", e.mean_lux);
                r.wert("Leistung", "W", e.power_w);
                r.wert("Dimmfaktor", "–", e.dim);
            }
            if !archiv {
                let height = s.project.cases[q.case].optics.workplane;
                for (n, m) in [
                    ("Tageslicht", &o.total),
                    ("Direkt", &o.direct),
                    ("Diffus", &o.diffuse),
                    ("Reflektiert", &o.reflected),
                ]
                .into_iter()
                .chain(o.electric.iter().flat_map(|e| {
                    [
                        ("Kunstlicht", &e.artificial),
                        ("Gesamt mit Kunstlicht", &e.combined),
                    ]
                })) {
                    for (j, w) in m.values.iter().enumerate().filter(|(_, w)| w.is_some()) {
                        r.wert(
                            format!(
                                "{n} · {} × {} · Punkt {} · {} m",
                                m.cols,
                                m.rows,
                                j + 1,
                                s.lang.num(height, 3)
                            ),
                            "lx",
                            *w,
                        );
                    }
                }
            }
        }
        Output::Sound(a) => {
            for b in &a.bands {
                for (n, u, w) in [
                    ("Nachhall", "s", b.rt),
                    ("Luft", "dB", b.air),
                    ("Tritt", "dB", b.impact),
                    ("Anlage", "dB", b.plant),
                    ("Außen", "dB", b.outdoor),
                ] {
                    r.wert(format!("{} Hz · {n}", b.hz), u, w);
                }
            }
            for p in &a.pairs {
                let name = if archiv {
                    p.sender.as_deref().unwrap_or("Außen")
                } else {
                    p.sender
                        .as_ref()
                        .and_then(|id| {
                            s.project.cases[q.case]
                                .model
                                .zones
                                .iter()
                                .find(|z| &z.id == id)
                        })
                        .map_or("Außen", |z| z.name.as_str())
                };
                for (j, hz) in bp::model::BANDS.iter().enumerate() {
                    r.wert(format!("{name} · {hz} Hz · D"), "dB", p.combined_db[j]);
                }
            }
        }
        Output::Hygro(h) => {
            if archiv || d.pruefung.passend(&h.solver) {
                let b = &h.result;
                r.wert("Wasserrest", "kg", b.water_balance_kg);
                r.wert("Wärmerest", "J", b.heat_balance_j);
                r.wert("Akzeptierte Schritte", "", b.accepted_steps as f64);
                for frame in &b.frames {
                    r.wert(format!("{} · Wasser", frame.time), "kg", frame.water_kg);
                    let iter = frame.fields.iter().flatten();
                    for (n, u, a) in [
                        (
                            "min. Temperatur",
                            "°C",
                            iter.clone().map(|q| q.t).reduce(f64::min),
                        ),
                        (
                            "max. Temperatur",
                            "°C",
                            iter.clone().map(|q| q.t).reduce(f64::max),
                        ),
                        (
                            "max. Wassergehalt",
                            "kg/m³",
                            iter.map(|q| q.water).reduce(f64::max),
                        ),
                    ] {
                        r.wert(format!("{} · {n}", frame.time), u, a);
                    }
                    r.wert(
                        format!("{} · max. Feuchte", frame.time),
                        "%",
                        frame.fields.iter().flatten().map(|a| a.rh).reduce(f64::max),
                    );
                }
            }
        }
    }
    r
}
pub(super) fn alt(ui: &mut Ui, d: &Daten, q: &Record) {
    ui.label(format!("{} · {} ms", q.version, q.elapsed_ms));
    ui.monospace(&q.stamp);
    if matches!(q.result, Output::Light(_) | Output::Sound(_)) {
        ui.label(format!("Raumindex im Rechenstand · {}", q.zone + 1));
    }
    tabelle(ui, &basis(d, q, true), d.studie.lang);
}
fn stunden(ui: &mut Ui, d: &Daten) {
    let s = &d.studie;
    let [a, b] = [0, 1].map(|i| {
        s.active(Method::Energy, i, s.zone)
            .and_then(|r| match &r.result {
                Output::Energy(e) => Some(e),
                _ => None,
            })
    });
    let Some(e) = a.or(b) else { return };
    let n = a.into_iter().chain(b).map(|e| e.hours).max().unwrap_or(0);
    if n == 0 {
        return;
    }
    let id = ui.make_persistent_id("energie-zeit");
    let mut step = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(1)
        .clamp(1, n);
    ui.add(egui::Slider::new(&mut step, 1..=n).text("Stunde"));
    ui.data_mut(|d| d.insert_temp(id, step));
    ui.label(format!(
        "Stundenende · {} · Raum {}",
        s.project
            .weather
            .hours
            .get(step - 1)
            .map(|w| w.time.to_rfc3339())
            .unwrap_or_else(|| e.start.to_rfc3339()),
        s.case().model.zones[s.zone].name
    ));
    let [l, r] = [a, b].map(|o| {
        let mut r = Liste::default();
        if let Some(h) = o.and_then(|e| e.zones.get(s.zone)?.get(step - 1)) {
            for (n, u, v) in [
                ("Luft", "°C", h.air),
                ("Operativ", "°C", h.operative),
                ("Oberfläche", "°C", h.surface),
                ("Rel. Feuchte", "%", h.rh),
                ("CO₂", "ppm", h.co2),
                ("Kondensat", "g", h.condensate_g),
                ("Heizen", "kWh", h.heat),
                ("Kühlen", "kWh", h.cool),
                ("Solar", "kWh", h.solar),
            ] {
                r.wert(
                    n,
                    u,
                    (n != "Solar" || o.is_some_and(|e| e.solar_available)).then_some(v),
                );
            }
        }
        r
    });
    let ok = a.zip(b).is_some_and(|(x, y)| x.start == y.start);
    if let Some((a, b)) = a.zip(b).filter(|_| !ok) {
        ui.label(format!(
            "Verschiedene Zeitbezüge · A {} · B {}. Differenz offen.",
            a.start, b.start
        ));
    }
    ui.push_id(id, |ui| grid(ui, &paar(l, r, s.lang, ok), 5));
}
fn formatwert(l: Lang, x: Option<f64>) -> String {
    x.map_or_else(
        || l.t("offen", "aperto").into(),
        |v| {
            if v != 0. && v.abs() < 0.00005 {
                format!("{v:.3e}").replace('.', ",")
            } else {
                l.num(v, 4)
            }
        },
    )
}
fn paar(a: Liste, b: Liste, l: Lang, vergleichbar: bool) -> Vec<[String; 5]> {
    let mut index = BTreeMap::new();
    let mut records: Vec<((String, String), [Option<f64>; 2])> = Vec::new();
    let mut texte = BTreeMap::new();
    for (i, list) in [a, b].into_iter().enumerate() {
        let mut nr = BTreeMap::new();
        for (j, (n, u, w)) in list.0.into_iter().enumerate() {
            let count = nr.entry((n.clone(), u.clone())).or_insert(0usize);
            *count += 1;
            let name = if *count > 1 {
                format!("{n} · {count}")
            } else {
                n
            };
            let id = *index.entry((name.clone(), u.clone())).or_insert_with(|| {
                records.push(((name, u), [None, None]));
                records.len() - 1
            });
            records[id].1[i] = w;
            if let Some(text) = list.1.get(&j) {
                texte.insert((id, i), text.clone());
            }
        }
    }
    records
        .into_iter()
        .enumerate()
        .map(|(id, ((n, u), [a, b]))| {
            [
                n,
                u,
                texte.remove(&(id, 0)).unwrap_or_else(|| formatwert(l, a)),
                texte.remove(&(id, 1)).unwrap_or_else(|| formatwert(l, b)),
                formatwert(l, a.zip(b).filter(|_| vergleichbar).map(|(x, y)| x - y)),
            ]
        })
        .collect()
}
pub(super) fn zeilen(d: &Daten, v: usize) -> Vec<[String; 5]> {
    let c = &d.studie.project.cases;
    let ok = match v {
        2 | 3 | 5 | 7 | 9 | 12 => {
            d.studie.project.site.oriented && c[0].model.revision == c[1].model.revision
        }
        6 => {
            d.stand.glaser[0].as_ref().map(|a| &a["monat"])
                == d.stand.glaser[1].as_ref().map(|a| &a["monat"])
        }
        11 => d.stand.linie[0] == d.stand.linie[1],
        13 => aktuell(d, 0, v)
            .zip(aktuell(d, 1, v))
            .is_some_and(|(a, b)| {
                let quelle = |q: &Value| {
                    std::iter::once(q)
                        .chain(q["weitere"].as_array().into_iter().flatten())
                        .map(|w| (&w["name"], &w["sources"], &w["hours"]))
                        .map(|k| bp::store::fingerprint(&k))
                        .collect::<Vec<_>>()
                };
                quelle(&a.werte) == quelle(&b.werte)
            }),
        _ => true,
    };
    paar(daten(d, 0, v), daten(d, 1, v), d.studie.lang, ok)
}
fn grid(ui: &mut Ui, rows: &[[String; 5]], cols: usize) {
    let h = ui.text_style_height(&egui::TextStyle::Body) + 8.;
    let widths = [
        (ui.available_width() - if cols == 5 { 500. } else { 244. }).clamp(240., 720.),
        104.,
        114.,
        114.,
        114.,
    ];
    let row = |ui: &mut Ui, r: &[String; 5], head: bool| {
        ui.horizontal(|ui| {
            for (i, x) in r.iter().take(cols).enumerate() {
                let txt = if head {
                    egui::RichText::new(x).strong()
                } else {
                    egui::RichText::new(x)
                };
                ui.allocate_ui_with_layout(
                    egui::vec2(widths[i], h),
                    if i < 2 {
                        egui::Layout::left_to_right(egui::Align::Center)
                    } else {
                        egui::Layout::right_to_left(egui::Align::Center)
                    },
                    |ui| {
                        // allocate_ui_with_layout otherwise shrinks the child to
                        // its content and moves the next column in every row.
                        ui.set_width(widths[i]);
                        ui.add(egui::Label::new(txt).truncate()).on_hover_text(x);
                    },
                );
            }
        });
    };
    egui::ScrollArea::horizontal()
        .id_salt("quer")
        .show(ui, |ui| {
            row(
                ui,
                &[
                    "Größe".into(),
                    "Einheit".into(),
                    if cols == 5 { "A".into() } else { "Wert".into() },
                    "B".into(),
                    "A − B".into(),
                ],
                true,
            );
            egui::ScrollArea::vertical()
                .id_salt("zeilen")
                .max_height(380.)
                .show_rows(ui, h, rows.len(), |ui, range| {
                    for j in range {
                        row(ui, &rows[j], false);
                    }
                });
        });
}
fn tabelle(ui: &mut Ui, r: &Liste, l: Lang) {
    let rows =
        r.0.iter()
            .enumerate()
            .map(|(j, (n, u, v))| {
                [
                    n.clone(),
                    u.clone(),
                    r.1.get(&j).cloned().unwrap_or_else(|| formatwert(l, *v)),
                    String::new(),
                    String::new(),
                ]
            })
            .collect::<Vec<_>>();
    grid(ui, &rows, 3);
}
pub(super) fn details(ui: &mut Ui, v: usize, x: &Value, l: Lang) {
    ui.collapsing("Einzelwerte und Zeitbezug", |ui| {
        tabelle(ui, &werte(v, x, l), l)
    });
}
fn kontext(d: &Daten, v: usize, i: usize) -> String {
    let s = &d.studie;
    let c = &s.project.cases[i];
    let (quelle, ausgabe, annahme) = d.stand.herkunft(i);
    let status = if let Some(&m) = Method::ALL.get(v) {
        s.active(m, i, s.zone)
            .filter(|r| !matches!(&r.result,Output::Hygro(h) if !d.pruefung.passend(&h.solver)))
            .map(|r| format!("{} · {}", r.version, r.stamp))
    } else {
        aktuell(d, i, v).map(|q| format!("{} · {}", q.objekt, q.kennung))
    };
    let label = if i == 0 { "A" } else { "B" };
    let titel = if c.name == label {
        label.to_owned()
    } else {
        format!("{label} · {}", c.name)
    };
    format!(
        "{titel} · {} · {} · {} · {}",
        quelle,
        ausgabe,
        if annahme { "Annahme" } else { "Eingabe" },
        status.unwrap_or_else(|| "offen oder archiviert".into())
    )
}
pub(super) fn vergleich(ui: &mut Ui, d: &Daten, v: usize) {
    ui.heading(format!("{} · A und B", NAMEN[v]));
    let s = &d.studie;
    if matches!(v, 2 | 3 | 4 | 12) {
        ui.label(format!(
            "{} · Raum {}",
            s.project.name,
            s.case().model.zones[s.zone].name
        ));
    } else {
        ui.label(&s.project.name);
    }
    for i in 0..2 {
        let text = kontext(d, v, i);
        let kurz = text
            .rsplit_once(" · ")
            .filter(|(_, key)| key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()))
            .map_or_else(
                || text.clone(),
                |(titel, key)| format!("{titel} · {:.12}", key),
            );
        ui.add(egui::Label::new(kurz).truncate())
            .on_hover_text(&text);
    }
    if matches!(v, 5 | 7 | 13) && d.pruefung.solver.is_none() {
        ui.colored_label(
            crate::app::RED,
            format!("Archiviert bis zur Solverprüfung · {}", d.pruefung.programm),
        );
    }
    if !d.konflikte.is_empty() {
        ui.label("Quellkonflikte zuerst unter Offene Punkte bearbeiten.");
        return;
    }
    let r = zeilen(d, v);
    if r.is_empty() {
        ui.label("Keine aktuellen Werte für diesen Vergleich.");
        return;
    }
    if v == 2 {
        ui.collapsing("Stundenwerte im Raum", |ui| stunden(ui, d));
    }
    grid(ui, &r, 5);
    ui.small("A − B aus ungerundeten Werten. Unterschiedliche Bezugsstände oder fehlende Angaben bleiben offen.");
}
fn frisch(d: &mut Daten) {
    d.pruefung.solver = dateien::solver().ok();
    d.pruefung.vorlage = if d.zusatz.iter().any(|q| q.v == 9) {
        super::fenster::vorlagenschluessel(d.vorlage.as_deref()).ok()
    } else {
        None
    };
}
pub(super) fn export(d: &Daten, dir: &Path, art: usize) -> R<String> {
    mit_abgleich(d, dir, art, None)
}
pub(super) fn mit_abgleich(d: &Daten, dir: &Path, art: usize, datei: Option<&Path>) -> R<String> {
    let mut neu = d.clone();
    frisch(&mut neu);
    let s = &neu.studie;
    for i in 0..2 {
        if i == s.selected
            || s.records.iter().any(|r| r.case == i)
            || d.zusatz.iter().any(|q| q.i == i)
        {
            d.pruefen(i)?;
        }
    }
    let id = bp::store::unique();
    let ziel = dir.join(format!("Bauphysik-{id}"));
    match art {
        0 => ergebnis::bericht(&neu, &ziel)?,
        8 => ergebnis::bericht_mit_tabellen(&neu, &ziel, true)?,
        6 | 7 => super::gutachten::export(&neu, &ziel, art == 7)?,
        1 | 3 | 4 => {
            let (path, sha) = neu
                .pruefung
                .vorlage
                .clone()
                .ok_or("Aktuelle Vorlage und Rechenstand fehlen.")?;
            for i in 0..2 {
                if aktuell(&neu, i, 9).is_none() {
                    return Err(format!(
                        "{} · vor dem gemeinsamen Export neu berechnen.",
                        s.project.cases[i].name
                    ));
                }
            }
            let t = kh::Template::load(Some(&path)).map_err(|e| format!("{e:#}"))?;
            if t.sha256 != sha {
                return Err("Vorlage während des Ladens geändert".into());
            }
            let stage = dir.join(format!(".kh-{id}"));
            let mut quellen = BTreeMap::new();
            let referenz = if art == 4 {
                let file = datei.ok_or("Lokale Vergleichsdatei fehlt")?;
                if !file.is_absolute()
                    || file.to_string_lossy().starts_with(['/', '\\'])
                    || file.is_symlink()
                    || !file
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("xlsm"))
                    || file.canonicalize().map_err(|e| e.to_string())?
                        == path.canonicalize().map_err(|e| e.to_string())?
                {
                    return Err("Separates lokales Rechenblatt wählen.".into());
                }
                let digest = bp::store::file_hash(file).map_err(|e| e.to_string())?;
                quellen.insert(s.case().name.clone(), file.to_owned());
                Some((file, digest))
            } else {
                None
            };
            let wurzel = if art == 3 {
                kh::dossier::export(s, &t, &stage, s.lang, &quellen)
                    .map_err(|e| format!("{e:#}"))?;
                kh::dossier::verify(&stage).map_err(|e| format!("{e:#}"))?;
                stage.join("Berechnung")
            } else {
                kh::export_checked(s, &t, &stage, s.lang, &quellen)
                    .map_err(|e| format!("{e:#}"))?;
                stage.clone()
            };
            if super::fenster::vorlagenschluessel(Some(&path))?.1 != sha {
                return Err("Vorlage während der Ausgabe geändert. Arbeitsstand verworfen.".into());
            }
            for i in 0..2 {
                let file = wurzel.join(format!("V{:02}/Statik.json", i + 1));
                let out: kh::ResultSet =
                    serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                let q = aktuell(&neu, i, 9).ok_or("Neuer Rechenstand erforderlich")?;
                let expected: kh::ResultSet =
                    serde_json::from_value(q.werte.clone()).map_err(|e| e.to_string())?;
                if out.template_sha256 != sha
                    || out.input_sha256 != expected.input_sha256
                    || out.values != expected.values
                    || bp::store::fingerprint(&out.months)
                        != bp::store::fingerprint(&expected.months)
                {
                    return Err("Abweichung zwischen Berechnung und Ausgabe".into());
                }
            }
            let status = if let Some((file, digest)) = referenz {
                let abgleich =
                    wurzel.join(format!("V{:02}/ProCasaClima/Abgleich.json", s.selected + 1));
                let check: kh::Comparison =
                    serde_json::from_slice(&std::fs::read(abgleich).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                if check.source_sha256 != digest
                    || check.template_sha256 != sha
                    || bp::store::file_hash(file).map_err(|e| e.to_string())? != digest
                {
                    return Err("Datei während des Abgleichs geändert.".into());
                }
                Some(if !check.identical_inputs() {
                    "Abweichende Eingaben · kein Ergebnisvergleich"
                } else if check.matches() {
                    "Technisch übereinstimmend · fachliche Prüfung offen"
                } else {
                    "Abweichungen oder offene Werte · Einzelheiten im Zellvergleich"
                })
            } else {
                None
            };
            std::fs::rename(stage, &ziel).map_err(|e| e.to_string())?;
            if let Some(t) = status {
                return Ok(format!("{} · {t} · {}", s.case().name, ziel.display()));
            }
        }
        2 => {
            let file = dir.join(format!("Bauphysik-{id}.kionovbp"));
            if file.exists() {
                return Err("Ziel vorhanden".into());
            }
            let mut studie = s.clone();
            for i in 0..2 {
                if neu.stand.gutachten[i].is_some() {
                    studie.dossiers.push(super::gutachten::vorlage(&neu, i)?);
                }
            }
            studie.save(&file).map_err(|e| format!("{e:#}"))?;
            return Ok(format!(
                "Fachstudie gespeichert · {} · PLAN-Zusatzbefunde bleiben im Projekt.",
                file.display()
            ));
        }
        5 => {
            bp::klimahaus::export(s, &ziel, s.lang).map_err(|e| format!("{e:#}"))?;
        }
        _ => return Err("Unbekannte Ausgabe".into()),
    }
    Ok(format!("Ausgabe in {}", ziel.display()))
}
pub(super) fn tabellen(d: &Daten, ziel: &Path, voll: bool) -> R<()> {
    let s = &d.studie;
    let mut sections = Vec::new();
    let mut csv=String::from(s.lang.t(
        "\u{feff}Verfahren;Projekt;Raum;A · Quelle und Stand;B · Quelle und Stand;Größe;Einheit;A;B;A − B\r\n",
        "\u{feff}Metodo;Progetto;Locale;A · Fonte ed edizione;B · Fonte ed edizione;Grandezza;Unità;A;B;A − B\r\n"
    ));
    fn quote(x: &str) -> String {
        let guard = if x.trim_start().starts_with(['=', '+', '-', '@'])
            && x.replace(',', ".").parse::<f64>().is_err()
        {
            "'"
        } else {
            ""
        };
        format!("\"{}{}\"", guard, x.replace('"', "\"\""))
    }
    let land = &s.project.site;
    let paket = bp::rules::pack(land);
    let l = s.lang;
    let notizen = s.project.notes.get(&land.key());
    let mut themen = String::from("\u{feff}");
    themen.push_str(l.t(
        "Land;Region;Ort;Stichtag;Vorhaben;Nutzung;Paket;Fachgebiet;Stand;Quelle;Ausgabe;Abschnitt;Fundstelle;Kontakt;Offene Frage\n",
        "Paese;Regione;Località;Data;Intervento;Uso;Pacchetto;Materia;Stato;Fonte;Edizione;Sezione;Riferimento;Contatto;Questione aperta\n"
    ));
    for (j, (de, it)) in bp::model::SUBJECTS.iter().enumerate() {
        let note = notizen.and_then(|m| m.get(&j)).filter(|n| n.include);
        let status = bp::rules::state(paket, land, j, note);
        let leer = bp::model::Note::default();
        let n = note.unwrap_or(&leer);
        let felder: [&str; 15] = [
            &land.country,
            &land.region,
            &land.city,
            &land.date,
            &land.kind,
            &land.use_case,
            &paket.edition,
            l.t(de, it),
            status.name(l),
            &n.source,
            &n.edition,
            &n.clause,
            &n.reference,
            &n.contact,
            &n.question,
        ];
        themen.push_str(&felder.map(quote).join(";"));
        themen.push('\n');
    }
    std::fs::write(
        ziel.join(l.t("Geltungsbereich-DE.csv", "Ambito-IT.csv")),
        themen,
    )
    .map_err(|e| e.to_string())?;
    // Stream full hourly values separately. A multi-storey building can
    // have several million rows, too large for the PDF or an in-memory CSV.
    for i in 0..2 {
        let Some(record) = s.active(Method::Energy, i, s.zone) else {
            continue;
        };
        let Output::Energy(e) = &record.result else {
            continue;
        };
        let path = ziel.join(if i == 0 {
            "Raumstunden-A.csv"
        } else {
            "Raumstunden-B.csv"
        });
        let schreiben = || -> std::io::Result<()> {
            use std::io::Write;
            let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
            writeln!(out,"{}",l.t(
                "\u{feff}Variante;Quelle;Ausgabe;Eingabekennung;Raum-ID;Raum;Stundenende UTC;Luft [°C];Operativ [°C];Oberfläche [°C];rF [%];CO₂ [ppm];Kondensat [g];Heizen [kWh];Kühlen [kWh];Solar [kWh]",
                "\u{feff}Variante;Fonte;Edizione;Identificatore dati;ID locale;Locale;Fine ora UTC;Aria [°C];Operante [°C];Superficie [°C];UR [%];CO₂ [ppm];Condensa [g];Riscaldamento [kWh];Raffrescamento [kWh];Solare [kWh]"
            ))?;
            let c = &s.project.cases[i];
            if c.model.zones.len() != e.zones.len() {
                return Err(std::io::Error::other("Raumbezug fehlt"));
            }
            for (z, hours) in c.model.zones.iter().zip(&e.zones) {
                let prefix = [
                    &c.name,
                    &d.stand.quelle[i],
                    &d.stand.ausgabe[i],
                    &record.stamp,
                    &z.id,
                    &z.name,
                ]
                .map(|s| quote(s))
                .join(";");
                if !hours.is_empty()
                    && (hours.len() != e.hours || hours.len() > s.project.weather.hours.len())
                {
                    return Err(std::io::Error::other("Stundenbezug fehlt"));
                }
                for (h, w) in hours.iter().zip(&s.project.weather.hours) {
                    write!(out, "{prefix};{}", w.time.to_rfc3339())?;
                    for n in [
                        h.air,
                        h.operative,
                        h.surface,
                        h.rh,
                        h.co2,
                        h.condensate_g,
                        h.heat,
                        h.cool,
                    ] {
                        write!(out, ";{}", n.to_string().replace('.', ","))?;
                    }
                    writeln!(
                        out,
                        ";{}",
                        if e.solar_available {
                            h.solar.to_string().replace('.', ",")
                        } else {
                            String::new()
                        }
                    )?;
                }
            }
            out.flush()
        };
        schreiben().map_err(|e| e.to_string())?;
    }
    let titel = format!(
        "{} · {} · {} · {}",
        s.project.name,
        s.project.sheet,
        s.lang.t("Raumbezogene Verfahren", "Metodi per locale"),
        s.case().model.zones[s.zone].name
    );
    for (v, name) in NAMEN.iter().enumerate() {
        let a = kontext(d, v, 0);
        let b = kontext(d, v, 1);
        let rows = zeilen(d, v);
        if rows.is_empty() {
            continue;
        }
        for row in &rows {
            let mut cells = vec![
                quote(name),
                quote(&s.project.name),
                quote(if matches!(v, 2 | 3 | 4 | 12) {
                    &s.case().model.zones[s.zone].name
                } else {
                    ""
                }),
                quote(&a),
                quote(&b),
            ];
            cells.extend(row.iter().map(|q| quote(q)));
            csv.push_str(&cells.join(";"));
            csv.push_str("\r\n");
        }
        // Long grids are printed in bounded volumes to limit peak memory.
        // Every volume carries both input stamps and the source of each case.
        let inhalt = if voll { 600 } else { 200 };
        if voll && rows.len() > inhalt {
            for (j, part) in rows[inhalt..].chunks(inhalt).enumerate() {
                let from = (j + 1) * inhalt;
                let context = format!(
                    "{a}   /   {b} · {} · {}–{} / {} · Fachwerte.csv",
                    l.t("Entwurf", "Bozza"),
                    from + 1,
                    from + part.len(),
                    rows.len()
                );
                let bytes = bp::pdf::comparison_tables(
                    l,
                    titel.clone(),
                    &[(name.to_string(), context, part.to_vec())],
                )
                .map_err(|e| e.to_string())?;
                std::fs::write(
                    ziel.join(format!("Fachvergleich-{:02}-{:04}.pdf", v + 1, j + 2)),
                    bytes,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        sections.push((
            name.to_string(),
            format!(
                "{a}   /   {b} · {} · {} / {} · Fachwerte.csv{}",
                s.lang.t("Entwurf", "Bozza"),
                rows.len().min(inhalt),
                rows.len(),
                if voll && rows.len() > inhalt {
                    format!(" · Fachvergleich-{:02}-0002.pdf …", v + 1)
                } else {
                    String::new()
                }
            ),
            rows.into_iter().take(inhalt).collect(),
        ));
    }
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(ziel.join(name), bytes).map_err(|e| e.to_string())
    };
    write("Fachwerte.csv", csv.as_bytes())?;
    if !sections.is_empty() {
        let bytes =
            bp::pdf::comparison_tables(s.lang, titel, &sections).map_err(|e| e.to_string())?;
        write("Fachvergleich.pdf", &bytes)?;
    }
    Ok(())
}
