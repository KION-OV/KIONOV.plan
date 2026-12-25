//! SAN-05 · Sohlhöhen, Kanalanschluss, Rückstau, Überdeckung und Decke.
//! Alle Werte sind synthetisch. Bericht: Plan-Rust/Test/SAN-05/Sohlhoehen.md
use super::super::hoehen::{decken, Decke};
use super::*;

/// Decke unter dem Obergeschoss, von 2,50 bis 2,80 m.
fn decke_ueber(umriss: &[(f64, f64)]) -> Decke {
    Decke {
        geschoss: "OG".into(),
        unten: 2.5,
        oben: 2.8,
        umriss: umriss.iter().map(|&(x, y)| Pt::new(x, y)).collect(),
    }
}
/// Rechteck zwischen x = `links` und `rechts`, über die ganze Tiefe des Netzes.
fn feld(links: f64, rechts: f64) -> Decke {
    decke_ueber(&[(links, -1.), (rechts, -1.), (rechts, 5.), (links, 5.)])
}
fn mit(n: Netz, s: &Strang, d: Decke) -> Auswertung {
    s.pruefe("Abwasser 01").unwrap();
    Auswertung::rechne(n, s, vec![d], (1, "A"))
}
/// Decke über dem ganzen Netz.
fn mit_decke(n: Netz, s: &Strang) -> Auswertung {
    mit(n, s, feld(-1., 12.))
}

/// Achse am Kanal −1,00 m, Innendurchmesser 100 mm: Sohle −1,05 m und damit
/// 15 cm über der Kanalsohle bei −1,20 m.
#[test]
fn sohlhoehen_und_kanalanschluss_von_hand() {
    let a = rechne(netz(), &strang());
    for (s, oben, unten) in [(9, -0.97, -1.05), (10, -0.89, -0.97), (14, -0.865, -0.945)] {
        gleich(wert(&a, &format!("sohle_{s}.sohle_oben")), oben);
        gleich(wert(&a, &format!("sohle_{s}.sohle_unten")), unten);
    }
    gleich(wert(&a, "anschluss_9.hoehe_ueber_kanal"), 0.15);
    // Nur die letzte Strecke liegt am Kanal.
    assert_eq!(a.wert("anschluss_10.hoehe_ueber_kanal"), None);

    let mut s = strang();
    s.hoehen.angaben.insert("kanal".into(), angabe(-1.));
    let a = rechne(netz(), &s);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Sohle am Anschluss liegt 50 mm unter der Kanalsohle"
    ));
}

/// 2 % auf 4 m sind 8 cm. Für 3 % fehlen 4 cm.
#[test]
fn mindestgefaelle_nennt_die_fehlende_hoehe() {
    let mut s = strang();
    s.hoehen
        .angaben
        .insert("mindestgefaelle".into(), angabe(3.));
    let a = rechne(netz(), &s);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 9 · Gefälle 2,00 % unter den eingetragenen 3,00 %. Auf 4,00 m fehlen 40 mm"
    ));
    // Genau eingehalten ist kein Befund.
    assert!(!meldet(&a, Stufe::Warnung, "Strecke 13 · Gefälle"));
    // Eine eigene Angabe der Strecke geht vor.
    let b = s.strecken.get_mut(&9).unwrap();
    b.angaben.insert("mindestgefaelle".into(), angabe(1.));
    let a = rechne(netz(), &s);
    assert!(!meldet(&a, Stufe::Warnung, "Strecke 9 · Gefälle"));
    assert!(meldet(&a, Stufe::Warnung, "Strecke 10 · Gefälle"));
}

/// Fehlendes Gefälle ist ein Befund, auch wenn kein Mindestwert vorliegt.
#[test]
fn leitung_ohne_gefaelle_wird_erkannt() {
    let mut n = netz();
    n.punkte.get_mut(&2).unwrap().hoehe = -1.;
    let mut s = strang();
    s.hoehen.angaben.remove("mindestgefaelle");
    let a = rechne(n, &s);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 9 · Leitung ohne Gefälle"
    ));
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Mindestgefälle ist nicht eingetragen"
    ));
    gleich(wert(&a, "sohle_9.sohle_oben"), -1.05);
}

