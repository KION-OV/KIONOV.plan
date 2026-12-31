use super::daten::Daten;
use super::huelldaten::{Bindungen, Planwerte};
mod anschluss;
pub(super) mod schallweg;
pub(super) use anschluss::hinweis as schnittgrenze;
use bp::{
    engine::{hygro, joint_hygro},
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
    let offen = super::fenster::breite_offen(d, *breite);
    let sp = d.studie.lang;
    let s = &mut d.studie;
    let m = &s.project.cases[s.selected].model;
    let z = &m.zones[s.zone];
    let mut neu = None;
    if vorschau {
        ui.heading(sp.t("Änderung im Entwurf", "Modifica in bozza"));
        ui.strong(&d.vorher.bezug).on_hover_text(&d.vorher.token);
        for f in &d.vorher.folgen {
            let (vor, nach) = f.werte(s.lang);
            ui.label(format!("{}   {vor} → {nach}", f.titel));
        }
        ui.label(sp.t("Sturz und Schwelle prüfen. Die Vorschau enthält keine statische Freigabe.","Verificare architrave e soglia. L’anteprima non costituisce un’approvazione strutturale."));
        ui.separator();
    }
    ui.heading(&z.name);
    ui.label(fachtext!(
        sp,
        "{} {} m² · Höhe {} m · Luftvolumen {} m³",
        "{} {} m² · altezza {} m · volume d’aria {} m³",
        if d.schaechte.iter().any(|a| a.schluessel == z.id) {
            sp.t("Bezugsfläche", "Superficie di riferimento")
        } else {
            sp.t("Bodenfläche", "Superficie del pavimento")
        },
        s.lang.num(z.area, 4),
        s.lang.num(z.height, 3),
        s.lang.num(z.volume, 4)
    ))
    .on_hover_text(&z.id);
    if d.schaechte.iter().any(|a| a.schluessel == z.id) {
        let mut boden = z.area;
        for a in d.schaechte.iter().filter(|a| a.schluessel == z.id) {
            let wo = match (a.unten, a.oben) {
                (Some(_), Some(_)) => sp.t("Boden und Decke", "pavimento e soffitto"),
                (Some(_), None) => sp.t("Boden", "pavimento"),
                _ if a.grube.is_some() => sp.t("Grube und Decke", "fossa e soffitto"),
                _ => sp.t("Decke", "soffitto"),
            };
            boden -= a.bodenloch();
            if let Some(tiefe) = a.grube {
                ui.small(fachtext!(sp, "Grubentiefe {} m · Hülle in der Bodenebene bilanziert.", "Profondità fossa {} m · involucro riferito al piano del pavimento.", sp.num(tiefe, 2)));
            }
            ui.label(fachtext!(sp,
                "SC-{:02} · Öffnung {} m² · {wo} · Schachtwand {} m³",
                "SC-{:02} · apertura {} m² · {wo} · parete del vano {} m³",
                a.schacht, sp.num(a.flaeche, 4), sp.num(a.wand, 4)
            ));
        }
        ui.small(fachtext!(sp,
            "Boden nach Schachtabzug {} m². Die Raumprofile beziehen sich auf das Raumbuch. Kein automatischer Luftstrom. Grube und Überfahrt außerhalb der lichten Höhe sind nicht bilanziert.",
            "Pavimento al netto delle aperture del vano {} m². I profili usano la superficie del registro locali. Nessun flusso d’aria automatico. Fossa ed extracorsa oltre l’altezza netta sono escluse.",
            sp.num(boden.max(0.), 4)
        ));
    }
    for f in m.partitions.iter().filter(|f| f.from == s.zone) {
        ui.label(fachtext!(
            sp,
            "W{} · Innenwand im Raum · {} m · beidseitig wirksam für Licht und Schall",
            "W{} · parete interna · {} m · entrambe le facce incidono su luce e acustica",
            f.wall,
            s.lang.num(f.length(), 3)
        ))
        .on_hover_text(&f.token);
    }
    let mut faces: Vec<_> = m.faces.iter().filter(|f| f.from == s.zone).collect();
    faces.sort_by_key(|f| !f.openings.iter().any(|o| Some(o.id) == s.opening));
    for f in faces {
        ui.separator();
        ui.strong(fachtext!(
            sp,
            "W{} · {} · brutto {} m² · opak {} m²",
            "W{} · {} · superficie lorda {} m² · opaca {} m²",
            f.wall,
            f.to.map_or(sp.t("Außen", "Esterno"), |j| m.zones[j].name.as_str()),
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
                    .add_enabled(!offen, egui::SelectableLabel::new(s.opening == Some(o.id), titel))
                    .on_disabled_hover_text(sp.t("Die geänderte Breite zuerst prüfen oder zurücksetzen.", "Prima verificare o ripristinare la larghezza modificata."))
                    .on_hover_text(&o.token)
                    .clicked()
                {
                    s.opening = Some(o.id);
                    *breite = None;
                }
                if o.window() && s.opening == Some(o.id) {
                    if m.openings().filter(|(_, w)| w.id == o.id).count() > 1 {
                        ui.label(sp.t(
                            "Geteilte Öffnung · Breite am Gesamtfenster ändern.",
                            "Apertura suddivisa. Modificare la larghezza dell’intera finestra.",
                        ));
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
                            ui.add_enabled(
                                !vorschau,
                                egui::Button::new(sp.t("Breite prüfen", "Verifica larghezza")),
                            ),
                            "Vorschau",
                        ) {
                            neu = Some((o.id, *wert));
                        }
                        if vorschau {
                            ui.label(sp.t(
                                "Vorschau · erst mit Übernehmen im Modell",
                                "Anteprima · applicare per aggiornare il modello",
                            ));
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
                .map_or(sp.t("offen", "da verificare"), |g| &g.name);
            ui.label(fachtext!(
                sp,
                "Thermische Zone {} · Luftvolumen {} m³ · {}",
                "Zona termica {} · volume d’aria {} m³ · {}",
                name,
                sp.num(r.volumen, 4),
                if u.bestaetigt {
                    sp.t("übernommen", "applicata")
                } else {
                    sp.t("Vorschlag", "proposta")
                }
            ));
            for (titel, q, einheit) in [
                (
                    sp.t("Heizsoll", "Temperatura di riscaldamento"),
                    &r.heizsoll,
                    "°C",
                ),
                (sp.t("Innere Last", "Carico interno"), &r.innere_last, "W"),
                (sp.t("Außenluft", "Aria esterna"), &r.aussenluft, "m³/h"),
                (sp.t("Zuluft", "Mandata"), &r.zuluft, "m³/h"),
                (sp.t("Abluft", "Estrazione"), &r.abluft, "m³/h"),
            ] {
                ui.label(match q {
                    Some(v) => format!(
                        "{titel}  {} {einheit} · {}{}",
                        sp.num(v.wert, 2),
                        v.quelle,
                        if v.annahme {
                            sp.t(" · Annahme", " · ipotesi")
                        } else {
                            ""
                        }
                    ),
                    None => fachtext!(sp, "{titel} · offen", "{titel} · da verificare"),
                });
            }
            ui.collapsing(
                sp.t("Grenzen und Nachbarn", "Confini e locali adiacenti"),
                |ui| {
                    for g in u
                        .inhalt
                        .grenzen
                        .iter()
                        .filter(|g| g.raum == r.id || g.gegenraum.as_ref() == Some(&r.id))
                    {
                        ui.label(format!(
                            "{} · {} · {} m² · {}",
                            g.objekt,
                            sp.t(
                                g.art.titel(),
                                match g.art {
                                    crate::zonen::stand::Grenzart::Aussenluft => "Aria esterna",
                                    crate::zonen::stand::Grenzart::Erdreich => "Terreno",
                                    crate::zonen::stand::Grenzart::Unbeheizt =>
                                        "Locale non riscaldato",
                                    crate::zonen::stand::Grenzart::Nachbarzone => "Zona adiacente",
                                    crate::zonen::stand::Grenzart::Offen => "Locale senza zona",
                                }
                            ),
                            sp.num(g.flaeche, 4),
                            g.herkunft
                        ));
                    }
                },
            );
        }
    }
    neu
}

// Only translate PLAN's own fixed diagnostics. Preserve the names, keys,
// source descriptions and free-form notes from the model verbatim.
pub(super) fn zonenmeldung(l: Lang, t: &str) -> String {
    if l == Lang::De {
        return t.into();
    }
    if let Some(gap) = t.strip_prefix("Lücke in der Hülle · ") {
        if let Some((place, reason)) = gap.rsplit_once(" · ") {
            return format!(
                "Discontinuità nell’involucro · {} · {}",
                place.replace(" · Wand ", " · W"),
                zonenmeldung(l, reason)
            );
        }
    }
    match t {
        "Keine geschlossene Zone." => return "Nessuna zona chiusa.".into(),
        "Wand reicht nicht exakt bis zur lichten Geschosshöhe." => {
            return "La parete non coincide con l’altezza netta del piano.".into()
        }
        "Freies Wandende. Hülle oder Teilwand prüfen." => {
            return "Estremità libera della parete. Verificare involucro o parete parziale.".into()
        }
        "Wandabschnitt ohne geschlossene Zone." => {
            return "Tratto di parete senza zona chiusa.".into()
        }
        "Lichte Innenfläche nicht eindeutig. Raumkontur prüfen." => {
            return "Superficie netta interna incerta. Verificare il perimetro del locale.".into()
        }
        _ => {}
    }
    if let Some((id, wert)) = t.rsplit_once(" hat auf beiden Seiten verschiedene Flächen, ") {
        return format!(
            "{id} · le superfici sui due lati differiscono, {}",
            wert.replace(" und ", " e ")
        );
    }
    for (de,it) in [
        (" gehört zu keiner thermischen Zone."," non appartiene ad alcuna zona termica."),
        (" · Der Kühlsollwert fehlt."," · Manca la temperatura di raffrescamento."),
        (" · Die Zone hat keinen Raum im Modell."," · Nessun locale del modello appartiene alla zona."),
        (" m² Kellerwand gelten als erdberührt, weil Geländehöhen fehlen. Gelände eingeben oder die Wände in der Analyse festlegen."," m² di pareti interrate sono considerati controterra perché mancano le quote. Inserire il terreno o definire le pareti in Analisi."),
        ("Grenzfläche ohne passenden Aufbau. Die Übergabe nennt dort keinen U-Wert.","superficie di confine senza stratigrafia. Non è stato trasmesso il valore U."),
        ("Grenzflächen ohne passenden Aufbau. Die Übergabe nennt dort keinen U-Wert.","superfici di confine senza stratigrafia. Non sono stati trasmessi i valori U."),
        ("Thermische Zonen zuerst übernehmen.","Applicare prima le zone termiche."),
    ]{
        if let Some(id)=t.strip_suffix(de){return format!("{id}{it}")}
    }
    if let Some((id, detail)) = t.rsplit_once(" · ") {
        for (de, it) in [
            ("Innere Lasten fehlen in ", "Carichi interni mancanti in "),
            (
                "Luftmengen oder Luftwechsel fehlen in ",
                "Portate o ricambi d’aria mancanti in ",
            ),
        ] {
            if let Some(q) = detail.strip_prefix(de) {
                return format!(
                    "{id} · {it}{}",
                    q.replace(" von ", " su ")
                        .replace(" Räumen.", " locali.")
                        .replace(" Raum.", " locale.")
                );
            }
        }
    }
    t.into()
}
pub(super) fn offen(ui: &mut Ui, d: &mut Daten) {
    let sp = d.studie.lang;
    d.zuordnen(ui);
    ui.heading(sp.t("Zu prüfen", "Da verificare"));
    d.konfliktwahl(ui);
    let s = &d.studie;
    let m = &s.case().model;
    for g in &m.gaps {
        if let Some(reason) = g["reason"].as_str() {
            ui.label(format!(
                "{} {} · {} · {}",
                sp.t("Geschoss", "Piano"),
                g["floor"],
                g["wall"]
                    .as_u64()
                    .map(|n| format!("W{n}"))
                    .unwrap_or_else(|| "–".into()),
                zonenmeldung(sp, reason)
            ))
            .on_hover_text(g.to_string());
        } else {
            ui.label(g.to_string());
        }
    }
    for t in d.hinweise.iter().chain(&d.energie_offen) {
        ui.label(zonenmeldung(sp, t));
    }
    for q in bp::report::checks(s, s.lang) {
        ui.label(q);
    }
    if let Some(u) = &d.zonen {
        ui.label(format!("{} · {} · {}", u.schema, u.projekt, u.pruefsumme));
        for h in &u.inhalt.hinweise {
            ui.label(zonenmeldung(sp, h));
        }
    }
    ui.label(sp.t("Offen bleiben insbesondere Durchdringungen, Dachfenster, Gauben und Anschlüsse an Nachbarhäuser. Die Längen sind ein Aufmaß.","Verificare in particolare attraversamenti, lucernari, abbaini e collegamenti agli edifici adiacenti. Le lunghezze derivano dal rilievo."));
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
    let sp = d.studie.lang;
    let s = &mut d.studie;
    ort(sp, ui, &mut s.project, fehler);
    if !fehler.is_empty() {
        ui.colored_label(crate::app::RED, fehler.as_str());
    }
    let site = &mut s.project.site;
    let paket = bp::rules::pack(site);
    let lang = s.lang;
    ui.heading(format!("{} · {}", paket.name(lang), paket.edition));
    ui.label(sp.t("Die Länderpakete dokumentieren den Geltungsbereich und offene Prüfungen. Sie erteilen keine Freigabe.","I pacchetti nazionali documentano l’ambito di applicazione e i controlli in sospeso. Non certificano la conformità."));
    ui.horizontal_wrapped(|ui| {
        ui.label(sp.t("Stichtag JJJJ-MM-TT", "Data di riferimento AAAA-MM-GG"));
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
                        (sp.t("Quelle", "Fonte"), &mut eintrag.source),
                        (sp.t("Ausgabe", "Edizione"), &mut eintrag.edition),
                        (sp.t("Abschnitt", "Sezione"), &mut eintrag.clause),
                        (sp.t("Fundstelle", "Riferimento"), &mut eintrag.reference),
                        (sp.t("Ansprechperson", "Contatto"), &mut eintrag.contact),
                        (
                            sp.t(
                                "Offene Frage oder Abweichung",
                                "Questione aperta o scostamento",
                            ),
                            &mut eintrag.question,
                        ),
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(n);
                            neu |= ui.text_edit_singleline(v).changed();
                        });
                    }
                    neu |= ui
                        .checkbox(
                            &mut eintrag.include,
                            sp.t("Im Bericht ausgeben", "Includi nel rapporto"),
                        )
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
fn ort(sp: bp::model::Lang, ui: &mut Ui, p: &mut Project, fehler: &mut String) {
    let a = &mut p.site;
    ui.strong(sp.t(
        "Standort und Wetter · beide Varianten",
        "Località e meteo · entrambe le varianti",
    ));
    ui.horizontal_wrapped(|ui| {
        for k in COUNTRIES {
            ui.selectable_value(&mut a.country, k.to_string(), k);
        }
        ui.label(sp.t("Region", "Regione"));
        ui.text_edit_singleline(&mut a.region);
        ui.label(sp.t("Ort", "Località"));
        ui.text_edit_singleline(&mut a.city);
    });
    werte(
        ui,
        &mut [
            (sp.t("Breite N [°]", "Latitudine N [°]"), &mut a.lat),
            (sp.t("Länge E [°]", "Longitudine E [°]"), &mut a.lon),
            (
                sp.t(
                    "Nord ab Planoben [°]",
                    "Nord rispetto alla verticale del piano [°]",
                ),
                &mut a.north,
            ),
            (sp.t("UTC-Versatz [h]", "Scarto UTC [h]"), &mut a.utc_offset),
        ],
    );
    ui.checkbox(
        &mut a.oriented,
        sp.t(
            "Koordinaten, Nordrichtung und Zeitbezug bestätigt",
            "Coordinate, nord e fuso orario confermati",
        ),
    );
    ui.label(format!("{} · {}", bp::rules::pack(a).name(sp), a.date));
    if ui
        .button(sp.t("Wetterreihe laden …", "Carica dati meteo …"))
        .clicked()
    {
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
        ui.label(fachtext!(
            sp,
            "{} · {} Stunden · {}",
            "{} · {} ore · {}",
            p.weather.source,
            p.weather.hours.len(),
            p.weather.digest
        ));
        if let Err(e) = p.check_weather() {
            ui.colored_label(crate::app::RED, e.to_string());
        }
    }
}
fn kurve(sp: bp::model::Lang, ui: &mut Ui, k: &mut Option<usize>, titel: &str) -> bool {
    let alt = *k;
    let text = |i: usize| {
        hygro::CURVES.get(i).map_or_else(
            || sp.t("offen", "da verificare").into(),
            |m| {
                format!(
                    "{} · {}",
                    i,
                    m["name"].as_str().unwrap_or(sp.t("Material", "Materiale"))
                )
            },
        )
    };
    ComboBox::from_label(titel)
        .selected_text(k.map_or_else(|| sp.t("offen", "da verificare").into(), text))
        .show_ui(ui, |ui| {
            ui.selectable_value(k, None, sp.t("offen", "da verificare"));
            for i in 0..hygro::CURVES.len() {
                ui.selectable_value(k, Some(i), text(i));
            }
        });
    *k != alt
}
pub(super) fn referenzwand(sp: Lang, c: &mut Case, e: &bp::library::Entry) -> Result<(), String> {
    if c.section.is_some() || c.assigned_walls() {
        return Err(sp
            .t(
                "Gebundene Wände in der PLAN-Bauteilbibliothek ändern.",
                "Modificare le pareti associate nella libreria di PLAN.",
            )
            .into());
    }
    e.check()?;
    c.fabric.layers = e.stack();
    c.fabric.strip = None;
    c.fabric.extra_strips.clear();
    c.catalogue = Some(e.clone());
    Ok(())
}
fn bibliothek(ui: &mut Ui, c: &mut Case, l: Lang, fehler: &mut String) {
    let sp = l;
    use bp::library::{Entry, Library};
    let id = ui.id().with("freie-wand");
    if c.section.is_none() && !c.assigned_walls() {
        ui.label(sp.t("Eintrag als freien Referenzaufbau übernehmen. Der Entwurf ersetzt nur dessen Schichten, Parallelpfade und zugehörige Materialdaten.","Usa come stratigrafia di riferimento libera. La bozza ne sostituisce gli strati, i percorsi paralleli e i relativi dati dei materiali."));
        if ui
            .button(sp.t("Wandbibliothek öffnen …", "Apri libreria pareti …"))
            .clicked()
        {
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
                                ui.label(fachtext!(
                                    sp,
                                    "Schalldämmung · {source}",
                                    "Isolamento acustico · {source}"
                                ));
                            }
                            if ui
                                .button(sp.t(
                                    "Schichten im Entwurf ersetzen",
                                    "Sostituisci strati nella bozza",
                                ))
                                .clicked()
                            {
                                *fehler = referenzwand(sp, c, &e).err().unwrap_or_default();
                            }
                        },
                    );
                });
            }
        }
        if let Some(e) = c.active_wall() {
            ui.label(fachtext!(
                sp,
                "Aktiv · {} · {} · {}",
                "Attivo · {} · {} · {}",
                e.wall.name,
                e.wall.revision,
                e.wall.source
            ));
        } else if c.catalogue.is_some() {
            ui.label(sp.t(
                "Aufbau geändert · Produktdaten des Katalogs sind inaktiv.",
                "Stratigrafia modificata · dati di catalogo inattivi.",
            ));
        }
    } else {
        ui.label(sp.t(
            "Gebundene Wände in der PLAN-Bauteilbibliothek ändern.",
            "Modificare le pareti associate nella libreria di PLAN.",
        ));
    }
    bauphysik_formulare::save_wall(ui, c, l);
}
fn schichten(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case) {
    ui.strong(sp.t(
        "Referenzaufbau · außen nach innen",
        "Stratigrafia di riferimento · dall’esterno all’interno",
    ));
    ui.label(sp.t("Zugeordnete PLAN-Aufbauten haben bei der Gebäuderechnung Vorrang. Den Referenzaufbau für freie Flächen und Details prüfen.","Nel calcolo dell’edificio hanno precedenza le stratigrafie associate in PLAN. Controllare quella di riferimento per superfici libere e dettagli."));
    let annahme = Finish {
        reflectance: c.optics.wall,
        alpha: c.sound.absorption,
        source: String::new(),
    };
    let f = &mut c.fabric;
    if let Some(key) = &c.section {
        if let Some(s) = c.parts.get(key) {
            ui.label(fachtext!(
                sp,
                "{} · {} · Ausgabe {} · {}",
                "{} · {} · edizione {} · {}",
                key,
                s.part.name,
                s.part.revision,
                s.part.source
            ));
        }
        ui.label(sp.t(
            "Gebundener Aufbau · Änderungen über die PLAN-Bauteilbibliothek.",
            "Stratigrafia associata · modifiche nella libreria di PLAN.",
        ));
        werte(
            ui,
            &mut [
                (sp.t("Innen [°C]", "Interno [°C]"), &mut f.inside),
                (sp.t("Außen [°C]", "Esterno [°C]"), &mut f.outside),
            ],
        );
        ui.label(format!(
            "Rsi {} · Rse {} m²K/W",
            sp.num(f.rsi, 3),
            sp.num(f.rse, 3)
        ));
        for l in &f.layers {
            ui.label(format!(
                "{} · {} mm · λ {} W/(mK) · μ {} · ρ {} kg/m³ · c {} J/(kgK)",
                l.name,
                sp.num(l.mm, 2),
                sp.num(l.conductivity, 4),
                sp.num(l.mu, 1),
                sp.num(l.density, 1),
                sp.num(l.capacity, 1)
            ));
        }
        return;
    }
    werte(
        ui,
        &mut [
            (sp.t("Innen [°C]", "Interno [°C]"), &mut f.inside),
            (sp.t("Außen [°C]", "Esterno [°C]"), &mut f.outside),
            ("Rsi [m²K/W]", &mut f.rsi),
            ("Rse [m²K/W]", &mut f.rse),
        ],
    );
    let mut loeschen = None;
    let mut verschieben = None;
    let innen = f.layers.len().saturating_sub(1);
    for (i, l) in f.layers.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.collapsing(format!("{} · {} · {} mm",i + 1,l.name,sp.num(l.mm,1)), |ui| {
                ui.text_edit_singleline(&mut l.name);
                if kurve(sp,ui, &mut l.material, sp.t("Materialkurve","Curva del materiale")) {
                    l.origin = None;
                    if let Some(v) = l.material.and_then(|k| hygro::CURVES.get(k)) {
                        l.mm = l.mm.max(0.1);
                        l.name = v["name"].as_str().unwrap_or(sp.t("Material","Materiale")).into();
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
                        (sp.t("Dicke [mm]","Spessore [mm]"), &mut l.mm),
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
                ui.label(sp.t("Quelle der Schicht","Fonte dello strato"));
                if ui.text_edit_singleline(&mut quelle).changed() {
                    l.origin = Some(quelle);
                }
                if hygro::curve_for(l).is_none() {
                    ui.label(sp.t("Passende Feuchtekurve offen","Manca la curva igrometrica pertinente"));
                }
                let mut aktiv = l.finish.is_some();
                if ui.checkbox(&mut aktiv, sp.t("Oberfläche für Licht und Schall","Superficie per luce e acustica")).changed() {
                    l.finish = aktiv.then(|| annahme.clone());
                }
                if let Some(q) = &mut l.finish {
                    ui.label(if i == innen {
                        sp.t("Innenseite · überschreibt Wandreflexion und Wandabsorption in allen Räumen dieser Variante.","Lato interno · sostituisce riflettanza e assorbimento della parete in tutti i locali della variante.")
                    } else {
                        sp.t("Gespeichert. Nur die innerste Schicht wirkt auf das Raumlicht und die Akustik.","Salvato. Solo lo strato più interno incide su luce e acustica del locale.")
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(sp.t("Quelle","Fonte"));
                        ui.text_edit_singleline(&mut q.source);
                        if q.source.trim().is_empty() {
                            ui.colored_label(crate::app::RED, sp.t("Quelle der Oberfläche fehlt","Manca la fonte della finitura"));
                        }
                    });
                    let anteil = |ui: &mut Ui, name: &str, x: &mut f64| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(name);
                            ui.add(DragValue::new(x).speed(0.005));
                            if !(0.0..=1.).contains(x) {
                                ui.colored_label(crate::app::RED, sp.t("Wert von 0 bis 1 erforderlich","Inserire un valore tra 0 e 1"));
                            }
                        });
                    };
                    anteil(ui, sp.t("Lichtreflexion","Riflettanza luminosa"), &mut q.reflectance);
                    for (hz, x) in BANDS.into_iter().zip(&mut q.alpha) {
                        anteil(ui, &fachtext!(sp,"Absorption α · {hz} Hz","Assorbimento α · {hz} Hz"), x);
                    }
                }
                if ui.button(sp.t("Entfernen","Rimuovi")).clicked() {
                    loeschen = Some(i);
                }
                if i > 0 && ui.button(sp.t("Nach außen","Verso l’esterno")).clicked() {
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
    if f.layers.len() < 32
        && ui
            .button(sp.t("Schicht duplizieren", "Duplica strato"))
            .clicked()
    {
        if let Some(l) = f.layers.last() {
            f.layers.push(l.clone());
        }
    }
    ui.collapsing(sp.t("Inhomogene Schichten", "Strati non omogenei"), |ui| {
        if f.strip.is_none()
            && ui
                .button(sp.t("Rippe ergänzen", "Aggiungi nervatura"))
                .clicked()
        {
            f.strip = Some(Default::default())
        }
        let mut weg = None;
        for (i, r) in f.strip.iter_mut().chain(&mut f.extra_strips).enumerate() {
            let mut nummer = r.layer + 1;
            feld(ui, sp.t("Schicht", "Strato"), &mut nummer, 1.);
            r.layer = nummer.clamp(1, f.layers.len()) - 1;
            werte(
                ui,
                &mut [
                    (sp.t("Anteil [0–1]", "Quota [0–1]"), &mut r.fraction),
                    ("λ [W/(mK)]", &mut r.conductivity),
                    ("ρ [kg/m³]", &mut r.density),
                    ("c [J/(kgK)]", &mut r.capacity),
                ],
            );
            if ui
                .button(sp.t("Rippe entfernen", "Rimuovi nervatura"))
                .clicked()
            {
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
fn anschluesse(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case, linie: &mut usize, plan: &Planwerte, links: &mut Bindungen) {
    let inv = c.junctions();
    if !plan.text.is_empty() { ui.small(&plan.text); }
    ui.checkbox(
        &mut c.bridges.active,
        sp.t(
            "Einzelwerte je Anschlusstyp verwenden",
            "Usa valori distinti per tipo di nodo",
        ),
    );
    ui.label(fachtext!(
        sp,
        "{} Linien · {} m · {} offen · belegt {} W/K",
        "{} linee · {} m · {} da verificare · assegnati {} W/K",
        inv.graph.lines.len(),
        sp.num(inv.graph.length(), 3),
        inv.open,
        sp.num(inv.known_h, 4)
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
                    .map_or(sp.t("offen", "da verificare").into(), |r| {
                        format!("{} W/(mK)", sp.num(r.psi, 4))
                    });
                ui.selectable_value(
                    linie,
                    ix,
                    format!(
                        "{} · {} · {} · {} m · {}",
                        ix + 1,
                        l.kind.name(sp == Lang::It),
                        l.label(),
                        sp.num(l.metres, 3),
                        status
                    ),
                );
            }
        });
    if c.bridges.active {
        anschluss::kennwert(sp, ui, c, &inv, *linie, plan, links);
    } else {
        ui.checkbox(
            &mut c.fabric.edge_auto,
            sp.t(
                "Länge aus Fensterumfang",
                "Lunghezza dal perimetro delle finestre",
            ),
        );
        if !c.fabric.edge_auto {
            feld(
                ui,
                sp.t("Länge [m]", "Lunghezza [m]"),
                &mut c.fabric.psi_length,
                0.01,
            );
        }
        feld(
            ui,
            sp.t("Pauschales ψ [W/(mK)]", "ψ forfettario [W/(mK)]"),
            &mut c.fabric.psi,
            0.001,
        );
    }
    feld(
        ui,
        sp.t("Summe χ [W/K]", "Somma χ [W/K]"),
        &mut c.fabric.chi,
        0.001,
    );
}

fn detail(sp: bp::model::Lang, ui: &mut Ui, d: &mut Detail) {
    werte(
        ui,
        &mut [
            (sp.t("Breite [m]", "Larghezza [m]"), &mut d.width),
            (sp.t("Höhe [m]", "Altezza [m]"), &mut d.height),
            (sp.t("Streifen [mm]", "Fascia [mm]"), &mut d.strip_mm),
            (
                sp.t("λ Streifen [W/(mK)]", "λ fascia [W/(mK)]"),
                &mut d.strip_k,
            ),
            (sp.t("Anker [mm]", "Ancoraggio [mm]"), &mut d.anchor_mm),
            (
                sp.t("λ Anker [W/(mK)]", "λ ancoraggio [W/(mK)]"),
                &mut d.anchor_k,
            ),
            (
                sp.t("Stirndämmung [mm]", "Isolamento di testa [mm]"),
                &mut d.end_insulation_mm,
            ),
        ],
    );
    feld(
        ui,
        sp.t("Netzauflösung 3–72", "Risoluzione della mesh 3–72"),
        &mut d.resolution,
        1.,
    );
    ui.checkbox(&mut d.refine, sp.t("Netz verfeinern", "Affina mesh"));
    ui.checkbox(
        &mut d.three_d,
        sp.t("3D mit Punktanker", "3D con ancoraggio puntuale"),
    );
    let mut weg = None;
    for (i, t) in d.inserts.iter_mut().enumerate() {
        ui.separator();
        ui.text_edit_singleline(&mut t.label);
        for (k, a) in ["x", "y", "z"].iter().enumerate() {
            feld(
                ui,
                &fachtext!(sp, "{} von [mm]", "{} da [mm]", a),
                &mut t.from_mm[k],
                1.,
            );
            feld(
                ui,
                &fachtext!(sp, "{} bis [mm]", "{} a [mm]", a),
                &mut t.to_mm[k],
                1.,
            );
        }
        feld(ui, "λ [W/(mK)]", &mut t.conductivity, 0.01);
        ui.checkbox(
            &mut t.local_3d,
            sp.t("Örtlicher 3D-Einsatz", "Inserto 3D locale"),
        );
        if ui
            .button(sp.t("Einsatz entfernen", "Rimuovi inserto"))
            .clicked()
        {
            weg = Some(i);
        }
    }
    if let Some(i) = weg {
        d.inserts.remove(i);
    }
    if ui
        .button(sp.t("Einsatz ergänzen", "Aggiungi inserto"))
        .clicked()
    {
        d.inserts.push(Insert {
            label: String::new(),
            from_mm: [0.; 3],
            to_mm: [0.; 3],
            conductivity: 0.,
            local_3d: false,
        });
    }
}

fn nutzung(sp: bp::model::Lang, ui: &mut Ui, u: &mut Usage) {
    ui.checkbox(
        &mut u.free_floating,
        sp.t("Frei schwingend", "Evoluzione libera"),
    );
    werte(
        ui,
        &mut [
            (sp.t("Heizsoll [°C]", "Riscaldamento [°C]"), &mut u.heat),
            (sp.t("Kühlsoll [°C]", "Raffrescamento [°C]"), &mut u.cool),
            (sp.t("Start [°C]", "Inizio [°C]"), &mut u.start_t),
            (
                sp.t("Anfangsfeuchte [%]", "Umidità iniziale [%]"),
                &mut u.initial_rh,
            ),
            (
                sp.t("Luftwechsel [1/h]", "Ricambio d’aria [1/h]"),
                &mut u.air_change,
            ),
            (
                sp.t("Nachtlüftung [1/h]", "Ventilazione notturna [1/h]"),
                &mut u.night_air,
            ),
            (
                sp.t("Rückgewinnung [0–1]", "Recupero [0–1]"),
                &mut u.recovery,
            ),
            (sp.t("Personen", "Persone"), &mut u.occupancy),
            (
                sp.t("Weitere innere Last [W/m²]", "Altri carichi interni [W/m²]"),
                &mut u.watt_per_m2,
            ),
            (
                sp.t("Speichermasse [kJ/(m²K)]", "Capacità termica [kJ/(m²K)]"),
                &mut u.capacity,
            ),
            (sp.t("g-Wert", "Fattore g"), &mut u.gain_factor),
            (
                sp.t("Verschattung [0–1]", "Ombreggiamento [0–1]"),
                &mut u.shade,
            ),
            (sp.t("Erdreich [°C]", "Terreno [°C]"), &mut u.ground),
        ],
    );
    ui.label(sp.t("Die Belegung addiert 75 W je Person. Enthält die PLAN-Last bereits Personen, deren Wärmeanteil vor der Eingabe abziehen.","Si aggiungono 75 W per persona. Se il carico di PLAN comprende già le persone, sottrarne il contributo prima dell’inserimento."));
    ui.checkbox(
        &mut u.summer_shade,
        sp.t(
            "Verschattung nur Mai bis September",
            "Ombreggiamento solo da maggio a settembre",
        ),
    );
    ui.checkbox(
        &mut u.summer_night_air,
        sp.t(
            "Nachtlüftung nur Mai bis September",
            "Ventilazione notturna solo da maggio a settembre",
        ),
    );
    feld(ui, sp.t("Beginn [h]", "Inizio [h]"), &mut u.start_hour, 1.);
    feld(ui, sp.t("Ende [h]", "Fine [h]"), &mut u.end_hour, 1.);
    let mut geteilt = u.second_period.is_some();
    if ui
        .checkbox(
            &mut geteilt,
            sp.t("Zweiter Nutzungszeitraum", "Secondo periodo di utilizzo"),
        )
        .changed()
    {
        u.second_period = geteilt.then_some([u.end_hour.min(23), 24]);
    }
    if let Some([a, b]) = &mut u.second_period {
        feld(ui, sp.t("Beginn 2 [h]", "Inizio 2 [h]"), a, 1.);
        feld(ui, sp.t("Ende 2 [h]", "Fine 2 [h]"), b, 1.);
    }
    for (name, q) in [
        (
            sp.t("Heizleistung", "Potenza di riscaldamento"),
            &mut u.max_heat_w,
        ),
        (
            sp.t("Kühlleistung", "Potenza di raffrescamento"),
            &mut u.max_cool_w,
        ),
    ] {
        let mut begrenzt = q.is_some();
        if ui
            .checkbox(
                &mut begrenzt,
                fachtext!(sp, "{name} begrenzen", "Limita {name}"),
            )
            .changed()
        {
            *q = begrenzt.then_some(0.);
        }
        if let Some(w) = q {
            feld(ui, sp.t("Verfügbar [W]", "Disponibile [W]"), w, 10.);
        }
    }
}

fn schall(
    sp: bp::model::Lang,
    ui: &mut Ui,
    a: &mut Acoustics,
    fehler: &mut String,
    gebunden: bool,
) {
    if ui
        .button(sp.t(
            "Oktavdaten aus CSV einlesen …",
            "Importa dati in ottave da CSV …",
        ))
        .clicked()
    {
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
                sp.t("manuell geändert", "modificato manualmente")
            } else {
                "importiert"
            }
        ));
    }
    ui.label(sp.t(
        "Vorliegende Produktdaten · fehlende Reihen bleiben offen",
        "Dati di prodotto disponibili · le serie mancanti restano aperte",
    ));
    ui.horizontal_wrapped(|ui| {
        for (v, t) in a.present.iter_mut().zip([
            sp.t("Glas", "Vetro"),
            sp.t("Wand", "Parete"),
            sp.t("Trittschall", "Calpestio"),
            sp.t("Anlage", "Impianto"),
            sp.t("Außen", "Esterno"),
            sp.t("Flanken", "Laterali"),
            sp.t("Körperschall", "Rumore strutturale"),
        ]) {
            ui.checkbox(v, t);
        }
    });
    ui.label(sp.t("Quelle der Oktavdaten", "Fonte dei dati in ottave"));
    ui.text_edit_singleline(&mut a.provenance);
    let mut flank = a.flank.is_some();
    if ui
        .checkbox(
            &mut flank,
            sp.t("Flanken je Oktave", "Trasmissioni laterali per ottava"),
        )
        .changed()
    {
        a.flank = flank.then_some([a.flank_db; 7]);
    }
    ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("oktaven").striped(true).show(ui, |ui| {
            ui.label(sp.t("Frequenz [Hz]", "Frequenza [Hz]"));
            for hz in BANDS {
                ui.label(hz.to_string());
            }
            ui.end_row();
            for (name, reihe) in [
                (sp.t("α Wand", "α parete"), &mut a.absorption),
                (sp.t("α Decke", "α soffitto"), &mut a.ceiling),
                (sp.t("α Boden", "α pavimento"), &mut a.floor),
                (sp.t("Verglasung [dB]", "Vetrata [dB]"), &mut a.glazing),
                (sp.t("Trennwand [dB]", "Divisorio [dB]"), &mut a.partition),
                (sp.t("Trittschall [dB]", "Calpestio [dB]"), &mut a.impact),
                (sp.t("Anlage [dB]", "Impianto [dB]"), &mut a.power),
                (sp.t("Außen [dB]", "Esterno [dB]"), &mut a.outside),
                (
                    sp.t("Körperschall [dB]", "Rumore strutturale [dB]"),
                    &mut a.structure,
                ),
            ] {
                if name == sp.t("α Wand", "α parete") && gebunden {
                    continue;
                }
                ui.label(name);
                for v in reihe {
                    ui.add(DragValue::new(v).speed(0.01));
                }
                ui.end_row();
            }
            if let Some(werte) = &mut a.flank {
                ui.label(sp.t("Flanke [dB]", "Laterale [dB]"));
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
            (sp.t("Flanke [dB]", "Laterale [dB]"), &mut a.flank_db),
            (
                sp.t("Bodenbelag [dB]", "Rivestimento pavimento [dB]"),
                &mut a.flooring_db,
            ),
            (
                sp.t("Schalldämpfer [dB]", "Silenziatore [dB]"),
                &mut a.silencer_db,
            ),
            (
                sp.t("Vorsatzschale [dB]", "Controparete [dB]"),
                &mut a.lining_db,
            ),
            (sp.t("Glas [dB]", "Vetro [dB]"), &mut a.glass_db),
            (
                sp.t("Deckenanteil", "Quota del solaio"),
                &mut a.ceiling_fraction,
            ),
            (
                sp.t("Zielnachhall [s]", "Riverbero obiettivo [s]"),
                &mut a.target_s,
            ),
        ],
    );
    for (i, v) in a.path_delta.iter_mut().enumerate() {
        feld(
            ui,
            &fachtext!(
                sp,
                "Korrektur Weg {} [dB]",
                "Correzione percorso {} [dB]",
                i + 1
            ),
            v,
            0.1,
        );
    }
    for (i, k) in ["x", "y", "z"].iter().enumerate() {
        feld(
            ui,
            &fachtext!(sp, "Sender {k} [m]", "Sorgente {k} [m]"),
            &mut a.source[i],
            0.01,
        );
        feld(
            ui,
            &fachtext!(sp, "Empfänger {k} [m]", "Ricevitore {k} [m]"),
            &mut a.receiver[i],
            0.01,
        );
    }
    feld(ui, sp.t("Strahlen", "Raggi"), &mut a.rays, 10.);
    if vorher != bp::store::fingerprint(&a) {
        a.changed = true;
    }
}

fn feuchte(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case, anschluss: bool) {
    let m = &mut c.moisture;
    werte(
        ui,
        &mut [
            (
                sp.t("Start [% r. F.]", "Inizio [% U.R.]"),
                &mut m.initial_rh,
            ),
            (sp.t("Start [°C]", "Inizio [°C]"), &mut m.initial_t),
            (sp.t("Raum [% r. F.]", "Locale [% U.R.]"), &mut m.room_rh),
            ("Azimut [°]", &mut m.azimuth),
            (sp.t("Exposition", "Esposizione"), &mut m.exposure),
            (sp.t("Deposition", "Deposizione"), &mut m.deposition),
            (sp.t("Rückhalt", "Ritenzione"), &mut m.retained),
            (
                sp.t("Zeitschritt [min]", "Passo temporale [min]"),
                &mut m.step_min,
            ),
        ],
    );
    for (name, v) in [
        (sp.t("Erste Stunde", "Prima ora"), &mut m.period_start),
        (sp.t("Zeitraum [h]", "Durata [h]"), &mut m.hours),
        (
            sp.t("Ausgabeintervall [h]", "Intervallo di uscita [h]"),
            &mut m.output_hours,
        ),
        (sp.t("Netz x", "Mesh x"), &mut m.nx),
        (sp.t("Netz y", "Mesh y"), &mut m.ny),
        (sp.t("Netz z", "Mesh z"), &mut m.nz),
    ] {
        feld(ui, name, v, 1.);
    }
    ui.checkbox(&mut m.three_d, "3D");
    ui.checkbox(&mut m.gravity, sp.t("Schwerkraft", "Gravità"));
    ui.checkbox(&mut m.cut, sp.t("Ausschnitt", "Sezione"));
    if anschluss {
        let a = c.ham_details.get_or_insert_with(Default::default);
        ui.checkbox(&mut a.windows, sp.t("Fenster", "Finestre"));
        ui.checkbox(&mut a.doors, sp.t("Türen", "Porte"));
        ui.checkbox(&mut a.base, sp.t("Sockel", "Zoccolo"));
        ui.checkbox(&mut a.cantilever, sp.t("Auskragung", "Aggetto"));
        werte(
            ui,
            &mut [
                (sp.t("Einbaulage [m]", "Posa [m]"), &mut a.offset),
                (sp.t("Tiefe [m]", "Profondità [m]"), &mut a.depth),
                (sp.t("Ansicht [m]", "Vista [m]"), &mut a.sight),
                (sp.t("Erdreich [°C]", "Terreno [°C]"), &mut a.ground_t),
                (sp.t("Erdreich [%]", "Terreno [%]"), &mut a.ground_rh),
            ],
        );
        let mut rahmen = Some(a.frame);
        if kurve(sp, ui, &mut rahmen, sp.t("Rahmen", "Telaio")) {
            a.frame = rahmen.unwrap_or(999);
        }
        kurve(sp, ui, &mut a.gap_curve, sp.t("Fuge", "Giunto"));
        kurve(sp, ui, &mut a.seal_curve, sp.t("Dichtung", "Guarnizione"));
        for produkt in joint_hygro::PRODUCTS.iter() {
            let mut an = a.products.contains(&produkt.id);
            if ui
                .checkbox(&mut an, &produkt.name)
                .on_hover_text(produkt.description(sp))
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
    pub grenze_2d: Option<&'static str>,
    pub filter: String,
    pub ziele: [std::collections::BTreeSet<String>; 2],
}

pub(super) fn profil(
    sp: Lang,
    c: &mut Case,
    z: usize,
    ziele: &std::collections::BTreeSet<String>,
    schutz: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if !schutz.is_disjoint(ziele) {
        return Err(sp
            .t(
                "Geschützte Ausnahme in der Auswahl. Auswahl prüfen.",
                "La selezione comprende un’eccezione protetta. Verificare la selezione.",
            )
            .into());
    }
    let raum = c
        .model
        .zones
        .get(z)
        .ok_or(sp.t("Quellraum fehlt", "Locale di origine mancante"))?;
    let u = c.usage_for(raum).clone();
    if ziele
        .iter()
        .any(|id| !c.model.zones.iter().any(|a| &a.id == id))
    {
        return Err(sp
            .t(
                "Raumliste geändert. Bitte neu auswählen.",
                "Elenco dei locali cambiato. Ripetere la selezione.",
            )
            .into());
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
    let sp = d.studie.lang;
    if v == 9 {
        ui.horizontal_wrapped(|ui| {
            ui.label(sp.t(
                "Lokale Vorlage · ProCasaClima 1.3.7",
                "Modello locale · ProCasaClima 1.3.7",
            ));
            if ui
                .button(sp.t("Vorlage wählen …", "Seleziona modello …"))
                .clicked()
            {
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
        ui.collapsing(sp.t("Standort und Wetter", "Località e meteo"), |ui| {
            ort(sp, ui, &mut s.project, fehler)
        });
    }
    let c = &mut s.project.cases[i];
    ui.horizontal_wrapped(|ui| {
        ui.label("Variante");
        ui.text_edit_singleline(&mut c.name);
    });
    if matches!(v, 0..=8 | 12 | 13) {
        ui.collapsing(
            sp.t(
                "Schichten und Randbedingungen",
                "Strati e condizioni al contorno",
            ),
            |ui| schichten(sp, ui, c),
        );
        ui.collapsing(
            sp.t(
                "Wandbibliothek und Produktdaten",
                "Libreria pareti e dati di prodotto",
            ),
            |ui| bibliothek(ui, c, s.lang, fehler),
        );
    }
    if matches!(v, 6 | 13) {
        super::gutachten::formular(ui, c, &mut d.stand.gutachten[i], s.lang, fehler);
    }
    if matches!(v, 0 | 2 | 8) {
        let f = &mut c.fabric;
        ui.strong(sp.t(
            "U-Werte ohne Einzelzuordnung [W/(m²K)]",
            "Valori U senza associazione specifica [W/(m²K)]",
        ));
        werte(
            ui,
            &mut [
                (sp.t("Fenster", "Finestre"), &mut f.uw),
                (sp.t("Verglasung", "Vetrata"), &mut f.ug),
                (sp.t("Tür", "Porta"), &mut f.door_u),
                (sp.t("Boden", "Pavimento"), &mut f.floor_u),
                (sp.t("Dach", "Tetto"), &mut f.roof_u),
            ],
        );
        ui.collapsing(
            sp.t("Anschlüsse und Wärmebrücken", "Nodi e ponti termici"),
            |ui| anschluesse(sp, ui, c, linie, &d.planwerte, &mut d.stand.plan_psi[i]),
        );
    }
    if matches!(v, 2 | 3 | 12) {
        ui.collapsing(
            sp.t(
                "Modellverschattung und Umgebung",
                "Ombreggiamento del modello e contesto",
            ),
            |ui| umgebung(sp, ui, c),
        );
    }
    if matches!(v, 3 | 4 | 12) {
        if let Some(q) = c.finish() {
            ui.label(fachtext!(sp,"Innere Oberfläche · {} · {} · Wandwerte im Raumprofil sind inaktiv","Superficie interna · {} · {} · valori della parete nel profilo del locale inattivi",
                c.fabric.layers.last().map_or("", |l| l.name.as_str()),
                q.source
            ));
            if q.source.trim().is_empty() {
                ui.colored_label(
                    crate::app::RED,
                    sp.t(
                        "Quelle unter Schichten und Randbedingungen ergänzen.",
                        "Indicare la fonte in Strati e condizioni al contorno.",
                    ),
                );
            }
            if v == 4 {
                ui.horizontal_wrapped(|ui| {
                    for (hz, x) in BANDS.into_iter().zip(q.alpha) {
                        ui.label(format!("{hz} Hz · α {}", s.lang.num(x, 3)));
                    }
                });
            } else {
                ui.label(fachtext!(
                    sp,
                    "Lichtreflexion {}",
                    "Riflettanza luminosa {}",
                    s.lang.num(q.reflectance, 3)
                ));
            }
        }
    }
    if v == 3 {
        ui.collapsing(
            sp.t(
                "Kunstlicht und Regelung",
                "Illuminazione artificiale e regolazione",
            ),
            |ui| beleuchtung(sp, ui, c, z),
        );
    }
    match v {
        0 => {
            ui.label(sp.t("Einzelzuordnung im PLAN-Bauteilkatalog. Ein Materialwechsel macht betroffene Eingaben und Ergebnisse prüfpflichtig.","Associazione nel catalogo di PLAN. Dopo la sostituzione del materiale ricontrollare dati e risultati interessati."));
        }
        1 => {
            ui.label(sp.t(
                "Eigenständiger Detailschnitt. ψ und χ vor der Zuordnung am Modell prüfen.",
                "Sezione di dettaglio separata. Verificare ψ e χ prima di associarli al modello.",
            ));
            detail(sp, ui, &mut c.detail);
        }
        2 => {
            let r = &c.model.zones[z];
            ui.strong(&r.name);
            let u = c
                .per_zone
                .entry(r.id.clone())
                .or_insert_with(|| c.usage.clone());
            let vorher = bp::store::fingerprint(u);
            nutzung(sp, ui, u);
            let schutz = &mut d.stand.schutz[i];
            if vorher != bp::store::fingerprint(u) {
                schutz.insert(r.id.clone());
            }
            let mut fest = schutz.contains(&r.id);
            if ui
                .checkbox(
                    &mut fest,
                    sp.t(
                        "Manuelle Ausnahme bei Gruppenänderung schützen",
                        "Proteggi l’eccezione manuale nelle modifiche di gruppo",
                    ),
                )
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
                ui.label(fachtext!(
                    sp,
                    "Überströmung {} → {} · {} m³/h · {}",
                    "Trasferimento d’aria {} → {} · {} m³/h · {}",
                    w.from,
                    w.to,
                    sp.num(w.m3_h, 2),
                    w.source
                ));
            }
            ui.collapsing(sp.t("Nutzungsprofil auf weitere Räume übertragen","Applica profilo di utilizzo ad altri locali"),|ui|{
                ui.label(sp.t("Ersetzt das vollständige Profil der markierten Räume in dieser Variante, einschließlich Sollwerten, Lasten, Luftwechsel und Leistungsgrenzen. Nicht markierte Ausnahmen bleiben erhalten.","Sostituisce l’intero profilo dei locali selezionati nella variante, incluse temperature, carichi, ricambio d’aria e limiti di potenza. Le eccezioni non selezionate restano invariate."));
                let ziele=&mut auswahl.ziele[i];
                let m=&c.model;
                ziele.remove(&m.zones[z].id);
                ziele.retain(|id|!schutz.contains(id));
                ui.horizontal_wrapped(|ui|{
                    ui.label(sp.t("Raum oder Nutzung","Locale o uso"));
                    ui.text_edit_singleline(&mut auswahl.filter);
                    if ui.button(sp.t("Auswahl leeren","Azzera selezione")).clicked(){ziele.clear();}
                });
                let suche=auswahl.filter.trim().to_lowercase();
                ScrollArea::vertical().id_salt("ziele").max_height(180.).show(ui,|ui|{
                    for (j,a) in m.zones.iter().enumerate(){
                        let text=format!("{} · {} · {}",a.id,a.name,a.usage);
                        if j==z || !text.to_lowercase().contains(&suche){continue}
                        if schutz.contains(&a.id){ui.weak(fachtext!(sp,"{text} · geschützt","{text} · protetto"));continue;}
                        let mut aktiv=ziele.contains(&a.id);
                        if ui.checkbox(&mut aktiv,text).changed(){
                            if aktiv {ziele.insert(a.id.clone());}else{ziele.remove(&a.id);}
                        }
                    }
                });
                if ui.add_enabled(!ziele.is_empty(),egui::Button::new(fachtext!(sp,"Profil für {} Räume im Entwurf setzen","Applica il profilo a {} locali nella bozza",ziele.len()))).clicked(){
                    match profil(sp,c,z,ziele,schutz){Ok(())=>ziele.clear(),Err(e)=>*fehler=e}
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(sp.t("Schritte pro Stunde", "Passi all’ora"));
                for n in [1, 2, 4, 8] {
                    ui.selectable_value(&mut c.energy_steps, n, n.to_string());
                }
            });
        }
        3 | 12 => {
            let gebunden = c.finish().is_some();
            let a = &mut c.optics;
            if !gebunden {
                feld(
                    ui,
                    sp.t("Reflexion Wand", "Riflettanza parete"),
                    &mut a.wall,
                    0.005,
                );
            }
            feld(ui, sp.t("Tag im Jahr", "Giorno dell’anno"), &mut a.day, 1.);
            werte(
                ui,
                &mut [
                    (sp.t("Ortszeit [h]", "Ora locale [h]"), &mut a.hour),
                    (sp.t("Himmel [lx]", "Cielo [lx]"), &mut a.sky_lux),
                    (sp.t("Sonne [lx]", "Sole [lx]"), &mut a.sun_lux),
                    (sp.t("Transmission", "Trasmissione"), &mut a.transmittance),
                    (sp.t("Decke", "Soffitto"), &mut a.ceiling),
                    (sp.t("Boden", "Pavimento"), &mut a.floor),
                    (
                        sp.t("Nutzebene [m]", "Piano di lavoro [m]"),
                        &mut a.workplane,
                    ),
                ],
            );
            feld(ui, sp.t("Raster", "Griglia"), &mut a.resolution, 1.);
            feld(ui, sp.t("Reflexionen", "Riflessioni"), &mut a.bounces, 1.);
            feld(ui, sp.t("Strahlen", "Raggi"), &mut a.rays, 1.);
            let u = c
                .per_zone
                .entry(c.model.zones[z].id.clone())
                .or_insert_with(|| c.usage.clone());
            feld(
                ui,
                sp.t("Verschattung [0–1]", "Ombreggiamento [0–1]"),
                &mut u.shade,
                0.01,
            );
        }
        4 => {
            ui.collapsing(
                sp.t(
                    "Verbindungen zu Nachbarräumen und Fassade",
                    "Collegamenti a locali adiacenti e facciata",
                ),
                |ui| wege(sp, ui, c, z),
            );
            let gebunden = c.finish().is_some();
            schall(sp, ui, &mut c.sound, fehler, gebunden)
        }
        5 | 7 => {
            feuchte(sp, ui, c, v == 7);
            ui.collapsing(sp.t("Detailschnitt", "Sezione di dettaglio"), |ui| {
                detail(sp, ui, &mut c.detail)
            });
        }
        6 => {
            let a = bp::expertise::Assembly::from_case(c);
            let g = d.stand.glaser[i].get_or_insert_with(
                || serde_json::json!({"klima":a.climate,"monat":a.month,"rippe":false}),
            );
            let mut monat = g["monat"].as_u64().unwrap_or(1);
            feld(ui, sp.t("Monat 1–12", "Mese 1–12"), &mut monat, 1.);
            g["monat"] = monat.into();
            for (k, t) in [
                ("ti", sp.t("Innen [°C]", "Interno [°C]")),
                ("te", sp.t("Außen [°C]", "Esterno [°C]")),
                ("rh_i", sp.t("Innen [%]", "Interno [%]")),
                ("rh_e", sp.t("Außen [%]", "Esterno [%]")),
            ] {
                let mut n = g["klima"][k].as_f64().unwrap_or_default();
                feld(ui, t, &mut n, 0.1);
                g["klima"][k] = n.into();
            }
            let mut rippe = g["rippe"].as_bool().unwrap_or(false);
            ui.checkbox(&mut rippe, sp.t("Rippenpfad", "Percorso nervatura"));
            if !(1..=12).contains(&monat) {
                ui.colored_label(
                    crate::app::RED,
                    sp.t("Monat von 1 bis 12 angeben.", "Indicare un mese da 1 a 12."),
                );
            }
            if rippe
                && super::gutachten::aus(c, &d.stand.gutachten[i])
                    .is_ok_and(|f| f.assembly.fraction() == 0.)
            {
                ui.colored_label(
                    crate::app::RED,
                    sp.t(
                        "Kein Rippenpfad im Aufbau.",
                        "Nessun percorso con nervature nella stratigrafia.",
                    ),
                );
            }
            g["rippe"] = rippe.into();
        }
        10 => super::schnitt::formular(sp, ui, c, &mut d.stand.fem[i], fehler),
        11 => {
            if let Some((raum, objekt)) = anschluss::waehlen(sp, ui, c, z, &mut d.stand.linie[i], linie,
                &mut auswahl.grenze_2d, &d.planwerte, &mut d.stand.plan_psi[i]) {
                s.zone = raum;
                s.opening = objekt;
                ui.ctx().request_repaint();
            }
        }
        13 => d.stand.klima[i].formular(sp, ui, fehler, s.project.site.lat, s.project.site.lon),
        8 | 9 => klimahaus(sp, ui, c, v, &mut d.vorlage, kennwert, fehler),
        _ => {}
    }
    if !fehler.is_empty() {
        ui.colored_label(crate::app::RED, fehler.as_str());
    }
}

fn energietraeger(sp: bp::model::Lang, ui: &mut Ui, a: &mut bp::klimahaus::balance::Carrier) {
    ui.text_edit_singleline(&mut a.name);
    werte(
        ui,
        &mut [
            (
                sp.t(
                    "Primärenergie nicht erneuerbar",
                    "Energia primaria non rinnovabile",
                ),
                &mut a.primary_nonrenewable,
            ),
            (sp.t("Erneuerbar", "Rinnovabile"), &mut a.primary_renewable),
            ("CO₂ [kg/kWh]", &mut a.co2_kg_kwh),
            (
                sp.t("Fossil vor Ort [kg/kWh]", "Fossile in loco [kg/kWh]"),
                &mut a.local_fossil_kg_kwh,
            ),
            (
                sp.t("Preis [€/kWh]", "Prezzo [€/kWh]"),
                &mut a.price_eur_kwh,
            ),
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
fn monate(sp: bp::model::Lang, ui: &mut Ui, titel: &str, reihe: &mut [f64; 12]) {
    ui.collapsing(titel, |ui| {
        for (i, v) in reihe.iter_mut().enumerate() {
            feld(ui, &fachtext!(sp, "Monat {}", "Mese {}", i + 1), v, 0.1);
        }
    });
}
fn klimahaus(
    sp: bp::model::Lang,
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
        ui.checkbox(
            &mut a.north_confirmed,
            sp.t("Nordrichtung geprüft", "Nord verificato"),
        );
        ui.checkbox(
            &mut a.surfaces_confirmed,
            sp.t(
                "Bezugsflächen geprüft",
                "Superfici di riferimento verificate",
            ),
        );
        return;
    }
    if ui
        .button(sp.t("Bilanzdaten laden …", "Carica dati del bilancio …"))
        .clicked()
    {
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
    if c.kh.is_none()
        && ui
            .button(sp.t("Monatsbilanz anlegen", "Crea bilancio mensile"))
            .clicked()
    {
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
    ui.label(sp.t(
        "Quelle der Monatswerte · alle Nullwerte prüfen",
        "Fonte dei valori mensili · verificare tutti gli zeri",
    ));
    ui.text_edit_singleline(&mut a.source);
    ui.horizontal_wrapped(|ui| {
        for (name, t) in [
            (sp.t("Wohnen", "Residenziale"), Use::Residential),
            (sp.t("Nichtwohnen", "Non residenziale"), Use::NonResidential),
            (sp.t("Hotel", "Albergo"), Use::Hotel),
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
            (
                sp.t("Heizgradtage [Kd]", "Gradi giorno [Kd]"),
                &mut a.heating_degree_days,
            ),
            (
                sp.t("Referenz [Kd]", "Riferimento [Kd]"),
                &mut a.reference_degree_days,
            ),
            (
                sp.t("Bruttovolumen [m³]", "Volume lordo [m³]"),
                &mut a.gross_volume_m3,
            ),
            (
                sp.t("Verlustfläche [m²]", "Superficie disperdente [m²]"),
                &mut a.loss_area_m2,
            ),
        ],
    );
    let mut referenz = a.reference_heat_kwh_m2.is_some();
    if ui
        .checkbox(
            &mut referenz,
            sp.t("Referenzbedarf", "Fabbisogno di riferimento"),
        )
        .changed()
    {
        a.reference_heat_kwh_m2 = referenz.then_some(0.);
    }
    if let Some(w) = &mut a.reference_heat_kwh_m2 {
        feld(
            ui,
            sp.t("Referenz [kWh/m²]", "Riferimento [kWh/m²]"),
            w,
            0.1,
        );
    }
    for (name, r) in [
        (
            sp.t("Warmwasser [kWh]", "Acqua calda [kWh]"),
            &mut a.hot_water_kwh,
        ),
        (
            sp.t("Entfeuchtung [kWh]", "Deumidificazione [kWh]"),
            &mut a.dehumidification_kwh,
        ),
        (sp.t("Licht [kWh]", "Luce [kWh]"), &mut a.lighting_kwh),
        (
            sp.t("Hilfsenergie [kWh]", "Energia ausiliaria [kWh]"),
            &mut a.auxiliary_kwh,
        ),
        (
            sp.t("Solarthermie [kWh]", "Solare termico [kWh]"),
            &mut a.solar_thermal_kwh,
        ),
        ("PV [kWh]", &mut a.pv_kwh),
        (
            sp.t("Eigenverbrauch max. [kWh]", "Autoconsumo max. [kWh]"),
            &mut a.pv_self_use_limit_kwh,
        ),
    ] {
        monate(sp, ui, name, r);
    }
    ui.collapsing(sp.t("Stromnetz", "Rete elettrica"), |ui| {
        energietraeger(sp, ui, &mut a.grid)
    });
    for (name, service) in [
        (sp.t("Heizung", "Riscaldamento"), Service::Heating),
        (sp.t("Kühlung", "Raffrescamento"), Service::Cooling),
        (sp.t("Warmwasser", "Acqua calda"), Service::HotWater),
    ] {
        if ui
            .button(fachtext!(sp, "{name} ergänzen", "Aggiungi {name}"))
            .clicked()
        {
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
                    (sp.t("Anteil", "Quota"), &mut g.share),
                    (sp.t("Übergabe", "Emissione"), &mut g.delivery),
                    (sp.t("Verteilung", "Distribuzione"), &mut g.distribution),
                    (sp.t("Regelung", "Regolazione"), &mut g.regulation),
                ],
            );
            monate(
                sp,
                ui,
                sp.t(
                    "Wirkungsgrad oder Leistungszahl",
                    "Rendimento o coefficiente di prestazione",
                ),
                &mut g.efficiency,
            );
            monate(
                sp,
                ui,
                sp.t("Speicherverluste [kWh]", "Perdite di accumulo [kWh]"),
                &mut g.storage_loss_kwh,
            );
            let mut eigen = g.fuel.is_some();
            if ui
                .checkbox(
                    &mut eigen,
                    sp.t("Eigener Energieträger", "Vettore energetico personalizzato"),
                )
                .changed()
            {
                g.fuel = eigen.then(traeger);
            }
            if let Some(f) = &mut g.fuel {
                energietraeger(sp, ui, f);
            }
            if ui
                .button(sp.t("Erzeuger entfernen", "Rimuovi generatore"))
                .clicked()
            {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        a.generators.remove(i);
    }
    let mut natur = a.nature.is_some();
    if ui
        .checkbox(&mut natur, sp.t("KlimaHaus Nature", "CasaClima Nature"))
        .changed()
    {
        a.nature = natur.then_some(Nature {
            icc: None,
            water_percent: None,
        });
    }
    if let Some(n) = &mut a.nature {
        for (titel, v) in [
            ("ICC", &mut n.icc),
            (sp.t("Wasser [%]", "Acqua [%]"), &mut n.water_percent),
        ] {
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
    if ui
        .checkbox(&mut kosten, sp.t("Wirtschaftlichkeit", "Analisi economica"))
        .changed()
    {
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
                (
                    sp.t("Investition [€]", "Investimento [€]"),
                    &mut k.investment_eur,
                ),
                (sp.t("Förderung [€]", "Incentivo [€]"), &mut k.grant_eur),
                (
                    sp.t("Wartung [€/a]", "Manutenzione [€/a]"),
                    &mut k.yearly_maintenance_eur,
                ),
                (
                    sp.t("Bestand Energie [€/a]", "Energia esistente [€/a]"),
                    &mut k.baseline_energy_eur,
                ),
                (
                    sp.t("Bestand Wartung [€/a]", "Manutenzione esistente [€/a]"),
                    &mut k.baseline_maintenance_eur,
                ),
                (
                    sp.t("Diskontsatz", "Tasso di attualizzazione"),
                    &mut k.discount,
                ),
                (sp.t("Preissteigerung", "Aumento prezzi"), &mut k.escalation),
            ],
        );
        feld(ui, sp.t("Jahre", "Anni"), &mut k.years, 1.);
        k.years = k.years.clamp(1, 100);
        k.replacements_eur.resize(k.years, 0.);
        for (i, v) in k.replacements_eur.iter_mut().enumerate() {
            feld(
                ui,
                &fachtext!(sp, "Ersatz Jahr {} [€]", "Sostituzione anno {} [€]", i + 1),
                v,
                1.,
            );
        }
    }
}

fn umgebung(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case) {
    ui.label(sp.t("Zusätzliche vertikale Hindernisse in Modellkoordinaten, x nach rechts und y nach oben. Der Stundenlauf prüft den Direktanteil an 16 Punkten pro Fenster. Der Lichtlauf prüft einzelne Strahlen. Die pauschale Verschattung muss dabei null sein.","Ostacoli verticali aggiuntivi nelle coordinate del modello, x a destra e y verso l’alto. La simulazione oraria controlla la quota diretta in 16 punti per finestra. Per la luce si verificano i singoli raggi. Impostare a zero l’ombreggiamento forfettario."));
    ui.checkbox(
        &mut c.scene.geometric,
        sp.t("Geometrische Verschattung im Stundenlauf und zusätzliche Hindernisse im Lichtlauf","Ombreggiamento geometrico nella simulazione oraria e ostacoli aggiuntivi nel calcolo della luce"),
    );
    if !c.scene.geometric {
        return;
    }
    let mut weg = None;
    for (i, s) in c.scene.screens.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.strong(fachtext!(sp, "Schirm {}", "Schermo {}", i + 1));
            ui.label(sp.t("Objekt und Quelle", "Oggetto e fonte"));
            ui.text_edit_singleline(&mut s.source);
            for (p, n) in [
                (&mut s.a, sp.t("Start", "Inizio")),
                (&mut s.b, sp.t("Ende", "Fine")),
            ] {
                feld(ui, &format!("{n} x [m]"), &mut p[0], 0.01);
                feld(ui, &format!("{n} y [m]"), &mut p[1], 0.01);
            }
            feld(
                ui,
                sp.t("Unterkante [m]", "Bordo inferiore [m]"),
                &mut s.bottom,
                0.01,
            );
            feld(
                ui,
                sp.t("Oberkante [m]", "Bordo superiore [m]"),
                &mut s.top,
                0.01,
            );
            if ui
                .button(sp.t("Schirm entfernen", "Rimuovi schermo"))
                .clicked()
            {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        c.scene.screens.remove(i);
    }
    if ui
        .button(sp.t("Schirm ergänzen", "Aggiungi schermo"))
        .clicked()
    {
        c.scene.screens.push(Default::default());
    }
}
fn beleuchtung(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case, z: usize) {
    let zone = &c.model.zones[z];
    let key = zone.id.clone();
    ui.label(sp.t("Direktes Licht nach unten strahlender Lambert-Leuchten. Proportionale Dimmung auf den Mittelwert der Nutzebene. Position relativ zu Raumrechteck und Raumhöhe.","Luce diretta da apparecchi lambertiani rivolti verso il basso. Regolazione proporzionale sul valore medio del piano di lavoro. Posizione relativa al rettangolo e all’altezza del locale."));
    let mut an = c.scene.lighting.contains_key(&key);
    if ui
        .checkbox(
            &mut an,
            sp.t("Leuchten berücksichtigen", "Considera gli apparecchi"),
        )
        .changed()
    {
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
    if ui
        .checkbox(
            &mut regel,
            sp.t(
                "Nach Tageslicht dimmen",
                "Regola in base alla luce naturale",
            ),
        )
        .changed()
    {
        set.target_lux = regel.then_some(0.);
    }
    if let Some(x) = &mut set.target_lux {
        feld(ui, sp.t("Sollwert [lx]", "Obiettivo [lx]"), x, 1.);
    }
    let mut weg = None;
    for (i, l) in set.lamps.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.label(fachtext!(
                sp,
                "Leuchte {} · Typ und Quelle",
                "Apparecchio {} · tipo e fonte",
                i + 1
            ));
            ui.text_edit_singleline(&mut l.source);
            for (v, t) in l.position.iter_mut().zip(["x", "y", "z"]) {
                feld(ui, &format!("{t} [0–1]"), v, 0.01);
            }
            feld(
                ui,
                sp.t("Lichtstrom [lm]", "Flusso luminoso [lm]"),
                &mut l.lm,
                10.,
            );
            feld(ui, sp.t("Leistung [W]", "Potenza [W]"), &mut l.watts, 0.1);
            feld(
                ui,
                sp.t("Wartungsfaktor", "Fattore di manutenzione"),
                &mut l.maintenance,
                0.01,
            );
            if ui
                .button(sp.t("Leuchte entfernen", "Rimuovi apparecchio"))
                .clicked()
            {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        set.lamps.remove(i);
    }
    if ui
        .button(sp.t("Leuchte ergänzen", "Aggiungi apparecchio"))
        .clicked()
    {
        set.lamps.push(Default::default());
    }
}
fn wege(sp: bp::model::Lang, ui: &mut Ui, c: &mut Case, z: usize) {
    let labels = c.model.deck_labels();
    let rooms = &c.model.zones;
    let receiver = &rooms[z].id;
    let room_name = |id: &str| {
        rooms
            .iter()
            .find(|r| r.id == id)
            .map_or(sp.t("Neu zuordnen", "Riassegna"), |r| r.name.as_str())
    };
    let kontakte = bp::engine::acoustic::contacts(c, z);
    ui.collapsing(sp.t("Flanken, Fugen und Umwege je Raumpaar","Fianchi, giunti e percorsi indiretti per coppia di locali"), |ui| {
        ui.label(sp.t("Einzeln gemessene oder berechnete Pegeldifferenz D = L₁ − L₂ je Weg. Nur unabhängige Beiträge eingeben, ohne Direktweg und ohne pauschale Flanken. Fehlende Oktaven bleiben offen.","Differenza di livello D = L₁ − L₂ misurata o calcolata per percorso. Inserire solo contributi indipendenti, senza percorso diretto né correzioni laterali forfettarie. Le ottave mancanti restano aperte."));
        if let Ok(teile) = &kontakte {
            schallweg::eingabe(sp, ui, receiver, teile, &mut c.bypasses, |k| {
                let von = k.sender.as_deref().map_or(sp.t("Außen", "Esterno"), |id| room_name(id));
                let teil = labels.get(&k.key).unwrap_or(&k.key);
                format!("{teil} · {von} → {}", room_name(receiver))
            });
        }
        if ui.button(sp.t("Indirekten Weg hinzufügen","Aggiungi percorso indiretto")).clicked() {
            c.bypasses.push(bp::engine::acoustic::Bypass { receiver:receiver.clone(), ..Default::default() });
        }
        let mut remove = None;
        for (i,q) in c.bypasses.iter_mut().enumerate() {
            if &q.receiver!=receiver && rooms.iter().any(|r|r.id==q.receiver) {continue}
            ui.push_id(i,|ui|{
                ui.separator();
                ui.label(sp.t("Empfangsraum","Locale ricevente"));
                ComboBox::from_id_salt("receiver").selected_text(room_name(&q.receiver)).show_ui(ui,|ui|{
                    for r in rooms {ui.selectable_value(&mut q.receiver,r.id.clone(),&r.name);}
                });
                ui.label(sp.t("Quelle des Schalls","Sorgente sonora"));
                ComboBox::from_id_salt("sender").selected_text(q.sender.as_deref().map_or(sp.t("Außen","Esterno"),room_name)).show_ui(ui,|ui|{
                    ui.selectable_value(&mut q.sender,None,sp.t("Außen","Esterno"));
                    for r in rooms.iter().filter(|r|r.id!=q.receiver) {
                        ui.selectable_value(&mut q.sender,Some(r.id.clone()),&r.name);
                    }
                });
                ui.label(sp.t("Weg und beteiligte Bauteile","Percorso ed elementi interessati"));
                ui.text_edit_singleline(&mut q.route);
                ui.label(sp.t("Datenquelle und Ausgabe","Fonte dei dati ed edizione"));
                ui.text_edit_singleline(&mut q.source);
                for (hz,band) in BANDS.iter().zip(&mut q.difference_db) {
                    ui.horizontal(|ui|{
                        let mut known=band.is_some();
                        if ui.checkbox(&mut known,format!("{hz} Hz")).changed(){*band=known.then_some(0.);}
                        if let Some(v)=band {feld(ui,"D [dB]",v,0.1);}
                    });
                }
                if ui.button(sp.t("Weg entfernen","Rimuovi percorso")).clicked(){remove=Some(i);}
            });
        }
        if let Some(i)=remove{c.bypasses.remove(i);}
    });
    let kontakte = match kontakte {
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
            sp.t("Decke", "Soffitto")
        } else {
            sp.t("Wand oder Öffnung", "Parete o apertura")
        };
        let name = q
            .sender
            .as_ref()
            .and_then(|id| c.model.zones.iter().find(|r| &r.id == id))
            .map_or(sp.t("Außen", "Esterno"), |z| z.name.as_str());
        ui.push_id(&q.key, |ui| {
            ui.label(format!(
                "{typ} · {} · {name}",
                labels.get(&q.key).unwrap_or(&q.key)
            ))
            .on_hover_text(&q.key);
            if c.parts.get(&q.key).is_some_and(|s| s.part.r_db.is_some()) {
                ui.label(fachtext!(
                    sp,
                    "Bauteilbibliothek · {}",
                    "Libreria componenti · {}",
                    q.source
                ));
                return;
            }
            let mut eigen = c.sound_paths.contains_key(&q.key);
            if ui
                .checkbox(
                    &mut eigen,
                    sp.t(
                        "Eigenes Schalldämmmaß je Oktave",
                        "Potere fonoisolante personalizzato per ottava",
                    ),
                )
                .changed()
            {
                if eigen {
                    c.sound_paths.insert(q.key.clone(), Default::default());
                } else {
                    c.sound_paths.remove(&q.key);
                }
            }
            if let Some(v) = c.sound_paths.get_mut(&q.key) {
                ui.label(sp.t("Quelle und Ausgabe", "Fonte ed edizione"));
                ui.text_edit_singleline(&mut v.source);
                for (hz, r) in BANDS.iter().zip(&mut v.r_db) {
                    feld(
                        ui,
                        &fachtext!(sp, "R bei {hz} Hz [dB]", "R a {hz} Hz [dB]"),
                        r,
                        0.1,
                    );
                }
            } else if q.r_db.is_none() {
                ui.label(sp.t("Spektrum offen", "Spettro da verificare"));
            }
        });
    }
}
