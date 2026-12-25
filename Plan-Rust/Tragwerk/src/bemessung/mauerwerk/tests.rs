//! Alle Werte sind synthetisch. Die Handrechnungen stehen in
//! `Plan-Rust/Test/STR-07/Stahl-und-Mauerwerk.md`.
use super::*;
use crate::{
    entwurf::Stand,
    fem,
    mauerwerk::{Auflager, Eingabe},
    plan::Plan,
};

const ID: &str = "MW-01";

/// Wand 3 m × 3 m mit doppelter Last, N = 1,35 · 240 + 1,5 · 80 = 444 kN. Im
/// Fachstand liegen zusätzlich 115 und 175 mm mit denselben Kennwerten.
fn beispiel() -> (Plan, Stand) {
    let (p, mut s, mut e) = crate::mauerwerk::tests::beispiel(false);
    for l in &mut s.lasten {
        l.v[2] *= 2.;
    }
    s.bestaetigt = s.stand(&p);
    for t in [0.175, 0.115] {
        let mut w = e.waende[0].clone();
        w.id = format!("Vorrat {t}");
        w.objekt.clear();
        w.fem = false;
        w.t = t;
        e.waende.push(w);
    }
    let mut stand = Stand::neu(&p);
    stand.system = s;
    stand.mauerwerk = Some(e);
    (p, stand)
}
fn eingabe(stand: &mut Stand) -> &mut Eingabe {
    stand.mauerwerk.as_mut().unwrap()
}
fn vorschlag(p: &Plan, stand: &Stand) -> Vorschlag {
    let s = &stand.system;
    let netz = s.netz(p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    let a = Auftrag {
        stand,
        run: &s.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    suchen(&a, &s.teile[0]).unwrap().unwrap()
}
fn offen(v: &Vorschlag) -> Vec<&str> {
    v.offen
        .iter()
        .map(String::as_str)
        .filter(|x| !x.starts_with("Synthetische"))
        .collect()
}
fn dicke(v: &Vorschlag) -> [&str; 2] {
    let a = &v.angaben[0];
    assert_eq!((a.name.as_str(), a.im_modell), ("Wanddicke", true));
    [&a.vorher, &a.nachher]
}
fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-5, "{ist} statt {soll}");
}

