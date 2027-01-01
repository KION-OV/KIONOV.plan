//! STR-18 · Prüfungen mit synthetischen Bauteilen und erfundenen Suchen. Die
//! Werte sind keine Bemessung, sie prüfen nur Ablauf und Sperren.
use super::{
    annahme::{annehmen, Zustand},
    fachbuch::Fachbuch,
    lauf::{schleife, Ausgang, Bericht, Faecher, Fortschritt, Lage, ABBRUCH, MAX_DURCHLAEUFE},
    Angabe, Auftrag, Fach, Vorschlag,
};
use crate::{
    bilanz::Rolle,
    entwurf::Stand,
    fem::{Lauf, Netz},
    lastansatz::Zustand as Lastansatz,
    plan::{Bauteil, Bezug, Plan, Pt},
    stahlbau::Profil,
    system::{Körper, Lager, R},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

/// Nachweis ohne Platz im Fachstand. So zählen nur die Maße.
const NUR_MASSE: usize = 25;

fn stab(id: &str) -> Körper {
    Körper {
        id: id.into(),
        geschoss: "EG".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [0., 0., 3.]]),
        b: 0.2,
        h: 0.3,
        material: "Synthetisch".into(),
        e_gpa: 11.,
        nu: Some(0.3),
        ..Default::default()
    }
}
fn modell(p: &Plan, ids: &[&str]) -> Stand {
    let mut s = Stand::neu(p);
    s.system.teile = ids.iter().map(|id| stab(id)).collect();
    s.system.pruefer = "Softwaretest".into();
    bestaetigen(p, &mut s);
    s
}
fn bestaetigen(p: &Plan, s: &mut Stand) {
    s.system.bestaetigt = s.system.stand(p);
}
fn leer() -> (Arc<Netz>, Arc<Lauf>) {
    (
        Arc::default(),
        Arc::new(Lauf {
            faelle: vec![],
            anzahl: 0,
        }),
    )
}
fn breite(t: &Körper, neu_mm: f64) -> Vorschlag {
    Vorschlag {
        bauteil: t.id.clone(),
        nachweis: NUR_MASSE,
        angaben: vec![Angabe {
            name: "Breite".into(),
            vorher: format!("{:.0}", t.b * 1000.),
            nachher: format!("{neu_mm:.0}"),
            einheit: "mm".into(),
            im_modell: true,
        }],
        ausnutzung: Some(0.9),
        massgebend: Some(("ULS 1".into(), "Biegung".into())),
        geprueft: 3,
        quellen: vec!["Synthetische Reihe".into()],
        ..Default::default()
    }
}
type Fund = R<Option<Vorschlag>>;
fn auf_240(_: &Auftrag, t: &Körper) -> Fund {
    Ok(Some(breite(t, 240.)))
}
fn auf_260(_: &Auftrag, t: &Körper) -> Fund {
    Ok(Some(breite(t, 260.)))
}
fn wechselnd(_: &Auftrag, t: &Körper) -> Fund {
    Ok(Some(breite(t, if t.b < 0.22 { 240. } else { 200. })))
}
fn wachsend(_: &Auftrag, t: &Körper) -> Fund {
    Ok(Some(breite(t, t.b * 1000. + 10.)))
}
fn gemischt(_: &Auftrag, t: &Körper) -> Fund {
    match t.id.as_str() {
        "S-1" => Ok(Some(breite(t, 240.))),
        "S-2" => Ok(None),
        "S-4" => Err("Betongüte fehlt.".into()),
        "S-5" => Ok(Some(Vorschlag {
            ausnutzung: Some(1.2),
            ..breite(t, 400.)
        })),
        "S-6" => Ok(Some(breite(&stab("S-1"), 240.))),
        "S-7" => Ok(Some(breite(t, 200.))),
        "S-8" => Ok(Some(Vorschlag::offen(t, 5, "Betondeckung fehlt."))),
        x => panic!("{x} darf nicht gesucht werden"),
    }
}
const GEMISCHT: Faecher = &[(Fach::Beton, gemischt)];
const AUF_240: Faecher = &[(Fach::Holz, auf_240)];
const ZWEI: Faecher = &[(Fach::Holz, auf_240), (Fach::Beton, auf_260)];
const WECHSELND: Faecher = &[(Fach::Holz, wechselnd)];
const WACHSEND: Faecher = &[(Fach::Holz, wachsend)];

