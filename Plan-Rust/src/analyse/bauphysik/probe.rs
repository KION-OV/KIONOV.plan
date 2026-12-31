//! Isolated probes use the public reference buildings and delivered weather.
//! No files from the recent-project list or the current workspace are opened.
use super::*;
use bp::{engine::hygro, store::fingerprint, study::Output};
use std::time::Duration;

fn vorbereiten(d: &mut Daten, raum: bool) {
    d.stand.quelle[0] = "ERA5 Bozen · OpenHAM".into();
    d.stand.ausgabe[0] = "05.12.2020".into();
    let p = &mut d.studie.project;
    p.site = bp::model::Site::preset("IT");
    p.site.oriented = true;
    p.weather = bp::weather::Weather::example();
    p.weather_site = p.weather_key();
    let c = &mut p.cases[0];
    c.fabric = Default::default();
    if !raum {
        c.fabric.layers.truncate(1);
    }
    c.moisture = bp::model::Moisture {
        three_d: raum,
        cut: raum,
        ..Default::default()
    };
}
fn signiere(h: &hygro::Run) -> R<String> {
    h.result.verify().map_err(|e| e.to_string())?;
    let a = &h.result;
    Ok(fingerprint(&(
        &h.solver,
        &h.weather_hash,
        a.shape(),
        &a.frames,
        &a.boundary_totals,
        a.heat_balance_j,
        a.water_balance_kg,
        a.accepted_steps,
    )))
}
pub(crate) fn feldvergleich() -> R<()> {
    if std::env::args_os().any(|a| a == "--auftrag") {
        return fachauftrag::probe();
    }
    if std::env::args_os().any(|a| a == "--laender") {
        return laender();
    }
    if std::env::args_os().any(|a| a == "--fachwege") {
        return fachwege();
    }
    if std::env::args_os().any(|a| a == "--klimahaus") {
        return klima_probe();
    }
    if std::env::args_os().any(|a| a == "--modell") {
        return modellvergleich();
    }
    let dir = bp::store::local().join(format!("Feldprobe-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let solver = hygro::Solver::local();
    solver.checked().map_err(|e| e.to_string())?;
    if (hygro::Solver {
        path: dir.join("fehlt.exe"),
        digest: solver.digest.clone(),
    })
    .checked()
    .is_ok()
        || (hygro::Solver {
            path: solver.path.clone(),
            digest: "0".repeat(64),
        })
        .checked()
        .is_ok()
    {
        return Err("Fehlender oder abweichender Solver akzeptiert".into());
    }
    let ctx = egui::Context::default();
    for raum in [false, true] {
        let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
        let mut d = Daten::laden(&p)?;
        vorbereiten(&mut d, raum);
        if !raum {
            let a = dir.join("Hashkontrolle-A.xlsm");
            let b = dir.join("Hashkontrolle-B.xlsm");
            for f in [&a, &b] {
                std::fs::write(f, b"Nur Fingerabdruck 1").map_err(|e| e.to_string())?;
            }
            d.vorlage = Some(a.clone());
            let stamp = signatur(&d, 9);
            d.vorlage = Some(b);
            if stamp.is_empty() || signatur(&d, 9) == stamp {
                return Err("Vorlagenwechsel nicht erkannt".into());
            }
            d.vorlage = Some(a.clone());
            std::fs::write(&a, b"Nur Fingerabdruck 2").map_err(|e| e.to_string())?;
            if signatur(&d, 9) == stamp {
                return Err("Inhaltswechsel nicht erkannt".into());
            }
            d.vorlage = Some(dir.join("fehlt.xlsm"));
            if !signatur(&d, 9).is_empty() || starten(&d, 9, ctx.clone()).is_ok() {
                return Err("Fehlende Vorlage nicht zurückgewiesen".into());
            }
            d.vorlage = None;
            if hygro::Outcome::open(&dir.join("fehlt.json")).is_ok() {
                return Err("Felddatei fehlt".into());
            }
            println!("Auswahl, Inhalt, fehlende Vorlage und fehlende Ergebnisdatei geprüft");
        }
        if raum {
            let m = &mut d.studie.project.cases[0].moisture;
            (m.nx, m.ny, m.nz, m.output_hours) = (30, 16, 12, 1);
            let lauf = starten(&d, 5, ctx.clone())?;
            std::thread::sleep(Duration::from_millis(110));
            lauf.stop.stop();
            let e = lauf
                .post
                .recv_timeout(Duration::from_secs(60))
                .map_err(|e| e.to_string())?
                .err()
                .ok_or("Trotz Abbruch Ergebnis erhalten")?;
            println!("Abbruch · {e}");
        }
        let lauf = starten(&d, 5, ctx.clone())?;
        let Ausgang::Rechnung(r) = lauf
            .post
            .recv_timeout(Duration::from_secs(900))
            .map_err(|e| e.to_string())??
        else {
            return Err("Ergebnistyp".into());
        };
        let Output::Hygro(h) = &r.result else {
            return Err("Feuchtefeld fehlt".into());
        };
        let soll = signiere(h)?;
        println!(
            "PLAN {:?} · {} Felder · Δm {} kg · ΔQ {} J · {}",
            h.result.shape(),
            h.result.frames.len(),
            h.result.water_balance_kg,
            h.result.heat_balance_j,
            soll
        );
        let x = hygro::run(
            &dir.join("Fachanwendung"),
            &solver,
            &d.studie.project,
            d.studie.case(),
            &Cancel::default(),
        )
        .map_err(|e| format!("{e:#}"))?;
        if signiere(&x)? != soll || !d.studie.insert(r) {
            return Err("Solverabweichung".into());
        }
        d.speichern(&mut p, None)?;
        let path = dir.join(if raum { "3D.kplan" } else { "2D.kplan" });
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let (doc, book, _) = crate::modellkern::load(&path)?;
        let mut neu = Plan::new(&Default::default());
        neu.load_project(doc, book, "Feldprobe");
        let mut neu = Daten::laden(&neu)?;
        let Some(Output::Hygro(feld)) = neu.studie.output(Method::Hygro) else {
            return Err(format!(
                "Ergebnis fehlt · {:?} · {:?}",
                neu.hinweise, neu.konflikte
            ));
        };
        if signiere(feld)? != soll {
            return Err("Feld nach Laden verändert".into());
        }
        neu.studie.project.cases[0].moisture.initial_rh += 1.;
        if neu.studie.output(Method::Hygro).is_some() {
            return Err("Startfeuchte nicht entwertet".into());
        }
        println!(
            "Fachanwendung und Wiederöffnen identisch · {}",
            path.display()
        );
    }
    Ok(())
}
use egui::{Context, Event, Id, ViewportCommand};
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Serie {
    dir: std::path::PathBuf,
    index: usize,
    frames: usize,
    start: Instant,
    wartet: bool,
    fehler: bool,
}
type Probe = Arc<Mutex<Serie>>;
const TITEL: [&str; 18] = [
    "01-F13",
    "02-Vorschau",
    "03-Wohnhaus",
    "04-Buero",
    "05-Mehrfamilienhaus",
    "06-Hotel",
    "07-Hygro3D",
    "08-Licht",
    "09-Hof",
    "10-Schall",
    "11-Formulare",
    "12-Rechenblatt",
    "13-Glaser",
    "14-Gutachten",
    "15-VarianteB",
    "16-Vergleich",
    "17-Geltung",
    "18-Eingaben",
];
const FORMULARE: [usize; 37] = [
    5, 7, 23, 24, 25, 26, 32, 17, 18, 15, 16, 22, 13, 19, 20, 21, 28, 29, 30, 31, 10, 11, 33, 34,
    35, 38, 39, 14, 36, 3, 0, 1, 2, 4, 6, 8, 37,
];
const AGENT: usize = 100;
fn titel(i: usize) -> String {
    if zeitraum::aktiv() && i < 3 {
        return ["70-Operativ", "71-Solar", "72-Kuehlen"][i].into();
    }
    if i >= AGENT && std::env::args_os().any(|a| a == "--sommer") {
        ["63-Differenz", "64-Sommer", "65-Uebernommen", "66-Zurueck"][i - AGENT].into()
    } else if i >= AGENT {
        ["60-Auftrag", "61-Uebernommen", "62-Zurueck"][i - AGENT].into()
    } else if i < TITEL.len() {
        TITEL[i].into()
    } else {
        format!("{:02}-Formular-{:02}", i + 1, FORMULARE[i - TITEL.len()])
    }
}
pub(in crate::analyse::bauphysik) fn formulare(
    c: &Context,
    navigation: (usize, &[(usize, egui::Rect)]),
) {
    let Some(i) = nummer(c).and_then(|i| i.checked_sub(TITEL.len())) else {
        return;
    };
    let Some(&ziel) = FORMULARE.get(i) else {
        return;
    };
    let (page, controls) = navigation;
    c.data_mut(|d| {
        d.insert_temp(id().with("aktiv"), page);
        if let Some((_, r)) = controls
            .iter()
            .rev()
            .find(|q| q.0 == ziel && q.1.is_positive())
        {
            d.insert_temp(id().with("Formular"), r.center());
        }
    });
}
fn id() -> Id {
    Id::new("bauphysik-fensterprobe")
}
pub(crate) fn anlegen(c: &Context) {
    let dir = bp::store::local().join(format!("Fenster-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).expect("Bildbeleg");
    println!("{}", dir.display());
    let serie = Serie {
        dir,
        index: if std::env::args_os().any(|a| a == "--auftrag") {
            AGENT
        } else if std::env::args_os().any(|a| a == "--gutachten") {
            12
        } else if std::env::args_os().any(|a| a == "--klimahaus") {
            10
        } else {
            0
        },
        frames: 0,
        start: Instant::now(),
        wartet: false,
        fehler: false,
    };
    c.data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(serie))));
}
fn nummer(c: &Context) -> Option<usize> {
    if crate::fensterprobe::size().is_none() {
        return None;
    }
    c.data(|d| d.get_temp::<usize>(id()))
}
#[path = "probe/zeitraum.rs"]
mod zeitraum;

pub(super) fn eingabe(c: &Context, a: &mut Arbeitsplatz, d: &mut Daten) {
    let Some(i) = nummer(c) else { return };
    if std::env::args_os().any(|a| a == "--italiano") {
        d.studie.lang = Lang::It;
    }
    if zeitraum::aktiv() {
        zeitraum::marker(c);
        zeitraum::vorbereiten(d, a).expect("Synthetischer Julitag");
        return;
    }
    if i >= 12 {
        vorbereiten(d, false);
        d.stand.quelle[0] = "ERA5 Bozen · Prüfwand".into();
        let k = &d.studie.project.cases[0];
        let mut f = bp::expertise::File::new(k, "Prüfwand · Fassade");
        f.site = "Bozen".into();
        let mut sd = bp::expertise::Ply::membrane();
        sd.mat.source = "Synthetische Vorgabe".into();
        if i == 12 {
            sd.points = vec![[0., 20.], [80., 1.]];
        }
        f.assembly.layers.push(sd);
        d.stand.glaser[0] =
            Some(serde_json::json!({"klima":f.assembly.climate,"monat":12,"rippe":false}));
        d.stand.gutachten[0] = Some(serde_json::json!(f));
        d.stand.klima[0] =
            super::super::bauteil::Klima::prueffall(&d.studie.project.weather).expect("Stunden");
        if i == 13 {
            d.stand.quelle[1] = d.stand.quelle[0].clone();
            d.stand.ausgabe[1] = d.stand.ausgabe[0].clone();
            d.stand.klima[1] = d.stand.klima[0].clone();
            d.stand.glaser[1] = d.stand.glaser[0].clone();
            d.stand.gutachten[1] = d.stand.gutachten[0].clone();
            d.stand.gutachten[1].as_mut().unwrap()["assembly"]["initial_rh"] =
                serde_json::json!(65.);
            let [a, b] = &mut d.studie.project.cases[..] else {
                unreachable!()
            };
            b.fabric = a.fabric.clone();
            b.moisture = a.moisture.clone();
        }
        a.verfahren = if i == 12 { 6 } else { 13 };
        a.seite = 1;
    } else if i == 10 {
        kh_eingaben(d).expect("Standort");
        d.vorlage = std::env::var_os("KIONOV_KH_TEMPLATE").map(std::path::PathBuf::from);
        let sha = std::env::var("KIONOV_KH_EXPECTED").expect("Lokaler Vorlagenstand");
        assert_eq!(
            vorlagenschluessel(d.vorlage.as_deref()).expect("Vorlage").1,
            sha
        );
        a.verfahren = 9;
        a.seite = 1;
    } else if i == 6 {
        vorbereiten(d, true);
        a.verfahren = 5;
        a.zeit = 8;
        a.schnitt = 2;
    } else if i >= 7 {
        vorbereiten(d, false);
        d.stand.quelle[0] = "PLAN · Handfall R04".into();
        d.stand.ausgabe[0] = "Licht und Schall".into();
        let z = d.studie.case().model.opening(13).unwrap().0.from;
        d.studie.zone = z;
        d.studie.project.site.north = 0.;
        let c = &mut d.studie.project.cases[0];
        let room = c.model.zones[z].id.clone();
        a.verfahren = if i == 9 { 4 } else { 3 };
        licht(c);
        if i == 8 {
            hof(c, z, &room);
        }
        if i == 9 {
            schall(c, z, &room).expect("Decke R04");
        }
    } else {
        d.stand.quelle[0] = "PLAN · Referenzgebäude".into();
        d.stand.ausgabe[0] = "Handfall 1".into();
    }
}
pub(in crate::analyse::bauphysik) fn knopf(r: egui::Response, name: &str) -> bool {
    if nummer(&r.ctx).is_some() {
        r.ctx
            .data_mut(|d| d.insert_temp(id().with(name), r.rect.center()));
    }
    r.clicked()
}
pub(super) fn stand(
    c: &Context,
    entwurf: bool,
    seite: usize,
    meldung: &str,
    geladen: bool,
    daten: &Daten,
) {
    if let Some(i) = nummer(c) {
        let ok = match i {
            0..=2 if zeitraum::aktiv() => seite == 3 && zeitraum::bereit(c, i),
            0 => true,
            14 => {
                daten.studie.selected == 1
                    && super::super::auswertung::aktuell(daten, 1, 13).is_some()
            }
            15 => {
                seite == 3
                    && (0..2).all(|j| super::super::auswertung::aktuell(daten, j, 13).is_some())
            }
            16 => seite == 6,
            17 => seite == 1 && geladen,
            18.. => {
                seite == 1
                    && geladen
                    && c.data(|d| d.get_temp::<usize>(id().with("aktiv")))
                        == FORMULARE.get(i - TITEL.len()).copied()
                    && super::super::auswertung::aktuell(daten, daten.studie.selected, 9).is_some()
            }
            1 => entwurf,
            10 => seite == 1 && geladen,
            11 => {
                seite == 2
                    && (meldung.starts_with("Rechenblatt berechnet")
                        || meldung.starts_with("Foglio calcolato"))
            }
            _ => {
                seite == 2
                    && matches!(
                        meldung,
                        "Berechnet · Entwurf" | "Calcolo completato · bozza"
                    )
            }
        };
        c.data_mut(|d| d.insert_temp(id(), (ok, meldung.to_owned())));
    }
}
// --fensterprobe=1440 --bauphysikprobe --rechenstand
// Ausschließlich die synthetische Kopie im frischen Ordner der Fensterprobe.
fn rechenprobe(p: &mut Plan, dir: &std::path::Path) -> Result<(), String> {
    p.sample_house();
    p.sample_analysis();
    p.entry.open = false;
    p.section.open = false;
    p.perspective = false;
    p.analysis = Default::default();
    p.open_analysis();
    let mut editor = std::mem::take(&mut p.analysis);
    editor.calculate()?;
    editor.apply(p)?;
    let path = dir.join("Haus.kplan");
    p.save_to(&path, "kplan")?;
    p.request_empty();
    if p.files.project_path().is_some() || !p.book.rechenstaende.leer() {
        return Err("Prüfkopie nicht geschlossen.".into());
    }
    p.request_path(path.clone());
    if p.files.project_path() != Some(path.as_path()) {
        return Err("Prüfkopie nicht geöffnet.".into());
    }
    let stand = crate::rechnung::Rechenstand::aus_projekt(&p.book, crate::analyse::rechenstand::FACH)?;
    for key in ["transmission", "sonnenstand", "besonnung"] {
        crate::analyse::rechenstand::lauf(&stand, key)?;
    }
    if !stand.ergebnisse.iter().any(|(k, e)| k.starts_with("druck/") && e.gueltig().is_some()) {
        return Err("Prüfnetz ohne Druckverlust.".into());
    }
    p.notice = None;
    p.open_analysis();
    Ok(())
}

pub(crate) fn bild(p: &mut Plan, c: &Context) -> bool {
    let Some(probe) = c.data(|d| d.get_temp::<Probe>(id())) else {
        return false;
    };
    c.request_repaint_after(Duration::from_millis(45));
    let mut r = probe.lock().unwrap();
    let i = r.index;
    let rech = std::env::args_os().any(|a| a == "--rechenstand");
    if rech && i > 0 {
        std::process::exit(if r.fehler { 2 } else { 0 });
    }
    let it = i >= AGENT && std::env::args_os().any(|a| a == "--italiano");
    let sommer = i >= AGENT && std::env::args_os().any(|a| a == "--sommer");
    let kurve = zeitraum::aktiv();
    if (kurve && i >= 3) || i >= AGENT + 3 + usize::from(sommer)
        || (i < AGENT && i >= TITEL.len() + FORMULARE.len())
        || (i == 17 && !std::env::args_os().any(|a| a == "--formulare"))
        || (i == 12 && !std::env::args_os().any(|a| a == "--gutachten"))
        || (i == 10 && !std::env::args_os().any(|a| a == "--klimahaus"))
    {
        std::process::exit(if r.fehler { 2 } else { 0 })
    }
    let limit = if matches!(i, 10 | 11) { 2400 } else { 75 };
    if r.start.elapsed().as_secs() > limit + 105 {
        std::process::exit(3)
    }
    if r.frames == 0 {
        c.data_mut(|d| {
            d.insert_temp(id(), i);
            d.insert_temp(id(), (false, String::new()));
            d.remove::<usize>(id().with("aktiv"));
            for name in ["Vorschau", "Rechnen", "Breite", "Formular"] {
                d.remove::<egui::Pos2>(id().with(name));
            }
        });
        if rech {
            rechenprobe(p, &r.dir).expect("RECH-01");
        } else if i == AGENT || !matches!(i, 1 | 2 | 11 | 14..) {
            let g = match i {
                3 => &crate::referenzbuero::GEBAEUDE,
                4 => &crate::referenzmehrfamilienhaus::GEBAEUDE,
                5 => &crate::referenzhotel::GEBAEUDE,
                _ => &crate::referenzwohnhaus::GEBAEUDE,
            };
            let mut q = crate::referenzgebaeude::bauen(g).expect("Referenzgebäude");
            if kurve && q.book.zonen.liste.is_empty() {
                crate::zonen::Auftrag::VorschlagUebernehmen.ausfuehren(&mut q).expect("Zonenvorschlag");
            }
            if i == 10 {
                pruefbauteile(&mut q, false).expect("Planbauteile");
            }
            p.show_reference(g, q);
            p.entry.open = false;
            p.section.open = false;
            p.phases.open = false;
            p.notice = None;
            p.perspective = false;
            p.fit = true;
            if i == 0 {
                p.sel = Some(13);
            }
            p.analysis = Default::default();
            if i == AGENT {
                p.select(Some(13));
                p.focus_selection = true;
                if it {
                    let mut d = Daten::laden(p).expect("F13");
                    d.studie.lang = Lang::It;
                    d.stand.quelle[0] = "PLAN".into();
                    d.stand.ausgabe[0] = "A-101".into();
                    d.speichern(p, None).expect("F13 · IT");
                }
                p.agent_oeffnen();
                p.fach_waehlen(Some(&fachauftrag::AUFTRAG));
            } else {
                p.open_analysis();
                p.analysis.tab = 6;
            }
        }
    }
    r.frames += 1;
    if r.wartet {
        if let Some(img) = c.input(|x| {
            x.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let path = r.dir.join(if rech { "Rechenstand.png".into() } else { format!("{}.png", titel(i)) });
            let mut out = png::Encoder::new(
                std::io::BufWriter::new(std::fs::File::create(path).unwrap()),
                img.width() as u32,
                img.height() as u32,
            );
            out.set_color(png::ColorType::Rgba);
            out.set_depth(png::BitDepth::Eight);
            let mut w = out.write_header().unwrap();
            let pixels: Vec<u8> = img.pixels.iter().flat_map(|x| x.to_array()).collect();
            w.write_image_data(&pixels).unwrap();
            w.finish().unwrap();

            r.frames = 0;
            r.index = if i == 11 && std::env::args_os().any(|a| a == "--formulare") {
                17
            } else {
                i + 1
            };
            r.wartet = false;
            r.start = Instant::now();
        }
    } else {
        if rech && r.frames == 6 {
            let pos = c.data(|d| d.get_temp::<egui::Pos2>(Id::new("analyse.rechenstand"))).expect("Rechenstand");
            crate::fensterprobe::bedienbild::zeiger(c, pos, Some(egui::PointerButton::Primary));
        }
        if rech && r.frames >= 13 {
            let ok = p.analysis.open && p.analysis.tab == crate::analyse::PROTOKOLL;
            c.data_mut(|d| d.insert_temp(id(), (ok, "Analyse · Rechenstand".to_owned())));
        }
        if kurve && i > 0 && r.frames == 6 && !zeitraum::wechsel(c,i) {
            r.fehler = true;
        }
        if !kurve && i == 1 && r.frames == 6 {
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(id().with("Breite"))) {
                crate::fensterprobe::bedienbild::zahl(c, pos, "3.00");
            }
        }
        if i >= AGENT {
            let phase = i - AGENT - usize::from(sommer && i > AGENT);
            if r.frames == 6 {
                let name = if it {
                    ["Eingabe", "Accetta", "Annulla"]
                } else {
                    ["Eingabe", "Annehmen", "Zurücknehmen"]
                }[phase];
                let key = Id::new(("Agent", name.to_owned()));
                if let Some(rect) = c.data(|d| d.get_temp::<egui::Rect>(key)) {
                    println!("KI-Agent · {name} · {rect:?}");
                    if phase == 0 {
                        crate::fensterprobe::bedienbild::zahl(
                            c,
                            rect.center(),
                            if it {
                                if !sommer {
                                    "Imposta la larghezza della finestra a tre metri"
                                } else if i == AGENT {
                                    "Quanto resta della parete esterna se allarghiamo la finestra di 49 centimetri?"
                                } else {
                                    "Cosa succede in estate?"
                                }
                            } else if !sommer {
                                "Mach das Fenster hier drei Meter breit"
                            } else if i == AGENT {
                                "Was bleibt von der Außenwand, wenn wir das Fenster um 49 Zentimeter verbreitern?"
                            } else {
                                "Was passiert dann im Sommer?"
                            },
                        );
                    } else {
                        crate::fensterprobe::bedienbild::zeiger(
                            c,
                            rect.center(),
                            Some(egui::PointerButton::Primary),
                        );
                    }
                } else {
                    println!("Bedienelement fehlt · {name}");
                    r.fehler = true;
                }
            }
            if r.frames >= 24 {
                let d = Daten::laden(p).expect("Referenzgebäude");
                let (wall, o) = d.studie.case().model.opening(13).expect("F13");
                let ok = (!sommer
                    || i != AGENT + 1
                    || p.rahmen.agent.verlauf.last().is_some_and(|q| {
                        q.text
                            .contains(if it { "raffrescamento" } else { "Kühlbedarf" })
                            && q.text.contains("6,7800")
                    }))
                    && p.fach_aktuell() == (phase == 0)
                    && (o.width() - if phase == 1 { 3. } else { 2.51 }).abs() < 1e-6;
                c.data_mut(|d| {
                    d.insert_temp(
                        id(),
                        (
                            ok,
                            format!("F13 {:.4} m · W3 {:.4} m²", o.width(), wall.opaque),
                        ),
                    )
                });
                if !ok {
                    r.fehler = true;
                }
            }
        }
        if (17..AGENT).contains(&i) && (r.frames == 4 || i >= 18 && r.frames == 10) {
            let key = id().with(if i == 17 { "Eingaben" } else { "Formular" });
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(key)) {
                println!("{} · Klick {:?}", titel(i), pos);
                crate::fensterprobe::bedienbild::zeiger(c, pos, Some(egui::PointerButton::Primary));
            } else {
                r.fehler = true;
            }
        }
        // Open the first declared product on the isolated 1440 × 900 fixture.
        if i == 39 && r.frames == 14 && std::env::args_os().any(|a| a == "--produkt") {
            crate::fensterprobe::bedienbild::zeiger(
                c,
                egui::pos2(511., 645.),
                Some(egui::PointerButton::Primary),
            );
        }
        if matches!(i, 14..=16) && r.frames == 5 {
            let key = id().with(["Variante B", "Vergleich", "Land und Quellen"][i - 14]);
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(key)) {
                println!("{} · Klick {:?}", titel(i), pos);
                crate::fensterprobe::bedienbild::zeiger(c, pos, Some(egui::PointerButton::Primary));
            }
        }
        if !kurve && i > 0
            && i != 10
            && i < 15
            && r.frames
                == if i == 1 {
                    18
                } else if i == 14 {
                    12
                } else {
                    7
                }
        {
            let key = id().with(if i == 1 { "Vorschau" } else { "Rechnen" });
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(key)) {
                println!("{} · Klick {:?}", titel(i), pos);
                crate::fensterprobe::bedienbild::zeiger(c, pos, Some(egui::PointerButton::Primary));
            }
        }
        let (ok, m) = c
            .data(|d| d.get_temp::<(bool, String)>(id()))
            .unwrap_or_default();
        if r.frames
            >= (if i >= AGENT {
                24
            } else if i == 1 {
                25
            } else if i >= 18 {
                18
            } else {
                14
            })
            && (ok
                || r.start.elapsed().as_secs() > limit
                || i >= AGENT
                || (!m.is_empty()
                    && !m.starts_with("Vorschau")
                    && !m.starts_with("Anteprima")
                    && i < 14))
        {
            r.fehler |= !ok;
            println!("{} · {ok} · {m}", titel(i));
            r.wartet = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
    }
    true
}

