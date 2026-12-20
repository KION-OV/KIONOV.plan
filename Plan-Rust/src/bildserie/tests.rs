use super::*;

#[test]
fn bildspuren_bleiben_korrigierbar_und_gebunden() {
    let pr = Progress::default();
    let mut b = Batch::demo(&pr).unwrap();
    b.choice.depth = Some(b.choice.compute(&pr).unwrap());
    let start = b.choice.depth.as_ref().unwrap().model.clone();
    b.track(false, &pr).unwrap();
    assert!(b.track(false, &pr).is_err());
    let s = &mut b.choice;
    s.validate_geometry().unwrap();
    let r = s.depth.as_mut().unwrap();
    let flags = r.model.visibility();
    let data = super::massstab::reference(r, "fotos").unwrap();
    let check = r.replace(&flags, data).unwrap();
    assert_eq!((check.controls, check.references), (60, 4));
    assert!(check.rows.iter().any(|k| k.sight.is_some() && k.warning));
    assert!(check
        .rows
        .iter()
        .all(|k| k.sight.is_none() || k.status == "Sicht prüfen"));
    assert!(r.model.rms() < start.rms());
    let mut bad = s.clone();
    bad.depth
        .as_mut()
        .unwrap()
        .tracking
        .as_mut()
        .unwrap()
        .changes[0]
        .observation
        .pixel[1] += 1.;
    assert!(bad.validate_geometry().is_err());
    s.revise(false, &pr).unwrap();
    assert_eq!(s.stages().unwrap().len(), 3);
    assert!(b.track(true, &pr).is_err());
    let was = b.choice.clone();
    let p = Progress::default();
    p.stop();
    assert!(b.choice.revise(true, &p).is_err());
    assert_eq!(b.choice, was);
    b.choice.revise(true, &pr).unwrap();
    b.track(true, &pr).unwrap();
    let last = &b.choice.depth.as_ref().unwrap().model;
    assert_eq!(last.poses, start.poses);
    assert!(last
        .points
        .iter()
        .zip(start.points)
        .all(|(a, b)| a.xyz == b.xyz));
    b.choice.validate_geometry().unwrap();
}

#[test]
fn bildreihe_scharfe_bilder_verbinden_und_auswahl_erneuern() {
    let p = Progress::default();
    let mut a = Batch::demo(&p).unwrap();
    let s = &a.choice;
    s.validate(None).unwrap();
    assert_eq!(s.indices(), [0, 2, 4, 5, 7, 8]);
    assert!(s.frames[3].reason == Some(Rejected::Blur));
    assert!(s.links.iter().all(|l| l.active() >= 40 && !l.pair.planar));
    let before = s.active();
    let mut want = s.clone();
    want.links[0].removed.insert(1);
    assert_eq!(before, want.active() + 1);
    want.validate(None).unwrap();
    let mut q = want.clone();
    q.links[0].removed.insert(999999);
    assert!(q.validate(None).is_err());
    let mut q = want.clone();
    q.links[0].pair.inliers[1].a = [-1., -1.];
    assert!(q.validate(None).is_err());
    a.connect(&BTreeSet::from([5]), &p).unwrap();
    assert_eq!(a.choice.frames[5].reason, Some(Rejected::Manual));
    assert!(!a.choice.indices().contains(&5));
    a.choice.validate(None).unwrap();
}
#[test]
fn keine_scheinbasis_mit_duplikaten_oder_nach_abbruch() {
    let p = Progress::default();
    let bytes = include_bytes!("../../Test/AUF-06/Eingang/Fassade-01.png");
    let input = Input::example("Test.png", bytes.to_vec());
    let a = Batch::make(vec![input.clone(); 3], Clip::default(), false, &p).unwrap();
    assert!(a.choice.validate(None).is_err());
    assert!(a.choice.links.is_empty() && a.choice.indices().len() == 1);
    p.stop();
    assert!(Batch::demo(&p).is_err());
    assert!(Clip { start: 0, fps: 0 }.validate().is_err());
}
#[test]
fn wirkliches_video_mit_spaetem_index_und_frueher_mov_tabelle() {
    if crate::kamera::bilder::ffmpeg().is_err() {
        return;
    }
    let p = Progress::default();
    for ext in ["mp4", "mov"] {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("Test")
            .join("AUF-06")
            .join("Eingang")
            .join(format!("Rundgang.{ext}"));
        let (frames, size, more) =
            video::read(&Input::file(file).unwrap(), Clip::default(), &p).unwrap();
        assert_eq!(frames.len(), 18);
        assert_eq!(size, [800, 540]);
        assert!(!more)
    }
}
