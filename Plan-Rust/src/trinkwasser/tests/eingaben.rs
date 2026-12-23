//! Fehlende, unbelegte und geänderte Eingaben im Rechenstand.
use super::*;
use crate::rechnung::{reproduziere, Art, Rechenstand, Zustand};
use crate::trinkwasser::auswertung::fortschreiben;
use std::collections::BTreeSet;

fn menge(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fehlende_eingaben_bleiben_offen() {
    let n = netz(0., 0.);
    let voll = kennwerte(&n);
    type Fall = (&'static str, fn(&mut Strangangabe));
    let faelle: [Fall; 4] = [
        ("Versorgungsdruck fehlt", |s| s.druck = None),
        ("Dichte des Wassers fehlt", |s| s.dichte = None),
        ("Strecke 9 · Rohrkennlinie fehlt", |s| {
            s.strecken.remove(&9);
        }),
        ("Entnahmestelle 5 · Mindestfließdruck fehlt", |s| {
            s.entnahmen.get_mut(&FERN).unwrap().mindestdruck = None
        }),
    ];
    for (text, aendern) in faelle {
        let mut k = voll.clone();
        aendern(k.straenge.get_mut(&1).unwrap());
        let a = rechne(n.clone(), &k);
        assert!(
            a.offen.iter().any(|t| t.contains(text)),
            "{text}: {:?}",
            a.offen
        );
        assert!(a.unguenstigste().is_none(), "{text}");
    }
    // Nur die Entnahmestellen hinter Strecke 9 fallen aus.
    let mut k = voll.clone();
    k.straenge.get_mut(&1).unwrap().strecken.remove(&9);
    let a = rechne(n.clone(), &k);
    assert_eq!(
        a.zeilen().iter().map(|z| z.punkt).collect::<Vec<_>>(),
        [NAH]
    );

    // Fehlender Durchfluss ist keine Null.
    let mut ohne = n.clone();
    ohne.punkte.get_mut(&NAH).unwrap().menge = None;
    let a = rechne(ohne, &voll);
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Entnahmestelle 4 · Durchfluss fehlt")));
    assert!(a.unguenstigste().is_none());
}

/// Ein Durchfluss ohne passende Quelle wird gerechnet, zählt aber als Annahme.
#[test]
fn unbelegter_durchfluss_macht_das_ergebnis_ungeklaert() {
    let n = netz(0., 0.);
    let mut k = kennwerte(&n);
    k.straenge
        .get_mut(&1)
        .unwrap()
        .entnahmen
        .get_mut(&NAH)
        .unwrap()
        .durchfluss = None;
    let a = rechne(n.clone(), &k);
    assert!(a.unguenstigste().is_some() && !a.vollstaendig());
    assert_eq!(a.offen, ["Entnahmestelle 4 · Durchfluss ohne Quelle."]);
    let l = a.lauf("durchfluss_8").unwrap();
    assert_eq!(l.eingaben["entnahme/4/menge_je_stunde"].art, Art::Annahme);
    // Wert im Netz geändert, Beleg gilt noch für den alten Wert.
    let mut n = n;
    n.punkte.get_mut(&FERN).unwrap().menge = Some(600.);
    let a = rechne(n, &kennwerte(&netz(0., 0.)));
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Quelle gilt für 720 l/h") && t.contains("600 l/h")));
}

#[test]
fn unterschrittene_vorgabe_ist_ein_hinweis_ohne_bemessung() {
    let n = netz(0., 0.);
    let mut k = kennwerte(&n);
    k.straenge.get_mut(&1).unwrap().druck = Some(angabe(150_000.));
    let a = rechne(n.clone(), &k);
    assert!(a.unguenstigste().unwrap().reserve < 0.);
    assert!(a
        .hinweise
        .iter()
        .any(|t| t.contains("Entnahmestelle 5") && t.contains("unterschritten")));
    k.straenge.get_mut(&1).unwrap().druck = Some(angabe(50_000.));
    let a = rechne(n, &k);
    assert!(a
        .hinweise
        .iter()
        .any(|t| t.contains("Fließdruck rechnerisch unter 0")));
}

#[test]
fn eingabe_aendern_betrifft_nur_abhaengige_schritte() {
    let n = netz(0., 0.);
    let mut k = kennwerte(&n);
    let mut stand = Rechenstand::default();
    let weiter = |stand: &mut Rechenstand, n: &Netz, k: &Kennwerte| {
        fortschreiben(stand, n, &n.ordne(), k, "A").unwrap()
    };
    assert_eq!(weiter(&mut stand, &n, &k).len(), 14);
    assert!(stand
        .ergebnisse
        .values()
        .all(|e| e.zustand == Zustand::Gueltig));
    assert!(weiter(&mut stand, &n, &k).is_empty());
    // Länge der Anschlussstrecke 8: nur dieser Weg und der Vergleich.
    let mut lang = n.clone();
    lang.strecken.get_mut(&8).unwrap().laenge = 3.;
    let vorher = stand.clone();
    assert_eq!(
        weiter(&mut stand, &lang, &k),
        menge(&["strecke_8", "entnahme_4", "vergleich"])
    );
    assert_eq!(
        stand.ergebnisse["entnahme_5"].lauf,
        vorher.ergebnisse["entnahme_5"].lauf
    );
    // Mindestfließdruck: keine Strecke betroffen.
    k.straenge
        .get_mut(&1)
        .unwrap()
        .entnahmen
        .get_mut(&FERN)
        .unwrap()
        .mindestdruck = Some(angabe(120_000.));
    assert_eq!(
        weiter(&mut stand, &lang, &k),
        menge(&["entnahme_5", "vergleich"])
    );
    // Durchfluss an 5: die Strecken 8 und 11 bleiben gültig.
    let mut mehr = lang.clone();
    mehr.punkte.get_mut(&FERN).unwrap().menge = Some(700.);
    let betroffen = weiter(&mut stand, &mehr, &k);
    for s in [
        "durchfluss_7",
        "durchfluss_9",
        "durchfluss_10",
        "strecke_7",
        "entnahme_4",
    ] {
        assert!(betroffen.contains(s), "{s}");
    }
    for s in ["durchfluss_8", "strecke_8", "durchfluss_11", "strecke_11"] {
        assert!(!betroffen.contains(s), "{s}");
    }
    // Die Eingaberevision allein macht nichts ungültig.
    k.revision += 1;
    assert!(weiter(&mut stand, &mehr, &k).is_empty());
}

#[test]
fn frueherer_lauf_bleibt_reproduzierbar_und_nennt_seine_quellen() {
    let n = netz(0., 4.);
    let mut k = kennwerte(&n);
    let mut stand = Rechenstand::default();
    fortschreiben(&mut stand, &n, &n.ordne(), &k, "A").unwrap();
    let alt = stand.ergebnisse["vergleich"].lauf.clone().unwrap();
    k.straenge.get_mut(&1).unwrap().druck = Some(angabe(350_000.));
    fortschreiben(&mut stand, &n, &n.ordne(), &k, "B").unwrap();
    let text = serde_json::to_string(&stand).unwrap();
    let geladen: Rechenstand = serde_json::from_str(&text).unwrap();
    geladen.pruefe().unwrap();
    for l in &geladen.archiv {
        assert!(
            reproduziere(l, schritte::VERFAHREN).unwrap().is_empty(),
            "{}",
            l.schritt
        );
    }
    let l = geladen.archiv.iter().find(|l| l.id == alt.id).unwrap();
    gleich(l.wert("reserve").unwrap(), 204_557.682_527_942_35);
    let f = l.fachmodell.as_ref().unwrap();
    assert_eq!(f.stand, "Planindex A · Eingaben r1");
    let s = geladen.ergebnisse["strecke_7"].lauf.as_ref().unwrap();
    let e = &s.eingaben["strecke/7/rohr/innen"];
    assert_eq!(e.herkunft.stand, "Synthetischer Prüffall · 2026-12-23");
    assert_eq!(e.material.as_ref().unwrap().kennung, "P16");
}

#[test]
fn unvollstaendige_oder_widerspruechliche_kennwerte_werden_abgewiesen() {
    let gut = kennwerte(&netz(0., 0.));
    gut.pruefe().unwrap();
    type Fall = fn(&mut Kennwerte);
    let faelle: [Fall; 7] = [
        |k| k.rohre.get_mut("P16").unwrap().quelle.stand.clear(),
        |k| k.rohre.get_mut("P16").unwrap().kennlinie.clear(),
        |k| k.rohre.get_mut("P16").unwrap().kennlinie[2].gefaelle = 100.,
        |k| k.rohre.get_mut("P16").unwrap().kennlinie[0].gefaelle = 5.,
        |k| k.rohre.clear(),
        |k| k.straenge.get_mut(&1).unwrap().druck.as_mut().unwrap().wert = f64::NAN,
        |k| {
            k.straenge
                .get_mut(&1)
                .unwrap()
                .dichte
                .as_mut()
                .unwrap()
                .wert = 1.
        },
    ];
    for (i, f) in faelle.into_iter().enumerate() {
        let mut k = gut.clone();
        f(&mut k);
        assert!(k.pruefe().is_err(), "Fall {i}");
    }
}
