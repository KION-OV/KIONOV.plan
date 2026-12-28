//! STR-17 · Der Weg der Tragwerksangaben mit künstlichen Antworten. Es läuft
//! kein Sprachmodell und kein Netz. Alle Daten sind synthetisch.
use super::{eingabe, FACHAUFTRAG, SAMMLUNG};
use crate::{
    agent::fachauftraege::{
        lauf::Lauf,
        probe::{self, antwort, letzte_karte, weiterzeichnen, Fall},
        pruefen, Anfrage, Antwort,
    },
    app::Plan,
    detail::Book,
    rahmen::agent::{Rolle, Zustand},
};
use eframe::egui::Context;
use serde_json::{json, Value};

const QUELLE: &str = "Synthetischer Tragwerksplan";

fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(crate::beispiel::haus(), Book::default(), "STR-17");
    p
}
/// Kennungen der ersten beiden Wände.
fn waende(p: &Plan) -> [String; 2] {
    let da = eingabe::teile(&p.doc, &p.book);
    let mut w = da.into_iter().filter(|t| t.wand.is_some()).map(|t| t.key);
    [w.next().unwrap(), w.next().unwrap()]
}
fn eines(teil: &str, angabe: &str, wert: Value, einheit: Option<&str>, belegt: bool) -> Value {
    json!({
        "bauteile": [teil],
        "angabe": angabe,
        "wert": wert,
        "einheit": einheit,
        "begruendung": "Die Wand ist 24 cm dick und läuft durch.",
        "quelle": belegt.then(|| json!({"titel": QUELLE, "stand": "Index A"})),
    })
}
fn auftrag(v: &[Value]) -> Value {
    json!({"vorgang": "vorschlagen", "vorschlaege": v})
}
fn einfuegen(p: &mut Plan, auftrag: &Value) {
    p.fach_waehlen(Some(&FACHAUFTRAG));
    p.prompt = antwort(&FACHAUFTRAG, auftrag);
    p.agent_senden(&Context::default());
}
fn abgewiesen(p: &Plan, auftrag: &Value) -> String {
    pruefen(p, &FACHAUFTRAG, &antwort(&FACHAUFTRAG, auftrag)).unwrap_err()
}

/// Belegte Tragfunktion und Annahmen gemeinsam: Vorschau, Modelländerung
/// während der Anfrage, Übernahme und Rücknahme.
#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut p = plan();
    let [a, b] = waende(&p);
    let v = probe::ablauf(
        &mut p,
        &Fall {
            fach: &FACHAUFTRAG,
            gut: auftrag(&[
                eines(&a, "tragfunktion", json!("tragend"), None, true),
                eines(&b, "material", json!("C25/30"), None, false),
            ]),
            unbekannt: auftrag(&[eines(
                "wand/gibt-es-nicht",
                "material",
                json!("C24"),
                None,
                false,
            )]),
            stand: |p| {
                (
                    p.book.tragangaben.clone(),
                    p.book.tragwerksstand.annahmen.clone(),
                )
            },
        },
    );
    assert_eq!((v.betroffen.len(), v.aenderungen.len()), (2, 2));
    let text = |n: usize| v.aenderungen[n].nachher.clone().unwrap();
    assert!(text(0).contains("tragend") && text(0).contains(QUELLE));
    assert!(text(1).contains("C25/30") && text(1).contains("Annahme ohne Quelle"));
    assert!(text(1).contains("24 cm dick"), "Begründung fehlt");
    assert!(v.unsicher.iter().any(|t| t.contains("Annahme: 1 von 2")));
    assert!(v.unsicher.iter().any(|t| t.contains("am Original prüfen")));
}

