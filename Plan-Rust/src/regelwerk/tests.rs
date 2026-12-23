//! EUR-03 · Abnahme der Regelprofile. Nur erfundene Regeln.
//! Bericht: Plan-Rust/Test/EUR-03/Regelprofile.md
use super::*;
use crate::app::Plan;
use crate::detail::{decode, encode};
use crate::rechnung::{Akteur, Methode};
use eframe::egui::Context;

mod bedienung;
mod profil;
mod rechenstand;

/// Vollständig belegtes Prüfprofil. Erfunden, aber ohne Beispielmarke, damit
/// der Weg bis zur Freigabe prüfbar ist.
fn belegt(fassung: &str) -> RuleProfile {
    let mut p = beispiele::profile()
        .into_iter()
        .find(|p| p.kennung == "muster-vollstaendig")
        .unwrap();
    p.kennung = "probe".into();
    p.fassung = fassung.into();
    p.beispiel = false;
    geprueft(p)
}
fn geprueft(mut p: RuleProfile) -> RuleProfile {
    let inhalt = p.inhalt();
    p.pruefung = Some(Pruefvermerk {
        person: "Erika Muster".into(),
        datum: "2026-06-01".into(),
        faelle: "Prüffälle 1 bis 4".into(),
        inhalt,
    });
    p
}
fn aufnehmen(p: RuleProfile) -> Vorgang {
    Vorgang::Aufnehmen {
        profil: Box::new(p),
    }
}
fn waehlen(fassung: &str) -> Vorgang {
    Vorgang::Waehlen {
        kennung: "probe".into(),
        fassung: fassung.into(),
    }
}
fn einfrieren(datum: &str) -> Vorgang {
    Vorgang::Einfrieren {
        bezeichnung: "Einreichung".into(),
        datum: datum.into(),
        durch: Akteur::Person {
            name: "Erika Muster".into(),
        },
    }
}
fn freigeben(stand: u32, datum: &str) -> Vorgang {
    Vorgang::Freigeben {
        stand,
        person: "Max Beispiel".into(),
        rolle: "Fachplanung".into(),
        datum: datum.into(),
        vermerk: String::new(),
    }
}
fn tue(rw: &mut Regelwerk, v: Vorgang) -> String {
    let (neu, text) = v.anwenden(rw).unwrap();
    *rw = neu;
    text
}
/// Katalog mit einem Profil, Auswahl und Projektbezug, noch nicht eingefroren.
fn vorbereitet(p: RuleProfile) -> Regelwerk {
    let mut rw = Regelwerk::default();
    let wahl = Vorgang::Waehlen {
        kennung: p.kennung.clone(),
        fassung: p.fassung.clone(),
    };
    tue(&mut rw, aufnehmen(p));
    tue(&mut rw, wahl);
    tue(
        &mut rw,
        Vorgang::Bezug {
            bezug: beispiele::bezug(),
        },
    );
    rw
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.replace(crate::beispiel::haus(), "EUR-03");
    p
}

/// Abnahme 1: Der historische Stand bleibt bei einem Profilwechsel gleich,
/// auch nach Entfernen des alten Profils, Speichern und Laden.
#[test]
fn historischer_stand_bleibt_bei_profilwechsel_gleich() {
    let mut p = plan();
    p.book.regelwerk = vorbereitet(belegt("2026"));
    p.regelwerk_ausfuehren(&[einfrieren("2026-12-02"), freigeben(1, "2026-12-03")])
        .unwrap();
    let alt = p.book.regelwerk.stand(1).unwrap().clone();
    let bytes = serde_json::to_vec(&alt).unwrap();
    assert!(alt.freigegeben());

    let mut bezug = beispiele::bezug();
    bezug.stichtag = "2027-02-01".into();
    p.regelwerk_ausfuehren(&[
        aufnehmen(belegt("2027")),
        waehlen("2027"),
        Vorgang::Entfernen {
            kennung: "probe".into(),
            fassung: "2026".into(),
        },
        Vorgang::Bezug { bezug },
    ])
    .unwrap();
    assert!(p.book.regelwerk.abweichend());
    assert_eq!(p.book.regelwerk.stand(1), Some(&alt));

    p.regelwerk_ausfuehren(&[einfrieren("2027-02-02")]).unwrap();
    let rw = &p.book.regelwerk;
    assert_eq!(rw.staende.len(), 2);
    assert_eq!(serde_json::to_vec(rw.stand(1).unwrap()).unwrap(), bytes);
    assert_eq!(rw.stand(1).unwrap().profile[0].fassung, "2026");
    assert_eq!(rw.stand(2).unwrap().profile[0].fassung, "2027");
    assert_eq!(rw.stand(2).unwrap().vorgaenger, alt.kennung);
    // Der neue Stand erbt keine Freigabe. Die alte gilt für ihren Stand weiter.
    assert!(!rw.stand(2).unwrap().freigegeben());
    assert_eq!(rw.freigegeben().unwrap().nummer, 1);

    let (_, geladen) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(geladen.regelwerk, p.book.regelwerk);
    assert_eq!(
        serde_json::to_vec(geladen.regelwerk.stand(1).unwrap()).unwrap(),
        bytes
    );
}

