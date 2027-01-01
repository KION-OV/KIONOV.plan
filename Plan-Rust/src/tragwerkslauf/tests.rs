//! STR-10 · Abnahme des Probelaufs. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/STR-10/Tragwerkskern.md
//!
//! Das Referenzhaus ist das Wohnhaus mit Anbau aus PLAN. `STRUCT.json` hält
//! das Ergebnis des unveränderten KIONOV.struct fest.
use super::annahmen::ableiten;
use super::fenster::Reiter;
use super::*;
use crate::app::Plan;
use crate::kern::Kind;
use crate::tragangaben::{self, Auftrag};
use eframe::egui::*;
use serde_json::Value;

const PROJEKT: &str = include_str!("../../Tragwerk/tests/referenzhaus/Projekt.json");
const STRUCT: &str = include_str!("../../Tragwerk/tests/referenzhaus/STRUCT.json");

pub(crate) fn referenzhaus() -> (Doc, Book) {
    let v: Value = serde_json::from_str(PROJEKT).unwrap();
    let bytes = |v: &Value| serde_json::to_vec(v).unwrap();
    let zahl = |v: &Value| v.as_u64().unwrap() as u32;
    let rows = v["rows"].as_object().unwrap().iter().map(|(token, r)| {
        let zeile = tragwerk::Zeile {
            floor: zahl(&r["floor"]),
            local: zahl(&r["local"]),
            class: r["class"].as_str().unwrap().into(),
            host: r["host"].as_str().map(Into::into),
            payload: bytes(&r["payload"]),
        };
        (token.clone(), zeile)
    });
    crate::modellkern::aus_tragwerksabbild(&tragwerk::Abbild {
        project: bytes(&v["project"]),
        rows: rows.collect(),
        nummer: 0,
        digest: String::new(),
        solar: vec![],
    })
    .unwrap()
}
fn vergleich() -> Annahmen {
    let (doc, book) = referenzhaus();
    let p = modell::lesen(&doc, &book, &Annahmen::default(), &AtomicBool::new(false)).unwrap();
    modell::probe(&p, true)
}
#[test]
fn kontrollnetz_am_referenzhaus() {
    let (d, b) = referenzhaus();
    let mut a = vergleich();
    a.kontrollnetz = true;
    a.knickfall = Some("G".into());
    a.imperfektion = Some(Box::new(lauf::Imperfektion {
        start_mm: [-2., 4.],
        lastfaktor: 1.,
        quelle: "Synthetische Messwerte".into(),
    }));
    let q = lauf::Netzauftrag {
        paare: 2,
        begruendung: "Prüfung der örtlichen Änderungen".into(),
        grenzen: lauf::Grenzen {
            relativ_prozent: 1.,
            kraft_kn: 0.01,
            moment_knm: 0.01,
            weg_mm: 0.001,
            kraft_kn_m: 0.01,
            moment_knm_m: 0.01,
            quelle: "Synthetische Prüfziele".into(),
        },
        ..Default::default()
    };
    q.pruefen(a.teilung).unwrap();
    a.folge = Some(Box::new(q));
    let mut p = plan(&Context::default());
    let mut version = p.book.clone();
    version.tragannahmen = Some(a.clone());
    p.try_commit_all(p.doc.clone(), version, false).unwrap();
    let (_, neu) =
        crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(neu.tragannahmen.as_ref(), Some(&a));
    p.history(false);
    assert!(p.book.tragannahmen.is_none());
    let e = rechnen(&d, &b, &a, &AtomicBool::new(false)).unwrap();
    let g = e.faelle.iter().find(|f| f.name == "G").unwrap();
    let v = g.vergleich.as_ref().unwrap();
    assert_eq!((e.knoten, v.knoten, v.gemeinsam), (141, 535, 141));
    let weg = v.werte.iter().find(|w| w.name == "|u|").unwrap();
    assert!((weg.grob - 4.30446068665).abs() < 1e-7);
    assert!((weg.fein - 4.87145078036).abs() < 1e-7);
    assert!(v
        .werte
        .iter()
        .all(|w| w.grob.is_finite() && w.fein.is_finite()));
    assert_ne!(v.stand, e.stand);
    assert!(e
        .faelle
        .iter()
        .all(|f| f.stabilitaet.is_some() == (f.name == "G")));
    // Regression aus dem separaten Lauf der STRUCT-Eingabe, keine fachliche Freigabe.
    let s = g.stabilitaet.as_ref().unwrap().as_ref().unwrap();
    assert!((s.faktor - 111.87368076).abs() < 1e-4 && s.rest < 1e-7);
    let probe = g.imperfektion.as_ref().unwrap().as_ref().unwrap();
    assert!((probe.gesamt_mm[0] + 2. / (1. - 1. / s.faktor)).abs() < 1e-10);
    assert_eq!(probe.zusatz_mm[1], -2. * probe.zusatz_mm[0]);
    let reihe = e.konvergenz.as_ref().unwrap();
    assert!(!reihe.erreicht && !reihe.stufen.is_empty());
    let text = fenster::pruefwerte::bericht(&e);
    assert!(text.contains("Konvergenz offen") && text.contains("Netzpaar 1"));
    assert!(text.contains("A · Anfang -2 mm") && text.contains("B · Anfang 4 mm"));
}

fn plan(c: &Context) -> Box<Plan> {
    let (doc, book) = referenzhaus();
    let mut p = Box::new(Plan::new(c));
    p.load_project(doc, book, "STR-10 Referenzhaus");
    p
}
fn lauf_in(p: &Plan, a: &Annahmen) -> R<Ergebnis> {
    rechnen(&p.doc, &p.book, a, &AtomicBool::new(false))
}
fn angeben(p: &mut Plan, key: &str, tragend: bool) {
    Auftrag::Angeben {
        teile: vec![key.into()],
        tragend,
        quelle: "Synthetische Prüfangabe".into(),
        stand: "24.12.2026".into(),
    }
    .ausfuehren(p)
    .unwrap();
}
/// Schlüssel der ersten Wand im aktiven Geschoss, die der Lauf als tragend führt.
fn tragende_wand(p: &Plan, e: &Ergebnis) -> (u32, String) {
    p.doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .map(|i| (i.id, tragangaben::wand(&p.book, i.id)))
        .find(|(_, k)| e.faelle[0].werte.contains_key(k))
        .expect("tragende Wand im Geschoss")
}

/// PLAN leitet aus Modell und Annahmen dasselbe Tragwerk ab wie der
/// Vergleichslauf in STRUCT, einschließlich der freien Ecken des Anbaus.
#[test]
fn eingabe_entspricht_struct() {
    let (doc, book) = referenzhaus();
    let p = modell::lesen(&doc, &book, &Annahmen::default(), &AtomicBool::new(false)).unwrap();
    let t = ableiten(&p, &vergleich(), &book.tragangaben).unwrap();
    let mut ist = serde_json::to_value(&t.system).unwrap();
    let mut soll = serde_json::from_str::<Value>(STRUCT).unwrap()["system"].take();
    // STR-14 · Vier freie Teile kennt der Vergleichslauf nicht. Sie dürfen
    // weder tragen noch Lasten bringen, alles andere bleibt gleich.
    let frei: Vec<&str> = p
        .teile
        .iter()
        .filter(|t| t.frei())
        .map(|t| t.token.as_str())
        .collect();
    assert_eq!(frei.len(), 4, "{frei:?}");
    for q in ist["lasten"].as_array().unwrap() {
        for feld in ["id", "quelle"] {
            assert!(!frei.contains(&q[feld].as_str().unwrap()), "{q}");
        }
    }
    let teile = ist["teile"].as_array_mut().unwrap();
    let vorher = teile.len();
    teile.retain(|t| {
        let ist_frei = frei.contains(&t["id"].as_str().unwrap());
        assert!(!ist_frei || t["rolle"] == "Nichttragend", "{t}");
        !ist_frei
    });
    assert_eq!(teile.len() + 4, vorher);
    // Belegtexte sowie Grenzwerte der Bettung gehen nicht in die lineare
    // Rechnung ein.
    for s in [&mut ist, &mut soll] {
        for t in s["teile"].as_array_mut().unwrap() {
            t.as_object_mut().unwrap().remove("grund");
            if let Some(b) = t.get_mut("bettung").and_then(Value::as_object_mut) {
                b.retain(|k, _| k == "ks" || k == "nur_druck");
            }
        }
    }
    for feld in ["teile", "lasten", "lager", "teilung", "hoehen"] {
        assert_eq!(ist[feld], soll[feld], "{feld}");
    }
    let ecken: Vec<[f64; 2]> = t.ecklager.iter().map(|o| [o[0], o[1]]).collect();
    assert_eq!(ecken, [[16., 2.], [16., 8.]]);
}

