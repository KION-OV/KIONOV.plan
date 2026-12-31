//! Independent, revision-bound assembly studies. Opening a study never follows
//! scenario paths. Only the CSV contents saved with PLAN enter the solver.
use super::{auswertung::aktuell, daten::Daten};
use bp::{
    expertise::{self as ex, Assembly, File, Material, Ply},
    model::{Case, Lang},
};
use eframe::egui::{self, Ui};
use serde_json::Value;
use std::path::Path;
type R<T> = Result<T, String>;

fn basis(c: &Case) -> String {
    ex::stamp(&Assembly::from_case(c))
}
pub fn aus(c: &Case, data: &Option<Value>) -> R<File> {
    let mut f: File = match data {
        None => File::new(c, &c.name),
        Some(x) => serde_json::from_value(x.clone()).map_err(|e| e.to_string())?,
    };
    f.runs.clear();
    f.scenarios.clear();
    Ok(f)
}
pub fn pruefen(sp: Lang, c: &Case, data: &Option<Value>) -> R<File> {
    let f = aus(c, data)?;
    if f.source != basis(c) {
        return Err(sp.t("Modellaufbau geändert. Fachaufbau und Schichtbezug prüfen.","Stratigrafia del modello modificata. Verificare stratigrafia della perizia e riferimenti agli strati.").into());
    }
    if f.title.trim().is_empty() {
        return Err(sp
            .t("Bauteiltitel fehlt.", "Manca il titolo del componente.")
            .into());
    }
    f.assembly.validate().map_err(|e| e.to_string())?;
    Ok(f)
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.add(egui::DragValue::new(x).speed(0.01).max_decimals(6));
    });
}
fn text(ui: &mut Ui, n: &str, x: &mut String) {
    ui.horizontal(|ui| {
        ui.label(n);
        ui.text_edit_singleline(x);
    });
}
fn stoff(ui: &mut Ui, m: &mut Material, l: Lang, bibliothek: &mut Vec<Material>) {
    let sp = l;
    egui::ComboBox::from_label(l.t("Material übernehmen", "Scegli materiale"))
        .selected_text(m.title(l))
        .show_ui(ui, |ui| {
            for w in bibliothek
                .iter()
                .cloned()
                .chain(bp::engine::hygro::CURVES.iter().map(Material::from_curve))
            {
                if ui
                    .selectable_label(false, format!("{} · {}", w.title(l), w.source))
                    .clicked()
                {
                    *m = w;
                }
            }
        });
    text(ui, sp.t("Material", "Materiale"), &mut m.name);
    text(ui, sp.t("Quelle", "Fonte"), &mut m.source);
    for (n, x) in [
        ("λ [W/(mK)]", &mut m.lambda),
        ("μ [–]", &mut m.mu),
        ("ρ [kg/m³]", &mut m.density),
        ("c [J/(kgK)]", &mut m.capacity),
    ] {
        zahl(ui, n, x);
        if *x <= 0. {
            ui.colored_label(
                crate::app::RED,
                fachtext!(sp, "{n} muss positiv sein.", "{n} deve essere positivo."),
            );
        }
    }
    if !m.matching() {
        ui.label(sp.t(
            "Keine passende Materialkurve für den dynamischen Lauf.",
            "Manca una curva del materiale adatta al calcolo dinamico.",
        ));
    }
    if ui
        .add_enabled(
            m.valid() && !m.source.trim().is_empty(),
            egui::Button::new(sp.t(
                "In die Materialliste dieses Gutachtens übernehmen",
                "Aggiungi all’elenco dei materiali di questa perizia",
            )),
        )
        .clicked()
        && !bibliothek.iter().any(|a| ex::stamp(a) == ex::stamp(m))
    {
        bibliothek.push(m.clone());
    }
}
fn schicht(ui: &mut Ui, p: &mut Ply, l: Lang, lib: &mut Vec<Material>) {
    let sp = l;
    if let Some(sd) = &mut p.sd {
        text(ui, sp.t("Bahn", "Membrana"), &mut p.mat.name);
        text(ui, sp.t("Quelle", "Fonte"), &mut p.mat.source);
        zahl(ui, "sd [m]", sd);
        if !(0.0001..=100000.).contains(sd) {
            ui.colored_label(
                crate::app::RED,
                sp.t("sd außerhalb des Wertebereichs.", "sd fuori intervallo."),
            );
        }
        let mut del = None;
        for (i, [x, y]) in p.points.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "r. F. [%]", x);
                    zahl(ui, "sd [m]", y);
                    if ui.button(sp.t("Entfernen", "Rimuovi")).clicked() {
                        del = Some(i);
                    }
                })
            });
        }
        if let Some(j) = del {
            p.points.remove(j);
        }
        if ui
            .button(sp.t("Stützstelle ergänzen", "Aggiungi punto"))
            .clicked()
        {
            p.points
                .push([if p.points.is_empty() { 0. } else { 100. }, *sd]);
        }
        if !p.points.is_empty() {
            ui.label(sp.t("Variable Bahn nur für Glaser. Mindestens zwei aufsteigende Feuchtewerte von 0 bis 100 % angeben.","Membrana variabile solo per Glaser. Inserire almeno due valori di umidità crescenti fra 0 e 100 %."));
        }
    } else {
        zahl(ui, sp.t("Dicke [mm]", "Spessore [mm]"), &mut p.mm);
        if !(0.001..=5000.).contains(&p.mm) {
            ui.colored_label(
                crate::app::RED,
                sp.t(
                    "Schichtdicke prüfen.",
                    "Verificare lo spessore dello strato.",
                ),
            );
        }
        stoff(ui, &mut p.mat, l, lib);
        let mut rib = p.rib.is_some();
        if ui
            .checkbox(
                &mut rib,
                sp.t("Paralleler Rippenpfad", "Percorso parallelo con nervature"),
            )
            .changed()
        {
            p.rib = rib.then(|| p.mat.clone());
        }
        if let Some(r) = &mut p.rib {
            ui.push_id("rippe", |ui| stoff(ui, r, l, lib));
        }
    }
}
pub fn formular(ui: &mut Ui, c: &Case, x: &mut Option<Value>, l: Lang, fehler: &mut String) {
    let sp = l;
    if x.is_none() {
        if !ui
            .button(sp.t(
                "Eigenen Gutachtenaufbau aus dem Bauteil erstellen",
                "Crea una stratigrafia per la perizia a partire dal componente",
            ))
            .clicked()
        {
            return;
        }
        *x = Some(serde_json::json!(File::new(c, &c.name)));
    }
    let Ok(mut f) = aus(c, x) else {
        ui.colored_label(
            crate::app::RED,
            sp.t("Gutachten nicht lesbar.", "Perizia illeggibile."),
        );
        return;
    };
    ui.strong(fachtext!(
        sp,
        "Gutachten · {} · {}",
        "Perizia · {} · {}",
        c.name,
        c.section
            .as_deref()
            .unwrap_or(sp.t("Referenzaufbau", "Stratigrafia di riferimento"))
    ));
    ui.label(
        sp.t("Gilt für Glaser und dynamische Bauteilfeuchte. Die Hülle im Modell bleibt unverändert.","Vale per Glaser e analisi dinamica dell’umidità. L’involucro nel modello rimane invariato."),
    );
    if f.source != basis(c) {
        ui.colored_label(
            crate::app::RED,
            sp.t(
                "Modellaufbau geändert. Vor der Berechnung die Abweichungen prüfen.",
                "Stratigrafia del modello modificata. Verificare le differenze prima del calcolo.",
            ),
        );
        let now = Assembly::from_case(c);
        ui.collapsing(
            sp.t(
                "Vergleich der Schichten von außen nach innen",
                "Confronto degli strati dall’esterno all’interno",
            ),
            |ui| {
                for (name, a) in [
                    (sp.t("Modell", "Modello"), &now),
                    (sp.t("Gutachten", "Perizia"), &f.assembly),
                ] {
                    ui.strong(name);
                    for q in &a.layers {
                        ui.label(format!(
                            "{} · {} mm · λ {} W/(mK) · μ {}",
                            q.mat.title(l),
                            l.num(q.mm, 2),
                            l.num(q.mat.lambda, 4),
                            l.num(q.mat.mu, 2)
                        ));
                    }
                }
            },
        );
        if ui
            .button(sp.t(
                "Eigenen Aufbau am neuen Modellstand beibehalten",
                "Mantieni la stratigrafia della perizia nel modello aggiornato",
            ))
            .clicked()
        {
            f.source = basis(c);
        }
        if ui
            .button(sp.t(
                "Schichten und Klima neu aus dem Modell übernehmen",
                "Riprendi strati e clima dal modello",
            ))
            .clicked()
        {
            f.assembly = now;
            f.source = basis(c);
        }
    }
    ui.collapsing(
        sp.t(
            "Titel, Verfasser und Berichtstext",
            "Titolo, autore e testo della relazione",
        ),
        |ui| {
            for (n, v) in [
                (sp.t("Titel", "Titolo"), &mut f.title),
                (sp.t("Ort", "Località"), &mut f.site),
                (sp.t("Verfasser", "Autore"), &mut f.author),
                (sp.t("Auftraggeber", "Committente"), &mut f.client),
                (sp.t("Datum", "Data"), &mut f.date),
                (sp.t("Ausgabe", "Edizione"), &mut f.revision),
            ] {
                text(ui, n, v);
            }
            for (n, v) in [
                sp.t("Anmerkung DE", "Nota DE"),
                sp.t("Anmerkung IT", "Nota IT"),
            ]
            .into_iter()
            .zip(&mut f.comments)
            {
                ui.label(n);
                ui.text_edit_multiline(v);
            }
        },
    );
    let a = &mut f.assembly;
    ui.collapsing(
        sp.t(
            "Schichten, Dampfbremsen und Rippen",
            "Strati, freni al vapore e nervature",
        ),
        |ui| {
            let mut neu = None;
            let count = a.layers.len();
            for (j, p) in a.layers.iter_mut().enumerate() {
                ui.push_id(j, |ui| {
                    ui.collapsing(
                        format!(
                            "{} · {} · {}",
                            j + 1,
                            p.mat.title(l),
                            p.sd.map_or_else(
                                || format!("{} mm", l.num(p.mm, 2)),
                                |v| format!("sd {} m", l.num(v, 3))
                            )
                        ),
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (k, t, on) in [
                                    (0, sp.t("Nach außen", "Verso l’esterno"), j > 0),
                                    (1, sp.t("Nach innen", "Verso l’interno"), j + 1 < count),
                                    (2, sp.t("Duplizieren", "Duplica"), count < 32),
                                    (3, sp.t("Entfernen", "Rimuovi"), count > 1),
                                ] {
                                    if ui.add_enabled(on, egui::Button::new(t)).clicked() {
                                        neu = Some((k, j));
                                    }
                                }
                            });
                            schicht(ui, p, l, &mut f.library);
                        },
                    );
                });
            }
            if let Some((k, j)) = neu {
                match k {
                    0 => a.layers.swap(j - 1, j),
                    1 => a.layers.swap(j, j + 1),
                    2 => a.layers.insert(j + 1, a.layers[j].clone()),
                    _ => {
                        a.layers.remove(j);
                    }
                }
            }
            if a.layers.len() < 32 {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(sp.t("Schicht ergänzen", "Aggiungi strato"))
                        .clicked()
                    {
                        let mut p = Ply::membrane();
                        p.sd = None;
                        p.mm = 0.;
                        p.mat.name.clear();
                        p.mat.density = 0.;
                        p.mat.lambda = 0.;
                        p.mat.capacity = 0.;
                        p.mat.mu = 0.;
                        a.layers.push(p);
                    }
                    if ui
                        .button(sp.t("Dampfbremse ergänzen", "Aggiungi freno al vapore"))
                        .clicked()
                    {
                        a.layers.push(Ply::membrane());
                    }
                });
            }
            for (name, v) in [
                ("Rsi [m²K/W]", &mut a.rsi),
                ("Rse [m²K/W]", &mut a.rse),
                (sp.t("Achsabstand [mm]", "Interasse [mm]"), &mut a.pitch),
                (
                    sp.t("Rippenbreite [mm]", "Larghezza nervatura [mm]"),
                    &mut a.width,
                ),
                (
                    sp.t("Anfangsfeuchte [%]", "Umidità iniziale [%]"),
                    &mut a.initial_rh,
                ),
            ] {
                zahl(ui, name, v);
            }
            ui.checkbox(
                &mut a.ventilated,
                sp.t(
                    "Hinterlüftung im Bericht vermerken",
                    "Indica la retroventilazione nella relazione",
                ),
            );
            text(ui, sp.t("Deckung", "Manto"), &mut a.cover);
            f.library.retain(|m| {
                !ui.button(fachtext!(
                    sp,
                    "{} aus der Materialliste entfernen",
                    "Rimuovi {} dall’elenco dei materiali",
                    m.title(l)
                ))
                .clicked()
            });
        },
    );
    if let Err(e) = a.validate() {
        ui.colored_label(crate::app::RED, e.to_string());
    } else {
        ui.label(fachtext!(
            sp,
            "U · {} W/(m²K) · Rippenanteil {} %",
            "U · {} W/(m²K) · quota nervature {} %",
            l.num(a.u(), 4),
            l.num(a.fraction() * 100., 2)
        ));
    }
    if ui
        .button(sp.t(
            "Gutachtenaufbau im Entwurf entfernen und Modellaufbau verwenden",
            "Rimuovi la stratigrafia della bozza e usa quella del modello",
        ))
        .clicked()
    {
        *x = None;
        fehler.clear();
        return;
    }
    *x = Some(serde_json::json!(f));
}

