//! ELT-09 · Stromlaufplan am synthetischen Wohnhaus. Handprüfung und Grenzen
//! stehen in `Test/ELT-09/Stromlaufplan.md`.
use super::bemessungstests::{am_kreis, beleg, setze};
use super::stromlauf::*;
use super::stromlaufblatt::*;
use super::tests::{haus, klick, leuchten, ort, referenz, rollklick, REIHUM};
use super::*;
use crate::{
    agent::fachauftraege::probe::{ablauf, operation, Fall},
    app::Plan,
    detail::Book,
    kern::Doc,
    planblatt::{Mark, Page},
};
use eframe::egui;
use serde_json::json;

pub(super) fn angabe(text: &str) -> Angabe {
    Angabe {
        text: text.into(),
        quelle: "Synthetischer Kennwert".into(),
        stand: "Probe 1".into(),
    }
}
fn organ(kreis: u16) -> Vorgang {
    Vorgang::OrganSetzen {
        stelle: Stelle::Kreis(kreis),
        angabe: Some(angabe(&format!("Automat {kreis}"))),
    }
}
pub(super) fn klemmen(kreise: &[u16]) -> Vorgang {
    Vorgang::KlemmenVergeben {
        kreise: kreise.to_vec(),
        leiste: 1,
        neutralleiter: true,
        schutzleiter: true,
    }
}
fn wechsel(kreis: u16, verteiler: u32) -> Vorgang {
    Vorgang::VerteilerWechseln { kreis, verteiler }
}
fn an_geraet(kreise: &[u16], geraet: Option<u16>) -> Vorgang {
    Vorgang::FehlerstromschutzZuordnen {
        kreise: kreise.to_vec(),
        geraet,
    }
}
fn geraet(verteiler: u32, geraet: u16, text: &str) -> Vorgang {
    Vorgang::FehlerstromschutzSetzen {
        verteiler,
        geraet,
        angabe: Some(angabe(text)),
    }
}
pub(super) fn festhalten() -> Vorgang {
    Vorgang::PlanFesthalten {}
}

/// Von Hand geprüfter Fall. +V1 speist +V2. E-01 und E-02 hängen an FB1 von
/// +V1, E-03 hat kein Schutzorgan. E-04 liegt schon in +V2.
pub(super) fn fall() -> (Doc, Book, Modellstand, Elektro) {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = setze(
        &referenz(&m, REIHUM),
        &m,
        &[
            Vorgang::VerteilerSetzen {
                verteiler: 2,
                name: "Nebenverteiler".into(),
                netzpunkt: None,
                einspeisung: Some(1),
            },
            Vorgang::KreisSetzen {
                kreis: 4,
                name: "Werkstatt".into(),
                verteiler: 2,
                phase: Some(Phase::Drehstrom),
            },
            geraet(1, 1, "Gerät A"),
            geraet(2, 1, "Gerät B"),
            an_geraet(&[1, 2], Some(1)),
            am_kreis(1, Kennwert::Fehlerstrom, 30.),
            am_kreis(2, Kennwert::Fehlerstrom, 30.),
            organ(1),
            organ(2),
            klemmen(&[1, 2, 3, 4]),
        ],
    );
    b.elektro = e.clone();
    (d, b, m, e)
}
pub(super) fn plan_von(e: &Elektro, m: &Modellstand) -> Stromlaufplan {
    Stromlaufplan::neu(e, m).expect("Stromlaufplan")
}
fn strompfad(p: Pfad) -> String {
    match p {
        Pfad::Kreis(nr) => kreisname(nr),
        p => format!("{p:?}"),
    }
}
/// Klemme, Leiter und Stromkreis je Zeile der Klemmenliste.
pub(super) fn liste(p: &Stromlaufplan, id: u32) -> Vec<String> {
    klemmenliste(p.feld(id).unwrap())
        .into_iter()
        .map(|z| format!("{} {} {}", z.klemme, z.leiter, strompfad(z.pfad)))
        .collect()
}
pub(super) fn befunde(p: &Stromlaufplan, art: Art) -> Vec<&str> {
    let passend = p.befunde.iter().filter(|b| b.art == art);
    passend.map(|b| b.text.as_str()).collect()
}
fn texte(blaetter: &[Page]) -> Vec<String> {
    let marken = blaetter.iter().flat_map(|b| &b.d.marks);
    marken
        .filter_map(|m| match m {
            Mark::Text(_, text, ..) => Some(text.clone()),
            _ => None,
        })
        .collect()
}
pub(super) fn schematexte(
    b: &Book,
    p: &Stromlaufplan,
    e: &Elektro,
    m: &Modellstand,
    id: u32,
) -> Vec<String> {
    let k = Kopf::neu(&b.meta, p, e, m);
    texte(&schemablaetter(&k, p, p.feld(id).unwrap()))
}

