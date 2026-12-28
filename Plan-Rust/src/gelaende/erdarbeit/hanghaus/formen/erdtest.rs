//! LAND-06, LAND-07 · Abnahmefälle für Baugrund und Baugrube. Alle Sollwerte
//! stammen aus den Prüfblättern `Test/LAND-06/Pruefblatt.md` und
//! `Test/LAND-07/Keller-Anbau.md`.
use super::{
    baugrube::{Art, Bauschritt, Seitenangabe, Vorgang},
    baugrund::{schnitt, Eintrag, Herkunft, Klasse},
    beispiel::{bohrungen, keller_und_anbau},
    dialog::Tool,
    erdauftrag::{BAUGRUBE, BAUGRUND},
    netztest::{standort, Tisch},
    *,
};
use crate::agent::fachauftraege::{probe, Anfrage, Fachauftrag};
use eframe::egui::{vec2, Context};
use serde_json::{json, Value};

const BOHRUNGEN: &str = include_str!("../../../../../Test/LAND-06/Grundstueck.csv");
const KELLER: &str = include_str!("../../../../../Test/LAND-07/Grundstueck.csv");

#[track_caller]
fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-5, "{ist} statt {soll}");
}
struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
}
impl Fall {
    fn neu(csv: &str, vorgaenge: &[Vorgang]) -> Self {
        let base = standort(csv, 100.);
        let forms = Forms::default();
        let s = Study::prepare(&base, &forms).unwrap();
        let mut f = Self { base, forms, s };
        for v in vorgaenge {
            f.tu(v).unwrap();
        }
        f
    }
    fn tu(&mut self, v: &Vorgang) -> R<String> {
        let (forms, s, text) = self.s.eintragen(&self.base, &self.forms, v)?;
        (self.forms, self.s) = (forms, s);
        Ok(text)
    }
    #[track_caller]
    fn fehler(&mut self, v: Vorgang, soll: &str) {
        let vorher = self.forms.clone();
        let e = self.tu(&v).unwrap_err();
        assert!(e.contains(soll), "{e}");
        assert_eq!(self.forms, vorher);
    }
    fn stock(&self) -> &Terrain {
        self.base.land.as_ref().unwrap()
    }
    fn an(&self, x: f64, y: f64) -> baugrund::Stelle {
        let tin = self.stock().triangulate().unwrap();
        self.s
            .boden_an(&self.forms, self.stock(), &tin, Pt::new(x, y))
            .unwrap()
    }
    fn schnitt(&self, a: usize, b: usize) -> baugrund::Schnitt {
        let tin = self.stock().triangulate().unwrap();
        schnitt(&self.forms, self.stock(), &tin, a, b).unwrap()
    }
    fn stoff(&self, phase: u8, name: &str) -> f64 {
        let b = self.s.bills.iter().find(|b| b.phase == phase).unwrap();
        b.materials
            .iter()
            .filter(|(s, _)| s == name)
            .map(|(_, m)| m)
            .sum()
    }
    fn offen(&self, teil: &str) -> bool {
        self.s.offen.iter().any(|t| t.contains(teil))
    }
}
fn grube(name: &str, [a, b, c, d]: [f64; 4], sohle: f64, phase: u8, rand: f64) -> Vorgang {
    Vorgang::Baugrube(Bauschritt::GrubeAnlegen {
        name: name.into(),
        bauwerk: vec![[a, b], [c, b], [c, d], [a, d]],
        arbeitsraum: rand,
        sohle,
        ausladung: 0.5,
        phase,
        seiten: vec![],
    })
}
fn tiefen(s: &baugrund::Stelle) -> Vec<f64> {
    s.schichten.iter().map(|t| t.2).collect()
}

