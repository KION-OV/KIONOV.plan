//! LAND-05 · Abnahme am synthetischen Hang. Die Sollwerte sind von Hand
//! gerechnet, siehe `Test/LAND-05/Handrechnung.md`.
use super::{
    super::netztest::{nahe, standort, Tisch},
    vergleich::{mit_variante, Vergleich},
    vorgang::{Ecke, Vorgang},
    *,
};
use crate::agent::fachauftraege::probe;
use eframe::egui::{vec2, Context};
use netz::Eingriff;
use serde_json::json;

const CSV: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");

struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
}
impl Fall {
    fn neu(base: Site) -> Self {
        let mut forms = base.forms();
        forms.reference = None;
        let s = Study::prepare(&base, &forms).unwrap();
        Self { base, forms, s }
    }
    fn tu(&mut self, v: &[Vorgang]) -> R<()> {
        let (f, s, _) = self.s.koppeln_alle(&self.base, &self.forms, v)?;
        (self.forms, self.s) = (f, s);
        Ok(())
    }
    #[track_caller]
    fn fehler(&mut self, v: Vorgang, soll: &str) {
        let m = self.tu(&[v]).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
    }
    fn z(&self, code: &str) -> f64 {
        let n = self.s.surface.points.iter().find(|n| n.code == code);
        n.unwrap().z
    }
    fn auftrag(&self) -> f64 {
        self.s.site.masses().unwrap().fill
    }
    fn hang(&self) -> &Hang {
        self.forms.hang.as_ref().unwrap()
    }
}
fn setze(name: &str, art: Art, punkte: &[&str], bauteil: Option<f64>) -> Vorgang {
    Vorgang::AnschlussSetzen {
        name: name.into(),
        anschluss: art,
        punkte: punkte.iter().map(|c| Ecke::Punkt((*c).into())).collect(),
        bauteil,
        kopplung: None,
        gefaelle: None,
    }
}
fn anlegen() -> Vec<Vorgang> {
    vec![
        setze("Straße", Art::Strasse, &["S1", "S2"], None),
        setze("Eingang", Art::Eingang, &["H1", "H2"], Some(0.)),
        setze("Terrasse", Art::Terrasse, &["H4", "H3"], Some(-0.4)),
        Vorgang::UebergangSetzen {
            von: "Straße".into(),
            nach: "Eingang".into(),
            hoechstens: None,
        },
    ]
}
fn neue(name: &str) -> Vorgang {
    Vorgang::VarianteAnlegen {
        name: name.into(),
        vorlage: Some("Ausgang".into()),
    }
}
fn heben(folgen: Option<&[&str]>) -> Vorgang {
    Vorgang::EgHeben {
        variante: None,
        dz: 0.3,
        folgen: folgen.map(|v| v.iter().map(|n| (*n).into()).collect()),
    }
}
fn waehle(name: &str) -> Vorgang {
    Vorgang::VarianteWaehlen { name: name.into() }
}
fn zwei() -> Vec<Vorgang> {
    vec![
        neue("A"),
        heben(None),
        neue("B"),
        heben(Some(&["Eingang"])),
    ]
}
fn hanggrund() -> Site {
    standort(CSV, 100.64)
}

