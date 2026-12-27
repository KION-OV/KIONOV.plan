//! ELT-09 · Tests zu Netzform, Zähler, Überspannungsschutz und Zuleitung.
//! Die Handprüfung steht in `Test/ELT-09/Stromlaufplan.md`.
use super::ansicht::Auswahl;
use super::bemessungstests::{beleg, setze};
use super::stromlauf::*;
use super::stromlaufblatt::*;
use super::stromlauftests::*;
use super::tests::{klick, ort, rollklick, tippe};
use super::*;
use crate::{
    agent::fachauftraege::probe::operation, app::Plan, detail::Book, kern::Doc, prueflauf,
};
use eframe::egui;
use serde_json::json;
use Leiter::{Pe, Pen, L1, L2, L3, N};

fn netzform(verteiler: u32, form: Netzform) -> Vorgang {
    Vorgang::NetzformSetzen {
        verteiler,
        netzform: Some(Netzangabe {
            form,
            quelle: "Synthetische Netzauskunft".into(),
            stand: "Probe 1".into(),
        }),
    }
}
fn zuleitung(verteiler: u32, typ: &str, flaeche: f64) -> Vorgang {
    Vorgang::ZuleitungSetzen {
        verteiler,
        leitung: Leitung {
            typ: Some(angabe(typ)),
            querschnitt: Some(beleg(flaeche)),
            verlegeart: None,
        },
    }
}
fn klemme(verteiler: u32, ende: Ende) -> Vorgang {
    Vorgang::ZuleitungKlemmen {
        verteiler,
        ende,
        leiste: 1,
    }
}
fn anschliessen(verteiler: u32, ende: Ende, anschluss: Option<Anschluss>) -> Vorgang {
    Vorgang::ZuleitungAnschliessen {
        verteiler,
        ende,
        anschluss,
    }
}
fn ableiter(verteiler: u32, schaltung: Option<Schaltung>) -> Vorgang {
    Vorgang::UeberspannungsschutzSetzen {
        verteiler,
        schutz: Some(Ueberspannungsschutz::Geraet {
            angabe: angabe("Ableiter A"),
            schaltung,
        }),
    }
}
fn einspeisung(verteiler: u32, einspeisung: Option<u32>) -> Vorgang {
    Vorgang::VerteilerSetzen {
        verteiler,
        name: "Nebenverteiler".into(),
        netzpunkt: None,
        einspeisung,
    }
}

/// Fall aus den Stromlauftests mit vollständiger Einspeisung. In +V1 wird der
/// PEN aufgeteilt, die Zuleitung zu +V2 liegt an beiden Enden auf Klemmen.
fn netzfall() -> (Doc, Book, Modellstand, Elektro) {
    let (d, mut b, m, e) = fall();
    let liste = [
        netzform(1, Netzform::TnCS),
        Vorgang::ZaehlerSetzen {
            verteiler: 1,
            angabe: Some(angabe("Zähler A")),
        },
        ableiter(1, Some(Schaltung::DreiEins)),
        zuleitung(1, "Leitung A 4x", 16.),
        klemme(1, Ende::Eingang),
        zuleitung(2, "Leitung B 5x", 6.),
        klemme(2, Ende::Abgang),
        klemme(2, Ende::Eingang),
    ];
    let e = setze(&e, &m, &liste);
    b.elektro = e.clone();
    (d, b, m, e)
}
fn widersprueche(e: &Elektro, m: &Modellstand) -> Vec<String> {
    let p = plan_von(e, m);
    let texte = befunde(&p, Art::Widerspruch);
    texte.into_iter().map(String::from).collect()
}
/// Klemmen der Zuleitungen aus der Klemmenliste.
fn zuleitungsliste(p: &Stromlaufplan, id: u32) -> Vec<String> {
    let mut out = liste(p, id);
    out.retain(|z| !z.contains(" E-"));
    out
}

