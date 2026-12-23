//! Dieselbe Rechnung aus dem Leitungsnetz des Projekts, mit Fachoperation,
//! Vorschau, Rücknahme, Speichern und Sanitärobjekten der Möblierung.
//! Hier haben die Punkte 1 bis 6 dieselbe Bedeutung wie im Prüfnetz.
use super::*;
use crate::app::Plan;
use crate::kern::Pt;
use crate::netze::trinkwasser::{pruefnetz, straenge};
use eframe::egui::Context;

fn plan() -> Box<Plan> {
    plan_in(&Context::default())
}
/// Beispielhaus mit Prüfnetz, gezeichnet in `c`.
pub(super) fn plan_in(c: &Context) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.load_project(
        crate::beispiel::haus(),
        Book::default(),
        "SAN-01 Trinkwasser",
    );
    let mut b = p.book.clone();
    b.network = pruefnetz(&b);
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p
}
/// Alle Kennwerte des Prüfnetzes als Vorgänge.
pub(super) fn eingaben() -> Vec<Vorgang> {
    let mut v = vec![
        Vorgang::Versorgung {
            strang: 1,
            druck: angabe(400_000.),
            dichte: angabe(1000.),
        },
        Vorgang::Rohr {
            kennung: "P16".into(),
            rohr: rohr(),
        },
    ];
    for (id, a) in &kennwerte(&netz(0., 4.)).straenge[&1].strecken {
        v.push(Vorgang::Strecke {
            strang: 1,
            strecke: *id,
            angabe: a.clone(),
        });
    }
    for id in [NAH, FERN, OBEN] {
        v.push(Vorgang::DurchflussBelegen {
            strang: 1,
            entnahme: id,
            quelle: quelle(),
        });
        v.push(Vorgang::Mindestdruck {
            strang: 1,
            entnahme: id,
            druck: angabe(100_000.),
        });
    }
    v
}
fn auswertung(p: &Plan) -> Auswertung {
    let mut a = auswerten(&p.doc, &p.book);
    assert_eq!(a.len(), 1);
    a.remove(0)
}

#[test]
fn netz_aus_dem_modell_rechnet_wie_der_prueffall() {
    let mut p = plan();
    let vorher = p.book.clone();
    // Vorschau zeigt die Folge und ändert nichts.
    let v = p.trinkwasser_vorschau(&eingaben()).unwrap();
    assert!(v.text.contains("bisher: kein Vergleich"), "{}", v.text);
    assert!(
        v.text
            .contains("neu: Entnahmestelle 6 mit 204,6 kPa Reserve"),
        "{}",
        v.text
    );
    assert_eq!(p.book, vorher);

    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    assert_eq!(p.book.trinkwasser, v.book.trinkwasser);
    let a = auswertung(&p);
    assert_eq!(a.offen, Vec::<String>::new());
    let z = a.unguenstigste().unwrap();
    assert_eq!((z.punkt, z.weg.as_slice()), (OBEN, &[7, 9, 11][..]));
    gleich(z.reserve, 204_557.682_527_942_35);

    // Speichern und Laden, danach alles in einem Schritt zurück und wieder vor.
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, geladen) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(geladen.trinkwasser, p.book.trinkwasser);
    let nachher = p.book.trinkwasser.clone();
    p.history(false);
    assert!(p.book.trinkwasser.is_empty());
    assert_eq!(p.book.network, vorher.network);
    p.history(true);
    assert_eq!(p.book.trinkwasser, nachher);
}

#[test]
fn projekt_ohne_trinkwasserangaben_bleibt_lesbar_und_ohne_bericht() {
    let p = plan();
    let text = crate::detail::encode(&p.doc, &p.book);
    assert!(!text.contains("\"trinkwasser\""));
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert!(b.trinkwasser.is_empty());
    assert!(dateien(&d, &b).is_empty());
}