/// Abnahme 2: Jede Lücke sperrt die Freigabe mit ihrem eigenen Grund. Der
/// gesperrte Stand lässt sich einfrieren, aber nicht freigeben.
#[test]
fn luecken_sperren_die_fachliche_freigabe() {
    type Luecke = fn(&mut RuleProfile);
    let faelle: [(Grund, Luecke); 12] = [
        (Grund::Quelle, |p| p.quelle = Quelle::default()),
        (Grund::Quelle, |p| p.quelle.fundstelle = "  ".into()),
        (Grund::Lizenz, |p| {
            p.lizenz.status = Lizenzstatus::Ungeklaert
        }),
        (Grund::Lizenz, |p| p.lizenz.status = Lizenzstatus::Untersagt),
        (Grund::Lizenz, |p| p.lizenz.nachweis.clear()),
        (Grund::Gebiet, |p| p.gebiet = Gebiet::default()),
        (Grund::Gebiet, |p| p.gebiet.land = "XB".into()),
        (Grund::Gueltigkeit, |p| p.gueltig_ab.clear()),
        (Grund::Pruefmethode, |p| p.pruefmethode = None),
        (Grund::Ausnahme, |p| {
            p.ausnahmen.push(Ausnahme {
                gegenstand: "Nordseite".into(),
                begruendung: "Bestand".into(),
                beleg: String::new(),
            })
        }),
        (Grund::Verantwortung, |p| p.verantwortlich.rolle.clear()),
        (Grund::Beispiel, |p| p.beispiel = true),
    ];
    for (i, (grund, luecke)) in faelle.into_iter().enumerate() {
        let mut p = belegt("2026");
        luecke(&mut p);
        gesperrt(geprueft(p), grund, &format!("Fall {i}"));
    }
    // Ohne Prüfung und mit einer Prüfung zu einem anderen Inhalt.
    let mut ohne = belegt("2026");
    ohne.pruefung = None;
    gesperrt(ohne, Grund::Pruefung, "ohne Prüfung");
    let mut geaendert = belegt("2026");
    geaendert.quelle.fundstelle = "Beispielakte, Abschnitt 2".into();
    gesperrt(geaendert, Grund::Pruefung, "nach der Prüfung geändert");
}
fn gesperrt(p: RuleProfile, grund: Grund, fall: &str) {
    let mut rw = vorbereitet(p);
    tue(&mut rw, einfrieren("2026-12-02"));
    let offen = rw.stand(1).unwrap().sperren();
    assert_eq!(offen.len(), 1, "{fall}: {offen:?}");
    assert_eq!(offen[0].grund, grund, "{fall}");
    assert!(!offen[0].abhilfe.is_empty());
    let f = freigeben(1, "2026-12-03").anwenden(&rw).unwrap_err();
    assert!(f.contains(&offen[0].text), "{fall}: {f}");
    assert!(rw.freigegeben().is_none(), "{fall}");
    // Selbst eine von Hand eingetragene Freigabe hebt die Sperre nicht auf.
    rw.staende[0].freigabe = Some(Fachfreigabe {
        person: "Max Beispiel".into(),
        rolle: "Fachplanung".into(),
        datum: "2026-12-03".into(),
        vermerk: String::new(),
        widerruf: None,
    });
    assert!(rw.freigegeben().is_none(), "{fall}");
}

