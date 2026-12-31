use super::daten::Daten;
use bp::{
    engine::{hygro, joint_hygro},
    junctions::Rule,
    model::*,
};
use eframe::egui::{self, ComboBox, DragValue, ScrollArea, Ui};
use std::path::PathBuf;

pub(super) fn modell(
    ui: &mut Ui,
    d: &mut Daten,
    breite: &mut Option<(u32, f64)>,
    vorschau: bool,
) -> Option<(u32, f64)> {
    let s = &mut d.studie;
    let m = &s.project.cases[s.selected].model;
    let z = &m.zones[s.zone];
    let mut neu = None;
    if vorschau {
        ui.heading("Änderung im Entwurf");
        for (i, t) in d.vorher.iter().enumerate() {
            if i == 0 {
                ui.strong(t.split(" · ").take(2).collect::<Vec<_>>().join(" an "))
                    .on_hover_text(t);
            } else {
                ui.label(t.replace('.', ","));
            }
        }
        ui.label("Sturz und Schwelle prüfen. Die Vorschau enthält keine statische Freigabe.");
        ui.separator();
    }
    ui.heading(&z.name);
    ui.label(format!(
        "{} m² · Höhe {} m · Luftvolumen {} m³",
        s.lang.num(z.area, 4),
        s.lang.num(z.height, 3),
        s.lang.num(z.volume, 4)
    ))
    .on_hover_text(&z.id);
    for f in m.partitions.iter().filter(|f| f.from == s.zone) {
        ui.label(format!(
            "W{} · Innenwand im Raum · {} m · beidseitig wirksam für Licht und Schall",
            f.wall,
            s.lang.num(f.length(), 3)
        ))
        .on_hover_text(&f.token);
    }
    let mut faces: Vec<_> = m.faces.iter().filter(|f| f.from == s.zone).collect();
    faces.sort_by_key(|f| !f.openings.iter().any(|o| Some(o.id) == s.opening));
    for f in faces {
        ui.separator();
        ui.strong(format!(
            "W{} · {} · brutto {} m² · opak {} m²",
            f.wall,
            f.to.map_or("Außen", |j| m.zones[j].name.as_str()),
            s.lang.num(f.gross, 4),
            s.lang.num(f.opaque, 4)
        ))
        .on_hover_text(&f.token);
        for o in &f.openings {
            ui.horizontal_wrapped(|ui| {
                let titel = format!(
                    "{}{} · {} × {} m · {} m²",
                    if o.window() { "F" } else { "T" },
                    o.id,
                    s.lang.num(o.width(), 3),
                    s.lang.num(o.height, 3),
                    s.lang.num(o.area, 4)
                );
                if ui
                    .selectable_label(s.opening == Some(o.id), titel)
                    .on_hover_text(&o.token)
                    .clicked()
                {
                    s.opening = Some(o.id);
                    *breite = None;
                }
                if o.window() && s.opening == Some(o.id) {
                    if m.openings().filter(|(_, w)| w.id == o.id).count() > 1 {
                        ui.label("Geteilte Öffnung · Breite am Gesamtfenster ändern.");
                    } else {
                        if breite.is_none_or(|(id, _)| id != o.id) {
                            *breite = Some((o.id, o.width()));
                        }
                        let wert = &mut breite.as_mut().unwrap().1;
                        super::probe::knopf(
                            ui.add_enabled(
                                !vorschau,
                                DragValue::new(wert)
                                    .range(0.01..=100.)
                                    .speed(0.01)
                                    .suffix(" m"),
                            ),
                            "Breite",
                        );
                        if super::probe::knopf(
                            ui.add_enabled(!vorschau, egui::Button::new("Breite prüfen")),
                            "Vorschau",
                        ) {
                            neu = Some((o.id, *wert));
                        }
                        if vorschau {
                            ui.label("Vorschau · erst mit Übernehmen im Modell");
                        }
                    }
                }
            });
        }
    }
    if let Some(u) = &d.zonen {
        if let Some(r) = u.inhalt.raeume.iter().find(|r| r.id == z.id) {
            let name = u
                .inhalt
                .zonen
                .iter()
                .find(|g| Some(&g.id) == r.zone.as_ref())
                .map_or("offen", |g| &g.name);
            ui.label(format!(
                "Thermische Zone {} · Luftvolumen {:.4} m³ · {}",
                name,
                r.volumen,
                if u.bestaetigt {
                    "übernommen"
                } else {
                    "Vorschlag"
                }
            ));
            for (titel, q, einheit) in [
                ("Heizsoll", &r.heizsoll, "°C"),
                ("Innere Last", &r.innere_last, "W"),
                ("Außenluft", &r.aussenluft, "m³/h"),
                ("Zuluft", &r.zuluft, "m³/h"),
                ("Abluft", &r.abluft, "m³/h"),
            ] {
                ui.label(match q {
                    Some(v) => format!(
                        "{titel}  {:.2} {einheit} · {}{}",
                        v.wert,
                        v.quelle,
                        if v.annahme { " · Annahme" } else { "" }
                    ),
                    None => format!("{titel} · offen"),
                });
            }
            ui.collapsing("Grenzen und Nachbarn", |ui| {
                for g in u
                    .inhalt
                    .grenzen
                    .iter()
                    .filter(|g| g.raum == r.id || g.gegenraum.as_ref() == Some(&r.id))
                {
                    ui.label(format!(
                        "{} · {} · {:.4} m² · {}",
                        g.objekt,
                        g.art.titel(),
                        g.flaeche,
                        g.herkunft
                    ));
                }
            });
        }
    }
    neu
}

pub(super) fn offen(ui: &mut Ui, d: &mut Daten) {
    d.zuordnen(ui);
    ui.heading("Zu prüfen");
    d.konfliktwahl(ui);
    let s = &d.studie;
    let m = &s.case().model;
    for g in &m.gaps {
        ui.label(g.to_string());
    }
    for t in d.hinweise.iter().chain(&d.energie_offen) {
        ui.label(t);
    }
    for q in bp::report::checks(s, s.lang) {
        ui.label(q);
    }
    if let Some(u) = &d.zonen {
        ui.label(format!("{} · {} · {}", u.schema, u.projekt, u.pruefsumme));
        for h in &u.inhalt.hinweise {
            ui.label(h);
        }
    }
    ui.label("Offen bleiben insbesondere Durchdringungen, Dachfenster, Gauben und Anschlüsse an Nachbarhäuser. Die Längen sind ein Aufmaß.");
}

