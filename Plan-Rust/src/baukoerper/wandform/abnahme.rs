//! BIM-10 · Abnahmeprüfungen für veränderliche Wände. Ein Test je Abnahmepunkt,
//! nur synthetische Beispiele. Bericht: Plan-Rust/Test/BIM-10/Abnahme.md
use super::*;
use crate::{app::Plan, kern::Op};
use eframe::egui::Context;

fn near(a: f64, b: f64, e: f64) {
    assert!(
        (a - b).abs() <= e,
        "Soll {b:.12}, ist {a:.12} · Fehler {:.3e}",
        a - b
    )
}
fn wall(id: u32, a: Pt, b: Pt, thick: f64, height: f64) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a,
        b,
        thick,
        height,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn opening(id: u32, host: u32, kind: Kind, x: [f64; 2], sill: f64, height: f64) -> Item {
    Item {
        id,
        kind,
        a: Pt::new(x[0], 0.),
        b: Pt::new(x[1], 0.),
        thick: 0.08,
        height,
        sill,
        host,
        back_swing: false,
    }
}
/// Pultdachfläche, deren Unterseite in x ansteigt. Synthetische Werte.
fn roof() -> Body {
    Body {
        id: "dach-bim10".into(),
        label: "Pultdach".into(),
        kind: BodyKind::Roof,
        level: None,
        z: 3.2,
        depth: 0.2,
        ring: vec![
            Pt::new(-1., -3.),
            Pt::new(15., -3.),
            Pt::new(15., 4.),
            Pt::new(-1., 4.),
        ],
        cuts: vec![],
        pitch: 17.,
        angle: 90.,
        ridge: 0.5,
        clear: 2.6,
        wall: 0.24,
        gable: None,
    }
}
/// Dachunterseite abzüglich Fuge an einem Grundrisspunkt.
fn underside(r: &Body, x: f64, gap: f64) -> f64 {
    r.z + (x + 1.) * r.pitch.to_radians().tan() - r.depth / r.pitch.to_radians().cos() - gap
}
fn manifold(m: &Geometry) {
    let pt = |(p, z): Point| {
        [
            (p.x * 1e8).round() as i64,
            (p.y * 1e8).round() as i64,
            (z * 1e8).round() as i64,
        ]
    };
    let mut edges = BTreeMap::new();
    for t in &m.faces {
        for i in 0..3 {
            let (a, b) = (pt(t.points[i]), pt(t.points[(i + 1) % 3]));
            assert_ne!(a, b, "Nullkante");
            let e = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
            if a < b {
                e.0 += 1
            } else {
                e.1 += 1
            }
        }
    }
    for (e, v) in edges {
        assert_eq!(v, (1, 1), "Offene oder doppelte Kante {e:?}")
    }
}
fn area(t: &Tri) -> f64 {
    let [(a, za), (b, zb), (c, zc)] = t.points;
    let u = [b.x - a.x, b.y - a.y, zb - za];
    let v = [c.x - a.x, c.y - a.y, zc - za];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
}
/// Simpson je Abschnitt. Die Schnittfläche ist zwischen den Laibungskanten
/// höchstens quadratisch in s, die Regel ist dort exakt.
fn simpson(cuts: &[f64], f: impl Fn(f64) -> f64) -> f64 {
    cuts.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let n = 64;
            let h = (b - a) / n as f64;
            (0..n)
                .map(|i| {
                    let x = a + h * i as f64;
                    h / 6. * (f(x + 1e-12) + 4. * f(x + h * 0.5) + f(x + h - 1e-12))
                })
                .sum::<f64>()
        })
        .sum()
}
/// Geneigte Wand mit 300 mm unter einer Pultdachfläche, Fenster 1,20 × 1,30 m
/// mit außen um 150 mm (A) und 100 mm (B) aufgeweiteter Laibung.
fn sloped() -> (Item, Item, Profile, Body) {
    let r = roof();
    let w = wall(101, Pt::new(0.5, 0.), Pt::new(6.5, 0.), 0.3, 3.);
    let o = opening(202, 101, Kind::Window, [2.5, 3.7], 0.9, 1.3);
    let mut p = Profile {
        key: "pruefung-101".into(),
        lean: 0.08,
        head: Some(Head {
            roof: r.id.clone(),
            gap: 0.02,
        }),
        ..Profile::default()
    };
    p.openings.insert(202, Splay { start: 0.15, end: 0.1 });
    (w, o, p, r)
}