fn laufen(p: &Plan, s: &Stand, f: Faecher) -> Bericht {
    schleife(
        p,
        s,
        f,
        leer(),
        |_| Ok(leer()),
        &Fortschritt::default(),
        &AtomicBool::new(false),
    )
    .unwrap()
}
fn ids(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn jedes_tragende_bauteil_bleibt_sichtbar() {
    let p = Plan::neu();
    let namen = ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "S-7", "S-8"];
    let mut s = modell(&p, &namen);
    s.system.teile[2].gesperrt = true;
    s.system.teile.push(Körper {
        rolle: Rolle::default(),
        ..stab("Trennwand")
    });
    assert_ne!(Rolle::default(), Rolle::Tragend);
    bestaetigen(&p, &mut s);
    let b = laufen(&p, &s, GEMISCHT);
    assert_eq!(
        b.teile.keys().collect::<Vec<_>>(),
        namen.iter().collect::<Vec<_>>()
    );
    for (id, lage) in [
        ("S-1", Lage::Vorschlag),
        ("S-2", Lage::Offen),
        ("S-3", Lage::Gesperrt),
        ("S-4", Lage::Offen),
        ("S-5", Lage::Ueberschritten),
        ("S-6", Lage::Offen),
        ("S-7", Lage::Unveraendert),
        ("S-8", Lage::Offen),
    ] {
        assert!(b.hat(id, lage), "{id} {:?}", b.teile[id]);
        assert_eq!(b.sperre(id).is_none(), id == "S-1", "{id}");
        if matches!(lage, Lage::Offen | Lage::Gesperrt) {
            assert!(!b.teile[id][0].vorschlag.offen.is_empty(), "{id}");
        }
    }
    assert_eq!(b.teile["S-2"][0].fach, None);
    assert_eq!(b.teile["S-4"][0].vorschlag.offen, ["Betongüte fehlt."]);
    // Die gesperrten Nachbarn halten den Lauf nicht auf.
    assert_eq!(b.ausgang, Ausgang::Ruhe);
}

#[test]
fn mehrere_faecher_duerfen_sich_nicht_widersprechen() {
    let p = Plan::neu();
    let b = laufen(&p, &modell(&p, &["S-1"]), ZWEI);
    let v = &b.teile["S-1"];
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|e| e.lage == Lage::Offen));
    assert!(v[0].vorschlag.offen[0].contains("240 mm und 260 mm"));
}

#[test]
fn annahme_einzeln_und_gesammelt() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1", "S-2"]);
    let b = laufen(&p, &s, AUF_240);
    assert_eq!((b.ausgang.clone(), b.durchlaeufe), (Ausgang::Ruhe, 2));
    // Der letzte Durchlauf rechnet schon mit 240 mm. Gezeigt wird die
    // Änderung gegenüber dem wirklichen Modell.
    let a = &b.teile["S-1"][0].vorschlag.angaben[0];
    assert_eq!((a.vorher.as_str(), a.nachher.as_str()), ("200", "240"));

    let f = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap();
    assert_eq!(f.stand.system.teile[0].b, 0.24);
    assert_eq!(f.stand.system.teile[1], s.system.teile[1]);
    assert_eq!((f.masse.len(), f.an_plan.len()), (1, 0));
    assert!(
        f.stand.system.bestaetigt.is_empty(),
        "Der Lauf muss veralten"
    );
    let belege = &f.stand.bemessung.as_ref().unwrap().belege;
    assert_eq!(belege["S-1"][0].person, "Softwaretest");
    assert_eq!(belege["S-1"][0].lauf, s.system.bestaetigt);
    assert!(!belege.contains_key("S-2"));

    let f = annehmen(&p, &s, &b, &ids(&["S-1", "S-2"])).unwrap();
    assert!(f.stand.system.teile.iter().all(|t| t.b == 0.24));
    // Nach neuer Bestätigung ändert sich nichts mehr.
    let mut neu = f.stand;
    bestaetigen(&p, &mut neu);
    let b = laufen(&p, &neu, AUF_240);
    assert_eq!((b.ausgang.clone(), b.durchlaeufe), (Ausgang::Ruhe, 1));
    assert!(b.hat("S-1", Lage::Unveraendert) && b.sperre("S-1").is_some());
}

#[test]
fn sperren_bei_der_annahme() {
    let p = Plan::neu();
    let mut s = modell(&p, &["S-1", "S-5"]);
    let b = laufen(&p, &s, GEMISCHT);
    assert!(annehmen(&p, &s, &b, &ids(&[])).is_err());
    assert!(annehmen(&p, &s, &b, &ids(&["S-9"])).is_err());
    // Ein gesperrtes Bauteil verhindert die ganze Sammelannahme.
    assert!(annehmen(&p, &s, &b, &ids(&["S-1", "S-5"])).is_err());
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_ok());
    // Nachträglich verlangte Fachnachweise veralten auch einen sonst
    // identischen Bericht. Die Modellnummer alleine reicht hier nicht.
    s.pruefplan.entry("S-1".into()).or_default();
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_err());
    s.pruefplan.clear();
    s.system.teile[1].h = 0.4;
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_err());
    bestaetigen(&p, &mut s);
    let x = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap_err();
    assert!(x.contains("wiederholen"), "{x}");
}

#[test]
fn lauf_braucht_ein_bestaetigtes_modell() {
    let p = Plan::neu();
    let mut s = modell(&p, &["S-1"]);
    s.system.teile[0].h = 0.35;
    let r = schleife(
        &p,
        &s,
        AUF_240,
        leer(),
        |_| Ok(leer()),
        &Fortschritt::default(),
        &AtomicBool::new(false),
    );
    assert!(r.is_err());
}