#[test]
fn agent_nutzt_denselben_vorgang_und_ein_fehler_verwirft_alles() {
    let mut p = plan();
    for v in eingaben() {
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(Vorgang::aus_json(&json).unwrap(), v);
        p.trinkwasser_json(&json).unwrap();
    }
    assert_eq!(p.book.trinkwasser.revision as usize, eingaben().len());
    assert_eq!(auswertung(&p).unguenstigste().unwrap().punkt, OBEN);

    let stand = p.book.clone();
    let gut = Vorgang::Mindestdruck {
        strang: 1,
        entnahme: NAH,
        druck: angabe(50_000.),
    };
    let falsch = [
        // Punkt 2 ist ein Abzweig.
        Vorgang::Mindestdruck {
            strang: 1,
            entnahme: 2,
            druck: angabe(50_000.),
        },
        Vorgang::Strecke {
            strang: 1,
            strecke: 99,
            angabe: Default::default(),
        },
        Vorgang::RohrEntfernen {
            kennung: "P16".into(),
        },
        Vorgang::DurchflussBelegen {
            strang: 1,
            entnahme: NAH,
            quelle: Quelle::default(),
        },
        Vorgang::Aufraeumen { strang: 1 },
        Vorgang::Aufraeumen { strang: 2 },
    ];
    for v in falsch {
        assert!(
            p.trinkwasser_ausfuehren(&[gut.clone(), v.clone()]).is_err(),
            "{v:?}"
        );
        assert_eq!(p.book, stand);
    }
    assert!(Vorgang::aus_json(r#"{"vorgang":"bemessen"}"#).is_err());
}

#[test]
fn aenderung_im_leitungsnetz_macht_den_beleg_ungueltig() {
    let mut p = plan();
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    p.book.network.probe_menge(FERN, Some(700.));
    assert!(auswertung(&p)
        .offen
        .iter()
        .any(|t| t.contains("Quelle gilt für 720 l/h")));
    p.book.network.probe_menge(FERN, None);
    let a = auswertung(&p);
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Entnahmestelle 5 · Durchfluss fehlt")));
    assert!(a.unguenstigste().is_none());
    // Ohne Durchfluss gibt es nichts zu belegen.
    let v = Vorgang::DurchflussBelegen {
        strang: 1,
        entnahme: FERN,
        quelle: quelle(),
    };
    assert!(v
        .anwenden(&p.doc, &p.book)
        .unwrap_err()
        .contains("Leitungsnetz"));

    // Entfernte Entnahmestelle: Angaben bleiben sichtbar, bis jemand aufräumt.
    p.book.network.probe_entfernen(FERN);
    let a = auswertung(&p);
    assert!(a
        .hinweise
        .iter()
        .any(|t| t.contains("entfernter Strecke 10")));
    assert!(a
        .hinweise
        .iter()
        .any(|t| t.contains("entfernter Entnahmestelle 5")));
    let (b, text) = Vorgang::Aufraeumen { strang: 1 }
        .anwenden(&p.doc, &p.book)
        .unwrap();
    assert!(text.starts_with("2 "));
    assert!(!b.trinkwasser.straenge[&1].entnahmen.contains_key(&FERN));
}

#[test]
fn sanitaerobjekt_wird_als_entnahmestelle_angeschlossen() {
    let mut p = plan();
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let moebel = crate::moebel::probe_waschtisch(&p.book, 0, Pt::new(14., 5.));
    let kennung = moebel.id.clone();
    p.book.volumes.furniture = vec![moebel];
    let netze = straenge(&p.doc, &p.book);
    let m = objekte::meldungen(&p.book, &netze);
    assert_eq!(m.len(), 1);
    assert!(m[0].contains("Waschtisch") && m[0].contains("ohne Entnahmestelle"));

    let v = Vorgang::ObjektAnschliessen {
        strang: 1,
        von: 2,
        objekt: kennung.clone(),
        hoehe: 0.6,
    };
    let (b, _) = v.anwenden(&p.doc, &p.book).unwrap();
    let netze = straenge(&p.doc, &b);
    let (id, neu) = netze[&1].entnahmen().last().unwrap();
    assert_eq!(neu.name, "Waschtisch");
    gleich(neu.hoehe, 0.6);
    let l = objekte::abgleichen(&b, &netze);
    assert_eq!(l[0].stellen, [(1, id)]);
    assert!(objekte::meldungen(&b, &netze).is_empty());
    // Durchfluss, Rohr und Mindestfließdruck fehlen noch. Nichts wird angenommen.
    let a = auswerten(&p.doc, &b).remove(0);
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains(&format!("Entnahmestelle {id} · Durchfluss fehlt"))));
    assert!(a.unguenstigste().is_none());
    // Kein zweiter Anschluss und kein Anschluss an einem unbekannten Punkt.
    assert!(v
        .anwenden(&p.doc, &b)
        .unwrap_err()
        .contains("bereits angeschlossen"));
    // Nach dem Verschieben oder Entfernen des Möbels stimmt der Bezug nicht mehr.
    let mut verschoben = crate::moebel::probe_waschtisch(&b, 0, Pt::new(2., 9.));
    verschoben.id = kennung;
    let mut weit = b.clone();
    weit.volumes.furniture = vec![verschoben];
    assert!(objekte::meldungen(&weit, &netze)[0].contains("liegt nicht mehr bei"));
    let mut leer = b;
    leer.volumes.furniture.clear();
    assert!(objekte::meldungen(&leer, &netze)[0].contains("entferntes Sanitärobjekt"));
}