use bp::engine::{
    acoustic,
    scene::{Lamp, Lighting, Screen},
};
fn modellvergleich() -> R<()> {
    let hotel = crate::referenzgebaeude::bauen(&crate::referenzhotel::GEBAEUDE)?;
    let mut hotel = Daten::laden(&hotel)?;
    let c = &mut hotel.studie.project.cases[0];
    let restaurant = c
        .model
        .zones
        .iter()
        .position(|a| a.name.contains("E.19"))
        .ok_or("E.19 fehlt")?;
    let ids = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != restaurant)
        .take(2)
        .map(|(_, z)| z.id.clone())
        .collect::<Vec<_>>();
    let origin = &c.model.zones[restaurant].id;
    c.per_zone
        .get_mut(origin)
        .ok_or("Restaurantprofil fehlt")?
        .start_hour = 9;
    let schutz = std::collections::BTreeSet::from([ids[1].clone()]);
    let alt = fingerprint(&c.per_zone);
    if eingabe::profil(
        Lang::De,
        c,
        restaurant,
        &ids.iter().cloned().collect(),
        &schutz,
    )
    .is_ok()
        || fingerprint(&c.per_zone) != alt
    {
        return Err("Ausnahme überschrieben".into());
    }
    eingabe::profil(
        Lang::De,
        c,
        restaurant,
        &[ids[0].clone()].into_iter().collect(),
        &schutz,
    )?;
    if c.per_zone[&ids[0]].start_hour != 9 {
        return Err("Kopie fehlt".into());
    }
    println!("Hotel · geschützte Auswahl vollständig zurückgewiesen, freie Auswahl aktualisiert");
    let p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    let mut d = Daten::laden(&p)?;
    vorbereiten(&mut d, false);
    let z = d.studie.case().model.opening(13).ok_or("F13 fehlt")?.0.from;
    d.studie.zone = z;
    let c = &mut d.studie.project.cases[0];
    let room = c.model.zones[z].id.clone();
    if c.model.partitions.len() != 2
        || c.model.partitions.iter().any(|f| {
            f.from != z
                || f.to != Some(z)
                || !c.model.zones[z].contains((f.a.v() + f.b.v()) * 0.5)
                || f.openings.iter().any(|o| o.a.y.signum() != f.a.y.signum())
        })
    {
        return Err("Innenwände außerhalb des Bezugsraums".into());
    }
    let mut offen = c.model.clone();
    offen
        .gaps
        .push(serde_json::json!({"reason":"ungeschlossene Hülle"}));
    if offen.ready().is_ok() {
        return Err("Offene Hülle durchgelassen".into());
    }
    licht(c);
    let berechne = |d: &Daten, m: usize| -> R<Output> {
        let lauf = starten(d, m, egui::Context::default())?;
        let Ausgang::Rechnung(r) = lauf
            .post
            .recv_timeout(Duration::from_secs(120))
            .map_err(|e| e.to_string())??
        else {
            return Err("Ergebnis fehlt".into());
        };
        Ok(r.result)
    };
    let Output::Heat(h) = berechne(&d, 0)? else {
        return Err("Leitwert".into());
    };
    let c = d.studie.case();
    let rest = h.h
        - h.components.iter().map(|q| q.h).sum::<f64>()
        - c.bridge_h().map_err(|e| e.to_string())?;
    if h.components.is_empty() || rest.abs() > 1e-7 {
        return Err("Einzelbeiträge der Hülle".into());
    }
    println!("{} Bauteile · Rest {rest:.3e} W/K", h.components.len());
    let mut hell = None;
    for nord in [0., 90., 180., 270.] {
        d.studie.project.site.north = nord;
        let Output::Light(l) = berechne(&d, 3)? else {
            return Err("Licht".into());
        };
        if l.direct_area_m2.unwrap_or_default() > 0. {
            hell = Some(l);
            break;
        }
    }
    let hell = hell.ok_or("Kein Sonnenstrahl auf dem Messraster")?;
    let c = &mut d.studie.project.cases[0];
    hof(c, z, &room);
    let Output::Light(schatten) = berechne(&d, 3)? else {
        return Err("Licht".into());
    };
    let e = schatten.electric.ok_or("Kunstlicht fehlt")?;
    println!(
        "{} · F13 · Nord {}° · {:.3} → {:.3} m² · {:.2} lx · {:.2} W",
        room,
        d.studie.project.site.north,
        hell.direct_area_m2.unwrap_or_default(),
        schatten.direct_area_m2.unwrap_or_default(),
        e.mean_lux,
        e.power_w
    );
    if schatten.direct_area_m2 != Some(0.) || !(e.power_w > 0. && e.power_w <= 30.) {
        return Err("Hof oder Regelung prüfen".into());
    }
    let c = &mut d.studie.project.cases[0];
    let key = schall(c, z, &room)?;
    let Output::Sound(a) = berechne(&d, 4)? else {
        return Err("Akustik".into());
    };
    let decke = a
        .contacts
        .iter()
        .find(|q| q.key == key)
        .ok_or("Decke fehlt")?;
    let wert = decke.difference_db.ok_or("Deckenwert fehlt")?[3];
    let soll = 45. + 10. * (a.bands[3].area / decke.area).log10();
    if (wert - soll).abs() > 1e-8 {
        return Err("Vertikaler Weg".into());
    }
    let paar = a
        .pairs
        .iter()
        .find(|p| p.sender == decke.sender)
        .ok_or("Raumpaar fehlt")?;
    let summe = -10. * (10f64.powf(-soll / 10.) + 1e-5).log10();
    if paar.combined_db[0].is_some()
        || (paar.combined_db[3].ok_or("Weg fehlt")? - summe).abs() > 1e-8
    {
        return Err("Indirekter Weg oder offene Oktave".into());
    }
    println!("Über Treppenhaus und Decke {summe:.4} dB · 63 Hz offen");
    println!(
        "{} · {:.3} m² · D {:.4} dB · {} Kontakte",
        d.studie
            .case()
            .model
            .deck_labels()
            .get(&decke.key)
            .unwrap_or(&decke.key),
        decke.area,
        wert,
        a.contacts.len()
    );
    // Floor impact and room decay refer to the same zone and volume
    // as the vertical contact above. The blanket floor value is an
    // explicit test assumption, with no product ratings assigned.
    let band = &a.bands[3];
    let vorher = band.impact.ok_or("Trittschall über der gewählten Zone fehlt")?;
    let volumen = d.studie.case().model.zones[z].volume;
    let erwartung = 68. + 10. * (10. / band.area).log10();
    if a.above.is_none() || band.hz != 500 || !vorher.is_finite()
        || !band.diffuse_s.is_finite() || !(band.area > 0.)
        || (vorher - erwartung).abs() > 1e-8
        || (band.diffuse_s - 0.161 * volumen / band.area).abs() > 1e-8
    {
        return Err("Trittschall oder diffuse Nachhallzeit im Bezugsraum prüfen.".into());
    }
    d.studie.project.cases[0].sound.flooring_db = 12.;
    let Output::Sound(mit) = berechne(&d, 4)? else {
        return Err("Schallvergleich mit Belag fehlt".into());
    };
    for (alt, neu) in a.bands.iter().zip(&mit.bands) {
        let delta = alt.impact.zip(neu.impact).map(|(x, y)| x - y);
        if alt.hz != neu.hz || !delta.is_some_and(|db| (db - 12.).abs() < 1e-8)
            || (alt.diffuse_s - neu.diffuse_s).abs() > 1e-8
        {
            return Err(format!("Belag · {} Hz · 12 dB prüfen", alt.hz));
        }
    }
    d.studie.project.cases[0].sound.present[2] = false;
    let Output::Sound(fehlt) = berechne(&d, 4)? else {
        return Err("Schallvergleich ohne Quelle fehlt".into());
    };
    if a.bands.len() != 7 || mit.bands.len() != 7 || fehlt.bands.len() != 7
        || fehlt.bands.iter().any(|b| b.impact.is_some())
    {
        return Err("Trittschall ohne Quelle muss in allen Bändern offen bleiben.".into());
    }
    println!(
        "R04 · 500 Hz · {volumen:.4} m³ · A {:.4} m² · diffus {:.5} s · Trittschall {vorher:.4} → {:.4} dB · ohne Quelle offen",
        band.area, band.diffuse_s, mit.bands[3].impact.unwrap()
    );
    // The same element can carry an independently evidenced gap route.
    // Compare the energy sum, not a sum of the three dB values.
    let mut fuge = eingabe::schallweg::neu(Lang::De, decke, &d.studie.project.cases[0].bypasses)
        .ok_or("Fugenweg an der gewählten Decke fehlt")?;
    if fuge.sender != decke.sender || fuge.receiver != room
        || !fuge.source.is_empty() || fuge.difference_db.iter().any(Option::is_some)
    {
        return Err("Raumpaar oder Vorgaben der Fuge prüfen.".into());
    }
    fuge.source = "Getrennter Prüfwert R04 · 60 dB".into();
    fuge.difference_db = [Some(60.); 7];
    fuge.difference_db[4] = None;
    d.studie.project.cases[0].bypasses.push(fuge);
    if eingabe::schallweg::neu(Lang::It, decke, &d.studie.project.cases[0].bypasses).is_some() {
        return Err("Fuge beim Sprachwechsel doppelt angelegt.".into());
    }
    let Output::Sound(mit_fuge) = berechne(&d, 4)? else {
        return Err("Schallvergleich mit Fuge fehlt".into());
    };
    let p = mit_fuge.pairs.iter().find(|q| q.sender == decke.sender && q.receiver == room)
        .ok_or("Raumpaar der Fuge fehlt")?;
    let mit_soll = -10. * (10f64.powf(-soll / 10.) + 1e-5 + 1e-6).log10();
    if p.indirect.len() != 2 || p.direct_db != paar.direct_db
        || p.combined_db[0].is_some() || p.combined_db[4].is_some()
        || !p.combined_db[3].is_some_and(|db| (db - mit_soll).abs() < 1e-8)
    {
        return Err("Übertragung über die Fuge oder die offene Oktave bei 1000 Hz prüfen.".into());
    }
    println!("R04 · Fuge · 500 Hz · {summe:.5} → {mit_soll:.5} dB · 63 und 1000 Hz offen");
    Daten::teilungsprobe()?;
    Ok(())
}