/// Belegtes geht ins Projekt, die Annahme bleibt als solche erkennbar.
#[test]
fn quelle_entscheidet_ueber_das_ziel() {
    let mut p = plan();
    let [a, b] = waende(&p);
    einfuegen(
        &mut p,
        &auftrag(&[
            eines(&a, "tragfunktion", json!("tragend"), None, true),
            eines(&b, "tragfunktion", json!("nicht tragend"), None, false),
        ]),
    );
    p.fach_uebernehmen().unwrap();
    let belegt = p.book.tragangaben.zu(&a).unwrap();
    assert!(belegt.tragend && belegt.quelle == QUELLE);
    assert!(
        p.book.tragangaben.zu(&b).is_none(),
        "Annahme ist kein Beleg"
    );
    let liste = &p.book.tragwerksstand.annahmen.liste;
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].bauteil, b);
    assert!(liste[0].quelle.is_none());
    assert_eq!(liste[0].herkunft(), "Annahme ohne Quelle");

    // Eine Annahme verdrängt keine belegte Angabe.
    let e = abgewiesen(
        &p,
        &auftrag(&[eines(
            &a,
            "tragfunktion",
            json!("nicht tragend"),
            None,
            false,
        )]),
    );
    assert!(e.contains("schon mit Quelle belegt"), "{e}");
    // Ein Beleg löst die frühere Annahme ab.
    einfuegen(
        &mut p,
        &auftrag(&[eines(&b, "tragfunktion", json!("tragend"), None, true)]),
    );
    p.fach_uebernehmen().unwrap();
    assert!(p.book.tragwerksstand.annahmen.liste.is_empty());
    assert!(p.book.tragangaben.zu(&b).unwrap().tragend);
    // Die Rücknahme bringt beides zurück.
    p.fach_zuruecknehmen().unwrap();
    assert_eq!(p.book.tragwerksstand.annahmen.liste.len(), 1);
    assert!(p.book.tragangaben.zu(&b).is_none());
    assert!(p.book.tragangaben.zu(&a).is_some());
}

#[test]
fn rechenwerte_nachweise_und_freigaben_werden_abgewiesen() {
    let p = plan();
    let [a, _] = waende(&p);
    let gut = eines(&a, "material", json!("C25/30"), None, false);
    for feld in [
        "ausnutzung",
        "nachweis",
        "freigabe",
        "freigegeben",
        "schnittgroessen",
        "m_ed",
        "ergebnis",
    ] {
        // Im Vorschlag, im Fachteil und in der ganzen Antwort.
        let mut v = gut.clone();
        v[feld] = json!(0.8);
        let e = abgewiesen(&p, &auftrag(&[v]));
        assert!(e.contains("keine Rechenwerte"), "{feld}: {e}");
        let mut t = auftrag(std::slice::from_ref(&gut));
        t[feld] = json!(true);
        assert!(abgewiesen(&p, &t).contains("keine Rechenwerte"), "{feld}");
        let mut ganz: Value =
            serde_json::from_str(&antwort(&FACHAUFTRAG, &auftrag(std::slice::from_ref(&gut))))
                .unwrap();
        ganz[feld] = json!(true);
        let e = pruefen(&p, &FACHAUFTRAG, &ganz.to_string()).unwrap_err();
        assert!(e.contains("keine Rechenwerte"), "{feld}: {e}");
        // Auch nicht als Angabe.
        let v = eines(&a, feld, json!("0,8"), None, false);
        assert!(abgewiesen(&p, &auftrag(&[v])).contains("keine Rechenwerte"));
    }
    // Und nicht als Behauptung im Text.
    let mut v = gut.clone();
    v["begruendung"] = json!("Der Nachweis ist erfüllt.");
    assert!(abgewiesen(&p, &auftrag(&[v])).contains("keine Rechenwerte"));
    for feld in ["anlass", "unsicherheiten"] {
        let text = "Die Ausnutzung beträgt 80 %.";
        let mut ganz: Value =
            serde_json::from_str(&antwort(&FACHAUFTRAG, &auftrag(std::slice::from_ref(&gut))))
                .unwrap();
        ganz[feld] = if feld == "anlass" {
            json!(text)
        } else {
            json!([text])
        };
        assert!(
            pruefen(&p, &FACHAUFTRAG, &ganz.to_string()).is_err(),
            "{feld}"
        );
    }
}

