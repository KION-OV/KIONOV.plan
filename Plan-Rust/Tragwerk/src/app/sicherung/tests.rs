//! STR-13 · Speichern, Abgleich und Einlesen. Nur synthetische Werte am
//! Referenzhaus aus PLAN. Keine Rechnung und keine Bemessung.
use super::{super::Schritt, einlesen::deckenkennungen, *};
use crate::{bilanz::Rolle, system::System, Zeile};
use eframe::egui::Context;
use serde_json::{json, Value};

const PROJEKT: &str = include_str!("../../../tests/referenzhaus/Projekt.json");
/// Wände ohne Öffnungen im mittleren Geschoss.
pub(super) const WAND: &str = "k18f178d876116f440000278c0000000000008eb9";
const ANDERE: &str = "k18f178d87611b0800000278c0000000000008ec3";

/// Das Referenzhaus als bearbeitbares JSON.
pub(super) struct Haus(Value);
impl Haus {
    pub(super) fn neu() -> Self {
        Self(serde_json::from_str(PROJEKT).unwrap())
    }
    pub(super) fn dicke(mut self, id: &str, m: f64) -> Self {
        self.0["rows"][id]["payload"]["item"]["thick"] = json!(m);
        self
    }
    fn ohne(mut self, id: &str) -> Self {
        let r = self.0["rows"].as_object_mut().unwrap().remove(id).unwrap();
        let ebene = &mut self.0["project"]["levels"][r["floor"].as_u64().unwrap() as usize];
        ebene.as_array_mut().unwrap().retain(|v| *v != r["local"]);
        self
    }
    fn meta(mut self, feld: &str, wert: &str) -> Self {
        self.0["project"]["book"]["meta"][feld] = json!(wert);
        self
    }
    /// Eine zusätzliche Maßkette in PLAN.
    pub(super) fn mass(mut self) -> Self {
        self.0["project"]["levels"][0]
            .as_array_mut()
            .unwrap()
            .push(json!(99_001));
        self.0["rows"]["mass-neu"] = json!({"floor":0,"local":99_001,"class":"DIM","host":null,
            "payload":{"item":{"id":99_001,"kind":"dim","a":{"x":0.0,"y":-2.0},"b":{"x":4.0,"y":-2.0},
            "thick":0.0,"height":0.0,"sill":0.0,"host":0}}});
        self
    }
    pub(super) fn bild(&self) -> Abbild {
        let bytes = |v: &Value| serde_json::to_vec(v).unwrap();
        let rows: BTreeMap<_, _> = self.0["rows"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, r)| {
                let zeile = Zeile {
                    floor: r["floor"].as_u64().unwrap() as u32,
                    local: r["local"].as_u64().unwrap() as u32,
                    class: r["class"].as_str().unwrap().into(),
                    host: r["host"].as_str().map(Into::into),
                    payload: bytes(&r["payload"]),
                };
                (k.clone(), zeile)
            })
            .collect();
        Abbild {
            project: bytes(&self.0["project"]),
            rows,
            nummer: 0,
            // PLAN übergibt den reinen Prüfwert ohne Namen des Verfahrens.
            digest: hash(&self.0).replace("sha256:", ""),
            solar: vec![],
        }
    }
}
pub(super) fn lauf() -> AtomicBool {
    AtomicBool::new(false)
}
fn platz(h: &Haus) -> Arbeitsplatz {
    Arbeitsplatz::neu(&Context::default(), &h.bild(), &lauf()).unwrap()
}
/// Ein bestätigter Entwurf mit eigenen Angaben an zwei Wänden.
fn entworfen(h: &Haus) -> Arbeitsplatz {
    let mut a = platz(h);
    let app = &mut a.app;
    app.stand.system.regeln(&app.plan);
    for id in [WAND, ANDERE] {
        let k = teil(&mut app.stand.system, id);
        k.material = "C25/30 · Prüfwert".into();
        k.e_gpa = 31.;
        k.rolle = Rolle::Tragend;
        app.stand.pruefplan.insert(id.into(), Default::default());
    }
    app.stand.betonwand = Some(crate::betonwand::Eingabe {
        quelle: "Synthetische Eingabe".into(),
        ..Default::default()
    });
    app.stand.notiz = "Bleibt erhalten".into();
    app.stand.system.pruefer = "Max Beispiel".into();
    app.stand.system.bestaetigt = app.stand.system.stand(&app.plan);
    a
}
fn teil<'a>(s: &'a mut System, id: &str) -> &'a mut crate::system::Körper {
    s.teile.iter_mut().find(|t| t.id == id).unwrap()
}
fn wert(a: &Auskunft, fach: &str) -> String {
    let f = a.faecher.iter().find(|f| f.kennung == fach);
    f.expect("Fach mit Eingaben").pruefwert.clone()
}