#[test]
fn abnahme_1_geneigte_wand_unter_dach_mit_schraeger_laibung() {
    let (w, o, p, r) = sloped();
    let v = Wall::build(&w, &[&o], &p, Some((&r, r.z))).unwrap();
    let h = v.holes[0];
    // Geometrie: Stationen der Laibung je Wandseite und Anschluss am Dach.
    near(h.left[0], 2.0 - 0.15, 1e-12);
    near(h.left[1], 2.0, 1e-12);
    near(h.right[0], 3.2 + 0.1, 1e-12);
    near(h.right[1], 3.2, 1e-12);
    for s in [0., 1.85, 2.6, 4.4, 6.] {
        for q in [0., 0.5, 1.] {
            let (pt, z) = v.at(s, q, v.top(s, q));
            near(z, underside(&r, pt.x, 0.02), 1e-10);
        }
    }
    assert!(v.clearance(h) > 1.);
    // 3D-Körper: geschlossenes Netz, Volumen wie das Aufmaß.
    let m = v.quantify();
    let g = v.mesh(0.0001).unwrap();
    manifold(&g);
    near(g.signed_volume(), m.volume, 1e-8);
    let mut diff = v.gross_mesh(0.0001).unwrap().signed_volume();
    let void = v.void_mesh(202, 0.0001).unwrap();
    manifold(&void);
    diff -= void.signed_volume();
    near(diff, m.volume, 1e-8);
    // Die schräge Laibung verbindet die äußere mit der inneren Station.
    let reveal: Vec<_> = g
        .faces
        .iter()
        .filter(|t| t.layer == Layer::Reveal(202))
        .flat_map(|t| t.points)
        .collect();
    let station = |p: Pt| p.x - 0.5;
    for (s, side) in [(1.85, 0.), (2.0, 1.), (3.3, 0.), (3.2, 1.)] {
        assert!(
            reveal.iter().any(|(p, z)| (station(*p) - s).abs() < 1e-9
                && (p.y - v.offset(s, side, *z)).abs() < 1e-9),
            "Laibungskante bei {s} fehlt"
        );
    }
    // Schnitt mitten durch die Öffnung: Brüstung und Sturz über die volle Tiefe.
    let t = 0.3;
    let s = 2.6;
    let cut = v.section(s);
    assert_eq!(cut.opening, Some(202));
    assert_eq!(cut.parts.len(), 2);
    let top = (v.top(s, 0.) + v.top(s, 1.)) * 0.5;
    near(cut.area(), t * 0.9 + t * (top - 2.2), 1e-12);
    // Schnitt in der Aufweitung: Nur das äußere Drittel liegt in der Öffnung.
    let s = 1.9;
    let cut = v.section(s);
    assert_eq!(cut.parts.len(), 3);
    let top = (v.top(s, 0.) + v.top(s, 1.)) * 0.5;
    near(cut.area(), t * top - t / 3. * 1.3, 1e-12);
    // Schnitt neben der Öffnung: Fuß lotrecht versetzt, Kopf entlang der Dachschräge.
    let cut = v.section(5.);
    assert_eq!(cut.opening, None);
    let [a, b, c, d] = [0, 1, 2, 3].map(|i| cut.parts[0][i]);
    near(b[0] - a[0], t, 1e-12);
    near(d[0] - a[0], d[1] * 0.08, 1e-12);
    near(c[1], v.top(5., 1.), 1e-12);
    // Mengen: Integral der Schnittflächen entlang der Achse gleich Modellvolumen.
    let l = v.length();
    let integral = simpson(&[0., 1.85, 2.0, 3.2, 3.3, l], |s| v.section(s).area());
    near(integral, m.volume, 1e-9);
}