#[test]
fn einheit_bereich_und_bauteilart_werden_geprueft() {
    let p = plan();
    let da = eingabe::teile(&p.doc, &p.book);
    let [wand, _] = waende(&p);
    // Das Beispielhaus hat ein Blatt ohne Platten. Die Regel gilt je Bauteil.
    let platte = eingabe::Teil {
        key: "platte/probe".into(),
        titel: "Unterste Platte".into(),
        flaeche: true,
        stab: None,
        boden: true,
        wand: None,
        ..da[0].clone()
    };
    let decke = eingabe::Teil {
        key: "decke/probe".into(),
        titel: "Decke".into(),
        boden: false,
        ..platte.clone()
    };
    let mut alle = da.clone();
    alle.extend([platte, decke]);
    let lesen = |v: Value| eingabe::lesen(&alle, &auftrag(&[v]).to_string());
    let last = |w: Value, e: Option<&str>| lesen(eines("decke/probe", "auflast", w, e, false));

    assert!(last(json!(1.5), Some("kN/m²")).is_ok());
    assert!(last(json!(1.5), Some("kN/m2")).is_ok());
    for einheit in [None, Some("kg/m²"), Some("kN/m"), Some("N/mm²")] {
        let e = last(json!(1.5), einheit).unwrap_err();
        assert!(e.contains("braucht die Einheit kN/m²"), "{e}");
    }
    for wert in [json!(0), json!(-1.5), json!(150)] {
        let e = last(wert, Some("kN/m²")).unwrap_err();
        assert!(e.contains("außerhalb"), "{e}");
    }
    assert!(last(json!("viel"), Some("kN/m²")).is_err());

    // Nur die Auflast trägt eine Einheit.
    let e = lesen(eines(
        &wand,
        "material",
        json!("C25/30"),
        Some("N/mm²"),
        false,
    ))
    .unwrap_err();
    assert!(e.contains("keine Einheit"), "{e}");
    for (teil, angabe, wert, geht) in [
        (wand.as_str(), "material", "Kryptonit", false),
        ("decke/probe", "nutzungskategorie", "A2", true),
        ("decke/probe", "nutzungskategorie", "Q9", false),
        (&wand, "nutzungskategorie", "A", false),
        (&wand, "lagerung", "gelenkig", true),
        ("decke/probe", "lagerung", "gelenkig", false),
        ("platte/probe", "lagerung", "flaechig", true),
        (&wand, "lagerung", "flaechig", false),
        (&wand, "offene_frage", "Trägt die Wand die Treppe?", true),
        (&wand, "offene_frage", "Die Wand trägt.", false),
        (&wand, "e_modul", "33", false),
    ] {
        let r = lesen(eines(teil, angabe, json!(wert), None, false));
        assert_eq!(r.is_ok(), geht, "{angabe} {wert}: {r:?}");
    }
    let e = lesen(eines("wand/fremd", "material", json!("C24"), None, false)).unwrap_err();
    assert!(e.contains("gibt es nicht"), "{e}");
    // Zwei Werte für dieselbe Stelle sind widersprüchlich.
    let zwei = auftrag(&[
        eines(&wand, "material", json!("C24"), None, false),
        eines(&wand, "material", json!("C30"), None, false),
    ]);
    let e = eingabe::lesen(&alle, &zwei.to_string()).unwrap_err();
    assert!(e.contains("zwei Angaben"), "{e}");
    assert!(eingabe::lesen(&alle, &auftrag(&[]).to_string()).is_err());
}

/// „Annahme“ als Quelle macht aus einer Annahme keinen Beleg.
#[test]
fn erfundene_quelle_wird_abgewiesen() {
    let p = plan();
    let [a, _] = waende(&p);
    for titel in ["Annahme des KI-Agenten", "Erfahrungswert", "  "] {
        let mut v = eines(&a, "tragfunktion", json!("tragend"), None, true);
        v["quelle"]["titel"] = json!(titel);
        abgewiesen(&p, &auftrag(&[v]));
    }
    let mut v = eines(&a, "tragfunktion", json!("tragend"), None, true);
    v["quelle"]["stand"] = json!("");
    assert!(abgewiesen(&p, &auftrag(&[v])).contains("Stand der Quelle"));
}

