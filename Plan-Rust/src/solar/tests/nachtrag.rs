//! BIM-22 · Nachtrag: Ost-West-Aufstellung, Schatten, Stränge und Übergaben.
//! Sollwerte von Hand, siehe Plan-Rust/Test/BIM-22/Solaranlage.md. Moduldaten,
//! Wechselrichter und Temperaturen sind frei gewählte Prüfwerte.
use super::super::belegung::doppelreihen;
use super::super::schatten::{schatten, sonne, Schatten, Tag, TAGE};
use super::super::strang::{auslegen, Auslegung};
use super::super::uebergabe::bloecke;
use super::*;

fn ost_west() -> Angabe {
    Angabe {
        aufstellung: Aufstellung::OstWest { neigung: 10., ausrichtung: 90., spalt: 40., gasse: 0.6 },
        ..flach_angabe(0.)
    }
}
/// Belegter Standort auf 46,5° Nord mit der Nordrichtung ab Planoben.
fn mit_sonne(b: &Book, nord: f64) -> Book {
    let mut v = serde_json::to_value(&b.analysis).unwrap();
    let w = |n: &str, e: &str, w: f64| serde_json::json!({"name": n, "unit": e, "number": w});
    v["groups"][3] = serde_json::json!({"source": "Synthetischer Lageplan", "version": "1", "values": [
        w("Breite N", "°", 46.5), w("Länge E", "°", 11.3),
        w("Nord ab Planoben rechtsherum", "°", nord), w("Ortzeit inkl. Sommerzeit", "h", 14.),
        w("Minute", "min", 0.), w("Versatz zu UTC", "h", 2.), w("Höhe Vergleichsstab", "m", 3.)]});
    let mut b = b.clone();
    b.analysis = serde_json::from_value(v).unwrap();
    b
}
fn besonnung(b: &Book) -> Schatten {
    schatten(b, &auswerten(b)).unwrap()
}
fn strom() -> Strom {
    Strom { uoc: 37., umpp: 31., isc: 13.9, impp: 12.9, tk_uoc: -0.28, tk_umpp: Some(-0.35) }
}
fn wechselrichter() -> Wechselrichter {
    Wechselrichter {
        id: "wr".into(),
        name: "Probewechselrichter".into(),
        umax: 1000.,
        mpp: [200., 800.],
        imax: 26.,
        iscmax: 40.,
        eingaenge: 2,
        beleg: beleg("Synthetisches Datenblatt"),
    }
}
fn strang(id: &str, module: u32, parallel: u32) -> Vorgang {
    Vorgang::Strang {
        strang: Strang {
            id: id.into(),
            name: format!("Strang {id}"),
            feld: "a".into(),
            seite: 0,
            module,
            parallel,
            wechselrichter: "wr".into(),
            eingang: 1,
        },
    }
}
/// Satteldach mit 20 Modulen, Wechselrichter und Zelltemperaturen.
fn elektrisch() -> Book {
    let mut b = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    let temperatur = Temperatur { min: -10., max: 70., beleg: beleg("Synthetische Festlegung") };
    for v in [
        Vorgang::Modul { modul: Modul { strom: Some(strom()), ..pv() } },
        Vorgang::Wechselrichter { wechselrichter: wechselrichter() },
        Vorgang::Temperatur { temperatur },
    ] {
        b = setzen(&b, &v);
    }
    b
}
fn geprueft(b: &Book) -> Auslegung {
    auslegen(b, &auswerten(b))
}