/// Handliste: In +V1 enden die Stromkreise bei Klemme 9. Darauf folgen vier
/// Leiter der eigenen Zuleitung und fünf des Abgangs. In +V2 endet E-04 bei 5.
#[test]
fn zuleitung_liegt_an_beiden_enden_auf_klemmen() {
    let (_, b, m, e) = netzfall();
    let p = plan_von(&e, &m);
    assert_eq!(
        zuleitungsliste(&p, 1),
        [
            "+V1-XD1:10 L1 Eingang",
            "+V1-XD1:11 L2 Eingang",
            "+V1-XD1:12 L3 Eingang",
            "+V1-XD1:13 PEN Eingang",
            "+V1-XD1:14 L1 Abgang(2)",
            "+V1-XD1:15 L2 Abgang(2)",
            "+V1-XD1:16 L3 Abgang(2)",
            "+V1-XD1:17 N Abgang(2)",
            "+V1-XD1:18 PE Abgang(2)",
        ]
    );
    assert_eq!(
        zuleitungsliste(&p, 2),
        [
            "+V2-XD1:6 L1 Eingang",
            "+V2-XD1:7 L2 Eingang",
            "+V2-XD1:8 L3 Eingang",
            "+V2-XD1:9 N Eingang",
            "+V2-XD1:10 PE Eingang",
        ]
    );
    assert_eq!(widersprueche(&e, &m), Vec::<String>::new());
    let zeilen = klemmenliste(p.feld(1).unwrap());
    let pen = zeilen.iter().find(|z| z.leiter == "PEN").unwrap();
    assert_eq!(pen.innen, "+V1 PE und N");
    assert_eq!(
        (pen.typ.as_str(), pen.querschnitt.as_str()),
        ("Leitung A 4x", "16 mm²")
    );

    let texte = schematexte(&b, &p, &e, &m, 1);
    for t in [
        "Netzform TN-C-S",
        "PEN hier aufgeteilt",
        "Zähler A",
        "Ableiter A",
        "Schaltung 3+1",
        "-XD1:10 bis 13",
        "Leitung A 4x",
        "nach +V2",
        "Leitung B 5x",
        "-FA1",
    ] {
        assert!(texte.contains(&t.to_string()), "{t}: {texte:?}");
    }
    // Jedes Betriebsmittel einmal, die Zuleitung beim gespeisten Verteiler.
    let mittel = [1, 2].map(|id| {
        let liste = betriebsmittel(p.feld(id).unwrap()).into_iter();
        liste.map(|m| m.kennzeichen).collect::<Vec<_>>()
    });
    for (k, soll) in [
        ("+NA-PG1001", [1, 0]),
        ("+V1-FA1", [1, 0]),
        ("+NA-WD1001", [1, 0]),
        ("+V1-WD1002", [0, 1]),
    ] {
        let da = [0, 1].map(|i| mittel[i].iter().filter(|m| *m == k).count());
        assert_eq!(da, soll, "{k}: {mittel:?}");
    }
    // Der nachgeordnete Verteiler braucht weder Zähler noch eigenen Ableiter.
    let f = p.feld(2).unwrap();
    assert_eq!(
        (f.zaehler.is_none(), &f.ableiter),
        (true, &Ableiter::Keiner)
    );
    let offen = befunde(&p, Art::Offen);
    assert!(!offen.iter().any(
        |t| t.starts_with("+V2") && (t.contains("Zähler") || t.contains("Überspannungsschutz"))
    ));
}

