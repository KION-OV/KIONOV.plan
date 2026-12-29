//! REG-04 · Abnahme der Grundstücksentwässerung. Die Sollwerte stehen in
//! `Test/REG-04/Handrechnung.md` und wurden vor dem ersten Lauf festgelegt.
use super::super::speicher::{auswerten_mit, Anlage};
use super::super::verbund::{
    auswerten as verfolgen, beispiel, bericht, titel, ueberlaufstelle, Endziel, Ergebnis, Schluss, FACHAUFTRAG,
};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf as fachablauf, operation, Fall};
use crate::app::Plan;
use crate::aussenleitungen::beispiel::linie;
use crate::aussenleitungen::{Anschluss, Herkunft, Sparte, Vorgang as Leitungsvorgang, Zustand as Leitungszustand};
use crate::detail::{decode, encode};
use crate::gelaende::erdarbeit::hanghaus::formen::wasser::verbund::{oberflaeche, Endstelle};
use crate::kern::Doc;
use crate::trinkwasser::block::Stufe as Grad;
use eframe::egui::Context;
use serde_json::{json, Value};

const GENAU: f64 = 1e-6;

fn projekt(regen: [f64; 2], ziel: bool) -> Book {
    beispiel::projekt(&Doc::default(), regen, ziel).unwrap()
}
fn rechne(b: &Book) -> Ergebnis {
    verfolgen(&Doc::default(), b).unwrap()
}
fn tu(b: &mut Book, v: Vorgang) {
    *b = v.anwenden(b).unwrap().0;
}
#[track_caller]
fn strecke(x: &Ergebnis, key: &str, [m2, ls, m3]: [f64; 3]) {
    let s = x.wege.strecken.iter().find(|s| s.key == key).expect(key);
    let z = x.strecke(s);
    near(z.flaeche.unwrap(), m2, GENAU);
    near(z.abfluss.unwrap(), ls, GENAU);
    near(z.volumen.unwrap(), m3, GENAU);
}
#[track_caller]
fn meldet(x: &Ergebnis, grad: Grad, text: &str) {
    let da = x.meldungen.iter().any(|m| m.stufe == grad && m.text.contains(text));
    assert!(da, "„{text}“ fehlt: {:#?}", x.meldungen);
}
/// Leitung aus Fallrohr `id` zu einem freien Ende.
fn ableitung(b: &mut Book, id: &str) {
    let mut l = linie(Sparte::Regenwasser, Leitungszustand::Geplant, Herkunft::Plan, &[[-0.5, -0.5], [-8., -8.]]);
    l.punkte[0].an = Some(Anschluss::Haus(format!("fallrohr/{id}")));
    let v = Leitungsvorgang::LeitungSetzen { teil: None, angabe: l };
    b.aussenleitungen = v.anwenden(&Doc::default(), b).unwrap().leitungen;
}
fn ziel(stelle: &str, ziel: Endziel) -> Vorgang {
    Vorgang::NetzzielSetzen { stelle: stelle.into(), ziel, beleg: beleg() }
}

/// Handrechnung, Abschnitte 2 bis 4.
#[test]
fn senke_und_kontrollierter_ueberlauf_von_hand() {
    let o = oberflaeche(&projekt([200., 60.], true)).unwrap().unwrap();
    assert_eq!(o.senken.len(), 1);
    let s = &o.senken[0];
    for (ist, soll) in s.ort.into_iter().zip([4., 20., 99.4]) {
        near(ist, soll, GENAU);
    }
    near(s.spiegel.unwrap(), 99.9, GENAU);
    near(s.tiefe.unwrap(), 0.5, GENAU);
    near(s.flaeche, 40. / 7., GENAU);
    near(s.volumen, 20. / 21., GENAU);
    near(s.einzug, 84., GENAU);
    let m = s.menge.unwrap();
    near(m.zulauf, 1.8144, GENAU);
    near(m.bleibt, 0.952381, GENAU);
    near(m.ueber, 0.862019, GENAU);

    // Der Weg führt vom Tiefpunkt zur tiefsten Stelle am Rand und dort direkt
    // in die Rinne.
    let u = s.ueber.as_ref().unwrap();
    assert!(u.kontrolliert());
    assert_eq!(u.zuletzt, Endstelle::Anlage("OW-001".into()));
    assert_eq!(u.weg.len(), 2);
    near(u.weg[0].dist(pt(4., 20.)), 0., GENAU);
    near(u.weg[1].dist(pt(4., 22.)), 0., GENAU);

    let f = &o.anlagen[0];
    near(f.wirksam.unwrap(), 0.3, GENAU);
    let [m2, m3] = f.ueber.unwrap();
    near(m2, 25.2, GENAU);
    near(m3, 0.862019, GENAU);
}

