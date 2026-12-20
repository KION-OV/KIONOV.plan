//! Synthetisches Wohnhaus. Alle Geometrien und Lasten sind Übungsdaten.
//! Zeichnung, Umbau, Netze und Ausgabe arbeiten am selben Projekt.
use crate::{
    app::Plan,
    ausgabe::{self, Meta},
    baukoerper::{Body, Kind as BodyKind},
    detail::Book,
    gebaeude::{House, Plane},
    kern::{Doc, Item, Kind, Pt},
    modellkern,
    treppe::Stair,
};

pub(crate) const NAME: &str = "Wohnhaus mit Anbau";

fn storeys(d: &Doc) -> Result<House, String> {
    let mut h = House::new(d)?;
    h.add(d, true)?;
    h.add(d, true)?;
    let ug = h.levels.remove(2);
    h.levels.insert(0, ug);
    h.active = 1;
    h.datum.ground = 1;
    h.datum.planes = vec![
        Plane {
            label: "Gelände am Eingang".into(),
            anchor: None,
            offset: -0.18,
        },
        Plane {
            label: "Installationszone".into(),
            anchor: Some(0),
            offset: 2.28,
        },
        Plane {
            label: "Fensterbank Anbau".into(),
            anchor: Some(1),
            offset: 0.72,
        },
    ];
    for (ix, clear) in [(0, 2.55), (2, 2.75)] {
        let f = &mut h.levels[ix];
        f.clear = clear;
        for i in &mut f.plan.items {
            if i.kind == Kind::Wall {
                i.height = clear;
            }
            // Über und unter dem Eingang keine nach außen öffnende Haustür.
            if i.kind == Kind::Door && i.a.y == 2. && i.b.y == 2. {
                i.kind = Kind::Window;
            }
            if i.kind == Kind::Window {
                (i.sill, i.height) = if ix == 0 { (1.60, 0.68) } else { (0.90, 1.35) };
            }
        }
        // Die Kellerfenster liegen nur an den freien Fassaden.
        if ix == 0 {
            f.plan
                .items
                .retain(|i| !(i.kind == Kind::Window && i.a.x == 12. && i.b.x == 12.));
        }
    }
    for lower in [0, 1] {
        let mut stair = Stair {
            lower,
            rises: if lower == 0 { 16 } else { 18 },
            ..Stair::sample()
        };
        // Gegenläufige Erschließung. Die Öffnung zum Keller muss im EG
        // außerhalb des aufsteigenden Laufs und der Eingangstür bleiben.
        if lower == 0 {
            stair.start = Pt::new(8.76, 3.10);
            stair.end = Pt::new(8.76, 6.83);
        } else {
            stair.start.y = 6.83;
            stair.start.x = 10.16;
            stair.end.x = 10.16;
        }
        stair.optimize(&h, 2.04)?;
        h.stairs.push(stair);
    }
    h.check(d)?;
    Ok(h)
}