/// Von Hand: Leiter der Zuleitung zu +V1 am Netz und zu +V2 dahinter.
#[test]
fn leiter_folgen_der_netzform() {
    let (_, _, m, e) = fall();
    assert_eq!((e.netzform(1), e.zuleiter(1)), (None, None));
    let abc = [L1, L2, L3];
    let mit = |rest: &[Leiter]| Some([&abc[..], rest].concat());
    for (form, am_netz, folge, dahinter) in [
        (Netzform::TnC, mit(&[Pen]), None, None),
        (
            Netzform::TnCS,
            mit(&[Pen]),
            Some(Netzform::TnS),
            mit(&[N, Pe]),
        ),
        (
            Netzform::TnS,
            mit(&[N, Pe]),
            Some(Netzform::TnS),
            mit(&[N, Pe]),
        ),
        (Netzform::Tt, mit(&[N]), Some(Netzform::Tt), mit(&[N, Pe])),
        (Netzform::It, mit(&[]), Some(Netzform::It), mit(&[Pe])),
    ] {
        let e = setze(&e, &m, &[netzform(1, form)]);
        assert_eq!(e.zuleiter(1), am_netz, "{form:?}");
        assert_eq!(e.netzform(2).map(|n| n.0), folge, "{form:?}");
        assert_eq!(e.zuleiter(2), dahinter, "{form:?}");
        if let Some((_, quelle)) = e.netzform(2) {
            assert_eq!(quelle, "folgt aus +V1");
        }
    }
    let e = setze(&e, &m, &[netzform(1, Netzform::TnC)]);
    let p = plan_von(&e, &m);
    let offen = befunde(&p, Art::Offen);
    assert!(
        offen
            .iter()
            .any(|t| t.starts_with("+V2") && t.contains("Stelle der Aufteilung")),
        "{offen:?}"
    );
}

/// Alle 25 Paare, von Hand aufgeschrieben.
#[test]
fn getrennte_leiter_werden_nicht_wieder_zum_pen() {
    use Netzform::*;
    let zulaessig = [
        (TnC, TnC),
        (TnC, TnCS),
        (TnCS, TnS),
        (TnS, TnS),
        (Tt, Tt),
        (It, It),
    ];
    let (_, _, m, e) = fall();
    for vor in Netzform::ALLE {
        for nach in Netzform::ALLE {
            let e = setze(&e, &m, &[netzform(1, vor), netzform(2, nach)]);
            let w = widersprueche(&e, &m);
            let falsch = w.iter().any(|t| t.contains("passt nicht hinter +V1"));
            assert_eq!(
                falsch,
                !zulaessig.contains(&(vor, nach)),
                "{vor:?} {nach:?}"
            );
            let pen = w.iter().any(|t| t.contains("schon getrennt"));
            let erwartet = matches!(vor, TnCS | TnS) && matches!(nach, TnC | TnCS);
            assert_eq!(pen, erwartet, "{vor:?} {nach:?}");
        }
    }
}

#[test]
fn fehlerstromschutz_und_ableiter_passen_zur_netzform() {
    use Schaltung::*;
    let (_, b, m, e) = fall();
    // +V1 hat FB1. Mit PEN-Schiene ist das ein Widerspruch.
    for form in Netzform::ALLE {
        let w = widersprueche(&setze(&e, &m, &[netzform(1, form)]), &m);
        let fb = w.iter().any(|t| t.contains("-FB1 im TN-C-System"));
        assert_eq!(fb, form == Netzform::TnC, "{form:?}: {w:?}");
        // Auch auf dem Blatt steht ein Verweis, nicht nur in der Liste.
        let e = setze(&e, &m, &[netzform(1, form)]);
        let texte = schematexte(&b, &plan_von(&e, &m), &e, &m, 1);
        assert!(texte.iter().any(|t| t.ends_with("Hinweise, siehe Liste")));
    }
    for (form, falsch) in [
        (Netzform::TnC, vec![VierNull, DreiEins]),
        (Netzform::TnCS, vec![]),
        (Netzform::TnS, vec![DreiNull]),
        (Netzform::Tt, vec![DreiNull, VierNull]),
        (Netzform::It, vec![]),
    ] {
        for s in Schaltung::ALLE {
            let e = setze(&e, &m, &[netzform(1, form), ableiter(1, Some(s))]);
            let w = widersprueche(&e, &m);
            let da = w.iter().any(|t| t.contains("in Schaltung"));
            assert_eq!(da, falsch.contains(&s), "{form:?} {s:?}");
        }
    }
    // Ohne Netzform gibt es keine Aussage, die Schaltung bleibt offen.
    let e2 = setze(&e, &m, &[ableiter(1, None)]);
    assert_eq!(widersprueche(&e2, &m), Vec::<String>::new());
    let p = plan_von(&e2, &m);
    let offen = befunde(&p, Art::Offen);
    assert!(offen.contains(&"+V1 · Schaltung des Überspannungsschutzes offen"));
    // Eine belegte Ausnahme erledigt die Angabe.
    let ohne = Vorgang::UeberspannungsschutzSetzen {
        verteiler: 1,
        schutz: Some(Ueberspannungsschutz::Ohne {
            angabe: angabe("Begründung A"),
        }),
    };
    let p = plan_von(&setze(&e, &m, &[ohne]), &m);
    let offen = befunde(&p, Art::Offen);
    assert!(!offen
        .iter()
        .any(|t| t.starts_with("+V1") && t.contains("Überspannungsschutz")));
}