/// Tiefe je Modul cos 10° = 0,984808 m. Eine Doppelreihe mit 40 mm Spalt ist
/// 2,009616 m tief, mit 0,6 m Gasse wiederholt sie sich nach 2,609616 m.
#[test]
fn ost_west_von_hand_gerechnet() {
    let r = doppelreihen(1., 10., 0.04, 0.6, 0.).unwrap();
    near(r.abstand, 2.609616, 1e-6);
    near(r.hoehe, 0.173648, 1e-6);
    assert!(doppelreihen(1., 1., 0.04, 0.6, 0.02).is_err(), "Flacher als das Dach");

    // Reihen laufen im Plan von oben nach unten. Frei sind 10,28 × 6,28 m:
    // 4 Doppelreihen zu 3 Modulen je Reihe, zusammen 24.
    let b = setzen(&mit_sonne(&buch(flachdach()), 0.), &feld("a", ost_west()));
    let f = stand(&b, "a");
    assert_eq!((f.anzahl, f.ungueltig()), (24, 0));
    assert_eq!(f.seiten.iter().map(|s| (s.plan, s.anzahl)).collect::<Vec<_>>(), [(90., 12), (270., 12)]);
    assert_eq!(f.richtung(), "Ost (90°) und West (270°)");
    let hoch = |p: &super::super::belegung::Platz, i: usize, j: usize| p.hoehen[i] - p.hoehen[j];
    for p in &f.plaetze {
        let paar = f.plaetze.iter().find(|q| q.platz == [p.platz[0], p.platz[1] ^ 1]).unwrap();
        assert_ne!(p.seite, paar.seite);
        // Hoch steht jeweils die Kante zum Partner.
        let steigt = if p.seite == 0 { hoch(p, 3, 0) } else { hoch(p, 0, 3) };
        near(steigt, 0.173648, 0.0201);
        let (oben, drueben) = if p.seite == 0 { (p.ecken[3], paar.ecken[0]) } else { (p.ecken[0], paar.ecken[3]) };
        near(oben.dist(drueben), 0.04, 1e-6);
    }
    // Eine Hälfte allein bleibt nie stehen.
    let mut d = buch(flachdach());
    dach_mut(&mut d).ablaeufe.push(Ablauf { ort: pt(4., 4.), ..ablauf() });
    let f = stand(&setzen(&d, &feld("a", ost_west())), "a");
    assert!(f.anzahl < 24 && f.anzahl % 2 == 0);
    assert_eq!(f.seiten[0].anzahl, f.seiten[1].anzahl);
}
fn ablauf() -> Ablauf {
    Ablauf { id: "ablauf".into(), name: "Ablauf".into(), ort: pt(4., 4.), durchmesser: None }
}

/// 46,5° Nord: mittags 90 − 46,5 − 23,44 = 20,06° im Winter, 43,5° zur
/// Tagundnachtgleiche und 66,94° im Sommer, jeweils genau aus Süden.
#[test]
fn sonnenstand_von_hand_gerechnet() {
    for ((_, d), soll) in TAGE.into_iter().zip([20.06f64, 43.5, 66.94]) {
        let s = sonne(46.5, 0., d, 0.);
        near(s[2], soll.to_radians().sin(), 1e-9);
        near(s[0], 0., 1e-9);
        assert!(s[1] > 0., "Süden liegt im Plan unten");
        // Nachmittags steht sie im Westen, links im Plan.
        assert!(sonne(46.5, 0., d, 3.)[0] < 0.);
    }
    // Nord liegt 90° rechts von Planoben, Süden also links.
    let s = sonne(46.5, 90., 0., 0.);
    assert!(s[0] < -0.7 && s[1].abs() < 1e-9);
}

/// Dachfläche nach Süden. Ohne Aufbau wirft das Dach selbst keinen Schatten.
#[test]
fn gaube_verschattet_und_das_eigene_dach_nicht() {
    let b = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    let fehlt = schatten(&b, &auswerten(&b)).unwrap_err();
    assert!(fehlt.contains("Breitengrad"), "{fehlt}");
    let b = mit_sonne(&b, 0.);
    let s = besonnung(&b);
    assert!(s.felder[0].ursachen.is_empty(), "{:?}", s.felder[0].ursachen);
    for m in &s.felder[0].module {
        // Sonne über 5° bis zum Stundenwinkel 53,5°: 29 Schritte zu 15 min.
        assert_eq!(m[0], Tag { moeglich: 7.25, schatten: 0. });
    }
    let b = setzen(&mit_sonne(&mit_gaube(5.), 0.), &feld("a", angabe(Format::Hoch)));
    let s = besonnung(&b);
    assert_eq!(s.felder[0].ursachen.iter().collect::<Vec<_>>(), ["Schleppgaube"]);
    // Unabhängig über die Höhe des Strahls über der Dachebene nachgerechnet:
    // Im Winter bleiben die Prüfpunkte 1,05 m neben der Gaube frei.
    assert_eq!(s.felder[0].tag(0), (0, 0.));
    assert_eq!(s.felder[0].tag(1), (12, 2.));
    // Im Juni entscheidet ein Zentimeter über den letzten Schritt.
    let (n, h) = s.felder[0].tag(2);
    assert!(n == 12 && (1.75..=2.).contains(&h), "{n} {h}");
    // Die Gaube sitzt mittig, vormittags und nachmittags gleichen sich aus.
    let f = stand(&b, "a");
    let mitte = |p: &super::super::belegung::Platz| (p.ecken[0].x + p.ecken[2].x) / 2.;
    for (p, m) in f.plaetze.iter().zip(&s.felder[0].module) {
        let q = f.plaetze.iter().position(|q| q.platz[1] == p.platz[1] && (mitte(p) + mitte(q) - 10.).abs() < 1e-6);
        let q = &s.felder[0].module[q.expect("Spiegelbild")];
        for (m, q) in m.iter().zip(q) {
            assert!(m.moeglich == q.moeglich && (m.schatten - q.schatten).abs() <= 0.25, "{m:?} {q:?}");
        }
    }
}

