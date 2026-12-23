//! Anschluss an den Rechenstand mit einem von Hand nachvollziehbaren Fall:
//! 2,00 m × 1,50 m = 3,00 m².
use super::*;
use crate::rechnung::{
    reproduziere, Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Regelversion, Verfahren, Werte,
    Zustand,
};

fn flaeche(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    out.wert("flaeche", w.get("breite", "m")? * w.get("hoehe", "m")?);
    Ok(out)
}
fn doppelt(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    out.wert("summe", 2. * w.get("oeffnung.flaeche", "m²")?);
    Ok(out)
}
const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: "Beispielprüfung",
        version: 1,
        rechne: flaeche,
    },
    Verfahren {
        name: "Zwei Öffnungen",
        version: 1,
        rechne: doppelt,
    },
];

fn modell(regel: &Regelversion) -> Rechenmodell {
    let mut m = Rechenmodell::default();
    for (k, v) in [("breite", 2.), ("hoehe", 1.5)] {
        m.eingabe(k, Eingabe::neu(Art::Geometrie, v, "m", "item/1", "g1"));
    }
    m.schritt(
        "oeffnung",
        ("Beispielprüfung", 1),
        (regel.regelwerk.as_str(), regel.stand.as_str()),
        vec!["breite".into(), "hoehe".into()],
        &[("flaeche", "m²")],
    );
    m
}
fn person() -> Akteur {
    Akteur::Person {
        name: "Max Beispiel".into(),
    }
}

#[test]
fn regelversion_passt_in_die_grenzen_des_rechenstands() {
    let mut p = belegt("2026");
    p.kennung = "k".repeat(64);
    p.titel = "t".repeat(120);
    p.fassung = "f".repeat(40);
    p.pruefe().unwrap();
    modell(&p.regelversion()).pruefe().unwrap();
}

#[test]
fn ergebnis_nur_mit_freigegebenem_regelstand_und_historisch_wiederholbar() {
    let mut rw = vorbereitet(belegt("2026"));
    tue(&mut rw, super::einfrieren("2026-12-02"));
    let r1 = rw.stand(1).unwrap().regel("probe").unwrap();
    let mut r = Rechenstand::default();
    r.uebernehme(modell(&r1)).unwrap();
    r.rechne(VERFAHREN).unwrap();
    assert_eq!(r.wert("oeffnung.flaeche"), Some(3.));

    let datum = "2026-12-03";
    let f = ergebnis_freigeben(
        rw.stand(1).unwrap(),
        &mut r,
        "oeffnung",
        &person(),
        datum,
        "",
    )
    .unwrap_err();
    assert!(f.contains("nicht fachlich freigegeben"), "{f}");
    tue(&mut rw, super::freigeben(1, datum));
    ergebnis_freigeben(
        rw.stand(1).unwrap(),
        &mut r,
        "oeffnung",
        &person(),
        datum,
        "",
    )
    .unwrap();
    assert!(r.ergebnisse["oeffnung"].freigegeben());
    let alt = r.ergebnisse["oeffnung"].lauf.clone().unwrap();

    // Profilwechsel: neuer Stand, neue Regelversion, Ergebnis wird veraltet.
    tue(&mut rw, aufnehmen(belegt("2027")));
    tue(&mut rw, waehlen("2027"));
    tue(&mut rw, super::einfrieren("2026-12-04"));
    let r2 = rw.stand(2).unwrap().regel("probe").unwrap();
    assert_ne!(r1, r2);
    r.uebernehme(modell(&r2)).unwrap();
    assert!(matches!(
        r.zustand("oeffnung"),
        Some(Zustand::Veraltet { .. })
    ));
    r.rechne(VERFAHREN).unwrap();
    assert!(!r.ergebnisse["oeffnung"].freigegeben());

    // Der alte Lauf steht mit Regel und Freigabe unverändert im Archiv.
    let archiv = r.archiv.iter().find(|l| l.id == alt.id).unwrap();
    assert_eq!(archiv, &alt);
    assert_eq!(archiv.regel, r1);
    assert!(reproduziere(archiv, VERFAHREN).unwrap().is_empty());

    // Der alte Regelstand trägt kein Ergebnis nach neuer Regel.
    let f = sperren_fuer_schritt(rw.stand(1).unwrap(), &r, "oeffnung").join(" ");
    assert!(f.contains("gehört nicht zu Regelstand 1"), "{f}");
}

#[test]
fn vorstufe_ohne_regelprofil_und_fremde_methode_sperren() {
    let mut p = belegt("2026");
    p.pruefmethode = Some(Methode {
        name: "Zwei Öffnungen".into(),
        version: 1,
    });
    let mut rw = vorbereitet(geprueft(p));
    tue(&mut rw, super::einfrieren("2026-12-02"));
    tue(&mut rw, super::freigeben(1, "2026-12-03"));
    let stand = rw.stand(1).unwrap();
    let regel = stand.regel("probe").unwrap();
    let mit_folge = |vorstufe: &Regelversion| {
        let mut m = modell(vorstufe);
        m.schritt(
            "zwei",
            ("Zwei Öffnungen", 1),
            (regel.regelwerk.as_str(), regel.stand.as_str()),
            vec!["oeffnung.flaeche".into()],
            &[("summe", "m²")],
        );
        let mut r = Rechenstand::default();
        r.uebernehme(m).unwrap();
        r.rechne(VERFAHREN).unwrap();
        assert_eq!(r.wert("zwei.summe"), Some(6.));
        r
    };
    let entwurf = Regelversion {
        regelwerk: "Entwurfsrechnung ohne Nachweis".into(),
        stand: "1".into(),
    };
    let f = sperren_fuer_schritt(stand, &mit_folge(&entwurf), "zwei");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].starts_with("oeffnung rechnet nach"), "{f:?}");
    let f = sperren_fuer_schritt(stand, &mit_folge(&regel), "zwei");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("andere Prüfmethode"), "{f:?}");
    let f = sperren_fuer_schritt(stand, &mit_folge(&regel), "fehlt");
    assert_eq!(f, ["Rechenschritt fehlt fehlt."]);
}

/// Die Freigabe durch einen Agenten verhindert weiterhin der Rechenstand.
#[test]
fn agent_gibt_auch_ueber_den_regelstand_nichts_frei() {
    let mut rw = vorbereitet(belegt("2026"));
    tue(&mut rw, super::einfrieren("2026-12-02"));
    tue(&mut rw, super::freigeben(1, "2026-12-03"));
    let stand = rw.stand(1).unwrap();
    let mut r = Rechenstand::default();
    r.uebernehme(modell(&stand.regel("probe").unwrap()))
        .unwrap();
    r.rechne(VERFAHREN).unwrap();
    let agent = Akteur::Agent {
        name: "Plan".into(),
    };
    assert!(ergebnis_freigeben(stand, &mut r, "oeffnung", &agent, "2026-12-03", "").is_err());
    assert!(!r.ergebnisse["oeffnung"].freigegeben());
}