#[test]
fn klemmen_der_zuleitung_zaehlen_bei_der_belegung_mit() {
    let (_, b, m, e) = netzfall();
    // Ein neuer Stromkreis zählt nach der höchsten Klemme der Zuleitungen.
    let kreis = Vorgang::KreisSetzen {
        kreis: 6,
        name: "Garten".into(),
        verteiler: 1,
        phase: Some(Phase::L1),
    };
    let neu = setze(&e, &m, &[kreis, klemmen(&[6])]);
    assert_eq!(neu.kreise[&6].klemmen.text(), "XD1:19 bis 21");
    // Doppelt belegt: PEN der Zuleitung auf Klemme 9 von E-03.
    let k = Klemmen {
        leiste: 1,
        nummern: [(L1, 10), (L2, 11), (L3, 12), (Pen, 9)].into(),
    };
    let doppelt = anschliessen(1, Ende::Eingang, Some(Anschluss::Klemmen(k)));
    let falsch = setze(&e, &m, &[doppelt]);
    assert_eq!(
        widersprueche(&falsch, &m),
        ["+V1 · Klemme XD1:9 mehrfach belegt: Zuleitung PEN, E-03 PE"]
    );
    let p = plan_von(&falsch, &m);
    let texte = schematexte(&b, &p, &falsch, &m, 1);
    assert!(texte.contains(&"mehrfach belegt".to_string()));
    // Ein PEN passt nicht mehr, sobald N und PE getrennt ankommen.
    let tns = setze(&e, &m, &[netzform(1, Netzform::TnS)]);
    assert_eq!(
        widersprueche(&tns, &m),
        ["+V1 · Eingang der Zuleitung: Klemme für PEN passt nicht zu TN-S"]
    );
    let p = plan_von(&tns, &m);
    let offen = befunde(&p, Art::Offen);
    assert!(offen.contains(&"+V1 · Eingang der Zuleitung: Klemme offen für N, PE"));
    // Neu klemmen behält die Außenleiter und ergänzt N und PE.
    let neu = setze(&tns, &m, &[klemme(1, Ende::Eingang)]);
    let k = neu.verteiler[&1].netz.klemmen(Ende::Eingang).unwrap();
    assert_eq!(
        k.nummern,
        [(L1, 10), (L2, 11), (L3, 12), (N, 19), (Pe, 20)].into()
    );
}

#[test]
fn wechsel_der_einspeisung_fuehrt_den_abgang_nach() {
    let (_, _, m, e) = netzfall();
    let dritter = Vorgang::VerteilerSetzen {
        verteiler: 3,
        name: "Technikraum".into(),
        netzpunkt: None,
        einspeisung: Some(1),
    };
    let e = setze(&e, &m, &[dritter]);
    let (neu, text) = einspeisung(2, Some(3)).anwenden(&e, &m).unwrap();
    assert!(text.contains("XD1:1 bis 5 statt XD1:14 bis 18"), "{text}");
    let n = &neu.verteiler[&2].netz;
    assert_eq!(n.klemmen(Ende::Abgang).unwrap().text(), "XD1:1 bis 5");
    assert_eq!(n.eingang, e.verteiler[&2].netz.eingang);
    // Am Netzanschluss entfällt der Abgang, die übrigen Angaben bleiben.
    let (neu, text) = einspeisung(2, None).anwenden(&e, &m).unwrap();
    assert!(text.contains("entfällt"), "{text}");
    let n = &neu.verteiler[&2].netz;
    assert_eq!((&n.abgang, n.zuleitung.is_empty()), (&None, false));
    // Umbenennen ändert an der Einspeisung nichts.
    let umbenannt = Vorgang::VerteilerSetzen {
        verteiler: 2,
        name: "Nebengebäude".into(),
        netzpunkt: None,
        einspeisung: Some(1),
    };
    let (neu, text) = umbenannt.anwenden(&e, &m).unwrap();
    assert_eq!(text, "Verteiler Nebengebäude");
    assert_eq!(neu.verteiler[&2].netz, e.verteiler[&2].netz);
}