#[test]
fn belegtes_profil_wird_nur_durch_ausdrueckliche_freigabe_wirksam() {
    let mut rw = vorbereitet(belegt("2026"));
    assert!(freigeben(1, "2026-12-03").anwenden(&rw).is_err());
    tue(&mut rw, einfrieren("2026-12-02"));
    assert!(rw.stand(1).unwrap().sperren().is_empty());
    assert!(!rw.stand(1).unwrap().freigegeben());
    // Datum vor dem Einfrieren und fehlende Rolle.
    assert!(freigeben(1, "2026-12-01").anwenden(&rw).is_err());
    let mut ohne_rolle = freigeben(1, "2026-12-02");
    if let Vorgang::Freigeben { rolle, .. } = &mut ohne_rolle {
        rolle.clear();
    }
    assert!(ohne_rolle.anwenden(&rw).is_err());
    let kennung = rw.stand(1).unwrap().kennung.clone();
    tue(&mut rw, freigeben(1, "2026-12-02"));
    assert!(rw.stand(1).unwrap().freigegeben());
    assert_eq!(rw.stand(1).unwrap().kennung, kennung);
    assert!(freigeben(1, "2026-12-04").anwenden(&rw).is_err());

    let widerruf = |datum: &str| Vorgang::Widerrufen {
        stand: 1,
        person: "Max Beispiel".into(),
        datum: datum.into(),
        grund: "Fall 3 neu bewertet".into(),
    };
    assert!(widerruf("2026-12-01").anwenden(&rw).is_err());
    tue(&mut rw, widerruf("2026-12-05"));
    assert!(!rw.stand(1).unwrap().freigegeben());
    assert!(rw.stand(1).unwrap().freigabe.is_some());
    assert!(widerruf("2026-12-06").anwenden(&rw).is_err());
    assert!(freigeben(1, "2026-12-06").anwenden(&rw).is_err());
}

#[test]
fn eingefrorene_fassung_ist_unveraenderlich() {
    let mut rw = vorbereitet(belegt("2026"));
    // Vor dem Einfrieren darf die Fassung noch berichtigt werden.
    let mut p = belegt("2026");
    p.titel = "Berichtigter Titel".into();
    let p = geprueft(p);
    tue(&mut rw, aufnehmen(p.clone()));
    tue(&mut rw, einfrieren("2026-12-02"));
    assert!(einfrieren("2026-12-03").anwenden(&rw).is_err());
    let mut anders = p.clone();
    anders.titel = "Anderer Titel".into();
    let f = aufnehmen(geprueft(anders.clone()))
        .anwenden(&rw)
        .unwrap_err();
    assert!(f.contains("neue Fassung"), "{f}");
    // Auch ein Umweg über das Entfernen öffnet die Fassung nicht wieder.
    tue(
        &mut rw,
        Vorgang::Entfernen {
            kennung: "probe".into(),
            fassung: "2026".into(),
        },
    );
    assert!(rw.auswahl.is_empty());
    assert!(aufnehmen(geprueft(anders)).anwenden(&rw).is_err());
    tue(&mut rw, aufnehmen(p));
}

#[test]
fn spaetere_pruefung_aendert_den_alten_stand_nicht() {
    let mut p = belegt("2026");
    p.pruefung = None;
    let mut rw = vorbereitet(p.clone());
    tue(&mut rw, einfrieren("2026-12-02"));
    tue(
        &mut rw,
        Vorgang::Pruefen {
            kennung: "probe".into(),
            fassung: "2026".into(),
            person: "Erika Muster".into(),
            datum: "2026-12-04".into(),
            faelle: "Prüffälle 1 bis 4".into(),
        },
    );
    assert!(rw
        .profil("probe", "2026")
        .unwrap()
        .sperren(&rw.bezug)
        .is_empty());
    assert_eq!(rw.stand(1).unwrap().sperren()[0].grund, Grund::Pruefung);
    // Dasselbe Profil ohne Vermerk erneut geöffnet: Der Vermerk bleibt.
    assert!(aufnehmen(p).anwenden(&rw).is_err());
    // Einfrieren vor dem Prüfdatum wäre widersprüchlich.
    assert!(einfrieren("2026-12-03").anwenden(&rw).is_err());
    let text = tue(&mut rw, einfrieren("2026-12-04"));
    assert!(text.contains("Prüfvermerk geändert"), "{text}");
    // Der überholte Stand lässt sich nicht nachträglich freigeben.
    assert!(freigeben(1, "2026-12-05").anwenden(&rw).is_err());
    tue(&mut rw, freigeben(2, "2026-12-05"));
}