#[test]
fn verteilerwechsel_fuehrt_schema_kennzeichen_und_klemmen_nach() {
    let (_, b, m, alt) = fall();
    let vorher = plan_von(&alt, &m);
    // Handliste: je Kreis Außenleiter, N und PE fortlaufend.
    assert_eq!(
        liste(&vorher, 1),
        [
            "+V1-XD1:1 L1 E-01",
            "+V1-XD1:2 N E-01",
            "+V1-XD1:3 PE E-01",
            "+V1-XD1:4 L2 E-02",
            "+V1-XD1:5 N E-02",
            "+V1-XD1:6 PE E-02",
            "+V1-XD1:7 L3 E-03",
            "+V1-XD1:8 N E-03",
            "+V1-XD1:9 PE E-03",
        ]
    );
    assert!(schematexte(&b, &vorher, &alt, &m, 1).contains(&"E-02 · Licht EG".to_string()));

    let (neu, text) = wechsel(2, 2).anwenden(&alt, &m).unwrap();
    for teil in [
        "„Nebenverteiler“",
        "Zuordnung zu FB1 entfällt",
        "XD1:6 bis 8 statt XD1:4 bis 6",
        "Bemessungsfehlerstrom",
    ] {
        assert!(text.contains(teil), "{teil}: {text}");
    }
    let nachher = plan_von(&neu, &m);
    // +V1 behält die Lücke, +V2 zählt nach der Klemme 5 von E-04 weiter.
    assert_eq!(
        liste(&nachher, 1),
        [
            "+V1-XD1:1 L1 E-01",
            "+V1-XD1:2 N E-01",
            "+V1-XD1:3 PE E-01",
            "+V1-XD1:7 L3 E-03",
            "+V1-XD1:8 N E-03",
            "+V1-XD1:9 PE E-03",
        ]
    );
    assert_eq!(
        liste(&nachher, 2),
        [
            "+V2-XD1:1 L1 E-04",
            "+V2-XD1:2 L2 E-04",
            "+V2-XD1:3 L3 E-04",
            "+V2-XD1:4 N E-04",
            "+V2-XD1:5 PE E-04",
            "+V2-XD1:6 L2 E-02",
            "+V2-XD1:7 N E-02",
            "+V2-XD1:8 PE E-02",
        ]
    );
    let (feld, a) = nachher.abgang(2).unwrap();
    assert_eq!(feld.id, 2);
    assert_eq!(a.schutz.kennzeichen, "+V2-FC02");
    assert_eq!(a.leitung, "+V2-WD02");
    // Das Gerät FB1 von +V2 ist ein anderes und gilt nicht von selbst.
    assert_eq!(a.fehlerstrom, Fehlerstromweg::Offen);
    assert_eq!(a.schutz.typ.text.as_deref(), Some("Automat 2"));
    // Alle anderen Stromkreise bleiben, wie sie waren.
    for nr in [1, 3, 4] {
        assert_eq!(nachher.abgang(nr).unwrap().1, vorher.abgang(nr).unwrap().1);
        assert_eq!(neu.kreise[&nr], alt.kreise[&nr]);
    }
    let [v1, v2] = [1, 2].map(|id| schematexte(&b, &nachher, &neu, &m, id));
    let titel = "E-02 · Licht EG".to_string();
    assert!(!v1.contains(&titel) && v2.contains(&titel));
    assert!(!v1.contains(&"-FC02".to_string()) && v2.contains(&"-FC02".to_string()));
    let mittel: Vec<String> = betriebsmittel(nachher.feld(2).unwrap())
        .into_iter()
        .map(|m| m.kennzeichen)
        .collect();
    assert!(mittel.contains(&"+V2-FC02".to_string()));
    assert!(!mittel.iter().any(|k| k.starts_with("+V1-FC02")));
    // KreisSetzen aus der Ansicht „Verteilung“ führt zum selben Stand.
    let (gleich, _) = Vorgang::KreisSetzen {
        kreis: 2,
        name: "Licht EG".into(),
        verteiler: 2,
        phase: Some(Phase::L2),
    }
    .anwenden(&alt, &m)
    .unwrap();
    assert_eq!(gleich, neu);
}