#[test]
fn unzulaessige_angaben_zur_einspeisung() {
    let (_, _, m, e) = fall();
    let ohne_quelle = Vorgang::NetzformSetzen {
        verteiler: 1,
        netzform: Some(Netzangabe {
            form: Netzform::TnS,
            quelle: " ".into(),
            stand: "1".into(),
        }),
    };
    let leer = Some(Anschluss::Klemmen(Klemmen {
        leiste: 1,
        nummern: BTreeMap::new(),
    }));
    let pen = Vorgang::KlemmenSetzen {
        kreis: 1,
        leiste: 1,
        nummern: [(L1, 1), (Pen, 2)].into(),
    };
    for (v, grund) in [
        (ohne_quelle, "Quelle"),
        (netzform(9, Netzform::TnS), "gibt es nicht"),
        (klemme(1, Ende::Eingang), "Zuerst die Netzform"),
        (klemme(1, Ende::Abgang), "Netzanschluss"),
        (
            anschliessen(1, Ende::Abgang, Some(Anschluss::Geraet)),
            "Netzanschluss",
        ),
        (anschliessen(1, Ende::Eingang, leer), "Mindestens eine"),
        (zuleitung(1, "Leitung", 0.), "Zuleitung"),
        (pen, "nur in Zuleitungen"),
    ] {
        let f = v.anwenden(&e, &m).unwrap_err();
        assert!(f.contains(grund), "{grund}: {f}");
    }
}

#[test]
fn einspeisung_speichern_und_planstand() {
    let (d, mut b, m, e) = netzfall();
    let fest = setze(&e, &m, &[festhalten()]);
    b.elektro = fest.clone();
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, fest);
    assert_eq!(stromlauf_hinweis(&d2, &b2), None);
    // Jede Angabe zur Einspeisung macht den festgehaltenen Plan veraltet.
    for v in [
        netzform(1, Netzform::Tt),
        Vorgang::ZaehlerSetzen {
            verteiler: 1,
            angabe: None,
        },
        ableiter(1, Some(Schaltung::VierNull)),
        zuleitung(2, "Leitung B 5x", 10.),
        anschliessen(2, Ende::Eingang, Some(Anschluss::Geraet)),
    ] {
        let e = setze(&fest, &m, std::slice::from_ref(&v));
        let stand = plan_von(&e, &m).aktualitaet(&e, &m);
        assert!(matches!(stand, Aktualitaet::Veraltet(_)), "{v:?}");
    }
}

/// Prüfprotokoll und Prüfliste melden nur einen überholten Stand.
#[test]
fn pruefprotokoll_meldet_den_veralteten_plan() {
    let (d, mut b, m, e) = netzfall();
    let protokoll = |b: &Book| prueflauf::protokoll(&d, b, &b.meta);
    let grund = prueflauf::report(&prueflauf::issues(&d, &b, &b.meta), &b.meta);
    assert_eq!(protokoll(&b), grund, "Ohne festgehaltenen Stand");
    b.elektro = setze(&e, &m, &[festhalten()]);
    assert_eq!(protokoll(&b), grund, "Aktuell");
    b.elektro = setze(&b.elektro, &m, &[zuleitung(2, "Leitung C 5x", 10.)]);
    let text = protokoll(&b);
    assert!(text.starts_with(&grund));
    assert!(
        text.contains("Elektroplanung\r\nStromlaufplan veraltet"),
        "{text}"
    );
}

