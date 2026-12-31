use super::*;

/// Ein vorhandener Raum kommt ohne Auftrag nicht zur Möblierung hinzu.
#[test]
fn skizze_einrichtung_nur_im_benannten_raum() {
    use std::sync::atomic::AtomicBool;
    let mut p = blank();
    let s = skizze::Sketch {
        lines: linien::Lines {
            ring: vec![[0., 0.], [860., 0.], [860., 480.], [0., 480.]],
            inside: vec![[[430., 0.], [430., 480.]]],
            cuts: vec![(4, 0.5, 90., false), (2, 0.25, 100., false)],
            ..Default::default()
        },
        length: 8.60,
        reference: vec![[0., 0.], [860., 0.]],
        labels: vec![
            ([218., 223.], "Schlafen".into()),
            ([641., 240.], "Büro".into()),
        ],
        ..Default::default()
    };
    let v = s.prepare(&p, None, None).unwrap();
    let punkt = s.placement().unwrap().world(s.labels[0].0);
    let stopp = AtomicBool::new(true);
    assert!(Plan::einrichtung_fuer_skizze(&v.doc, &v.book, 0, &[punkt], &stopp).is_err());
    let weiter = AtomicBool::new(false);
    let (mit, bericht) =
        Plan::einrichtung_fuer_skizze(&v.doc, &v.book, 0, &[punkt], &weiter).unwrap();
    assert_eq!(bericht.len(), 1);
    assert!(bericht[0].contains("Schlafen"));
    assert!(v.book.volumes.furniture.is_empty());
    assert!(!mit.volumes.furniture.is_empty());
    assert!(mit
        .volumes
        .furniture
        .iter()
        .all(|m| m.ix(&mit) == Some(0) && m.umriss().iter().all(|p| p.x < 4.3)));
    let (wieder, _) = Plan::einrichtung_fuer_skizze(&v.doc, &mit, 0, &[punkt], &weiter).unwrap();
    assert_eq!(mit.volumes.furniture, wieder.volumes.furniture);
    let objekte = mit.volumes.furniture.clone();
    p.commit_identified(v.doc, mit, false).unwrap();
    assert!(p.apply_step(false).unwrap());
    assert!(p.book.volumes.furniture.is_empty() && p.doc.items.is_empty());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.volumes.furniture, objekte);
}

#[test]
fn skizze_oeffnungsmasse_und_bestehender_anschlag() {
    use crate::entwurf::skizze::{Profil, Sketch};
    let mut p = blank();
    let mut s = Sketch {
        lines: linien::Lines {
            ring: vec![[0., 0.], [700., 0.], [700., 420.], [0., 420.]],
            inside: vec![[[350., 0.], [350., 420.]]],
            cuts: vec![
                (4, 0.5, 90., false),
                (2, 0.25, 140., true),
                (0, 0.25, 95., false),
            ],
            ..Default::default()
        },
        length: 7.,
        reference: vec![[0., 0.], [700., 0.]],
        ..Default::default()
    };
    let fenster = Profil {
        bruestung: 1.07,
        hoehe: 1.19,
        ..Profil::standard(true)
    };
    let tuer = Profil {
        hoehe: 2.22,
        band_wechseln: true,
        ..Profil::standard(false)
    };
    s.profile.insert(1, fenster);
    s.profile.insert(2, tuer);
    s.oeffnungen_behalten(|wand| wand < 4);
    s.lines.inside.clear();
    assert_eq!(s.profile.get(&0), Some(&fenster));
    assert_eq!(s.profile.get(&1), Some(&tuer));
    let v = s.prepare(&p, None, None).unwrap();
    let f = v.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap();
    assert_eq!((f.sill, f.height), (1.07, 1.19));
    let t = v.doc.items.iter().find(|i| i.kind == Kind::Door).unwrap();
    assert!(t.a.x > t.b.x && t.back_swing && t.leaf().y > t.a.y);
    assert_eq!(t.height, 2.22);
    p.commit_identified(v.doc, v.book, false).unwrap();
    let alt = p.doc.clone();
    s.profile.get_mut(&1).unwrap().richtung_wechseln = true;
    assert!(s.prepare(&p, None, None).err().unwrap().contains("Bestand"));
    assert_eq!(p.doc, alt);
    s.profile.remove(&1);
    let wieder = s.prepare(&p, None, None).unwrap();
    assert_eq!(wieder.doc, alt);
    let leer = blank();
    s.profile.get_mut(&0).unwrap().bruestung = 2.1;
    assert!(s
        .prepare(&leer, None, None)
        .err()
        .unwrap()
        .contains("Öffnung 1"));
    s.oeffnung_entfernen(0);
    assert!(s.profile.is_empty());
    s.labels.push(([820., 160.], "Büro".into()));
    assert!(s
        .prepare(&leer, None, None)
        .err()
        .unwrap()
        .contains("außerhalb"));
}