#[test]
fn hang_eingang_30_cm_hoeher_in_zwei_varianten() {
    let mut f = Fall::neu(hanggrund());
    let vorher = f.s.surface.clone();
    f.tu(&anlegen()).unwrap();
    assert_eq!(f.s.surface.points, vorher.points, "Koppeln ändert nichts");
    let lagen = &f.hang().variante().lagen;
    assert_eq!(lagen[0].kopplung, Kopplung::Unveraendert {});
    assert_eq!(lagen[1].kopplung, Kopplung::Haus { versatz: -0.04 });
    assert_eq!(lagen[2].kopplung, Kopplung::Haus { versatz: -0.44 });
    let n = f.s.neigungen().unwrap();
    nahe(n[0].laenge, 8.);
    nahe(n[0].prozent(), -5.);

    f.tu(&zwei()[..2]).unwrap();
    nahe(f.s.site.datum, 100.94);
    for (code, z) in [
        ("H1", 100.9),
        ("H2", 100.9),
        ("H3", 100.5),
        ("H4", 100.5),
        ("M", 100.95),
        ("S1", 101.),
    ] {
        nahe(f.z(code), z);
    }
    nahe(f.auftrag(), 83.2);
    nahe(f.s.neigungen().unwrap()[0].prozent(), -1.25);

    f.tu(&zwei()[2..]).unwrap();
    nahe(f.s.site.datum, 100.94);
    nahe(f.z("H3"), 100.2);
    nahe(f.auftrag(), 51.2);
    // Die Terrasse liegt jetzt 34 cm unter ihrem Belag bei EG − 0,40.
    let b = f.s.befunde().unwrap();
    assert_eq!(b[1].urteil().unwrap().0, "Absatz 4 cm zum Haus");
    assert_eq!(b[2].urteil().unwrap().0, "Absatz 34 cm zum Haus");
    nahe(b[2].bestand.unwrap(), 100.2);

    let [a, b] = ["A", "B"].map(|n| f.hang().variante_mit(n).unwrap());
    let q = Vergleich::neu(&f.base, &f.forms, [a, b]).unwrap();
    nahe(q.staende[0].mengen.fill, 83.2);
    nahe(q.staende[1].mengen.fill, 51.2);
    assert_eq!(q.flaechen.len(), 1, "{:?}", q.flaechen);
    nahe(q.flaechen[0].m2, 256.);
    nahe(q.flaechen[0].m3, 32.);
    nahe(q.flaechen[0].groesste, -0.3);
    nahe(q.gleich_m2, 24. * 24. - 256.);
    let geaendert = q.anschluesse().into_iter().filter(|z| z.geaendert);
    let geaendert = geaendert.map(|z| z.name).collect::<Vec<_>>();
    assert_eq!(geaendert, ["Terrasse"]);
    assert!(q.uebergaenge().iter().all(|z| !z.geaendert));
    // Der Bestand bleibt, das Ergebnis besteht die Projektprüfung.
    assert_eq!(f.s.site.land, f.base.land);
    f.s.site.validate().unwrap();
}

#[test]
fn hang_gesperrte_punkte_bleiben_stehen() {
    let mut f = Fall::neu(hanggrund());
    f.tu(&anlegen()).unwrap();
    f.tu(&[Vorgang::PunkteSperren {
        punkte: vec!["M".into()],
    }])
    .unwrap();
    f.tu(&zwei()).unwrap();
    f.tu(&[waehle("A")]).unwrap();
    nahe(f.z("M"), 100.8);
    nahe(f.auftrag(), 80.);
    let n = &f.s.neigungen().unwrap()[0];
    nahe(n.prozent(), -1.25);
    nahe(n.steilste, 5.);
    // Ein gesperrter Punkt am Eingang verhindert das Anheben.
    f.tu(&[waehle("Ausgang")]).unwrap();
    f.tu(&[Vorgang::PunkteSperren {
        punkte: vec!["H1".into()],
    }])
    .unwrap();
    let vorher = f.forms.clone();
    f.fehler(waehle("A"), "H1 ist auf 100,60 m gesperrt");
    assert_eq!(f.forms, vorher);
    f.fehler(
        Vorgang::PunkteSperren {
            punkte: vec!["S1".into()],
        },
        "Grundstücksgrenze",
    );
    // Auch die übrigen Werkzeuge lassen gekoppelte Punkte in Ruhe.
    for (punkt, soll) in [("M", "gesperrt"), ("H3", "Anschluss")] {
        let e = Eingriff::PunkteVersetzen {
            punkte: vec![punkt.into()],
            dx: 0.,
            dy: 0.,
            dz: 0.1,
        };
        let m = f.s.mit(&f.base, &f.forms, &e).err().unwrap();
        assert!(m.contains(soll), "{m}");
    }
}