#[test]
fn baugrund_zwei_bohrungen_mit_abweichenden_schichten() {
    let alle = bohrungen();
    let zwei = [&alle[..2], &alle[4..]].concat();
    let mut f = Fall::neu(BOHRUNGEN, &zwei);
    let q = f.schnitt(0, 1);
    nah(q.laenge, 12.);
    let hoehen = |i: usize| q.saeulen[i].schichten.iter().map(|t| t.2);
    // Oberkante Fels ist die Unterkante der zweiten Schicht.
    nah(hoehen(0).nth(1).unwrap(), 98.2);
    nah(hoehen(1).nth(1).unwrap(), 99.2);
    nah(hoehen(0).last().unwrap(), 94.5);
    nah(hoehen(1).last().unwrap(), 96.1);
    assert!(q.baender.is_empty());
    assert!(q.grund.as_ref().unwrap().contains("abweichende"));
    // Nur die Messungen vom selben Tag gehören zusammen.
    assert_eq!(q.saeulen[0].wasser.len(), 2);
    assert_eq!(q.spiegel.len(), 1);
    assert_eq!(q.spiegel[0].datum, "2026-12-10");
    nah(q.spiegel[0].z[0], 99.3);
    nah(q.spiegel[0].z[1], 99.5);
    // Zwischen den Bohrungen und außerhalb gibt es keine Bodenwerte.
    for (x, y) in [(16., 10.), (5., 5.), (30., 12.)] {
        let s = f.an(x, y);
        assert_eq!(s.herkunft, Herkunft::Unbekannt);
        assert!(s.schichten.is_empty() && s.wasser.is_empty() && s.genau.is_none());
        let text = format!("{:?}", s.zeilen(&f.forms));
        assert!(text.contains("nicht untersucht") && text.contains("hier nicht gemessen"));
    }
    let (i, d) = f.an(5., 5.).naechste.unwrap();
    assert_eq!(i, 0);
    nah(d, 50_f64.sqrt());
    // An der Bohrung steht die Messung samt Quelle und Unsicherheit.
    let s = f.an(10., 10.);
    assert_eq!(s.herkunft, Herkunft::Gemessen(0));
    assert_eq!(tiefen(&s), [0.3, 2.3, 6.]);
    assert_eq!((s.genau, s.wasser.len()), (Some(0.1), 2));
    // Der Aushub dazwischen bleibt vollständig ohne Material.
    f.tu(&grube("Schacht", [14., 8., 18., 12.], 99., 1, 0.))
        .unwrap();
    let b = &f.s.bills[0];
    nah(f.stoff(1, "Unbekannt"), b.volume);
    nah(b.klassen.lager[3], b.volume);
    assert!(f.offen("fehlen Bodenwerte") && f.offen("kein Grundwasserstand"));
    f.fehler(
        Vorgang::Baugrube(Bauschritt::MengenSetzen {
            phase: 1,
            klasse: Klasse::Boden,
            wiedereinbau: 0.,
            abfuhr: 1.,
        }),
        "Boden",
    );
}

#[test]
fn baugrund_abgeleitet_nur_bei_gleicher_folge() {
    let mut f = Fall::neu(BOHRUNGEN, &bohrungen());
    let q = f.schnitt(1, 2);
    assert!(q.grund.is_none() && q.genau == Some(0.2));
    let soll = [[101.4, 100.9], [100.9, 98.9], [98.9, 95.4]];
    for (band, soll) in q.baender.iter().zip(soll) {
        let ist = band.bei(6.).unwrap();
        nah(ist[0], soll[0]);
        nah(ist[1], soll[1]);
    }
    let s = f.an(28., 10.);
    assert!(matches!(s.herkunft, Herkunft::Abgeleitet(_)));
    for (ist, soll) in tiefen(&s).into_iter().zip([0.5, 2.5, 6.]) {
        nah(ist, soll);
    }
    assert_eq!(s.genau, Some(0.2));
    // Im Dreieck nennt B4 keine Unsicherheit, also bleibt sie offen.
    let s = f.an(28., 12.);
    nah(s.gelaende, 101.4);
    for (ist, soll) in tiefen(&s).into_iter().zip([0.6, 2.6, 6.1]) {
        nah(ist, soll);
    }
    assert!(s.genau.is_none() && s.wasser.is_empty());
    nah(f.s.soil.flaeche, 36.);
    let s = f.an(20., 12.);
    assert!(matches!(s.herkunft, Herkunft::Widerspruch(_)) && s.schichten.is_empty());
    assert!(f.offen("Bohrung 4 · Unsicherheit") && f.offen("Bohrung 3 · Grundwasser"));
    // Unbekannte Schichtnamen stuft das Programm nicht selbst ein.
    let mut neu = f.forms.clone();
    neu.bores[0].layers[1].0 = "Auffüllung".into();
    f.s = Study::prepare(&f.base, &neu).unwrap();
    f.forms = neu;
    assert!(f.offen("„Auffüllung“"));
    f.tu(&Vorgang::Baugrund(Eintrag::SchichtEinstufen {
        schicht: "Auffüllung".into(),
        klasse: Some(Klasse::Boden),
    }))
    .unwrap();
    assert!(!f.offen("„Auffüllung“"));
    // Ohne gültiges Datum entsteht keine Messung.
    f.fehler(
        Vorgang::Baugrund(Eintrag::WasserMessen {
            bohrung: 3,
            datum: "2026-02-30".into(),
            tiefe: 1.,
            ruhe: None,
            genau: None,
        }),
        "JJJJ-MM-TT",
    );
}