#[test]
fn stromkreis_ohne_schutzgeraet_bleibt_sichtbar_offen() {
    let (_, b, m, e) = fall();
    let p = plan_von(&e, &m);
    let a = p.abgang(3).unwrap().1;
    assert!(a.schutz.typ.offen() && a.schutz.strom.offen());
    assert_eq!(a.fehlerstrom, Fehlerstromweg::Offen);
    let offen = befunde(&p, Art::Offen);
    let soll = "E-03 · offen: Schutzorgan, Nennstrom, Fehlerstromschutz, Leitungstyp, Querschnitt";
    assert!(offen.contains(&soll), "{offen:#?}");
    let blatt = schematexte(&b, &p, &e, &m, 1);
    assert!(blatt.contains(&"-FC03".to_string()));
    assert!(blatt.iter().any(|t| t == "Gerät offen"), "{blatt:#?}");
    // Ohne Verbraucher ist die Leistung offen und nicht null.
    assert_eq!(p.abgang(4).unwrap().1.leistung, None);
    assert_eq!(a.leistung, Some(96.));
    let zeile = klemmenliste(p.feld(1).unwrap());
    let zeile = zeile.iter().find(|z| z.pfad == Pfad::Kreis(3)).unwrap();
    assert_eq!(zeile.innen, "+V1-FC03 · Gerät offen");
    // Offene Angaben sind kein Widerspruch.
    assert_eq!(p.widersprueche().count(), 0);
}

#[test]
fn mehrere_stromkreise_an_einem_fehlerstromschutz() {
    let (_, _, m, e) = fall();
    let p = plan_von(&e, &m);
    let g = &p.feld(1).unwrap().gruppen[0];
    assert_eq!(g.kreise, [1, 2]);
    assert_eq!(g.geraet.kennzeichen, "+V1-FB1");
    assert_eq!(g.geraet.strom.text.as_deref(), Some("30 mA"));
    // Ein Gerät hat nur einen Bemessungsfehlerstrom.
    let e2 = setze(&e, &m, &[am_kreis(2, Kennwert::Fehlerstrom, 300.)]);
    let p2 = plan_von(&e2, &m);
    assert!(p2.feld(1).unwrap().gruppen[0].geraet.strom.offen());
    assert_eq!(
        befunde(&p2, Art::Widerspruch),
        ["+V1 · -FB1 hat verschiedene Bemessungsfehlerströme: E-01 30 mA, E-02 300 mA"]
    );
    let f = festhalten().anwenden(&e2, &m).unwrap_err();
    assert!(f.contains("-FB1"), "{f}");
    // Ein anderer Automat ändert den gemeinsamen Schutz nicht.
    let mut tausch = organ(2);
    if let Vorgang::OrganSetzen { angabe: a, .. } = &mut tausch {
        *a = Some(angabe("Automat neu"));
    }
    let e3 = setze(&e, &m, &[tausch]);
    let k = &e3.kreise[&2].bemessung.kennwerte;
    assert_eq!(k[&Kennwert::Fehlerstrom], beleg(30.));
    // Ein anderes Gerät schon. Entfernen geht erst ohne Stromkreise.
    let e4 = setze(&e, &m, &[geraet(1, 1, "Gerät C")]);
    for nr in [1, 2] {
        let k = &e4.kreise[&nr].bemessung.kennwerte;
        assert!(!k.contains_key(&Kennwert::Fehlerstrom));
    }
    let weg = Vorgang::FehlerstromschutzSetzen {
        verteiler: 1,
        geraet: 1,
        angabe: None,
    };
    assert!(weg.anwenden(&e, &m).unwrap_err().contains("lösen"));
    let e5 = setze(&e, &m, &[an_geraet(&[1, 2], None), weg]);
    assert!(e5.verteiler[&1].fehlerstromschutz.is_empty());
}