#[test]
fn hang_grenzfaelle() {
    let mut f = Fall::neu(hanggrund());
    f.fehler(waehle("A"), "gibt es nicht");
    f.fehler(Vorgang::AnschluesseAufheben {}, "keine Anschlüsse");
    f.fehler(setze("Hof", Art::Hof, &["X9"], None), "X9");
    f.fehler(setze(" ", Art::Hof, &["H1"], None), "Namen");
    f.tu(&anlegen()).unwrap();
    // Die Straße liegt auf der Grenze und kann dem Haus nicht folgen.
    f.fehler(
        Vorgang::LageAendern {
            variante: None,
            anschluss: "Straße".into(),
            kopplung: Some(Kopplung::Haus { versatz: 0. }),
            gefaelle: None,
            dz: None,
        },
        "Grundstücksgrenze",
    );
    f.fehler(heben(Some(&["Straße"])), "nicht an das Haus gekoppelt");
    f.fehler(
        Vorgang::VarianteEntfernen {
            name: "Ausgang".into(),
        },
        "muss bleiben",
    );
    // Eine Fläche mit 2 % Gefälle: 8 m vom Haus liegt sie 16 cm tiefer.
    f.tu(&[Vorgang::AnschlussEntfernen {
        name: "Terrasse".into(),
    }])
    .unwrap();
    f.tu(&[Vorgang::AnschlussSetzen {
        name: "Terrasse".into(),
        anschluss: Art::Terrasse,
        punkte: ["H1", "H2", "H3", "H4"]
            .map(|c| Ecke::Punkt(c.into()))
            .to_vec(),
        bauteil: Some(0.),
        kopplung: Some(Kopplung::Haus { versatz: -0.04 }),
        gefaelle: Some(2.),
    }])
    .unwrap();
    nahe(f.z("H3"), 100.44);
    nahe(f.z("H4"), 100.44);
    // Beim Aufheben bleiben die Höhen als Versatz der Punkte stehen.
    let vorher = f.s.surface.points.clone();
    f.tu(&[Vorgang::AnschluesseAufheben {}]).unwrap();
    assert!(f.forms.hang.is_none());
    for (a, b) in vorher.iter().zip(&f.s.surface.points) {
        nahe(a.z, b.z);
    }
    // Ohne Anschlüsse steht nichts Neues in der Datei.
    let text = serde_json::to_string(&Forms::stages()).unwrap();
    assert!(!text.contains("\"hang\":"));
}

#[test]
fn hang_wohnhaus_h1() {
    let (_, b) = project().unwrap();
    let mut f = Fall::neu(b.site);
    let vorher = f.s.surface.points.clone();
    f.tu(&beispiel::anschluesse(None)).unwrap();
    for (a, b) in vorher.iter().zip(&f.s.surface.points) {
        assert!((a.z - b.z).abs() < 0.0011, "{} {} {}", a.code, a.z, b.z);
    }
    let prozent = |f: &Fall| {
        let v = f.s.neigungen().unwrap();
        [v[0].prozent(), v[1].prozent()]
    };
    let gleich = |a: [f64; 2], b: [f64; 2]| {
        for (a, b) in a.into_iter().zip(b) {
            assert!((a - b).abs() < 0.02, "{a} statt {b}");
        }
    };
    gleich(prozent(&f), [-12.375, -9.44]);
    f.tu(&beispiel::varianten()).unwrap();
    // Variante B: Gelände am Eingang bleibt, zwei Stufen zu 17 cm.
    nahe(f.s.site.datum, 640.3);
    gleich(prozent(&f), [-8.625, -9.44]);
    let absatz = |f: &Fall, name: &str| {
        let v = f.s.befunde().unwrap();
        let b = v.iter().find(|b| b.name == name).unwrap();
        b.absatz().unwrap()
    };
    for (name, soll) in [
        ("Hauseingang", 0.34),
        ("Terrasse", 0.34),
        ("Garagenhof", 0.04),
        ("Lichtschacht Nord", 0.38),
    ] {
        nahe(absatz(&f, name), soll);
    }
    let strasse = f.z("Z05");
    f.tu(&[waehle(beispiel::A)]).unwrap();
    gleich(prozent(&f), [-8.625, -6.94]);
    nahe(absatz(&f, "Hauseingang"), 0.04);
    nahe(absatz(&f, "Lichtschacht Nord"), 0.08);
    nahe(f.z("Z05"), strasse);
    assert_eq!(f.s.site.land, f.base.land);

    // Übernehmen, speichern, laden, weiterarbeiten, zurücknehmen.
    let mut p = Plan::new(&Default::default());
    p.book.site = f.base.clone();
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: f.s.site.clone(),
    }
    .apply(&mut p)
    .unwrap();
    let path =
        std::env::temp_dir().join(format!("kionov-hangvarianten-{}.kplan", std::process::id()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.site, f.s.site);
    let mut weiter = Fall::neu(geladen.site.clone());
    assert_eq!(weiter.forms, f.forms);
    weiter.tu(&[waehle("Ausgang")]).unwrap();
    nahe(weiter.s.site.datum, 640.);
    // Die EG-Höhe lässt sich nicht an der Variante vorbei ändern.
    let mut falsch = geladen.site;
    falsch.datum += 0.1;
    assert!(falsch.validate().unwrap_err().contains("Höhenvariante"));
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, f.base);
}

