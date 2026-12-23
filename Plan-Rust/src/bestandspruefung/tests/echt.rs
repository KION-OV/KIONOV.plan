//! Prüfung an Belegen, die AUF-14 und AUF-15 selbst erzeugt haben. Die Scans
//! sind künstlich, der Weg vom PLY bis ins Projekt ist der echte. Ein
//! umbenanntes Feld im Beleg fällt hier auf.
use super::*;
use crate::{
    bestandspruefung::{
        bauteilscan::{self, Messkandidat},
        kandidat::{aus_projekt, Klasse},
    },
    laserscan::{kandidaten::Vorgang, modell::probe, Frame},
    stuetze::{Auftrag, Querschnitt, Teil},
};
use aufmasskern::kandidaten::beispiel::{Szene, HOEHE, STUETZE, VERDECKT};
use std::path::PathBuf;

const SUCHABSTAND: f64 = 0.008;

fn datei(name: &str) -> PathBuf {
    let ordner = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Bestandspruefung")
        .join(format!("{}-{name}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    ordner.join("Bestand.kplan")
}
fn nahe(ist: f64, soll: f64, spiel: f64) -> bool {
    (ist - soll).abs() <= spiel
}

/// Sollmaße aus dem Bauplan des künstlichen Scans, nicht aus dem Beleg. Die
/// Punkte liegen im Raster von 48 mm, eine Lücke ist daher auf zwei
/// Rasterweiten genau.
#[test]
fn echter_scanbeleg_wird_vollstaendig_gelesen() {
    const RASTER: f64 = 96.;
    let (p, fenster, _) = probe::uebernommen(&datei("Wohnung")).unwrap();
    let s = aus_projekt(&p.doc, &p.book);
    assert!(s.hinweise.is_empty(), "{:?}", s.hinweise);
    assert_eq!(s.teile.len(), 15);
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    let (mut hoch, mut niedrig, mut oeffnungen) = (0, 0, Vec::new());
    for (&id, scan) in &s.teile {
        let item = find(p.book.plan(&p.doc, id), id).unwrap();
        if item.kind != Kind::Wall {
            let w = |m: Merkmal| scan.werte.get(&m).copied();
            let bruestung = w(Merkmal::Bruestung).unwrap_or(0.);
            oeffnungen.push((
                w(Merkmal::Breite).unwrap(),
                w(Merkmal::Hoehe).unwrap(),
                bruestung,
            ));
            continue;
        }
        let h = scan.werte[&Merkmal::Hoehe];
        hoch += usize::from(nahe(h, 2850., 20.));
        niedrig += usize::from(nahe(h, 2550., 20.));
        assert!(scan.laenge.is_some());
        let dicke = vorschlag(&b, id, Merkmal::Wandstaerke);
        assert_eq!(dicke.stand, Stand::Angenommen, "Wand {id}");
        let plan = dicke.plan_mm.unwrap();
        assert!(nahe(plan, 200., 0.01) || nahe(plan, 310., 0.01));
        assert_eq!(
            vorschlag(&b, id, Merkmal::Laenge).stand,
            Stand::Gestuetzt,
            "Wand {id}"
        );
    }
    assert_eq!((hoch, niedrig), (8, 4));
    // Tür, Flurfenster und Atelierfenster nach Breite geordnet.
    oeffnungen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let soll = [
        (950., 2150., 0.),
        (1200., 1350., 750.),
        (2100., 1250., 850.),
    ];
    assert_eq!(oeffnungen.len(), soll.len());
    for (ist, soll) in oeffnungen.iter().zip(soll) {
        assert!(
            nahe(ist.0, soll.0, RASTER)
                && nahe(ist.1, soll.1, RASTER)
                && nahe(ist.2, soll.2, RASTER),
            "{ist:?} statt {soll:?}"
        );
    }
    assert_eq!(
        vorschlag(&b, fenster, Merkmal::Breite)
            .plan_mm
            .map(f64::round),
        Some(2100.)
    );

    // Die verdeckte Stelle bleibt als einzige Lücke im Scan offen.
    let offen: Vec<_> = s
        .teile
        .iter()
        .flat_map(|(id, t)| t.offen.iter().map(move |o| (*id, o)))
        .collect();
    let [(wand, o)] = offen.as_slice() else {
        panic!("{offen:?}")
    };
    assert_eq!(o.klasse, Klasse::Verdeckt);
    assert!(nahe(o.breite, 1120., RASTER) && nahe(o.hoehe, 1480., RASTER));
    let w = find(p.book.plan(&p.doc, *wand), *wand).unwrap();
    let (mitte, l) = (o.mitte.unwrap(), w.a.dist(w.b));
    // Punkt auf der Wand: Beide Teilstrecken ergeben fast genau ihre Länge.
    assert!(mitte.dist(w.a) + mitte.dist(w.b) - l < 0.1);
}

/// Echter Beleg mit einer Klasse, die es hier noch nicht gibt.
#[test]
fn neue_klasse_im_echten_beleg_bleibt_nicht_eingeordnet() {
    let (p, _, _) = probe::uebernommen(&datei("Klasse")).unwrap();
    let mut beleg = serde_json::to_value(&p.book.stock).unwrap();
    let mut ersetzt = 0;
    for raum in beleg[0]["snapshot"]["recipe"]["rooms"]
        .as_array_mut()
        .unwrap()
    {
        for wand in raum["walls"].as_array_mut().unwrap() {
            for schnitt in wand["cuts"].as_array_mut().unwrap() {
                if schnitt["label"] == "Blocked" {
                    schnitt["label"] = json!("Heizkoerper");
                    ersetzt += 1;
                }
            }
        }
    }
    assert_eq!(ersetzt, 1);
    let s = aus_json(&p.doc, &p.book, &beleg);
    let b = bericht(&p, &s);
    let offen: Vec<_> = b
        .vorschlaege
        .iter()
        .filter(|v| v.stand == Stand::Unklar)
        .collect();
    assert_eq!(offen.len(), 1);
    assert!(offen[0].grund.contains("Heizkoerper"));
}

/// Abnahme am echten Beleg: Nur die Wandstärke und die Laibungen dieser Wand
/// ändern sich.
#[test]
fn kontrollmessung_an_einer_wand_aus_dem_scan() {
    let (mut p, fenster, wand) = probe::uebernommen(&datei("Messung")).unwrap();
    let stand = (p.doc.clone(), p.book.clone());
    let vorher = pruefen(&p.doc, &p.book, &[]).unwrap();
    let plan = find(&p.doc, wand).unwrap().thick * 1000.;
    messen(&mut p, messung(wand, Merkmal::Wandstaerke, plan + 60., 2.));
    let nachher = pruefen(&p.doc, &p.book, &[]).unwrap();
    let mut soll = vec![Stelle::neu(wand, Merkmal::Wandstaerke)];
    soll.extend(
        p.doc
            .items
            .iter()
            .filter(|i| i.kind.is_opening() && i.host == wand)
            .map(|i| Stelle::neu(i.id, Merkmal::Laibungstiefe)),
    );
    soll.sort();
    assert!(soll.contains(&Stelle::neu(fenster, Merkmal::Laibungstiefe)));
    assert_eq!(stellen(&vergleichen(&vorher, &nachher)), soll);
    let v = vorschlag(&nachher, wand, Merkmal::Wandstaerke);
    assert_eq!(v.stand, Stand::Widerspruch);
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&stand.0, &stand.1));
}