#[test]
fn einzeln_uebernehmen_und_zuruecknehmen() {
    let mut p = plan();
    let [a, b] = waende(&p);
    let vorher = p.book.tragangaben.clone();
    einfuegen(
        &mut p,
        &auftrag(&[
            eines(&a, "tragfunktion", json!("tragend"), None, true),
            eines(&b, "material", json!("C25/30"), None, false),
            eines(
                &b,
                "offene_frage",
                json!("Gibt es einen Bestandsplan?"),
                None,
                false,
            ),
        ]),
    );
    assert_eq!(letzte_karte(&p).unwrap().zeilen.len(), 3);
    // Ohne Auswahl gibt es nichts zu übernehmen.
    for n in 0..3 {
        p.fach_auswaehlen(n);
    }
    assert!(p
        .fach_uebernehmen()
        .unwrap_err()
        .contains("mindestens einen"));
    assert_eq!(letzte_karte(&p).unwrap().zustand, Zustand::Offen);
    p.fach_auswaehlen(1);
    p.fach_uebernehmen().unwrap();
    assert!(
        p.book.tragangaben == vorher,
        "Nicht gewählt, nicht geändert"
    );
    assert_eq!(p.book.tragwerksstand.annahmen.liste.len(), 1);
    // Die Karte zeigt nur noch das Übernommene.
    let k = letzte_karte(&p).unwrap();
    assert_eq!((k.zustand, k.zeilen.len()), (Zustand::Angenommen, 1));
    assert!(k.zeilen[0].titel.starts_with("Material"));
    assert!(k.hinweis.as_ref().unwrap().contains("1 von 3"));
    let f = k.fach.as_ref().unwrap();
    assert_eq!(f.betroffen.len(), 1);
    assert!(!f.unsicher.iter().any(|t| t.contains(QUELLE)));

    p.fach_zuruecknehmen().unwrap();
    assert!(p.book.tragwerksstand.annahmen.liste.is_empty());
    assert!(letzte_karte(&p).unwrap().fach.as_ref().unwrap().zurueck);
    // Die Auswahl selbst verlangt genau eine Angabe je Vorschlag.
    let text = auftrag(&[eines(&a, "material", json!("C24"), None, false)]).to_string();
    assert!((SAMMLUNG.auswahl)(&text, &[true, true]).is_err());
}

/// Ändert sich ein Bauteil, gilt die Eingabe zum alten Bauteil nicht mehr.
#[test]
fn geaendertes_bauteil_macht_die_eingabe_ungueltig() {
    let mut p = plan();
    let [a, b] = waende(&p);
    let material = |k: &str| eines(k, "material", json!("C25/30"), None, false);
    einfuegen(&mut p, &auftrag(&[material(&a), material(&b)]));
    p.fach_uebernehmen().unwrap();
    // Eine Wand an anderer Stelle ändert daran nichts.
    weiterzeichnen(&mut p);
    let gilt = |p: &Plan| {
        let da = eingabe::teile(&p.doc, &p.book);
        let liste = &p.book.tragwerksstand.annahmen.liste;
        liste.iter().filter(|e| e.gilt(&da)).count()
    };
    assert_eq!(gilt(&p), 2);
    assert!(
        p.fach_zuruecknehmen().is_err(),
        "Danach wurde weitergezeichnet"
    );
    let mut d = p.doc.clone();
    let i = d
        .items
        .iter()
        .position(|i| crate::tragangaben::wand(&p.book, i.id) == a)
        .unwrap();
    d.items[i].thick += 0.05;
    let buch = p.book.clone();
    p.try_commit_all(d, buch, false).unwrap();
    assert_eq!(gilt(&p), 1);
    // Mit der nächsten Übernahme verschwindet sie, angekündigt in der Karte.
    einfuegen(
        &mut p,
        &auftrag(&[eines(&b, "lagerung", json!("gelenkig"), None, false)]),
    );
    let f = letzte_karte(&p).unwrap().fach.clone().unwrap();
    assert!(f.unsicher.iter().any(|t| t.contains("entfallen: 1")));
    p.fach_uebernehmen().unwrap();
    assert_eq!(gilt(&p), 2);
    assert_eq!(p.book.tragwerksstand.annahmen.liste.len(), 2);
}