#[test]
fn wechsel_zwischen_zwei_kandidaten_endet_mit_meldung() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1"]);
    let b = laufen(&p, &s, WECHSELND);
    let Ausgang::Schwingt(w) = &b.ausgang else {
        panic!("{:?}", b.ausgang)
    };
    assert_eq!(w[0].werte, ["200 mm", "240 mm"]);
    assert_eq!(b.durchlaeufe, 2);
    assert!(b.meldung().contains("S-1 · Breite wechselt"));
    assert!(b.hat("S-1", Lage::Offen));
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_err());
}

#[test]
fn obergrenze_beendet_den_lauf() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1"]);
    let b = laufen(&p, &s, WACHSEND);
    assert_eq!(b.ausgang, Ausgang::Obergrenze(ids(&["S-1"])));
    assert_eq!(b.durchlaeufe, MAX_DURCHLAEUFE);
    assert!(b.sperre("S-1").is_some());
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_err());
}

#[test]
fn abbruch_vor_und_waehrend_der_rechnung() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1"]);
    let fort = Fortschritt::default();
    let stop = AtomicBool::new(true);
    let r = schleife(&p, &s, AUF_240, leer(), |_| Ok(leer()), &fort, &stop);
    assert_eq!(r.unwrap_err(), ABBRUCH);
    let stop = AtomicBool::new(false);
    let r = schleife(
        &p,
        &s,
        AUF_240,
        leer(),
        |_| {
            stop.store(true, Ordering::Relaxed);
            Err("Rechnung abgebrochen.".into())
        },
        &fort,
        &stop,
    );
    assert_eq!(r.unwrap_err(), ABBRUCH);
    assert_eq!(fort.werte(), [1, 1, 1]);
}

#[test]
fn wechsel_faellt_auch_ueber_zwei_annahmen_auf() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1"]);
    let b = schleife(
        &p,
        &s,
        WECHSELND,
        leer(),
        |_| Err("Erdbebenansatz erneuern.".into()),
        &Fortschritt::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    // Ohne Neurechnung gelten die Vorschläge aus dem bestätigten Lauf.
    assert!(matches!(b.ausgang, Ausgang::Rechenfehler(_)));
    assert!(b.meldung().contains("Erdbebenansatz erneuern."));
    let mut neu = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap().stand;
    assert_eq!(neu.system.teile[0].b, 0.24);
    bestaetigen(&p, &mut neu);
    let b = laufen(&p, &neu, WECHSELND);
    assert!(matches!(b.ausgang, Ausgang::Schwingt(_)), "{:?}", b.ausgang);
    assert_eq!(b.durchlaeufe, 1);
    // Eine andere Randbedingung beginnt den Verlauf neu.
    neu.system.lager.push(Lager::default());
    bestaetigen(&p, &mut neu);
    assert_eq!(laufen(&p, &neu, WECHSELND).durchlaeufe, 2);
}

fn plan_mit_stuetze() -> Plan {
    let mut p = Plan::lokaler_stand(Bezug {
        projekt_id: "synthetisch-18".into(),
        revision: "R1".into(),
        digest: "0".repeat(64),
        beispiel: false,
    });
    p.teile.push(Bauteil {
        token: "S-1".into(),
        fach: Default::default(),
        art: "Stütze".into(),
        geschoss: 0,
        a: Pt::default(),
        b: Pt::default(),
        dicke: 0.2,
        hoehe: 0.3,
        bezug: None,
    });
    p
}
#[test]
fn bauteil_aus_plan_ergibt_einen_aenderungsauftrag() {
    let p = plan_mit_stuetze();
    // „S-2“ gibt es nur im Tragwerk, nicht in PLAN.
    let s = modell(&p, &["S-1", "S-2"]);
    let b = laufen(&p, &s, AUF_240);
    let f = annehmen(&p, &s, &b, &ids(&["S-1", "S-2"])).unwrap();
    assert_eq!((f.an_plan.len(), f.masse.len()), (1, 1));
    let mut neu = f.stand;
    assert_eq!(neu.system.teile[0].b, 0.2, "PLAN ändert sein Modell selbst");
    assert_eq!(neu.system.teile[1].b, 0.24);
    let a = neu.bemessung.clone().unwrap();
    let auftrag = a.offener_auftrag(&neu.system).unwrap();
    assert_eq!(auftrag.revision, "R1");
    assert!(!auftrag.freigabe);
    assert_eq!(auftrag.aenderungen.len(), 1);
    assert_eq!(auftrag.aenderungen[0].bauteil, "S-1");
    assert_eq!(auftrag.aenderungen[0].nachher, "240");
    neu.system.teile[0].b = 0.24;
    assert!(a.offener_auftrag(&neu.system).is_none());
    assert_eq!(a.im_zustand(&neu.system, Zustand::Ausgefuehrt).len(), 1);
    neu.system.teile[0].b = 0.3;
    assert_eq!(a.im_zustand(&neu.system, Zustand::Ueberholt).len(), 1);

    let text = serde_json::to_string(&neu).unwrap();
    assert_eq!(serde_json::from_str::<Stand>(&text).unwrap(), neu);
    // Entwürfe ohne Bemessungslauf bekommen kein neues Feld.
    assert!(!serde_json::to_string(&s).unwrap().contains("bemessung\":"));
}