#[test]
fn speichern_und_laden_ergibt_denselben_stand() {
    let h = Haus::neu();
    let mut a = entworfen(&h);
    assert!(a.offen());
    let daten = a.stand().unwrap();
    a.gesichert();
    assert!(!a.offen());
    let mut b = platz(&h);
    b.laden(&daten).unwrap();
    assert_eq!(b.app.stand, a.app.stand);
    assert_eq!(b.app.plan.teile, a.app.plan.teile);
    assert_eq!(b.app.plan.geschosse, a.app.plan.geschosse);
    assert!(!b.offen());
    let e = b.abgleichen(&h.bild(), &lauf()).unwrap();
    assert!(e.modell_gleich && !b.offen());
    assert!(e.bauteile.iter().all(|t| t.lage == Lage::Unveraendert));
    assert_eq!(b.stand().unwrap(), daten);
    let run = b.app.stand.system.stand(&b.app.plan);
    assert_eq!(b.app.stand.system.bestaetigt, run);
}

#[test]
fn fremdes_und_beschaedigtes_aendert_nichts() {
    let h = Haus::neu();
    let daten = entworfen(&h).stand().unwrap();
    let fremd = Haus::neu().meta("uid", "K-fremd");
    let mut b = platz(&fremd);
    let vorher = b.app.stand.clone();
    assert!(b.laden(&daten).unwrap_err().contains("anderen Projekt"));
    assert!(b.laden(b"{}").is_err());
    let neuer =
        String::from_utf8(daten.clone())
            .unwrap()
            .replacen(FORMAT, "kionov.plan-tragwerk/9", 1);
    assert!(b
        .laden(neuer.as_bytes())
        .unwrap_err()
        .contains("Unbekannter"));
    assert_eq!(b.app.stand, vorher);
    let mut a = entworfen(&h);
    let (stand, bezug) = (a.app.stand.clone(), a.app.plan.bezug.clone());
    assert!(a.abgleichen(&fremd.bild(), &lauf()).is_err());
    assert!(a
        .abgleichen(&Haus::neu().dicke(WAND, 0.5).bild(), &AtomicBool::new(true))
        .is_err());
    assert_eq!((a.app.stand, a.app.plan.bezug), (stand, bezug));
}

/// Eine Maßkette, ein neuer Revisionsname und ein geändertes Gespräch
/// ändern das Tragwerk nicht. Lauf, Bestätigung und Verlauf bleiben.
#[test]
fn aenderung_ohne_tragwerk_laesst_alles_gelten() {
    let h = Haus::neu();
    let mut a = entworfen(&h);
    let vorher = a.app.stand.clone();
    a.app.historie.push(Schritt {
        vorher: Default::default(),
        titel: "Probe".into(),
    });
    let alt = auskunft(&a.stand().unwrap()).unwrap();
    let neu = Haus::neu().mass().meta("revision", "B").bild();
    assert_eq!(modellwert(&neu, &alt.umfang, &lauf()).unwrap(), alt.modell);
    let e = a.abgleichen(&neu, &lauf()).unwrap();
    assert!(e.modell_gleich && e.hinweise.len() == 1, "{:?}", e.hinweise);
    assert_eq!(a.app.stand, vorher);
    assert_eq!(a.app.historie.len(), 1);
    // Gelesener und fachlich gültiger Stand bleiben unterscheidbar.
    let gelesen = a.app.plan.gelesen.as_ref().unwrap();
    assert_eq!(gelesen.digest, neu.digest);
    assert_ne!(a.app.plan.bezug.digest, neu.digest);
    assert_eq!(auskunft(&a.stand().unwrap()).unwrap().faecher, alt.faecher);
}