/// Strecke 12 steigt von 2,80 auf 2,84 m. Ihre Unterkante liegt am tiefen Ende
/// bei 2,745 m und damit 55 mm in der Decke, bei Strecke 13 sind es 29 mm.
#[test]
fn leitung_in_der_decke_wird_erkannt() {
    let a = mit_decke(netz(), &strang());
    gleich(wert(&a, "decke_12.tiefe"), 55.);
    gleich(wert(&a, "decke_13.tiefe"), 29.);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 12 · Leitung liegt 55 mm in der Decke oder Bodenplatte unter OG."
    ));
    // Erdverlegte Leitungen und Falleitungen prüft dieser Schritt nicht.
    for s in [9, 10, 11, 14] {
        assert_eq!(a.wert(&format!("decke_{s}.tiefe")), None);
    }
    // Grenzfall: Die Unterkante liegt genau auf der Decke.
    let mut n = netz();
    n.punkte.get_mut(&4).unwrap().hoehe = 2.855;
    n.punkte.get_mut(&WC).unwrap().hoehe = 2.895;
    n.punkte.get_mut(&WASCHTISCH).unwrap().hoehe = 2.95;
    let a = mit_decke(n, &strang());
    assert!(wert(&a, "decke_12.tiefe").abs() < 1e-6);
    assert!(!meldet(&a, Stufe::Warnung, "in der Decke"));
    // Ganz in der Decke zählt der volle Außendurchmesser.
    let mut n = netz();
    n.punkte.get_mut(&4).unwrap().hoehe = 2.6;
    n.punkte.get_mut(&WC).unwrap().hoehe = 2.64;
    gleich(wert(&mit_decke(n, &strang()), "decke_12.tiefe"), 110.);
}

/// Strecke 12 läuft von x = 10 m (Achse 2,84 m) nach x = 8 m (2,80 m). Beginnt
/// die Decke erst bei x = 9 m, liegt die Achse dort auf 2,82 m und die
/// Unterkante mit 2,765 m noch 35 mm in der Decke. Strecke 13 bei x = 8 m liegt
/// daneben.
#[test]
fn decke_zaehlt_nur_ueber_ihrem_grundriss() {
    let a = mit(netz(), &strang(), feld(9., 12.));
    gleich(wert(&a, "decke_12.tiefe"), 35.);
    assert_eq!(a.wert("decke_13.tiefe"), None);
    assert!(meldet(&a, Stufe::Warnung, "Strecke 12 · Leitung liegt 35"));
    assert!(!meldet(&a, Stufe::Warnung, "Strecke 13 · Leitung liegt"));
    // Ganz daneben gibt es nichts zu prüfen, auch keine fehlende Angabe.
    let mut s = strang();
    s.hoehen.angaben.remove("aussen");
    let a = mit(netz(), &s, feld(20., 30.));
    assert_eq!(a.wert("decke_12.tiefe"), None);
    assert!(!meldet(&a, Stufe::Warnung, "in der Decke"));
    assert!(!meldet(&a, Stufe::Offen, "Strecke 12 · Außendurchmesser"));
}

/// U-förmige Platte, 9 m breit, mit einer Kerbe von x = 3 bis 6 m.
#[test]
fn abschnitte_ueber_einer_platte_mit_kerbe() {
    let d = decke_ueber(&[
        (0., 0.),
        (9., 0.),
        (9., 4.),
        (6., 4.),
        (6., 2.),
        (3., 2.),
        (3., 4.),
        (0., 4.),
    ]);
    let x = d.abschnitte(Pt::new(-1., 3.), Pt::new(11., 3.));
    assert_eq!(x.len(), 2, "{x:?}");
    for ((von, bis), soll) in x.iter().zip([(1., 4.), (7., 10.)]) {
        gleich(von * 12., soll.0);
        gleich(bis * 12., soll.1);
    }
    // Unterhalb der Kerbe bleibt es ein Abschnitt.
    let x = d.abschnitte(Pt::new(1., 1.), Pt::new(8., 1.));
    assert_eq!(x, [(0., 1.)]);
    assert!(d.abschnitte(Pt::new(4., 3.), Pt::new(5., 3.)).is_empty());
}