/// Technikraum aus AUF-15, von der Suche im Scan bis zum Eintrag im Projekt.
fn technikraum(name: &str) -> Box<Plan> {
    let mut d = crate::beispiel::haus();
    for i in d.items.iter_mut().filter(|i| i.kind == Kind::Wall) {
        i.height = HOEHE;
    }
    let b = Book {
        house: Some(crate::gebaeude::House::new(&d).unwrap()),
        ..Book::default()
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d, b, "Technikraum");
    let pfad = datei(name);
    p.save_to(&pfad, "kplan").unwrap();
    let szene = Szene::default();
    let bezug = Frame::Local {
        at: [20., 5., -szene.ursprung[2]],
        angle: 0.,
    };
    let scan = probe::technikraum(&mut p, &pfad, bezug.clone()).unwrap();
    let punkte = szene.punkte();
    let flaechen = aufmasskern::flaechen::detect(&punkte, SUCHABSTAND, 24, || Ok(())).unwrap();
    let kandidaten = aufmasskern::kandidaten::suche(&punkte, &flaechen, SUCHABSTAND, || Ok(()))
        .unwrap()
        .kandidaten;
    Vorgang::Vormerken {
        scan,
        bezug,
        toleranz: SUCHABSTAND,
        kandidaten,
    }
    .ausfuehren(&mut p)
    .unwrap();
    p
}
fn finde(p: &Plan, passt: impl Fn(&Messkandidat) -> bool) -> Messkandidat {
    p.book
        .kandidaten
        .eintraege
        .values()
        .map(bauteilscan::lesen)
        .find(|k| passt(k))
        .unwrap()
}
fn am(p: &Plan, kandidat: u32, m: Merkmal) -> Vorschlag {
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    vorschlag_an(&b, &Stelle::am_kandidaten(kandidat, m)).clone()
}