/// STR-18 · Tragwerk und PLAN haben denselben Ursprung. Nur deshalb darf ein
/// Fundament aus der Bemessung mit Lage und Sohle unverändert in den Plan.
#[test]
fn lage_und_hoehe_haben_denselben_ursprung() {
    use crate::baukoerper::gruendung::Base;
    let (doc, book) = referenzhaus();
    let p = modell::lesen(&doc, &book, &Annahmen::default(), &AtomicBool::new(false)).unwrap();
    let t = ableiten(&p, &vergleich(), &book.tragangaben).unwrap();
    let v = serde_json::to_value(&t.system).unwrap();
    let teil = |key: &str| -> &Value {
        let mut teile = v["teile"].as_array().unwrap().iter();
        teile.find(|t| t["id"] == key).expect(key)
    };
    // Eine leere Kontur steht nicht in der Ausgabe.
    let kontur = |key: &str| -> Vec<[f64; 3]> {
        let k = teil(key).get("kontur").cloned();
        k.map_or_else(Vec::new, |k| serde_json::from_value(k).unwrap())
    };
    let nah = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let haus = book.house.as_ref().unwrap();
    let mut schalen = 0;
    for i in 0..haus.levels.len() {
        // Das Tragwerk rechnet mit der Mitte der Rohplatte, PLAN nennt als
        // Bezug der Gründung ihre Unterseite.
        let d = Base::floor(&book, i).resolve(&book).unwrap();
        let platte = kontur(&book.identity.key(&format!("slab/{i}")));
        assert_eq!(platte.len(), d.perimeter.len());
        for (k, q) in platte.iter().zip(&d.perimeter) {
            assert!(nah(k[0], q.x) && nah(k[1], q.y), "Platte {i}");
            assert!(nah(k[2], d.z + d.thick / 2.), "Platte {i} · {}", k[2]);
        }
        let waende = haus.doc(&doc, i).items.iter();
        for w in waende.filter(|w| w.kind == Kind::Wall) {
            let auf_der_achse =
                |k: &[f64; 3]| [w.a, w.b].iter().any(|q| nah(k[0], q.x) && nah(k[1], q.y));
            // Genau die nichttragenden Wände haben keine Schale.
            let key = tragangaben::wand(&book, w.id);
            let ring = kontur(&key);
            let traegt = teil(&key)["rolle"] == "Tragend";
            assert_eq!(!ring.is_empty(), traegt, "Wand {}", w.id);
            assert!(ring.iter().all(auf_der_achse), "Wand {}", w.id);
            schalen += usize::from(!ring.is_empty());
        }
    }
    assert!(schalen > 0);
}

/// Größte Verschiebung je Bauteil, unabhängig aus den Knoten von STRUCT.
#[test]
fn werte_am_bauteil_stimmen_mit_struct_ueberein() {
    let (doc, book) = referenzhaus();
    let e = rechnen(&doc, &book, &vergleich(), &AtomicBool::new(false)).unwrap();
    let mut namen = e.nicht_enthalten.clone();
    namen.sort();
    assert_eq!(
        namen,
        [
            "Bodenplatte Anbau",
            "Flachdach Anbau",
            "Satteldach Haupthaus"
        ]
    );
    let r: Value = serde_json::from_str(STRUCT).unwrap();
    assert_eq!(e.knoten, r["punkte"].as_array().unwrap().len());
    assert_eq!(e.elemente, r["schalen"].as_array().unwrap().len());
    let namen: Vec<&str> = e.faelle.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(serde_json::json!(namen), r["faelle"]);
    for (i, w) in r["auszug"]
        .as_array()
        .unwrap()
        .iter()
        .zip(r["ergebnisse"].as_array().unwrap())
    {
        let fall = &e.faelle[i.as_u64().unwrap() as usize];
        let mut soll = BTreeMap::<&str, f64>::new();
        for s in r["schalen"].as_array().unwrap() {
            let m = soll.entry(s[2].as_str().unwrap()).or_default();
            for n in s[0].as_array().unwrap() {
                let u = &w["u"][n.as_u64().unwrap() as usize];
                let q: f64 = (0..3).map(|k| u[k].as_f64().unwrap().powi(2)).sum();
                *m = m.max(q.sqrt());
            }
        }
        assert_eq!(soll.len(), 25);
        assert_eq!(fall.werte.len(), 25);
        for (id, v) in soll {
            let ist = fall.werte[id].weg_mm;
            assert!((ist - v).abs() < 1e-9, "{} · {id} · {ist} / {v}", fall.name);
        }
        assert!((fall.last - w["last"][2].as_f64().unwrap()).abs() < 1e-6);
        assert!((fall.last + fall.reaktion).abs() < 1e-6);
    }
}

#[test]
fn ohne_vollstaendige_annahmen_keine_rechnung() {
    let c = Context::default();
    let mut p = plan(&c);
    let leer = Annahmen::default();
    assert!(leer.luecken().len() > 10);
    assert!(lauf_in(&p, &leer).unwrap_err().contains("E-Modul"));
    assert!(p.tragwerkslauf_starten(leer, None).is_err());
    assert!(!p.tragwerkslauf.laeuft());
    let mut a = vergleich();
    assert!(a.luecken().is_empty());
    a.bettung = f64::NAN;
    assert_eq!(a.luecken(), ["Bettung"]);
}

#[test]
fn belegte_tragangabe_geht_vor_wanddicke() {
    let c = Context::default();
    let mut p = plan(&c);
    let a = vergleich();
    let vorher = lauf_in(&p, &a).unwrap();
    // Eine dünne, bisher als Last geführte Wand wird belegt tragend.
    let key = p
        .doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .map(|i| tragangaben::wand(&p.book, i.id))
        .find(|k| !vorher.faelle[0].werte.contains_key(k))
        .expect("dünne Wand im Geschoss");
    assert!(vorher.ungeklaert.contains(&key));
    angeben(&mut p, &key, true);
    let nachher = lauf_in(&p, &a).unwrap();
    assert!(nachher.faelle[0].werte.contains_key(&key));
    assert!(!nachher.ungeklaert.contains(&key));
}

/// Regel 3: Nach einer Änderung an Modell oder Annahmen gilt kein Wert mehr.
#[test]
fn aenderung_macht_das_ergebnis_veraltet() {
    let c = Context::default();
    let mut p = plan(&c);
    let vorher = serde_json::to_value(&p.book).unwrap();
    p.tragwerkslauf_starten(vergleich(), None).unwrap();
    p.tragwerkslauf_abwarten().unwrap();
    // Der Lauf selbst verändert das Projekt nicht.
    assert_eq!(serde_json::to_value(&p.book).unwrap(), vorher);
    let r = p.tragwerkslauf_revision();
    let e = p.tragwerkslauf.gueltig(r).unwrap().clone();

    p.tragwerkslauf.annahmen.nutzlast = 3.;
    assert!(p.tragwerkslauf.gueltig(r).is_none());
    p.tragwerkslauf.annahmen.nutzlast = 2.;
    assert!(p.tragwerkslauf.gueltig(r).is_some());

    let (_, key) = tragende_wand(&p, &e);
    angeben(&mut p, &key, true);
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_none());
    assert!(p.tragwerkslauf.gerechnet());
}