#[test]
fn abnahme_2_nettoflaechen_beider_seiten_mit_laibungen() {
    let (w, o, p, r) = sloped();
    let v = Wall::build(&w, &[&o], &p, Some((&r, r.z))).unwrap();
    let m = v.quantify();
    // Öffnungsabzug je Seite, unabhängig von Hand gerechnet. Die Seitenflächen
    // sind um den Anlauf geneigt, die Öffnung selbst bleibt lotrecht begrenzt.
    let slope = 1f64.hypot(0.08);
    near(m.abzug()[0], (1.2 + 0.25) * 1.3 * slope, 1e-12);
    near(m.abzug()[1], 1.2 * 1.3 * slope, 1e-12);
    // Kontrollrechnung über die Dreiecke des 3D-Körpers je Fläche.
    let g = v.mesh(0.0001).unwrap();
    let sum = |f: &dyn Fn(Layer) -> bool| g.faces.iter().filter(|t| f(t.layer)).map(area).sum::<f64>();
    near(sum(&|l| matches!(l, Layer::Outer(_))), m.net[0], 1e-9);
    near(sum(&|l| l == Layer::Inner), m.net[1], 1e-9);
    near(sum(&|l| l == Layer::Reveal(202)), m.laibung(), 1e-9);
    let gross = v.gross_mesh(0.0001).unwrap();
    let both = |l: Layer| {
        gross
            .faces
            .iter()
            .filter(|t| t.layer == l)
            .map(area)
            .sum::<f64>()
    };
    near(both(Layer::Outer(Finish::Plaster)), m.gross[0], 1e-9);
    near(both(Layer::Inner), m.gross[1], 1e-9);
    assert!(m.net[0] < m.net[1], "Die aufgeweitete Seite verliert mehr Fläche.");
    // Leibungen sind schräg: außen 150 bzw. 100 mm breiter als innen.
    let jamb = 1.3 * slope;
    assert!(m.jambs > 2. * 0.3 * jamb);
    near(m.soffits, m.sills, 1e-12);
    let text = m.bericht();
    assert!(text.contains("Seite rechts von A → B netto") && text.contains("Laibungen"));
    // Ausgabe im Mengenauszug über das Projektmodell.
    let mut plan = Plan::new(&Context::default());
    let mut book = Book::default();
    book.volumes.bodies.push(r.clone());
    plan.load_project(
        Doc {
            items: vec![w.clone(), o.clone()],
        },
        book,
        "BIM-10 Abnahme",
    );
    let note = plan.wandform_setzen(101, Some(p.clone()), false).unwrap();
    assert!(note.contains("Seite links"), "{note}");
    let tables = crate::mengen::tables(&plan.doc, &plan.book, &Default::default());
    let rows = &tables[1].rows;
    let cell = |name: &str, col: usize| {
        rows.iter()
            .find(|r| r[1].ends_with(name))
            .unwrap_or_else(|| panic!("{name} fehlt in {rows:?}"))[col]
            .clone()
    };
    let fmt = |x: f64| format!("{x:.4}").replace('.', ",");
    assert_eq!(cell("Seite rechts von A → B", 6), fmt(m.net[0]));
    assert_eq!(cell("Seite links von A → B", 6), fmt(m.net[1]));
    assert_eq!(cell("Seite rechts von A → B", 5), fmt(m.abzug()[0]));
    assert_eq!(cell("Laibungen", 6), fmt(m.laibung()));
    assert_eq!(cell("Modellkörper", 7), fmt(m.volume));
}

