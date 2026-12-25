use super::*;

fn traeger() -> (Plan, Stand) {
    let (p, mut s) = crate::entwurf::lokal(std::path::Path::new("beispiele/Laengsbewehrung.json"))
        .unwrap()
        .unwrap();
    let f = s.fach.feld.as_mut().unwrap();
    let l = f.laengs.as_mut().unwrap();
    l.bestaetigung = l.hash(&f.quelle);
    (p, s)
}
fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn traeger_staebe_und_stahlliste() {
    let (p, mut s) = traeger();
    let e = &mut s.fach.feld.as_mut().unwrap().einbau;
    e.x = "150".into();
    e.y = "0".into();
    let f = s.fach.feld.as_ref().unwrap();
    let id = f.quelle.plan.member_id.clone();
    let payload = f.payload().unwrap();
    let buegel = payload["bars"].as_array().unwrap().len();
    let laengs = f.laengs.as_ref().unwrap().bilanz(&f.quelle).stab;
    let b = s.bewehrung(&p, "");
    assert!(b.gilt_fuer(&p, "") && !b.gilt_fuer(&p, "sha256:neu"));
    // Jeder Stab zählt genau einmal, auch mit Winkelhaken.
    assert_eq!(b.bauteil(&id).count(), buegel + laengs.len());
    assert_eq!(b.staebe.len(), buegel + laengs.len());
    assert!(b.staebe.iter().all(|x| x.bestaetigt));
    let l1 = b.staebe.iter().find(|x| x.position == "L1").unwrap();
    assert!(l1.lage == Lage::Laengs && l1.achsen_m.len() > 1);
    assert_eq!(l1.stahl, f.laengs.as_ref().unwrap().stahl.trim());
    for l in &laengs {
        let x = b.staebe.iter().find(|x| x.position == l.id).unwrap();
        assert!(nah(x.laenge_mm.unwrap(), l.laenge()));
        assert_eq!(x.achsen_m.len(), 1 + l.winkel.len());
        assert_eq!(x.d_mm, l.d as f64);
    }
    // Liste und Einzelstäbe führen auf dieselben Längen und Massen.
    let liste = b.stahlliste(Some(&id));
    assert_eq!(liste, b.stahlliste(None));
    assert!(b.stahlliste(Some("fremd")).is_empty());
    assert_eq!(
        liste.iter().map(|z| z.anzahl).sum::<usize>(),
        b.staebe.len()
    );
    for z in payload["schedule"].as_array().unwrap() {
        let mark = z["mark"].as_str().unwrap();
        let l = z["cutLength"].as_f64().unwrap();
        let treffer = liste
            .iter()
            .find(|x| x.position == mark && x.laenge_mm.is_some_and(|m| (m - l).abs() < 0.02));
        assert!(treffer.is_some(), "{mark} · {l}");
    }
    let profil = s.blatt.profil(f);
    let soll: f64 = b
        .staebe
        .iter()
        .map(|x| profil.kg(x.d_mm as i32).unwrap() * x.laenge_mm.unwrap() / 1000.)
        .sum();
    assert!(nah(masse_kg(&liste).unwrap(), soll));
}

#[test]
fn vorschau_und_veralteter_stand() {
    let (mut p, mut s) = traeger();
    let vorher = s.bewehrung(&p, "").stahlliste(None);
    assert!(!vorher.is_empty());
    let id = s.aktiv().unwrap().to_owned();
    // Eine offene Vorschau ändert weder Stäbe noch Liste, wird aber genannt.
    s.fach.feld.as_mut().unwrap().eingabe.shift += 1;
    let b = s.bewehrung(&p, "");
    assert_eq!(b.stahlliste(None), vorher);
    assert!(b.hinweise_zu(&id).any(|h| h.contains("Offene Vorschau")));
    assert!(!b
        .hinweise_zu("fremd")
        .any(|h| h.contains("Offene Vorschau")));
    s.fach.feld.as_mut().unwrap().eingabe.shift -= 1;
    // Nach einer Modelländerung sperrt das Projekt die Ausgabe.
    p.ausgabesperre = true;
    assert!(!b.gilt_fuer(&p, ""));
    let b = s.bewehrung(&p, "");
    assert!(b.staebe.is_empty() && b.stahlliste(None).is_empty());
    assert!(b.hinweise_zu(&id).any(|h| h.contains("veraltet")));
}

/// Das Beispiel nennt die Lage der PLAN-Achse im Schnitt nicht. Die Liste
/// bleibt vollständig, nur die Stäbe haben keinen Ort.
#[test]
fn ohne_lage_im_schnitt_bleibt_die_stahlliste() {
    let (p, mut s) = traeger();
    let id = s.aktiv().unwrap().to_owned();
    let ohne = s.bewehrung(&p, "");
    assert!(!ohne.staebe.is_empty());
    assert!(ohne.staebe.iter().all(|x| x.achsen_m.is_empty()));
    assert!(ohne
        .hinweise_zu(&id)
        .any(|h| h.contains("Lage im Raum offen")));
    let e = &mut s.fach.feld.as_mut().unwrap().einbau;
    e.x = "150".into();
    e.y = "0".into();
    let mit = s.bewehrung(&p, "");
    assert!(mit.staebe.iter().all(|x| !x.achsen_m.is_empty()));
    assert!(!mit
        .hinweise_zu(&id)
        .any(|h| h.contains("Lage im Raum offen")));
    assert_eq!(ohne.stahlliste(None), mit.stahlliste(None));
}

#[test]
fn ohne_bestaetigung_bleiben_buegellaengen_offen() {
    let (p, mut s) = traeger();
    let l = s.fach.feld.as_mut().unwrap().laengs.as_mut().unwrap();
    l.bestaetigung.clear();
    let b = s.bewehrung(&p, "");
    assert!(!b.staebe.is_empty() && b.staebe.iter().all(|x| !x.bestaetigt));
    assert!(b
        .staebe
        .iter()
        .filter(|x| x.lage == Lage::Buegel)
        .all(|x| x.laenge_mm.is_none() && x.masse_kg.is_none()));
    // Offen ist nicht null. Auch die Summe bleibt offen.
    assert_eq!(masse_kg(&b.stahlliste(None)), None);
    assert!(b.hinweise.iter().any(|h| h.text.contains("Biegeliste")));
}

#[test]
fn anschluss_zaehlt_einmal() {
    let stab = |position: &str, partner: Option<&str>| Stab {
        bauteil: "item/1".into(),
        partner: partner.map(Into::into),
        teil: "P-1".into(),
        bereich: Bereich::Flaechen,
        position: position.into(),
        bezeichnung: position.into(),
        lage: Lage::Rand,
        d_mm: 10.,
        form: "Winkel".into(),
        stahl: String::new(),
        achsen_m: vec![vec![[0.; 3], [1., 0., 0.]]],
        laenge_mm: Some(1000.),
        masse_kg: Some(0.5),
        bestaetigt: true,
    };
    let b = Bewehrung {
        quelle: Plan::neu().bezug,
        lauf: String::new(),
        staebe: vec![
            stab("1", None),
            stab("A1.1", Some("item/2")),
            stab("A1.1", Some("item/2")),
        ],
        hinweise: vec![],
    };
    assert_eq!(b.bauteil("item/1").count(), 3);
    assert_eq!(b.bauteil("item/2").count(), 2);
    assert!(b.stahlliste(Some("item/2")).is_empty());
    let liste = b.stahlliste(Some("item/1"));
    assert_eq!(liste.len(), 2);
    assert_eq!(liste[1].anzahl, 2);
    assert_eq!(masse_kg(&liste), Some(1.5));
}