/// Eine Änderung während der Rechnung entwertet auch das spätere Ergebnis.
#[test]
fn aenderung_waehrend_der_rechnung() {
    let c = Context::default();
    let mut p = plan(&c);
    let wand = p
        .doc
        .items
        .iter()
        .find(|i| i.kind == Kind::Wall)
        .unwrap()
        .id;
    let key = tragangaben::wand(&p.book, wand);
    p.tragwerkslauf_starten(vergleich(), None).unwrap();
    angeben(&mut p, &key, true);
    p.tragwerkslauf_abwarten().unwrap();
    assert!(p.tragwerkslauf.gerechnet());
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_none());
}

/// STR-11 übergibt auch freie Platten, Dachflächen und Kellerkästen.
/// Der Import ist vollständig. Ohne Rollen bleibt die Rechnung gesperrt.
#[test]
fn freie_baukoerper_brauchen_einen_ansatz() {
    use crate::baukoerper::{Body, Kind as Koerper};
    let (doc, mut book) = referenzhaus();
    let ring = book.volumes.bodies[0].ring.clone();
    let mut keller = Body::new(Koerper::Basement, ring, &book);
    keller.label = "Kellerkasten Probe".into();
    book.volumes.bodies.push(keller);
    let stop = AtomicBool::new(false);
    let bild = crate::modellkern::tragwerksabbild(&doc, &book).unwrap();
    let p = Gebaeude::lesen(&bild, &stop).unwrap();
    // Zwei Platten und zwei Dachflächen des Hauses, dazu der Kellerkasten.
    assert!(p.teile.iter().filter(|t| t.frei()).count() > 4);
    assert_eq!(p.teile.iter().filter(|t| !t.frei()).count(), 125);
    assert!(abgleich(&doc, &book, &p).unwrap().is_empty());
    let e = rechnen(&doc, &book, &vergleich(), &stop).unwrap_err();
    assert!(
        e.contains("Kellerkasten Probe") && e.contains("Tragfunktion"),
        "{e}"
    );
}

/// BIM-23: Die ständige Last steigt genau um die Eigenlast der Begrünung.
#[test]
fn gruendach_kommt_zur_dachauflast() {
    let (doc, mut book) = referenzhaus();
    let mut a = vergleich();
    let lauf = |book: &Book, a: &Annahmen| rechnen(&doc, book, a, &AtomicBool::new(false)).unwrap();
    let g = |e: &Ergebnis| -e.faelle.iter().find(|f| f.name == "G").unwrap().last;
    let ohne = lauf(&book, &a);
    assert!(ohne.begruenung.is_empty());
    crate::gruendach::tests::aufsetzen(&mut book);
    let mit = lauf(&book, &a);
    // 108,004 kN × 1,0002 von Hand, siehe Test/BIM-23/Gruendach.md.
    let zuwachs = g(&mit) - g(&ohne);
    assert!((zuwachs - 108.0256).abs() < 1e-3, "{zuwachs}");
    assert_eq!(mit.begruenung.len(), 1);
    assert_eq!(mit.annahmen, a, "Die Eingaben bleiben unverändert");
    // Enthält die Dachauflast die Begrünung schon, zählt sie nicht doppelt.
    a.dach_mit_gruen = true;
    let schon = lauf(&book, &a);
    assert!((g(&schon) - g(&ohne)).abs() < 1e-6 && schon.begruenung.is_empty());
    // Eine offene Last sperrt den vollständigen Lauf.
    a.dach_mit_gruen = false;
    let fit = book.volumes.fit.as_mut().unwrap();
    fit.gruendaecher[0].felder[0].angaben.angaben.remove("nass");
    let offen = rechnen(&doc, &book, &a, &AtomicBool::new(false)).unwrap_err();
    assert!(
        offen.contains("Begrünung auf Dach 1, Eigenlast offen"),
        "{offen}"
    );
}

/// Fehlt dem Kern ein tragendes Bauteil, gibt es kein Ergebnis ohne dieses.
#[test]
fn stuetzen_werden_nicht_uebergangen() {
    let c = Context::default();
    let mut p = plan(&c);
    crate::stuetze::Auftrag::Stuetzen {
        ebene: p.book.index(),
        typ: "S-STB30".into(),
        punkte: vec![crate::kern::Pt::new(4., 4.)],
        drehung: 0.,
    }
    .ausfuehren(&mut p)
    .unwrap();
    let e = lauf_in(&p, &vergleich()).unwrap_err();
    assert!(e.contains("Stütze"), "{e}");
}

/// STR-14 · Ein belegt tragendes freies Teil darf nicht aus der Rechnung fallen.
#[test]
fn belegt_tragende_freie_platte_wird_nicht_uebergangen() {
    let c = Context::default();
    let mut p = plan(&c);
    let koerper = &p.book.volumes.bodies;
    let platte = koerper
        .iter()
        .find(|k| k.label == "Flachdach Anbau")
        .unwrap();
    let key = format!("koerper/{}", platte.id);
    angeben(&mut p, &key, false);
    let e = lauf_in(&p, &vergleich()).unwrap();
    assert!(e.nicht_enthalten.contains(&"Flachdach Anbau".to_owned()));
    angeben(&mut p, &key, true);
    let e = lauf_in(&p, &vergleich()).unwrap_err();
    assert!(
        e.contains("Flachdach Anbau") && e.contains("Tragangabe"),
        "{e}"
    );
}

/// STR-14 · Auch einen Kellerkasten nennt das Ergebnis.
#[test]
fn kellerkasten_wird_als_fehlend_genannt() {
    let (doc, mut book) = referenzhaus();
    let bild = crate::modellkern::tragwerksabbild(&doc, &book).unwrap();
    let p = Gebaeude::lesen(&bild, &AtomicBool::new(false)).unwrap();
    let mut k = book.volumes.bodies[0].clone();
    k.id = "K-Probe".into();
    k.kind = crate::baukoerper::Kind::Basement;
    k.label = "Keller Probe".into();
    book.volumes.bodies.push(k);
    let offen = abgleich(&doc, &book, &p).unwrap_err();
    assert!(offen.contains("Keller Probe"), "{offen}");
}

struct Tisch {
    c: Context,
    p: Box<Plan>,
    zeit: f64,
}
impl Tisch {
    fn neu() -> Self {
        let c = Context::default();
        let p = plan(&c);
        Self { c, p, zeit: 0. }
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 0.1;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            time: Some(self.zeit),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    fn texte(&mut self) -> Vec<(String, Pos2)> {
        for _ in 0..4 {
            self.bild(vec![], Modifiers::NONE);
        }
        let out = self.bild(vec![], Modifiers::NONE);
        let sichtbar = out.shapes.iter().filter_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            // Bei rechtsbündigen Tabellenzellen liegt der Text links vom
            // Ankerpunkt. Den gesamten gesetzten Text auf Sichtbarkeit prüfen.
            let r = t.galley.rect.translate(t.pos.to_vec2());
            s.clip_rect
                .expand(1.)
                .contains_rect(r)
                .then(|| (t.galley.text().to_owned(), r.center()))
        });
        sichtbar.collect()
    }
    fn sieht(&mut self, teil: &str) -> bool {
        self.texte().iter().any(|(t, _)| t.contains(teil))
    }
    /// Rollt den Bereich unter `anker`, bis `teil` zu sehen ist.
    fn rollen(&mut self, anker: &str, teil: &str) -> bool {
        let Some((_, pos)) = self.texte().into_iter().find(|(t, _)| t == anker) else {
            return false;
        };
        for _ in 0..12 {
            if self.sieht(teil) {
                return true;
            }
            let rad = Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -60.),
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![Event::PointerMoved(pos), rad], Modifiers::NONE);
        }
        self.sieht(teil)
    }
    fn inspektor(&mut self, teil: &str) -> bool {
        self.sieht(teil)
            || [
                "Rechenwert",
                "Tragfunktion",
                "Folgen",
                "Preisbasis",
                "Wanddicke",
                "Höhe",
                "Länge",
            ]
            .iter()
            .any(|anker| self.rollen(anker, teil))
    }
    fn klick(&mut self, text: &str) {
        let pos = self
            .texte()
            .into_iter()
            .find(|(t, _)| t == text)
            .unwrap_or_else(|| panic!("Nicht sichtbar · {text}"))
            .1;
        self.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.bild(vec![], Modifiers::NONE);
    }
    fn taste(&mut self, key: Key, strg: bool) {
        let modifiers = Modifiers {
            ctrl: strg,
            command: strg,
            ..Default::default()
        };
        for pressed in [true, false] {
            let e = Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
            self.bild(vec![e], modifiers);
        }
    }
}