#[test]
fn doppelte_klemme_ist_ein_widerspruch() {
    let (_, b, m, e) = fall();
    let doppelt = Vorgang::KlemmenSetzen {
        kreis: 3,
        leiste: 1,
        nummern: [(Leiter::L3, 7), (Leiter::N, 5), (Leiter::Pe, 9)].into(),
    };
    let e = setze(&e, &m, &[doppelt]);
    let p = plan_von(&e, &m);
    assert_eq!(
        befunde(&p, Art::Widerspruch),
        ["+V1 · Klemme XD1:5 mehrfach belegt: E-02 N, E-03 N"]
    );
    let zeilen = klemmenliste(p.feld(1).unwrap());
    let doppelt: Vec<Pfad> = zeilen
        .iter()
        .filter(|z| z.stand == "mehrfach belegt")
        .map(|z| z.pfad)
        .collect();
    assert_eq!(doppelt, [Pfad::Kreis(2), Pfad::Kreis(3)]);
    // Beide Stromkreise nennen den Widerspruch, die übrigen nicht.
    let betroffen = |nr| p.widersprueche().any(|b| b.betrifft(nr));
    assert_eq!([1, 2, 3].map(betroffen), [false, true, true]);
    let blatt = schematexte(&b, &p, &e, &m, 1);
    assert_eq!(blatt.iter().filter(|t| *t == "mehrfach belegt").count(), 2);
    assert!(festhalten().anwenden(&e, &m).is_err());
    // Dieselbe Nummer in einem anderen Verteiler oder auf einer anderen
    // Leiste ist zulässig.
    let andere = Vorgang::KlemmenSetzen {
        kreis: 3,
        leiste: 2,
        nummern: [(Leiter::L3, 1), (Leiter::N, 2), (Leiter::Pe, 3)].into(),
    };
    let e = setze(&e, &m, &[andere]);
    assert_eq!(plan_von(&e, &m).widersprueche().count(), 0);
}

#[test]
fn phasenwechsel_fuehrt_die_aussenleiterklemme_nach() {
    let (_, _, m, e) = fall();
    let phase = |p| Vorgang::KreisSetzen {
        kreis: 1,
        name: "Licht UG".into(),
        verteiler: 1,
        phase: Some(p),
    };
    let nummern = |e: &Elektro| e.kreise[&1].klemmen.nummern.clone();
    let l3 = setze(&e, &m, &[phase(Phase::L3)]);
    assert_eq!(
        nummern(&l3),
        [(Leiter::L3, 1), (Leiter::N, 2), (Leiter::Pe, 3)].into()
    );
    // Drehstrom: L2 und L3 sind neu und bleiben offen, bis jemand sie vergibt.
    let dreh = setze(&e, &m, &[phase(Phase::Drehstrom)]);
    assert_eq!(nummern(&dreh), nummern(&e));
    let p = plan_von(&dreh, &m);
    assert!(befunde(&p, Art::Offen).contains(&"E-01 · Klemme offen für L2, L3"));
    let voll = setze(&dreh, &m, &[klemmen(&[1])]);
    let n = nummern(&voll);
    assert_eq!(
        (n[&Leiter::L1], n[&Leiter::L2], n[&Leiter::L3]),
        (1, 10, 11)
    );
}

#[test]
fn kennzeichen_sind_eindeutig() {
    let (_, _, m, e) = fall();
    let mut alle: Vec<String> = plan_von(&e, &m)
        .felder
        .iter()
        .flat_map(betriebsmittel)
        .map(|m| m.kennzeichen)
        .filter(|k| k != "offen")
        .collect();
    let n = alle.len();
    alle.sort();
    alle.dedup();
    assert_eq!(alle.len(), n);
    // Zuleitung zu +V2 sitzt in +V1, die zu +V1 am Netzanschluss.
    for k in ["+NA-FC1001", "+V1-FC1002", "+NA-WD1001", "+V1-WD1002"] {
        assert!(alle.contains(&k.to_string()), "{k}");
    }
}

