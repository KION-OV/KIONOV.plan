use super::*;
mod skizzen;
fn blank() -> Plan {
    let mut p = Plan::new(&Default::default());
    p.replace(Doc::default(), "Test");
    p
}
const PLOT:&[u8]=br#"{"type":"Polygon","coordinates":[[[410000,5000000],[410020,5000000],[410020,5000016],[410000,5000016],[410000,5000000]]]}"#;
#[test]
fn entwurf_bogen_am_hang_mit_anschluessen() {
    let mut plan = blank();
    let plot = quelle::Plot::measured(
        include_str!("../../Test/LAND-01/Bestand.csv"),
        include_str!("../../Test/ENT-01/H1-Kontrollen.csv"),
        "Bogen".into(),
    )
    .unwrap();
    let brief = varianten::Brief::parse(varianten::EXAMPLE).unwrap();
    let f = varianten::generate(&brief, 12., 9.)
        .unwrap()
        .remove(0)
        .floor;
    let seed = f.build(&plan, Some(&plot), [0., 0.]).unwrap();
    for index in 0..4 {
        let variant = f.bow(index, 0.8, 10).unwrap();
        let mut built = variant.build(&plan, Some(&plot), [0., 0.]).unwrap();
        varianten::check(&mut built, &variant, &brief).unwrap();
        assert_eq!(
            crate::raeume::erkennen(&built.doc).len(),
            crate::raeume::erkennen(&seed.doc).len()
        );
        assert_eq!(built.book.site, seed.book.site);
        assert!(variant.hull.len() > 4);
        for &v in &f.hull {
            assert!(variant
                .hull
                .iter()
                .any(|&u| (point(u) + built.offset).dist(point(v) + seed.offset) < 1e-8));
        }
        let openings = |doc: &Doc| {
            doc.items
                .iter()
                .filter(|w| w.kind.is_opening())
                .map(|w| w.a.dist(w.b))
                .collect::<Vec<_>>()
        };
        let before = openings(&seed.doc);
        let after = openings(&built.doc);
        assert_eq!(before.len(), after.len());
        assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 1e-8));
        built.apply(&mut plan).unwrap();
        assert!(plan.apply_step(false).unwrap());
        assert!(plan.book.site.is_empty());
    }
    assert!(f.bow(0, 20., 10).is_err());
    assert!(f.bow(0, 0.5, 1).is_err());
}
#[test]
fn entwurf_bis_zum_raumbuch_und_zurueck() {
    let mut p = blank();
    let f = program("Wohnen, Küche, zwei Schlafzimmer und Bad", 12., 9., false).unwrap();
    let site = quelle::Plot::parse(PLOT, true).unwrap();
    let model = f.build(&p, Some(&site), [0., 0.]).unwrap();
    assert!(p.doc.items.is_empty());
    assert_eq!(model.book.rooms.named_rooms().count(), 6);
    assert_eq!(
        model
            .doc
            .items
            .iter()
            .filter(|w| w.kind == Kind::Door)
            .count(),
        6
    );
    assert!(f.build(&p, Some(&site), [4., 0.]).is_err());
    let other = f.build(&p, None, [0., 0.]).unwrap();
    model.apply(&mut p).unwrap();
    assert!(!p.book.site.is_empty());
    assert_eq!(p.book.rooms.pending(), 0);
    let s = crate::detail::encode(&p.doc, &p.book);
    let (doc, book) = crate::detail::decode(s.as_bytes()).unwrap();
    assert_eq!(doc, p.doc);
    assert_eq!(p.book.rooms, book.rooms);
    assert_eq!(p.book.site, book.site);
    assert!(p.apply_step(false).unwrap());
    assert!(p.doc.items.is_empty() && p.book.site.is_empty() && p.book.rooms.is_empty());
    assert!(other.apply(&mut p).is_err());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(doc, p.doc);
}
#[test]
fn scan_mit_innenwand_und_unabhaengigem_kontrollmass() {
    let img = image::GrayImage::from_fn(540, 440, |x, y| {
        let wall = (20..=520).contains(&x)
            && (20..=420).contains(&y)
            && (x <= 24 || x >= 516 || y <= 24 || y >= 416 || (250..255).contains(&x));
        image::Luma([if wall { 0 } else { 255 }])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let photo = quelle::Photo::load(png.get_ref()).unwrap();
    let f = photo.trace(12.4, false).unwrap();
    assert_eq!(f.walls.len(), 1);
    assert!((f.extent()[1] - 9.9).abs() < 0.02);
    let model = f.build(&blank(), None, [0., 0.]).unwrap();
    assert_eq!(crate::raeume::erkennen(&model.doc).len(), 2);
    assert!(photo.trace(12.4, true).unwrap().walls.is_empty());
    assert!(quelle::Photo::load(b"test").is_err());
}
#[test]
fn falsche_oder_mehrdeutige_quellen_ablehnen() {
    assert!(quelle::Plot::parse(PLOT, false).is_err());
    assert!(quelle::Plot::parse(br#"{"type":"Polygon","coordinates":[[],[]]}"#, true).is_err());
    let osm=br#"{"elements":[{"type":"way","geometry":[{"lon":11,"lat":46},{"lon":11.0003,"lat":46},{"lon":11.0003,"lat":46.0002},{"lon":11,"lat":46.0002},{"lon":11,"lat":46}]}]}"#;
    let plot = quelle::Plot::parse(osm, false).unwrap();
    assert!((plot.size()[0] - 23.17).abs() < 0.1);
    assert!(plot.source.contains("OpenStreetMap"));
    let concave=br#"{"type":"Polygon","coordinates":[[[0,0],[24,0],[24,20],[13,20],[13,8],[11,8],[11,20],[0,20],[0,0]]]}"#;
    let site = quelle::Plot::parse(concave, true).unwrap();
    assert!(Floor::rectangular(12., 9.)
        .build(&blank(), Some(&site), [0., 0.])
        .is_err());
}
#[test]
fn astra_und_manuell_ergeben_dieselbe_geometrie() {
    let p = blank();
    let mut f = program("Küche und Wohnen", 10., 8., false).unwrap();
    let text = serde_json::to_string(&f).unwrap();
    let result: Floor = serde_json::from_str(&text).unwrap();
    assert_eq!(
        result.build(&p, None, [0., 0.]).unwrap().doc,
        f.build(&p, None, [0., 0.]).unwrap().doc
    );
    assert!(serde_json::from_str::<Floor>(&text.replace("height", "call_tool")).is_err());
    f.doors.push((1, 5., 1.));
    f.doors.push((1, 5., 1.));
    assert!(f.build(&p, None, [0., 0.]).is_err());
    f.doors = vec![(usize::MAX, 0., 0.9)];
    assert!(f.validate().is_err());
    f.walls.push([[0., 0.], [8., 0.]]);
    assert!(f.validate().is_err());
}
#[test]
fn leeres_blatt_und_datenfreigabe() {
    let mut p = blank();
    assert!(p
        .konto
        .stage_concept("Test", "Text".into(), Arc::default())
        .is_err());
    let proposal = Floor::rectangular(8., 6.)
        .build(&p, None, [0., 0.])
        .unwrap();
    p.replace(crate::beispiel::haus(), "Haus");
    let old = p.doc.clone();
    assert!(proposal.apply(&mut p).is_err());
    assert_eq!(p.doc, old);
}

#[test]
fn entwurf_gewichtet_die_wohnbereiche_und_haelt_den_flur_frei() {
    for flip in [false, true] {
        let f = program("Wohnen, Küche, zwei Schlafzimmer und Bad", 12., 9., flip).unwrap();
        let m = f.build(&blank(), None, [0., 0.]).unwrap();
        let rooms = crate::raeume::erkennen(&m.doc);
        let names = crate::raumdaten::stamps(&m.book, 0, &rooms);
        let area =
            |label: &str| rooms[names.iter().position(|v| v.info.name == label).unwrap()].flaeche;
        assert!(area("Wohnen") > 2. * area("Bad"));
        let hall = &rooms[names.iter().position(|v| v.info.name == "Flur").unwrap()].achsen;
        for door in m
            .doc
            .items
            .iter()
            .filter(|v| v.kind == Kind::Door && v.host >= 5)
        {
            let tip = door.leaf();
            assert!(
                hall.iter().all(|p| p.x < tip.x)
                    || hall.iter().all(|p| p.x > tip.x)
                    || hall.iter().all(|p| p.y < tip.y)
                    || hall.iter().all(|p| p.y > tip.y)
            );
        }
    }
}

#[test]
fn hangaufbau_geschossidentitaet_raumbezug_dach_und_ruecknahme() {
    use crate::ebenen::{aufbau::prepare, revise, Edit};
    for bow in [false, true] {
        let mut plan = blank();
        let plot = quelle::Plot::measured(
            include_str!("../../Test/LAND-01/Bestand.csv"),
            include_str!("../../Test/ENT-01/H1-Kontrollen.csv"),
            "H1".into(),
        )
        .unwrap();
        let brief = varianten::Brief::parse(varianten::EXAMPLE).unwrap();
        let mut f = varianten::generate(&brief, 12., 9.)
            .unwrap()
            .remove(0)
            .floor;
        if bow {
            f = f.bow(0, 0.8, 10).unwrap()
        }
        f.build(&plan, Some(&plot), [0., 0.])
            .unwrap()
            .apply(&mut plan)
            .unwrap();
        let original = plan.book.clone();
        let ground = plan.doc.clone();
        let mut mismatch = original.clone();
        mismatch.volumes.bodies[0].ring[0].x += 0.12;
        assert!(prepare(&ground, &mismatch, Default::default()).is_err());
        let mut narrow = original.clone();
        narrow.site =
            crate::gelaende::Site::from_outline(&original.volumes.bodies[0].ring, "Grenze")
                .unwrap();
        assert!(prepare(&ground, &narrow, Default::default())
            .err()
            .unwrap()
            .contains("Grundstücksgrenze"));
        let mut edited = ground.clone();
        let first = edited
            .items
            .iter_mut()
            .find(|i| i.kind == Kind::Window)
            .unwrap();
        first.sill = 0.76;
        first.height = 1.18;
        let (ed, eb) = prepare(&edited, &original, Default::default()).unwrap();
        let upper = eb.house.as_ref().unwrap().doc(&ed, 2);
        let win = upper.items.iter().find(|i| i.kind == Kind::Window).unwrap();
        assert_eq!((win.sill, win.height), (0.76, 1.18));
        assert!(upper
            .items
            .iter()
            .any(|w| w.id == win.host && w.kind == Kind::Wall));
        let (d, b) = prepare(&plan.doc, &original, Default::default()).unwrap();
        assert_eq!(
            b.identity.part("storey", 1),
            original.identity.part("storey", 0)
        );
        for i in &ground.items {
            assert_eq!(
                b.identity.part("item", i.id),
                original.identity.part("item", i.id)
            );
        }
        assert_eq!(b.rooms.named_rooms().filter(|r| r.0 == 1).count(), 6);
        assert_eq!(b.site, original.site);
        assert_eq!(ground, d);
        plan.commit_identified(d, b, false).unwrap();
        let h = plan.book.house.as_ref().unwrap();
        assert_eq!((h.active, h.levels.len(), h.z(1)), (1, 3, 0.));
        assert_eq!(
            h.doc(&plan.doc, 0)
                .items
                .iter()
                .filter(|i| i.kind == Kind::Window)
                .count(),
            0
        );
        assert_eq!(
            h.doc(&plan.doc, 2)
                .items
                .iter()
                .filter(|i| i.kind == Kind::Window)
                .count(),
            5
        );
        let roof = &plan.book.volumes.bodies[0];
        assert!(roof.gable(&plan.book).unwrap().unwrap().closed());
        let old_z = roof.z(&plan.book);
        let saved = crate::detail::encode(&plan.doc, &plan.book);
        let (doc, book) = crate::detail::decode(saved.as_bytes()).unwrap();
        assert_eq!(book.site, original.site);
        assert_eq!(doc, ground);
        assert_eq!(book.house, plan.book.house);
        assert!(prepare(&doc, &book, Default::default()).is_err());
        plan.switch_floor(2);
        let mut e = Edit::from(plan.book.house.as_ref().unwrap());
        e.height += 0.25;
        e.roof += 0.05;
        let rev = revise(&plan.doc, &plan.book, &e).unwrap();
        assert!((rev.book.volumes.bodies[0].z(&rev.book) - old_z - 0.30).abs() < 1e-7);
        assert!(rev.book.volumes.bodies[0]
            .gable(&rev.book)
            .unwrap()
            .unwrap()
            .closed());
        plan.try_commit_all(rev.doc, rev.book, false).unwrap();
        assert!(plan.apply_step(false).unwrap());
        assert!(plan.apply_step(false).unwrap());
        assert!(plan.book.house.is_none());
        assert_eq!(plan.doc, ground);
        assert_eq!(plan.book.site, original.site);
        assert_eq!(plan.book.volumes, original.volumes);
        assert!(plan.apply_step(true).unwrap());
        assert_eq!(plan.book.house.as_ref().unwrap().levels.len(), 3);
    }
}

#[test]
fn h1_ausbau_podest_und_grube() {
    use crate::baukoerper::ausbau::flights;
    let plan = blank();
    let mut plot = quelle::Plot::measured(
        include_str!("../../Test/LAND-01/Bestand.csv"),
        include_str!("../../Test/ENT-01/H1-Kontrollen.csv"),
        "H1".into(),
    )
    .unwrap();
    plot.survey.as_mut().unwrap().datum = 640.;
    let brief = varianten::Brief::parse(varianten::EXAMPLE).unwrap();
    let floor = varianten::generate(&brief, 12., 9.)
        .unwrap()
        .remove(0)
        .floor;
    let base = floor.build(&plan, Some(&plot), [0., 0.]).unwrap();
    let (d, mut b) =
        crate::ebenen::aufbau::prepare(&base.doc, &base.book, Default::default()).unwrap();
    crate::baukoerper::ausbau::dialog::combined(&d, &b).unwrap();
    assert!(flights(&d, &mut b.clone(), 1., 1.1, 2.1, 4., 0.).is_err());
    assert!(flights(&d, &mut b.clone(), 1., 1.1, 2.8, 0., 0.).is_err());
    let notes = flights(&d, &mut b, 1., 1.1, 2.1, 0., 0.).unwrap();
    println!("{notes:?}");
    let h = b.house.as_ref().unwrap();
    let (z, area, cut) = b.site.pit(h, 0.8, 2., 0.3).unwrap();
    println!("{z} {area} {cut}");
    assert!((z - 636.77).abs() < 1e-6 && cut > area * 2.);
    assert!(b.site.pit(h, 0.8, 2., 0.3).is_err());
    assert!(h.stairs.iter().all(|s| s.air(h) >= 2.1));
    crate::baukoerper::ausbau::dialog::package(&d, &mut b).unwrap();
    b.volumes.validate_levels(&b).unwrap();
}

/// DET-05: Das Haus aus dem Geschossentwurf übernimmt Ausstattung und
/// Freiräume der Fenster in das kopierte Obergeschoss.
#[test]
fn hausaufbau_kopiert_ausstattung_und_freiraeume() {
    use crate::anschlusskante::{Befehl, Freiraum};
    let mut plan = blank();
    let brief = varianten::Brief::parse(varianten::EXAMPLE).unwrap();
    let floor = varianten::generate(&brief, 12., 9.).unwrap().remove(0).floor;
    floor.build(&plan, None, [0., 0.]).unwrap().apply(&mut plan).unwrap();
    let fenster = plan.doc.items.iter().find(|i| i.kind == crate::kern::Kind::Window).unwrap().id;
    let bauart = crate::oeffnung::standard(crate::kern::Kind::Window);
    let a = crate::oeffnung::vorlage(bauart).unwrap().ausstattung();
    plan.book.oeffnungen.0.insert(fenster, a);
    let freiraum = Freiraum { fuge_unten: Some(35.), quelle: "Synthetisch".into(), ..Freiraum::default() };
    let (mut book, _, _) = Befehl::Setzen { teil: fenster, freiraum }.anwenden(&plan.doc, &plan.book).unwrap();
    let mut blatt = skizze::Sketch::default();
    blatt.lines.ring = vec![[0., 0.], [120., 0.], [120., 90.], [0., 90.]];
    blatt.reference = blatt.lines.ring[0..2].to_vec();
    blatt.length = 12.;
    book.skizzen.push(blatt.placement().unwrap());
    let (_, haus) = crate::ebenen::aufbau::prepare(&plan.doc, &book, Default::default()).unwrap();
    assert_eq!(book.skizzen[0].level, 0);
    assert_eq!(haus.skizzen.len(), 1);
    assert_eq!(haus.skizzen[0].level, 1);
    let og = &haus.house.as_ref().unwrap().levels[2].plan;
    let kopien: Vec<u32> = og.items.iter().map(|i| i.id).filter(|id| haus.freiraeume.zu(*id).is_some()).collect();
    assert_eq!(kopien.len(), 1);
    assert_ne!(kopien[0], fenster);
    assert_eq!(haus.freiraeume.zu(kopien[0]), book.freiraeume.zu(fenster));
    assert_eq!(haus.oeffnungen.zu(kopien[0]), book.oeffnungen.zu(fenster));
    assert_eq!(haus.freiraeume.zu(fenster), book.freiraeume.zu(fenster));
}

#[test]
fn skizze_l_form_anbau_und_ruecknahme() {
    use super::{linien::Lines, skizze::Sketch};
    use crate::detail::{decode, encode};
    let mut p = blank();
    let mut s = Sketch {
        lines: Lines {
            ring: vec![
                [0., 0.],
                [800., 0.],
                [800., 300.],
                [500., 300.],
                [500., 600.],
                [0., 600.],
            ],
            inside: vec![[[0., 300.], [500., 300.]]],
            cuts: vec![(0, 0.5, 120., true), (6, 0.5, 90., false)],
            ..Default::default()
        },
        labels: vec![([100., 100.], "Küche".into()), ([100., 450.], "Bad".into())],
        reference: vec![[100., 0.], [500., 0.]],
        locked: true,
        ..Default::default()
    };
    let ink = image::GrayImage::from_fn(880, 680, |x, y| {
        let p = [x as f64 - 40., y as f64 - 40.];
        let stroke = s.lines.edges().take(s.lines.ring.len()).any(|edge| {
            let foot = linien::project(edge, p).0;
            linien::dist(p, foot) < 2.5
        });
        image::Luma([if stroke { 0 } else { 255 }])
    });
    let detected = linien::detect(&ink, true).unwrap();
    assert_eq!(detected.ring.len(), 6);
    assert!(detected
        .ring
        .iter()
        .any(|&p| linien::dist(p, [540., 340.]) < 4.));
    assert!(s.prepare(&p, None, None).is_err());
    s.length = 4.;
    let proposal = s.prepare(&p, None, None).unwrap();
    assert!(p.doc.items.is_empty());
    assert_eq!(proposal.doc.items.len(), 9);
    assert_eq!(proposal.book.rooms.named_rooms().count(), 2);
    p.commit_identified(proposal.doc, proposal.book, false)
        .unwrap();
    let first = p.doc.clone();
    let mut r = Sketch {
        room: true,
        lines: Lines {
            ring: vec![[800., 0.], [0., 0.], [0., -300.], [730., -350.]],
            ..Default::default()
        },
        shift: [8., 0.],
        reference: s.reference.clone(),
        length: 4.,
        ..Default::default()
    };
    let a = r.prepare(&p, None, None).unwrap();
    assert_eq!(a.doc.items.len(), first.items.len() + 3);
    assert_eq!(&a.doc.items[..first.items.len()], first.items.as_slice());
    p.commit_identified(a.doc, a.book, false).unwrap();
    let expected = p.doc.clone();
    let (doc, book) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(doc, expected);
    assert_eq!(book.skizzen, p.book.skizzen);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.doc, first);
    assert_eq!(p.book.skizzen.len(), 1);
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.doc, expected);
    r.level = 1;
    let second = r.prepare(&p, None, None).unwrap();
    assert_eq!(second.book.house.as_ref().unwrap().levels[1].plan.items.len(), 4);
    assert_eq!(second.book.skizzen.last().unwrap().level, 1);
    let (doc, mut ohne) = crate::geschossende::prepare(&second.doc, &second.book).unwrap();
    assert_eq!(ohne.skizzen, p.book.skizzen);
    ohne.skizzen.push(second.book.skizzen.last().unwrap().clone());
    assert!(decode(encode(&doc, &ohne).as_bytes()).err().unwrap().contains("Handskizze"));
}

/// Zwei Referenzmaße, die sich bei isotroper Kalibrierung widersprechen.
/// Türen und Fenster auf unterschiedlichen Achsen brauchen denselben Bezug wie die Wand.
#[test]
fn skizze_kontrollmass_bild_wand_oeffnung_und_speichern() {
    use super::{kontrollmass::Wahl,linien::{Lines,dist},skizze::Sketch};
    let p=blank();
    let mut s=Sketch{
        lines:Lines{
            ring:vec![[10.,10.],[970.,10.],[970.,670.],[10.,670.]],
            inside:vec![],
            cuts:vec![(0,0.5,200.,true),(1,0.5,165.,false)],
            ..Default::default()
        },
        reference:vec![[10.,10.],[970.,10.]],
        kontrollpunkte:vec![[10.,670.],[10.,10.]],
        length:4.8, querlaenge:3.60, shift:[4.5,-2.5], angle:31.,
        ..Default::default()
    };
    assert!(s.prepare(&p,None,None).is_err());
    let k=s.vergleich(Wahl::NurBezug).unwrap();
    assert!((k.skizze(s.scale().unwrap())-3.3).abs()<1e-10);
    s.wahl=Some(Wahl::NurBezug);
    let roh=s.prepare(&p,None,None).unwrap();
    let laenge=|d:&Doc,i:usize|d.items[i].a.dist(d.items[i].b);
    assert!((laenge(&roh.doc,1)-3.30).abs()<1e-8);
    let tuer=roh.doc.items.iter().find(|it|it.kind==Kind::Door).unwrap();
    assert!((tuer.a.dist(tuer.b)-0.825).abs()<1e-8);
    s.wahl=Some(Wahl::QuerAnpassen);
    let korr=s.prepare(&p,None,None).unwrap();
    assert!(p.doc.items.is_empty());
    assert_eq!(korr.doc.items.len(),6);
    assert!((laenge(&korr.doc,0)-4.80).abs()<1e-8);
    assert!((laenge(&korr.doc,1)-3.60).abs()<1e-8);
    let loch=|art|korr.doc.items.iter().find(|it|it.kind==art).map(|w|w.a.dist(w.b)).unwrap();
    assert!((loch(Kind::Door)-0.90).abs()<1e-8);
    assert!((loch(Kind::Window)-1.0).abs()<1e-8);
    let (_,b)=crate::detail::decode(crate::detail::encode(&korr.doc,&korr.book).as_bytes()).unwrap();
    let v=&b.skizzen[0];
    assert_eq!(v.abgleich.unwrap().wahl,Wahl::QuerAnpassen);
    for (a,w) in s.lines.ring.iter().zip(&korr.doc.items) {
        assert!(v.world(*a).dist(w.a)<1e-8);
        assert!(dist(*a,v.bildpunkt(w.a))<1e-8);
    }
    let mut bad=v.clone();
    let alt=bad.abgleich.unwrap().bezug;
    bad.abgleich.as_mut().unwrap().kontrolle=alt;
    assert!(Vorlage::validate(&[bad]).is_err());
    s.kontrollpunkte=vec![[100.,200.],[100.+500.,205.]];
    assert!(s.prepare(&p,None,None).is_err());
    s.reference=vec![[400.,100.],[800.,400.]];
    s.kontrollpunkte=vec![[300.,600.],[180.,760.]];
    s.length=5.;
    s.querlaenge=2.2;
    let v=s.placement().unwrap();
    let messung=|a:&[XY]|v.world(a[0]).dist(v.world(a[1]));
    assert!((messung(&s.reference)-5.).abs()<1e-9);
    assert!((messung(&s.kontrollpunkte)-2.2).abs()<1e-9);
}