/// Handrechnung, Abschnitte 4 und 5.
#[test]
fn jede_strecke_bis_zum_anschluss() {
    let b = projekt([200., 60.], true);
    let x = rechne(&b);
    strecke(&x, "AL-01-1", [25.5, 0.51, 0.883619]);
    strecke(&x, "AL-02-1", [4.5, 0.09, 0.324]);
    strecke(&x, "AL-03-1", [30., 0.6, 1.207619]);
    let [g] = &x.wege.gruppen[..] else { panic!("{:?}", x.wege.gruppen) };
    assert_eq!(g.titel(), "Anschluss Regenwasserkanal");
    near(x.ziel(g).volumen.unwrap(), 1.207619, GENAU);
    meldet(&x, Grad::Hinweis, "Der Überlauf endet in OW-001");
    assert!(!x.meldungen.iter().any(|m| m.stufe == Grad::Offen), "{:#?}", x.meldungen);

    // Jeder Schritt nennt Quelle, Einheit und Eingabestand.
    let stand = &x.stand;
    assert!(stand.modell.fachmodell.as_ref().unwrap().stand.contains("Eingaberevision"));
    let l = stand.ergebnisse["menge/anlage/OW-001"].gueltig().unwrap();
    for key in ["Regenspende", "Regendauer", "Volumen ohne Senken", "Überlauf der Senken"] {
        assert!(l.zwischenwerte.contains_key(key), "{key}");
    }
    assert_eq!(l.eingaben["regen/dauer"].einheit, "min");
    assert!(l.eingaben["regen/spende"].herkunft.objekt.contains("Synthetischer Prüfwert"));
    assert_eq!(titel(&x.wege, "fluss/AL-03-1").as_deref(), Some("AL-03, Strecke 1 · Menge"));
    let t = bericht(&Doc::default(), &b);
    for text in ["Senke 1", "AL-03, Strecke 1 · 30,00 m² · 0,60 l/s · 1,208 m³", "aus OW-001 Überlaufrinne, BK-01"] {
        assert!(t.contains(text), "„{text}“ fehlt in\n{t}");
    }
}

/// Handrechnung, Abschnitt 6: Die Senke läuft nicht über.
#[test]
fn kurzer_regen_bleibt_in_der_senke() {
    let x = rechne(&projekt([300., 10.], true));
    strecke(&x, "AL-01-1", [0.3, 0.009, 0.0054]);
    strecke(&x, "AL-02-1", [4.5, 0.135, 0.081]);
    strecke(&x, "AL-03-1", [4.8, 0.144, 0.0864]);
    let m = x.gelaende.as_ref().unwrap().senken[0].menge.unwrap();
    near(m.zulauf, 0.4536, GENAU);
    near(m.ueber, 0., 1e-12);
}

/// Handrechnung, Abschnitt 7: Mengen bleiben stehen und gelten als offen.
#[test]
fn grenzfall_ohne_anschluss_und_ohne_versickerung() {
    let x = rechne(&projekt([200., 60.], false));
    strecke(&x, "AL-03-1", [30., 0.6, 1.207619]);
    let [g] = &x.wege.gruppen[..] else { panic!("{:?}", x.wege.gruppen) };
    assert_eq!((g.ziel.as_ref(), g.quellen.len()), (None, 2));
    near(x.ziel(g).abfluss.unwrap(), 0.6, GENAU);
    meldet(&x, Grad::Offen, "AL-03 endet ohne Anschluss, Versickerung oder Rückhaltung. Ohne Ziel: 0,60 l/s und 1,21 m³.");
    meldet(&x, Grad::Offen, "Kein Anschluss, keine Versickerung und keine Rückhaltung");
    assert!(x.wege.quellen.iter().all(|q| q.schluss == Schluss::Ende("AL-03".into())));
}