#[test]
fn jede_aenderung_am_modell_macht_den_plan_veraltet() {
    let (d, b, m, e) = fall();
    let p = plan_von(&e, &m);
    assert_eq!(p.aktualitaet(&e, &m), Aktualitaet::NieFestgehalten);
    let (fest, _) = festhalten().anwenden(&e, &m).unwrap();
    let stand = |e: &Elektro, m: &Modellstand| plan_von(e, m).aktualitaet(e, m);
    assert_eq!(stand(&fest, &m), Aktualitaet::Aktuell);
    assert!(festhalten().anwenden(&fest, &m).is_err());

    let veraltet = |e: &Elektro, m: &Modellstand| match stand(e, m) {
        Aktualitaet::Veraltet(t) => t,
        a => panic!("{a:?}"),
    };
    let nach = setze(&fest, &m, &[wechsel(2, 2)]);
    let t = veraltet(&nach, &m);
    assert!(t.contains(&"E-02 geändert".to_string()), "{t:?}");
    assert!(t.contains(&"+V1 geändert".to_string()), "{t:?}");
    assert!(!t.iter().any(|t| t.starts_with("E-01")), "{t:?}");
    for v in [
        organ(3),
        am_kreis(1, Kennwert::Nennstrom, 10.),
        Vorgang::QuerschnittSetzen {
            kreis: 1,
            beleg: Some(beleg(1.5)),
        },
        geraet(1, 2, "Gerät D"),
    ] {
        veraltet(&setze(&fest, &m, &[v]), &m);
    }
    // Eine Leuchte des gezeichneten Geschosses fehlt.
    let ebene = b.index();
    let nr = ebene as u16 + 1;
    let Ziel::Bauteil(_, id) = m.verbraucher[&leuchten(&m, ebene)[0]].ziel else {
        panic!("Leuchte ohne Bauteil")
    };
    let mut d2 = d.clone();
    d2.items.retain(|i| i.id != id);
    let m2 = Modellstand::lies(&d2, &b);
    assert!(veraltet(&fest, &m2).contains(&format!("E-{nr:02} geändert")));
    let p2 = plan_von(&fest, &m2);
    assert_eq!(
        befunde(&p2, Art::Widerspruch),
        [format!(
            "E-{nr:02} · 1 zugeordnete Verbraucher fehlen im Modell"
        )]
    );
    // Derselbe Inhalt gilt wieder als aktuell.
    assert_eq!(stand(&fest, &m), Aktualitaet::Aktuell);
}

#[test]
fn unzulaessige_eingaben_aendern_nichts() {
    let (_, _, m, e) = fall();
    let setzen = |leiste, nr| Vorgang::KlemmenSetzen {
        kreis: 1,
        leiste,
        nummern: [(Leiter::L1, nr)].into(),
    };
    let offen = Vorgang::KreisSetzen {
        kreis: 5,
        name: "Ohne Phase".into(),
        verteiler: 1,
        phase: None,
    };
    let e5 = setze(&e, &m, &[offen]);
    for (v, grund) in [
        (wechsel(1, 9), "gibt es nicht"),
        (wechsel(9, 1), "gibt es nicht"),
        (wechsel(1, 1), "liegt bereits"),
        (an_geraet(&[1], Some(7)), "FB7"),
        (an_geraet(&[], Some(1)), "Mindestens einen"),
        (geraet(1, 100, "Gerät"), "1 bis 99"),
        (geraet(1, 2, " "), "Bezeichnung"),
        (klemmen(&[5]), "Zuerst die Phase"),
        (klemmen(&[]), "Mindestens einen"),
        (setzen(0, 1), "Klemmenleiste"),
        (setzen(1, 0), "Klemmen von 1"),
        (setzen(1, 10_000), "Klemmen von 1"),
    ] {
        let f = v.anwenden(&e5, &m).unwrap_err();
        assert!(f.contains(grund), "{grund}: {f}");
    }
}

#[test]
fn speichern_laden_und_alte_datei() {
    let (d, mut b, m, e) = fall();
    b.elektro = setze(&e, &m, &[festhalten()]);
    let text = crate::detail::encode(&d, &b);
    let (d2, b2) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b2.elektro, b.elektro);
    let m2 = Modellstand::lies(&d2, &b2);
    let p = plan_von(&b2.elektro, &m2);
    assert_eq!(p.aktualitaet(&b2.elektro, &m2), Aktualitaet::Aktuell);
    // Eine Verteilung aus ELT-08 kennt keines der neuen Felder.
    let alt = serde_json::to_string(&referenz(&m, REIHUM)).unwrap();
    for feld in [
        "klemmen",
        "fehlerstromgeraet",
        "fehlerstromschutz",
        "planstand",
        "netz",
    ] {
        assert!(!alt.contains(&format!("\"{feld}\"")), "{feld}");
    }
    assert_eq!(
        serde_json::from_str::<Elektro>(&alt).unwrap(),
        referenz(&m, REIHUM)
    );
    // Eine Zuordnung zu einem fehlenden Gerät ist keine gültige Datei.
    b.elektro.kreise.get_mut(&1).unwrap().fehlerstromgeraet = Some(8);
    assert!(crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).is_err());
}