#[test]
fn baugrube_keller_und_anbau_ueberschneiden_sich() {
    let mut f = Fall::neu(KELLER, &keller_und_anbau());
    for (phase, name, soll) in [
        (1, "Fels", 113.573333),
        (1, "Kies", 245.553667),
        (1, "Oberboden", 50.793),
        (3, "Hinterfüllung", 18.12375),
        (3, "Kies", 42.84),
        (3, "Oberboden", 11.89125),
        (3, "Fels", 0.),
    ] {
        nah(f.stoff(phase, name), soll);
    }
    let soll = [
        (409.92, 0., [50.793, 185.553667, 0.073333, 0.]),
        (0., 169.92, [50.793, 15.633667, 0.073333, 0.]),
        (72.855, 0., [62.68425, 76.597417, 0.073333, 0.]),
        (0., 27.855, [62.68425, 56.597417, 0.073333, 0.]),
    ];
    assert_eq!(f.s.bills.len(), 4);
    for (b, (aushub, fuellung, lager)) in f.s.bills.iter().zip(soll) {
        nah(b.volume, aushub);
        nah(b.klassen.fuellung, fuellung);
        for (ist, soll) in b.klassen.lager.iter().zip(lager) {
            nah(*ist, soll);
        }
        nah(b.stored, lager.iter().sum());
    }
    nah(f.s.bills[3].klassen.fehlt, 2.855);
    // Fehlendes bleibt sichtbar, auch wenn die Mengen aufgehen.
    for teil in [
        "Phase 4 · Für",
        "Grube 1 · Standsicherheit der Böschung ungeprüft",
        "Grube 2 · Kante 4 steht senkrecht am Bauwerk",
        "Grube 1 · In der Sohle ist kein Grundwasserstand",
        "gefordertes Mindestmaß mit Quelle fehlt",
        "Eignung und Verdichtung",
    ] {
        assert!(f.offen(teil), "{teil}: {:#?}", f.s.offen);
    }
    // Arbeitsraum gegen ein gefordertes Maß.
    let mass = |mass| {
        Vorgang::Baugrube(Bauschritt::MindestmassSetzen {
            grube: 1,
            mass,
            quelle: "Vorgabe im Prüffall".into(),
        })
    };
    nah(f.forms.pit[0].arbeitsraum().unwrap().0, 0.6);
    f.tu(&mass(0.8)).unwrap();
    assert!(f.offen("statt 0,80 m"));
    f.tu(&mass(0.6)).unwrap();
    assert!(!f.offen("statt 0,"));
    // Belastete Fläche bis 1 m Tiefe.
    f.tu(&Vorgang::Baugrund(Eintrag::BelastungSetzen {
        flaeche: None,
        name: "Alter Tankplatz".into(),
        ring: vec![[10., 5.], [25., 5.], [25., 35.], [10., 35.]],
        von: 0.,
        bis: Some(1.),
        gutachten: "Synthetisches Gutachten U1".into(),
        datum: "2026-11-20".into(),
        genau: Some(1.),
        einstufung: String::new(),
    }))
    .unwrap();
    assert_eq!(f.s.bills[0].klassen.belastet.len(), 1);
    nah(f.s.bills[0].klassen.belastet[0].1, 80.186667);
    assert!(f.offen("Alter Tankplatz"));
    // Bleibt die Kellergrube offen, zählt die Überschneidung nur einmal.
    f.tu(&Vorgang::Baugrube(Bauschritt::HinterfuellungEntfernen {
        grube: 1,
    }))
    .unwrap();
    assert!(!f.forms.flows.contains_key(&2));
    nah(f.s.dig.as_ref().unwrap().volumes[1], 54.73125);
    nah(f.s.dig.as_ref().unwrap().volume, 464.65125);
    assert!(f.offen("Hinterfüllung nicht geplant") && f.offen("Grube 1 daneben offen"));
}