#[test]
fn geaenderte_wand_macht_nachweise_veraltet_und_behaelt_eingaben() {
    let h = Haus::neu();
    let mut a = entworfen(&h);
    let alt = a.stand().unwrap();
    let vorher = a.app.stand.clone();
    let neu = Haus::neu().dicke(WAND, 0.5);
    let vorschau = vergleichen(&alt, &neu.bild(), &lauf()).unwrap();
    assert_eq!(a.app.stand, vorher, "Vorschau ändert nichts");
    let e = a.abgleichen(&neu.bild(), &lauf()).unwrap();
    assert_eq!(e, vorschau);
    assert!(!e.modell_gleich);
    assert_eq!(e.bauteil(WAND).unwrap().lage, Lage::Veraltet);
    assert_eq!(e.bauteil(ANDERE).unwrap().lage, Lage::Unveraendert);
    assert_eq!(e.anzahl(Lage::Fehlt) + e.anzahl(Lage::Neu), 0);
    assert!(e.faecher.iter().all(|f| f.lage == Lage::Veraltet));
    let plan = e.faecher.iter().find(|f| f.name == "Nachweisplan").unwrap();
    assert_eq!(plan.betroffen, [WAND]);
    let s = &mut a.app.stand;
    assert!(s.system.bestaetigt.is_empty());
    assert_eq!(s.notiz, vorher.notiz);
    assert_eq!(s.betonwand, vorher.betonwand);
    assert_eq!(s.pruefplan.len(), 2);
    let k = teil(&mut s.system, WAND);
    assert_eq!((k.b, k.e_gpa), (0.5, 31.));
    assert_eq!(k.material, "C25/30 · Prüfwert");
    let mut alter = vorher.clone();
    assert_eq!(teil(&mut s.system, ANDERE), teil(&mut alter.system, ANDERE));
    assert!(a.offen() && a.app.historie.is_empty());
    // Jedes Fach hat jetzt einen anderen Prüfwert und offene Punkte.
    let (x, y) = (
        auskunft(&alt).unwrap(),
        auskunft(&a.stand().unwrap()).unwrap(),
    );
    assert_ne!(x.modell, y.modell);
    for f in &y.faecher {
        assert_ne!(f.pruefwert, wert(&x, &f.kennung));
        assert!(!f.offen.is_empty());
    }
}

/// Ein entferntes Bauteil verliert seine Eingaben nicht. Kommt es nach
/// Strg+Z in PLAN zurück, sind sie wieder da.
#[test]
fn entferntes_bauteil_bleibt_als_vorfassung_und_kommt_zurueck() {
    let h = Haus::neu();
    let mut a = entworfen(&h);
    let e = a
        .abgleichen(&Haus::neu().ohne(WAND).bild(), &lauf())
        .unwrap();
    let w = e.bauteil(WAND).unwrap();
    assert_eq!(w.lage, Lage::Fehlt);
    assert!(w.faecher.contains(&"Nachweisplan".to_owned()));
    let s = &a.app.stand;
    assert!(!s.system.teile.iter().any(|t| t.id == WAND));
    assert!(s.pruefplan.contains_key(WAND));
    let v = s
        .vorfassungen
        .iter()
        .find(|v| v.koerper.id == WAND)
        .unwrap();
    assert!(v.entfallen && v.koerper.e_gpa == 31.);
    // Auch nach Speichern und Laden.
    let daten = a.stand().unwrap();
    let gesperrt = auskunft(&daten).unwrap();
    let tragwerk = gesperrt.faecher.iter().find(|f| f.kennung == "tragwerk");
    assert!(tragwerk.unwrap().offen.iter().any(|o| o.contains(WAND)));
    let mut b = platz(&h);
    b.laden(&daten).unwrap();
    let e = b.abgleichen(&h.bild(), &lauf()).unwrap();
    assert_eq!(e.anzahl(Lage::Fehlt), 0);
    assert!(b.app.stand.vorfassungen.is_empty());
    let k = teil(&mut b.app.stand.system, WAND);
    assert_eq!((k.e_gpa, k.rolle), (31., Rolle::Tragend));
}