#[test]
fn dateien_nennen_stand_status_und_offene_angaben() {
    let (d, mut b, _, e) = fall();
    let dateien = |b: &Book| -> BTreeMap<String, Vec<u8>> {
        stromlauf_dateien(&d, b).unwrap().into_iter().collect()
    };
    let f = dateien(&b);
    assert_eq!(f.len(), 3);
    assert!(f["Stromlaufplan.pdf"].starts_with(b"%PDF"));
    let text = |n: &str| String::from_utf8(f[n].clone()).unwrap();
    let klemmen = text("Klemmenliste.csv");
    // Kopf, neun Klemmen in +V1 und fünf in +V2.
    assert_eq!(klemmen.lines().count(), 15);
    assert!(klemmen.contains("-XD1:4") && klemmen.contains("nicht festgehalten"));
    assert!(klemmen
        .lines()
        .skip(1)
        .all(|z| z.contains("ohne fachliche Freigabe")));
    let mittel = text("Betriebsmittel.csv");
    assert!(mittel.contains("Synthetischer Kennwert · Probe 1") && mittel.contains("offen"));
    // Jedes Blatt trägt den Hinweis.
    let m = Modellstand::lies(&d, &b);
    let p = plan_von(&e, &m);
    let k = Kopf::neu(&b.meta, &p, &e, &m);
    for blatt in alle_blaetter(&k, &p) {
        let t = texte(std::slice::from_ref(&blatt));
        assert!(
            t.iter().any(|t| t.contains("ohne fachliche Freigabe")),
            "{t:?}"
        );
        assert!(t.iter().any(|t| t.contains(&p.stand(&m).stand)), "{t:?}");
    }
    b.elektro = Elektro::default();
    assert!(dateien(&b).is_empty());
}

/// Jeder Stromkreis steht genau einmal auf den Blättern, auch wenn ein
/// Verteiler mehrere Blätter braucht.
#[test]
fn viele_stromkreise_verteilen_sich_auf_blaetter() {
    let (_, b, m, e) = fall();
    let mehr: Vec<Vorgang> = (10..30)
        .map(|kreis| Vorgang::KreisSetzen {
            kreis,
            name: format!("Kreis {kreis}"),
            verteiler: 1,
            phase: Some(Phase::L1),
        })
        .collect();
    let e = setze(&e, &m, &mehr);
    let p = plan_von(&e, &m);
    let f = p.feld(1).unwrap();
    let k = Kopf::neu(&b.meta, &p, &e, &m);
    let blaetter = schemablaetter(&k, &p, f);
    // 23 Stromkreise und die Zuleitung zu +V2, sieben je Blatt.
    assert_eq!(blaetter.len(), 4);
    let mut auf: Vec<u16> = (0..blaetter.len())
        .flat_map(|s| treffer(f, s).into_iter().map(|t| t.0))
        .collect();
    auf.sort_unstable();
    let soll: Vec<u16> = [1, 2, 3].into_iter().chain(10..30).collect();
    assert_eq!(auf, soll);
}

pub(super) fn projekt(c: &egui::Context) -> Plan {
    let (d, b, ..) = fall();
    let mut p = Plan::new(c);
    p.load_project(d, b, "Wohnhaus");
    p
}

#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = Box::new(projekt(&egui::Context::default()));
    let gut = |verteiler: u32| json!({"vorgang": "verteiler_wechseln", "kreis": 2, "verteiler": verteiler});
    let v = ablauf(
        &mut p,
        &Fall {
            fach: &FACHAUFTRAG,
            gut: gut(2),
            unbekannt: gut(9),
            stand: |p| p.book.elektro.clone(),
        },
    );
    assert_eq!(
        v.betroffen,
        ["E-02 Licht EG", "+V1 Unterverteilung", "+V2 Nebenverteiler"]
    );
    let z = |titel: &str| {
        let z = v.aenderungen.iter().find(|z| z.titel == titel);
        let z = z.unwrap_or_else(|| panic!("{titel}: {:#?}", v.aenderungen));
        (
            z.vorher.clone().unwrap(),
            z.nachher.clone().unwrap_or_default(),
        )
    };
    assert_eq!(
        z("E-02 · Kennzeichen"),
        ("+V1-FC02, +V1-WD02".into(), "+V2-FC02, +V2-WD02".into())
    );
    assert_eq!(
        z("+V1-FB1 · Stromkreise"),
        ("E-01, E-02".into(), "E-01".into())
    );
    assert_eq!(z("E-02 · Bemessungsfehlerstrom").1, "");
    assert!(v.unsicher.iter().any(|t| t.contains("Fehlerstromschutz")));
}