fn extension(d: &mut Doc, b: &mut Book) -> Result<(), String> {
    let before = d.clone();
    let stock = b.clone();
    d.items.retain(|i| i.id != 24);
    let point = Pt::new;
    let a = point(12., 2.);
    let c = point(16., 2.);
    let e = point(16., 8.);
    let f = point(12., 8.);
    for (id, a, b) in [(121, a, c), (122, c, e), (123, e, f)] {
        d.items.push(Item {
            id,
            kind: Kind::Wall,
            a,
            b,
            thick: 0.32,
            height: 3.,
            ..Default::default()
        });
    }
    // Die neue Tür trägt eine eigene Identität. Fenster 24 bleibt im Bestand.
    for (id, host, a, b, sill, height) in [
        (124, 121, point(12.8, 2.), point(14.55, 2.), 0.72, 1.58),
        (125, 122, point(16., 2.8), point(16., 5.6), 0.72, 1.58),
        (126, 123, point(15.45, 8.), point(12.85, 8.), 0., 2.30),
        (127, 4, point(12., 5.0), point(12., 3.4), 0., 2.25),
    ] {
        d.items.push(Item {
            back_swing: false,
            id,
            kind: if sill == 0. { Kind::Door } else { Kind::Window },
            host,
            a,
            b,
            sill,
            height,
            thick: if host == 4 { 0.36 } else { 0.32 },
        });
    }
    for (id, kind, a) in [
        (128, Kind::Light, point(14., 5.)),
        (129, Kind::Air, point(15.12, 4.12)),
    ] {
        d.items.push(Item {
            id,
            kind,
            a,
            b: a,
            ..Default::default()
        });
    }
    d.items.push(Item {
        id: 130,
        kind: Kind::Dim,
        a: point(12., 8.75),
        b: point(16., 8.75),
        ..Default::default()
    });
    // Der Türflügel zum Anbau öffnet vom Aufgang weg. Beide Symbole
    // bleiben neben den gestaffelten Läufen lesbar.
    for i in d.items.iter_mut().filter(|i| matches!(i.id, 34 | 36)) {
        i.a.x = 11.24;
        i.b.x = 11.24;
    }
    for i in d.items.iter_mut().filter(|i| matches!(i.id, 27 | 28)) {
        i.a.x = 16.75;
        i.b.x = 16.75;
    }
    // Beispiel einer Sanierung im Haupthaus. Öffnung und Bezugswand bleiben erhalten.
    if let Some(i) = d.items.iter_mut().find(|i| i.id == 21) {
        i.sill = 0.82;
        i.height = 1.58;
    }
    crate::identitaet::reconcile(&before, &stock, d, b);
    let mut base = Body::new(BodyKind::Slab, vec![a, c, e, f], b);
    base.label = "Bodenplatte Anbau".into();
    let mut canopy = Body::new(
        BodyKind::Slab,
        vec![a, point(16.24, 2.), point(16.24, 8.24), point(12., 8.24)],
        b,
    );
    canopy.label = "Flachdach Anbau".into();
    canopy.z = 3. + canopy.depth;
    let mut roof = Body::new(
        BodyKind::Roof,
        vec![
            point(-0.3, -0.3),
            point(8.3, -0.3),
            point(8.3, 1.70),
            point(12.30, 1.70),
            point(12.30, 8.30),
            point(-0.3, 8.30),
        ],
        b,
    );
    roof.label = "Satteldach Haupthaus".into();
    roof.level = Some(b.identity.part("storey", 2));
    let h = b.house.as_ref().ok_or("Das Haus fehlt.")?;
    roof.pitch = 27.;
    roof.z = h.levels[2].clear + h.roof.depth() + roof.depth * roof.area_factor();
    roof.angle = 90.;
    b.volumes.bodies = vec![base, canopy, roof];
    h.check(d)?;
    b.volumes.validate()?;
    b.volumes.validate_levels(b)
}

pub(crate) fn project() -> Result<(Doc, Book), String> {
    let mut d = crate::beispiel::haus();
    let h = storeys(&d)?;
    let mut b = Book {
        meta: Meta::project(NAME),
        section: Some(h.stairs[1].line()),
        house: Some(h),
        ..Book::default()
    };
    b.meta.format = 1; // A2 bei 1:50 für das vergrößerte Erdgeschoss.
    b.meta.door_mm = 900;
    b.meta.sill_mm = 800;
    b.meta.code = "WH-01".into();
    crate::identitaet::reconcile(&Doc::default(), &Book::default(), &d, &mut b);
    b.phases = crate::phasen::Baseline::read(&d, &b);
    b.phases.validate()?;
    extension(&mut d, &mut b)?;
    b.tech = crate::technik::Systems::sample(&d, &b);
    b.sync(&d);
    b.rooms = crate::raumdaten::RoomBook::residence(&d, &b)?;
    b.network = crate::netze::Network::residence(&d, &b)?;
    b.structure = crate::gliederung::Structure::residence(&b)?;
    b.survey = crate::aufmass::Survey::residence(&b, &d)?;
    modellkern::BuildingModel::new(&d, &b)?;
    Ok((d, b))
}