#[test]
fn duennste_wand_nach_handrechnung() {
    // 115 mm: Φ = 0,35310, NRd = 345,15 kN, 444 / 345,15 = 1,286.
    // 175 mm: Φ = 0,61457, NRd = 914,18 kN, 444 / 914,18 = 0,48568.
    let (p, stand) = beispiel();
    let v = vorschlag(&p, &stand);
    assert_eq!((v.bauteil.as_str(), v.nachweis), (ID, MAUERWERK));
    assert_eq!(dicke(&v), ["240", "175"], "{v:?}");
    assert_eq!(v.geprueft, 2);
    assert!(offen(&v).is_empty(), "{:?}", v.offen);
    nah(v.ausnutzung.unwrap(), 0.485_683_8);
    assert!(v.massgebend.as_ref().unwrap().1.contains("Knicken"));
    // Übergeben wird nur der Eintrag dieser Wand mit unveränderten Kopfdaten.
    let neu: Eingabe = serde_json::from_value(v.eingabe).unwrap();
    assert_eq!(neu.waende.len(), 1);
    assert_eq!(neu.waende[0].t, 0.175);
    assert_eq!(neu.norm, stand.mauerwerk.as_ref().unwrap().norm);
}
#[test]
fn naechstduennere_wand_faellt_durch() {
    let (p, stand) = beispiel();
    let s = &stand.system;
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let e = stand.mauerwerk.as_ref().unwrap();
    let v = suche::vorlage(e, s, &s.teile[0], &s.bestaetigt, &m, &l)
        .unwrap()
        .unwrap();
    let k = v.kandidaten(e);
    let t: Vec<_> = k.iter().map(|k| k.t_mm().round() as i32).collect();
    assert_eq!(t, [115, 175, 240]);
    let b = v.pruefen(&k[0]).unwrap().1;
    assert!(!b.reicht());
    nah(b.ausnutzung, 1.286_385_8);
    // Vorhandene 240 mm: Φ = 0,726, NRd = 1481,04 kN.
    nah(v.pruefen(&k[2]).unwrap().1.ausnutzung, 444. / 1481.04);
}
#[test]
fn teilflaechenpressung_kann_massgebend_sein() {
    // 80 kN auf 0,5 m × 0,1 m und 0,25 MPa aus dem Umfeld gegen fd = 2,833 MPa.
    // (1,6 + 0,25) / 2,8333 = 0,65294, mehr als das Knicken der 175-mm-Wand.
    let (p, mut stand) = beispiel();
    let netz = stand.system.netz(&p).unwrap();
    let fall = netz
        .design
        .iter()
        .find(|d| {
            d.kind == "ULS_STR"
                && d.factors.get("G") == Some(&1.35)
                && d.factors.get("Q") == Some(&1.5)
        })
        .unwrap()
        .case
        .clone();
    let w = &mut eingabe(&mut stand).waende[0];
    w.lagerfrei = false;
    w.lager.push(Auflager {
        name: "A1".into(),
        fall,
        beleg: "Synthetisches Auflager".into(),
        x: 1.25,
        breite: 0.5,
        tiefe: 0.1,
        ex: 0.,
        kraft: 80.,
        hintergrund: Some(0.25),
        vollstein: true,
    });
    let v = vorschlag(&p, &stand);
    assert_eq!(dicke(&v)[1], "175", "{v:?}");
    nah(v.ausnutzung.unwrap(), 0.652_941_2);
    assert_eq!(
        v.massgebend.as_ref().unwrap().1,
        "Teilflächenpressung · A1"
    );

    // 0,2 m Auflagertiefe passen erst auf die 240-mm-Wand.
    eingabe(&mut stand).waende[0].lager[0].tiefe = 0.2;
    assert_eq!(dicke(&vorschlag(&p, &stand))[1], "240");
}
#[test]
fn hoehere_steinfestigkeit_statt_dickerer_wand() {
    // fk = 10 statt 5 MPa verdoppelt NRd der 115-mm-Wand auf 690,31 kN.
    let (p, mut stand) = beispiel();
    let mut w = eingabe(&mut stand).waende[3].clone();
    assert_eq!(w.t, 0.115);
    w.id = "Vorrat fest".into();
    w.stein = "Vollstein I · hohe Festigkeit · Test".into();
    w.fk = 10.;
    eingabe(&mut stand).waende.push(w);
    let v = vorschlag(&p, &stand);
    assert_eq!(dicke(&v)[1], "115", "{v:?}");
    nah(v.ausnutzung.unwrap(), 1.286_385_8 / 2.);
    assert!(v
        .angaben
        .iter()
        .any(|a| a.name.starts_with("Druckfestigkeit") && a.nachher == "10"));
}
#[test]
fn fehlende_angaben_sperren() {
    let (p, stand) = beispiel();
    // Eine Kombination ohne Beleg ist kein Kandidat.
    let mut ohne = stand.clone();
    for w in &mut eingabe(&mut ohne).waende[2..] {
        w.beleg.clear();
    }
    let v = vorschlag(&p, &ohne);
    assert_eq!(dicke(&v), ["240", "240"]);

    // Nicht bestätigter Baustoff.
    let mut ohne = stand.clone();
    for w in &mut eingabe(&mut ohne).waende {
        w.material_ok = false;
    }
    assert!(offen(&vorschlag(&p, &ohne))
        .iter()
        .any(|x| x.contains("Material, Lagerfugen")));

    // Kein Eintrag für die Wand.
    let mut ohne = stand.clone();
    ohne.mauerwerk = None;
    let v = vorschlag(&p, &ohne);
    assert!(v.angaben.is_empty() && v.offen[0].contains("Mauerwerksangaben fehlen"));
}
#[test]
fn keine_wand_reicht_aus() {
    // N = 4440 kN gegen höchstens 1481 kN.
    let (p, mut stand) = beispiel();
    for l in &mut stand.system.lasten {
        l.v[2] *= 10.;
    }
    stand.system.bestaetigt = stand.system.stand(&p);
    let v = vorschlag(&p, &stand);
    assert!(v.angaben.is_empty() && !v.annehmbar());
    assert_eq!(v.geprueft, 3);
    nah(v.ausnutzung.unwrap(), 4440. / 1481.04);
    assert!(offen(&v)[0].contains("Kein Kandidat reicht aus"));
}
#[test]
fn bestaetigung_und_synthetische_eingaben() {
    // Die Beispiele sind an den Lauf vor der Laständerung gebunden. Gerechnet
    // wird trotzdem, annehmbar ist es erst ohne synthetische Eingaben.
    let (p, mut stand) = beispiel();
    assert!(!vorschlag(&p, &stand).annehmbar());
    stand.system.norm.as_mut().unwrap().probe = false;
    stand.system.bestaetigt = stand.system.stand(&p);
    let v = vorschlag(&p, &stand);
    assert!(v.annehmbar(), "{:?}", v.offen);

    // Ein nicht bestätigter Stand liefert keine Schnittgrößen.
    stand.system.bestaetigt.clear();
    assert!(vorschlag(&p, &stand).offen[0].contains("nicht bestätigt"));
}
#[test]
fn zustaendigkeit() {
    let (p, stand) = beispiel();
    let s = &stand.system;
    let netz = s.netz(&p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    let a = Auftrag {
        stand: &stand,
        run: &s.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    let teil = |material: &str, rolle| Körper {
        id: "X".into(),
        rolle,
        material: material.into(),
        ..Default::default()
    };
    assert!(suchen(&a, &teil("Stahlbeton", Rolle::Tragend))
        .unwrap()
        .is_none());
    let v = suchen(&a, &teil("Mauerwerk", Rolle::Tragend))
        .unwrap()
        .unwrap();
    assert!(v.offen[0].contains("Wandfläche"));
}