/// Scheitel von Strecke 9 bei −0,92 + 0,055 = −0,865 m.
#[test]
fn ueberdeckung_unter_gelaende() {
    let a = rechne(netz(), &strang());
    gleich(wert(&a, "deckung_9.ueberdeckung"), 0.865);
    gleich(wert(&a, "deckung_10.ueberdeckung"), 0.785);
    gleich(wert(&a, "deckung_14.ueberdeckung"), 0.811);
    assert!(meldet(&a, Stufe::Warnung, "Strecke 10 · Überdeckung"));
    assert!(!meldet(&a, Stufe::Warnung, "Strecke 9 · Überdeckung"));
    // Unter Gelände muss die Verlegung gewählt sein.
    let mut s = strang();
    s.strecken.remove(&9);
    let a = rechne(netz(), &s);
    assert!(meldet(&a, Stufe::Offen, "Strecke 9 · Leitung liegt unter"));
    s.strecken.insert(9, Block::default());
    let b = s.strecken.get_mut(&9).unwrap();
    b.wahl.insert("lage".into(), "gebaeude".into());
    let a = rechne(netz(), &s);
    assert!(!meldet(&a, Stufe::Offen, "Strecke 9"));
    assert_eq!(a.wert("deckung_9.ueberdeckung"), None);
}

#[test]
fn gegenstand_an_der_rueckstauebene() {
    let a = rechne(netz(), &strang());
    gleich(wert(&a, "rueckstau_7.ueber_rueckstauebene"), -0.84);
    gleich(wert(&a, "rueckstau_5.ueber_rueckstauebene"), 2.84);
    assert!(meldet(&a, Stufe::Warnung, "Gegenstand 7 · Anschluss liegt"));
    assert!(!meldet(&a, Stufe::Warnung, "Gegenstand 5 · Anschluss"));
    // Genau auf der Ebene reicht nicht.
    let mut n = netz();
    n.punkte.get_mut(&WC).unwrap().hoehe = 0.;
    let a = rechne(n, &strang());
    assert!(meldet(&a, Stufe::Warnung, "Gegenstand 5 · Anschluss liegt"));
}

#[test]
fn fehlende_hoehenangaben_bleiben_offen() {
    for (key, text, wert) in [
        (
            "kanal",
            "Sohlhöhe des Kanals",
            "anschluss_9.hoehe_ueber_kanal",
        ),
        (
            "rueckstau",
            "Rückstauebene fehlt",
            "rueckstau_5.ueber_rueckstauebene",
        ),
        (
            "aussen",
            "Strecke 12 · Außendurchmesser fehlt",
            "decke_12.tiefe",
        ),
        (
            "gelaende",
            "Strecke 9 · Geländehöhe fehlt",
            "deckung_9.ueberdeckung",
        ),
    ] {
        let mut s = strang();
        s.hoehen.angaben.remove(key);
        let a = mit_decke(netz(), &s);
        assert!(meldet(&a, Stufe::Offen, text), "{:?}", a.meldungen);
        assert_eq!(a.wert(wert), None);
        // Der Abfluss hängt nicht von den Höhenangaben ab.
        assert!(a.wert("fuellung_9.fuellungsgrad").is_some());
    }
}