/// Fehlende Angaben machen Summen ungeklärt und nie zu null.
#[test]
fn fehlende_angaben_bleiben_offen() {
    let mut b = projekt([200., 60.], true);
    tu(&mut b, Vorgang::NetzbeiwertEntfernen { stelle: "balkon/BK-01".into() });
    let x = rechne(&b);
    let s = |k: &str| x.strecke(x.wege.strecken.iter().find(|s| s.key == k).unwrap());
    assert_eq!(s("AL-03-1").abfluss, None);
    near(s("AL-01-1").abfluss.unwrap(), 0.51, GENAU);
    meldet(&x, Grad::Offen, "Abflussbeiwert fehlt");
    tu(&mut b, Vorgang::RegenEntfernen);
    let x = rechne(&b);
    assert!(x.wege.quellen.iter().all(|q| x.quelle(q).volumen.is_none()));
    meldet(&x, Grad::Offen, "Regenspende fehlt");
}

/// Zwei Abgänge an einem Schacht und Leitungen im Kreis.
#[test]
fn verzweigung_und_kreis_werden_benannt() {
    let d = Doc::default();
    let anhaengen = |b: &mut Book, ende: [f64; 2], schacht: bool| {
        let mut l = linie(Sparte::Regenwasser, Leitungszustand::Geplant, Herkunft::Plan, &[[12., 22.], [18., 18.], ende]);
        l.punkte[0].an = Some(Anschluss::Schacht(1));
        l.punkte[2].an = schacht.then_some(Anschluss::Schacht(1));
        let v = Leitungsvorgang::LeitungSetzen { teil: None, angabe: l };
        b.aussenleitungen = v.anwenden(&d, b).unwrap().leitungen;
    };
    let mut b = projekt([200., 60.], true);
    anhaengen(&mut b, [23., 12.], false);
    let x = rechne(&b);
    assert!(x.wege.quellen.iter().all(|q| q.schluss == Schluss::Zweig("AS-01".into())));
    meldet(&x, Grad::Offen, "AS-01 · Hier gehen mehrere Leitungen ab");
    // AL-03 stillgelegt, AL-04 führt zum Schacht zurück.
    let mut b = projekt([200., 60.], true);
    anhaengen(&mut b, [12., 22.], true);
    b.aussenleitungen.leitungen.get_mut(&3).unwrap().zustand = Leitungszustand::Stillgelegt;
    let x = rechne(&b);
    assert!(x.wege.quellen.iter().all(|q| q.schluss == Schluss::Kreis("AS-01".into())));
    meldet(&x, Grad::Offen, "laufen im Kreis");
    meldet(&x, Grad::Hinweis, "wird nicht gebraucht");
}

/// Handrechnung, Abschnitt 8: derselbe Abfluss wie in REG-01.
#[test]
fn fallrohr_am_leitungsnetz() {
    let mut b = l_haus();
    ableitung(&mut b, "rohr-sw");
    tu(&mut b, ziel("AL-01", Endziel::Versickerung {}));
    let x = rechne(&b);
    strecke(&x, "AL-01-1", [18.225, 0.54675, 0.164025]);
    let (a, _) = frisch(&b);
    assert_eq!(x.stand.wert("menge/fallrohr/rohr-sw.abfluss"), a.fallrohre[0].abfluss);

    // Die Zuordnung zur Versickerung fehlt noch. Ein Vorgang trägt sie nach.
    meldet(&x, Grad::Warnung, "Zuordnung angleichen");
    tu(&mut b, Vorgang::Netzzuordnung);
    assert_eq!(b.regenwasser.versickerung.bezug, BTreeSet::from(["rohr-sw".to_string()]));
    assert!(!rechne(&b).meldungen.iter().any(|m| m.text.contains("Zuordnung angleichen")));
    assert!(Vorgang::Netzzuordnung.anwenden(&b).unwrap_err().contains("passen schon"));
    // Neues Ziel, neue Zuordnung.
    tu(&mut b, ziel("AL-01", Endziel::Anschluss { name: "Kanal".into() }));
    tu(&mut b, Vorgang::Netzzuordnung);
    assert!(b.regenwasser.versickerung.bezug.is_empty());
}