#[test]
fn echte_stuetze_von_der_suche_bis_zur_kontrolle() {
    let mut p = technikraum("Stuetze");
    let k = finde(&p, |k| {
        k.klasse == bauteilscan::Klasse::Stuetze && k.masse.len() == 2
    });
    let soll = [STUETZE[2] * 1000., STUETZE[3] * 1000.];
    for (m, soll) in k.masse.iter().zip(soll) {
        assert!(nahe(m.mm, soll, 11.), "{m:?}");
    }
    assert_eq!(am(&p, k.id, Merkmal::Einordnung).stand, Stand::Unklar);
    assert_eq!(am(&p, k.id, Merkmal::Breite).stand, Stand::Gestuetzt);
    // Die Rückseite der Stütze ist im Scan verdeckt.
    assert_eq!(am(&p, k.id, Merkmal::Tiefe).stand, Stand::Angenommen);

    Vorgang::Bestaetigen {
        kandidat: k.id,
        typ: Some(crate::stuetze::STANDARD_STUETZE.into()),
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(am(&p, k.id, Merkmal::Einordnung).stand, Stand::Gestuetzt);
    assert_eq!(am(&p, k.id, Merkmal::Breite).stand, Stand::Gestuetzt);
    let tiefe = am(&p, k.id, Merkmal::Tiefe);
    assert_eq!(tiefe.stand, Stand::Angenommen);

    let gemessen = tiefe.plan_mm.unwrap() + 60.;
    let kontrolle = Kontrollmessung {
        kandidat: Some(k.id),
        ..messung(0, Merkmal::Tiefe, gemessen, 2.)
    };
    let v = messen(&mut p, kontrolle.clone());
    assert_eq!(
        stellen(&v.aenderungen),
        vec![Stelle::am_kandidaten(k.id, Merkmal::Tiefe)]
    );
    assert_eq!(am(&p, k.id, Merkmal::Tiefe).stand, Stand::Widerspruch);
    let teil = Teil::Stuetze(1);
    let breite = p.book.tragwerk.stuetzen[&1].querschnitt.breite();
    Auftrag::Querschnitt {
        teil,
        querschnitt: Querschnitt::Rechteck {
            breite,
            tiefe: gemessen / 1000.,
        },
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(am(&p, k.id, Merkmal::Tiefe).stand, Stand::Gestuetzt);
    messen(&mut p, kontrolle);
    assert_eq!(am(&p, k.id, Merkmal::Tiefe).stand, Stand::Belegt);
    // Speichern und Öffnen behalten Messungen und Bericht.
    let pfad = datei("Stuetze");
    p.save_to(&pfad, "kplan").unwrap();
    let (d, b, _) = crate::modellkern::load(&pfad).unwrap();
    assert_eq!(b.kontrollen, p.book.kontrollen);
    assert_eq!(
        pruefen(&d, &b, &[]).unwrap(),
        pruefen(&p.doc, &p.book, &[]).unwrap()
    );
}

#[test]
fn echte_leitung_behaelt_ihren_verdeckten_abschnitt() {
    let mut p = technikraum("Leitung");
    let k = finde(&p, |k| {
        k.klasse == bauteilscan::Klasse::Leitung && k.angenommen > 0.5
    });
    assert!(nahe(k.angenommen, VERDECKT[1] - VERDECKT[0], 0.06));
    assert_eq!(am(&p, k.id, Merkmal::Verlauf).stand, Stand::Angenommen);
    Vorgang::Bestaetigen {
        kandidat: k.id,
        typ: None,
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(am(&p, k.id, Merkmal::Einordnung).stand, Stand::Gestuetzt);
    let v = am(&p, k.id, Merkmal::Verlauf);
    assert_eq!(v.stand, Stand::Angenommen);
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    assert!(b.luecken.iter().any(|l| l.stelle == v.stelle));
}