#[test]
fn pruefliste_fuehrt_zum_stromlaufplan() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = projekt(&c);
    let auftrag = |p: &mut Plan, text: &str| {
        (FACHAUFTRAG.ausfuehren)(p, text).unwrap();
    };
    auftrag(&mut p, r#"{"vorgang":"plan_festhalten"}"#);
    p.out.open = true;
    p.out.tab = 4;
    assert!(ort(&c, &mut p, size, "Stromlaufplan öffnen").is_none());
    auftrag(
        &mut p,
        r#"{"vorgang":"verteiler_wechseln","kreis":2,"verteiler":2}"#,
    );
    klick(&c, &mut p, size, "Stromlaufplan öffnen");
    assert!(!p.out.open && p.elektro.open);
    assert!(ort(&c, &mut p, size, "Schema").is_some());
}

/// Dieselbe Angabe von Hand und über den Agenten.
#[test]
fn netzform_und_klemmen_ueber_echte_klicks() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = projekt(&c);
    p.open_elektro();
    klick(&c, &mut p, size, "Stromlaufplan");
    // Der Verteiler wird über die Auswahl neben der Zeichnung gewählt.
    klick(&c, &mut p, size, "+V1 · Unterverteilung");
    klick(&c, &mut p, size, "+V1 · Unterverteilung");
    rollklick(&c, &mut p, size, "Netzform · offen");
    rollklick(&c, &mut p, size, "TN-C-S");
    let quelle = "Quelle, z. B. Datenblatt und Position";
    tippe(&c, &mut p, size, quelle, "Netzauskunft");
    tippe(&c, &mut p, size, "Stand oder Ausgabe", "Probe 1");
    rollklick(&c, &mut p, size, "Ansetzen");
    let form = |p: &Plan| p.elektro.entwurf.netzform(1).map(|n| n.0);
    assert_eq!(form(&p), Some(Netzform::TnCS));
    rollklick(&c, &mut p, size, "Eingang in diesem Verteiler · offen");
    rollklick(&c, &mut p, size, "Nächste freie Klemmen");
    klick(&c, &mut p, size, "Übernehmen");
    // Die Leuchten bekommen je Projekt neue Kennungen.
    let planung = |p: &Plan| {
        let e = &p.book.elektro;
        (e.verteiler.clone(), e.kreise.clone())
    };
    let von_hand = planung(&p);
    let k = von_hand.0[&1].netz.klemmen(Ende::Eingang).unwrap();
    assert_eq!(k.text(), "XD1:10 bis 13");

    let mut p = projekt(&c);
    for a in [
        json!({"vorgang": "netzform_setzen", "verteiler": 1, "netzform":
            {"form": "tn_c_s", "quelle": "Netzauskunft", "stand": "Probe 1"}}),
        json!({"vorgang": "zuleitung_klemmen", "verteiler": 1, "ende": "eingang", "leiste": 1}),
    ] {
        (EINSPEISUNGSAUFTRAG.ausfuehren)(&mut p, &a.to_string()).unwrap();
    }
    assert_eq!(planung(&p), von_hand);
}