/// Einzelraum mit einer Tür über die ganze lichte Breite eines Versprungs.
/// Kein Kürzen der Tür und keine Vergrößerung des abgelesenen Innenmaßes.
#[test]
fn skizze_innenkante_beide_richtungen_und_ecke() {
    use super::{linien::Lines, skizze::Sketch};
    let p = blank();
    let ring = vec![
        [0., 0.],
        [400., 0.],
        [400., 180.],
        [460., 180.],
        [460., 260.],
        [400., 260.],
        [400., 320.],
        [0., 320.],
    ];
    for (umdrehen, winkel) in [(false, 0.), (true, 23.)] {
        let mut r = ring.clone();
        if umdrehen {
            r.reverse();
        }
        let mut s = Sketch {
            room: true,
            lines: Lines {
                ring: r,
                cuts: vec![(3, 0.5, 80., false)],
                ..Default::default()
            },
            reference: vec![[0., 0.], [200., 0.]],
            length: 2.,
            widths: [0.24, 0.12],
            angle: winkel,
            ..Default::default()
        };
        assert!(s
            .prepare(&p, None, None)
            .err()
            .unwrap()
            .contains("Lichte Raummaße"));
        s.innen = true;
        let v = s.placement().unwrap();
        let a = s.wandachsen(&v).unwrap();
        assert!((a[3].dist(a[4]) - 1.04).abs() < 1e-8);
        let b = s.prepare(&p, None, None).unwrap();
        let o = b.doc.items.iter().find(|i| i.kind == Kind::Door).unwrap();
        assert!((o.a.dist(o.b) - 0.80).abs() < 1e-8);
        assert_eq!(crate::raeume::erkennen(&b.doc).len(), 1);
        assert!((o.a.dist(a[3]) - 0.12).abs() < 1e-8);
        assert!(b.book.skizzen[0].innen);
        let (d, neu) =
            crate::detail::decode(crate::detail::encode(&b.doc, &b.book).as_bytes()).unwrap();
        assert_eq!(d, b.doc);
        assert_eq!(neu.skizzen, b.book.skizzen);
        let x = Pt::new(4., 3.);
        s.anlegen(x, Pt::new(4., 9.)).unwrap();
        let neu = s.wandachsen(&s.placement().unwrap()).unwrap();
        assert!(neu[0].dist(x) < 1e-8 && (neu[1].x - x.x).abs() < 1e-8 && neu[1].y > x.y);
    }
}

/// Zwei breite Pfeiler mit dünner Schwelle in einem geschwärzten Grundriss.
/// Das Schließen der weißen Lücke beseitigt die Tür.
#[test]
fn skizze_schwelle_und_leeres_blatt() {
    use super::linien::{detect, dist, project};
    let weg = |offen: bool| {
        let k = [[30., 30.], [570., 30.], [570., 470.], [30., 470.]];
        image::GrayImage::from_fn(600, 500, |x, y| {
            let p = [x as f64, y as f64];
            let rand = (0..4).any(|i| dist(project([k[i], k[(i + 1) % 4]], p).0, p) < 8.);
            let ausschnitt = (225..=300).contains(&x) && y >= 450;
            let schwelle = (y == 486 && (225..=300).contains(&x))
                || ((x == 225 || x == 300) && (470..=486).contains(&y));
            let stuhl = (260..=320).contains(&x)
                && (180..=248).contains(&y)
                && [x == 260, x == 320, y == 180, y == 248].contains(&true);
            let an = (rand && (!offen || !ausschnitt)) || schwelle || stuhl;
            image::Luma([if an { 0 } else { 255 }])
        })
    };
    let l = detect(&weg(true), false).unwrap();
    assert_eq!(l.ring.len(), 4);
    assert!(l.inside.is_empty() && l.luecken.is_empty());
    assert_eq!(l.cuts.len(), 1);
    assert!(!l.cuts[0].3 && (l.cuts[0].2 - 75.).abs() < 5.);
    let ohne = detect(&weg(false), false).unwrap();
    assert!(ohne.cuts.is_empty());
    let leer = image::GrayImage::from_pixel(600, 500, image::Luma([255]));
    assert!(detect(&leer, false).is_err());
}