fn eingabe(id: &str, nachweis: usize, eingabe: Value) -> Vorschlag {
    Vorschlag {
        bauteil: id.into(),
        nachweis,
        eingabe,
        ..Default::default()
    }
}
fn uebernommen(s: &Stand, v: &Vorschlag) -> R<Stand> {
    let mut neu = s.clone();
    let mut buch = Fachbuch::default();
    assert!(buch.eintragen(s, v)?);
    buch.schreiben(&mut neu)?;
    Ok(neu)
}
#[test]
fn zusagen_und_bestaetigungen_bleiben_menschensache() {
    let (_, mut s) = crate::stahlbau::tests::beispiel("DE");
    let alt = s.stahlbau["ST-01"].clone();
    s.stahlbau.insert("ST-09".into(), alt.clone());
    let mut wert = serde_json::to_value(&alt).unwrap();
    assert_eq!(wert["regeln"], true);
    assert_ne!(wert["bestaetigt"], "");
    assert!(Fachbuch::default()
        .enthaelt(&s, &eingabe("ST-01", 6, wert.clone()))
        .unwrap());
    wert["quelle"] = json!("Andere synthetische Quelle für den Test");
    let v = eingabe("ST-01", 6, wert.clone());
    assert!(!Fachbuch::default().enthaelt(&s, &v).unwrap());
    let neu = uebernommen(&s, &v).unwrap();
    let e = serde_json::to_value(&neu.stahlbau["ST-01"]).unwrap();
    assert_eq!(e["quelle"], wert["quelle"]);
    assert_eq!(e["bestaetigt"], "");
    assert_eq!(e["regeln"], true, "Schon zugesagt");
    assert_eq!(neu.stahlbau["ST-09"], alt, "Fremde Einträge bleiben gleich");
    // Für ein neues Bauteil hat noch niemand etwas zugesagt.
    let neu = uebernommen(&s, &eingabe("ST-02", 6, wert.clone())).unwrap();
    let e = serde_json::to_value(&neu.stahlbau["ST-02"]).unwrap();
    for k in ["regeln", "ungeschwaecht", "ausgesteift"] {
        assert_eq!(e[k], false, "{k}");
    }
    let mut falsch = wert.clone();
    falsch["manuell"] = json!(true);
    assert!(uebernommen(&s, &eingabe("ST-01", 6, falsch)).is_err());
    wert["erfunden"] = json!(1);
    assert!(uebernommen(&s, &eingabe("ST-01", 6, wert)).is_err());
}
#[test]
fn listen_behalten_kopfdaten_und_reihenfolge() {
    use crate::mauerwerk::{Eingabe, Wand};
    let wand = |id: &str, t: f64| Wand {
        id: format!("Nachweis {id}"),
        objekt: id.into(),
        t,
        material_ok: true,
        ..Default::default()
    };
    let kopf = |waende| Eingabe {
        land: "DE".into(),
        norm: "Synthetisch".into(),
        waende,
        ..Default::default()
    };
    let mut s = Stand {
        mauerwerk: Some(kopf(vec![wand("W-1", 0.175), wand("W-2", 0.175)])),
        ..Default::default()
    };
    let v = |k: &Eingabe| eingabe("W-1", 13, serde_json::to_value(k).unwrap());
    let neu = uebernommen(&s, &v(&kopf(vec![wand("W-1", 0.24)]))).unwrap();
    let w = &neu.mauerwerk.as_ref().unwrap().waende;
    assert_eq!((w[0].t, w[0].material_ok), (0.24, true));
    assert_eq!(w[1], wand("W-2", 0.175));
    let mut anders = kopf(vec![wand("W-1", 0.24)]);
    anders.norm = "Andere Norm".into();
    assert!(uebernommen(&s, &v(&anders)).is_err());
    assert!(uebernommen(&s, &v(&kopf(vec![wand("W-2", 0.24)]))).is_err());
    // Ein leeres Fach übernimmt die Kopfdaten, aber keine Zusage.
    s.mauerwerk = None;
    let neu = uebernommen(&s, &v(&anders)).unwrap();
    let m = neu.mauerwerk.unwrap();
    assert_eq!(m.norm, "Andere Norm");
    assert!(!m.waende[0].material_ok);
}