#[test]
fn agent_bereitet_vor_und_gibt_nicht_frei() {
    let mut p = plan();
    p.book.regelwerk = vorbereitet(belegt("2026"));
    let json = r#"{"vorgang":"einfrieren","datum":"2026-12-02","durch":{"person":{"name":"Erika Muster"}}}"#;
    let vorher = p.book.regelwerk.clone();
    p.regelwerk_vorschau_json("Plan", json).unwrap();
    assert_eq!(p.book.regelwerk, vorher);
    p.regelwerk_json("Plan", json).unwrap();
    // Ein untergeschobener Personenname wird durch den Agenten ersetzt.
    assert_eq!(
        p.book.regelwerk.stand(1).unwrap().durch,
        Akteur::Agent {
            name: "Plan".into()
        }
    );
    let stand = p.book.regelwerk.clone();
    for v in [
        freigeben(1, "2026-12-03"),
        aufnehmen(belegt("2027")),
        Vorgang::Pruefen {
            kennung: "probe".into(),
            fassung: "2026".into(),
            person: "Erika Muster".into(),
            datum: "2026-12-03".into(),
            faelle: "Prüffälle".into(),
        },
    ] {
        let text = serde_json::to_string(&v).unwrap();
        assert!(p.regelwerk_json("Plan", &text).is_err(), "{text}");
    }
    assert_eq!(p.book.regelwerk, stand);
}

#[test]
fn ein_schritt_im_verlauf_mit_ruecknahme() {
    let mut p = plan();
    let schritte = p.back.len();
    let mut liste: Vec<Vorgang> = beispiele::profile().into_iter().map(aufnehmen).collect();
    p.regelwerk_ausfuehren(&liste).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let voll = p.book.regelwerk.clone();
    p.history(false);
    assert!(p.book.regelwerk.is_empty());
    p.history(true);
    assert_eq!(p.book.regelwerk, voll);
    // Scheitert der letzte Vorgang, bleibt auch der erste aus.
    liste = vec![
        Vorgang::Bezug {
            bezug: beispiele::bezug(),
        },
        waehlen("fehlt"),
    ];
    assert!(p.regelwerk_ausfuehren(&liste).is_err());
    assert_eq!(p.book.regelwerk, voll);
}

#[test]
fn alte_projekte_ohne_regelwerk_und_manipulierte_staende() {
    let mut p = plan();
    let alt = encode(&p.doc, &p.book);
    let json: serde_json::Value = serde_json::from_str(&alt).unwrap();
    assert!(json["cad_ng"].is_object());
    assert!(json["cad_ng"].get("regelwerk").is_none());
    assert!(decode(alt.as_bytes()).unwrap().1.regelwerk.is_empty());

    p.book.regelwerk = vorbereitet(belegt("2026"));
    p.regelwerk_ausfuehren(&[einfrieren("2026-12-02")]).unwrap();
    let neu = encode(&p.doc, &p.book);
    decode(neu.as_bytes()).unwrap();
    let falsch = neu.replace("Vollständig belegtes Muster", "Untergeschobenes Muster");
    assert_ne!(neu, falsch);
    let f = decode(falsch.as_bytes()).unwrap_err();
    assert!(f.contains("Prüfsumme"), "{f}");

    let mut rw = p.book.regelwerk.clone();
    rw.staende.remove(0);
    rw.pruefe().unwrap();
    let mut rw = p.book.regelwerk.clone();
    rw.staende.push(rw.staende[0].clone());
    assert!(rw.pruefe().is_err());
}