/// Raumentwurf mit Einrichtung. Eine lokale Wandform bleibt bei einer
/// Dickenänderung erhalten, neu belegte Stellplätze werden erkannt.
#[test]
fn abnahme_3_lokale_ausnahme_und_neu_belegte_stellplaetze() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.room_design_case().unwrap();
    p.furnish_floor(false).unwrap();
    // Das aktive Geschoss mit der Einrichtung.
    let walls: Vec<Item> = p
        .doc
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .cloned()
        .collect();
    assert!(!walls.is_empty());
    // Neu belegte Stellplätze bei einer Wandform, die zum Ende hin breiter wird.
    let mut hits = Vec::new();
    for w in &walls {
        let wider = Profile {
            end_depth: Some((w.thick + 0.5).min(3.)),
            ..Profile::default()
        };
        if let Ok(change) = p.wandform_pruefen(w.id, Some(wider)) {
            if !change.belegt.is_empty() {
                hits.push((w.id, change));
            }
        }
    }
    assert!(!hits.is_empty(), "Keine Kollision mit Stellplätzen gefunden.");
    let (id, change) = hits.remove(0);
    assert!(change.belegt.iter().all(|s| s.contains("Stellplatz prüfen")));
    let before = (p.doc.clone(), p.book.clone());
    let err = p.wandform_uebernehmen(change, false).unwrap_err();
    assert!(err.contains("Stellplatz prüfen"), "{err}");
    assert_eq!((p.doc.clone(), p.book.clone()), before);
    // Eine Form ohne Platzbedarf bleibt als lokale Ausnahme bestehen,
    // wenn sich die Wanddicke wie bei einem Typwechsel ändert.
    let w = walls.iter().find(|w| w.id == id).unwrap().clone();
    let local = Profile {
        end_depth: Some((w.thick - 0.05).max(0.05)),
        change: Some(Transition {
            at: w.a.dist(w.b) * 0.5,
            surface: Finish::Timber,
        }),
        ..Profile::default()
    };
    let note = p.wandform_setzen(id, Some(local.clone()), false).unwrap();
    assert!(note.contains(&format!("Wand #{id}")));
    let stored = p.book.volumes.forms.0[&id].clone();
    let mut thicker = p.doc.items.iter().find(|i| i.id == id).unwrap().clone();
    thicker.thick += 0.02;
    assert!(p.execute(&[Op::Set { item: thicker.clone() }]));
    assert_eq!(p.book.volumes.forms.0[&id], stored, "Lokale Wandform verloren");
    let built = stored.from_plan(&p.doc, &p.book, id).unwrap();
    near(built.depths[0], thicker.thick, 1e-12);
    near(built.depths[1], local.end_depth.unwrap(), 1e-12);
    // Die bestehende Stellplatzprüfung meldet dieselbe Wand bei 520 mm Dicke.
    let wide = Profile {
        end_depth: Some((thicker.thick + 0.5).min(3.)),
        ..stored.clone()
    };
    let check = p.wandform_pruefen(id, Some(wide)).unwrap();
    assert!(!check.belegt.is_empty());
    // Rücknahme stellt Wanddicke und Wandform wieder her.
    p.history(false);
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), before);
}

/// Freistehende Innenwand 4,00 × 2,80 m, Ziegel 250 mm mit beidseitig 15 mm Putz,
/// Tür 0,90 × 2,10 m und Sturzbereich 1,20 × 0,20 m. Synthetisches Beispiel.
#[test]
fn abnahme_4_innenwand_achsmass_und_modellmenge() {
    use crate::detail::Spec;
    let w = wall(1, Pt::new(0., 0.), Pt::new(4., 0.), 0.28, 2.8);
    let door = opening(2, 1, Kind::Door, [1.55, 2.45], 0., 2.1);
    let mut b = Book::default();
    // Synthetische Baustoffzuordnung der Innenwand, Kern und Putz wie im Ziegel-25-Beispiel.
    let mut s = Spec::kitchen_partition();
    s.inside = Spec::default().inside;
    s.core = 250.;
    s.set_partition(true);
    s.lintel_mm = Some([200, 150]);
    s.range().unwrap();
    b.walls.insert(1, s);
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(
        Doc {
            items: vec![w.clone(), door.clone()],
        },
        b,
        "BIM-10 Innenwand",
    );
    // Achsmaß aus dem Mengenauszug.
    let tables = crate::mengen::tables(&p.doc, &p.book, &Default::default());
    let row = tables[1].rows.iter().find(|r| r[1].starts_with("W-01")).unwrap();
    assert_eq!(&row[4..8], ["11,2000", "1,8900", "9,3100", "2,6068"]);
    // Modellflächen der Schichtgeometrie und des Wandformkörpers.
    let faces = crate::schichten::wandform::Profil::lesen(&p.doc, &p.book, &w).unwrap();
    near(faces.net[0], 9.31, 1e-9);
    near(faces.net[1], 9.31, 1e-9);
    let v = Profile::from_wall(&w, &p.book).from_plan(&p.doc, &p.book, 1).unwrap();
    let m = v.quantify();
    near(m.net[0], 9.31, 1e-12);
    near(m.net[1], 9.31, 1e-12);
    near(m.volume, 0.28 * 9.31, 1e-12);
    near(m.jambs, 2. * 2.1 * 0.28, 1e-12);
    near(m.soffits, 0.9 * 0.28, 1e-12);
    near(m.sills, 0., 1e-12);
    // Schichtmengen: Kern abzüglich Sturz, Sturz und Putz ergeben das Modellvolumen.
    let report = p.layer_report(&w, false).unwrap();
    for part in ["2,2675 m³", "0,06 m³", "0,2793 m³"] {
        assert!(report.contains(part), "{part} fehlt in {report}");
    }
    near(2.2675 + 0.06 + 0.2793, m.volume, 1e-12);
    near(0.2793, 0.015 * (m.net[0] + m.net[1]), 1e-12);
}