/// Eine Antwort zu einem alten Stand erreicht keine Karte.
#[test]
fn geaendertes_modell_waehrend_der_anfrage() {
    let mut p = plan();
    let [a, _] = waende(&p);
    let anfrage = Anfrage::neu(&p, &FACHAUFTRAG, "Kläre die Wände").unwrap();
    let (lauf, tx) = Lauf::probe(anfrage);
    p.fach_lauf_probe(lauf);
    weiterzeichnen(&mut p);
    let v = auftrag(&[eines(&a, "tragfunktion", json!("tragend"), None, true)]);
    tx.send(Ok((None, antwort(&FACHAUFTRAG, &v)))).unwrap();
    p.agent_beobachten();
    let e = p.rahmen.agent.verlauf.last().unwrap();
    assert_eq!(e.rolle, Rolle::Fehler);
    assert!(e.text.contains("geändert"), "{}", e.text);
    assert!(letzte_karte(&p).is_none());
    assert!(p.book.tragangaben.is_empty());
    assert!(p.book.tragwerksstand.annahmen.liste.is_empty());
}

#[test]
fn auszug_nennt_ungeklaertes_ohne_quellen() {
    let mut p = plan();
    let [a, _] = waende(&p);
    p.focus_selection = false;
    einfuegen(
        &mut p,
        &auftrag(&[eines(&a, "tragfunktion", json!("tragend"), None, true)]),
    );
    p.fach_uebernehmen().unwrap();
    let anfrage = Anfrage::neu(&p, &FACHAUFTRAG, "Kläre die Wände").unwrap();
    anfrage.paket().unwrap();
    assert!(anfrage.inhalt().contains("ungeklaert"));
    assert!(!anfrage.inhalt().contains(QUELLE));
    assert!(!anfrage.inhalt().contains(&p.book.meta.uid));
    // Ein ausgewähltes Bauteil genügt.
    let id = p
        .doc
        .items
        .iter()
        .find(|i| crate::tragangaben::wand(&p.book, i.id) == a)
        .unwrap()
        .id;
    p.select(Some(id));
    p.focus_selection = true;
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["bauteile"].as_array().unwrap().len(), 1);
    assert_eq!(v["bauteile"][0]["bauteil"], json!(a));
}

/// Was der Agent angeben darf, steht in seiner Anleitung.
#[test]
fn anleitung_und_pruefung_passen_zusammen() {
    let p = plan();
    let [a, _] = waende(&p);
    for angabe in eingabe::ANGABEN {
        assert!(FACHAUFTRAG.anleitung.contains(angabe), "{angabe}");
    }
    for m in eingabe::MATERIAL {
        assert!(FACHAUFTRAG.anleitung.contains(m), "{m}");
        let v = antwort(
            &FACHAUFTRAG,
            &auftrag(&[eines(&a, "material", json!(m), None, false)]),
        );
        assert!(matches!(
            pruefen(&p, &FACHAUFTRAG, &v),
            Ok(Antwort::Vorschlag(_))
        ));
    }
    assert_eq!(SAMMLUNG.fach, FACHAUFTRAG.name);
}