/// Reihen für 20° Sonnenhöhe. Im Winter ist mittags 20,06° erreicht. Der
/// Prüfpunkt 2,5 % über der Vorderkante liegt ab 19,07° im Schatten, das ist
/// ab dem Stundenwinkel 18,75° der Fall: beidseits 10 Schritte, also 5 h.
#[test]
fn reihenschatten_von_hand_gerechnet() {
    let d = Dach { attika: None, ..flachdach() };
    let b = setzen(&mit_sonne(&buch(d), 0.), &feld("a", flach_angabe(180.)));
    let (f, s) = (stand(&b, "a"), besonnung(&b));
    let spalten = f.plaetze.iter().map(|p| p.platz[0]).max().unwrap();
    let mut hinten = 0;
    for (p, m) in f.plaetze.iter().zip(&s.felder[0].module) {
        if p.platz[1] == 0 {
            assert_eq!(m[0].schatten, 0., "{:?}", p.platz);
        } else if p.platz[0] == spalten / 2 {
            assert_eq!(m[0], Tag { moeglich: 7.25, schatten: 5. }, "{:?}", p.platz);
            hinten += 1;
        }
        // Zur Tagundnachtgleiche steht die Sonne für die Reihen immer 43,5° hoch.
        assert_eq!(m[1].schatten, 0.);
    }
    assert!(hinten >= 2);
    assert_eq!(s.felder[0].ursachen.iter().collect::<Vec<_>>(), ["Modulreihen in Feld a"]);
    // Mit Attika kommt die Aufkantung als Ursache dazu.
    let b = setzen(&mit_sonne(&buch(flachdach()), 0.), &feld("a", flach_angabe(180.)));
    assert!(besonnung(&b).felder[0].ursachen.contains("Attika"));
}

#[test]
fn hoeheres_dach_sperrt_und_verschattet() {
    let b = mit_sonne(&setzen(&buch(flachdach()), &feld("a", flach_angabe(180.))), 0.);
    let mut hoch = b.clone();
    let ring = vec![pt(0., 5.), pt(4., 5.), pt(4., 8.), pt(0., 8.)];
    let mut d = Dach { id: "turm".into(), name: "Aufbau".into(), traufe: 6., umriss: ring.clone(), ..flachdach() };
    d.level = dach_mut(&mut hoch).level.clone();
    d.teile[0].ring = ring;
    hoch.volumes.fit.as_mut().unwrap().daecher.push(d);
    let f = stand(&hoch, "a");
    assert!(f.fehler.is_none(), "{:?}", f.fehler);
    assert!(f.gruende().iter().any(|(g, _)| g == "liegt unter Aufbau"), "{:?}", f.gruende());
    assert!(besonnung(&hoch).felder[0].ursachen.contains("Aufbau"));
    assert!(!besonnung(&b).felder[0].ursachen.contains("Aufbau"));
}

/// 12 Module: 12 · 37,0 · (1 + 0,0028 · 35) = 487,5 V. MPP 12 · 31,0 ·
/// (1 − 0,0035 · 45) = 313,4 V bei Hitze und 417,6 V bei Kälte.
#[test]
fn strang_von_hand_gerechnet() {
    let b = setzen(&elektrisch(), &strang("s", 10, 2));
    assert!(geprueft(&b).offen.is_empty(), "20 von 20 Modulen im Strang");
    let b = setzen(&elektrisch(), &strang("s", 12, 1));
    let p = geprueft(&b);
    let werte: Vec<f64> = p.straenge[0].vergleiche.iter().map(|v| v.wert).collect();
    for (ist, soll) in werte.iter().zip([487.512, 313.41, 417.57]) {
        near(*ist, soll, 1e-6);
    }
    assert!(p.straenge[0].passt() && p.eingaenge[0].passt());
    near(p.eingaenge[0].vergleiche[0].wert, 12.9, 1e-9);
    near(p.eingaenge[0].vergleiche[1].wert, 13.9, 1e-9);
    assert_eq!(p.offen, ["Feld a: 8 von 20 Modulen ohne Strang"]);

    // 24 Module: 975,0 V gehen, 835,1 V liegen über dem MPP-Bereich.
    let p = geprueft(&setzen(&elektrisch(), &strang("s", 24, 1)));
    let passt: Vec<_> = p.straenge[0].vergleiche.iter().map(|v| v.passt()).collect();
    assert_eq!(passt, [true, true, false]);
    assert_eq!(p.offen, ["Feld a: Stränge brauchen 24 Module, belegt sind 20"]);
    // 6 Module: 156,7 V bei Hitze liegen unter 200 V.
    assert!(!geprueft(&setzen(&elektrisch(), &strang("s", 6, 1))).straenge[0].vergleiche[1].passt());

    // Drei Stränge am Eingang: 38,7 A sind zu viel, 41,7 A Kurzschluss auch.
    let b = setzen(&setzen(&elektrisch(), &strang("s", 6, 2)), &strang("t", 8, 1));
    let e = &geprueft(&b).eingaenge[0];
    assert!(e.vergleiche.iter().all(|v| !v.passt()));
    assert!(e.fehler.iter().any(|f| f.contains("verschieden viele")), "{:?}", e.fehler);
    assert!(e.offen.iter().any(|f| f.contains("Rückstrom")));
}