pub fn vorlage(d: &Daten, i: usize) -> R<File> {
    let mut f = pruefen(
        d.studie.lang,
        &d.studie.project.cases[i],
        &d.stand.gutachten[i],
    )?;
    if let Some(g) = &d.stand.glaser[i] {
        f.assembly.climate =
            serde_json::from_value(g["klima"].clone()).map_err(|e| e.to_string())?;
        f.assembly.month = g["monat"].as_u64().unwrap_or(0) as usize;
    }
    f.assembly.validate().map_err(|e| e.to_string())?;
    Ok(f)
}
/// The native PDF generator uses the critical monthly profile of the runs.
/// Only bundled CSV contents are written. No paths in imported data are used.
pub fn export(d: &Daten, ziel: &Path, dynamisch: bool) -> R<()> {
    let sp = d.studie.lang;
    let i = d.studie.selected;
    let v = if dynamisch { 13 } else { 6 };
    let q = aktuell(d, i, v).ok_or(sp.t(
        "Aktuellen Rechenstand für das Gutachten herstellen.",
        "Ricalcolare per la perizia.",
    ))?;
    let mut f = vorlage(d, i)?;
    let mut rippenpfad = false;
    if !dynamisch {
        let rippe = d.stand.glaser[i]
            .as_ref()
            .is_some_and(|g| g["rippe"] == true);
        if rippe {
            if f.assembly.fraction() == 0. {
                return Err(sp
                    .t(
                        "Kein Rippenpfad im Aufbau.",
                        "La stratigrafia non contiene nervature.",
                    )
                    .into());
            }
            rippenpfad = true;
            for layer in &mut f.assembly.layers {
                if let Some(material) = layer.rib.take() {
                    layer.mat = material;
                }
            }
        }
        let (profil, monat) = f
            .assembly
            .profile(f.assembly.climate, f.assembly.month, false)
            .map_err(|e| e.to_string())?;
        if q.werte["profil"] != serde_json::json!(profil)
            || q.werte["monat"] != serde_json::json!(monat)
        {
            return Err(sp
                .t(
                    "Das Glaserprofil weicht vom Rechenstand ab.",
                    "Il profilo di Glaser differisce dai risultati del calcolo.",
                )
                .into());
        }
    }
    let stage = ziel.with_file_name(format!(".gutachten-{}", bp::store::unique()));
    let write =
        |name: &str, data: &[u8]| std::fs::write(stage.join(name), data).map_err(|e| e.to_string());
    std::fs::create_dir(&stage).map_err(|e| e.to_string())?;
    if dynamisch {
        d.stand.klima[i].bericht(sp, &q.werte, &mut f, &stage)?;
        if !f.current() {
            return Err(sp.t("Szenarien prüfen.", "Verificare gli scenari.").into());
        }
    }
    for (name, l) in [("Gutachten-DE.pdf", Lang::De), ("Perizia-IT.pdf", Lang::It)] {
        let title_len = f.title.len();
        if rippenpfad {
            f.title
                .push_str(l.t(" · Rippenpfad", " · Percorso parallelo"));
        }
        let bytes = bp::pdf::expertise::report(&f, l).map_err(|e| format!("{e:#}"))?;
        f.title.truncate(title_len);
        write(name, &bytes)?;
    }
    write(
        "Bauteil.json",
        &serde_json::to_vec_pretty(&f).map_err(|e| e.to_string())?,
    )?;
    let info = serde_json::json!({"schema":"kionov.plan-bauteil/1","quelle":q.quelle,"eingabe":q.eingabe,"kennung":q.kennung,"variante":i,"projekt":d.studie.project.uid,"objekt":q.objekt,"freigabe":false});
    write(
        "Bezug.json",
        &serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
    )?;
    if dynamisch
        && super::dateien::solver_mit_sprache(d.studie.lang)?
            != q.werte["worker"].as_str().unwrap_or("")
    {
        return Err(sp.t("Solver geändert.", "Solutore cambiato.").into());
    }
    std::fs::rename(stage, ziel).map_err(|e| e.to_string())
}