/// Eigene Angaben, die der Vorschlag für die neue Geometrie nicht kennt.
#[test]
fn eigene_angaben_an_geaenderter_wand_gehen_nicht_verloren() {
    let h = Haus::neu();
    let mut a = entworfen(&h);
    let k = teil(&mut a.app.stand.system, WAND);
    k.rolle = Rolle::Nichttragend;
    k.versatz = Some([0.01, 0., 0.]);
    k.h = 2.2;
    a.abgleichen(&Haus::neu().dicke(WAND, 0.5).bild(), &lauf())
        .unwrap();
    let s = &mut a.app.stand;
    let v = s
        .vorfassungen
        .iter()
        .find(|v| v.koerper.id == WAND)
        .unwrap();
    assert!(!v.entfallen && v.koerper.h == 2.2);
    let k = teil(&mut s.system, WAND);
    assert_eq!(k.rolle, Rolle::Nichttragend);
    assert_eq!(k.versatz, Some([0.01, 0., 0.]));
}

#[test]
fn pruefwert_je_fach_folgt_nur_seinen_grundlagen() {
    let mut a = entworfen(&Haus::neu());
    let vorher = auskunft(&a.stand().unwrap()).unwrap();
    assert!(vorher.faecher.iter().all(|f| f.offen.is_empty()));
    a.app.stand.notiz = "Andere Notiz".into();
    assert_eq!(
        auskunft(&a.stand().unwrap()).unwrap().faecher,
        vorher.faecher
    );
    a.app.stand.betonwand.as_mut().unwrap().quelle = "Neue Grundlage".into();
    let nachher = auskunft(&a.stand().unwrap()).unwrap();
    assert_ne!(wert(&vorher, "massivbau"), wert(&nachher, "massivbau"));
    assert_eq!(wert(&vorher, "tragwerk"), wert(&nachher, "tragwerk"));
    // Eine Änderung am Gesamtsystem trifft jedes Fach.
    a.app.stand.system.teilung += 1;
    let system = auskunft(&a.stand().unwrap()).unwrap();
    for f in &system.faecher {
        assert_ne!(f.pruefwert, wert(&nachher, &f.kennung));
        assert!(!f.offen.is_empty());
    }
}

/// Entwurfsdatei, wie STRUCT sie zu einer früheren Dateirevision schreibt.
fn datei(modul: &str, projekt: &str, entwurf: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format": "kionov.fach/1",
        "modul": modul,
        "quelle": {"projekt_id": projekt, "revision": "A · Stand 7", "digest": "0".repeat(64), "beispiel": false},
        "entwurf": entwurf,
    }))
    .unwrap()
}
#[test]
fn entwurf_aus_struct_wird_mit_vorschau_uebernommen() {
    let h = Haus::neu();
    let mut alt = entworfen(&h);
    let projekt = alt.app.plan.bezug.projekt_id.clone();
    // Eine Wand wurde in STRUCT von Hand verändert, eine gibt es in PLAN nicht.
    teil(&mut alt.app.stand.system, ANDERE).b = 0.77;
    let mut eigen = teil(&mut alt.app.stand.system, WAND).clone();
    eigen.id = "EIGEN-1".into();
    alt.app.stand.system.teile.push(eigen);
    let entwurf = serde_json::to_value(&alt.app.stand).unwrap();
    let b = datei("struct", &projekt, entwurf.clone());
    let i = importieren(&b, &h.bild(), None, &lauf()).unwrap();
    assert_eq!((i.art, i.revision.as_str()), ("Tragwerk", "A · Stand 7"));
    assert!(i.ersetzt.is_empty());
    let lage = |id: &str| i.abgleich.bauteil(id).unwrap().lage;
    assert_eq!(lage(WAND), Lage::Unveraendert);
    assert_eq!(lage(ANDERE), Lage::Veraltet);
    assert_eq!(lage("EIGEN-1"), Lage::Fehlt);
    let daten = i.uebernehmen();
    let mut neu = platz(&h);
    neu.laden(&daten).unwrap();
    let s = &mut neu.app.stand;
    assert!(s.system.bestaetigt.is_empty());
    assert_eq!(teil(&mut s.system, ANDERE).b, 0.77);
    assert_eq!(teil(&mut s.system, "EIGEN-1").e_gpa, 31.);
    assert_eq!(s.pruefplan.len(), 2);

    let i = importieren(&b, &h.bild(), Some(&daten), &lauf()).unwrap();
    assert!(i.ersetzt.iter().any(|t| t.contains("Nachweisplan")));
    let fremd = datei("struct", "K-fremd", entwurf);
    let e = importieren(&fremd, &h.bild(), None, &lauf()).unwrap_err();
    assert!(e.contains("anderen Projekt"));
    let b = datei("unbekannt", &projekt, json!({}));
    assert!(importieren(&b, &h.bild(), None, &lauf()).is_err());
}