/// Wechselt einmal vom IPE 300 zum HE 200 B. Erfunden, keine Bemessung.
pub(crate) fn profilwechsel(a: &Auftrag, t: &Körper) -> Fund {
    let name = |p: Option<&Profil>| {
        if p == Some(&Profil::heb200()) {
            "HE 200 B"
        } else {
            "IPE 300"
        }
    };
    let mut wert = serde_json::to_value(&a.stand.stahlbau["ST-01"]).map_err(|e| e.to_string())?;
    wert["koerper"] = json!({"b": 0.2, "h": 0.2, "stahlprofil": Profil::heb200()});
    Ok(match t.id.as_str() {
        "ST-01" => Some(Vorschlag {
            bauteil: t.id.clone(),
            nachweis: 6,
            angaben: vec![Angabe {
                name: "Profil".into(),
                vorher: name(t.stahlprofil.as_ref()).into(),
                nachher: "HE 200 B".into(),
                einheit: String::new(),
                im_modell: true,
            }],
            ausnutzung: Some(0.914),
            massgebend: a
                .netz
                .faelle
                .first()
                .map(|f| (f.clone(), "Synthetische Biegung".into())),
            geprueft: 2,
            quellen: vec!["Synthetische Profilreihe".into()],
            eingabe: wert,
            ..Default::default()
        }),
        "ST-02" => Some(Vorschlag::offen(t, 6, "Stahlgüte fehlt.")),
        "ST-03" => Some(Vorschlag {
            bauteil: t.id.clone(),
            nachweis: 6,
            ausnutzung: Some(1.25),
            ..Default::default()
        }),
        _ => None,
    })
}
pub(crate) const PROFILWECHSEL: Faecher = &[(Fach::Stahl, profilwechsel)];

/// Drei gleiche Träger nebeneinander, bestätigt.
pub(crate) fn drei_traeger() -> (Plan, Stand) {
    let (p, mut stand) = crate::stahlbau::tests::beispiel("DE");
    let s = &mut stand.system;
    let (teil, last, lager) = (s.teile[0].clone(), s.lasten[0].clone(), s.lager.clone());
    for (id, y) in [("ST-02", 2.), ("ST-03", 4.)] {
        let mut t = teil.clone();
        t.id = id.into();
        for q in t.punkte.iter_mut().flatten() {
            q[1] = y;
        }
        s.teile.push(t);
        let mut l = last.clone();
        l.id = id.into();
        s.lasten.push(l);
        for q in &lager {
            let mut q = q.clone();
            q.ort[1] = y;
            s.lager.push(q);
        }
    }
    bestaetigen(&p, &mut stand);
    (p, stand)
}
#[test]
fn profilwechsel_mit_wirklichem_gebaeudelauf() {
    let (p, s) = drei_traeger();
    let stop = AtomicBool::new(false);
    let erster = crate::arbeit::probelauf(&p, &s.system, &stop).unwrap();
    let mut laeufe = 0;
    let b = schleife(
        &p,
        &s,
        PROFILWECHSEL,
        erster,
        |s| {
            laeufe += 1;
            assert_eq!(s.system.teile[0].stahlprofil, Some(Profil::heb200()));
            assert_eq!(s.system.bestaetigt, s.system.stand(&p));
            crate::arbeit::probelauf(&p, &s.system, &stop)
        },
        &Fortschritt::default(),
        &stop,
    )
    .unwrap();
    assert_eq!((b.ausgang.clone(), laeufe), (Ausgang::Ruhe, 1));
    let f = annehmen(&p, &s, &b, &ids(&["ST-01"])).unwrap();
    let t = &f.stand.system.teile[0];
    assert_eq!((t.b, t.h), (0.2, 0.2));
    assert_eq!(t.stahlprofil, Some(Profil::heb200()));
    assert_eq!(f.stand.system.teile[1..], s.system.teile[1..]);
    let e = serde_json::to_value(&f.stand.stahlbau["ST-01"]).unwrap();
    assert_eq!(e["bestaetigt"], "");
    assert_eq!(f.fach.len(), 1);
}