#[test]
fn jede_operation_des_agenten() {
    let mut p = Box::new(projekt(&egui::Context::default()));
    let geraet = json!({"text": "Gerät E", "quelle": "Synthetischer Auftrag", "stand": "1"});
    let ohne_quelle = json!({"text": "Gerät E", "quelle": "", "stand": "1"});
    let organ = |a: &serde_json::Value| json!({"vorgang": "organ_setzen", "stelle": {"kreis": 3}, "angabe": a});
    let fi = |a: &serde_json::Value| json!({"vorgang": "fehlerstromschutz_setzen", "verteiler": 1, "geraet": 2, "angabe": a});
    for (gut, luecke, grund) in [
        (organ(&geraet), organ(&ohne_quelle), "Quelle und Stand"),
        (fi(&geraet), fi(&ohne_quelle), "Quelle und Stand"),
        (
            json!({"vorgang": "fehlerstromschutz_zuordnen", "kreise": [3], "geraet": 1}),
            json!({"vorgang": "fehlerstromschutz_zuordnen", "geraet": 1}),
            "`kreise`",
        ),
        (
            json!({"vorgang": "klemmen_setzen", "kreis": 3, "leiste": 2, "nummern": {"l3": 1}}),
            json!({"vorgang": "klemmen_setzen", "kreis": 3, "nummern": {"l3": 1}}),
            "`leiste`",
        ),
        (
            json!({"vorgang": "plan_festhalten"}),
            json!({"vorgang": "plan_festhalten", "freigabe": true}),
            "freigabe",
        ),
    ] {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, grund)), |p| {
            p.book.elektro.clone()
        });
    }
    // Klemmen vergeben: N und PE müssen ausdrücklich genannt sein.
    let weg = r#"{"vorgang":"klemmen_setzen","kreis":3,"leiste":1}"#;
    (FACHAUFTRAG.ausfuehren)(&mut p, weg).unwrap();
    operation(
        &mut p,
        &FACHAUFTRAG,
        &json!({"vorgang": "klemmen_vergeben", "kreise": [3], "leiste": 1, "neutralleiter": true, "schutzleiter": true}),
        Some((
            json!({"vorgang": "klemmen_vergeben", "kreise": [3], "leiste": 1, "neutralleiter": true}),
            "`schutzleiter`",
        )),
        |p| p.book.elektro.clone(),
    );
    // Vorgänge anderer Bereiche und Freigaben gehen über diesen Auftrag nicht.
    for falsch in [
        r#"{"vorgang":"kreis_entfernen","kreis":1}"#,
        r#"{"vorgang":"freigeben"}"#,
        r#"[{"vorgang":"plan_festhalten"}]"#,
    ] {
        assert!((FACHAUFTRAG.vorschau)(&p, falsch).is_err(), "{falsch}");
    }
    let a = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(!a.contains("Synthetischer Kennwert"), "{a}");
}