/// Ältere Entwürfe nennen mehrschichtige Decken mit dem Projekt davor.
#[test]
fn alte_deckenkennungen_werden_umgesetzt() {
    let h = Haus::neu();
    let mut alt = entworfen(&h);
    let projekt = alt.app.plan.bezug.projekt_id.clone();
    let kennung = format!("lokal/{projekt}/decke/7");
    let mut decke = teil(&mut alt.app.stand.system, WAND).clone();
    decke.id = kennung.clone();
    alt.app.stand.system.teile.push(decke);
    alt.app
        .stand
        .pruefplan
        .insert(kennung.clone(), Default::default());
    let b = datei(
        "struct",
        &projekt,
        serde_json::to_value(&alt.app.stand).unwrap(),
    );
    let i = importieren(&b, &h.bild(), None, &lauf()).unwrap();
    assert!(i.abgleich.bauteil("decke/7").is_some());
    assert!(i.abgleich.bauteil(&kennung).is_none());
    assert!(i.abgleich.hinweise.iter().any(|t| t.contains("Kennung")));
    let (_, s) = lesen(&i.uebernehmen()).unwrap();
    assert!(s.pruefplan.contains_key("decke/7") && !s.pruefplan.contains_key(&kennung));
    assert_eq!(
        s.system.teile.iter().filter(|t| t.id == "decke/7").count(),
        1
    );

    // Ohne alte Kennung und für ein anderes Projekt bleibt die Datei stehen.
    assert!(deckenkennungen(b"{}", &projekt).unwrap().is_none());
    assert!(deckenkennungen(&b, "K-fremd").unwrap().is_none());
}

/// PLAN liest das Modell im Hintergrund und übergibt es danach.
#[test]
fn gelesenes_modell_ergibt_denselben_abgleich() {
    let h = Haus::neu();
    let neu = Haus::neu().dicke(WAND, 0.5).bild();
    let (mut a, mut b) = (entworfen(&h), entworfen(&h));
    let erster = a.abgleichen(&neu, &lauf()).unwrap();
    let modell = Arbeitsplatz::lesen(&neu, &lauf()).unwrap();
    let zweiter = b.fortsetzen(modell).unwrap();
    assert!(!zweiter.modell_gleich);
    assert_eq!(erster.zusammenfassung(), zweiter.zusammenfassung());
    assert_eq!(a.stand().unwrap(), b.stand().unwrap());
}