fn decke_auf_240(_: &Auftrag, t: &Körper) -> Fund {
    let mut v = breite(t, 240.);
    v.angaben[0].name = "Dicke".into();
    Ok(Some(v))
}
/// Eine dickere Decke wiegt mehr. Der Lauf muss das in seiner Kopie mitnehmen
/// und darf den Lastansatz dabei nicht im Namen der Person bestätigen.
#[test]
fn lastansatz_folgt_der_deckendicke_nur_in_der_kopie() {
    const DECKE: Faecher = &[(Fach::Beton, decke_auf_240)];
    let (p, system) = crate::lastansatz::tests::decke_mit_ansatz();
    let mut s = Stand::neu(&p);
    s.system = system;
    s.system.pruefer = "Softwaretest".into();
    bestaetigen(&p, &mut s);
    let zustand = |s: &Stand| {
        let a = s.system.lastansatz.as_ref().unwrap();
        a.zustand(&s.system, &p)
    };
    assert_eq!(zustand(&s), Lastansatz::Bestaetigt);
    // Auflagerkraft im ständigen Lastfall des ersten und des letzten Laufs.
    let auflast = |(n, l): &(Arc<Netz>, Arc<Lauf>)| -> f64 {
        let i = n.faelle.iter().position(|f| f == "G").unwrap();
        l.faelle[i].lager.iter().map(|k| k[2]).sum()
    };
    let stop = AtomicBool::new(false);
    let erster = crate::arbeit::probelauf(&p, &s.system, &stop).unwrap();
    let vorher = auflast(&erster);
    let mut nachher = vec![];
    let b = schleife(
        &p,
        &s,
        DECKE,
        erster,
        |s| {
            assert_eq!(s.system.teile[0].b, 0.24);
            assert_eq!(zustand(s), Lastansatz::Unbestaetigt);
            let x = crate::arbeit::probelauf(&p, &s.system, &stop)?;
            nachher.push(auflast(&x));
            Ok(x)
        },
        &Fortschritt::default(),
        &stop,
    )
    .unwrap();
    assert_eq!((b.ausgang.clone(), nachher.len()), (Ausgang::Ruhe, 1));
    // 20 m² · 0,04 m · 25 kN/m³ = 20 kN mehr Eigengewicht.
    assert!((nachher[0] - vorher - 20.).abs() < 1e-3, "{nachher:?}");
    assert_eq!(s.system.teile[0].b, 0.2);
    assert_eq!(zustand(&s), Lastansatz::Bestaetigt);

    // Gilt der Ansatz schon für den Ausgangsstand nicht, rechnet der Lauf mit
    // neuen Maßen nicht weiter.
    let mut offen = s.clone();
    offen.system.teile[0].b = 0.22;
    bestaetigen(&p, &mut offen);
    let x = schleife(
        &p,
        &offen,
        DECKE,
        leer(),
        |_| panic!("Ohne Lastansatz keine Rechnung"),
        &Fortschritt::default(),
        &stop,
    )
    .unwrap();
    assert_eq!(x.durchlaeufe, 0);
    assert!(!x.teile.is_empty());
    assert!(x
        .teile
        .values()
        .flatten()
        .all(|e| e.lage == Lage::Offen && !e.vorschlag.annehmbar()));
    assert!(matches!(x.ausgang, Ausgang::Rechenfehler(t) if t.contains("bestätigen")));
}

fn mit_stahl(p: &Plan, namen: &[&str]) -> Stand {
    let mut s = modell(p, namen);
    let alt = crate::stahlbau::tests::beispiel("DE").1.stahlbau["ST-01"].clone();
    s.stahlbau.insert("S-1".into(), alt);
    s
}
fn mauer(t: &Körper) -> Vorschlag {
    use crate::mauerwerk::{Eingabe, Wand};
    let e = Eingabe {
        norm: "Synthetisch".into(),
        waende: vec![Wand {
            id: t.id.clone(),
            objekt: t.id.clone(),
            t: 0.24,
            ..Default::default()
        }],
        ..Default::default()
    };
    Vorschlag {
        nachweis: 13,
        eingabe: serde_json::to_value(e).unwrap(),
        ..breite(t, t.b * 1000.)
    }
}
/// Erst der Querschnitt mit Nachweis 6, danach ein anderer Nachweis.
fn erst_mass_dann_detail(a: &Auftrag, t: &Körper) -> Fund {
    if t.b < 0.1 {
        return Ok(Some(mauer(t)));
    }
    let mut wert = serde_json::to_value(&a.stand.stahlbau[&t.id]).unwrap();
    wert["quelle"] = json!("Synthetische Eingabe zum kleineren Querschnitt");
    Ok(Some(Vorschlag {
        nachweis: 6,
        eingabe: wert,
        ..breite(t, 80.)
    }))
}
/// Erst ein Detail ohne neues Maß, danach nur noch der passende Querschnitt.
fn erst_detail_dann_mass(a: &Auftrag, t: &Körper) -> Fund {
    Ok(Some(match (t.id.as_str(), &a.stand.mauerwerk) {
        ("S-1", None) => mauer(t),
        ("S-1", Some(_)) => breite(t, 200.),
        _ => breite(t, 240.),
    }))
}
const ERST_MASS: Faecher = &[(Fach::Holz, erst_mass_dann_detail)];
const ERST_DETAIL: Faecher = &[(Fach::Holz, erst_detail_dann_mass)];

#[test]
fn wechselnder_nachweis_verliert_weder_mass_noch_eingabe() {
    let p = Plan::neu();
    let s = mit_stahl(&p, &["S-1"]);
    let b = laufen(&p, &s, ERST_MASS);
    assert_eq!((b.ausgang.clone(), b.durchlaeufe), (Ausgang::Ruhe, 2));
    let v = &b.teile["S-1"];
    assert_eq!(
        v.iter()
            .map(|e| (e.vorschlag.nachweis, e.aus))
            .collect::<Vec<_>>(),
        [(6, Some(1)), (13, None)]
    );
    // Das Maß steht einmal da und geht vom wirklichen Modell aus.
    assert!(v[0].vorschlag.angaben.is_empty());
    let a = &v[1].vorschlag.angaben[0];
    assert_eq!((a.vorher.as_str(), a.nachher.as_str()), ("200", "80"));
    let f = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap();
    assert_eq!(f.stand.system.teile[0].b, 0.08);
    assert_eq!((f.masse.len(), f.fach.len()), (1, 2));
    assert!(f.hinweise.iter().any(|x| x.contains("aus Durchlauf 1")));
    let e = serde_json::to_value(&f.stand.stahlbau["S-1"]).unwrap();
    assert_eq!(
        e["quelle"],
        "Synthetische Eingabe zum kleineren Querschnitt"
    );
    assert_eq!(f.stand.mauerwerk.unwrap().waende[0].t, 0.24);
}