#[test]
fn strang_ohne_angaben_bleibt_offen() {
    let mut b = elektrisch();
    b = setzen(&b, &strang("s", 10, 2));
    let mut ohne = b.clone();
    ohne.solar.temperatur = None;
    ohne.solar.module.iter_mut().for_each(|m| m.strom = None);
    let p = geprueft(&ohne);
    assert_eq!(p.straenge[0].offen.len(), 2);
    assert!(p.straenge[0].vergleiche.is_empty());
    let mut ohne = b.clone();
    ohne.solar.module[0].strom.as_mut().unwrap().tk_umpp = None;
    assert_eq!(geprueft(&ohne).straenge[0].vergleiche.len(), 1);

    // Was noch gebraucht wird, lässt sich nicht entfernen.
    for v in [Vorgang::FeldEntfernen { id: "a".into() }, Vorgang::WechselrichterEntfernen { id: "wr".into() }] {
        assert!(v.anwenden(&b).unwrap_err().contains("Strang"));
    }
    let ohne = setzen(&b, &Vorgang::StrangEntfernen { id: "s".into() });
    setzen(&ohne, &Vorgang::WechselrichterEntfernen { id: "wr".into() });
    // Kollektoren haben weder Strang noch elektrische Werte.
    assert!(Vorgang::Modul { modul: Modul { strom: Some(strom()), ..kollektor() } }.anwenden(&b).is_err());
    assert!(Vorgang::Modul { modul: Modul { apertur: Some(1.5), ..pv() } }.anwenden(&b).is_err());
    assert!(Vorgang::Modul { modul: Modul { apertur: Some(1.8), ..kollektor() } }.anwenden(&b).is_err(), "Über 1,7 m²");
}

/// 20 Module zu 22 kg und 4 kg Unterbau: 20 · 26 · 9,81 / 1000 = 5,1012 kN.
#[test]
fn lastuebergabe_erhaelt_summe_und_lage() {
    let mut a = angabe(Format::Hoch);
    let b = buch(satteldach(steil()));
    let ohne = tragwerkslasten(&setzen(&b, &feld("a", a.clone())));
    assert!(ohne[0].linien.is_empty());
    assert_eq!(ohne[0].offen, ["Masse der Unterkonstruktion fehlt"]);
    a.unterbau = Some(Wert { wert: 4., beleg: beleg("Synthetisches Datenblatt") });
    let b = setzen(&b, &feld("a", a.clone()));
    let l = &tragwerkslasten(&b)[0];
    assert!(l.offen.is_empty() && l.linien.len() == 2, "{l:?}");
    near(l.linien.iter().map(|l| l.kn).sum(), 5.1012, 1e-9);
    let f = stand(&b, "a");
    for x in &l.linien {
        assert!(x.bauteil.starts_with("koerper/"), "{}", x.bauteil);
        // Zehn Module zu 1,00 m mit neun Fugen zu 20 mm.
        near(pt(x.a[0], x.a[1]).dist(pt(x.b[0], x.b[1])), 10.18, 1e-9);
        assert!(f.plaetze.iter().any(|p| {
            let m = (p.ecken[0] + p.ecken[2]) * 0.5;
            (m.y - x.a[1]).abs() < 1e-9
        }));
    }
    // An der Gaube reißt die Reihe, die Summe bleibt.
    let b = setzen(&mit_gaube(5.), &feld("a", a));
    let l = &tragwerkslasten(&b)[0];
    near(l.linien.iter().map(|l| l.kn).sum(), stand(&b, "a").last().unwrap(), 1e-9);
    assert!(l.linien.len() > 2);
}