/// Der ganze Weg: suchen, Annahmen einsetzen, rechnen, Bauteil anklicken,
/// Wert in den Eigenschaften lesen, ändern und „Veraltet“ sehen.
#[test]
fn bedienung_vom_befehl_bis_zum_bauteil() {
    let mut t = Tisch::neu();
    t.bild(vec![], Modifiers::NONE);
    t.taste(Key::K, true);
    t.bild(
        vec![Event::Text("Tragwerk Probelauf".into())],
        Modifiers::NONE,
    );
    assert!(t.sieht("Tragwerk · Probelauf"));
    t.taste(Key::Enter, false);
    assert!(t.p.tragwerkslauf.offen);
    assert!(t.sieht(fenster::HINWEIS) && t.sieht("Es fehlen noch"));
    // Ohne Werte bleibt der Knopf ohne Wirkung.
    t.klick("Annahmen bestätigen und rechnen");
    assert!(!t.p.tragwerkslauf.laeuft() && !t.p.tragwerkslauf.gerechnet());

    t.klick("Historischer STRUCT-Vergleich");
    assert!(!t.sieht("Es fehlen noch"));
    t.klick("Annahmen bestätigen und rechnen");
    t.p.tragwerkslauf_abwarten().unwrap();
    assert!(t.p.tragwerkslauf.reiter == Reiter::Ergebnis);
    for text in ["im Gleichgewicht", "141 Knoten", "Nicht enthalten"] {
        assert!(t.sieht(text), "{text}");
    }

    t.klick("Lauf im Projekt speichern");
    let vorher = t.p.book.rechenarchiv.clone();
    assert!(vorher.enthaelt(beleg::FACH));
    t.klick("Laufarchiv");
    assert!(t.sieht("Fz in kN"));
    assert!(t.sieht("Rest"), "Spalte Rest fehlt · {:?}", t.texte());
    assert!(t.sieht("Nicht enthalten"));
    let sichtbar = t.texte();
    let e =
        t.p.tragwerkslauf
            .gueltig(t.p.tragwerkslauf_revision())
            .unwrap();
    for fall in &e.faelle {
        assert!(
            sichtbar.iter().any(|(s, _)| s == &fall.name),
            "Lastfall {} verdeckt",
            fall.name
        );
    }
    t.klick("My");
    assert!(t.sieht("My in kNm"));
    t.klick("Eingaben und Quellen");
    assert!(t.p.tragwerkslauf.reiter == Reiter::Archiv);
    assert!(t.p.book.rechenarchiv == vorher);
    t.klick("Bilanz und 3D");
    assert!(t.sieht("Gerechnetes FEM-Netz"));
    t.klick("Gerechnetes FEM-Netz mit Lagern und Verbindern");
    assert!(t.sieht("Verformung"));
    t.klick("Bodenplatte Anbau · Ausschluss");
    assert_eq!(
        t.p.tragwerkslauf.auswahl,
        format!("koerper/{}", t.p.book.volumes.bodies[0].id)
    );
    t.klick("Ergebnis");
    let revision = t.p.tragwerkslauf_revision();
    let e = t.p.tragwerkslauf.gueltig(revision).unwrap().clone();
    let (id, key) = tragende_wand(&t.p, &e);
    t.p.tragangabe_zeigen(&key).unwrap();
    t.p.tragwerkslauf.offen = false;
    assert_eq!(t.p.sel, Some(id));
    // Im Inspektor stehen die Werte unterhalb der Bauteilparameter.
    assert!(t.inspektor("Rechenwert"), "{:?}", t.texte());
    let weg = crate::ausbau::ansicht::komma(e.faelle[0].werte[&key].weg_mm, 2);
    assert!(t.rollen("Rechenwert", &format!("Weg {weg} mm")));

    angeben(&mut t.p, &key, true);
    assert!(t
        .p
        .tragwerkslauf
        .gueltig(t.p.tragwerkslauf_revision())
        .is_none());
    assert!(t.inspektor("Rechenwert · Veraltet"), "{:?}", t.texte());
    assert!(!t.sieht(&format!("Weg {weg} mm")));
    t.p.tragwerkslauf_oeffnen();
    assert!(t.sieht("Neu rechnen"));
    // Ein Blick in den Beleg reaktiviert den veralteten Lauf nicht.
    t.klick("Laufarchiv");
    t.klick("Eingaben und Quellen");
    assert!(t.p.book.rechenarchiv == vorher);
    assert!(t
        .p
        .tragwerkslauf
        .gueltig(t.p.tragwerkslauf_revision())
        .is_none());
}

/// Der Sprung zu einem Bauteil im anderen Geschoss ändert das Modell nicht.
#[test]
fn geschosswechsel_laesst_das_ergebnis_gueltig() {
    let c = Context::default();
    let mut p = plan(&c);
    p.tragwerkslauf_starten(vergleich(), None).unwrap();
    p.tragwerkslauf_abwarten().unwrap();
    let anderes = usize::from(p.book.index() == 0);
    assert!(p.switch_floor(anderes));
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_some());
}