#[test]
fn baugrube_verbau_und_grenzfaelle() {
    let sohle = [20., 14., 28., 20.];
    let mut f = Fall::neu(KELLER, &[grube("Schacht", sohle, 98., 1, 0.)]);
    let verbau = |kante| {
        Vorgang::Baugrube(Bauschritt::SeiteSetzen {
            grube: 1,
            kante,
            art: Art::Verbau,
            text: "Trägerbohlwand".into(),
        })
    };
    f.tu(&verbau(1)).unwrap();
    let dig = f.s.dig.as_ref().unwrap();
    nah(dig.volume, 117.333333);
    nah(dig.verbau[0], 18.);
    for k in 2..=4 {
        f.tu(&verbau(k)).unwrap();
    }
    let dig = f.s.dig.as_ref().unwrap();
    nah(dig.volume, 96.);
    nah(dig.verbau[0], 56.);
    assert!(f.offen("nicht bemessen") && !f.offen("Böschung ungeprüft"));
    f.fehler(verbau(4), "ändert nichts");
    f.fehler(verbau(9), "Kante 9 gibt es nicht");
    let fuellen = |phase| {
        Vorgang::Baugrube(Bauschritt::HinterfuellungSetzen {
            grube: 1,
            phase,
            material: "Kies".into(),
            bis: None,
        })
    };
    f.fehler(fuellen(1), "nach dem Aushub");
    // Kanten behalten beim Teilen und Entfernen einer Ecke ihre Art.
    let mut p = f.forms.pit[0].clone();
    p.kante_teilen(1);
    assert_eq!(p.bau.as_ref().unwrap().seiten.len(), 5);
    p.ecke_entfernt(2);
    let mut kanten = p
        .bau
        .unwrap()
        .seiten
        .iter()
        .map(|s| s.kante)
        .collect::<Vec<_>>();
    kanten.sort();
    assert_eq!(kanten, [0, 1, 2, 3]);

    // Unter ein errichtetes Bauwerk greift kein späterer Aushub.
    let mut f = Fall::neu(KELLER, &keller_und_anbau());
    f.fehler(
        grube("Tiefer", [22., 16., 26., 20.], 96., 5, 0.5),
        "Unterfangung",
    );
    f.fehler(
        Vorgang::Baugrube(Bauschritt::MengenSetzen {
            phase: 1,
            klasse: Klasse::Fels,
            wiedereinbau: 0.,
            abfuhr: 113.6,
        }),
        "Für Fels sind",
    );
    f.fehler(
        Vorgang::Baugrube(Bauschritt::ZufuhrSetzen {
            phase: 7,
            menge: 1.,
        }),
        "weder Aushub noch Hinterfüllung",
    );
    f.fehler(
        Vorgang::Baugrube(Bauschritt::BauwerkSetzen {
            grube: 1,
            name: "Zu groß".into(),
            bauwerk: vec![[18., 14.], [30., 14.], [30., 22.], [18., 22.]],
        }),
        "nicht vollständig in der Sohle",
    );
}

#[test]
fn baugrube_mauer_mit_bauphase() {
    let mut f = Fall::neu(KELLER, &keller_und_anbau());
    f.forms.wall.push(Wall {
        a: Pt::new(18., 13.),
        b: Pt::new(28., 13.),
        ..Default::default()
    });
    f.s = Study::prepare(&f.base, &f.forms).unwrap();
    assert!(f.offen("Bauphase offen") && f.offen("unter dem Mauerfuß"));
    // Nach der Hinterfüllung steht die Mauer auf dem Endgelände.
    f.tu(&Vorgang::Baugrube(Bauschritt::MauerEinordnen {
        mauer: 1,
        phase: Some(4),
    }))
    .unwrap();
    assert!(!f.offen("Bauphase offen") && !f.offen("unter dem Mauerfuß"));
    assert!(f.offen("Stützmauer 1 · Standsicherheit nicht bemessen"));
}

fn plan(site: Site) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.book.site = site;
    p
}