#[test]
fn uebergabe_an_buildingphysics() {
    assert!(uebergabe(&buch(satteldach(steil()))).is_none());
    let b = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    let v = uebergabe(&b).unwrap();
    assert!(v["felder"][0]["seiten"][0]["azimut_grad"].is_null(), "Ohne Quelle bleibt der Azimut offen");
    let v = uebergabe(&mit_sonne(&b, 0.)).unwrap();
    let f = &v["felder"][0];
    let s = &f["seiten"][0];
    assert_eq!((s["azimut_grad"].as_f64(), s["azimut_ab_sued_grad"].as_f64()), (Some(180.), Some(0.)));
    assert_eq!(s["leistung_kwp"], 8.);
    assert_eq!((&s["bloecke"][0]["spalten"], &s["bloecke"][0]["reihen"]), (&10.into(), &2.into()));
    assert_eq!((&f["modul"]["flaeche_m2"], &f["abstand_reihen_m"]), (&1.7.into(), &0.02.into()));
    // Blöcke decken jedes Modul genau einmal, auch neben der Gaube.
    let f = stand(&setzen(&mit_gaube(5.), &feld("a", angabe(Format::Hoch))), "a");
    let k = bloecke(&f, 0);
    assert!(k.len() > 1);
    assert_eq!(k.iter().map(|k| (k.spalten * k.reihen) as usize).sum::<usize>(), f.anzahl);
    // Ost-West: je Seite 4 Reihen zu 3 Modulen in einem Block.
    let b = setzen(&mit_sonne(&buch(flachdach()), 0.), &feld("a", ost_west()));
    let v = uebergabe(&b).unwrap();
    let seiten = v["felder"][0]["seiten"].as_array().unwrap();
    let kurz = |s: &serde_json::Value| (s["azimut_ab_sued_grad"].as_f64().unwrap(), s["bloecke"].as_array().unwrap().len());
    assert_eq!(seiten.iter().map(kurz).collect::<Vec<_>>(), [(-90., 1), (90., 1)]);
}

#[test]
fn ifc_schreibt_jedes_gueltige_modul() {
    let mut p = plan();
    let ohne = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    assert!(!ohne.contains("IFCSOLARDEVICE"));
    anlage(&mut p);
    let mit = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    assert_eq!(mit.matches("=IFCSOLARDEVICE(").count(), 12);
    assert_eq!(mit.matches(".SOLARPANEL.").count(), 12);
    assert_eq!(mit.matches(".POWERGENERATION.").count(), 1);
    assert!(mit.contains("'InstalledPowerKilowattPeak',$,IFCREAL(4.8)"), "Leistung fehlt");
    // Mit verschobener Gaube bleiben nur die sechs passenden Module.
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(2.) }).unwrap();
    let mit = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    assert_eq!(mit.matches("=IFCSOLARDEVICE(").count(), 6);
}

#[test]
fn neue_angaben_ueberstehen_das_speichern() {
    let b = setzen(&setzen(&elektrisch(), &strang("s", 10, 2)), &feld("b", Angabe { kante: 0, ..angabe(Format::Quer) }));
    let t = serde_json::to_string(&b.solar).unwrap();
    assert_eq!(serde_json::from_str::<Solaranlage>(&t).unwrap(), b.solar);
    // Ohne die neuen Angaben bleibt das Format unverändert.
    let alt = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    let t = serde_json::to_string(&alt.solar).unwrap();
    for neu in ["straenge", "wechselrichter", "temperatur", "apertur", "strom", "ost_west"] {
        assert!(!t.contains(neu), "{neu}");
    }
}

/// Große Anlage: die Schattenprüfung darf den Bereich nicht aufhalten.
#[test]
fn grosses_dach_bleibt_schnell() {
    let ring = vec![pt(0., 0.), pt(80., 0.), pt(80., 60.), pt(0., 60.)];
    let mut d = flachdach();
    d.umriss = ring.clone();
    d.teile[0].ring = ring;
    let b = setzen(&mit_sonne(&buch(d), 0.), &feld("a", flach_angabe(180.)));
    let a = auswerten(&b);
    assert!(a.felder[0].anzahl > 1000, "{}", a.felder[0].anzahl);
    let t = std::time::Instant::now();
    schatten(&b, &a).unwrap();
    eprintln!("{} Module in {:?}", a.felder[0].anzahl, t.elapsed());
}