#[test]
fn wechsel_festhalten_und_ruecknahme_ueber_echte_klicks() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = projekt(&c);
    let vorher = p.book.elektro.clone();
    p.open_elektro();
    klick(&c, &mut p, size, "Stromlaufplan");
    assert!(ort(&c, &mut p, size, "Stromlaufplan nicht festgehalten").is_some());
    rollklick(&c, &mut p, size, "Stand festhalten");
    klick(&c, &mut p, size, "Übernehmen");
    assert!(p.book.elektro.planstand.is_some());
    assert!(ort(&c, &mut p, size, "Stromlaufplan festgehalten und aktuell").is_some());

    // Klick in die Zeichnung wählt den Stromkreis.
    klick(&c, &mut p, size, "Ganzes Blatt");
    klick(&c, &mut p, size, "E-02 · Licht EG");
    klick(&c, &mut p, size, "Unterverteilung");
    klick(&c, &mut p, size, "+V2 · Nebenverteiler");
    assert_eq!(p.elektro.entwurf.kreise[&2].verteiler, 2);
    assert_eq!(p.book.elektro.kreise[&2].verteiler, 1);
    // Die Ansicht folgt dem Stromkreis und zeigt die Vorschau als veraltet.
    assert!(ort(&c, &mut p, size, "Schutzorgan +V2-FC02").is_some());
    assert!(matches!(p.elektro.aktualitaet, Aktualitaet::Veraltet(_)));
    klick(&c, &mut p, size, "Übernehmen");
    assert_eq!(p.book.elektro.kreise[&2].verteiler, 2);
    // Rückgängig bei offenem Bereich: Plan und Anzeige folgen sofort.
    p.history(false);
    assert!(ort(&c, &mut p, size, "Stromlaufplan festgehalten und aktuell").is_some());
    p.history(false);
    assert_eq!(p.book.elektro, vorher);
    assert!(ort(&c, &mut p, size, "Stromlaufplan nicht festgehalten").is_some());
}

/// Eine Änderung am Projekt bei offener Ansicht kennzeichnet den Plan beim
/// nächsten Bild. Eine begonnene Vorschau bleibt stehen.
#[test]
fn modellaenderung_bei_offener_ansicht() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = projekt(&c);
    (FACHAUFTRAG.ausfuehren)(&mut p, r#"{"vorgang":"plan_festhalten"}"#).unwrap();
    p.open_elektro();
    klick(&c, &mut p, size, "Stromlaufplan");
    let auftrag = r#"{"vorgang":"verteiler_wechseln","kreis":2,"verteiler":2}"#;
    (FACHAUFTRAG.ausfuehren)(&mut p, auftrag).unwrap();
    ort(&c, &mut p, size, "Stromlaufplan");
    assert!(matches!(p.elektro.aktualitaet, Aktualitaet::Veraltet(_)));
    assert!(p.elektro.plan.feld(2).unwrap().abgaenge.len() == 2);

    p.elektro.vorschau(&[organ(3)]).unwrap();
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, auftrag).is_err());
    p.history(false);
    assert!(ort(&c, &mut p, size, "Modell geändert, Vorschau veraltet").is_some());
    assert!(p.elektro_uebernehmen().is_err());
    assert!(p.elektro.pending());
}

#[test]
fn stromlaufplan_passt_in_die_fenstergroessen() {
    for size in [
        egui::vec2(1440., 900.),
        egui::vec2(1280., 720.),
        egui::vec2(1024., 620.),
        egui::vec2(720., 640.),
    ] {
        let c = egui::Context::default();
        let mut p = projekt(&c);
        p.open_elektro();
        klick(&c, &mut p, size, "Stromlaufplan");
        for text in [
            "Schema",
            "Klemmen",
            "Betriebsmittel",
            "Lesbar",
            "Ganzes Blatt",
        ] {
            let da = ort(&c, &mut p, size, text).is_some();
            assert!(da, "{text} sichtbar bei {size:?}");
        }
        klick(&c, &mut p, size, "Klemmen");
        let zeile = "+V1-XD1:1 · L1 · E-01 Licht UG";
        assert!(ort(&c, &mut p, size, zeile).is_some(), "{size:?}");
    }
}

/// Alle Blätter des geprüften Falls nach einem Verteilerwechsel und mit einer
/// doppelten Klemme, zum Ansehen.
#[test]
#[ignore = "Schreibt die Blätter zur Sichtprüfung nach ELT09_PDF"]
fn blaetter_zur_sichtpruefung() {
    let ziel = std::env::var("ELT09_PDF").expect("Pfad in ELT09_PDF");
    let (d, mut b, m, e) = fall();
    let doppelt = Vorgang::KlemmenSetzen {
        kreis: 3,
        leiste: 1,
        nummern: [(Leiter::L3, 7), (Leiter::N, 2), (Leiter::Pe, 9)].into(),
    };
    let liste = [
        festhalten(),
        wechsel(2, 2),
        an_geraet(&[4], Some(1)),
        doppelt,
    ];
    b.elektro = setze(&e, &m, &liste);
    let pdf = stromlauf_dateien(&d, &b).unwrap().remove(0).1;
    std::fs::write(ziel, pdf).unwrap();
}