/// Unveränderte Feldziele aus STR-03. Auswertung des vollständigen Modells
/// getrennt von der eingefrorenen STRUCT-Regression.
#[test]
fn gesamtmodell_und_ablage() -> R<()> {
    use lauf::flaechen::Funktion;
    let c = Context::default();
    let mut p = plan(&c);
    let (modell, _) = p.tragbild()?;
    let mut a = modell::probe(&modell, false);
    let id = format!("koerper/{}", p.book.volumes.bodies[0].id);
    assert_eq!(a.flaechen.len(), 4);
    assert!(a.flaechen.values().all(|d| d.funktion == Funktion::Schale));
    let leer = lauf_in(&p, &Annahmen::basiswerte()).unwrap_err();
    // Einzeln bestätigte Vorbelegung, kein zweiter Rechenweg.
    let mut entwurf = plan(&c);
    crate::agent::tragwerk::tests::annehmen(
        &mut entwurf,
        &id,
        "material",
        serde_json::json!("C30/37"),
    );
    let v = crate::agent::tragwerk::vorgaben(&entwurf.doc, &entwurf.book)
        .pop()
        .unwrap();
    let t = &modell.teile[modell.index(&id).unwrap()];
    let vor = Annahmen::basiswerte().vorbelegen(t, &v).unwrap();
    assert_eq!(vor.flaechen[&id].material, "C30/37");
    assert!(vor.flaechen[&id].quelle.contains("KI-Agent") && vor.vorbelegen(t, &v).is_none());
    assert!(lauf_in(&entwurf, &vor).is_err());
    assert!(Annahmen::basiswerte()
        .vorbelegen(t, &tragwerk::Vorgabe { gilt: false, ..v })
        .is_none());
    assert!(leer.contains(&id), "{leer}");
    assert!(p
        .tragwerkslauf_starten(Annahmen::basiswerte(), None)
        .unwrap_err()
        .contains(&id));
    assert!(!p.tragwerkslauf.laeuft());
    assert_eq!(p.tragwerkslauf.auswahl, id);
    let dach = a
        .flaechen
        .keys()
        .find(|k| k.contains("/first-"))
        .unwrap()
        .clone();
    let mut last = a.clone();
    let d = last.flaechen.get_mut(&dach).unwrap();
    d.funktion = Funktion::Last;
    d.arme.clear();
    d.einleitung = if dach.ends_with("plus") {
        [3., 5.]
    } else {
        [9., 5.]
    };
    let nur_last = lauf_in(&p, &last)?;
    assert!(!nur_last.faelle[0].werte.contains_key(&dach));
    a.kontrollnetz = true;
    a.knickfall = Some("G".into());
    a.folge = Some(Box::new(lauf::Netzauftrag {
        paare: 3,
        einheitlich: true,
        begruendung: "Vollständiges Referenzhaus mit Anbau und Satteldach".into(),
        grenzen: lauf::Grenzen {
            relativ_prozent: 1.,
            kraft_kn: 0.01,
            moment_knm: 0.01,
            weg_mm: 0.001,
            kraft_kn_m: 0.01,
            moment_knm_m: 0.01,
            quelle: "Synthetische Prüfziele STR-03".into(),
        },
        ..Default::default()
    }));
    p.tragwerkslauf_starten(a, None)?;
    p.tragwerkslauf_abwarten()?;
    let e = p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .ok_or("Ergebnis ungültig")?
        .clone();
    assert_eq!(e.faelle.len(), 12);
    assert!(e.ecklager.is_empty());
    assert_eq!(e.bilanz.len(), 4);
    e.protokoll.pruefe()?;
    assert_eq!(
        e.protokoll.eingaben[&dach].herkunft.objekt,
        modell.teile[modell.index(&dach).unwrap()].kennung()
    );
    let fach = beleg::fachwerte(&e.faelle, &e.bilanz);
    assert!((fach[&format!("G/{id}/last/Fz")].0 + 192.).abs() < 1e-7);
    assert_eq!(fach[&format!("G/{id}/last/Fz")].1, "kN");
    for f in &e.faelle {
        assert!((f.last + f.reaktion).abs() < 1e-6);
        for id in e.bilanz.keys() {
            assert!(f.werte.contains_key(id), "{id}");
        }
        let andere = nur_last.faelle.iter().find(|v| v.name == f.name).unwrap();
        assert!((f.last - andere.last).abs() < 1e-6, "{}", f.name);
    }
    // Grundriss mit einspringender Ecke, reale Fläche aus der Neigung.
    let gewicht_dach: f64 = e
        .bilanz
        .iter()
        .filter(|(k, _)| k.contains("/first-"))
        .map(|(_, b)| -b.lasten["G"][2])
        .sum();
    let soll = (12.6 * 8.6 - 4. * 2.) / 27_f64.to_radians().cos() * 0.24 * 25.;
    assert!((gewicht_dach - soll).abs() < 1e-6);
    let b = &e.bilanz[&id];
    assert!((b.lasten["G"][2] + 192.).abs() < 1e-7 && (b.lasten["Q"][2] + 48.).abs() < 1e-7);
    let g = &e.faelle.iter().find(|f| f.name == "G").unwrap();
    let alpha = g
        .stabilitaet
        .as_ref()
        .unwrap()
        .as_ref()
        .map_err(Clone::clone)?
        .faktor;
    println!(
        "Gesamtmodell {} Knoten, {} Elemente, G {:.8} kN, αcr {:.8}, Rest {:.2e}",
        e.knoten, e.elemente, g.last, alpha, e.restfehler
    );
    let max = g
        .wege_mm
        .iter()
        .map(|u| u.iter().map(|x| x * x).sum::<f64>().sqrt())
        .fold(0., f64::max);
    assert!((max - g.werte.values().map(|w| w.weg_mm).fold(0., f64::max)).abs() < 1e-9);
    let k = e.konvergenz.as_ref().unwrap();
    let formen = |s: &lauf::Stabilitaet| {
        s.formen
            .iter()
            .map(|v| (v.faktor, v.teile.clone(), v.ort_m, v.arbeit))
            .collect::<Vec<_>>()
    };
    println!(
        "{} · Basisformen {:?}",
        k.ende,
        formen(g.stabilitaet.as_ref().unwrap().as_ref().unwrap())
    );
    let flaechenwerte = |v: &lauf::Netzstufe| {
        // Flächenintegral über das ganze Bauteil. Die Differenz ist
        // RMS(alt − neu), nicht die Differenz der beiden RMS-Werte.
        for id in e.bilanz.keys() {
            let werte = v
                .felder
                .iter()
                .filter(|x| {
                    x.teil == *id
                        && x.fall == "G"
                        && matches!(x.groesse.as_str(), "uz" | "Mx" | "Qx")
                })
                .map(|x| (&x.groesse, x.rms))
                .collect::<Vec<_>>();
            println!("G · {id} · RMS alt, neu, Differenz der auffälligen Felder {werte:.6?}");
        }
    };
    let mut n = e.knoten;
    for v in &k.stufen {
        flaechenwerte(v);
        println!(
            "Netzschritt {} · Formzahl {:.2} · Winkel {:.3}° · Kanten {:.5?} m",
            v.grund, v.formzahl_max, v.kleinster_winkel_grad, v.kanten_m
        );
        println!(
            "{} Knoten, Feld {}/{}, offen {}, αcr {:?}, erste Spitze {:?}",
            v.knoten,
            v.feldueberschreitungen,
            v.feldpruefungen,
            v.unentschieden,
            v.stabilitaet.as_ref().map(|r| r.as_ref().map(|s| s.faktor)),
            v.spitzen.first()
        );
        let a = &v.abgleich;
        println!("Abgleich · Lager {:?} · Bettung {:?} · Arme {} · Nahtpunkte {:?} · Lasten {:?} · Reaktionen {:?} · Rest {:?} · Wege gemeinsam {:?} · neu {:?} · {} gemeinsame Orte · MAC {:?} · Zonen {:?}",a.lager,a.bettung_kn_m,a.arme,a.nahtpunkte,a.last_delta,a.lager_delta,a.rest,a.gemeinsam_xyz,a.neu_xyz,v.gemeinsam,v.mac,v.zonen);
        let n_max = v
            .abgleich
            .naehte_m
            .iter()
            .map(|v| (v.2[1] - v.2[0]).abs())
            .fold(0., f64::max);
        println!(
            "{} Bauteilpaare · maximale Änderung der gemeinsamen Länge {n_max:.3e} m",
            v.abgleich.naehte_m.len()
        );
        assert!(!v.abgleich.naehte_m.is_empty() && n_max < 1e-8);
        if let Some(Ok(s)) = &v.stabilitaet {
            println!("Formen {:?}", formen(s));
        }
        assert_eq!(
            v.zonen
                .iter()
                .flat_map(|z| z.values())
                .map(|x| x[0])
                .sum::<usize>(),
            v.feldpruefungen
        );
        assert_eq!(
            v.zonen
                .iter()
                .flat_map(|z| z.values())
                .map(|x| x[1])
                .sum::<usize>(),
            v.feldueberschreitungen
        );
        assert!(v.abgleich.last_delta.iter().all(|v| v.abs() < 1e-5));
        assert!(v.abgleich.lager_delta.iter().all(|v| v.abs() < 1e-5));
        assert!((v.abgleich.bettung_kn_m[0] - v.abgleich.bettung_kn_m[1]).abs() < 1e-5);
        assert!(v.knoten > n && v.durchgehend_feiner, "{:?}", v.offene);
        n = v.knoten;
        assert!(v.gemeinsam > 0 && !v.mac.is_empty());
        for j in 0..3 {
            assert_eq!(v.abgleich.gemeinsam_xyz[j][0], v.gemeinsam * e.faelle.len());
            assert!(v.abgleich.neu_xyz[j][0] > 0);
        }
        assert!(
            v.stabilitaet
                .as_ref()
                .unwrap()
                .as_ref()
                .map_err(Clone::clone)?
                .rest
                < 1e-7
        );
    }
    assert_eq!(k.stufen.len(), 3, "{}", k.ende);
    assert_eq!(
        k.erreicht,
        k.stufen.iter().rev().take(2).all(|v| v.in_folge > 0
            && v.feldpruefungen > 0
            && v.feldueberschreitungen == 0
            && v.unentschieden == 0
            && v.offene.is_empty()
            && v.ueberschritten == 0)
    );
    p.traglauf_ablegen(true)?;
    let datei = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!(
            "STR-14-{}-{}.kplan",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    crate::modellkern::save(&datei, &p.doc, &p.book, None).unwrap();
    let (doc, book, _) = crate::modellkern::load(&datei).unwrap();
    std::fs::remove_file(datei).unwrap();
    p.load_project(doc, book, "STR-14 Wiederöffnung");
    p.traglauf_laden()?;
    assert_eq!(
        &**p.tragwerkslauf.gueltig(p.tragwerkslauf_revision()).unwrap(),
        &*e
    );
    // Archivieren allein bestätigt weder die Konvergenz noch eine Freigabe.
    let vorher = p.book.rechenarchiv.clone();
    {
        let stand = crate::rechnung::Rechenstand::aus_projekt(&p.book, beleg::FACH)?;
        assert!(stand.ergebnisse.is_empty());
        assert!(stand.archiv.as_slice() == std::slice::from_ref(&e.protokoll));
        let lauf = &stand.archiv[0];
        assert!(lauf.freigabe.is_none());
        let g = e.faelle.iter().find(|f| f.name == "G").unwrap();
        let (kraft, einheit) = &lauf.werte["G/reaktion/Fz"];
        assert_eq!(einheit, "kN");
        assert!((kraft - g.reaktion).abs() < 1e-6);
        for u in ["kN/m", "kNm/m"] {
            assert!(lauf.werte.values().any(|(_, einheit)| einheit == u));
        }
    }
    p.traglauf_ablegen(true)?;
    assert!(p.book.rechenarchiv == vorher);
    let mut neu = p.book.clone();
    neu.volumes.bodies[0].label = "Unveränderte Bodenplatte".into();
    p.try_commit_all(p.doc.clone(), neu, false)?;
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_some());
    let mut neu = p.book.clone();
    let roof = neu
        .volumes
        .bodies
        .iter_mut()
        .find(|v| v.kind == crate::baukoerper::Kind::Roof)
        .unwrap();
    let key = roof.id.clone();
    roof.pitch += 1.;
    p.try_commit_all(p.doc.clone(), neu, false)?;
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_none());
    let grund = p.traglauf_laden().unwrap_err();
    assert!(grund.contains(&key), "{grund}");
    assert!(p.book.rechenarchiv == vorher);
    p.history(false);
    p.traglauf_laden()?;
    assert!(p.book.rechenarchiv == vorher);
    // Gleiches Haus und gleiche Ziele. Netzqualität und Formulierung
    // nacheinander ändern, damit die Effekte unterscheidbar bleiben.
    for (innen, integriert, linie) in [
        (false, true, false),
        (false, true, true),
        (false, false, false),
        (true, false, false),
        (true, true, true),
    ] {
        let mut alternativ = e.annahmen.clone();
        alternativ.knickfall = linie.then(|| "G".into());
        alternativ.integriert = integriert;
        if linie {
            // Im L-Grundriss stehen zwei Traufen und die kürzere
            // Rücksprungkante parallel zur globalen y-Achse.
            for d in alternativ
                .flaechen
                .values_mut()
                .filter(|v| !v.arme.is_empty())
            {
                let mut xy = std::mem::take(&mut d.arme);
                xy.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
                for gruppe in xy.chunk_by(|a, b| (a[0] - b[0]).abs() < 1e-8) {
                    assert_eq!(gruppe.len(), 2, "Traufe {gruppe:?}");
                    d.verbund.push([gruppe[0], gruppe[1]]);
                }
                d.quelle
                    .push_str(" Variante mit starrer durchgehender Trauflinie.");
            }
        }
        // Kombination der Maßnahmen zuletzt auf einem eigenständig
        // neu triangulierten, feineren Grundnetz prüfen.
        let h = if innen && linie { 1.5 } else { 3. };
        alternativ.zielweite = Some(h);
        alternativ.innenrotation = innen;
        // Dritte vollständige Halbierung des formverbesserten Netzes
        // mit dem ursprünglichen Element und beiden Anschlussvarianten.
        let paare = if innen || (integriert && !linie) {
            2
        } else {
            3
        };
        alternativ.folge.as_mut().unwrap().paare = paare;
        let variante = lauf_in(&p, &alternativ)?;
        assert!(variante.faelle.iter().all(|f| f.schub.is_empty() != innen));
        let reihe = variante.konvergenz.as_ref().unwrap();
        let gv = variante.faelle.iter().find(|f| f.name == "G").unwrap();
        println!("Zielweite {h} m · {} Knoten · innere Rotationen {innen} · integriert {integriert} · Traufe {linie} · {} · G {:.6} kNm · α {:?}", variante.knoten,reihe.ende,gv.arbeit.as_ref().unwrap().aussen/2.,gv.stabilitaet.as_ref().map(|r|r.as_ref().map(|s| (s.faktor,s.ort_m))));
        if linie {
            let kraft = gv.verbindungen.iter().map(|x| x.4[2]).sum::<f64>();
            assert!((kraft - gewicht_dach).abs() < 1e-5);
            println!("Traufe auf Dach · {kraft:.6} kN, Auflager {:?}", gv.boden);
        }
        if integriert {
            assert_eq!(gv.boden.len(), 2);
            assert!(
                (gv.boden.values().map(|q| q.kraft_kn).sum::<f64>() - gv.reaktion).abs() < 1e-5
            );
            assert!((gv.boden.values().map(|q| q.flaeche_m2).sum::<f64>() - 112.).abs() < 1e-6);
        }
        for v in &reihe.stufen {
            let [w1, w2] = &v.abgleich.arbeit["G"];
            let anteile = |w: &lauf::Arbeit| {
                std::array::from_fn::<_, 3, _>(|j| {
                    w.anteile.values().map(|x| x[j] / 2.).sum::<f64>()
                })
            };
            println!(
                "G · Membran/Biegung/Schub {:.6?} → {:.6?} kNm, Dach {:.6?}",
                anteile(w1),
                anteile(w2),
                w2.anteile[&dach].map(|x| x / 2.)
            );
            println!("G · Energie Schale {:.6} → {:.6}, Bettung {:.6} → {:.6} kNm, Rest {:.2e}, Linienarme {:?}, α {:?}, MAC {:?}",w1.schalen/2.,w2.schalen/2.,w1.federn/2.,w2.federn/2.,w2.rest(),v.abgleich.linienarme,v.stabilitaet.as_ref().map(|r|r.as_ref().map(|s|(s.faktor,s.ort_m))),v.mac);
            assert!(w2.rest().abs() < 1e-6 && w2.arme < 1e-8);
            if linie {
                assert!(v.abgleich.linienarme[1] > v.abgleich.linienarme[0]);
                assert!(v.abgleich.linienarme[0] >= 6 && v.abgleich.arme == 0);
                assert_eq!(v.abgleich.verbund_m.len(), 3);
                for i in 0..2 {
                    assert!(
                        (v.abgleich.verbund_m.iter().map(|a| a.3[i]).sum::<f64>() - 16.).abs()
                            < 1e-7
                    );
                }
            }
            println!("{} Knoten · Formzahl {:.2} · Winkel {:.3}° · Kanten {:.5?} m · {}/{} über Ziel · offen {} · Wege gemeinsam {:?} · neu {:?} · Zonen {:?}",v.knoten,v.formzahl_max,v.kleinster_winkel_grad,v.kanten_m,v.feldueberschreitungen,v.feldpruefungen,v.unentschieden,v.abgleich.gemeinsam_xyz,v.abgleich.neu_xyz,v.zonen);
            flaechenwerte(v);
            assert!(v.durchgehend_feiner && v.feldpruefungen > 0);
            assert!(v
                .abgleich
                .last_delta
                .iter()
                .chain(&v.abgleich.lager_delta)
                .all(|x| x.abs() < 1e-5));
            assert!(v
                .abgleich
                .naehte_m
                .iter()
                .all(|(_, _, l)| (l[1] - l[0]).abs() < 1e-8));
        }
        assert_eq!(reihe.stufen.len(), paare, "{}", reihe.ende);
        assert!(
            (variante.faelle.iter().find(|f| f.name == "G").unwrap().last - g.last).abs() < 1e-6
        );
    }
    Ok(())
}