fn licht(c: &mut bp::model::Case) {
    c.usage.shade = 0.;
    for u in c.per_zone.values_mut() {
        u.shade = 0.;
    }
    c.optics = bp::model::Optics {
        rays: 48,
        bounces: 1,
        day: 82,
        ..Default::default()
    };
    c.scene.geometric = true;
}

fn hof(c: &mut bp::model::Case, z: usize, room: &String) {
    let (a, b) = c.model.zones[z].bounds();
    let pts = [
        [a.x - 1., a.y - 1.],
        [b.x + 1., a.y - 1.],
        [b.x + 1., b.y + 1.],
        [a.x - 1., b.y + 1.],
    ];
    for j in 0..4 {
        c.scene.screens.push(Screen {
            a: pts[j],
            b: pts[(j + 1) % 4],
            bottom: -10.,
            top: 50.,
            source: "Handfall · geschlossener Hof".into(),
        });
    }
    c.scene.lighting.insert(
        room.clone(),
        Lighting {
            lamps: vec![Lamp {
                position: [0.5, 0.5, 0.9],
                lm: 3000.,
                watts: 30.,
                maintenance: 0.8,
                source: "Handfall".into(),
            }],
            target_lux: Some(500.),
        },
    );
}

fn schall(c: &mut bp::model::Case, z: usize, room: &String) -> R<String> {
    c.sound = bp::model::Acoustics {
        // Both points lie inside the southern leg of the L-shaped room.
        source: [0.60, 0.22, 0.50],
        receiver: [0.76, 0.34, 0.45],
        rays: 128,
        // Reference for the seven-band check below.
        impact: [64., 68., 71., 68., 65., 61., 58.],
        flooring_db: 0.,
        ..Default::default()
    };
    let wege = acoustic::contacts(c, z).map_err(|e| e.to_string())?;
    let decke = wege
        .iter()
        .find(|q| q.vertical)
        .ok_or("Vertikaler Kontakt fehlt")?;
    c.sound_paths.insert(
        decke.key.clone(),
        acoustic::Spectrum {
            source: "Handfall".into(),
            r_db: [45.; 7],
        },
    );
    let mut pfad = acoustic::Bypass {
        sender: decke.sender.clone(),
        receiver: room.clone(),
        route: "Treppenhaus".into(),
        source: "Handfall".into(),
        difference_db: [Some(50.); 7],
    };
    pfad.difference_db[0] = None;
    c.bypasses.push(pfad);
    Ok(decke.key.clone())
}

