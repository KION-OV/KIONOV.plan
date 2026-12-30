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
#[test]
fn kontrollnetz_am_referenzhaus() {
    let (d, b) = referenzhaus();
    let mut a = Annahmen::pruefwerte();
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
    let (_, neu) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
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
    assert!(v.werte.iter().all(|w| w.grob.is_finite() && w.fein.is_finite()));
    assert_ne!(v.stand, e.stand);
    assert!(e.faelle.iter().all(|f| f.stabilitaet.is_some() == (f.name == "G")));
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
    let bild = crate::modellkern::tragwerksabbild(&doc, &book).unwrap();
    let p = Gebaeude::lesen(&bild, &AtomicBool::new(false)).unwrap();
    let t = ableiten(&p, &Annahmen::pruefwerte(), &book.tragangaben).unwrap();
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
    let bild = crate::modellkern::tragwerksabbild(&doc, &book).unwrap();
    let p = Gebaeude::lesen(&bild, &AtomicBool::new(false)).unwrap();
    let t = ableiten(&p, &Annahmen::pruefwerte(), &book.tragangaben).unwrap();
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
    let e = rechnen(
        &doc,
        &book,
        &Annahmen::pruefwerte(),
        &AtomicBool::new(false),
    )
    .unwrap();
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
    let mut a = Annahmen::pruefwerte();
    assert!(a.luecken().is_empty());
    a.bettung = f64::NAN;
    assert_eq!(a.luecken(), ["Bettung"]);
}

#[test]
fn belegte_tragangabe_geht_vor_wanddicke() {
    let c = Context::default();
    let mut p = plan(&c);
    let a = Annahmen::pruefwerte();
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
    p.tragwerkslauf_starten(Annahmen::pruefwerte(), None)
        .unwrap();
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
    p.tragwerkslauf_starten(Annahmen::pruefwerte(), None)
        .unwrap();
    angeben(&mut p, &key, true);
    p.tragwerkslauf_abwarten().unwrap();
    assert!(p.tragwerkslauf.gerechnet());
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_none());
}

/// STR-11 übergibt auch freie Platten, Dachflächen und Kellerkästen. Der
/// Probelauf rechnet ohne sie und nennt jedes davon genau einmal.
#[test]
fn freie_baukoerper_stehen_als_nicht_enthalten() {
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
    let mut offen = abgleich(&doc, &book, &p).unwrap();
    offen.sort();
    assert_eq!(offen.len(), 4, "{offen:?}");
    for name in ["Bodenplatte Anbau", "Flachdach Anbau", "Kellerkasten Probe"] {
        assert!(offen.iter().any(|t| t == name), "{name} · {offen:?}");
    }
}

/// BIM-23: Die ständige Last steigt genau um die Eigenlast der Begrünung.
#[test]
fn gruendach_kommt_zur_dachauflast() {
    let (doc, mut book) = referenzhaus();
    let mut a = Annahmen::pruefwerte();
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
    // Eine offene Last steht unter „Nicht enthalten“.
    a.dach_mit_gruen = false;
    let fit = book.volumes.fit.as_mut().unwrap();
    fit.gruendaecher[0].felder[0].angaben.angaben.remove("nass");
    let offen = lauf(&book, &a);
    assert!((g(&offen) - g(&ohne)).abs() < 1e-6);
    assert!(offen.nicht_enthalten.contains(&"Begrünung auf Dach 1, Eigenlast offen".to_owned()), "{:?}", offen.nicht_enthalten);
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
    let e = lauf_in(&p, &Annahmen::pruefwerte()).unwrap_err();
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
    let e = lauf_in(&p, &Annahmen::pruefwerte()).unwrap();
    assert!(e.nicht_enthalten.contains(&"Flachdach Anbau".to_owned()));
    angeben(&mut p, &key, true);
    let e = lauf_in(&p, &Annahmen::pruefwerte()).unwrap_err();
    assert!(
        e.contains("Flachdach Anbau") && e.contains("tragend belegt"),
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
    let offen = abgleich(&doc, &book, &p).unwrap();
    assert_eq!(offen.len(), 4, "{offen:?}");
    assert!(offen.contains(&"Keller Probe".to_owned()));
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
            let r = Rect::from_min_size(t.pos, t.galley.size());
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
        false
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

    t.klick("Prüfannahmen einsetzen");
    assert!(!t.sieht("Es fehlen noch"));
    t.klick("Annahmen bestätigen und rechnen");
    t.p.tragwerkslauf_abwarten().unwrap();
    assert!(t.p.tragwerkslauf.reiter == Reiter::Ergebnis);
    for text in ["im Gleichgewicht", "141 Knoten", "Nicht enthalten"] {
        assert!(t.sieht(text), "{text}");
    }

    let revision = t.p.tragwerkslauf_revision();
    let e = t.p.tragwerkslauf.gueltig(revision).unwrap().clone();
    let (id, key) = tragende_wand(&t.p, &e);
    t.p.tragangabe_zeigen(&key).unwrap();
    t.p.tragwerkslauf.offen = false;
    assert_eq!(t.p.sel, Some(id));
    assert!(t.sieht("Rechenwert"));
    let weg = crate::ausbau::ansicht::komma(e.faelle[0].werte[&key].weg_mm, 2);
    assert!(t.rollen("Rechenwert", &format!("Weg {weg} mm")));

    angeben(&mut t.p, &key, true);
    assert!(t.rollen("Rechenwert", "Veraltet"));
    assert!(!t.sieht(&format!("Weg {weg} mm")));
    t.p.tragwerkslauf_oeffnen();
    assert!(t.sieht("Neu rechnen"));
}

/// Der Sprung zu einem Bauteil im anderen Geschoss ändert das Modell nicht.
#[test]
fn geschosswechsel_laesst_das_ergebnis_gueltig() {
    let c = Context::default();
    let mut p = plan(&c);
    p.tragwerkslauf_starten(Annahmen::pruefwerte(), None)
        .unwrap();
    p.tragwerkslauf_abwarten().unwrap();
    let anderes = usize::from(p.book.index() == 0);
    assert!(p.switch_floor(anderes));
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_some());
}