/// Keller und Dach werden nur im leeren Projekt auf Wunsch aus dem EG
/// abgeleitet. Die ursprüngliche Skizze verschiebt sich gemeinsam mit dem EG.
#[test]
fn skizze_haus_vorschau_und_ruecknahme() {
    let mut p = blank();
    let mut s = skizze::Sketch {
        lines: linien::Lines {
            ring: vec![[0., 0.], [720., 0.], [720., 560.], [0., 560.]],
            inside: vec![[[400., 0.], [400., 560.]]],
            cuts: vec![
                (0, 0.28, 110., true),
                (2, 0.24, 100., false),
                (4, 0.55, 95., false),
            ],
            ..Default::default()
        },
        length: 7.20,
        reference: vec![[0., 0.], [720., 0.]],
        ..Default::default()
    };
    let nur = s.prepare(&p, None, None).unwrap();
    assert!(nur.book.house.is_none() && nur.book.volumes.is_empty());
    s.hausaufbau = Some(Default::default());
    let v = s.prepare(&p, None, None).unwrap();
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
    let h = v.book.house.as_ref().unwrap();
    assert_eq!((h.levels.len(), h.active), (3, 1));
    assert_eq!(v.book.skizzen.len(), 1);
    assert_eq!(v.book.skizzen[0].level, 1);
    let zahlen = |i| {
        let geschoss = h.doc(&v.doc, i);
        let anzahl = |typ| geschoss.items.iter().filter(|w| w.kind == typ).count();
        (
            anzahl(Kind::Wall),
            anzahl(Kind::Door),
            anzahl(Kind::Window),
            crate::raeume::erkennen(geschoss).len(),
        )
    };
    assert_eq!(zahlen(0), (5, 1, 0, 2));
    assert_eq!(zahlen(1), (5, 2, 1, 2));
    assert_eq!(zahlen(2), (5, 1, 1, 2));
    let ctx = eframe::egui::Context::default();
    let platten = |ab_eg| {
        crate::raum::werkstueck::Piece::concept(&ctx, &v.doc, &v.book, None, ab_eg)
            .plattenhoehen()
    };
    let ganz = platten(false);
    assert_eq!(ganz.len(), 4);
    assert_eq!(ganz[0], h.z(0) as f32);
    assert_eq!(ganz[1], h.z(1) as f32);
    assert_eq!(platten(true), ganz[1..]);
    assert_eq!(platten(false), ganz);
    assert_eq!(zahlen(0), (5, 1, 0, 2));
    assert!(v.book.volumes.bodies.iter().any(|b| b.kind == Shape::Roof));
    p.commit_identified(v.doc, v.book, false).unwrap();
    assert!(s.prepare(&p, None, None).is_err());
    assert!(p.apply_step(false).unwrap());
    assert!(p.book.skizzen.is_empty() && p.doc.items.is_empty() && p.book.house.is_none());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 3);
    assert_eq!(p.book.skizzen[0].level, 1);
}