impl Plan {
    pub(crate) fn show_residence(&mut self, d: Doc, b: Book) {
        self.load_project(d, b, NAME);
        self.perspective = true;
        self.bau.gap = 0.;
        self.bau.cap = true;
        self.ng.stamps = true;
        self.ng.agenda = false;
        self.view.pitch = 0.46;
        self.view.yaw = -0.65;
    }
}

pub(crate) fn export() -> Result<(), String> {
    let (d, b) = project()?;
    let parent = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Wohnhaus");
    std::fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let mut files = ausgabe::package(&d, &b)?;
    files.extend(crate::phasen::export(&d, &b));
    files.push(("Messungen.csv".into(), b.survey.report_csv(&d, &b)));
    let output = ausgabe::save_folder(&parent, env!("CARGO_PKG_VERSION"), files)?;
    let path = output.join("Wohnhaus.kplan");
    let r = modellkern::save(&path, &d, &b, None)?;
    let (rd, rb, rev) = modellkern::load(&path)?;
    if (rd, rb) != (d, b) || r.revision != rev {
        return Err("Kontrolle des gespeicherten Wohnhauses fehlgeschlagen.".into());
    }
    println!("{}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anschlag_bleibt_beim_bearbeiten_auf_der_richtigen_seite_des_treppenlaufs() {
        let (d, b) = project().unwrap();
        let stair = &b.house.as_ref().unwrap().stairs[1];
        let (_, max) = stair.bounds();
        let door = d.items.iter().find(|i| i.id == 127).unwrap();
        let normal = |i: &Item| Pt::new(i.a.y - i.b.y, i.b.x - i.a.x);
        assert!(normal(door).x > 0.);
        assert!(door.a.x - 0.18 - max.x > 1.);
        let shifted = crate::kern::apply(
            &d,
            &[crate::kern::Op::Move {
                id: 127,
                dx: 0.,
                dy: 0.15,
            }],
        )
        .unwrap();
        let next = shifted.items.iter().find(|i| i.id == 127).unwrap();
        assert!(normal(next).x > 0.);
        assert!((next.a.y - 5.15).abs() < 0.000001);
    }
    #[test]
    fn haus_mit_bestand_anbau_und_technik_bis_zum_planpaket() {
        let (d, b) = project().unwrap();
        let h = b.house.as_ref().unwrap();
        assert_eq!(h.active, 1);
        assert!(h.z(0) < 0. && h.z(1) == 0. && h.z(2) > 3.);
        assert_eq!(h.stairs.len(), 2);
        assert_eq!(b.volumes.bodies.len(), 3);
        assert!(!b.network.is_empty());
        assert_eq!(b.rooms.pending(), 0);
        let files = ausgabe::package(&d, &b).unwrap();
        let get = |ending: &str| {
            String::from_utf8_lossy(&files.iter().find(|(k, _)| k.ends_with(ending)).unwrap().1)
        };
        assert!(get(".ifc").contains("1. UG"));
        assert!(get("-Rooms.csv").contains("Wintergarten"));
        assert!(get("-Quantities.csv").contains("1. UG"));
        assert!(get("Anschluesse.csv").contains("1. UG"));
        let changes = crate::phasen::export(&d, &b);
        let csv = String::from_utf8_lossy(&changes[0].1);
        assert!(csv
            .lines()
            .any(|l| l.contains("Rückbau") && l.contains(";24;")));
        assert!(csv
            .lines()
            .any(|l| l.contains("Neubau") && l.contains(";127;")));
        assert_eq!(
            changes.iter().filter(|(k, _)| k.ends_with(".svg")).count(),
            21
        );
        let (rd, rb) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
        assert_eq!(rd, d);
        assert_eq!(rb, b);
    }
}