fn feld<T: egui::emath::Numeric>(ui: &mut Ui, t: &str, v: &mut T, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(DragValue::new(v).speed(schritt).max_decimals(6));
    });
}
fn werte(ui: &mut Ui, felder: &mut [(&str, &mut f64)]) {
    for (name, v) in felder {
        feld(ui, name, *v, 0.01);
    }
}
pub(super) fn geltung(ui: &mut Ui, d: &mut Daten, fehler: &mut String) {
    let s = &mut d.studie;
    ort(ui, &mut s.project, fehler);
    if !fehler.is_empty() {
        ui.colored_label(crate::app::RED, fehler.as_str());
    }
    let site = &mut s.project.site;
    let paket = bp::rules::pack(site);
    let lang = s.lang;
    ui.heading(format!("{} · {}", paket.name(lang), paket.edition));
    ui.label("Die Länderpakete dokumentieren den Geltungsbereich und offene Prüfungen. Sie erteilen keine Freigabe.");
    ui.horizontal_wrapped(|ui| {
        ui.label("Stichtag JJJJ-MM-TT");
        ui.text_edit_singleline(&mut site.date);
        ComboBox::from_id_salt("gebietsstand")
            .selected_text(&site.region)
            .show_ui(ui, |ui| {
                for region in &paket.areas {
                    ui.selectable_value(&mut site.region, region.clone(), region);
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        for k in ["new", "renovation", "existing"] {
            ui.selectable_value(&mut site.kind, k.into(), bp::rules::kind(lang, k));
        }
    });
    ui.horizontal_wrapped(|ui| {
        for k in ["residential", "office", "school", "other"] {
            ui.selectable_value(&mut site.use_case, k.into(), bp::rules::use_case(lang, k));
        }
    });
    if let Err(e) = site.validate() {
        ui.colored_label(crate::app::RED, e.to_string());
    }
    for j in 0..3 {
        ui.small(paket.level(lang, j));
    }
    if !paket.areas.contains(&site.region) {
        ui.colored_label(
            crate::app::RED,
            lang.t(
                "Region für dieses Land auswählen.",
                "Selezionare la regione del paese.",
            ),
        );
    }
    let key = site.key();
    for (i, (de, it)) in SUBJECTS.iter().enumerate() {
        let aktuell = s.project.notes.get(&key).and_then(|v| v.get(&i));
        let status = bp::rules::state(paket, site, i, aktuell);
        let mut eintrag = aktuell.cloned().unwrap_or_default();
        let mut neu = false;
        ui.push_id((&key, i), |ui| {
            ui.collapsing(
                format!("{} · {}", lang.t(de, it), status.name(lang)),
                |ui| {
                    for (n, v) in [
                        ("Quelle", &mut eintrag.source),
                        ("Ausgabe", &mut eintrag.edition),
                        ("Abschnitt", &mut eintrag.clause),
                        ("Fundstelle", &mut eintrag.reference),
                        ("Ansprechperson", &mut eintrag.contact),
                        ("Offene Frage oder Abweichung", &mut eintrag.question),
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(n);
                            neu |= ui.text_edit_singleline(v).changed();
                        });
                    }
                    neu |= ui
                        .checkbox(&mut eintrag.include, "Im Bericht ausgeben")
                        .changed();
                },
            );
        });
        if neu {
            s.project
                .notes
                .entry(key.clone())
                .or_default()
                .insert(i, eintrag);
        }
    }
}
fn ort(ui: &mut Ui, p: &mut Project, fehler: &mut String) {
    let a = &mut p.site;
    ui.strong("Standort und Wetter · beide Varianten");
    ui.horizontal_wrapped(|ui| {
        for k in COUNTRIES {
            ui.selectable_value(&mut a.country, k.to_string(), k);
        }
        ui.label("Region");
        ui.text_edit_singleline(&mut a.region);
        ui.label("Ort");
        ui.text_edit_singleline(&mut a.city);
    });
    werte(
        ui,
        &mut [
            ("Breite N [°]", &mut a.lat),
            ("Länge E [°]", &mut a.lon),
            ("Nord ab Planoben [°]", &mut a.north),
            ("UTC-Versatz [h]", &mut a.utc_offset),
        ],
    );
    ui.checkbox(
        &mut a.oriented,
        "Koordinaten, Nordrichtung und Zeitbezug bestätigt",
    );
    ui.label(format!(
        "{} · {}",
        bp::rules::pack(a).name(Lang::De),
        a.date
    ));
    if ui.button("Wetterreihe laden …").clicked() {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .pick_file()
        {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            match bp::store::read(&file, 48)
                .map_err(|e| e.to_string())
                .and_then(|b| bp::weather::Weather::from_csv(&name, &b).map_err(|e| e.to_string()))
            {
                Ok(w) => {
                    p.weather = w;
                    p.weather_site = p.weather_key();
                    fehler.clear();
                }
                Err(e) => *fehler = e,
            }
        }
    }
    if !p.weather.hours.is_empty() {
        ui.label(format!(
            "{} · {} Stunden · {}",
            p.weather.source,
            p.weather.hours.len(),
            p.weather.digest
        ));
        if let Err(e) = p.check_weather() {
            ui.colored_label(crate::app::RED, e.to_string());
        }
    }
}
fn kurve(ui: &mut Ui, k: &mut Option<usize>, titel: &str) -> bool {
    let alt = *k;
    let text = |i: usize| {
        hygro::CURVES.get(i).map_or_else(
            || "offen".into(),
            |m| format!("{} · {}", i, m["name"].as_str().unwrap_or("Material")),
        )
    };
    ComboBox::from_label(titel)
        .selected_text(k.map_or_else(|| "offen".into(), text))
        .show_ui(ui, |ui| {
            ui.selectable_value(k, None, "offen");
            for i in 0..hygro::CURVES.len() {
                ui.selectable_value(k, Some(i), text(i));
            }
        });
    *k != alt
}
pub(super) fn referenzwand(c: &mut Case, e: &bp::library::Entry) -> Result<(), String> {
    if c.section.is_some() || c.assigned_walls() {
        return Err("Gebundene Wände in der PLAN-Bauteilbibliothek ändern.".into());
    }
    e.check()?;
    c.fabric.layers = e.stack();
    c.fabric.strip = None;
    c.fabric.extra_strips.clear();
    c.catalogue = Some(e.clone());
    Ok(())
}
fn bibliothek(ui: &mut Ui, c: &mut Case, l: Lang, fehler: &mut String) {
    use bp::library::{Entry, Library};
    let id = ui.id().with("freie-wand");
    if c.section.is_none() && !c.assigned_walls() {
        ui.label("Eintrag als freien Referenzaufbau übernehmen. Der Entwurf ersetzt nur dessen Schichten, Parallelpfade und zugehörige Materialdaten.");
        if ui.button("Wandbibliothek öffnen …").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("KIONOV.library", &["json"])
                .pick_file()
            {
                ui.data_mut(|d| d.remove::<Vec<Entry>>(id));
                match Library::load(&path) {
                    Ok(list) => {
                        ui.data_mut(|d| d.insert_temp(id, list));
                        fehler.clear();
                    }
                    Err(e) => *fehler = e,
                }
            }
        }
        if let Some(list) = ui.data(|d| d.get_temp::<Vec<Entry>>(id)) {
            for e in list {
                ui.push_id(&e.wall.id, |ui| {
                    ui.collapsing(
                        format!("{} · {} · {}", e.wall.id, e.wall.name, e.wall.revision),
                        |ui| {
                            ui.label(&e.wall.source);
                            for (layer, mm) in e.materials.iter().zip(e.wall.mm) {
                                ui.label(format!(
                                    "{} · {} mm · λ {} W/(mK) · {}",
                                    layer.name,
                                    l.num(mm as f64, 1),
                                    l.num(layer.lambda, 4),
                                    layer.source
                                ));
                            }
                            if let Some(source) = &e.wall.r_source {
                                ui.label(format!("Schalldämmung · {source}"));
                            }
                            if ui.button("Schichten im Entwurf ersetzen").clicked() {
                                *fehler = referenzwand(c, &e).err().unwrap_or_default();
                            }
                        },
                    );
                });
            }
        }
        if let Some(e) = c.active_wall() {
            ui.label(format!(
                "Aktiv · {} · {} · {}",
                e.wall.name, e.wall.revision, e.wall.source
            ));
        } else if c.catalogue.is_some() {
            ui.label("Aufbau geändert · Produktdaten des Katalogs sind inaktiv.");
        }
    } else {
        ui.label("Gebundene Wände in der PLAN-Bauteilbibliothek ändern.");
    }
    bauphysik_formulare::save_wall(ui, c, l);
}
fn schichten(ui: &mut Ui, c: &mut Case) {
    ui.strong("Referenzaufbau · außen nach innen");
    ui.label("Zugeordnete PLAN-Aufbauten haben bei der Gebäuderechnung Vorrang. Den Referenzaufbau für freie Flächen und Details prüfen.");
    let annahme = Finish {
        reflectance: c.optics.wall,
        alpha: c.sound.absorption,
        source: String::new(),
    };
    let f = &mut c.fabric;
    if let Some(key) = &c.section {
        if let Some(s) = c.parts.get(key) {
            ui.label(format!(
                "{} · {} · Ausgabe {} · {}",
                key, s.part.name, s.part.revision, s.part.source
            ));
        }
        ui.label("Gebundener Aufbau · Änderungen über die PLAN-Bauteilbibliothek.");
        werte(
            ui,
            &mut [
                ("Innen [°C]", &mut f.inside),
                ("Außen [°C]", &mut f.outside),
            ],
        );
        ui.label(format!("Rsi {:.3} · Rse {:.3} m²K/W", f.rsi, f.rse));
        for l in &f.layers {
            ui.label(format!(
                "{} · {:.2} mm · λ {:.4} W/(mK) · μ {:.1} · ρ {:.1} kg/m³ · c {:.1} J/(kgK)",
                l.name, l.mm, l.conductivity, l.mu, l.density, l.capacity
            ));
        }
        return;
    }
    werte(
        ui,
        &mut [
            ("Innen [°C]", &mut f.inside),
            ("Außen [°C]", &mut f.outside),
            ("Rsi [m²K/W]", &mut f.rsi),
            ("Rse [m²K/W]", &mut f.rse),
        ],
    );
    let mut loeschen = None;
    let mut verschieben = None;
    let innen = f.layers.len().saturating_sub(1);
    for (i, l) in f.layers.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.collapsing(format!("{} · {} · {:.1} mm", i + 1, l.name, l.mm), |ui| {
                ui.text_edit_singleline(&mut l.name);
                if kurve(ui, &mut l.material, "Materialkurve") {
                    l.origin = None;
                    if let Some(v) = l.material.and_then(|k| hygro::CURVES.get(k)) {
                        l.mm = l.mm.max(0.1);
                        l.name = v["name"].as_str().unwrap_or("Material").into();
                        l.origin = Some(v["source"].as_str().unwrap_or_default().into());
                        for (k, x) in [
                            ("lambda_dry", &mut l.conductivity),
                            ("density", &mut l.density),
                            ("heat_capacity", &mut l.capacity),
                            ("mu", &mut l.mu),
                        ] {
                            if let Some(n) = v[k].as_f64() {
                                *x = n;
                            }
                        }
                    }
                }
                let alt = (l.conductivity, l.density, l.capacity, l.mu);
                werte(
                    ui,
                    &mut [
                        ("Dicke [mm]", &mut l.mm),
                        ("λ [W/(mK)]", &mut l.conductivity),
                        ("ρ [kg/m³]", &mut l.density),
                        ("c [J/(kgK)]", &mut l.capacity),
                        ("μ [–]", &mut l.mu),
                    ],
                );
                if alt != (l.conductivity, l.density, l.capacity, l.mu) {
                    l.material = None;
                    l.origin = None;
                }
                let mut quelle = l.origin.clone().unwrap_or_default();
                ui.label("Quelle der Schicht");
                if ui.text_edit_singleline(&mut quelle).changed() {
                    l.origin = Some(quelle);
                }
                if hygro::curve_for(l).is_none() {
                    ui.label("Passende Feuchtekurve offen");
                }
                let mut aktiv = l.finish.is_some();
                if ui.checkbox(&mut aktiv, "Oberfläche für Licht und Schall").changed() {
                    l.finish = aktiv.then(|| annahme.clone());
                }
                if let Some(q) = &mut l.finish {
                    ui.label(if i == innen {
                        "Innenseite · überschreibt Wandreflexion und Wandabsorption in allen Räumen dieser Variante."
                    } else {
                        "Gespeichert. Nur die innerste Schicht wirkt auf das Raumlicht und die Akustik."
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Quelle");
                        ui.text_edit_singleline(&mut q.source);
                        if q.source.trim().is_empty() {
                            ui.colored_label(crate::app::RED, "Quelle der Oberfläche fehlt");
                        }
                    });
                    let anteil = |ui: &mut Ui, name: &str, x: &mut f64| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(name);
                            ui.add(DragValue::new(x).speed(0.005));
                            if !(0.0..=1.).contains(x) {
                                ui.colored_label(crate::app::RED, "Wert von 0 bis 1 erforderlich");
                            }
                        });
                    };
                    anteil(ui, "Lichtreflexion", &mut q.reflectance);
                    for (hz, x) in BANDS.into_iter().zip(&mut q.alpha) {
                        anteil(ui, &format!("Absorption α · {hz} Hz"), x);
                    }
                }
                if ui.button("Entfernen").clicked() {
                    loeschen = Some(i);
                }
                if i > 0 && ui.button("Nach außen").clicked() {
                    verschieben = Some(i);
                }
            });
        });
    }
    if let Some(i) = loeschen.filter(|_| f.layers.len() > 1) {
        f.layers.remove(i);
        f.strip = f.strip.take().filter(|r| r.layer != i);
        f.extra_strips.retain(|r| r.layer != i);
        for r in f.strip.iter_mut().chain(&mut f.extra_strips) {
            if r.layer > i {
                r.layer -= 1;
            }
        }
    }
    if let Some(i) = verschieben {
        f.layers.swap(i - 1, i);
        for r in f.strip.iter_mut().chain(&mut f.extra_strips) {
            if r.layer == i {
                r.layer -= 1;
            } else if r.layer == i - 1 {
                r.layer += 1;
            }
        }
    }
    if f.layers.len() < 32 && ui.button("Schicht duplizieren").clicked() {
        if let Some(l) = f.layers.last() {
            f.layers.push(l.clone());
        }
    }
    ui.collapsing("Inhomogene Schichten", |ui| {
        if f.strip.is_none() && ui.button("Rippe ergänzen").clicked() {
            f.strip = Some(Default::default())
        }
        let mut weg = None;
        for (i, r) in f.strip.iter_mut().chain(&mut f.extra_strips).enumerate() {
            let mut nummer = r.layer + 1;
            feld(ui, "Schicht", &mut nummer, 1.);
            r.layer = nummer.clamp(1, f.layers.len()) - 1;
            werte(
                ui,
                &mut [
                    ("Anteil [0–1]", &mut r.fraction),
                    ("λ [W/(mK)]", &mut r.conductivity),
                    ("ρ [kg/m³]", &mut r.density),
                    ("c [J/(kgK)]", &mut r.capacity),
                ],
            );
            if ui.button("Rippe entfernen").clicked() {
                weg = Some(i);
            }
        }
        if let Some(i) = weg {
            if i == 0 {
                f.strip = if f.extra_strips.is_empty() {
                    None
                } else {
                    Some(f.extra_strips.remove(0))
                };
            } else {
                f.extra_strips.remove(i - 1);
            }
        }
    });
}
fn anschluesse(ui: &mut Ui, c: &mut Case, linie: &mut usize) {
    let inv = c.junctions();
    ui.checkbox(
        &mut c.bridges.active,
        "Einzelwerte je Anschlusstyp verwenden",
    );
    ui.label(format!(
        "{} Linien · {:.3} m · {} offen · belegt {:.4} W/K",
        inv.graph.lines.len(),
        inv.graph.length(),
        inv.open,
        inv.known_h
    ));
    for e in &inv.graph.issues {
        ui.label(e);
    }
    ScrollArea::vertical()
        .id_salt("linien")
        .max_height(140.)
        .show_rows(ui, 22., inv.graph.lines.len(), |ui, range| {
            for ix in range {
                let l = &inv.graph.lines[ix];
                let status = c
                    .bridges
                    .values
                    .get(&inv.keys[ix])
                    .map_or("offen".into(), |r| format!("{:.4} W/(mK)", r.psi));
                ui.selectable_value(
                    linie,
                    ix,
                    format!(
                        "{} · {} · {} · {:.3} m · {}",
                        ix + 1,
                        l.kind.name(false),
                        l.label(),
                        l.metres,
                        status
                    ),
                );
            }
        });
    if c.bridges.active {
        if let Some(key) = inv.keys.get(*linie) {
            let l = &inv.graph.lines[*linie];
            ui.label(format!(
                "{} · Geschoss {} · {} gleichartige Linien",
                l.label(),
                l.floor,
                inv.keys.iter().filter(|k| *k == key).count()
            ));
            if let Some(r) = c.bridges.values.get_mut(key) {
                feld(ui, "ψ [W/(mK)]", &mut r.psi, 0.001);
                ui.label("Quelle und Maßbezug");
                ui.text_edit_singleline(&mut r.source);
                if ui.button("Zuordnung entfernen").clicked() {
                    c.bridges.values.remove(key);
                }
            } else if ui.button("ψ für diesen Typ eingeben").clicked() {
                c.bridges.values.insert(key.clone(), Rule::default());
            }
        }
    } else {
        ui.checkbox(&mut c.fabric.edge_auto, "Länge aus Fensterumfang");
        if !c.fabric.edge_auto {
            feld(ui, "Länge [m]", &mut c.fabric.psi_length, 0.01);
        }
        feld(ui, "Pauschales ψ [W/(mK)]", &mut c.fabric.psi, 0.001);
    }
    feld(ui, "Summe χ [W/K]", &mut c.fabric.chi, 0.001);
}