#[test]
fn agent_bedient_die_einspeisung() {
    let mut p = Box::new(projekt(&egui::Context::default()));
    let quelle = |q: &str| json!({"text": "Gerät E", "quelle": q, "stand": "1"});
    let form = |q: &str| {
        json!({"vorgang": "netzform_setzen", "verteiler": 1,
        "netzform": {"form": "tn_s", "quelle": q, "stand": "1"}})
    };
    let zaehler =
        |q: &str| json!({"vorgang": "zaehler_setzen", "verteiler": 1, "angabe": quelle(q)});
    let schutz = |q: &str| {
        json!({"vorgang": "ueberspannungsschutz_setzen", "verteiler": 1,
        "schutz": {"geraet": {"angabe": quelle(q), "schaltung": "vier_null"}}})
    };
    let leitung = |q: &str| {
        json!({"vorgang": "zuleitung_setzen", "verteiler": 2, "leitung":
        {"typ": quelle(q), "querschnitt": {"wert": 6.0, "quelle": q, "stand": "1"}}})
    };
    let quelle_fehlt = "Quelle und Stand";
    for (gut, luecke, grund) in [
        (form("Auftrag"), form(""), quelle_fehlt),
        (zaehler("Auftrag"), zaehler(""), quelle_fehlt),
        (schutz("Auftrag"), schutz(""), quelle_fehlt),
        (leitung("Auftrag"), leitung(""), quelle_fehlt),
        (
            json!({"vorgang": "zuleitung_anschliessen", "verteiler": 2, "ende": "abgang",
                "anschluss": "geraet"}),
            json!({"vorgang": "zuleitung_anschliessen", "verteiler": 2, "anschluss": "geraet"}),
            "`ende`",
        ),
    ] {
        let v = operation(
            &mut p,
            &EINSPEISUNGSAUFTRAG,
            &gut,
            Some((luecke, grund)),
            |p| p.book.elektro.clone(),
        );
        assert!(!v.aenderungen.is_empty(), "{gut}");
    }
    (EINSPEISUNGSAUFTRAG.ausfuehren)(&mut p, &form("Auftrag").to_string()).unwrap();
    let v = operation(
        &mut p,
        &EINSPEISUNGSAUFTRAG,
        &json!({"vorgang": "zuleitung_klemmen", "verteiler": 2, "ende": "abgang", "leiste": 1}),
        Some((
            json!({"vorgang": "zuleitung_klemmen", "verteiler": 2, "ende": "abgang"}),
            "`leiste`",
        )),
        |p| p.book.elektro.clone(),
    );
    assert_eq!(v.betroffen, ["+V2 Nebenverteiler", "+V1 Unterverteilung"]);
    // Beide Aufträge bleiben getrennt und in den Grenzen der Einzelfreigabe.
    let festhalten = r#"{"vorgang":"plan_festhalten"}"#;
    assert!((EINSPEISUNGSAUFTRAG.vorschau)(&p, festhalten).is_err());
    let fremd = form("Auftrag").to_string();
    assert!((super::FACHAUFTRAG.vorschau)(&p, &fremd).is_err());
    for f in [&super::FACHAUFTRAG, &EINSPEISUNGSAUFTRAG] {
        let a = crate::agent::fachauftraege::Anfrage::neu(&p, f, "Prüfauftrag").unwrap();
        a.paket().unwrap();
    }
    let a = (EINSPEISUNGSAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(a.contains("tn_s") && !a.contains("Auftrag"), "{a}");
}

/// Je Netzform ein Blatt zum Ansehen.
#[test]
#[ignore = "Schreibt je Netzform ein PDF in den Ordner ELT09_NETZ"]
fn netzformen_zur_sichtpruefung() {
    let ordner = std::path::PathBuf::from(std::env::var("ELT09_NETZ").expect("Ordner"));
    let (d, mut b, m, e) = netzfall();
    let offen = [
        anschliessen(1, Ende::Eingang, None),
        ableiter(1, None),
        Vorgang::NetzformSetzen {
            verteiler: 1,
            netzform: None,
        },
    ];
    let e = setze(&e, &m, &offen);
    for (form, schaltung) in [
        (Netzform::TnC, Schaltung::DreiNull),
        (Netzform::TnCS, Schaltung::DreiEins),
        (Netzform::TnS, Schaltung::VierNull),
        (Netzform::Tt, Schaltung::DreiEins),
        (Netzform::It, Schaltung::VierNull),
    ] {
        let liste = [
            netzform(1, form),
            ableiter(1, Some(schaltung)),
            klemme(1, Ende::Eingang),
        ];
        b.elektro = setze(&e, &m, &liste);
        let pdf = stromlauf_dateien(&d, &b).unwrap().remove(0).1;
        std::fs::write(ordner.join(format!("{}.pdf", form.titel())), pdf).unwrap();
    }
}

/// Fensterinhalt als PNG, ohne Grafikkarte. Symbole aus eigenen Texturen
/// bleiben weg.
fn foto(c: &egui::Context, p: &mut Plan, size: egui::Vec2, datei: &std::path::Path) {
    let mut out = None;
    for _ in 0..30 {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            focused: true,
            ..Default::default()
        };
        out = Some(c.run(raw, |c| p.ui(c)));
    }
    let out = out.unwrap();
    let atlas = c.fonts(|f| f.image());
    let [tw, th] = atlas.size;
    let textur: Vec<_> = atlas.srgba_pixels(None).collect();
    let (w, h) = (size.x as usize, size.y as usize);
    let mut px = vec![[255f32; 3]; w * h];
    for teil in c.tessellate(out.shapes, 1.) {
        let egui::epaint::Primitive::Mesh(m) = teil.primitive else {
            continue;
        };
        if m.texture_id != egui::TextureId::default() {
            continue;
        }
        for d in m.indices.chunks_exact(3) {
            let v = [0, 1, 2].map(|i| m.vertices[d[i] as usize]);
            let kante = |a: egui::Pos2, b: egui::Pos2, q: egui::Pos2| {
                (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)
            };
            let flaeche = kante(v[0].pos, v[1].pos, v[2].pos);
            if flaeche == 0. {
                continue;
            }
            let r = egui::Rect::from_points(&v.map(|v| v.pos)).intersect(teil.clip_rect);
            for y in r.top().max(0.) as usize..(r.bottom().max(0.).ceil() as usize).min(h) {
                for x in r.left().max(0.) as usize..(r.right().max(0.).ceil() as usize).min(w) {
                    let q = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let g = [(1, 2), (2, 0), (0, 1)]
                        .map(|(a, b)| kante(v[a].pos, v[b].pos, q) / flaeche);
                    if !teil.clip_rect.contains(q) || g.iter().any(|g| *g < 0.) {
                        continue;
                    }
                    let misch = |f: &dyn Fn(usize) -> f32| (0..3).map(|i| g[i] * f(i)).sum::<f32>();
                    let u = (misch(&|i| v[i].uv.x) * tw as f32) as usize;
                    let t = (misch(&|i| v[i].uv.y) * th as f32) as usize;
                    let t = textur[t.min(th - 1) * tw + u.min(tw - 1)].to_array();
                    let farbe =
                        |k: usize| misch(&|i| v[i].color.to_array()[k] as f32) * t[k] as f32 / 255.;
                    let deckt = farbe(3) / 255.;
                    for (k, ziel) in px[y * w + x].iter_mut().enumerate() {
                        *ziel = farbe(k) + *ziel * (1. - deckt);
                    }
                }
            }
        }
    }
    let bytes: Vec<u8> = px.iter().flatten().map(|v| v.min(255.) as u8).collect();
    let mut png = png::Encoder::new(std::fs::File::create(datei).unwrap(), w as u32, h as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().unwrap();
    png.write_image_data(&bytes).unwrap();
}

/// Jede Eingabe zur Einspeisung geöffnet, als Bild zum Ansehen.
#[test]
#[ignore = "Schreibt die Eingaben als PNG in den Ordner ELT09_EINGABEN"]
fn eingaben_zur_sichtpruefung() {
    let ordner = std::path::PathBuf::from(std::env::var("ELT09_EINGABEN").expect("Ordner"));
    for (breite, hoehe) in [(1440., 900.), (720., 640.)] {
        let c = egui::Context::default();
        let size = egui::vec2(breite, hoehe);
        let mut p = projekt(&c);
        p.open_elektro();
        klick(&c, &mut p, size, "Stromlaufplan");
        p.elektro.waehle(Auswahl::Verteiler(1));
        foto(&c, &mut p, size, &ordner.join(format!("{breite}-0.png")));
        for (i, titel) in [
            "Netzform · offen",
            "Zähler · offen",
            "Überspannungsschutz · offen",
            "Leitungstyp der Zuleitung · offen",
            "Eingang in diesem Verteiler · offen",
        ]
        .into_iter()
        .enumerate()
        {
            rollklick(&c, &mut p, size, titel);
            foto(
                &c,
                &mut p,
                size,
                &ordner.join(format!("{breite}-{}.png", i + 1)),
            );
            rollklick(&c, &mut p, size, titel);
        }
    }
}
