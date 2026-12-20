//! Synthetische Büroflügel mit Mittelgang. Gleiche Geometrie im Editor und im Prüfstand.
use super::*;
use crate::kern::Kind::*;
use serde_json::json;
use std::path::PathBuf;
mod ki;
#[cfg(test)]
mod tests;
pub(crate) fn example() -> Result<(Doc, Book), String> {
    Size::new("gross")?.build()
}
pub(crate) fn complex() -> Result<(Doc, Book), String> {
    Size::new("komplex")?.build()
}
pub(crate) fn example_xxl() -> Result<(Doc, Book), String> {
    Size::new("xxl")?.build()
}

#[derive(Clone, Copy)]
pub struct Size {
    bays: usize,
    wings: usize,
    floors: usize,
}
impl Size {
    fn new(name: &str) -> Result<Self, String> {
        let (bays, wings, floors) = match name {
            "klein" => (12, 2, 2),
            "mittel" => (30, 6, 4),
            "gross" => (40, 12, 8),
            "xxl" => (80, 12, 8),
            "komplex" => (89, 16, 25),
            _ => return Err("Modellgröße unbekannt".into()),
        };
        Ok(Self {
            bays,
            wings,
            floors,
        })
    }
    fn rooms(self) -> usize {
        (self.bays * 2 + 1) * self.wings
    }
    // Lichte Maße aus der Achsteilung in mm. Unabhängig vom Polygonversatz.
    fn net(self) -> f64 {
        let n = self.bays as u64;
        (self.wings as u64 * (2 * (4350 * n - 210) * 5730 + (4500 * n - 360) * 2320)) as f64 / 1e6
    }
    fn per_level(self) -> usize {
        (self.bays * 14 + 4) * self.wings
    }
    fn width(self) -> f64 {
        self.bays as f64 * 4.5
    }
    fn depth(self) -> f64 {
        (self.wings - 1) as f64 * 21. + 14.5
    }
    fn build(self) -> Result<(Doc, Book), String> {
        let mut active = Doc::default();
        let mut levels = vec![];
        let ring = vec![
            Pt::new(0., 0.),
            Pt::new(self.width(), 0.),
            Pt::new(self.width(), self.depth()),
            Pt::new(0., self.depth()),
        ];
        let mut id = 0u32;
        for level in 0..self.floors {
            let mut plan = Doc {
                items: Vec::with_capacity(self.per_level()),
            };
            let mut add = |kind: Kind, a: Pt, b: Pt, host: u32, thick: f64| {
                id += 1;
                let (height, sill) = match kind {
                    Door => (2.125, 0.),
                    Window => (1.5, 0.875),
                    _ => (3., 0.),
                };
                plan.items.push(Item {
                    back_swing: false,
                    id,
                    kind,
                    a,
                    b,
                    host,
                    thick,
                    height,
                    sill,
                });
                id
            };
            for wing in 0..self.wings {
                let y = wing as f64 * 21.;
                for (outer, inner) in [(y, y + 6.), (y + 14.5, y + 8.5)] {
                    for bay in 0..self.bays {
                        let x = bay as f64 * 4.5;
                        let p = |dx: f64, y| Pt::new(x + dx, y);
                        let facade = add(Wall, p(0., outer), p(4.5, outer), 0, 0.36);
                        let hallway = add(Wall, p(0., inner), p(4.5, inner), 0, 0.18);
                        add(
                            Wall,
                            p(0., outer),
                            p(0., inner),
                            0,
                            if bay == 0 { 0.36 } else { 0.15 },
                        );
                        let edge = if (bay + wing + level) % 3 == 0 {
                            1.25
                        } else {
                            1.125
                        };
                        add(Window, p(edge, outer), p(4.5 - edge, outer), facade, 0.36);
                        add(Door, p(0.5, inner), p(1.5, inner), hallway, 0.18);
                        let light = p(2.25, (outer + inner) * 0.5);
                        let air = p(3.125, (outer + inner * 3.) * 0.25);
                        add(Light, light, light, 0, 0.1);
                        add(Air, air, air, 0, 0.1);
                    }
                    add(
                        Wall,
                        Pt::new(self.width(), outer),
                        Pt::new(self.width(), inner),
                        0,
                        0.36,
                    );
                }
                for x in [0., self.width()] {
                    add(Wall, Pt::new(x, y + 6.), Pt::new(x, y + 8.5), 0, 0.36);
                }
            }
            if level == 0 {
                std::mem::swap(&mut plan, &mut active);
            }
            levels.push(Floor {
                clear: 3.,
                plate: Plate::from_outline(ring.clone(), false),
                plan: plan.into(),
            });
        }
        let house = House {
            datum: Default::default(),
            active: 0,
            levels,
            stairs: vec![],
            stair_log: vec![],
            roof: Plate::from_outline(ring, true),
        };
        house.check(&active)?;
        let mut b = Book::default();
        b.meta = crate::ausgabe::Meta::project("Büropark · Modellversuch");
        b.house = Some(house);
        b.tech = crate::technik::Systems::sample(&active, &b);
        b.sync(&active);
        Ok((active, b))
    }
}
pub(super) fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Campus")
}
fn frame(c: &Context, d: &Doc, b: &Book, size: Size, i: usize, zoom: bool) -> usize {
    let out = c.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let k = if zoom {
                    36.
                } else {
                    (1380. / size.width()).min(840. / size.depth()) as f32
                };
                let origin = pos2(16. + i as f32, 18.);
                crate::planbild::draw_layers(ui.painter(), d, b, origin, k, None, &[], None);
            });
        },
    );
    let count = out.shapes.len();
    black_box(c.tessellate(out.shapes, out.pixels_per_point));
    count
}
fn probe(size: Size, name: &str) -> Result<(), String> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    let (d, b) = size.build()?;
    let n = size.per_level();
    if d.items.len() != n {
        return Err("Stückzahl".into());
    }
    p.load_project(d.clone(), b.clone(), "Büropark");
    let mut runs = Vec::new();
    let path = root().join(format!("{name}.json"));
    let bytes = detail::encode(&d, &b).into_bytes();
    let rooms = crate::raeume::erkennen(&d);
    let net = rooms.iter().map(|r| r.flaeche).sum::<f64>();
    let correct = rooms.iter().all(|r| r.innen) && (net - size.net()).abs() < 1e-5;
    let mut results = json!({"name":name,"version":env!("CARGO_PKG_VERSION"),"geschosse":size.floors,
        "bueros_pro_geschoss":size.bays*2*size.wings,"flure_pro_geschoss":size.wings,
        "objekte":size.floors*n,"aktiv":n,"waende_aktiv":d.items.iter().filter(|i|i.kind==Wall).count(),
        "bytes":bytes.len(),"raeume_soll_aktiv":size.rooms(),"raeume_ist_aktiv":rooms.len(),
        "raeume_mit_innenkante":rooms.iter().filter(|r|r.innen).count(),"innenflaeche_m2":net,
        "soll_innenflaeche_m2":size.net(),"vollstaendig":false});
    let save = |v: &serde_json::Value| {
        std::fs::write(&path, serde_json::to_vec_pretty(v).unwrap()).map_err(|e| e.to_string())
    };
    save(&results)?;
    let mut record = |r: serde_json::Value| -> Result<(), String> {
        runs.push(r);
        results["messungen"] = json!(&runs);
        save(&results)
    };
    record(measure("Räume erkennen", 12, |_| {
        black_box(crate::raeume::erkennen(&d));
        Ok(())
    }))?;
    record(measure("Fang und Treffertest", 80, |i| {
        let at = Pt::new((i % size.bays) as f64 * 4.5 + 0.02, 6.01);
        black_box(kern::snap(&d, at, 0.10, 0.01, None));
        if kern::hit(&d, at, 0.1).is_none() {
            return Err("Kein Wandtreffer".into());
        }
        Ok(())
    }))?;
    for (zoom, label) in [(true, "Planausschnitt"), (false, "Übersicht")] {
        record(measure(label, 20, |i| {
            if frame(&c, &d, &b, size, i, zoom) < 5 {
                return Err("Leeres Bild".into());
            }
            Ok(())
        }))?;
    }
    let id = d.items.iter().rev().find(|i| i.kind == Window).unwrap().id;
    record(measure("Fenster verschieben und zurücknehmen", 20, |_| {
        if !p.execute(&[Op::Move {
            id,
            dx: 0.125,
            dy: 0.,
        }]) || p.doc == d
        {
            return Err(format!("Verschieben fehlgeschlagen {:?}", p.notice));
        }
        p.history(false);
        if p.doc != d || p.book != b {
            return Err("Rücknahme unvollständig".into());
        }
        Ok(())
    }))?;
    let expected = kern::apply(
        &d,
        &[Op::Move {
            id,
            dx: 0.125,
            dy: 0.,
        }],
    )?;
    record(measure("Direktvorschau DE und IT", 20, |i| {
        p.select(Some(id));
        p.prompt = if i % 2 == 0 {
            "Verschiebe dieses Fenster um 12,5 cm nach rechts."
        } else {
            "Sposta questa finestra di 125 mm a destra."
        }
        .into();
        p.start_ai(&c);
        if p.job.is_some()
            || p.server.is_some()
            || !p.proposal.as_ref().is_some_and(|v| v.next == expected)
        {
            return Err(format!("Fehler im Maßbefehl {:?}", p.notice));
        }
        p.resolve(false);
        if p.doc != d || p.book != b {
            return Err("Ablehnung unvollständig".into());
        }
        Ok(())
    }))?;
    record(measure("Projekt dekodieren", 5, |_| {
        let (rd, rb) = detail::decode(black_box(&bytes))?;
        if rd != d || rb != b {
            return Err("Projekt nach dem Öffnen verändert".into());
        }
        Ok(())
    }))?;
    let model = root().join(format!("Bueropark-{name}.json"));
    let clock = Instant::now();
    let written = p.save_to(&model, "json");
    results["speichern_ms"] = json!(clock.elapsed().as_millis());
    results["speicherfehler"] = json!(written.as_ref().err());
    let mut again = Plan::new(&c);
    again.request_path(model);
    let identical = again.doc == d && again.book == b;
    results["erneut_geoeffnet"] = json!(identical);
    let mut floors = Vec::new();
    if identical {
        let house = again.book.house.as_ref().unwrap();
        for ix in 0..house.levels.len() {
            let r = crate::raeume::mit_oeffnung(house.doc(&again.doc, ix), Some(house), ix);
            floors.push(json!({"ebene":ix,"raeume":r.len(),"flaeche_m2":r.iter().map(|r|r.flaeche).sum::<f64>(),
                "ok":r.len()==size.rooms() && r.iter().all(|r|r.innen) && (r.iter().map(|r|r.flaeche).sum::<f64>()-size.net()).abs()<1e-5}));
        }
    }
    results["geschosse_geprueft"] = json!(floors);
    let passed = correct
        && written.is_ok()
        && identical
        && floors.iter().all(|f| f["ok"] == true)
        && size.rooms() == rooms.len()
        && runs.iter().all(|v| v["fehler"] == json!([]));
    results["vollstaendig"] = json!(passed);
    save(&results)?;
    if !passed {
        return Err("Abweichung im Prüfprotokoll".into());
    }
    Ok(())
}
pub fn cli(name: &str) -> i32 {
    let dir = root();
    if std::fs::create_dir_all(&dir).is_err() {
        return 2;
    }
    let run = || -> Result<(), String> {
        if name == "drehen" {
            let out = dir.join("Drehen");
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for name in ["klein", "gross", "xxl"] {
                let size = Size::new(name)?;
                let (d, b) = size.build()?;
                crate::raum::profil::run(&out, name, &d, &b, size.per_level() * size.floors)?;
            }
            return Ok(());
        }
        if name == "ki" {
            return ki::run();
        }
        let size = Size::new(name)?;
        probe(size, name)
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            let _ = std::fs::write(dir.join("Letzter-Fehler.txt"), e);
            1
        }
    }
}