/// Beim Drehen der Skizze dreht sich der Dachrahmen mit. Die Bodenplatte
/// bleibt unter der tiefsten Ebene, die Vorlage bleibt am gezeichneten EG.
#[test]
fn skizze_bungalow_und_gedrehtes_mehrgeschossiges_haus() {
    use crate::ebenen::aufbau::Settings;
    let p = blank();
    let mut s = skizze::Sketch {
        lines: linien::Lines {
            ring: vec![[0., 0.], [720., 0.], [720., 560.], [0., 560.]],
            cuts: vec![(0, 0.28, 110., true), (2, 0.24, 100., false)],
            ..Default::default()
        },
        length: 7.20,
        reference: vec![[0., 0.], [720., 0.]],
        angle: 23.,
        shift: [3.4, 6.1],
        height: 3.05,
        ..Default::default()
    };
    for (keller, oben, sattel, drehen) in [
        (false, 0, false, false),
        (false, 0, true, true),
        (false, 3, true, false),
        (true, 2, false, false),
        (true, 0, true, false),
    ] {
        let opt = Settings {
            keller,
            oben,
            sattel,
            rotate: drehen,
            og: 2.73,
            ..Default::default()
        };
        s.hausaufbau = Some(opt);
        let b = s.prepare(&p, None, None).unwrap();
        let eg = usize::from(keller);
        let h = b.book.house.as_ref().unwrap();
        assert_eq!(
            (h.levels.len(), h.active, h.datum.ground),
            (eg + 1 + oben, eg, eg)
        );
        assert_eq!(h.z(eg), 0.);
        assert_eq!(b.book.skizzen[0].level, eg);
        let modell = crate::modellkern::BuildingModel::new(&b.doc, &b.book).unwrap();
        let mut ids = std::collections::HashSet::new();
        for ix in 0..h.levels.len() {
            let d = h.doc(&b.doc, ix);
            assert_eq!(
                d.items.iter().filter(|w| w.kind == Kind::Window).count(),
                usize::from(ix >= eg)
            );
            assert_eq!(
                d.items.iter().filter(|w| w.kind == Kind::Door).count(),
                usize::from(ix == eg)
            );
            for i in &d.items {
                assert!(ids.insert(i.id));
                modell.reference(i.id).unwrap();
                if i.kind.is_opening() {
                    assert!(d
                        .items
                        .iter()
                        .any(|w| w.kind == Kind::Wall && w.id == i.host))
                }
            }
        }
        assert_eq!(b.book.volumes.bodies.len(), usize::from(sattel));
        if sattel {
            let r = &b.book.volumes.bodies[0];
            assert_eq!(r.ix(&b.book), Some(eg + oben));
            assert!((r.angle - if drehen { 113. } else { 23. }).abs() < 1e-7);
            assert!((crate::platte::flaeche(&r.ring) - 8.40 * 6.80).abs() < 1e-6);
            assert!((r.z(&b.book) - r.depth * r.area_factor() - h.top() - 0.02).abs() < 1e-7);
        } else {
            assert!((crate::platte::flaeche(&h.roof.outline) - 7.2 * 5.6).abs() < 1e-6);
        }
    }
    s.hausaufbau = Some(Settings {
        oben: usize::MAX,
        ..Default::default()
    });
    assert!(s.prepare(&p, None, None).is_err());
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
}

/// Innerhalb derselben Hülle ändern sich Raumwünsche und Türbreite.
/// Die gegen die Achsen gedrehte Flurstücksgrenze ist kein Rechteck.
#[test]
fn skizze_l_auf_grundstueck_mit_fester_fassade() {
    let mut p = blank();
    let (s, grund) = skizze::grundstueck_l();
    let liste = |a, b| {
        vec![
            ("Küche".into(), Some(a)),
            ("Bad".into(), Some(b)),
            ("Wohnen".into(), None),
        ]
    };
    let alt = s.prepare(&p, None, Some(&grund)).unwrap();
    let innen = s
        .aufteilung(&liste(11., 6.), false, Some(0.90), false)
        .unwrap();
    let roh = innen.prepare(&p, None, Some(&grund)).unwrap();
    let rr = crate::raeume::erkennen(&roh.doc);
    assert_eq!(rr.len(), 3);
    let st = crate::raumdaten::stamps(&roh.book, 0, &rr);
    let k = st.iter().position(|v| v.info.name == "Küche").unwrap();
    assert_eq!(st[k].info.target, 11.);
    assert!((rr[k].flaeche - 11.).abs() < 0.01);
    let vorher = innen.clone();
    assert!(innen
        .vergleichen(&liste(14., 8.), Some(0.85), false)
        .is_err());
    let neu = innen
        .vergleichen(&liste(14., 8.), Some(0.85), true)
        .unwrap();
    assert_eq!(vorher, innen);
    assert_eq!(neu.lines.ring, s.lines.ring);
    assert_eq!(&neu.lines.cuts[..3], s.lines.cuts.as_slice());
    let v = neu.prepare(&p, None, Some(&grund)).unwrap();
    assert!(p.doc.items.is_empty() && p.book.site.is_empty());
    assert!(!v.book.site.is_empty());
    for a in &alt.doc.items {
        let ist = v
            .doc
            .items
            .iter()
            .find(|i| i.kind == a.kind && i.a.dist(a.a) < 1e-8 && i.b.dist(a.b) < 1e-8)
            .unwrap();
        assert_eq!(a.thick, ist.thick);
        assert_eq!(a.host, ist.host);
    }
    let tuerzahl = v
        .doc
        .items
        .iter()
        .filter(|w| w.kind == Kind::Door && (w.a.dist(w.b) - 0.85).abs() < 1e-8)
        .count();
    assert_eq!(tuerzahl, 2);
    p.commit_identified(v.doc, v.book, false).unwrap();
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    let rr = crate::raeume::erkennen(&d);
    let st = crate::raumdaten::stamps(&b, 0, &rr);
    assert_eq!(st.len(), 3);
    for (name, ziel) in [("Bad", 8.), ("Wohnen", 0.), ("Küche", 14.)] {
        assert_eq!(
            st.iter().find(|v| v.info.name == name).unwrap().info.target,
            ziel
        )
    }
    assert!(p.apply_step(false).unwrap());
    assert!(p.book.site.is_empty() && p.doc.items.is_empty());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.doc, d);
}