#[test]
fn hang_agent_und_hand_mit_gleicher_wirkung() {
    let schritte = json!([
        {"vorgang": "anschluss_setzen", "name": "Straße", "anschluss": "strasse", "punkte": ["S1", "S2"]},
        {"vorgang": "anschluss_setzen", "name": "Eingang", "anschluss": "eingang", "punkte": ["H1", [16.0, 8.0]], "bauteil": 0},
        {"vorgang": "anschluss_setzen", "name": "Terrasse", "anschluss": "terrasse", "punkte": ["H4", "H3"], "bauteil": -0.4},
        {"vorgang": "uebergang_setzen", "von": "Straße", "nach": "Eingang"},
        {"vorgang": "variante_anlegen", "name": "A", "vorlage": "Ausgang"},
        {"vorgang": "eg_heben", "dz": 0.3},
        {"vorgang": "variante_anlegen", "name": "B", "vorlage": "Ausgang"},
        {"vorgang": "eg_heben", "dz": 0.3, "folgen": ["Eingang"]},
    ]);
    let mut falsch = schritte.clone();
    falsch[7]["folgen"] = json!(["Balkon"]);
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.book.site = hanggrund();
    let fall = probe::Fall {
        fach: &fachauftrag::FACHAUFTRAG,
        gut: json!({"vorgaenge": schritte, "vergleich": ["A", "B"]}),
        unbekannt: json!({"vorgaenge": falsch}),
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut p, &fall);
    let hat = |v: &[crate::rahmen::agent::Zeile], a: &str, b: &str| {
        v.iter()
            .any(|z| z.vorher.as_deref() == Some(a) && z.nachher.as_deref() == Some(b))
    };
    assert!(hat(&v.aenderungen, "83,20 m³", "51,20 m³"), "{v:?}");
    assert!(
        v.aenderungen
            .iter()
            .any(|z| z.nachher.as_deref() == Some("tiefer · 256,00 m² · 32,00 m³ · bis 0,30 m")),
        "{v:?}"
    );
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &fall.gut.to_string()).unwrap();
    let mut hand = Fall::neu(hanggrund());
    hand.tu(&anlegen()).unwrap();
    hand.tu(&zwei()).unwrap();
    assert_eq!(p.book.site, hand.s.site);
    // Der Vergleich allein gibt nur Auskunft. Der Auszug passt in die Anfrage.
    let frage = json!({"vergleich": ["A", "B"]}).to_string();
    let v = (fachauftrag::FACHAUFTRAG.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft && hat(&v.aenderungen, "83,20 m³", "51,20 m³"));
    assert!((fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &frage).is_err());
    let (_, b) = project().unwrap();
    let mut h1 = Fall::neu(b.site);
    h1.tu(&beispiel::anschluesse(None)).unwrap();
    h1.tu(&beispiel::varianten()).unwrap();
    p.book.site = h1.s.site.clone();
    let f = &fachauftrag::FACHAUFTRAG;
    crate::agent::fachauftraege::Anfrage::neu(&p, f, "Hebe den Eingang um 30 cm.").unwrap();
    // Eine andere gewählte Variante rechnet wieder von derselben Grundlage.
    let a = Study::prepare(&h1.base, &mit_variante(&h1.forms, 0).unwrap()).unwrap();
    nahe(a.site.datum, 640.);
}

#[test]
fn hang_bedienung_am_einstieg() {
    let mut t = Tisch::neu(hanggrund(), vec2(1440., 900.));
    let vorher = t.p.book.site.clone();
    t.waehle("Lageplan");
    t.waehle("Anschlüsse");
    for (x, y) in [(8., 8.), (16., 8.)] {
        let at = t.ort(x, y);
        t.klick(at);
    }
    assert_eq!(t.e().hang.auswahl.len(), 2);
    t.waehle("Anschluss anlegen");
    assert!(t.e().params.hang.is_some(), "{}", t.e().netz.meldung);
    t.waehle("Höhe des EG ändern");
    let e = t.e();
    nahe(e.current.site.datum, 100.94);
    let z = e.current.surface.points.iter().find(|n| n.code == "H1");
    nahe(z.unwrap().z, 100.9);
    t.waehle("Änderungen prüfen");
    t.waehle("Gelände übernehmen");
    assert!(t.p.land_tools.is_none());
    nahe(t.p.book.site.datum, 100.94);
    // Ohne Übergang bleibt M stehen: 51,20 − 0,15 · 64 / 3.
    nahe(t.p.book.site.masses().unwrap().fill, 48.);
    assert_eq!(t.p.book.site.land, vorher.land);
    assert!(t.p.apply_step(false).unwrap());
    assert_eq!(t.p.book.site, vorher);
}