fn detail(ui: &mut Ui, d: &mut Detail) {
    werte(
        ui,
        &mut [
            ("Breite [m]", &mut d.width),
            ("Höhe [m]", &mut d.height),
            ("Streifen [mm]", &mut d.strip_mm),
            ("λ Streifen [W/(mK)]", &mut d.strip_k),
            ("Anker [mm]", &mut d.anchor_mm),
            ("λ Anker [W/(mK)]", &mut d.anchor_k),
            ("Stirndämmung [mm]", &mut d.end_insulation_mm),
        ],
    );
    feld(ui, "Netzauflösung 3–72", &mut d.resolution, 1.);
    ui.checkbox(&mut d.refine, "Netz verfeinern");
    ui.checkbox(&mut d.three_d, "3D mit Punktanker");
    let mut weg = None;
    for (i, t) in d.inserts.iter_mut().enumerate() {
        ui.separator();
        ui.text_edit_singleline(&mut t.label);
        for (k, a) in ["x", "y", "z"].iter().enumerate() {
            feld(ui, &format!("{} von [mm]", a), &mut t.from_mm[k], 1.);
            feld(ui, &format!("{} bis [mm]", a), &mut t.to_mm[k], 1.);
        }
        feld(ui, "λ [W/(mK)]", &mut t.conductivity, 0.01);
        ui.checkbox(&mut t.local_3d, "Örtlicher 3D-Einsatz");
        if ui.button("Einsatz entfernen").clicked() {
            weg = Some(i);
        }
    }
    if let Some(i) = weg {
        d.inserts.remove(i);
    }
    if ui.button("Einsatz ergänzen").clicked() {
        d.inserts.push(Insert {
            label: String::new(),
            from_mm: [0.; 3],
            to_mm: [0.; 3],
            conductivity: 0.,
            local_3d: false,
        });
    }
}

