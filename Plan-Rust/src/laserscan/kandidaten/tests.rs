use super::super::{befund, lokal, Record, Scene};
use super::*;
use crate::{
    app::Plan,
    aufnahme::depot::Progress,
    kern::{Kind, Pt},
    stuetze::{Auftrag, Kante},
};
use aufmasskern::kandidaten::beispiel::{
    Szene, DREHUNG, HOEHE as RAUMHOEHE, ROHR, STUETZE, UNTERZUG, VERDECKT,
};
use eframe::egui::Context;
use std::{path::PathBuf, sync::OnceLock};

mod fachauftrag; // KI-10

const T: f64 = 0.008;
const TYP_STUETZE: &str = stuetze::STANDARD_STUETZE;
const TYP_TRAEGER: &str = stuetze::STANDARD_TRAEGER;
/// Die Suche läuft für alle Tests einmal über denselben künstlichen Scan.
fn funde() -> &'static [Kandidat] {
    static FUNDE: OnceLock<Vec<Kandidat>> = OnceLock::new();
    FUNDE.get_or_init(|| {
        let p = Szene::default().punkte();
        let f = aufmasskern::flaechen::detect(&p, T, 24, || Ok(())).unwrap();
        aufmasskern::kandidaten::suche(&p, &f, T, || Ok(()))
            .unwrap()
            .kandidaten
    })
}
struct Probe {
    p: Plan,
    path: PathBuf,
    scan: String,
    bezug: Frame,
}
/// Lage des Scans neben dem Beispielhaus. Der Messboden liegt auf dem EG.
fn lage(dz: f64) -> Frame {
    Frame::Local {
        at: [20., 5., dz - Szene::default().ursprung[2]],
        angle: 0.,
    }
}
fn projekt(tag: &str, bezug: Frame) -> Probe {
    projekt_mit(tag, bezug, befund::tragwerk(&Progress::default()).unwrap())
}
fn projekt_mit(tag: &str, bezug: Frame, mut scene: Scene) -> Probe {
    let mut d = crate::beispiel::haus();
    for i in d.items.iter_mut().filter(|i| i.kind == Kind::Wall) {
        i.height = RAUMHOEHE;
    }
    let b = Book {
        house: Some(crate::gebaeude::House::new(&d).unwrap()),
        ..Book::default()
    };
    let mut p = Plan::new(&Context::default());
    p.load_project(d, b, "Technikraum");
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Kandidaten-Pruefung")
        .join(format!("{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let path = home.join("Technikraum.kplan");
    p.save_to(&path, "kplan").unwrap();
    let pr = Progress::default();
    scene.frame = bezug.clone();
    let prep = lokal::prepare(&path, &p.book.media, &scene.originals(), "Technik", &pr).unwrap();
    let record: Record = scene.record().unwrap();
    let scan = record.reference.hash.clone();
    p.commit_scans(&Register::default(), record, prep).unwrap();
    Probe {
        p,
        path,
        scan,
        bezug,
    }
}
impl Probe {
    fn vormerken(&mut self) {
        Vorgang::Vormerken {
            scan: self.scan.clone(),
            bezug: self.bezug.clone(),
            toleranz: T,
            kandidaten: funde().to_vec(),
        }
        .ausfuehren(&mut self.p)
        .unwrap();
    }
    fn finde(&self, passt: impl Fn(&Kandidat) -> bool) -> Eintrag {
        self.p
            .book
            .kandidaten
            .eintraege
            .values()
            .find(|e| passt(&e.kandidat))
            .unwrap()
            .clone()
    }
    fn eintrag(&self, id: u32) -> &Eintrag {
        &self.p.book.kandidaten.eintraege[&id]
    }
}
fn eckig(k: &Kandidat) -> bool {
    k.klasse == Klasse::Stuetze && matches!(k.querschnitt, Querschnitt::Rechteck { .. })
}
fn verdeckt(k: &Kandidat) -> bool {
    k.klasse == Klasse::Leitung && k.angenommen() > 0.5
}
fn bestaetigen(kandidat: u32, typ: Option<&str>) -> Vorgang {
    Vorgang::Bestaetigen {
        kandidat,
        typ: typ.map(str::to_owned),
    }
}

/// Abnahme: Die bestätigte Stütze trägt den gemessenen Querschnitt, liegt an
/// der gemessenen Stelle und lässt sich sofort weiter ändern.
#[test]
fn bestaetigte_stuetze_ist_mit_gemessenem_querschnitt_aenderbar() {
    let mut q = projekt("Stuetze", lage(0.));
    q.vormerken();
    let e = q.finde(eckig);
    let vorher = q.p.book.clone();
    // Die Vorschau ändert nichts.
    let (_, vorschau, _) = bestaetigen(e.id, Some(TYP_STUETZE))
        .anwenden(&q.p.book)
        .unwrap();
    assert_eq!(q.p.book, vorher);
    let text = bestaetigen(e.id, Some(TYP_STUETZE))
        .ausfuehren(&mut q.p)
        .unwrap();
    assert_eq!(text, vorschau);
    let teil = Teil::Stuetze(1);
    assert_eq!(q.p.stuetze.gewaehlt, Some(teil));
    assert_eq!(
        q.eintrag(e.id).stand,
        Stand::Bestaetigt { teil: Some(teil) }
    );
    let s = q.p.book.tragwerk.stuetzen[&1].clone();
    let gemessen = bauquerschnitt(&e.kandidat);
    assert_eq!(s.querschnitt, gemessen);
    assert!((s.querschnitt.breite() - STUETZE[2]).abs() < 0.006);
    assert!((s.querschnitt.tiefe() - STUETZE[3]).abs() < 0.011);
    assert_eq!((s.unten, s.oben), (Kante::GESCHOSS, Kante::DECKE));
    let soll = q
        .bezug
        .plan(Szene::default().ort([STUETZE[0], STUETZE[1], 0.]))
        .unwrap();
    assert!(s.fuss.dist(Pt::new(soll[0], soll[1])) < 0.015);
    // Im Plan zeigt Y nach unten, die Drehung wechselt deshalb das Vorzeichen.
    let winkel = (s.drehung + DREHUNG + STUETZE[4]).rem_euclid(180.);
    assert!(winkel.min(180. - winkel) < 1.);
    assert_eq!(q.eintrag(e.id).abweichung(&q.p.book.tragwerk), None);

    let neu = stuetze::Querschnitt::Rechteck {
        breite: 0.35,
        tiefe: 0.25,
    };
    Auftrag::Querschnitt {
        teil,
        querschnitt: neu.clone(),
    }
    .ausfuehren(&mut q.p)
    .unwrap();
    assert_eq!(q.p.book.tragwerk.stuetzen[&1].querschnitt, neu);
    // Der Messbefund bleibt daneben unverändert lesbar.
    assert_eq!(q.eintrag(e.id).kandidat, e.kandidat);
    let hinweis = q.eintrag(e.id).abweichung(&q.p.book.tragwerk).unwrap();
    assert!(hinweis.contains("35 × 25 cm"), "{hinweis}");

    q.p.history(false);
    assert_eq!(q.p.book.tragwerk.stuetzen[&1].querschnitt, gemessen);
    // Bauteil und Bestätigung verschwinden gemeinsam in einem Schritt.
    q.p.history(false);
    assert!(q.p.book.tragwerk.stuetzen.is_empty());
    assert_eq!(q.eintrag(e.id).stand, Stand::Offen);
    q.p.history(true);
    assert_eq!(q.p.book.tragwerk.stuetzen[&1].querschnitt, gemessen);
}
/// Abnahme: Der verdeckte Teil bleibt nach Bestätigung, Speichern und Laden
/// eine Annahme.
#[test]
fn ueberdeckte_leitung_bleibt_annahme() {
    let mut q = projekt("Leitung", lage(0.));
    q.vormerken();
    let e = q.finde(verdeckt);
    let text = bestaetigen(e.id, None).ausfuehren(&mut q.p).unwrap();
    assert!(text.contains("bleiben Annahme"), "{text}");
    assert!(q.p.book.tragwerk.is_empty());
    let pruefe = |b: &Book| {
        let f = &b.kandidaten.eintraege[&e.id];
        assert_eq!(f.stand, Stand::Bestaetigt { teil: None });
        assert_eq!(f.kandidat, e.kandidat);
        let offen = f
            .kandidat
            .abschnitte
            .iter()
            .filter(|a| a.herkunft == Herkunft::Angenommen)
            .collect::<Vec<_>>();
        assert_eq!(offen.len(), 1);
        assert_eq!(offen[0].punkte, 0);
        let szene = Szene::default();
        let [von, bis] = [offen[0].von, offen[0].bis].map(|p| szene.raum(p));
        assert!((von[0] - VERDECKT[0]).abs() < 0.03 && (bis[0] - VERDECKT[1]).abs() < 0.03);
        assert!((von[2] - ROHR[1]).abs() < 0.01);
    };
    pruefe(&q.p.book);
    q.p.save_to(&q.path, "kplan").unwrap();
    let (_, b, _) = crate::modellkern::load(&q.path).unwrap();
    pruefe(&b);
    // Eine von Hand geänderte Datei darf die Annahme nicht umdeuten.
    let mut falsch = b.kandidaten.clone();
    let k = &mut falsch.eintraege.get_mut(&e.id).unwrap().kandidat;
    for a in &mut k.abschnitte {
        a.herkunft = Herkunft::Gemessen;
    }
    assert!(falsch.pruefe(&b.scans).is_err());

    // Nach der Bestandsbestätigung explizit nur die sichtbaren Stücke übergeben.
    Vorgang::Oeffnen { kandidat: e.id }
        .ausfuehren(&mut q.p)
        .unwrap();
    let v = Vorgang::Uebernehmen {
        kandidat: e.id,
        angabe: Angabe::Leitung {
            medium: crate::netze::Service::Heat,
            strang: 4,
            dn: 25,
            aussen_mm: 28.,
            umkehren: false,
        },
    };
    v.ausfuehren(&mut q.p).unwrap();
    let netz = crate::netze::installation::netzbild(&q.p.doc, &q.p.book);
    assert_eq!(netz.strecken.len(), 2);
    assert_eq!(netz.punkte.len(), 4);
    let laenge = netz.strecken.values().map(|s| s.laenge).sum::<f64>();
    assert!((laenge - e.kandidat.laenge() + e.kandidat.angenommen()).abs() < 1e-6);
    q.p.save_to(&q.path, "kplan").unwrap();
    let (_, b, _) = crate::modellkern::load(&q.path).unwrap();
    assert_eq!(q.p.book.network, b.network);
    assert!(b.kandidaten.eintraege[&e.id]
        .ziel
        .as_ref()
        .unwrap()
        .vorhanden(&b));
    assert!(v.ausfuehren(&mut q.p).is_err());
    q.p.history(false);
    assert!(q.p.book.network.is_empty());
    assert_eq!(q.eintrag(e.id).stand, Stand::Offen);
}
#[test]
fn unterzug_wird_traeger_mit_gemessener_hoehe() {
    let mut q = projekt("Unterzug", lage(0.));
    q.vormerken();
    let e = q.finde(|k| k.klasse == Klasse::Unterzug);
    bestaetigen(e.id, Some(TYP_TRAEGER))
        .ausfuehren(&mut q.p)
        .unwrap();
    let t = &q.p.book.tragwerk.traeger[&1];
    assert_eq!(t.unter_decke, 0.);
    assert!((t.querschnitt.breite() - (UNTERZUG[1] - UNTERZUG[0])).abs() < 0.006);
    assert!((t.querschnitt.tiefe() - UNTERZUG[2]).abs() < 0.006);
    assert!((t.laenge() - 6.).abs() < 0.05);
    assert_eq!((t.von, t.bis), (None, None));
}
#[test]
fn fehlender_typ_falsches_geschoss_und_offene_lage() {
    let mut q = projekt("Typ", lage(0.));
    q.vormerken();
    let e = q.finde(eckig);
    let rohr = q.finde(verdeckt);
    let fehler = |v: Vorgang, b: &Book| v.anwenden(b).unwrap_err();
    assert!(fehler(bestaetigen(e.id, None), &q.p.book).contains("Baustoff"));
    // Ein Trägertyp passt nicht zur Stütze.
    fehler(bestaetigen(e.id, Some(TYP_TRAEGER)), &q.p.book);
    fehler(bestaetigen(rohr.id, Some(TYP_STUETZE)), &q.p.book);
    fehler(bestaetigen(9999, None), &q.p.book);

    // 20 mm Abweichung der Höhe sind zulässig, 50 mm nicht.
    let mut hoch = projekt("Hoehe", lage(0.05));
    hoch.vormerken();
    let v = bestaetigen(hoch.finde(eckig).id, Some(TYP_STUETZE));
    assert!(fehler(v, &hoch.p.book).contains("+50 mm"));

    // Ohne Lage im Plan entsteht kein Bauteil. Die Leitung bleibt prüfbar.
    let mut frei = projekt("Station", Frame::Station);
    frei.vormerken();
    let v = bestaetigen(frei.finde(eckig).id, Some(TYP_STUETZE));
    assert!(fehler(v, &frei.p.book).contains("Lage des Scans"));
    bestaetigen(frei.finde(verdeckt).id, None)
        .ausfuehren(&mut frei.p)
        .unwrap();
}
#[test]
fn verwerfen_oeffnen_und_doppelt_vormerken() {
    let mut q = projekt("Stand", lage(0.));
    q.vormerken();
    let nochmal = Vorgang::Vormerken {
        scan: q.scan.clone(),
        bezug: q.bezug.clone(),
        toleranz: T,
        kandidaten: funde().to_vec(),
    };
    assert!(nochmal.anwenden(&q.p.book).is_err());
    assert!(unbekannt(&q.p.book, &q.scan, funde()).is_empty());
    let fremd = Vorgang::Vormerken {
        scan: "0".repeat(64),
        bezug: q.bezug.clone(),
        toleranz: T,
        kandidaten: funde().to_vec(),
    };
    assert!(fremd.anwenden(&q.p.book).is_err());

    let e = q.finde(eckig);
    let weg = |grund: &str| Vorgang::Verwerfen {
        kandidat: e.id,
        grund: grund.into(),
    };
    assert!(weg("  ").anwenden(&q.p.book).is_err());
    weg("Schacht").ausfuehren(&mut q.p).unwrap();
    assert!(bestaetigen(e.id, Some(TYP_STUETZE))
        .anwenden(&q.p.book)
        .is_err());
    let auf = Vorgang::Oeffnen { kandidat: e.id };
    auf.ausfuehren(&mut q.p).unwrap();
    assert!(auf.anwenden(&q.p.book).is_err());
    bestaetigen(e.id, Some(TYP_STUETZE))
        .ausfuehren(&mut q.p)
        .unwrap();
    // Solange die Stütze steht, gehört der Kandidat zu ihr.
    assert!(auf.anwenden(&q.p.book).is_err());
    Auftrag::Entfernen {
        teil: Teil::Stuetze(1),
    }
    .ausfuehren(&mut q.p)
    .unwrap();
    auf.ausfuehren(&mut q.p).unwrap();
    assert_eq!(q.eintrag(e.id).stand, Stand::Offen);
}
#[test]
fn alte_projekte_und_agentenauftrag() {
    let text = serde_json::to_string(&Book::default()).unwrap();
    assert!(!text.contains("kandidaten"));
    let b: Book = serde_json::from_str(&text).unwrap();
    assert!(b.kandidaten.is_empty());

    let v = Vorgang::aus_json(r#"{"vorgang":"bestaetigen","kandidat":3,"typ":"S-STB30"}"#);
    assert_eq!(v.unwrap(), bestaetigen(3, Some(TYP_STUETZE)));
    let erfunden = Vorgang::Vormerken {
        scan: "0".repeat(64),
        bezug: Frame::Station,
        toleranz: T,
        kandidaten: funde().to_vec(),
    };
    let text = serde_json::to_string(&erfunden).unwrap();
    assert!(Vorgang::aus_json(&text).unwrap_err().contains("Suche"));
}
/// Der Scan in der Ansicht ist ausgedünnt. Die Abnahmefälle müssen auch dort
/// noch gefunden werden.
#[test]
fn ausgeduennter_scan_zeigt_dieselben_bauteile() {
    let pr = Progress::default();
    let scene = befund::tragwerk(&pr).unwrap();
    let punkte = &scene.base.as_ref().unwrap().points;
    assert!(punkte.len() <= super::super::BUDGET);
    let f = aufmasskern::flaechen::detect(punkte, T, 24, || pr.check()).unwrap();
    let b = aufmasskern::kandidaten::suche(punkte, &f, T, || pr.check()).unwrap();
    let zahl = |klasse| b.kandidaten.iter().filter(|k| k.klasse == klasse).count();
    assert_eq!(zahl(Klasse::Stuetze), 2);
    assert_eq!(zahl(Klasse::Unterzug), 1);
    assert!(b.kandidaten.iter().any(verdeckt));
}

#[test]
fn messflaechen_im_wohnhaus() -> Result<()> {
    use aufmasskern::wolke::Point;
    let h = crate::gebaeude::House::new(&crate::beispiel::haus())?;
    let mut punkte = vec![];
    let mut flaechen = vec![];
    let mut feld = |o: [f64; 3], u: [f64; 3], v: [f64; 3]| -> Result<()> {
        let start = punkte.len();
        let nx = if v[2] > 0. {
            (24. * u[0] / v[2]).round() as u64
        } else {
            12
        };
        for i in 0..=nx {
            for j in 0..=24 {
                let xyz = std::array::from_fn(|k| {
                    o[k] + u[k] * i as f64 / nx as f64 + v[k] * j as f64 / 24.
                });
                punkte.push(Point {
                    row: punkte.len() as u64 + 1,
                    xyz,
                    rgb: None,
                    scan: 0,
                });
            }
        }
        let n = start as u64 + 1;
        flaechen.push(
            aufmasskern::flaechen::from_three(&punkte[start..], [n, n + 24, n + 25 * nx], T)
                .map_err(|t| format!("Feld {o:?} · {t}"))?,
        );
        Ok(())
    };
    let dz = (RAUMHOEHE + h.levels[0].plate.depth()) / 16.;
    for i in 0..16 {
        feld(
            [0.60 + 0.27 * i as f64, -2., (i + 1) as f64 * dz],
            [if i == 15 { 0.7 } else { 0.27 }, 0., 0.],
            [0., 1., 0.],
        )?;
    }
    feld([0., -8., 6.], [6., 0., 3.], [0., 8., 0.])?;
    feld([6., -8., 9.], [6., 0., -3.], [0., 8., 0.])?;
    feld([1., -6., 0.2], [1.2, 0., 0.], [0., 0., 0.6])?;
    feld([6., -1., 0.], [0.8, 0., 0.], [0., 0., 0.85])?;
    let pr = Progress::default();
    let scene = befund::sample("Bauteile.ply", punkte.clone(), &pr)?;
    let scan = &scene.base.as_ref().unwrap().scan;
    let quelle = aufmasskern::kacheln::Source::from_scan(&scan.hash, &scan.info);
    let stufen = punkte[..16 * 325].to_vec();
    let start = |i: u64| [325 * i + 1, 325 * i + 25, 325 * i + 301];
    let mut study = befund::Study::make(quelle, stufen, 16 * 325, true, T, Some(start(0)), &pr)?;
    assert!(study.clone().ergaenzen(start(0), &pr).is_err());
    for i in 1..16 {
        study = study.ergaenzen(start(i), &pr)?;
    }
    assert_eq!(study.found.len(), 16);
    study.files(&BTreeSet::new())?;
    flaechen.splice(..16, study.found);
    let befund = aufmasskern::kandidaten::suche(&punkte, &flaechen, T, || Ok(()))?;
    let mut q = projekt_mit(
        "Bauteile",
        Frame::Local {
            at: [0.; 3],
            angle: 0.,
        },
        scene,
    );
    let mut b = q.p.book.clone();
    b.house.as_mut().unwrap().add(&q.p.doc, true)?;
    q.p.try_commit_all(q.p.doc.clone(), b, false)?;
    Vorgang::Vormerken {
        scan: q.scan.clone(),
        bezug: q.bezug.clone(),
        toleranz: T,
        kandidaten: befund.kandidaten,
    }
    .ausfuehren(&mut q.p)?;
    let t = q.finde(|k| k.klasse == Klasse::Treppe);
    let dach = q.finde(|k| k.klasse == Klasse::Dach);
    let heiz = q.finde(|k| k.klasse == Klasse::Front && k.anfang()[0] < 4.);
    let bad = q.finde(|k| k.klasse == Klasse::Front && k.anfang()[0] > 4.);
    for (e, angabe) in [
        (
            t,
            Angabe::Treppe {
                rand: 0.04,
                ueberdeckt: 0,
            },
        ),
        (dach, Angabe::Dach { dicke: 0.25 }),
        (heiz, Angabe::Heizkoerper),
        (
            bad,
            Angabe::Sanitaer {
                art: "Waschtisch".into(),
                tiefe: 0.5,
                umkehren: false,
            },
        ),
    ] {
        let v = Vorgang::Uebernehmen {
            kandidat: e.id,
            angabe,
        };
        let vorher = q.p.book.clone();
        let (_, vorschau, _) = v.mit_zeichnung(&q.p.book, Some(&q.p.doc))?;
        assert_eq!(q.p.book, vorher);
        assert_eq!(v.ausfuehren(&mut q.p)?, vorschau);
        q.p.history(false);
        assert_eq!(q.eintrag(e.id).stand, Stand::Offen);
        q.p.history(true);
        assert!(q.eintrag(e.id).ziel.as_ref().unwrap().vorhanden(&q.p.book));
    }
    q.p.save_to(&q.path, "kplan")?;
    let (_, b, _) = crate::modellkern::load(&q.path)?;
    assert_eq!(b.kandidaten, q.p.book.kandidaten);
    for e in b.kandidaten.eintraege.values().filter(|e| e.ziel.is_some()) {
        assert!(e.ziel.as_ref().unwrap().vorhanden(&b));
    }
    assert_eq!(b.house.unwrap().stairs[0].rises, 16);
    assert!((b.volumes.bodies[0].gross() - 16. * 45f64.sqrt()).abs() < 1e-6);
    assert_eq!(b.volumes.furniture[0].size[1], 0.5);
    assert_eq!(
        b.heizung
            .raeume
            .values()
            .flat_map(|r| r.heizflaechen.values())
            .filter(|f| f.werte.is_empty() && f.front.as_ref().is_some_and(|x| {
                (x.kante[0].dist(x.kante[1]) - 1.2).abs() < 1e-5 && (x.hoehe - 0.6).abs() < 1e-5
            }))
            .count(),
        1
    );
    Ok(())
}