/// STR-13: Annahmen liegen im Projekt, bleiben als solche erkennbar und
/// ändern das Modell des Tragwerks nicht.
#[test]
fn vorschlaege_ueberstehen_speichern() {
    let mut p = plan();
    let [a, b] = waende(&p);
    einfuegen(
        &mut p,
        &auftrag(&[
            eines(&a, "material", json!("GL24h"), None, true),
            eines(&b, "lagerung", json!("eingespannt"), None, false),
        ]),
    );
    p.fach_uebernehmen().unwrap();
    let v = p.book.tragwerksstand.annahmen.clone();
    assert_eq!(v.liste.len(), 2);
    let mut ohne = p.book.clone();
    ohne.tragwerksstand = Default::default();
    let digest = |b: &Book| {
        crate::modellkern::tragwerksabbild(&p.doc, b)
            .unwrap()
            .digest
    };
    assert_eq!(digest(&p.book), digest(&ohne));

    let name = format!("STR-13-Annahmen-{}.kplan", crate::ausgabe::uid());
    let datei = std::env::temp_dir().join(name);
    crate::modellkern::save(&datei, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&datei);
    let _ = std::fs::remove_file(&datei);
    let (doc, book, _) = geladen.unwrap();
    assert!(book.tragwerksstand.annahmen == v);
    let liste = super::annahmen(&doc, &book);
    assert!(liste.iter().all(|a| a.gilt));
    let offen = liste.iter().filter(|a| a.herkunft == "Annahme ohne Quelle");
    assert_eq!(offen.count(), 1);
    // Unvollständige Angaben gehören in kein Projekt.
    let mut leer = v.clone();
    leer.liste[0].bauteil.clear();
    assert!(v.pruefe().is_ok() && leer.pruefe().is_err());
    // Ein anderes Projekt beginnt ohne diese Eingaben.
    p.load_project(crate::beispiel::haus(), Book::default(), "Anderes Projekt");
    assert!(p.book.tragwerksstand.annahmen.liste.is_empty());
}

/// Eine Annahme zu einem Bauteil, auf dem gewöhnlichen Weg übernommen.
pub(crate) fn annehmen(p: &mut Plan, teil: &str, angabe: &str, wert: Value) {
    einfuegen(p, &auftrag(&[eines(teil, angabe, wert, None, false)]));
    p.fach_uebernehmen().unwrap();
}

/// Das Tragwerk bekommt genau das Übernommene, mit Herkunft und Gültigkeit.
#[test]
fn uebernommenes_geht_als_vorgabe_ins_tragwerk() {
    use tragwerk::Angabe;
    let mut p = plan();
    let [a, b] = waende(&p);
    assert!(super::vorgaben(&p.doc, &p.book).is_empty());
    einfuegen(
        &mut p,
        &auftrag(&[
            eines(&a, "material", json!("C25/30"), None, true),
            eines(&b, "lagerung", json!("eingespannt"), None, false),
            eines(&b, "tragfunktion", json!("nicht tragend"), None, false),
        ]),
    );
    p.fach_uebernehmen().unwrap();
    let v = super::vorgaben(&p.doc, &p.book);
    assert_eq!(v.len(), 3);
    assert!(v.iter().all(|v| v.gilt && !v.begruendung.is_empty()));
    let zu = |k: &str, g: Angabe| v.iter().find(|v| v.bauteil == k && v.angabe == g);
    let m = zu(&a, Angabe::Material("C25/30".into())).unwrap();
    assert!(m.quelle.as_ref().unwrap().contains(QUELLE));
    assert!(zu(&b, Angabe::Gelenkig(false)).unwrap().quelle.is_none());
    assert!(zu(&b, Angabe::Tragfunktion(false)).is_some());

    // Nach einer Änderung der Wand gilt nur noch die andere Angabe.
    let mut d = p.doc.clone();
    let i = d
        .items
        .iter()
        .position(|i| crate::tragangaben::wand(&p.book, i.id) == a)
        .unwrap();
    d.items[i].thick += 0.05;
    let v = super::vorgaben(&d, &p.book);
    assert!(v.iter().all(|v| v.gilt == (v.bauteil == b)));
}