#[test]
fn entwuerfe_aus_rebar_und_timber_gehen_nicht_verloren() {
    let h = Haus::neu();
    let a = entworfen(&h);
    let projekt = a.app.plan.bezug.projekt_id.clone();
    let vorhanden = a.stand().unwrap();
    let holz = holzwerk::Stand {
        notiz: "Werkplanung".into(),
        ..Default::default()
    };
    let mut eisen = bewehrung::Stand::default();
    eisen.notiz = "Bewehrung".into();
    for (modul, entwurf, gruppe) in [
        ("timber", serde_json::to_value(&holz).unwrap(), "Holzbau"),
        ("rebar", serde_json::to_value(&eisen).unwrap(), "Bewehrung"),
    ] {
        let b = datei(modul, &projekt, entwurf.clone());
        let i = importieren(&b, &h.bild(), Some(&vorhanden), &lauf()).unwrap();
        assert_eq!(i.abgleich.faecher[0].gruppe, gruppe);
        let (_, s) = lesen(&i.uebernehmen()).unwrap();
        assert_eq!(s.pruefplan, a.app.stand.pruefplan);
        assert_eq!(s.system, a.app.stand.system);
        let notizen: Vec<_> = s
            .holzwerk
            .iter()
            .map(|h| h.daten.notiz.clone())
            .chain(s.bewehrung.iter().map(|b| b.daten.notiz.clone()))
            .chain(s.facharchiv.iter().map(|f| match f {
                crate::module::Archiv::Bewehrung(b) => b.daten.notiz.clone(),
                crate::module::Archiv::Holzwerk(h) => h.daten.notiz.clone(),
            }))
            .collect();
        assert_eq!(notizen.len(), 1, "{modul}");
        assert!(["Werkplanung", "Bewehrung"].contains(&notizen[0].as_str()));
        let fremd = datei(modul, "K-fremd", entwurf);
        assert!(importieren(&fremd, &h.bild(), None, &lauf()).is_err());
    }
    // Erst abgleichen, dann ein weiteres Fach aufnehmen.
    let b = datei("timber", &projekt, serde_json::to_value(&holz).unwrap());
    let geaendert = Haus::neu().dicke(WAND, 0.5).bild();
    let e = importieren(&b, &geaendert, Some(&vorhanden), &lauf()).unwrap_err();
    assert!(e.contains("abgleichen"));
}

/// Bewehrung und Holzwerk am Referenzhaus, gebunden an den offenen Stand.
pub(super) fn mit_fachakten(h: &Haus) -> Arbeitsplatz {
    use crate::module::{Eisen, Holz};
    let mut a = entworfen(h);
    let app = &mut a.app;
    let eisen = Eisen::anlegen(&app.plan, &app.stand, None).unwrap();
    let holz = Holz::anlegen(&app.plan, &app.stand.system, None).unwrap();
    app.stand.bewehrung = Some(std::sync::Arc::new(eisen));
    app.stand.holzwerk = Some(std::sync::Arc::new(holz));
    a
}
/// Das Modell, wie es Bewehrung und Holzwerk für diesen Stand lesen.
fn fachplaene(a: &Arbeitsplatz) -> Result<(bewehrung::Plan, holzwerk::Plan), String> {
    let (p, s) = (&a.app.plan, &a.app.stand);
    Ok((
        s.bewehrung.as_ref().unwrap().plan(p)?,
        s.holzwerk.as_ref().unwrap().plan(p)?,
    ))
}

/// Richtung 1: Eine Änderung ohne Bezug zum Tragwerk ist keine fremde Revision.
#[test]
fn fachmodule_lesen_neues_modell_und_behalten_gueltigen_bezug() {
    let h = Haus::neu();
    let mut a = mit_fachakten(&h);
    let (stand, bezug) = (a.app.stand.clone(), a.app.plan.bezug.clone());
    let neu = Haus::neu().mass().meta("revision", "B").bild();
    assert!(a.abgleichen(&neu, &lauf()).unwrap().modell_gleich);
    assert_eq!(a.app.stand, stand);
    let (eisen, holz) = fachplaene(&a).unwrap();
    // Gelesen ist das neue Modell mit der Maßkette, gültig bleibt der alte Stand.
    assert_eq!(a.app.plan.bild.as_ref().unwrap().digest, neu.digest);
    assert!(holz.index("mass-neu").is_some());
    assert_eq!(eisen.bezug.digest, bezug.digest);
    assert_eq!(holz.bezug.digest, bezug.digest);
    assert_eq!(eisen.bezug.revision, bezug.revision);
    assert_eq!(eisen.revision_id, "A");
    // Dasselbe nach Speichern und Öffnen im neuen Modell, auch vor dem Abgleich.
    let daten = a.stand().unwrap();
    let mut b = Arbeitsplatz::neu(&Context::default(), &neu, &lauf()).unwrap();
    b.laden(&daten).unwrap();
    assert!(fachplaene(&b).is_ok());
    assert!(b.abgleichen(&neu, &lauf()).unwrap().modell_gleich);
    assert_eq!(b.app.plan.gelesen, a.app.plan.gelesen);
    assert!(fachplaene(&b).is_ok());
}