#[test]
fn nahe_entnahmestelle_wird_vorgeschlagen_und_erst_auf_wunsch_zugeordnet() {
    let mut p = plan();
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let moebel = crate::moebel::probe_waschtisch(&p.book, 0, Pt::new(10., 2.4));
    let kennung = moebel.id.clone();
    p.book.volumes.furniture = vec![moebel];
    let netze = straenge(&p.doc, &p.book);
    let l = objekte::abgleichen(&p.book, &netze);
    assert!(l[0].stellen.is_empty());
    assert_eq!(l[0].vorschlag, Some((1, NAH)));
    let zuordnen = |objekt| Vorgang::ObjektZuordnen {
        strang: 1,
        entnahme: NAH,
        objekt,
    };
    let (b, _) = zuordnen(Some(kennung)).anwenden(&p.doc, &p.book).unwrap();
    assert_eq!(objekte::abgleichen(&b, &netze)[0].stellen, [(1, NAH)]);
    let (b, _) = zuordnen(None).anwenden(&p.doc, &b).unwrap();
    assert!(objekte::abgleichen(&b, &netze)[0].stellen.is_empty());
    assert!(zuordnen(Some("fehlt".into())).anwenden(&p.doc, &b).is_err());
}

#[test]
fn bericht_nennt_weg_quellen_offene_angaben_und_grenzen() {
    let mut p = plan();
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let lies = |b: &Book, name: &str| {
        let f = dateien(&p.doc, b);
        let (_, inhalt) = f.into_iter().find(|(n, _)| n == name).unwrap();
        String::from_utf8(inhalt).unwrap()
    };
    let t = lies(&p.book, "Trinkwasser.txt");
    for soll in [
        "Alle Eingaben belegt.",
        "Ungünstigste Entnahmestelle: 6",
        "Weg über Punkte 1 > 2 > 3 > 6 · 29,00 m",
        "Reserve 204,56 kPa",
        "Keine Bemessung, keine fachliche Freigabe",
    ] {
        assert!(t.contains(soll), "{soll}\n{t}");
    }
    let csv = lies(&p.book, "Trinkwasser.csv");
    assert!(csv.contains("entnahme/6/mindestdruck;100000;Pa"));
    assert!(csv.contains("Synthetischer Prüffall · 2026-12-23"));
    for z in csv.lines() {
        assert_eq!(z.split(';').count(), 9, "{z}");
    }
    let mut b = p.book.clone();
    b.network.probe_menge(NAH, None);
    let t = lies(&b, "Trinkwasser.txt");
    assert!(t.contains("Ergebnis ungeklärt. Offen:"));
    assert!(!t.contains("Ungünstigste Entnahmestelle:"));
}