#[test]
fn detail_aus_frueherem_durchlauf_bleibt_im_bericht() {
    let p = Plan::neu();
    let s = modell(&p, &["S-1", "S-2"]);
    let b = laufen(&p, &s, ERST_DETAIL);
    assert_eq!((b.ausgang.clone(), b.durchlaeufe), (Ausgang::Ruhe, 2));
    let v = &b.teile["S-1"];
    assert_eq!((v[0].vorschlag.nachweis, v[0].aus), (13, Some(1)));
    assert_eq!(v[0].lage, Lage::Vorschlag);
    assert_eq!(v[1].lage, Lage::Unveraendert);
    // „S-2“ nennt zweimal denselben Nachweis. Es zählt nur der letzte.
    assert_eq!(b.teile["S-2"].len(), 1);
    let f = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap();
    assert_eq!(f.stand.mauerwerk.unwrap().waende[0].objekt, "S-1");
    assert_eq!(f.stand.system.teile[0].b, 0.2);
}

/// Nennt die Querschnittswerte nur, solange das Profil neu ist.
fn profil_nur_beim_wechsel(a: &Auftrag, t: &Körper) -> Fund {
    let mut v = profilwechsel(a, t)?;
    if let Some(v) = &mut v {
        if t.stahlprofil == Some(Profil::heb200()) {
            v.eingabe.as_object_mut().unwrap().remove("koerper");
        }
    }
    Ok(v)
}
#[test]
fn neues_profil_behaelt_seine_werte_bis_zur_annahme() {
    let (p, s) = drei_traeger();
    let b = laufen(&p, &s, &[(Fach::Stahl, profil_nur_beim_wechsel)]);
    assert_eq!((b.ausgang.clone(), b.durchlaeufe), (Ausgang::Ruhe, 2));
    assert_eq!(b.teile["ST-01"].len(), 1);
    let f = annehmen(&p, &s, &b, &ids(&["ST-01"])).unwrap();
    assert_eq!(f.stand.system.teile[0].stahlprofil, Some(Profil::heb200()));
}

#[test]
fn ein_vorschlag_je_anschluss_laesst_die_anderen_stehen() {
    let karte = |namen: &[&str]| {
        let mut e = serde_json::to_value(crate::holzanschluss::Eingabe::default()).unwrap();
        e["bauteil"] = json!("S-1");
        let o = namen.iter().map(|n| ((*n).to_owned(), e.clone()));
        eingabe("S-1", 11, serde_json::Value::Object(o.collect()))
    };
    let s = Stand::default();
    let s = uebernommen(&s, &karte(&["Anfang"])).unwrap();
    let s = uebernommen(&s, &karte(&["Ende"])).unwrap();
    assert_eq!(s.holzanschluss.len(), 2);
    let enthaelt = |v: &Vorschlag| Fachbuch::default().enthaelt(&s, v).unwrap();
    assert!(enthaelt(&karte(&["Ende"])));
    assert!(!enthaelt(&karte(&["Ende", "Mitte"])));
    // Erst wenn der neue Vorschlag beide Enden nennt, ersetzt er den alten.
    let beide = karte(&["Anfang", "Ende"]);
    assert!(!super::fachbuch::ersetzt(&karte(&["Ende"]), &beide));
    assert!(super::fachbuch::ersetzt(&beide, &karte(&["Ende"])));
}

