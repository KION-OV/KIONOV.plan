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
const TITEL: [&str; 10] = [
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
];
fn id() -> Id {
    Id::new("bauphysik-fensterprobe")
}
pub(crate) fn anlegen(c: &Context) {
    let dir = bp::store::local().join(format!("Fenster-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).expect("Bildbeleg");
    println!("{}", dir.display());
    let serie = Serie {
        dir,
        index: 0,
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
pub(super) fn eingabe(c: &Context, a: &mut Arbeitsplatz, d: &mut Daten) {
    let Some(i) = nummer(c) else { return };
    if i == 6 {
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
pub(super) fn stand(c: &Context, entwurf: bool, seite: usize, meldung: &str) {
    if let Some(i) = nummer(c) {
        let ok = match i {
            0 => true,
            1 => entwurf,
            _ => seite == 2 && meldung == "Berechnet · Entwurf",
        };
        c.data_mut(|d| d.insert_temp(id(), (ok, meldung.to_owned())));
    }
}
pub(crate) fn bild(p: &mut Plan, c: &Context) -> bool {
    let Some(probe) = c.data(|d| d.get_temp::<Probe>(id())) else {
        return false;
    };
    c.request_repaint_after(Duration::from_millis(45));
    let mut r = probe.lock().unwrap();
    let i = r.index;
    if i >= TITEL.len() {
        std::process::exit(if r.fehler { 2 } else { 0 })
    }
    if r.start.elapsed().as_secs() > 180 {
        std::process::exit(3)
    }
    if r.frames == 0 {
        c.data_mut(|d| {
            d.insert_temp(id(), i);
            d.insert_temp(id(), (false, String::new()));
            for name in ["Vorschau", "Rechnen", "Breite"] {
                d.remove::<egui::Pos2>(id().with(name));
            }
        });
        if !matches!(i, 1 | 2) {
            let g = match i {
                3 => &crate::referenzbuero::GEBAEUDE,
                4 => &crate::referenzmehrfamilienhaus::GEBAEUDE,
                5 => &crate::referenzhotel::GEBAEUDE,
                _ => &crate::referenzwohnhaus::GEBAEUDE,
            };
            let q = crate::referenzgebaeude::bauen(g).expect("Referenzgebäude");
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
            p.open_analysis();
            p.analysis.tab = 6;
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
            let path = r.dir.join(format!("{}.png", TITEL[i]));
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
            r.index += 1;
            r.wartet = false;
            r.start = Instant::now();
        }
    } else {
        if i == 1 && r.frames == 6 {
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(id().with("Breite"))) {
                crate::fensterprobe::bedienbild::zahl(c, pos, "3.00");
            }
        }
        if i > 0 && r.frames == if i == 1 { 18 } else { 7 } {
            let key = id().with(if i == 1 { "Vorschau" } else { "Rechnen" });
            if let Some(pos) = c.data(|d| d.get_temp::<egui::Pos2>(key)) {
                println!("{} · Klick {:?}", TITEL[i], pos);
                crate::fensterprobe::bedienbild::zeiger(c, pos, Some(egui::PointerButton::Primary));
            }
        }
        let (ok, m) = c
            .data(|d| d.get_temp::<(bool, String)>(id()))
            .unwrap_or_default();
        if r.frames >= (if i == 1 { 25 } else { 14 })
            && (ok
                || r.start.elapsed().as_secs() > 75
                || (!m.is_empty() && !m.starts_with("Vorschau")))
        {
            r.fehler |= !ok;
            println!("{} · {ok} · {m}", TITEL[i]);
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
    if eingabe::profil(c, restaurant, &ids.iter().cloned().collect(), &schutz).is_ok()
        || fingerprint(&c.per_zone) != alt
    {
        return Err("Ausnahme überschrieben".into());
    }
    eingabe::profil(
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