#[test]
fn unterzug_und_stuetzen_im_gesamtmodell() -> R<()> {
    use crate::{
        gebaeude::{Floor, House, Plate},
        kern::Pt,
        stuetze::{Auftrag as Setzen, Kante},
    };
    use lauf::stab::{Eingabe, Ende};
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    let ring = vec![
        Pt::new(0., 0.),
        Pt::new(6., 0.),
        Pt::new(6., 4.),
        Pt::new(0., 4.),
    ];
    let h = House {
        datum: Default::default(),
        stairs: vec![],
        stair_log: vec![],
        active: 0,
        levels: vec![Floor {
            clear: 3.,
            plate: Plate::from_outline(ring.clone(), false),
            plan: Default::default(),
        }],
        roof: Plate::from_outline(ring.clone(), true),
    };
    p.load_project(
        Doc { items: vec![] },
        Book {
            house: Some(h),
            ..Default::default()
        },
        "Vier Stützen",
    );
    Setzen::Stuetzen {
        ebene: 0,
        typ: "S-STB30".into(),
        punkte: ring,
        drehung: 0.,
    }
    .ausfuehren(&mut p)?;
    for id in 1..=4 {
        Setzen::Hoehe {
            stuetze: id,
            unten: Kante::GESCHOSS,
            oben: Kante {
                versatz: -0.25,
                ..Kante::DECKE
            },
        }
        .ausfuehren(&mut p)?;
    }
    for y in [0., 4.] {
        Setzen::Traeger {
            ebene: 0,
            typ: "T-STB30-50".into(),
            a: Pt::new(0., y),
            b: Pt::new(6., y),
            unter_decke: 0.,
        }
        .ausfuehren(&mut p)?;
    }
    let (m, _) = p.tragbild()?;
    let grund = m.geschosse[0].platte.clone();
    let dach = m
        .teile
        .iter()
        .find(|t| t.art == "Dach")
        .unwrap()
        .token
        .clone();
    let material = Eingabe {
        quelle: "Synthetischer Rahmen mit Dachplatte".into(),
        material: "C30/37".into(),
        e_gpa: 33.,
        nu: 0.2,
        wichte: 25.,
        ..Default::default()
    };
    let mut a = Annahmen::basiswerte();
    for t in &m.teile {
        if t.art == "Stütze" {
            let traeger = m
                .teile
                .iter()
                .find(|v| v.art == "Träger" && v.a.y == t.a.y)
                .unwrap();
            a.staebe.insert(
                t.token.clone(),
                Eingabe {
                    enden: [
                        Ende::Arm(grund.clone()),
                        Ende::Knoten(traeger.token.clone()),
                    ],
                    ..material.clone()
                },
            );
        } else if t.art == "Träger" {
            a.staebe.insert(
                t.token.clone(),
                Eingabe {
                    enden: [Ende::Arm(dach.clone()), Ende::Arm(dach.clone())],
                    verbund: vec![(0.5, dach.clone())],
                    ..material.clone()
                },
            );
        }
    }
    // Derselbe Rahmen auf dem groben und dem verfeinerten Netz.
    for teilung in [1, 4] {
        a.teilung = teilung;
        a.kontrollnetz = true;
        let e = lauf_in(&p, &a)?;
        // Nur die Dachauflast um 6,5 kN/m² erhöhen. In der Differenz bleibt
        // ausschließlich die Last der Dachplatte, auch ohne Trägereigenlast.
        let mut zusatz = a.clone();
        zusatz.dach += 6.5;
        zusatz.kontrollnetz = false;
        let doppelt = lauf_in(&p, &zusatz)?;
        let g2 = doppelt.faelle.iter().find(|f| f.name == "G").unwrap();
        let g = e.faelle.iter().find(|f| f.name == "G").unwrap();
        let n = |ende: usize| {
            g.staebe
                .iter()
                .filter(|(k, _)| k.starts_with("stuetze/"))
                .map(|(_, v)| -v[if ende == 0 { 0 } else { v.len() - 1 }][ende].wert[0])
                .sum::<f64>()
        };
        // Dach 24 × (0,20 × 25 + 1,5), zwei Unterzüge 12 × 0,30 × 0,50 × 25.
        // Vier Stützen 4 × 2,75 × 0,09 × 25. Boden 24 × (0,22 × 25 + 2).
        println!(
            "Vier Stützen · Kopf {} Fuß {} Summe {} kN",
            n(1),
            n(0),
            g.reaktion
        );
        assert!((n(1) - 201.).abs() < 1e-6 && (n(0) - 225.75).abs() < 1e-6);
        assert!((g.reaktion - 405.75).abs() < 1e-6);
        assert_eq!(g.staebe.len(), 6);
        let mut buch = p.book.clone();
        assert!(e.protokoll.archivieren(&mut buch, beleg::FACH)?);
        let stand = crate::rechnung::Rechenstand::aus_projekt(&buch, beleg::FACH)?;
        assert!(stand.archiv.as_slice() == std::slice::from_ref(&e.protokoll));
        let fach = &stand.archiv[0].werte;
        assert!(fach.iter().any(|(id, (v, u))| id.starts_with("G/")
            && id.ends_with("/Qz")
            && u == "kN"
            && v.abs() > 1e-6));
        assert!(fach.iter().any(|(id, (v, u))| id.starts_with("G/")
            && id.ends_with("/My")
            && u == "kNm"
            && v.abs() > 1e-6));
        // Die Träger laufen in +X, lokal z zeigt nach oben. Am mittleren
        // Knoten greift nur der Verbinder an, keine weitere Stütze.
        let mut mitte = 0;
        for (id, ziel, ort, _, ende, bezug) in &g.verbindungen {
            if ziel != &dach || (ort[0] - 3.).abs() > 1e-8 {
                continue;
            }
            let stab = &g.staebe[id];
            let links = stab
                .iter()
                .find(|paar| paar[1].ort == *ort)
                .ok_or("Linkes Schnittufer fehlt")?;
            let rechts = stab
                .iter()
                .find(|paar| paar[0].ort == *ort)
                .ok_or("Rechtes Schnittufer fehlt")?;
            let sprung = links[1].wert[2] - rechts[0].wert[2];
            println!("{id} · Verbinder {ort:?} m · Fz {:.8} kN, Q links {:.8}, rechts {:.8}, Sprung {:.8} kN",ende[2],links[1].wert[2],rechts[0].wert[2],sprung);
            assert!(ende[2].abs() > 1e-6 && (ende[2] + bezug[2]).abs() < 1e-7);
            let (_, _, _, _, ende2, bezug2) = g2
                .verbindungen
                .iter()
                .find(|v| &v.0 == id && &v.1 == ziel && &v.2 == ort)
                .ok_or("Verbinder in Lastvariante fehlt")?;
            let platte = ende2[2] - ende[2];
            let l2 = g2.staebe[id]
                .iter()
                .find(|paar| paar[1].ort == *ort)
                .unwrap()[1]
                .wert[2];
            let r2 = g2.staebe[id]
                .iter()
                .find(|paar| paar[0].ort == *ort)
                .unwrap()[0]
                .wert[2];
            let lokal = l2 - r2 - sprung;
            println!("Teilung {teilung} · {id} · nur Platte {platte:.8} kN, Q-Sprung aus Platte {lokal:.8} kN, Knotenrest {:.3e} kN",lokal-platte);
            assert!(platte.abs() > 1e-6 && (lokal - platte).abs() < 1e-6);
            assert!((platte + bezug2[2] - bezug[2]).abs() < 1e-7);
            if teilung == 4 {
                assert!(platte < -1e-6, "Lastabgabe im Feld prüfen");
            }
            assert!((sprung - ende[2]).abs() < 1e-6);
            for paar in stab {
                let laenge = paar[1].ort[0] - paar[0].ort[0];
                assert!((paar[1].wert[2] - paar[0].wert[2] - 3.75 * laenge).abs() < 1e-6);
            }
            mitte += 1;
        }
        assert_eq!(mitte, 2);
        let summe: f64 = g
            .verbindungen
            .iter()
            .filter(|v| v.1 == dach)
            .map(|v| v.4[2])
            .sum();
        assert!((summe + 156.).abs() < 1e-6);
        for f in &e.faelle {
            assert!((f.last + f.reaktion).abs() < 1e-6);
            assert!(f.vergleich.as_ref().is_some_and(|v| v.knoten > e.knoten));
        }

        let nur_platte: f64 = g2
            .verbindungen
            .iter()
            .filter(|v| v.1 == dach)
            .map(|v| v.4[2])
            .sum::<f64>()
            - summe;
        assert!((nur_platte + 156.).abs() < 1e-6 && (g2.reaktion - g.reaktion - 156.).abs() < 1e-6);
    }

    // Alternative Ausführung ohne diskrete Dübel. Die Verbundlinie
    // überträgt an jeder Unterteilung, nicht nur in den drei Ankern.
    let mut linie = a.clone();
    linie.integriert = true;
    for d in linie.staebe.values_mut().filter(|d| !d.verbund.is_empty()) {
        d.verbund.clear();
        d.durchgehend = true;
    }
    let e = lauf_in(&p, &linie)?;
    let g = e.faelle.iter().find(|f| f.name == "G").unwrap();
    let w = g.arbeit.as_ref().unwrap();
    let fach = &e.protokoll.werte;
    for (name, wert, einheit) in [
        ("energie/staebe", 0.5 * w.staebe, "kNm"),
        ("energie/schalen", 0.5 * w.schalen, "kNm"),
        ("energie/federn", 0.5 * w.federn, "kNm"),
        ("arbeit/rest", w.rest(), "kNm"),
        ("arme/drehfehler", w.drehung_rad, "rad"),
    ] {
        assert_eq!(fach[&format!("G/{name}")], (wert, einheit.to_owned()));
    }
    assert_eq!(
        fach[&format!("G/{grund}/boden/flaeche")],
        (g.boden[&grund].flaeche_m2, "m²".into())
    );
    let traeger = g
        .verbindungen
        .iter()
        .filter(|v| v.1 == dach)
        .collect::<Vec<_>>();
    let fz = traeger.iter().map(|v| v.4[2]).sum::<f64>();
    println!(
        "Linienverbund · {} Anschlüsse, Dach {fz:.8} kN, Auflager {:.8} kN · {w:?}",
        traeger.len(),
        g.reaktion
    );
    assert_eq!(traeger.len(), 2 * (linie.teilung + 1));
    assert!((fz + 156.).abs() < 1e-6 && (g.reaktion - 405.75).abs() < 1e-6);
    assert_eq!(g.boden.len(), 1);
    assert!((g.boden[&grund].kraft_kn - g.reaktion).abs() < 1e-6);
    assert!(
        w.rest().abs() < 1e-8 && w.arme < 1e-9 && w.staebe > 0. && w.schalen > 0. && w.federn > 0.
    );
    let mut zusaetzlich = 0;
    for v in traeger
        .into_iter()
        .filter(|v| (v.2[0] - 1.5).abs() < 1e-8 || (v.2[0] - 4.5).abs() < 1e-8)
    {
        zusaetzlich += 1;
        let st = &g.staebe[&v.0];
        let l = st.iter().find(|q| q[1].ort == v.2).unwrap()[1].wert[2];
        let r = st.iter().find(|q| q[0].ort == v.2).unwrap()[0].wert[2];
        assert!((l - r - v.4[2]).abs() < 1e-6 && v.4[2].abs() > 1e-6);
    }
    assert_eq!(zusaetzlich, 4);
    // Im Referenzhaus liegt die idealisierte Achse des zusätzlichen Unterzugs
    // auf der Plattenmitte. Der Stab schneidet das Feld und endet an dessen Rand.
    let mut haus = plan(&c);
    let rein = lauf_in(&haus, &modell::probe(&haus.tragbild()?.0, false))?;
    let ix = haus.book.index();
    Setzen::Traeger {
        ebene: ix,
        typ: "T-STB30-50".into(),
        a: Pt::new(0., 5.),
        b: Pt::new(6., 5.),
        unter_decke: 0.,
    }
    .ausfuehren(&mut haus)?;
    let (p, _) = haus.tragbild()?;
    let mut a = modell::probe(&p, false);
    let t = p.teile.iter().find(|t| t.art == "Träger").unwrap();
    let z = p.geschosse[ix].oben;
    let ziel = p
        .teile
        .iter()
        .find(|t| {
            matches!(t.art.as_str(), "Decke" | "Dach")
                && t.fach
                    .kontur
                    .first()
                    .is_some_and(|q| (q[2] - z).abs() < 1e-7)
        })
        .unwrap()
        .token
        .clone();
    a.staebe.insert(
        t.token.clone(),
        Eingabe {
            versatz: [0., 0., z - t.fach.linie.unwrap()[0][2]],
            enden: [Ende::Knoten(ziel.clone()), Ende::Knoten(ziel)],
            gelenke: [true, false],
            q: [0., 0., -2.],
            ..material
        },
    );
    a.kontrollnetz = true;
    let r = lauf_in(&haus, &a)?;
    let f = r.faelle.iter().find(|v| v.name == "Q").unwrap();
    let v = &f.staebe[&t.token];
    let vorher = rein.faelle.iter().find(|f| f.name == "Q").unwrap();
    assert!((f.last - vorher.last + 12.).abs() < 1e-6);
    let vorher = rein.faelle.iter().find(|f| f.name == "G").unwrap();
    assert!(
        (r.faelle.iter().find(|f| f.name == "G").unwrap().last - vorher.last + 22.5).abs() < 1e-6
    );
    println!(
        "Mischmodell · {} Knoten, {} Stabelemente, Q {} kN, Rest {:.2e}",
        r.knoten,
        v.len(),
        f.last,
        r.restfehler
    );
    assert!(!v.is_empty() && v[0][0].wert[4].abs() < 1e-6 && v[0][0].wert[5].abs() < 1e-6);
    assert!(f.vergleich.as_ref().unwrap().knoten > r.knoten);
    Ok(())
}