/// Schlägt zuerst 1,80 m vor und nach der Annahme 2,00 m. Erfunden.
fn fundament(a: &Auftrag, t: &Körper) -> Fund {
    use crate::gruendung::{Eingabe, Fundament};
    let seite = if a.stand.gruendung.is_none() { 1.8 } else { 2. };
    let e = Eingabe {
        ausgabe: "Synthetisch".into(),
        fundamente: vec![Fundament {
            id: format!("{} · Fundament", t.id),
            ort: [1., 2.5, -1.2],
            bx: seite,
            by: seite,
            dicke: 0.5,
            bindung: a.run.into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    Ok(Some(Vorschlag {
        bauteil: t.id.clone(),
        nachweis: 9,
        angaben: vec![Angabe {
            name: "Fundamentart".into(),
            vorher: String::new(),
            nachher: "Einzelfundament".into(),
            einheit: String::new(),
            im_modell: false,
        }],
        ausnutzung: Some(0.8),
        eingabe: serde_json::to_value(e).unwrap(),
        ..Default::default()
    }))
}
const FUNDAMENT: Faecher = &[(Fach::Gruendung, fundament)];
fn fundament_offen(a: &Auftrag, t: &Körper) -> Fund {
    let mut v = fundament(a, t)?;
    if let Some(v) = &mut v {
        v.offen.push("Bodenkennwerte fehlen.".into());
    }
    Ok(v)
}

#[test]
fn ueberschneidende_fundamente_bleiben_offen() {
    let p = Plan::neu();
    // Die erfundene Suche setzt jedes Fundament an dieselbe Stelle.
    let s = modell(&p, &["S-1", "S-2"]);
    let b = laufen(&p, &s, FUNDAMENT);
    for id in ["S-1", "S-2"] {
        assert!(b.hat(id, Lage::Offen));
        let offen = &b.teile[id][0].vorschlag.offen;
        assert!(offen.len() == 1 && offen[0].contains("überschneiden sich"));
        assert!(annehmen(&p, &s, &b, &ids(&[id])).is_err());
    }
    assert!(laufen(&p, &modell(&p, &["S-1"]), FUNDAMENT).hat("S-1", Lage::Vorschlag));
}

#[test]
fn neues_fundament_geht_als_auftrag_an_plan() {
    let p = plan_mit_stuetze();
    let s = modell(&p, &["S-1"]);
    let b = laufen(&p, &s, FUNDAMENT);
    let f = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap();
    assert_eq!(
        f.an_plan,
        ["S-1 · Neu: Einzelfundament 1,80 × 1,80 × 0,50 m · Sohlenmitte X 1,000 Y 2,500 Z -1,200 m"]
    );
    assert_eq!((f.masse.len(), f.fach.len()), (0, 1));
    let mut s = f.stand;
    let eintrag = &s.gruendung.as_ref().unwrap().fundamente[0];
    assert_eq!((eintrag.bx, eintrag.bindung.as_str()), (1.8, ""));
    let a = s.bemessung.clone().unwrap();
    let auftrag = a.offener_auftrag(&s.system).unwrap();
    assert!(auftrag.aenderungen.is_empty() && !auftrag.freigabe);
    assert_eq!(auftrag.fundamente[0].masse_m, [1.8, 1.8, 0.5]);
    assert_eq!(auftrag.fundamente[0].bisher_m, None);
    assert_eq!(auftrag.fundamente[0].offen.len(), 1);
    let text = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Stand>(&text).unwrap(), s);

    // Ein neuer Vorschlag ersetzt den alten Auftrag für dasselbe Fundament.
    bestaetigen(&p, &mut s);
    let b = laufen(&p, &s, FUNDAMENT);
    let f = annehmen(&p, &s, &b, &ids(&["S-1"])).unwrap();
    let a = f.stand.bemessung.clone().unwrap();
    assert_eq!(a.fundamente().len(), 1);
    assert_eq!(a.fundamente()[0].masse_m, [2., 2., 0.5]);
    assert_eq!(a.fundamente()[0].bisher_m, Some([1.8, 1.8, 0.5]));
    // Ohne die Stütze darüber gilt der Auftrag nicht mehr.
    let mut leer = f.stand.system.clone();
    leer.teile.clear();
    assert!(a.offener_auftrag(&leer).is_none());

    // Mit offenen Punkten entsteht kein Auftrag.
    let s = modell(&p, &["S-1"]);
    let b = laufen(&p, &s, &[(Fach::Gruendung, fundament_offen)]);
    assert!(annehmen(&p, &s, &b, &ids(&["S-1"])).is_err());

    // Im eigenen Tragwerk gibt es keinen Empfänger.
    let p = Plan::neu();
    let s = modell(&p, &["S-1"]);
    let f = annehmen(&p, &s, &laufen(&p, &s, FUNDAMENT), &ids(&["S-1"])).unwrap();
    assert!(f.an_plan.is_empty());
    assert!(f.stand.bemessung.unwrap().auftrag.is_none());
}
/// STR-07: Plattendicke und Anker kommen über die Annahme in den Fachstand.
#[test]
fn stuetzenfuss_laesst_sich_uebernehmen() {
    let (_, s, _, _) = crate::stuetzenfuss::tests::beispiel(true);
    let e = s.stuetzenfuss.clone().unwrap();
    let id = e.stuetzen.keys().next().unwrap().clone();
    let mut neu = e.clone();
    crate::stuetzenfuss::suche::dicke_setzen(&mut neu, &id, 50.);
    let v = eingabe(&id, 26, serde_json::to_value(&neu).unwrap());
    assert!(!Fachbuch::default().enthaelt(&s, &v).unwrap());
    let da = uebernommen(&s, &v).unwrap();
    let w = serde_json::to_value(&da.stuetzenfuss).unwrap()["stuetzen"][&id].clone();
    assert_eq!(w["t_mm"], 50.);
    assert_eq!(w["bestaetigt"], "", "Neu zu bestätigen");
    assert_eq!(w["steif_bestaetigt"], true, "Schon zugesagt");
    // Ohne vorherigen Eintrag hat noch niemand etwas zugesagt.
    let leer = Stand::default();
    let da = uebernommen(&leer, &v).unwrap();
    let w = serde_json::to_value(&da.stuetzenfuss).unwrap()["stuetzen"][&id].clone();
    for k in ["steif_bestaetigt", "randbedingungen"] {
        assert_eq!(w[k], false, "{k}");
    }
}