/// Die Rückhaltung erhält Rinne und Balkon über die Leitung.
#[test]
fn leitung_fuehrt_flaechen_in_die_rueckhaltung() {
    let d = Doc::default();
    let mut b = projekt([200., 60.], true);
    let flaeche = |b: &Book| auswerten_mit(&d, b, Anlage::Rueckhaltung).unwrap().wert("rueck-flaeche.wirksam");
    tu(&mut b, ziel("AL-03", Endziel::Rueckhaltung {}));
    // Rinne 0,3 m² ohne Senkenüberlauf und Balkon 4,5 m².
    near(flaeche(&b).unwrap(), 4.8, GENAU);
    let x = rechne(&b);
    meldet(&x, Grad::Hinweis, "ohne das Wasser aus vollen Senken");
    meldet(&x, Grad::Offen, "Wohin der volle Speicher überläuft, ist offen");
    let ueber = ueberlaufstelle(Anlage::Rueckhaltung);
    assert!(ziel(&ueber, Endziel::Rueckhaltung {}).anwenden(&b).is_err());
    tu(&mut b, ziel(&ueber, Endziel::Anschluss { name: "Graben".into() }));
    assert!(!rechne(&b).meldungen.iter().any(|m| m.text.contains("überläuft, ist offen")));
    // Ohne Beiwert entsteht keine zu kleine Fläche.
    tu(&mut b, Vorgang::NetzbeiwertEntfernen { stelle: "balkon/BK-01".into() });
    assert_eq!(flaeche(&b), None);
}

/// BIM-38: Die Regenfläche eines Vordachs kommt an.
#[test]
fn vordach_mit_rinne_ist_eine_quelle() {
    let mut p = Plan::new(&Context::default());
    p.replace(crate::beispiel::haus(), "REG-04");
    crate::vorbau::tests::vordach_ansetzen(&mut p);
    let mut b = p.book.clone();
    let v = &mut b.vorbauten.vordaecher[0];
    let m2 = v.breite * v.ausladung;
    v.entwaesserung = Some(crate::vorbau::Entwaesserung {
        art: crate::vorbau::Traufart::Rinne,
        fallrohr: Some(crate::vorbau::Ende::Anfang),
    });
    let key = format!("vorbau/{}", v.id);
    b.regenwasser.regen = Some(regen(300.));
    tu(&mut b, Vorgang::NetzbeiwertSetzen { stelle: key.clone(), wert: 0.5, beleg: beleg() });
    tu(&mut b, ziel(&key, Endziel::Anschluss { name: "Kanal".into() }));
    let x = verfolgen(&p.doc, &b).unwrap();
    let q = x.wege.quellen.iter().find(|q| q.key == key).unwrap();
    assert!(q.ort.is_some());
    near(x.quelle(q).abfluss.unwrap(), m2 * 0.5 * 0.03, GENAU);
    let punkte = crate::netze::uebergabe::uebergaben(&p.doc, &b);
    assert!(punkte.iter().any(|u| u.kennung == key));
    // Mit Tropfkante zählt die Fläche zum Gelände.
    b.vorbauten.vordaecher[0].entwaesserung =
        Some(crate::vorbau::Entwaesserung { art: crate::vorbau::Traufart::Tropfkante, fallrohr: None });
    let x = verfolgen(&p.doc, &b).unwrap();
    assert!(!x.wege.quellen.iter().any(|q| q.key == key));
    meldet(&x, Grad::Hinweis, "tropft frei ab");
}

#[test]
fn projektdatei_alt_und_neu() {
    let d = Doc::default();
    let b = projekt([200., 60.], true);
    let (_, b2) = decode(encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.regenwasser, b.regenwasser);
    // Ohne die neuen Angaben bleibt die Datei wie bisher.
    let alt = l_haus();
    let text = serde_json::to_string(&alt.regenwasser).unwrap();
    assert!(!text.contains("verbund"));
    assert_eq!(serde_json::from_str::<Entwaesserung>(&text).unwrap(), alt.regenwasser);
}