#[test]
fn erdbau_speichern_und_ruecknahme() {
    for (csv, vorgaenge) in [(BOHRUNGEN, bohrungen()), (KELLER, keller_und_anbau())] {
        let f = Fall::neu(csv, &vorgaenge);
        let mut p = plan(f.base.clone());
        let vorher = p.book.site.clone();
        panel::Trial {
            uid: p.book.meta.uid.clone(),
            epoch: p.revision.epoch(),
            site: f.s.site.clone(),
        }
        .apply(&mut p)
        .unwrap();
        let path = std::env::temp_dir().join(format!(
            "kionov-erdbau-{}-{}.kplan",
            std::process::id(),
            vorgaenge.len()
        ));
        crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
        let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(geladen.site, f.s.site);
        let mut forms = geladen.site.forms();
        forms.reference = None;
        assert_eq!(forms, f.forms);
        let neu = Study::prepare(&geladen.site, &forms).unwrap();
        assert_eq!(neu.offen, f.s.offen);
        assert!(p.apply_step(false).unwrap());
        assert_eq!(p.book.site, vorher);
        assert!(p.apply_step(true).unwrap());
        assert_eq!(p.book.site, f.s.site);
        let blatt = Editor::new(&p).unwrap().record();
        assert!(blatt.contains("Noch offen") && blatt.contains("Fachprüfung offen"));
    }
}

#[test]
fn erdbau_alte_dateien_bleiben_gleich() {
    let text = serde_json::to_string(&Forms::stages()).unwrap();
    for feld in ["klassen", "lasten", "mehr", "bauphase", "\"bau\"", "posten"] {
        assert!(!text.contains(feld), "{feld}");
    }
    let alt: Forms = serde_json::from_str(&text).unwrap();
    assert_eq!(alt, Forms::stages());
    // Der ältere Wasserstand zählt als Messung vom Tag der Bohrung.
    let m = alt.bores[0].messungen();
    assert_eq!((m[0].datum.as_str(), m[0].tiefe), ("2026-12-14", 1.6));
}