/// The licensed workbook is read exclusively by the native workbook library.
/// The local path, the SHA pin and generated files never enter a PLAN fixture.
#[path = "nature.rs"]
mod nature;

fn naturfall(d: &mut Daten, t: &bp::klimahaus::static137::Template) -> R<bool> {
    let aktiv = std::env::args_os().any(|a| a == "--nature");
    if aktiv {
        nature::vorbereiten(&mut d.studie, t)?;
        for i in 0..2 {
            d.stand.quelle[i] =
                "PLAN · Referenzwohnhaus · KlimaHaus-Grundstueck · AW04@1 Prüfannahmen".into();
            d.stand.annahme[i] = true;
        }
    }
    Ok(aktiv)
}
fn klima_probe() -> R<()> {
    use bp::klimahaus::static137 as kh;
    let path = std::env::var_os("KIONOV_KH_TEMPLATE")
        .map(std::path::PathBuf::from)
        .ok_or("Lokale Vorlage angeben")?;
    let expected = std::env::var("KIONOV_KH_EXPECTED").map_err(|_| "Prüfsumme fehlt")?;
    if !path.is_absolute()
        || path.to_string_lossy().starts_with(r"\")
        || path.is_symlink()
        || vorlagenschluessel(Some(&path))?.1 != expected
    {
        return Err("Lokale Vorlage prüfen".into());
    }
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    pruefbauteile(&mut p, false)?;
    let mut d = Daten::laden(&p)?;
    d.vorlage = Some(path.clone());
    d.pruefung.vorlage = Some((path.clone(), expected.clone()));
    let italiano = std::env::args_os().any(|a| a == "--italiano");
    if italiano {
        d.studie.lang = Lang::It;
    }
    let (doc, book) = d.fenster(&p, 13, 3.)?;
    kh_eingaben(&mut d)?;
    let nature;
    {
        let t = kh::Template::load(Some(&path)).map_err(|e| format!("{e:#}"))?;
        if t.sha256 != expected {
            return Err("Vorlage gewechselt".into());
        }
        super::super::rueckimport::probe(&t, &path)?;
        kh_aussen(&mut d, &t)?;
        nature = naturfall(&mut d, &t)?;
    }
    let ctx = egui::Context::default();
    for i in 0..2 {
        d.studie.selected = i;
        let lauf = starten(&d, 9, ctx.clone())?;
        let Ausgang::Blatt(run, x) = lauf
            .post
            .recv_timeout(Duration::from_secs(2400))
            .map_err(|e| e.to_string())??
        else {
            return Err("Rechenblatt fehlt".into());
        };
        let r = &run.result;
        nature::pruefen(r, nature)?;
        if r.version != kh::VERSION
            || r.template_sha256 != expected
            || r.evaluated == 0
            || r.example
            || r.manual
        {
            return Err("Ausführung oder Vorlagenstand".into());
        }
        let field = |sheet: &str, addr: &str| {
            run.plan
                .fields
                .get(&format!("{sheet}!{addr}"))
                .and_then(kh::Input::number)
                .ok_or_else(|| format!("{addr} fehlt"))
        };
        let row = (47..=197)
            .find(|j| {
                run.plan
                    .fields
                    .get(&format!("{}!B{j}", kh::WINDOWS))
                    .is_some_and(|v| v.display() == "F-13")
            })
            .ok_or("Zellbezug F13 fehlt")?;
        let a = field(kh::WINDOWS, &format!("H{row}"))? * field(kh::WINDOWS, &format!("I{row}"))?;
        let net = field(kh::OBJECT, "F10")?;
        let vol = field(kh::OBJECT, "F12")?;
        let model = &d.studie.case().model;
        let mut area = 0.;
        let mut volume = 0.;
        for z in model
            .zones
            .iter()
            .filter(|z| z.inside && !model.shell.boundary.unheated.contains(&z.id))
        {
            area += z.area;
            volume += z.volume;
        }
        if (a - 6.78).abs() > 1e-6
            || (16.38 - a - 9.60).abs() > 1e-6
            || (net - area).abs() > 1e-5
            || (vol - volume).abs() > 1e-5
        {
            return Err(format!(
                "Zellen prüfen · F13 {a}, F10 {net}/{area}, F12 {vol}/{volume}"
            ));
        }
        println!("{} · {} · {} Eingaben · {} Auswertungen · {} offene Punkte · {} Zellfehler · Zeile {row} · {a:.4} m² · F10 {net:.4} F12 {vol:.4} · Qh {:?} · Jahreswerte vollständig {}",
            i,r.version,r.fields,r.evaluated,r.issues.len(),r.errors.len(),r.num("heat"),r.annual_complete());
        for (id, sommer) in [
            ("heat", false),
            ("cool", true),
            ("ref_heat", false),
            ("ref_cool", true),
        ] {
            let wert = r
                .num(id)
                .ok_or_else(|| format!("{id} · Jahreswert fehlt"))?;
            let sum = r
                .months
                .iter()
                .filter(|m| kh::production::summer(m.month as u8) == sommer)
                .map(|m| match id {
                    "heat" => m.heating,
                    "cool" => m.cooling,
                    "ref_heat" => m.heating_ref,
                    _ => m.cooling_ref,
                })
                .sum::<Option<f64>>()
                .ok_or("Monate fehlen")?;
            println!("{id} · Saison {sum:.6} kWh · Δ {:.6} kWh", sum - wert);
            if (sum - wert).abs() > 1e-6 {
                return Err("Saisonbilanz".into());
            }
        }
        d.zusatz_abgeben(9, lauf.signatur.clone(), x);
    }
    d.studie.selected = 0;
    d.speichern(&mut p, Some((doc, book)))?;
    let dir = bp::store::local().join(format!("Rechenblatt-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("Kontrolle.kplan");
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (doc, book, _) = crate::modellkern::load(&file)?;
    p.load_project(doc, book, "Kontrolle");
    let mut d = Daten::laden(&p)?;
    d.vorlage = Some(path.clone());
    d.pruefung.vorlage = Some((path.clone(), expected));
    if (d.studie.lang == Lang::It) != italiano {
        return Err("Sprachwahl nach Öffnen".into());
    }
    fachauftrag::abgleich(&p, 9)?;
    for i in 0..2 {
        let q = super::super::auswertung::aktuell(&d, i, 9)
            .ok_or_else(|| format!("Variante {i} nach Öffnen nicht aktuell"))?;
        if q.quelle != d.stand.herkunft(i) {
            return Err("Herkunft nach Öffnen".into());
        }
        let result: kh::ResultSet =
            serde_json::from_value(q.werte.clone()).map_err(|e| e.to_string())?;
        nature::pruefen(&result, nature)?;
        if nature {
            let k = d.studie.project.cases[i]
                .kh_static
                .as_ref()
                .ok_or("Nature fehlt")?;
            if k.environment.len() != 24 || k.audit.water.fixtures.len() != 5 || k.parcel.is_none()
            {
                return Err("Nature nach Öffnen".into());
            }
            let mut probe = d.clone();
            let input = probe.studie.project.cases[i].kh_static.as_mut().unwrap();
            input.environment.values_mut().next().unwrap().years += 1.;
            if super::super::auswertung::aktuell(&probe, i, 9).is_some() {
                return Err("Lebensdauer ohne Wirkung".into());
            }
            let mut probe = d.clone();
            probe.studie.project.cases[i]
                .kh_static
                .as_mut()
                .unwrap()
                .fields
                .insert("Wkw-idrico!I41".into(), kh::Input::Number(349.));
            if super::super::auswertung::aktuell(&probe, i, 9).is_some() {
                return Err("Nutzungstage ohne Wirkung".into());
            }
        }
        let rows = super::super::auswertung::zeilen(&d, 9);
        for metric in kh::metrics() {
            let addr = metric.addr();
            let row = rows
                .iter()
                .find(|r| r[0].ends_with(&format!(" · {addr}")))
                .ok_or_else(|| format!("{addr} fehlt im Vergleich"))?;
            if result
                .errors
                .get(metric.id)
                .is_some_and(|e| e != &row[i + 2])
            {
                return Err(format!("{addr} · Zellfehler im Vergleich"));
            }
        }
    }
    let out = std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn({
            let d = d.clone();
            let dir = dir.clone();
            move || {
                let mut d = d;
                let dossier = std::env::args_os().any(|a| a == "--dossier");
                if dossier {
                    d.studie.lang = Lang::It;
                }
                super::super::auswertung::export(&d, &dir, if dossier { 3 } else { 1 })
            }
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Ausgabe unterbrochen")??;
    println!("{out}");
    let out = super::super::auswertung::export(&d, &dir, 0)?;
    println!("{out}");
    d.pruefung.vorlage = None;
    if super::super::auswertung::aktuell(&d, 0, 9).is_some() {
        return Err("Vorlagenstatus".into());
    }
    Ok(())
}

fn fachwege() -> R<()> {
    use super::super::{auswertung as eval, bauteil, schnitt};
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    if p.book.zonen.liste.is_empty() {
        crate::zonen::Auftrag::VorschlagUebernehmen.ausfuehren(&mut p)?;
    }
    let mut d = Daten::laden(&p)?;
    vorbereiten(&mut d, false);
    let z = d.studie.case().model.opening(13).ok_or("F13 fehlt")?.0.from;
    d.studie.zone = z;
    let room = d.studie.case().model.zones[z].id.clone();
    let mut csv = String::from(
        "time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,ghi_wm2,dni_wm2,dhi_wm2\n",
    );
    let mut time = d.studie.project.weather.hours[0].time;
    let delta = d.studie.project.weather.hours[1].time - time;
    time = "2025-01-01T00:00:00+00:00".parse().map_err(|_| "UTC")?;
    for _ in 0..8760 {
        time += delta;
        csv.push_str(&format!("{},5,70,0,1,180,0,0,0\n", time.to_rfc3339()));
    }
    let project = &mut d.studie.project;
    project.weather = bp::weather::Weather::from_csv("Konstant 5 °C · 2025", csv.as_bytes())
        .map_err(|e| e.to_string())?;
    project.weather_site = project.weather_key();
    let mut failed = vec![];
    for i in 0..2 {
        d.studie.selected = i;
        d.stand.quelle[i] = "PLAN · Synthetisches Prüfjahr 2025".into();
        d.stand.ausgabe[i] = format!("Prüfstand {}", i + 1);
        let c = &mut d.studie.project.cases[i];
        c.per_zone.clear();
        c.usage = Default::default();
        c.fabric = Default::default();
        c.fabric.layers.truncate(1);
        c.moisture = Default::default();
        c.moisture.hours = 24;
        c.detail.height = 1.;
        licht(c);
        schall(c, z, &room)?;
        let a = bp::expertise::Assembly::from_case(c);
        d.stand.glaser[i] = Some(serde_json::json!({"klima":a.climate,"monat":1,"rippe":false}));
        let mut f = schnitt::Eingabe::aus(c);
        f.bezug = "Eindimensional · Prüfwand".into();
        f.leitwert = Some(c.fabric.u() * c.detail.height);
        d.stand.fem[i] = Some(serde_json::json!(f));
        d.stand.klima[i] = bauteil::Klima::prueffall(&d.studie.project.weather)?;
        let mut f = bp::expertise::File::new(c, "Prüfwand");
        f.site = "Synthetischer Wintertag".into();
        f.assembly.layers.push(bp::expertise::Ply::membrane());
        d.stand.gutachten[i] = Some(serde_json::json!(f));
        d.stand.linie[i] = c
            .junctions()
            .graph
            .lines
            .iter()
            .find(|line| bp::engine::thermal::junction_mesh::estimate(c, line).is_some())
            .map(fingerprint);
    }
    d.pruefung.solver = Some(super::super::dateien::solver()?);
    for i in 0..2 {
        d.studie.selected = i;
        for v in (0..14).filter(|v| !matches!(*v, 2 | 7 | 9)) {
            let mut pruefen = || -> R<()> {
                let lauf = starten(&d, v, egui::Context::default())?;
                match lauf
                    .post
                    .recv_timeout(Duration::from_secs(900))
                    .map_err(|e| e.to_string())??
                {
                    Ausgang::Rechnung(r) => {
                        if !eval::eintragen(&mut d, r) {
                            return Err("Rechenstand".into());
                        }
                    }
                    Ausgang::Feuchte(r) => {
                        let x = eval::anschluss(&r, d.studie.lang);
                        println!(
                            "Anschlüsse · {} von {} mit Messwert",
                            r.rows.iter().filter(|q| q.reading().is_some()).count(),
                            r.rows.len()
                        );
                        d.studie.accept_survey(r).map_err(|e| e.to_string())?;
                        d.zusatz_abgeben(v, lauf.signatur.clone(), x);
                    }
                    Ausgang::Zusatz(x) => {
                        if v == 8 {
                            let year = x["heating_kwh"].as_f64().ok_or("Jahr")?;
                            let sum = x["months"]
                                .as_array()
                                .ok_or("Monate")?
                                .iter()
                                .filter_map(|m| m["heating_kwh"].as_f64())
                                .sum::<f64>();
                            if (year - sum).abs() > 1e-6 {
                                return Err("Monatssumme".into());
                            }
                            println!("Monate · {sum} kWh");
                        }
                        if v == 10 {
                            let psi = x["psi"].as_f64().ok_or("Netz nicht konvergent")?;
                            if psi.abs() > 1e-4 {
                                return Err(format!("Ebene Wand · ψ {psi}"));
                            }
                        }
                        d.zusatz_abgeben(v, lauf.signatur.clone(), x);
                    }
                    _ => return Err("Verfahren".into()),
                }
                Ok(())
            };
            match pruefen() {
                Ok(()) => println!("{i} · {} · berechnet", NAMEN[v]),
                Err(e) => {
                    println!("{i} · {} · {e}", NAMEN[v]);
                    failed.push(v);
                }
            }
        }
    }
    d.studie.selected = 0;
    let dir = bp::store::local().join(format!("Varianten-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("Varianten.kplan");
    d.speichern(&mut p, None)?;
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (doc, book, _) = crate::modellkern::load(&file)?;
    p.load_project(doc, book, "Varianten");
    let mut neu = Daten::laden(&p)?;
    neu.pruefung.solver = Some(super::super::dateien::solver()?);
    for v in (0..14)
        .filter(|v| !matches!(*v, 2 | 7 | 9) && !failed.contains(v))
        .collect::<Vec<_>>()
    {
        fachauftrag::abgleich(&p, v)?;
        let vorher = eval::zeilen(&d, v);
        let r = eval::zeilen(&neu, v);
        if r.is_empty()
            || r != vorher
            || !r.iter().any(|q| q[4] == "0,0000" || q[4] == "0")
        {
            println!(
                "Abgleich · {} · vorher {} und nach Öffnen {} Zeilen",
                NAMEN[v],
                vorher.len(),
                r.len()
            );
            if let Some(i) = (0..r.len().max(vorher.len())).find(|&i| vorher.get(i) != r.get(i)) {
                println!("Zeile {} · {:?} → {:?}", i + 1, vorher.get(i), r.get(i));
            } else {
                println!("Keine auswertbare Nullabweichung");
            }
            failed.push(v);
        } else {
            println!("{} · {} Zeilen identisch", NAMEN[v], r.len());
        }
    }
    println!("{}", eval::export(&neu, &dir, 0)?);
    println!("{}", eval::export(&neu, &dir, 2)?);
    let datei = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "kionovbp"))
        .ok_or("Studie fehlt")?;
    let roh = bp::store::read(&datei, 512).map_err(|e| e.to_string())?;
    let basis = bp::model::Project::from_plan(&neu.original).map_err(|e| e.to_string())?;
    let vorschau = study::Study::preview_import(&roh, &basis).map_err(|e| format!("{e:#}"))?;
    if fingerprint(&vorschau.project.cases) != fingerprint(&neu.studie.project.cases) {
        return Err("Abweichende Eingaben in der Fachstudie".into());
    }
    println!("Fachstudie · beide Varianten identisch");
    for art in [6, 7] {
        println!("{}", eval::export(&neu, &dir, art)?);
    }
    // Every mutation uses a separate copy of the reopened model. No stale
    // value is allowed in a comparison and unaffected records must remain.
    {
        let mut versuch = neu.clone();
        let aktuell =
            |d: &Daten, i: usize, m: Method| d.studie.active(m, i, d.studie.zone).is_some();
        let c = &mut versuch.studie.project.cases[0];
        c.fabric.layers[0].conductivity *= 1.1;
        if aktuell(&versuch, 0, Method::Heat)
            || aktuell(&versuch, 0, Method::Hygro)
            || !aktuell(&versuch, 1, Method::Heat)
            || eval::aktuell(&versuch, 0, 6).is_some()
            || eval::aktuell(&versuch, 0, 13).is_some()
        {
            return Err("Materialwechsel".into());
        }
        versuch = neu.clone();
        let c = &mut versuch.studie.project.cases[0];
        c.fabric.layers.last_mut().ok_or("Schicht fehlt")?.finish = Some(bp::model::Finish {
            reflectance: 0.17,
            alpha: [0.39; 7],
            source: "Oberflächenprobe".into(),
        });
        if aktuell(&versuch, 0, Method::Light)
            || aktuell(&versuch, 0, Method::Sound)
            || !aktuell(&versuch, 0, Method::Heat)
            || !aktuell(&versuch, 1, Method::Light)
            || eval::aktuell(&versuch, 0, 12).is_some()
        {
            return Err("Oberflächenwechsel".into());
        }
        versuch = neu.clone();
        versuch.studie.project.weather = bp::weather::Weather::example();
        if aktuell(&versuch, 0, Method::Hygro)
            || !aktuell(&versuch, 0, Method::Heat)
            || eval::aktuell(&versuch, 1, 8).is_some()
        {
            return Err("Wetterwechsel".into());
        }
        versuch = neu.clone();
        let c = &mut versuch.studie.project.cases[0];
        let k = c.model.zones[z].id.clone();
        c.scene.lighting.insert(
            k,
            Lighting {
                lamps: vec![Lamp {
                    position: [0.5, 0.5, 0.9],
                    lm: 3000.,
                    watts: 30.,
                    maintenance: 0.8,
                    source: "Leuchtenprobe".into(),
                }],
                target_lux: None,
            },
        );
        if aktuell(&versuch, 0, Method::Light)
            || !aktuell(&versuch, 1, Method::Light)
            || !aktuell(&versuch, 0, Method::Heat)
        {
            return Err("Leuchtenwechsel".into());
        }
        versuch = neu.clone();
        versuch.pruefung.solver = None;
        if !eval::zeilen(&versuch, 5).is_empty() || !eval::zeilen(&versuch, 13).is_empty() {
            return Err("Archivvergleich ohne Solver".into());
        }
        println!("Material, Wetter, Leuchte und Solver · veraltete Vergleiche gesperrt");
    }
    let alt = neu.stand.herkunft(0);
    neu.stand.quelle[0] = "A geändert".into();
    neu.quellwechsel(0, alt);
    if neu.studie.records.iter().any(|r| r.case == 0)
        || (6..14).any(|v| eval::aktuell(&neu, 0, v).is_some())
    {
        return Err("Quellwechsel".into());
    }
    {
        let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
        let mut d = Daten::laden(&p)?;
        let e = bp::library::Library::examples().remove(0);
        eingabe::referenzwand(d.studie.lang, &mut d.studie.project.cases[0], &e)?;
        d.stand.quelle[0] = e.wall.source.clone();
        d.stand.ausgabe[0] = e.wall.revision.to_string();
        use bp::klimahaus::static137::{
            review::{self, photos},
            Settings,
        };
        // Test the evidence pipeline with a local synthetic swatch only.
        let swatch = dir.join("Testmuster.png");
        let mut png = png::Encoder::new(
            std::fs::File::create(&swatch).map_err(|e| e.to_string())?,
            8,
            8,
        );
        png.set_color(png::ColorType::Rgb);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .and_then(|mut w| {
                w.write_image_data(&[56, 128, 178].repeat(64))?;
                w.finish()
            })
            .map_err(|e| e.to_string())?;
        let variant = d.studie.project.cases[0].name.clone();
        let data = [(variant, "phase".into(), "Testmuster#1".into(), swatch)];
        photos::attach(&mut d.studie, &data).map_err(|e| e.to_string())?;
        if photos::attach(&mut d.studie, &data).is_ok() {
            return Err("Doppelte Bildzuordnung".into());
        }
        d.speichern(&mut p, None)?;
        let pfad = dir.join("Wand.kplan");
        crate::modellkern::save(&pfad, &p.doc, &p.book, None)?;
        let (doc, book, _) = crate::modellkern::load(&pfad)?;
        p.load_project(doc, book, "Wand");
        let d = Daten::laden(&p)?;
        let q = d.studie.project.cases[0]
            .active_wall()
            .ok_or("Bibliothekswand fehlt")?;
        if fingerprint(q) != fingerprint(&e) || d.stand.quelle[0] != e.wall.source {
            return Err("Bibliothekswand und Quellen prüfen".into());
        }
        let project = &d.studie.project;
        let c = &project.cases[0];
        let cfg = Settings::for_case(project, c);
        let scope = review::scope(project, c, &cfg);
        let bilder = cfg.audit.evidence.get(photos::KEY).ok_or("Foto fehlt")?;
        let index = photos::Index::new(c);
        if bilder.len() != 1
            || bilder[0].scope != scope
            || bilder[0].file().is_err()
            || bilder[0]
                .photo
                .as_ref()
                .is_none_or(|b| b.subject != photos::Subject::Phase)
            || photos::rows(&index, bilder, "neuer Stand", false)
                .iter()
                .any(|r| r.issue.is_none())
            || Settings::for_case(project, &project.cases[1])
                .audit
                .evidence
                .contains_key(photos::KEY)
        {
            return Err("Bildbeleg nach Öffnen".into());
        }
        println!(
            "Wandbibliothek · Aufbau, Produktdaten, Quelle und Phasenbild nach Öffnen identisch"
        );
    }
    for v in [2, 7] {
        if let Err(e) = zonenfall(v, &dir) {
            println!("{} · {e}", NAMEN[v]);
            failed.push(v);
        }
    }
    if !failed.is_empty() {
        return Err(format!("Offen · {failed:?}"));
    }
    Ok(())
}

fn kh_eingaben(d: &mut Daten) -> R<()> {
    use bp::klimahaus::static137 as kh;
    d.studie.project.site = bp::model::Site::preset("IT");
    d.studie.project.site.oriented = true;
    for i in 0..2 {
        d.stand.quelle[i] = "PLAN · Referenzwohnhaus · synthetischer Höhenvergleich".into();
        d.stand.ausgabe[i] = format!(
            "ProCasaClima {} · {}",
            kh::VERSION,
            if i == 0 { "A" } else { "B" }
        );
        let mut cfg = kh::Settings::default();
        cfg.station(2, 1, 9, Some(if i == 0 { 0. } else { 100. }))
            .map_err(|e| e.to_string())?;
        for (addr, v) in [("F13", 4.), ("I6", 2.), ("I7", 3.)] {
            cfg.fields
                .insert(format!("{}!{addr}", kh::OBJECT), kh::Input::Number(v));
        }
        // Synthetic plant from the public 1.3.7 example. No defaults in product data.
        for (sheet, items) in [
            (
                kh::HEAT,
                &[
                    ("J118", 1.),
                    ("J119", 1.),
                    ("J120", 2.4),
                    ("J126", 35.),
                    ("J127", 55.),
                    ("H121", -7.),
                    ("H123", 7.),
                    ("I121", 35.),
                    ("I122", 55.),
                    ("J121", 2.7),
                    ("J122", 1.9),
                    ("J123", 4.5),
                    ("J124", 3.),
                ][..],
            ),
            (kh::COOL, &[("J42", 1.6), ("L38", 1.), ("L7", 1.)]),
            (kh::DHW, &[("F7", 1.)]),
            (
                kh::AIR,
                &[
                    ("J7", 3.),
                    ("D12", 1.),
                    ("G13", 140.),
                    ("G14", 80.),
                    ("G17", 0.36),
                    ("G18", 400.),
                    ("G19", 24.),
                ],
            ),
            (
                kh::SOLAR,
                &[
                    ("G40", 20.),
                    ("G41", 20.),
                    ("G42", 4.),
                    ("G43", 0.),
                    ("G44", 25.),
                ],
            ),
            (kh::LIGHT, &[("M7", 1.)]),
        ] {
            for (k, v) in items {
                cfg.fields
                    .insert(format!("{sheet}!{k}"), kh::Input::Number(*v));
            }
        }
        for (sh, key) in [(kh::HEAT, "L114"), (kh::SOLAR, "L35")] {
            cfg.fields
                .insert(format!("{sh}!{key}"), kh::Input::Flag(true));
        }
        cfg.fields
            .insert(format!("{}!L7", kh::HEAT), kh::Input::Number(7.));
        cfg.north_confirmed = true;
        d.studie.project.cases[i].kh_static = Some(cfg);
    }
    Ok(())
}

fn pruefbauteile(p: &mut Plan, ham: bool) -> R<()> {
    use crate::library::components::{Bindings, Catalogue, Kind};
    let mut model = crate::analyse::Model::from_plan(&p.doc, &p.book);
    model.teilwaende_zuordnen();
    let inv = model.inventory();
    let db = Catalogue::examples();
    let mut parts = Bindings::default();
    for (key, slot) in &inv.0 {
        let code = match slot.kind {
            Kind::Wall => {
                if slot.mm.unwrap_or(360.) > 330. {
                    "AW01"
                } else {
                    "AW04"
                }
            }
            Kind::Door => {
                if model
                    .faces
                    .iter()
                    .filter(|f| f.to.is_none())
                    .any(|f| f.openings.iter().any(|o| format!("T-{}", o.id) == *key))
                {
                    "TE01"
                } else {
                    "TI01"
                }
            }
            Kind::Window => "FE01",
            Kind::Partition => {
                if slot.mm.is_some_and(|x| (x - 120.).abs() > 0.05) {
                    continue;
                }
                "IW01"
            }
            Kind::Floor => "BP01",
            Kind::Slab => "GD01",
            Kind::Roof => "DA01",
        };
        let q = db
            .iter()
            .find(|q| q.part.id == code)
            .ok_or("Bibliotheksbeispiel fehlt")?;
        q.u(slot)?;
        parts.set(key, q)?;
    }
    if ham {
        let curve = &bp::engine::hygro::CURVES[0];
        let mut q = db.iter().find(|q| q.part.id == "AW01").unwrap().clone();
        q.part.id = "HAM36".into();
        q.part.name = "Einlagige 36 cm Prüfwand".into();
        q.part.layers.truncate(1);
        q.part.layers[0].mm = 360.;
        q.part.layers[0].material = "Z".into();
        q.materials.retain(|k, _| k == "Z");
        let m = q.materials.get_mut("Z").unwrap();
        m.name = "Ziegel · OpenHAM".into();
        m.source = curve["source"].as_str().unwrap().into();
        m.lambda = curve["lambda_dry"].as_f64().unwrap();
        m.rho = curve["density"].as_f64().unwrap();
        m.cp = curve["heat_capacity"].as_f64().unwrap();
        m.mu = curve["mu"].as_f64().unwrap();
        q.part.r_db = None;
        q.part.acoustic_source = None;
        for key in ["W-45", "W-46"] {
            parts.set(key, &q)?;
        }
        parts.prune();
    }
    parts.check_geometry(&inv)?;
    let mut book = p.book.clone();
    book.physics = Some(parts);
    p.try_commit_all(p.doc.clone(), book, false)
}

/// Keep the PLAN loads and zone assignments for the public examples. Only
/// the climate inputs and the 24-hour study period are set by the check.
#[cfg(test)]
fn referenzstunden(mut d: Daten, name: &str, n: usize) -> R<()> {
    assert_eq!(d.studie.case().model.zones.len(), n);
    if !d.energie_offen.is_empty() {
        return Err(d.energie_offen.join(" · "));
    }
    let projekt = &mut d.studie.project;
    projekt.site = bp::model::Site::preset("IT");
    projekt.site.oriented = true;
    projekt.weather = bp::weather::Weather::example();
    projekt.weather_site = projekt.weather_key();
    for i in 0..2 {
        d.studie.selected = i;
        d.stand.quelle[i] = "ERA5 Bozen · Prüfzeitraum".into();
        d.stand.ausgabe[i] = "05.12.2020".into();
        let c = &mut d.studie.project.cases[i];
        c.moisture.hours = 24;
        assert_eq!(c.per_zone.len(), n);
        let lauf = starten(&d, 2, egui::Context::default())?;
        let ausgang = lauf.post.recv_timeout(Duration::from_secs(120)).map_err(|e| e.to_string())??;
        let Ausgang::Rechnung(r) = ausgang else { return Err("Raumbilanz fehlt".into()) };
        let Output::Energy(q) = &r.result else { return Err("Stundenwerte fehlen".into()) };
        assert_eq!(q.hours, 24);
        assert_eq!(q.zones.len(), n);
        assert!(q.zones.iter().all(|z| z.len() == 24));
        let sum: f64 = q.zones.iter().flatten().map(|h| h.heat).sum();
        let kuehlen: f64 = q.zones.iter().flatten().map(|h| h.cool).sum();
        assert!(sum.is_finite() && sum > 0. && (q.heat - sum).abs() < 1e-6);
        assert!(kuehlen.is_finite() && kuehlen >= 0. && (q.cool - kuehlen).abs() < 1e-6);
        assert!(q.zones.iter().flatten().all(|h| h.air.is_finite() && h.operative.is_finite()));
        println!("{name} V{} · {n} Räume · 24 h · {sum:.6} kWh Heizen · {kuehlen:.6} kWh Kühlen", i + 1);
        assert!(super::super::auswertung::eintragen(&mut d, r));
    }
    Ok(())
}

/// Use the normal PLAN action with the unmodified room loads, openings and
/// partial walls of the reference house. Only climate input is synthetic.
#[test]
fn wohnhaus_raumhohe_innenwaende_und_energiebilanz() -> R<()> {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    if p.book.zonen.liste.is_empty() {
        crate::zonen::Auftrag::VorschlagUebernehmen.ausfuehren(&mut p)?;
    }
    let d = Daten::laden(&p)?;
    assert!(d.energie_offen.is_empty(), "{:?}", d.energie_offen);
    let m = &d.studie.case().model;
    let mut wand: Vec<_> = m.partitions.iter().map(|f| f.wall).collect();
    wand.sort_unstable();
    assert_eq!(wand, [6, 59]);
    assert!(m.partitions.iter().all(|f| Some(f.from) == f.to));
    // BIM-20, after the remodel. Derive this independently of the PLAN
    // projection so that two equally wrong exports cannot agree unnoticed.
    let k = |id: &str| -> f64 {
        include_str!("../../../Test/BIM-20/Pruefblatt.csv")
            .lines()
            .find_map(|s| {
                let mut z = s.split(';');
                if z.next()? != id { return None; }
                z.nth(1)?.parse().ok()
            })
            .unwrap_or_else(|| panic!("BIM-20 · {id}"))
    };
    let ug = k("R1") + k("R2") + k("R3");
    let eg = k("R4") + k("R5") + k("R7") + k("U4") + k("R9");
    let og = k("R10") - k("R4") + k("U5") + k("U6");
    let boden = ug + eg + og - 2. * k("T3");
    let luft = (ug + eg) * 2.73 + og * 2.50;
    let a: f64 = m.zones.iter().map(|z| z.area).sum();
    let v: f64 = m.zones.iter().map(|z| z.volume).sum();
    assert!((a - boden).abs() < 0.0001, "{a} / {boden} m²");
    assert!((v - luft).abs() < 0.0001, "{v} / {luft} m³");
    println!("BIM-20 · Boden {a:.4} m² · Luft {v:.6} m³");
    referenzstunden(d, "Wohnhaus · W6/W59", 14)
}

#[test]
fn stundenrechnung_der_drei_grossen_referenzgebaeude() -> R<()> {
    let mut befunde = Vec::new();
    for (g, n) in [
        (&crate::referenzbuero::GEBAEUDE, 80),
        (&crate::referenzmehrfamilienhaus::GEBAEUDE, 68),
        (&crate::referenzhotel::GEBAEUDE, 121),
    ] {
        let mut p = crate::referenzgebaeude::bauen(g)?;
        if p.book.zonen.liste.is_empty() {
            crate::zonen::Auftrag::VorschlagUebernehmen.ausfuehren(&mut p)?;
        }
        let d = Daten::laden(&p)?;
        if let Err(e) = referenzstunden(d, &g.name, n) {
            befunde.push(format!("{} · {e}", g.name));
        }
    }
    if befunde.is_empty() { Ok(()) } else { Err(befunde.join("\n")) }
}

fn zonenfall(v: usize, dir: &std::path::Path) -> R<()> {
    use super::super::auswertung as eval;
    let mut p = if v == 2 {
        // ENE-01 defines both rooms, their loads and the door transfer explicitly.
        crate::zonen::pruefhaus::zwei_zonen()?
    } else {
        crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?
    };
    if v == 7 {
        pruefbauteile(&mut p, true)?;
    }
    if p.book.zonen.liste.is_empty() {
        crate::zonen::Auftrag::VorschlagUebernehmen.ausfuehren(&mut p)?;
    }
    let mut d = Daten::laden(&p)?;
    let projekt = &mut d.studie.project;
    projekt.site = bp::model::Site::preset("IT");
    projekt.site.oriented = true;
    projekt.weather = bp::weather::Weather::example();
    projekt.weather_site = projekt.weather_key();
    d.pruefung.solver = super::super::dateien::solver().ok();
    for i in 0..2 {
        d.studie.selected = i;
        d.stand.quelle[i] = "ERA5 Bozen · synthetischer Profilvergleich".into();
        d.stand.ausgabe[i] = format!("05.12.2020 · {}", i + 1);
        let c = &mut d.studie.project.cases[i];
        c.moisture.hours = 24;
        c.moisture.output_hours = 3;
        let count = c.model.zones.len();
        if v == 2 {
            if count != 2 || c.transfers.len() != 1 || c.per_zone.len() != 2 {
                return Err("Zonenbezug".into());
            }
            if i == 1 {
                for u in c.per_zone.values_mut() {
                    u.heat += 1.;
                }
            }
        }
        let lauf = starten(&d, v, egui::Context::default())?;
        match lauf
            .post
            .recv_timeout(Duration::from_secs(900))
            .map_err(|e| e.to_string())??
        {
            Ausgang::Rechnung(r) => {
                if let Output::Energy(q) = &r.result {
                    let sum = q.zones.iter().flatten().map(|h| h.heat).sum::<f64>();
                    if (q.heat - sum).abs() > 1e-6 {
                        return Err("Stundensumme".into());
                    }
                    println!(
                        "{i} · {} Stunden · {} Räume · {sum:.4} kWh Heizen",
                        q.hours, count
                    );
                }
                if !matches!(&r.result,Output::Energy(q) if q.hours==24 && q.zones.len()==count) {
                    return Err("Raumstunden fehlen".into());
                }
                if !eval::eintragen(&mut d, r) {
                    return Err("Rechenstand".into());
                }
            }
            Ausgang::Feuchte(r) => {
                let x = eval::anschluss(&r, d.studie.lang);
                let row = r
                    .rows
                    .iter()
                    .find(|q| q.line.parts == ["W-45", "W-46"])
                    .ok_or("Ecke fehlt")?;
                if let Some(q) = row.reading() {
                    println!(
                        "W45/W46 · {} Zellen · T {:.4} °C · rF {:.4} %",
                        q.cells, q.t, q.rh
                    )
                } else {
                    return Err(format!("Ecke offen · {:?}", row.status));
                }
                d.studie.accept_survey(r).map_err(|e| e.to_string())?;
                d.zusatz_abgeben(v, lauf.signatur.clone(), x);
            }
            _ => return Err("Rechentyp".into()),
        }
    }
    d.speichern(&mut p, None)?;
    let file = dir.join(format!("Varianten-{v}.kplan"));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (doc, book, _) = crate::modellkern::load(&file)?;
    p.load_project(doc, book, "Kontrolle");
    let mut neu = Daten::laden(&p)?;
    neu.pruefung.solver = super::super::dateien::solver().ok();
    fachauftrag::abgleich(&p, v)?;
    let r = eval::zeilen(&neu, v);
    if r.is_empty() || r != eval::zeilen(&d, v) {
        return Err("A/B nach Öffnen".into());
    }
    println!("{} · {} Zeilen nach Öffnen identisch", NAMEN[v], r.len());
    println!("{}", eval::export(&neu, dir, if v == 7 { 8 } else { 0 })?);
    if v == 2 {
        for typ in 0..3 {
            let mut probe = neu.clone();
            probe.studie.selected = 0;
            let c = &mut probe.studie.project.cases[0];
            for u in c.per_zone.values_mut() {
                u.free_floating = typ == 0;
                u.start_hour = 10;
                u.end_hour = 14;
                u.second_period = Some([18, 22]);
                u.max_heat_w = Some(if typ == 1 { 50. } else { 0. });
                u.max_cool_w = if typ == 2 { None } else { Some(0.) };
                if typ == 2 {
                    u.start_t = 32.;
                    u.cool = 25.;
                    u.heat = 19.;
                }
            }
            let lauf = starten(&probe, 2, egui::Context::default())?;
            let Ausgang::Rechnung(r) = lauf
                .post
                .recv_timeout(Duration::from_secs(90))
                .map_err(|e| e.to_string())??
            else {
                return Err("Energie".into());
            };
            let Output::Energy(e) = r.result else {
                return Err("Energiebilanz fehlt".into());
            };
            println!(
                "{} · Heizen {:.5} · Kühlen {:.5} kWh · Heizspitze {:.5} kW",
                ["Frei", "2 × 50 W", "Nur Kühlen"][typ],
                e.heat,
                e.cool,
                e.peak_heat
            );
            if match typ {
                0 => e.heat != 0. || e.cool != 0.,
                1 => e.heat <= 0. || e.peak_heat > 0.100001 || e.cool != 0.,
                _ => e.heat != 0. || e.cool <= 0.,
            } {
                return Err("Konditionierung".into());
            }
        }
    }
    Ok(())
}

// Explicit test assumptions for exposed areas. Bind to the actual model rows.
// Neither the editor nor imported user projects inherit these values.
fn kh_aussen(d: &mut Daten, t: &bp::klimahaus::static137::Template) -> R<()> {
    use bp::klimahaus::static137 as kh;
    let p = &mut d.studie.project;
    for i in 0..2 {
        let mut cfg = kh::Settings::for_case(p, &p.cases[i]);
        let raw = kh::plan(t, p, &p.cases[i], &cfg).map_err(|e| format!("{e:#}"))?;
        let mut calc = t.evaluate(&raw.fields).map_err(|e| e.to_string())?;
        for row in 47..=197 {
            if raw.fields.contains_key(&format!("{}!B{row}", kh::WINDOWS)) {
                let key = t
                    .book
                    .key(kh::SHADE, &format!("D{}", row - 35))
                    .map_err(|e| e.to_string())?;
                let list = calc.options(key).map_err(|e| e.to_string())?;
                let value = list.first().ok_or("Sonnenschutz")?.clone();
                cfg.fields.insert(
                    t.book.label(key),
                    kh::Input::from_value(value).map_err(|e| e.to_string())?,
                );
            }
        }
        for i in 8..=107 {
            if raw.fields.contains_key(&format!("{}!C{i}", kh::OUTSIDE)) {
                for (col, v) in [("H", 0.6), ("I", 0.9), ("J", 1.), ("K", 1.), ("L", 1.)] {
                    cfg.fields
                        .insert(format!("{}!{col}{i}", kh::OUTSIDE), kh::Input::Number(v));
                }
            }
        }
        p.cases[i].kh_static = Some(cfg);
    }
    Ok(())
}
pub(super) fn vorbereitete_flaechen(
    c: &Context,
    d: &mut Daten,
    book: Option<&bp::klimahaus::static137::Template>,
) {
    if nummer(c) != Some(10) {
        return;
    }
    let Some(t) = book else { return };
    let mark = id().with("kh-envelope");
    if c.data(|d| d.get_temp::<bool>(mark)).is_none() {
        kh_aussen(d, t).expect("Synthetische Hülle");
        naturfall(d, t).expect("Nature");
        c.data_mut(|d| d.insert_temp(mark, true));
    }
}

fn laender() -> R<()> {
    use bp::model::{Note, Site};
    let p = crate::zonen::pruefhaus::zwei_zonen()?;
    let mut d = Daten::laden(&p)?;
    d.stand.quelle[0] = "PLAN · Länderprobe".into();
    d.stand.ausgabe[0] = "Synthetische Eingabe".into();
    let dir = bp::store::local().join(format!("Geltung-{}", bp::store::unique()));
    for pkg in bp::rules::all(Lang::De) {
        let s = &mut d.studie;
        s.project.site = Site::preset(&pkg.code);
        s.project.site.region = pkg.areas.first().ok_or("Keine Regionen")?.clone();
        s.lang = if pkg.code == "IT" { Lang::It } else { Lang::De };
        let key = s.project.site.key();
        let quelle = format!("Fachprobe-{}", pkg.code);
        let notes = s.project.notes.entry(key.clone()).or_default();
        notes.insert(
            0,
            Note {
                source: quelle.clone(),
                edition: "1".into(),
                clause: "Probe".into(),
                include: true,
                ..Default::default()
            },
        );
        notes.insert(
            1,
            Note {
                source: "NichtAusgeben".into(),
                ..Default::default()
            },
        );
        let lang = s.lang;
        let ziel = dir.join(&pkg.code);
        super::super::ergebnis::bericht(&d, &ziel)?;
        for name in [
            lang.t("Geltungsbereich-DE.csv", "Ambito-IT.csv"),
            lang.t("Arbeitsbericht-DE.json", "Relazione-IT.json"),
        ] {
            let wert = std::fs::read_to_string(ziel.join(name)).map_err(|e| e.to_string())?;
            if !wert.contains(&quelle)
                || wert.contains("NichtAusgeben")
                || bp::model::COUNTRIES
                    .iter()
                    .any(|code| *code != pkg.code && wert.contains(&format!("Fachprobe-{code}")))
            {
                return Err(format!("Geltung · {} · {name}", pkg.code));
            }
            if name.ends_with("csv") && wert.lines().count() != 14 {
                return Err("Ländertabelle".into());
            }
        }
        println!(
            "{} · 13 Fachgebiete · nur gewählte Quellen · {}",
            pkg.code,
            ziel.display()
        );
    }
    Ok(())
}