#[test]
fn unpassende_angaben_werden_abgelehnt() {
    let b = projekt([200., 60.], true);
    let anschluss = |name: &str| Endziel::Anschluss { name: name.into() };
    let wert = |stelle: &str, wert: f64| Vorgang::NetzbeiwertSetzen { stelle: stelle.into(), wert, beleg: beleg() };
    let ohne_beleg = Vorgang::NetzzielSetzen {
        stelle: "AL-03".into(),
        ziel: anschluss("Kanal"),
        beleg: Beleg { quelle: String::new(), stand: "1".into() },
    };
    for (v, text) in [
        (ziel("AL-99", anschluss("Kanal")), "gibt es im Projekt nicht"),
        (ziel("AL-3", anschluss("Kanal")), "Die Stelle heißt „AL-03“"),
        (ziel("AL-03", anschluss(" ")), "Name des Anschlusses fehlt"),
        (ohne_beleg, "Quelle fehlt"),
        (wert("balkon/BK-01", 0.), "über 0 und höchstens 1"),
        (wert("AL-03", 0.5), "nur für Vorbauten und Balkone"),
        (Vorgang::NetzzielEntfernen { stelle: "AS-01".into() }, "kein Ziel eingetragen"),
    ] {
        let e = v.anwenden(&b).unwrap_err();
        assert!(e.contains(text), "„{e}“ statt „{text}“");
    }
}

fn plan(ziel: bool) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(Doc::default(), projekt([200., 60.], ziel), "REG-04");
    p.entry.open = false;
    p
}
fn stand(p: &Plan) -> Entwaesserung {
    p.book.regenwasser.clone()
}
fn json_beleg() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-29"})
}

#[test]
fn ki_agent_setzt_ein_ziel_und_nimmt_es_zurueck() {
    let auftrag = |stelle: &str| {
        json!({"vorgang": "netzziel_setzen", "stelle": stelle,
            "ziel": {"an": "anschluss", "name": "Kanal"}, "beleg": json_beleg()})
    };
    let fall = Fall { fach: &FACHAUFTRAG, gut: auftrag("AL-03"), unbekannt: auftrag("AL-99"), stand };
    let v = fachablauf(&mut plan(false), &fall);
    let volumen = v.aenderungen.iter().find(|z| z.titel == "Folge · Anschluss Kanal · Volumen");
    assert_eq!(volumen.unwrap().nachher.as_deref(), Some("1,21 m³"), "{v:?}");
}

#[test]
fn jede_operation_des_ki_agenten() {
    let mut p = plan(true);
    for (gut, luecke, fehlt) in [
        (
            json!({"vorgang": "netzziel_setzen", "stelle": "AL-03", "ziel": {"an": "versickerung"}, "beleg": json_beleg()}),
            json!({"vorgang": "netzziel_setzen", "stelle": "AL-03", "beleg": json_beleg()}),
            "Im Auftrag fehlt: Ziel.",
        ),
        (
            json!({"vorgang": "netzziel_entfernen", "stelle": "AL-03"}),
            json!({"vorgang": "netzziel_entfernen"}),
            "Im Auftrag fehlt: Stelle.",
        ),
        (
            json!({"vorgang": "netzbeiwert_setzen", "stelle": "balkon/BK-01", "wert": 0.9, "beleg": json_beleg()}),
            json!({"vorgang": "netzbeiwert_setzen", "stelle": "balkon/BK-01", "wert": 0.9}),
            "Im Auftrag fehlt: Quelle, Stand der Quelle.",
        ),
        (
            json!({"vorgang": "netzbeiwert_entfernen", "stelle": "balkon/BK-01"}),
            json!({"vorgang": "netzbeiwert_entfernen"}),
            "Im Auftrag fehlt: Stelle.",
        ),
    ] {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), stand);
    }
}

/// Die Fallrohre lassen sich auch über den Agenten zuordnen.
#[test]
fn ki_agent_ordnet_fallrohre_zu() {
    let mut b = l_haus();
    ableitung(&mut b, "rohr-sw");
    tu(&mut b, ziel("AL-01", Endziel::Versickerung {}));
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(Doc::default(), b, "REG-04");
    p.entry.open = false;
    operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "netzzuordnung"}), None, stand);
}