fn nutzung(ui: &mut Ui, u: &mut Usage) {
    ui.checkbox(&mut u.free_floating, "Frei schwingend");
    werte(
        ui,
        &mut [
            ("Heizsoll [°C]", &mut u.heat),
            ("Kühlsoll [°C]", &mut u.cool),
            ("Start [°C]", &mut u.start_t),
            ("Anfangsfeuchte [%]", &mut u.initial_rh),
            ("Luftwechsel [1/h]", &mut u.air_change),
            ("Nachtlüftung [1/h]", &mut u.night_air),
            ("Rückgewinnung [0–1]", &mut u.recovery),
            ("Personen", &mut u.occupancy),
            ("Weitere innere Last [W/m²]", &mut u.watt_per_m2),
            ("Speichermasse [kJ/(m²K)]", &mut u.capacity),
            ("g-Wert", &mut u.gain_factor),
            ("Verschattung [0–1]", &mut u.shade),
            ("Erdreich [°C]", &mut u.ground),
        ],
    );
    ui.label("Die Belegung addiert 75 W je Person. Enthält die PLAN-Last bereits Personen, deren Wärmeanteil vor der Eingabe abziehen.");
    ui.checkbox(&mut u.summer_shade, "Verschattung nur Mai bis September");
    ui.checkbox(
        &mut u.summer_night_air,
        "Nachtlüftung nur Mai bis September",
    );
    feld(ui, "Beginn [h]", &mut u.start_hour, 1.);
    feld(ui, "Ende [h]", &mut u.end_hour, 1.);
    let mut geteilt = u.second_period.is_some();
    if ui
        .checkbox(&mut geteilt, "Zweiter Nutzungszeitraum")
        .changed()
    {
        u.second_period = geteilt.then_some([u.end_hour.min(23), 24]);
    }
    if let Some([a, b]) = &mut u.second_period {
        feld(ui, "Beginn 2 [h]", a, 1.);
        feld(ui, "Ende 2 [h]", b, 1.);
    }
    for (name, q) in [
        ("Heizleistung", &mut u.max_heat_w),
        ("Kühlleistung", &mut u.max_cool_w),
    ] {
        let mut begrenzt = q.is_some();
        if ui
            .checkbox(&mut begrenzt, format!("{name} begrenzen"))
            .changed()
        {
            *q = begrenzt.then_some(0.);
        }
        if let Some(w) = q {
            feld(ui, "Verfügbar [W]", w, 10.);
        }
    }
}

fn schall(ui: &mut Ui, a: &mut Acoustics, fehler: &mut String, gebunden: bool) {
    if ui.button("Oktavdaten aus CSV einlesen …").clicked() {
        if let Some(datei) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .pick_file()
        {
            *fehler = match bp::store::read(&datei, 1).and_then(|b| a.import_bands(&b)) {
                Ok(()) => String::new(),
                Err(e) => format!("{e:#}"),
            };
        }
    }
    let vorher = bp::store::fingerprint(&a);
    if !a.data_hash.is_empty() {
        ui.label(format!(
            "{} · {}",
            a.data_hash,
            if a.changed {
                "manuell geändert"
            } else {
                "importiert"
            }
        ));
    }
    ui.label("Vorliegende Produktdaten · fehlende Reihen bleiben offen");
    ui.horizontal_wrapped(|ui| {
        for (v, t) in a.present.iter_mut().zip([
            "Glas",
            "Wand",
            "Trittschall",
            "Anlage",
            "Außen",
            "Flanken",
            "Körperschall",
        ]) {
            ui.checkbox(v, t);
        }
    });
    ui.label("Quelle der Oktavdaten");
    ui.text_edit_singleline(&mut a.provenance);
    let mut flank = a.flank.is_some();
    if ui.checkbox(&mut flank, "Flanken je Oktave").changed() {
        a.flank = flank.then_some([a.flank_db; 7]);
    }
    ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("oktaven").striped(true).show(ui, |ui| {
            ui.label("Frequenz [Hz]");
            for hz in BANDS {
                ui.label(hz.to_string());
            }
            ui.end_row();
            for (name, reihe) in [
                ("α Wand", &mut a.absorption),
                ("α Decke", &mut a.ceiling),
                ("α Boden", &mut a.floor),
                ("Verglasung [dB]", &mut a.glazing),
                ("Trennwand [dB]", &mut a.partition),
                ("Trittschall [dB]", &mut a.impact),
                ("Anlage [dB]", &mut a.power),
                ("Außen [dB]", &mut a.outside),
                ("Körperschall [dB]", &mut a.structure),
            ] {
                if name == "α Wand" && gebunden {
                    continue;
                }
                ui.label(name);
                for v in reihe {
                    ui.add(DragValue::new(v).speed(0.01));
                }
                ui.end_row();
            }
            if let Some(werte) = &mut a.flank {
                ui.label("Flanke [dB]");
                for v in werte {
                    ui.add(DragValue::new(v).speed(0.1));
                }
                ui.end_row();
            }
        });
    });
    werte(
        ui,
        &mut [
            ("Flanke [dB]", &mut a.flank_db),
            ("Bodenbelag [dB]", &mut a.flooring_db),
            ("Schalldämpfer [dB]", &mut a.silencer_db),
            ("Vorsatzschale [dB]", &mut a.lining_db),
            ("Glas [dB]", &mut a.glass_db),
            ("Deckenanteil", &mut a.ceiling_fraction),
            ("Zielnachhall [s]", &mut a.target_s),
        ],
    );
    for (i, v) in a.path_delta.iter_mut().enumerate() {
        feld(ui, &format!("Korrektur Weg {} [dB]", i + 1), v, 0.1);
    }
    for (i, k) in ["x", "y", "z"].iter().enumerate() {
        feld(ui, &format!("Sender {k} [m]"), &mut a.source[i], 0.01);
        feld(ui, &format!("Empfänger {k} [m]"), &mut a.receiver[i], 0.01);
    }
    feld(ui, "Strahlen", &mut a.rays, 10.);
    if vorher != bp::store::fingerprint(&a) {
        a.changed = true;
    }
}