/// Maßstabswechsel, Schräglage, freie Eingabe und Rücknahme einer Annahme.
#[test]
fn skizze_oeffnungsbreite_nur_mit_gewolltem_massstab() {
    use super::{
        linien::{dist, Lines},
        skizze::Sketch,
    };
    let mut s = Sketch {
        lines: Lines {
            ring: vec![[100., 0.], [400., 400.], [160., 580.], [-140., 180.]],
            cuts: vec![(0, 0.5, 90., false), (2, 0.5, 120., true)],
            ..Default::default()
        },
        length: 6.,
        reference: vec![[0., 0.], [600., 0.]],
        ..Default::default()
    };
    let bestand = s.clone();
    assert!(s.oeffnungsbezug(1, true).is_err());
    assert_eq!(s, bestand);
    s.oeffnungsbezug(0, true).unwrap();
    assert!(s.assumed);
    assert!((s.scale().unwrap() - 0.01).abs() < 1e-9);
    assert!(dist(s.reference[0], [223., 164.]) < 1e-8);
    assert!(dist(s.reference[1], [277., 236.]) < 1e-8);
    s.lines.cuts[0].2 = 100.;
    assert!((s.scale().unwrap() - 0.01).abs() < 1e-9);
    let p = blank();
    let v = s.prepare(&p, None, None).unwrap();
    assert!(v.book.skizzen.last().unwrap().assumed);
    assert_eq!(v.doc.items.len(), 6);
    s.oeffnungsbezug(1, false).unwrap();
    assert!(!s.assumed && s.scale().is_err());
    s.length = 1.5;
    assert!((s.scale().unwrap() - 0.0125).abs() < 1e-9);
    s.locked = true;
    let fix = s.clone();
    assert!(s.oeffnungsbezug(0, true).is_err());
    assert_eq!(s, fix);
}