#[test]
fn neue_hoehe_macht_sohle_und_anschluss_veraltet() {
    let s = strang();
    let a = mit_decke(netz(), &s);
    let mut stand = Rechenstand::default();
    stand.uebernehme(a.modell(&s, (1, "A"))).unwrap();
    stand.rechne(VERFAHREN).unwrap();
    let mut n = netz();
    n.punkte.get_mut(&1).unwrap().hoehe = -1.1;
    let neu = mit_decke(n, &s);
    let betroffen = stand.uebernehme(neu.modell(&s, (1, "A"))).unwrap();
    for k in ["sohle_9", "anschluss_9", "fuellung_9", "deckung_9"] {
        assert!(betroffen.contains(k), "{k}");
    }
    assert!(!betroffen.contains("sohle_10") && !betroffen.contains("decke_12"));
    assert_eq!(stand.wert("anschluss_9.hoehe_ueber_kanal"), None);
    stand.rechne(VERFAHREN).unwrap();
    gleich(stand.wert("anschluss_9.hoehe_ueber_kanal").unwrap(), 0.05);
}

/// Decken und Höhen aus einem echten Gebäudemodell.
#[test]
fn decke_aus_dem_gebaeude() {
    let (d, mut b) = crate::wohnhaus::project().unwrap();
    b.network = abwassernetz(&b);
    let alle = decken(&b);
    let h = b.house.as_ref().unwrap();
    assert!(alle.len() == h.levels.len() && alle.len() > 1);
    gleich(alle[1].oben, h.z(1));
    gleich(alle[1].oben - alle[1].unten, h.levels[1].plate.depth());
    let mitte = (alle[1].unten + alle[1].oben) / 2. - h.z(0);
    b.network.probe_hoehe(4, mitte);
    b.network.probe_hoehe(WC, mitte + 0.04);
    b.network.probe_hoehe(WASCHTISCH, mitte + 0.09);
    // Das Prüfnetz liegt am Rand des Hauses. Falleitung und obere Leitungen
    // kommen hier ins Innere.
    let mut n = abwasser(&d, &b).remove(&1).unwrap();
    for (id, x, y) in [
        (3, 2., 3.),
        (4, 2., 3.),
        (8, 2., 3.),
        (WC, 4., 3.),
        (WASCHTISCH, 2., 6.),
    ] {
        n.punkte.get_mut(&id).unwrap().ort = Pt::new(x, y);
    }
    let ganz = alle[1].abschnitte(Pt::new(4., 3.), Pt::new(2., 3.));
    assert_eq!(ganz, [(0., 1.)], "{:?}", alle[1].umriss);
    let a = Auswertung::rechne(n, &strang(), alle.clone(), (1, "A"));
    let text = format!(
        "Strecke 12 · Leitung liegt 110 mm in der Decke oder Bodenplatte unter {}.",
        alle[1].geschoss
    );
    assert!(meldet(&a, Stufe::Warnung, &text), "{:?}", a.meldungen);
}

#[test]
fn laengsschnitt_und_rueckstauebene_eingeben() {
    let mut t = tisch(GROSS);
    let ohne: Vec<Vorgang> = vorgaenge()
        .into_iter()
        .filter(|v| !matches!(v, Vorgang::Hoehen { .. }))
        .collect();
    t.p.abwasser_ausfuehren(&ohne).unwrap();
    t.p.abwasser_oeffnen();
    t.klick("Höhen");
    assert_eq!(t.p.abwasser.reiter, Reiter::Hoehen);
    assert!(t.sieht("Längsschnitt"));
    // Ohne Wahl zeigt der Schnitt den tiefsten Gegenstand.
    assert!(t.sieht("7 · Dusche"));
    assert!(!t.sieht("Rückstauebene 0,00 m"));
    t.p.abwasser_ausfuehren(&vorgaenge()).unwrap();
    assert!(t.sieht("Rückstauebene 0,00 m"));
    t.p.abwasser_tat(Tat::Gegenstand(WC));
    assert!(t.sieht("5 · WC"));
    t.p.history(false);
    assert!(t.p.book.abwasser.straenge[&1].hoehen.is_empty());
}