fn feuchte(ui: &mut Ui, c: &mut Case, anschluss: bool) {
    let m = &mut c.moisture;
    werte(
        ui,
        &mut [
            ("Start [% r. F.]", &mut m.initial_rh),
            ("Start [°C]", &mut m.initial_t),
            ("Raum [% r. F.]", &mut m.room_rh),
            ("Azimut [°]", &mut m.azimuth),
            ("Exposition", &mut m.exposure),
            ("Deposition", &mut m.deposition),
            ("Rückhalt", &mut m.retained),
            ("Zeitschritt [min]", &mut m.step_min),
        ],
    );
    for (name, v) in [
        ("Erste Stunde", &mut m.period_start),
        ("Zeitraum [h]", &mut m.hours),
        ("Ausgabeintervall [h]", &mut m.output_hours),
        ("Netz x", &mut m.nx),
        ("Netz y", &mut m.ny),
        ("Netz z", &mut m.nz),
    ] {
        feld(ui, name, v, 1.);
    }
    ui.checkbox(&mut m.three_d, "3D");
    ui.checkbox(&mut m.gravity, "Schwerkraft");
    ui.checkbox(&mut m.cut, "Ausschnitt");
    if anschluss {
        let a = c.ham_details.get_or_insert_with(Default::default);
        ui.checkbox(&mut a.windows, "Fenster");
        ui.checkbox(&mut a.doors, "Türen");
        ui.checkbox(&mut a.base, "Sockel");
        ui.checkbox(&mut a.cantilever, "Auskragung");
        werte(
            ui,
            &mut [
                ("Einbaulage [m]", &mut a.offset),
                ("Tiefe [m]", &mut a.depth),
                ("Ansicht [m]", &mut a.sight),
                ("Erdreich [°C]", &mut a.ground_t),
                ("Erdreich [%]", &mut a.ground_rh),
            ],
        );
        let mut rahmen = Some(a.frame);
        if kurve(ui, &mut rahmen, "Rahmen") {
            a.frame = rahmen.unwrap_or(999);
        }
        kurve(ui, &mut a.gap_curve, "Fuge");
        kurve(ui, &mut a.seal_curve, "Dichtung");
        for produkt in joint_hygro::PRODUCTS.iter() {
            let mut an = a.products.contains(&produkt.id);
            if ui
                .checkbox(&mut an, &produkt.name)
                .on_hover_text(produkt.description(Lang::De))
                .changed()
            {
                a.products.retain(|v| v != &produkt.id);
                if an {
                    a.products.push(produkt.id.clone());
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Auswahl {
    pub land: super::land::Arbeit,
    pub filter: String,
    pub ziele: [std::collections::BTreeSet<String>; 2],
}

pub(super) fn profil(
    c: &mut Case,
    z: usize,
    ziele: &std::collections::BTreeSet<String>,
    schutz: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if !schutz.is_disjoint(ziele) {
        return Err("Geschützte Ausnahme in der Auswahl. Auswahl prüfen.".into());
    }
    let raum = c.model.zones.get(z).ok_or("Quellraum fehlt")?;
    let u = c.usage_for(raum).clone();
    if ziele
        .iter()
        .any(|id| !c.model.zones.iter().any(|a| &a.id == id))
    {
        return Err("Raumliste geändert. Bitte neu auswählen.".into());
    }
    for id in ziele {
        c.per_zone.insert(id.clone(), u.clone());
    }
    Ok(())
}

pub(super) fn formular(
    ui: &mut Ui,
    d: &mut Daten,
    v: usize,
    auswahl: &mut Auswahl,
    linie: &mut usize,
    kennwert: &mut String,
    fehler: &mut String,
) {
    if v == 9 {
        ui.horizontal_wrapped(|ui| {
            ui.label("Lokale Vorlage · ProCasaClima 1.3.7");
            if ui.button("Vorlage wählen …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("XLSM", &["xlsm"])
                    .pick_file()
                {
                    if d.vorlage.as_deref() != Some(path.as_path())
                        || auswahl.land.dateien.buch.is_none()
                    {
                        d.vorlage = Some(path);
                        d.pruefung.vorlage = None;
                        auswahl.land.dateien = Default::default();
                    }
                }
            }
            if let Some(path) = &d.vorlage {
                ui.label(path.file_name().unwrap_or_default().to_string_lossy());
            }
        });
        auswahl.land.fach(ui, d);
    }
    let s = &mut d.studie;
    let (i, z) = (s.selected, s.zone);
    if v == 9 {
        auswahl.land.zeigen(ui, s);
    }
    if matches!(v, 2 | 3 | 5 | 7 | 8 | 9 | 12) {
        ui.collapsing("Standort und Wetter", |ui| ort(ui, &mut s.project, fehler));
    }
    let c = &mut s.project.cases[i];
    ui.horizontal_wrapped(|ui| {
        ui.label("Variante");
        ui.text_edit_singleline(&mut c.name);
    });
    if matches!(v, 0..=8 | 12 | 13) {
        ui.collapsing("Schichten und Randbedingungen", |ui| schichten(ui, c));
        ui.collapsing("Wandbibliothek und Produktdaten", |ui| {
            bibliothek(ui, c, s.lang, fehler)
        });
    }
    if matches!(v, 6 | 13) {
        super::gutachten::formular(ui, c, &mut d.stand.gutachten[i], s.lang, fehler);
    }
    if matches!(v, 0 | 2 | 8) {
        let f = &mut c.fabric;
        ui.strong("U-Werte ohne Einzelzuordnung [W/(m²K)]");
        werte(
            ui,
            &mut [
                ("Fenster", &mut f.uw),
                ("Verglasung", &mut f.ug),
                ("Tür", &mut f.door_u),
                ("Boden", &mut f.floor_u),
                ("Dach", &mut f.roof_u),
            ],
        );
        ui.collapsing("Anschlüsse und Wärmebrücken", |ui| {
            anschluesse(ui, c, linie)
        });
    }
    if matches!(v, 2 | 3 | 12) {
        ui.collapsing("Modellverschattung und Umgebung", |ui| umgebung(ui, c));
    }
    if matches!(v, 3 | 4 | 12) {
        if let Some(q) = c.finish() {
            ui.label(format!(
                "Innere Oberfläche · {} · {} · Wandwerte im Raumprofil sind inaktiv",
                c.fabric.layers.last().map_or("", |l| l.name.as_str()),
                q.source
            ));
            if q.source.trim().is_empty() {
                ui.colored_label(
                    crate::app::RED,
                    "Quelle unter Schichten und Randbedingungen ergänzen.",
                );
            }
            if v == 4 {
                ui.horizontal_wrapped(|ui| {
                    for (hz, x) in BANDS.into_iter().zip(q.alpha) {
                        ui.label(format!("{hz} Hz · α {}", s.lang.num(x, 3)));
                    }
                });
            } else {
                ui.label(format!("Lichtreflexion {}", s.lang.num(q.reflectance, 3)));
            }
        }
    }
    if v == 3 {
        ui.collapsing("Kunstlicht und Regelung", |ui| beleuchtung(ui, c, z));
    }
    match v {
        0 => {
            ui.label("Einzelzuordnung im PLAN-Bauteilkatalog. Ein Materialwechsel macht betroffene Eingaben und Ergebnisse prüfpflichtig.");
        }
        1 => {
            ui.label("Eigenständiger Detailschnitt. ψ und χ vor der Zuordnung am Modell prüfen.");
            detail(ui, &mut c.detail);
        }
        2 => {
            let r = &c.model.zones[z];
            ui.strong(&r.name);
            let u = c
                .per_zone
                .entry(r.id.clone())
                .or_insert_with(|| c.usage.clone());
            let vorher = bp::store::fingerprint(u);
            nutzung(ui, u);
            let schutz = &mut d.stand.schutz[i];
            if vorher != bp::store::fingerprint(u) {
                schutz.insert(r.id.clone());
            }
            let mut fest = schutz.contains(&r.id);
            if ui
                .checkbox(&mut fest, "Manuelle Ausnahme bei Gruppenänderung schützen")
                .changed()
            {
                if fest {
                    schutz.insert(r.id.clone());
                } else {
                    schutz.remove(&r.id);
                }
            }
            for w in c
                .transfers
                .iter()
                .filter(|w| w.from == r.id || w.to == r.id)
            {
                ui.label(format!(
                    "Überströmung {} → {} · {:.2} m³/h · {}",
                    w.from, w.to, w.m3_h, w.source
                ));
            }
            ui.collapsing("Nutzungsprofil auf weitere Räume übertragen",|ui|{
                ui.label("Ersetzt das vollständige Profil der markierten Räume in dieser Variante, einschließlich Sollwerten, Lasten, Luftwechsel und Leistungsgrenzen. Nicht markierte Ausnahmen bleiben erhalten.");
                let ziele=&mut auswahl.ziele[i];
                let m=&c.model;
                ziele.remove(&m.zones[z].id);
                ziele.retain(|id|!schutz.contains(id));
                ui.horizontal_wrapped(|ui|{
                    ui.label("Raum oder Nutzung");
                    ui.text_edit_singleline(&mut auswahl.filter);
                    if ui.button("Auswahl leeren").clicked(){ziele.clear();}
                });
                let suche=auswahl.filter.trim().to_lowercase();
                ScrollArea::vertical().id_salt("ziele").max_height(180.).show(ui,|ui|{
                    for (j,a) in m.zones.iter().enumerate(){
                        let text=format!("{} · {} · {}",a.id,a.name,a.usage);
                        if j==z || !text.to_lowercase().contains(&suche){continue}
                        if schutz.contains(&a.id){ui.weak(format!("{text} · geschützt"));continue;}
                        let mut aktiv=ziele.contains(&a.id);
                        if ui.checkbox(&mut aktiv,text).changed(){
                            if aktiv {ziele.insert(a.id.clone());}else{ziele.remove(&a.id);}
                        }
                    }
                });
                if ui.add_enabled(!ziele.is_empty(),egui::Button::new(format!("Profil für {} Räume im Entwurf setzen",ziele.len()))).clicked(){
                    match profil(c,z,ziele,schutz){Ok(())=>ziele.clear(),Err(e)=>*fehler=e}
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Schritte pro Stunde");
                for n in [1, 2, 4, 8] {
                    ui.selectable_value(&mut c.energy_steps, n, n.to_string());
                }
            });
        }
        3 | 12 => {
            let gebunden = c.finish().is_some();
            let a = &mut c.optics;
            if !gebunden {
                feld(ui, "Reflexion Wand", &mut a.wall, 0.005);
            }
            feld(ui, "Tag im Jahr", &mut a.day, 1.);
            werte(
                ui,
                &mut [
                    ("Ortszeit [h]", &mut a.hour),
                    ("Himmel [lx]", &mut a.sky_lux),
                    ("Sonne [lx]", &mut a.sun_lux),
                    ("Transmission", &mut a.transmittance),
                    ("Decke", &mut a.ceiling),
                    ("Boden", &mut a.floor),
                    ("Nutzebene [m]", &mut a.workplane),
                ],
            );
            feld(ui, "Raster", &mut a.resolution, 1.);
            feld(ui, "Reflexionen", &mut a.bounces, 1.);
            feld(ui, "Strahlen", &mut a.rays, 1.);
            let u = c
                .per_zone
                .entry(c.model.zones[z].id.clone())
                .or_insert_with(|| c.usage.clone());
            feld(ui, "Verschattung [0–1]", &mut u.shade, 0.01);
        }
        4 => {
            ui.collapsing("Verbindungen zu Nachbarräumen und Fassade", |ui| {
                wege(ui, c, z)
            });
            let gebunden = c.finish().is_some();
            schall(ui, &mut c.sound, fehler, gebunden)
        }
        5 | 7 => {
            feuchte(ui, c, v == 7);
            ui.collapsing("Detailschnitt", |ui| detail(ui, &mut c.detail));
        }
        6 => {
            let a = bp::expertise::Assembly::from_case(c);
            let g = d.stand.glaser[i].get_or_insert_with(
                || serde_json::json!({"klima":a.climate,"monat":a.month,"rippe":false}),
            );
            let mut monat = g["monat"].as_u64().unwrap_or(1);
            feld(ui, "Monat 1–12", &mut monat, 1.);
            g["monat"] = monat.into();
            for (k, t) in [
                ("ti", "Innen [°C]"),
                ("te", "Außen [°C]"),
                ("rh_i", "Innen [%]"),
                ("rh_e", "Außen [%]"),
            ] {
                let mut n = g["klima"][k].as_f64().unwrap_or_default();
                feld(ui, t, &mut n, 0.1);
                g["klima"][k] = n.into();
            }
            let mut rippe = g["rippe"].as_bool().unwrap_or(false);
            ui.checkbox(&mut rippe, "Rippenpfad");
            if !(1..=12).contains(&monat) {
                ui.colored_label(crate::app::RED, "Monat von 1 bis 12 angeben.");
            }
            if rippe
                && super::gutachten::aus(c, &d.stand.gutachten[i])
                    .is_ok_and(|f| f.assembly.fraction() == 0.)
            {
                ui.colored_label(crate::app::RED, "Kein Rippenpfad im Aufbau.");
            }
            g["rippe"] = rippe.into();
        }
        10 => super::schnitt::formular(ui, c, &mut d.stand.fem[i], fehler),
        11 => {
            ui.label("Einzelner Detailschnitt nach dem zugeordneten Aufbau. Die Berechnung ändert keine Kennwerte der Hülle.");
            let inv = c.junctions();
            let sel = &mut d.stand.linie[i];
            ScrollArea::vertical()
                .id_salt("detail_liste")
                .max_height(240.)
                .show_rows(ui, 22., inv.graph.lines.len(), |ui, range| {
                    for k in range {
                        let l = &inv.graph.lines[k];
                        ui.selectable_value(
                            sel,
                            Some(bp::store::fingerprint(l)),
                            format!(
                                "{} · {} · {} · {:.3} m",
                                k + 1,
                                l.kind.name(false),
                                l.label(),
                                l.metres
                            ),
                        );
                    }
                });
        }
        13 => d.stand.klima[i].formular(ui, fehler, s.project.site.lat, s.project.site.lon),
        8 | 9 => klimahaus(ui, c, v, &mut d.vorlage, kennwert, fehler),
        _ => {}
    }
    if !fehler.is_empty() {
        ui.colored_label(crate::app::RED, fehler.as_str());
    }
}

fn energietraeger(ui: &mut Ui, a: &mut bp::klimahaus::balance::Carrier) {
    ui.text_edit_singleline(&mut a.name);
    werte(
        ui,
        &mut [
            (
                "Primärenergie nicht erneuerbar",
                &mut a.primary_nonrenewable,
            ),
            ("Erneuerbar", &mut a.primary_renewable),
            ("CO₂ [kg/kWh]", &mut a.co2_kg_kwh),
            ("Fossil vor Ort [kg/kWh]", &mut a.local_fossil_kg_kwh),
            ("Preis [€/kWh]", &mut a.price_eur_kwh),
        ],
    );
}
fn traeger() -> bp::klimahaus::balance::Carrier {
    bp::klimahaus::balance::Carrier {
        name: String::new(),
        primary_nonrenewable: 0.,
        primary_renewable: 0.,
        co2_kg_kwh: 0.,
        local_fossil_kg_kwh: 0.,
        price_eur_kwh: 0.,
    }
}
fn monate(ui: &mut Ui, titel: &str, reihe: &mut [f64; 12]) {
    ui.collapsing(titel, |ui| {
        for (i, v) in reihe.iter_mut().enumerate() {
            feld(ui, &format!("Monat {}", i + 1), v, 0.1);
        }
    });
}
fn klimahaus(
    ui: &mut Ui,
    c: &mut Case,
    v: usize,
    _vorlage: &mut Option<PathBuf>,
    _kennwert: &mut String,
    fehler: &mut String,
) {
    use bp::klimahaus::balance::*;
    if v == 9 {
        let a = c.kh_static.get_or_insert_with(Default::default);
        ui.checkbox(&mut a.north_confirmed, "Nordrichtung geprüft");
        ui.checkbox(&mut a.surfaces_confirmed, "Bezugsflächen geprüft");
        return;
    }
    if ui.button("Bilanzdaten laden …").clicked() {
        if let Some(pfad) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            match std::fs::read(pfad)
                .map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice::<Input>(&b).map_err(|e| e.to_string()))
            {
                Ok(v) => {
                    c.kh = Some(v);
                    fehler.clear();
                }
                Err(e) => *fehler = e,
            }
        }
    }
    if c.kh.is_none() && ui.button("Monatsbilanz anlegen").clicked() {
        c.kh = Some(Input {
            version: 1,
            source: String::new(),
            heating_degree_days: 0.,
            reference_degree_days: 0.,
            reference_heat_kwh_m2: None,
            gross_volume_m3: 0.,
            loss_area_m2: 0.,
            use_type: Use::Residential,
            hot_water_kwh: [0.; 12],
            dehumidification_kwh: [0.; 12],
            lighting_kwh: [0.; 12],
            auxiliary_kwh: [0.; 12],
            solar_thermal_kwh: [0.; 12],
            pv_kwh: [0.; 12],
            pv_self_use_limit_kwh: [0.; 12],
            grid: traeger(),
            generators: vec![],
            economy: None,
            nature: None,
        });
    }
    let Some(a) = &mut c.kh else { return };
    ui.label("Quelle der Monatswerte · alle Nullwerte prüfen");
    ui.text_edit_singleline(&mut a.source);
    ui.horizontal_wrapped(|ui| {
        for (name, t) in [
            ("Wohnen", Use::Residential),
            ("Nichtwohnen", Use::NonResidential),
            ("Hotel", Use::Hotel),
        ] {
            if ui
                .selectable_label(
                    std::mem::discriminant(&a.use_type) == std::mem::discriminant(&t),
                    name,
                )
                .clicked()
            {
                a.use_type = t;
            }
        }
    });
    werte(
        ui,
        &mut [
            ("Heizgradtage [Kd]", &mut a.heating_degree_days),
            ("Referenz [Kd]", &mut a.reference_degree_days),
            ("Bruttovolumen [m³]", &mut a.gross_volume_m3),
            ("Verlustfläche [m²]", &mut a.loss_area_m2),
        ],
    );
    let mut referenz = a.reference_heat_kwh_m2.is_some();
    if ui.checkbox(&mut referenz, "Referenzbedarf").changed() {
        a.reference_heat_kwh_m2 = referenz.then_some(0.);
    }
    if let Some(w) = &mut a.reference_heat_kwh_m2 {
        feld(ui, "Referenz [kWh/m²]", w, 0.1);
    }
    for (name, r) in [
        ("Warmwasser [kWh]", &mut a.hot_water_kwh),
        ("Entfeuchtung [kWh]", &mut a.dehumidification_kwh),
        ("Licht [kWh]", &mut a.lighting_kwh),
        ("Hilfsenergie [kWh]", &mut a.auxiliary_kwh),
        ("Solarthermie [kWh]", &mut a.solar_thermal_kwh),
        ("PV [kWh]", &mut a.pv_kwh),
        ("Eigenverbrauch max. [kWh]", &mut a.pv_self_use_limit_kwh),
    ] {
        monate(ui, name, r);
    }
    ui.collapsing("Stromnetz", |ui| energietraeger(ui, &mut a.grid));
    for (name, service) in [
        ("Heizung", Service::Heating),
        ("Kühlung", Service::Cooling),
        ("Warmwasser", Service::HotWater),
    ] {
        if ui.button(format!("{name} ergänzen")).clicked() {
            a.generators.push(Generator {
                name: name.into(),
                service,
                share: 1.,
                efficiency: [0.; 12],
                delivery: 0.,
                distribution: 0.,
                regulation: 0.,
                storage_loss_kwh: [0.; 12],
                fuel: None,
            });
        }
    }
    let mut weg = None;
    for (i, g) in a.generators.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.text_edit_singleline(&mut g.name);
            werte(
                ui,
                &mut [
                    ("Anteil", &mut g.share),
                    ("Übergabe", &mut g.delivery),
                    ("Verteilung", &mut g.distribution),
                    ("Regelung", &mut g.regulation),
                ],
            );
            monate(ui, "Wirkungsgrad oder Leistungszahl", &mut g.efficiency);
            monate(ui, "Speicherverluste [kWh]", &mut g.storage_loss_kwh);
            let mut eigen = g.fuel.is_some();
            if ui.checkbox(&mut eigen, "Eigener Energieträger").changed() {
                g.fuel = eigen.then(traeger);
            }
            if let Some(f) = &mut g.fuel {
                energietraeger(ui, f);
            }
            if ui.button("Erzeuger entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        a.generators.remove(i);
    }
    let mut natur = a.nature.is_some();
    if ui.checkbox(&mut natur, "KlimaHaus Nature").changed() {
        a.nature = natur.then_some(Nature {
            icc: None,
            water_percent: None,
        });
    }
    if let Some(n) = &mut a.nature {
        for (titel, v) in [("ICC", &mut n.icc), ("Wasser [%]", &mut n.water_percent)] {
            let mut belegt = v.is_some();
            if ui.checkbox(&mut belegt, titel).changed() {
                *v = belegt.then_some(0.);
            }
            if let Some(w) = v {
                feld(ui, titel, w, 0.1);
            }
        }
    }
    let mut kosten = a.economy.is_some();
    if ui.checkbox(&mut kosten, "Wirtschaftlichkeit").changed() {
        a.economy = kosten.then_some(Economy {
            investment_eur: 0.,
            grant_eur: 0.,
            yearly_maintenance_eur: 0.,
            baseline_energy_eur: 0.,
            baseline_maintenance_eur: 0.,
            discount: 0.,
            escalation: 0.,
            years: 1,
            replacements_eur: vec![0.],
        });
    }
    if let Some(k) = &mut a.economy {
        werte(
            ui,
            &mut [
                ("Investition [€]", &mut k.investment_eur),
                ("Förderung [€]", &mut k.grant_eur),
                ("Wartung [€/a]", &mut k.yearly_maintenance_eur),
                ("Bestand Energie [€/a]", &mut k.baseline_energy_eur),
                ("Bestand Wartung [€/a]", &mut k.baseline_maintenance_eur),
                ("Diskontsatz", &mut k.discount),
                ("Preissteigerung", &mut k.escalation),
            ],
        );
        feld(ui, "Jahre", &mut k.years, 1.);
        k.years = k.years.clamp(1, 100);
        k.replacements_eur.resize(k.years, 0.);
        for (i, v) in k.replacements_eur.iter_mut().enumerate() {
            feld(ui, &format!("Ersatz Jahr {} [€]", i + 1), v, 1.);
        }
    }
}

fn umgebung(ui: &mut Ui, c: &mut Case) {
    ui.label("Zusätzliche vertikale Hindernisse in Modellkoordinaten, x nach rechts und y nach oben. Der Stundenlauf prüft den Direktanteil an 16 Punkten pro Fenster. Der Lichtlauf prüft einzelne Strahlen. Die pauschale Verschattung muss dabei null sein.");
    ui.checkbox(
        &mut c.scene.geometric,
        "Geometrische Verschattung im Stundenlauf und zusätzliche Hindernisse im Lichtlauf",
    );
    if !c.scene.geometric {
        return;
    }
    let mut weg = None;
    for (i, s) in c.scene.screens.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.strong(format!("Schirm {}", i + 1));
            ui.label("Objekt und Quelle");
            ui.text_edit_singleline(&mut s.source);
            for (p, n) in [(&mut s.a, "Start"), (&mut s.b, "Ende")] {
                feld(ui, &format!("{n} x [m]"), &mut p[0], 0.01);
                feld(ui, &format!("{n} y [m]"), &mut p[1], 0.01);
            }
            feld(ui, "Unterkante [m]", &mut s.bottom, 0.01);
            feld(ui, "Oberkante [m]", &mut s.top, 0.01);
            if ui.button("Schirm entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        c.scene.screens.remove(i);
    }
    if ui.button("Schirm ergänzen").clicked() {
        c.scene.screens.push(Default::default());
    }
}
fn beleuchtung(ui: &mut Ui, c: &mut Case, z: usize) {
    let zone = &c.model.zones[z];
    let key = zone.id.clone();
    ui.label("Direktes Licht nach unten strahlender Lambert-Leuchten. Proportionale Dimmung auf den Mittelwert der Nutzebene. Position relativ zu Raumrechteck und Raumhöhe.");
    let mut an = c.scene.lighting.contains_key(&key);
    if ui.checkbox(&mut an, "Leuchten berücksichtigen").changed() {
        if an {
            c.scene.lighting.entry(key.clone()).or_default();
        } else {
            c.scene.lighting.remove(&key);
        }
    }
    let Some(set) = c.scene.lighting.get_mut(&key) else {
        return;
    };
    let mut regel = set.target_lux.is_some();
    if ui.checkbox(&mut regel, "Nach Tageslicht dimmen").changed() {
        set.target_lux = regel.then_some(0.);
    }
    if let Some(x) = &mut set.target_lux {
        feld(ui, "Sollwert [lx]", x, 1.);
    }
    let mut weg = None;
    for (i, l) in set.lamps.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.label(format!("Leuchte {} · Typ und Quelle", i + 1));
            ui.text_edit_singleline(&mut l.source);
            for (v, t) in l.position.iter_mut().zip(["x", "y", "z"]) {
                feld(ui, &format!("{t} [0–1]"), v, 0.01);
            }
            feld(ui, "Lichtstrom [lm]", &mut l.lm, 10.);
            feld(ui, "Leistung [W]", &mut l.watts, 0.1);
            feld(ui, "Wartungsfaktor", &mut l.maintenance, 0.01);
            if ui.button("Leuchte entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        set.lamps.remove(i);
    }
    if ui.button("Leuchte ergänzen").clicked() {
        set.lamps.push(Default::default());
    }
}
fn wege(ui: &mut Ui, c: &mut Case, z: usize) {
    let labels = c.model.deck_labels();
    let rooms = &c.model.zones;
    let receiver = &rooms[z].id;
    let room_name = |id: &str| {
        rooms
            .iter()
            .find(|r| r.id == id)
            .map_or("Neu zuordnen", |r| r.name.as_str())
    };
    ui.collapsing("Flanken und Umwege für einzelne Raumpaare", |ui| {
        ui.label("Einzeln gemessene oder berechnete Pegeldifferenz D = L₁ − L₂ je Weg. Nur unabhängige Beiträge eingeben, ohne Direktweg und ohne pauschale Flanken. Fehlende Oktaven bleiben offen.");
        if ui.button("Indirekten Weg hinzufügen").clicked() {
            c.bypasses.push(bp::engine::acoustic::Bypass { receiver:receiver.clone(), ..Default::default() });
        }
        let mut remove = None;
        for (i,q) in c.bypasses.iter_mut().enumerate() {
            if &q.receiver!=receiver && rooms.iter().any(|r|r.id==q.receiver) {continue}
            ui.push_id(i,|ui|{
                ui.separator();
                ui.label("Empfangsraum");
                ComboBox::from_id_salt("receiver").selected_text(room_name(&q.receiver)).show_ui(ui,|ui|{
                    for r in rooms {ui.selectable_value(&mut q.receiver,r.id.clone(),&r.name);}
                });
                ui.label("Quelle des Schalls");
                ComboBox::from_id_salt("sender").selected_text(q.sender.as_deref().map_or("Außen",room_name)).show_ui(ui,|ui|{
                    ui.selectable_value(&mut q.sender,None,"Außen");
                    for r in rooms.iter().filter(|r|r.id!=q.receiver) {
                        ui.selectable_value(&mut q.sender,Some(r.id.clone()),&r.name);
                    }
                });
                ui.label("Weg und beteiligte Bauteile");
                ui.text_edit_singleline(&mut q.route);
                ui.label("Datenquelle und Ausgabe");
                ui.text_edit_singleline(&mut q.source);
                for (hz,band) in BANDS.iter().zip(&mut q.difference_db) {
                    ui.horizontal(|ui|{
                        let mut known=band.is_some();
                        if ui.checkbox(&mut known,format!("{hz} Hz")).changed(){*band=known.then_some(0.);}
                        if let Some(v)=band {feld(ui,"D [dB]",v,0.1);}
                    });
                }
                if ui.button("Weg entfernen").clicked(){remove=Some(i);}
            });
        }
        if let Some(i)=remove{c.bypasses.remove(i);}
    });
    let kontakte = match bp::engine::acoustic::contacts(c, z) {
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(crate::app::RED, e.to_string());
            return;
        }
    };
    let mut seen = std::collections::BTreeSet::new();
    for q in kontakte {
        if !seen.insert(q.key.clone()) {
            continue;
        }
        let typ = if q.vertical {
            "Decke"
        } else {
            "Wand oder Öffnung"
        };
        let name = q
            .sender
            .as_ref()
            .and_then(|id| c.model.zones.iter().find(|r| &r.id == id))
            .map_or("Außen", |z| z.name.as_str());
        ui.push_id(&q.key, |ui| {
            ui.label(format!(
                "{typ} · {} · {name}",
                labels.get(&q.key).unwrap_or(&q.key)
            ))
            .on_hover_text(&q.key);
            if c.parts.get(&q.key).is_some_and(|s| s.part.r_db.is_some()) {
                ui.label(format!("Bauteilbibliothek · {}", q.source));
                return;
            }
            let mut eigen = c.sound_paths.contains_key(&q.key);
            if ui
                .checkbox(&mut eigen, "Eigenes Schalldämmmaß je Oktave")
                .changed()
            {
                if eigen {
                    c.sound_paths.insert(q.key.clone(), Default::default());
                } else {
                    c.sound_paths.remove(&q.key);
                }
            }
            if let Some(v) = c.sound_paths.get_mut(&q.key) {
                ui.label("Quelle und Ausgabe");
                ui.text_edit_singleline(&mut v.source);
                for (hz, r) in BANDS.iter().zip(&mut v.r_db) {
                    feld(ui, &format!("R bei {hz} Hz [dB]"), r, 0.1);
                }
            } else if q.r_db.is_none() {
                ui.label("Spektrum offen");
            }
        });
    }
}