#[test]
fn abnahme_5_bogen_dicke_oberkante_ueber_fachoperation_mit_ruecknahme() {
    let w = wall(101, Pt::new(0., 0.), Pt::new(6., 0.), 0.36, 3.);
    let o = opening(202, 101, Kind::Window, [2., 4.], 0.9, 1.5);
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(
        Doc {
            items: vec![w.clone(), o.clone()],
        },
        Book::default(),
        "BIM-10 Wandform",
    );
    let original = (p.doc.clone(), p.book.clone());
    // Bogen, abnehmende Dicke und ansteigende Oberkante in einem Schritt.
    let first = Profile {
        bow: 0.6,
        end_depth: Some(0.24),
        end_height: Some(3.6),
        ..Profile::default()
    };
    p.wandform_setzen(101, Some(first.clone()), false).unwrap();
    let one = p.book.clone();
    let v = p.book.volumes.forms.0[&101].from_plan(&p.doc, &p.book, 101).unwrap();
    assert!(v.length() > 6.);
    near(v.thickness(0.), 0.36, 1e-12);
    near(v.thickness(v.length()), 0.24, 1e-12);
    near(v.top(0., 0.5), 3., 1e-12);
    near(v.top(v.length(), 0.5), 3.6, 1e-12);
    manifold(&v.mesh(0.0002).unwrap());
    // Zweiter Schritt mit Anlauf und schräger Laibung.
    let mut second = p.book.volumes.forms.0[&101].clone();
    second.lean = 0.05;
    second.openings.insert(202, Splay { start: 0.1, end: 0.1 });
    p.wandform_setzen(101, Some(second), false).unwrap();
    let two = p.book.clone();
    // Ungültige oder unveränderte Formen ändern nichts.
    let bad = Profile {
        bow: 3.,
        ..first.clone()
    };
    assert!(p.wandform_setzen(101, Some(bad), false).is_err());
    assert!(p.wandform_setzen(101, Some(two.volumes.forms.0[&101].clone()), false).is_err());
    assert!(p.wandform_setzen(999, Some(first.clone()), false).is_err());
    assert_eq!(p.book, two);
    // Eine Wand mit Form lässt sich erst nach dem Lösen der Form löschen.
    assert!(!p.execute(&[Op::Delete { id: 101 }]));
    assert_eq!(p.book, two);
    // Rücknahme und Wiederholung über die Projektgeschichte.
    p.history(false);
    assert_eq!(p.book, one);
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), original);
    p.history(true);
    p.history(true);
    assert_eq!(p.book, two);
    // Speichern und Laden erhalten die Wandform.
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None).unwrap();
    let (_, stored, _) = crate::modellkern::load(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(stored.volumes.forms, two.volumes.forms);
    // Lösen der Form über dieselbe Operation, ebenfalls zurücknehmbar.
    p.wandform_setzen(101, None, false).unwrap();
    assert!(p.book.volumes.forms.is_empty());
    p.history(false);
    assert_eq!(p.book, two);
}