/// Zwei gekennzeichnete Grundrisse teilen eine einzige Ecke. Ein Klick
/// liefert entweder einen Raum oder den über Wände verbundenen Gebäudeteil.
#[test]
fn skizze_auswahl_und_lage_beim_naechsten_teil() {
    let grau = image::GrayImage::from_fn(800, 640, |x, y| {
        let ecke = |u: u32, v: u32| {
            let (a, b) = (u + 360, v + 280);
            (u - 2..=a + 2).contains(&x)
                && (v - 2..=b + 2).contains(&y)
                && ([u, u + 180, a].iter().any(|&p| x.abs_diff(p) <= 2)
                    || [v, b].iter().any(|&p| y.abs_diff(p) <= 2))
        };
        let tuer = |a: u32, b: u32| {
            if x < a || x > a + 62 || y < b || y > b + 62 {
                return false;
            }
            let (u, v) = (x - a, y - b);
            v <= 3 || (u * u + v * v).abs_diff(3600) <= 240
        };
        image::Luma([
            if ecke(40, 40) || ecke(400, 320) || tuer(220, 120) || tuer(580, 400) {
                0
            } else {
                255
            },
        ])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    grau.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let foto = quelle::Photo::load(bytes.get_ref()).unwrap();
    let bild = &foto.gray;
    for p in [
        [5., 12.],
        [400., 320.],
        [800., 510.],
        [350., 540.],
        [f64::NAN, 0.],
    ] {
        assert!(linien::waehlen(bild, p, true).is_err())
    }
    assert!(linien::detect(bild, false)
        .unwrap_err()
        .contains("Gebäudeteil"));
    let einzeln = linien::waehlen(bild, [110., 170.], true).unwrap();
    assert_eq!((einzeln.ring.len(), einzeln.inside.len()), (4, 0));
    let mut p = blank();
    let mut s = skizze::Sketch {
        lines: linien::waehlen(bild, [110., 170.], false).unwrap(),
        angle: 13.,
        shift: [2.5, -1.3],
        length: 3.60,
        reference: vec![[40., 40.], [400., 40.]],
        ..Default::default()
    };
    assert_eq!(
        (s.lines.ring.len(), s.lines.inside.len(), s.lines.cuts.len()),
        (4, 1, 1)
    );
    let erster = s.placement().unwrap();
    let links = s.prepare(&p, Some(&foto), None).unwrap();
    p.commit_identified(links.doc, links.book, false).unwrap();
    let oben = p.doc.clone();
    let raeume = crate::raeume::erkennen(&p.doc);
    assert_eq!(raeume.len(), 2);
    use super::skizze::zugang::{verbindungen, Verbindung};
    assert_eq!(verbindungen(&p.doc, &raeume), vec![Verbindung::NurInnen; 2]);
    let zweiter = linien::waehlen(bild, [690., 480.], false).unwrap();
    s.auswahl_ausrichten(&zweiter);
    s.lines = zweiter;
    assert!(
        s.placement()
            .unwrap()
            .world([600., 400.])
            .dist(erster.world([600., 400.]))
            < 1e-8
    );
    let rechts = s.prepare(&p, Some(&foto), None).unwrap();
    assert_eq!(rechts.book.skizzen.len(), 1);
    assert_eq!(crate::raeume::erkennen(&rechts.doc).len(), 4);
    assert_eq!(
        rechts
            .doc
            .items
            .iter()
            .filter(|w| w.kind == Kind::Door)
            .count(),
        2
    );
    p.commit_identified(rechts.doc, rechts.book, false).unwrap();
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.doc, oben);
    assert_eq!(p.book.skizzen.len(), 1);
    assert!(p.apply_step(false).unwrap());
    assert!(p.book.skizzen.is_empty());
}

#[test]
fn skizze_l_ueberbelegung_und_raumwechsel() {
    use skizze::zugang::{verbindungen, Verbindung};
    use std::sync::atomic::AtomicBool;
    let p = blank();
    let (a, grund) = skizze::grundstueck_l();
    let w = |k, b| {
        vec![
            ("Küche".into(), Some(k)),
            ("Bad".into(), Some(b)),
            ("Wohnen".into(), None),
        ]
    };
    let stop = AtomicBool::new(false);
    let fehler = a
        .kompakt(&w(25., 22.), Some(0.90), false, &stop)
        .unwrap_err();
    assert!(fehler.contains("47,00") && fehler.contains("Wohnen"));
    let v = a.kompakt(&w(11., 6.), Some(0.90), false, &stop).unwrap();
    let u = v.clone();
    assert!(v.kompakt(&w(14., 8.), Some(0.85), false, &stop).is_err());
    assert!(v
        .kompakt(&w(14., 8.), Some(0.85), true, &AtomicBool::new(true))
        .is_err());
    let neu = v.kompakt(&w(14., 8.), Some(0.85), true, &stop).unwrap();
    assert_eq!(v, u);
    for (s, k, b) in [(&v, 11., 6.), (&neu, 14., 8.)] {
        assert_eq!(s.lines.ring, a.lines.ring);
        assert_eq!(&s.lines.cuts[..a.lines.cuts.len()], a.lines.cuts.as_slice());
        let plan = s.prepare(&p, None, Some(&grund)).unwrap();
        let r = crate::raeume::erkennen(&plan.doc);
        assert_eq!(r.len(), 3);
        assert!(verbindungen(&plan.doc, &r)
            .iter()
            .all(|w| *w == Verbindung::Zugang));
        let namen = crate::raumdaten::stamps(&plan.book, 0, &r);
        for (name, ziel) in [("Küche", k), ("Bad", b)] {
            let nr = namen.iter().position(|q| q.info.name == name).unwrap();
            assert_eq!(namen[nr].info.target, ziel);
            assert!((r[nr].flaeche - ziel).abs() < 0.01);
        }
    }
    assert!(p.doc.items.is_empty() && p.book.site.is_empty());
}

/// Die Haustür führte beim ersten Versuch direkt ins Bad, obwohl alle
/// Zimmer rechnerisch erreichbar waren. Die Wege bis zur Fassade prüfen.
#[test]
fn skizze_sanitaerraeume_ohne_durchgang() {
    use skizze::{
        zugang::{wege, Verbindung},
        Profil,
    };
    use std::sync::atomic::AtomicBool;
    let (mut h, grund) = skizze::grundstueck_l();
    h.profile.insert(
        0,
        Profil {
            bruestung: 0.73,
            hoehe: 1.55,
            ..Profil::standard(true)
        },
    );
    h.profile.insert(
        1,
        Profil {
            hoehe: 2.20,
            band_wechseln: true,
            ..Profil::standard(false)
        },
    );
    let liste = [
        ("Schlafen".into(), Some(10.)),
        ("Büro".into(), Some(7.5)),
        ("Bad".into(), Some(5.)),
        ("WC".into(), Some(2.)),
        ("Wohnen".into(), None),
    ];
    let p = blank();
    let v = h
        .raumvorschlaege(&liste, Some(0.9), false, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(v.len(), 3);
    for entwurf in v {
        assert_eq!(entwurf.lines.ring, h.lines.ring);
        assert_eq!(&entwurf.lines.cuts[..3], h.lines.cuts.as_slice());
        assert_eq!(entwurf.profile, h.profile);
        let b = entwurf.prepare(&p, None, Some(&grund)).unwrap();
        let r = crate::raeume::erkennen(&b.doc);
        assert_eq!(r.len(), 5);
        let stempel = crate::raumdaten::stamps(&b.book, 0, &r);
        let wege = wege(&b.doc, &r);
        assert_eq!(wege.iter().filter(|w| w.von.is_none()).count(), 1);
        let mut gesehen = std::collections::BTreeSet::new();
        for (i, w) in wege.iter().enumerate() {
            assert_eq!(w.art, Verbindung::Zugang);
            let name = &stempel[i].info.name;
            let ziel = liste.iter().find(|(n, _)| n == name).unwrap().1;
            if let Some(z) = ziel {
                assert!((r[i].flaeche - z).abs() < 0.005)
            }
            let t = b.doc.items.iter().find(|o| Some(o.id) == w.tuer).unwrap();
            assert!(gesehen.insert(t.id));
            assert_eq!(t.kind, crate::kern::Kind::Door);
            let m = (t.a + t.b) * 0.5;
            assert!(crate::entwurf::varianten::near_edge(m, &r[i].achsen));
            if let Some(j) = w.von {
                assert!(crate::entwurf::varianten::near_edge(m, &r[j].achsen));
                assert!(!matches!(stempel[j].info.name.as_str(), "Bad" | "WC"));
            } else {
                assert!(!matches!(name.as_str(), "Bad" | "WC"));
            }
        }
    }
}

#[test]
fn skizze_handydrehung_ohne_exif_im_modell() {
    use crate::entwurf::quelle::Photo;
    use image::GrayImage;
    // Orientierung 6 bedeutet eine Kameraaufnahme, die erst nach 90°
    // im Uhrzeigersinn aufrecht ist. Der schwarze Streifen liegt dann oben.
    let g = GrayImage::from_fn(160, 96, |x, _| image::Luma([if x < 40 { 0 } else { 255 }]));
    let mut daten = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut daten)
        .encode_image(&g)
        .unwrap();
    let exif=b"\xff\xe1\x00\x22Exif\x00\x00II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00";
    daten.splice(2..2, exif.iter().copied());
    let foto = Photo::load(&daten).unwrap();
    assert_eq!(foto.gray.dimensions(), (96, 160));
    assert!(foto.gray.get_pixel(50, 10)[0] < 20 && foto.gray.get_pixel(50, 100)[0] > 230);
    assert!(!foto.png.windows(4).any(|p| p == b"Exif"));
    let neu = Photo::load(&foto.png).unwrap();
    assert_eq!(neu.gray, foto.gray);
}