#[test]
fn erdbau_agent_und_hand_mit_gleicher_wirkung() {
    let stand = |p: &Plan| p.book.site.clone();
    // Ein eigenes Projekt, in dem Bohrungen und Gruben schon gespeichert sind.
    let boden = Fall::neu(BOHRUNGEN, &bohrungen());
    let mut vorgaenge = keller_und_anbau();
    let ohne_anbau = vorgaenge.split_off(6);
    drop(ohne_anbau);
    let keller = Fall::neu(KELLER, &vorgaenge);
    let faelle: [(&'static Fachauftrag, &Fall, Value, Value, Vorgang); 2] = [
        (
            &BAUGRUND,
            &boden,
            json!({"vorgang": "wasser_messen", "bohrung": 3, "datum": "2026-12-10", "tiefe": 1.9, "ruhe": true}),
            json!({"vorgang": "wasser_messen", "bohrung": 9, "datum": "2026-12-10", "tiefe": 1.9}),
            Vorgang::Baugrund(Eintrag::WasserMessen {
                bohrung: 3,
                datum: "2026-12-10".into(),
                tiefe: 1.9,
                ruhe: Some(true),
                genau: None,
            }),
        ),
        (
            &BAUGRUBE,
            &keller,
            json!({"vorgang": "grube_anlegen", "name": "Anbau",
                "bauwerk": [[30.0, 15.0], [36.0, 15.0], [36.0, 20.0], [30.0, 20.0]],
                "arbeitsraum": 0.6, "sohle": 98.5, "ausladung": 0.5, "phase": 3,
                "seiten": [{"kante": 4, "art": "bauwerk"}]}),
            json!({"vorgang": "hinterfuellung_entfernen", "grube": 9}),
            Vorgang::Baugrube(Bauschritt::GrubeAnlegen {
                name: "Anbau".into(),
                bauwerk: vec![[30., 15.], [36., 15.], [36., 20.], [30., 20.]],
                arbeitsraum: 0.6,
                sohle: 98.5,
                ausladung: 0.5,
                phase: 3,
                seiten: vec![Seitenangabe {
                    kante: 4,
                    art: Art::Bauwerk,
                    text: String::new(),
                    arbeitsraum: None,
                }],
            }),
        ),
    ];
    for (fach, fall, gut, unbekannt, hand) in faelle {
        let mut p = plan(fall.s.site.clone());
        let v = probe::ablauf(
            &mut p,
            &probe::Fall {
                fach,
                gut: gut.clone(),
                unbekannt,
                stand,
            },
        );
        assert!(!v.unsicher.is_empty(), "{v:?}");
        (fach.ausfuehren)(&mut p, &gut.to_string()).unwrap();
        let mut forms = fall.s.site.forms();
        forms.reference = None;
        let s = Study::prepare(&fall.s.site, &forms).unwrap();
        let (_, neu, _) = s.eintragen(&fall.s.site, &forms, &hand).unwrap();
        assert_eq!(p.book.site, neu.site);
        assert!(p.apply_step(false).unwrap());
        assert_eq!(p.book.site, fall.s.site);
    }
    // Auch der volle Prüffall passt in eine Anfrage.
    let voll = Fall::neu(KELLER, &keller_und_anbau());
    let mut p = plan(voll.s.site.clone());
    for fach in [&BAUGRUND, &BAUGRUBE] {
        Anfrage::neu(&p, fach, "Prüfauftrag")
            .unwrap()
            .paket()
            .unwrap();
    }
    let bilanz = json!({"vorgang": "bilanz_abfragen"}).to_string();
    let v = (BAUGRUBE.vorschau)(&p, &bilanz).unwrap();
    assert!(v.auskunft && v.aenderungen.len() == 4, "{v:?}");
    assert!((BAUGRUBE.ausfuehren)(&mut p, &bilanz).is_err());

    // Auskünfte nennen offene Bereiche und ändern nichts.
    let mut p = plan(boden.s.site.clone());
    let frage = |p: &Plan, a: Value| (BAUGRUND.vorschau)(p, &a.to_string()).unwrap();
    let v = frage(&p, json!({"vorgang": "boden_abfragen", "x": 5.0, "y": 5.0}));
    let text = format!("{v:?}");
    assert!(v.auskunft && text.contains("nicht untersucht") && !text.contains("Kies"));
    let v = frage(
        &p,
        json!({"vorgang": "schnitt_abfragen", "von": 1, "bis": 2}),
    );
    assert!(v.unsicher[0].contains("abweichende"), "{v:?}");
    let v = frage(
        &p,
        json!({"vorgang": "schnitt_abfragen", "von": 2, "bis": 3}),
    );
    assert!(v.unsicher.is_empty() && format!("{v:?}").contains("± 0,20 m"));
    p.open_terrain_tools();
    // Eine offene Vorschau im Editor hat Vorrang.
    let ort = json!({"vorgang": "boden_abfragen", "x": 5.0, "y": 5.0}).to_string();
    let e = (BAUGRUND.vorschau)(&p, &ort).unwrap_err();
    assert!(e.contains("schließen"), "{e}");
}

#[test]
fn erdbau_bedienung_am_eigenen_projekt() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let base = Fall::neu(KELLER, &keller_und_anbau()[..4]).s.site;
        let mut t = Tisch::neu(base, size);
        let vorher = t.p.book.site.clone();
        t.waehle("Baugrube");
        t.waehle("Grube aus Bauwerk zeichnen");
        let ecken = [(20., 14.), (30., 14.), (30., 22.), (20., 22.)];
        for (i, (x, y)) in ecken.into_iter().enumerate() {
            let at = t.ort(x, y);
            t.klick(at);
            let v = t.e().drawing.as_mut().unwrap();
            assert_eq!(v.len(), i + 1, "{size:?}");
            assert!(v[i].dist(Pt::new(x, y)) < 0.05, "{size:?}");
            // Genaues Maß über die Eingabefelder der letzten Ecke.
            v[i] = Pt::new(x, y);
        }
        t.e().erdbau.eingaben("Keller", 0.6, 97.);
        t.waehle("Grube anlegen");
        assert_eq!(t.e().hint_text(), "", "{size:?}");
        nah(t.e().current.dig.as_ref().unwrap().volume, 409.92);
        t.waehle("Bauphasen");
        assert_eq!(t.e().phase, 1);
        t.waehle("Schichten");
        t.waehle("Bohrschnitt");
        assert!(t.e().erdbau.bohrschnitt);
        t.waehle("Rückgängig");
        assert!(t.e().params.pit.is_empty());
        t.waehle("Wiederholen");
        assert!(t.e().tool == Tool::Layers);
        t.waehle("Änderungen prüfen");
        t.waehle("Gelände übernehmen");
        assert!(t.p.land_tools.is_none(), "{size:?}");
        let danach = t.p.book.site.clone();
        assert!(t.p.apply_step(false).unwrap());
        assert_eq!(t.p.book.site, vorher);
        assert!(t.p.apply_step(true).unwrap());
        assert_eq!(t.p.book.site, danach);
    }
}