/// Richtung 2: Fremde und veraltete Modelle gehen nie durch.
#[test]
fn fachmodule_lehnen_fremdes_und_veraltetes_modell_ab() {
    let h = Haus::neu();
    let mut a = mit_fachakten(&h);
    a.abgleichen(&Haus::neu().mass().bild(), &lauf()).unwrap();
    let (stand, plan) = (a.app.stand.clone(), a.app.plan.clone());
    let abgelehnt = |p: &Plan| {
        stand.bewehrung.as_ref().unwrap().plan(p).is_err()
            && stand.holzwerk.as_ref().unwrap().plan(p).is_err()
    };
    assert!(stand.bewehrung.as_ref().unwrap().plan(&plan).is_ok());
    assert!(stand.holzwerk.as_ref().unwrap().plan(&plan).is_ok());
    for bild in [
        Haus::neu().dicke(WAND, 0.5).bild(),
        Haus::neu().meta("uid", "K-fremd").bild(),
        h.bild(),
    ] {
        // Ein anderes Modell untergeschoben, ohne Abgleich.
        let mut p = plan.clone();
        p.bild = Some(std::sync::Arc::new(bild));
        assert!(abgelehnt(&p));
    }
    // Ohne den Vermerk des Abgleichs passt das neue Modell nicht zum Bezug.
    let mut p = plan.clone();
    p.gelesen = None;
    assert!(abgelehnt(&p));
    // Die alte Akte passt nicht zu einem neu gelesenen, geänderten Modell.
    let geaendert = Haus::neu().dicke(WAND, 0.5);
    assert!(abgelehnt(&Plan::lesen(&geaendert.bild(), &lauf()).unwrap()));
    // Ein gesicherter Stand zu einem anderen Modell gibt nichts frei, bis er
    // abgeglichen ist. Danach gilt der neue Bezug.
    let daten = a.stand().unwrap();
    let mut b = platz(&geaendert);
    b.laden(&daten).unwrap();
    assert!(fachplaene(&b).err().unwrap().contains("abgleichen"));
    b.abgleichen(&geaendert.bild(), &lauf()).unwrap();
    let (eisen, holz) = fachplaene(&b).unwrap();
    assert_eq!(eisen.bezug.digest, geaendert.bild().digest);
    assert_eq!(holz.bezug.digest, geaendert.bild().digest);
}

/// Bewehrung und Holzwerk halten ein übergebenes Modell immer für gültig.
/// Nach jedem Abgleich müssen ihre Ansichten deshalb neu entstehen.
#[test]
fn abgleich_verwirft_die_geladenen_fachansichten() {
    let h = Haus::neu();
    for neu in [Haus::neu().mass(), Haus::neu().dicke(WAND, 0.5)] {
        let mut a = mit_fachakten(&h);
        let (eisen, holz) = fachplaene(&a).unwrap();
        a.app.module.eisen = Some(Box::new(bewehrung::Sicht::neu(eisen)));
        a.app.module.holz = Some(Box::new(holzwerk::Sicht::neu(holz)));
        a.abgleichen(&neu.bild(), &lauf()).unwrap();
        assert!(a.app.module.eisen.is_none() && a.app.module.holz.is_none());
    }
}

/// Ohne Bestätigung des Gesamtsystems liefert die Abfrage keine Stäbe.
#[test]
fn bewehrung_fuer_plan_nennt_den_rechenstand() {
    let h = Haus::neu();
    assert!(entworfen(&h).bewehrung().unwrap().is_none());
    let mut a = mit_fachakten(&h);
    let offen = |b: &bewehrung::Bewehrung| {
        b.hinweise
            .iter()
            .any(|h| h.text.contains("nicht bestätigt"))
    };
    let b = a.bewehrung().unwrap().unwrap();
    assert_eq!(b.lauf, a.app.stand.system.stand(&a.app.plan));
    assert!(!offen(&b));
    a.abgleichen(&Haus::neu().dicke(WAND, 0.5).bild(), &lauf())
        .unwrap();
    let b = a.bewehrung().unwrap().unwrap();
    assert!(b.staebe.is_empty() && offen(&b));
}
