//! HEI-02 · Heizflächen am Referenzraum aus HEI-01: 20 °C, 624,352 W,
//! 10,64 m². Datenblattwerte sind frei gewählte Beispielzahlen. Die Sollwerte
//! stehen mit Rechenweg in `Test/HEI-02/Heizflaechen.md`.
use super::*;
use crate::app::Plan;
use crate::detail::{decode, encode};
use crate::heizlast::bilanz::Deckung;
use crate::heizlast::heizflaeche::{Flaechenangabe, Flaechenart};

const LAST: f64 = 624.352;

fn kreis(nr: Option<u32>, vorlauf: f64, ruecklauf: f64) -> Auftrag {
    Auftrag::Heizkreis {
        nr,
        name: "Wohnen".into(),
        vorlauf,
        ruecklauf,
        quelle: quelle(),
    }
}
/// Heizkörper mit 1400 W bei 75/65/20 °C und Exponent 1,3.
fn koerper() -> Flaechenangabe {
    Flaechenangabe {
        lage: None,
        art: Flaechenart::Heizkoerper,
        name: "Heizkörper 1".into(),
        kreis: Some(1),
        werte: BTreeMap::from([
            (Groesse::Normleistung, 1400.),
            (Groesse::Exponent, 1.3),
            (Groesse::Pruefvorlauf, 75.),
            (Groesse::Pruefruecklauf, 65.),
            (Groesse::Pruefraum, 20.),
        ]),
        quelle: Some(quelle()),
    }
}
/// Fußbodenheizung mit K_H = 5 W/(m²K).
fn boden(flaeche: f64, grenze: f64) -> Flaechenangabe {
    Flaechenangabe {
        lage: None,
        art: Flaechenart::Fussbodenheizung,
        name: "Fußbodenheizung 1".into(),
        kreis: Some(1),
        werte: BTreeMap::from([
            (Groesse::Heizflaeche, flaeche),
            (Groesse::Waermekennwert, 5.),
            (Groesse::Grenzwaermestrom, grenze),
        ]),
        quelle: Some(quelle()),
    }
}
fn setzen(raum: &str, nr: Option<u32>, heizflaeche: Flaechenangabe) -> Auftrag {
    Auftrag::Heizflaeche {
        raum: raum.into(),
        nr,
        heizflaeche,
    }
}
/// Referenzraum mit einem Heizkreis und einer Heizfläche.
fn fall(vorlauf: f64, ruecklauf: f64, f: Flaechenangabe) -> Fall {
    let mut fall = Fall::referenz();
    let links = fall.links.clone();
    fall.mit(&[kreis(None, vorlauf, ruecklauf), setzen(&links, None, f)]);
    fall
}
fn deckung(f: &Fall) -> &Deckung {
    f.links().deckung.as_ref().expect("Heizfläche")
}
fn offen_wegen(d: &Deckung, text: &str) {
    assert_eq!((d.leistung, d.rest, d.deckt()), (None, None, None));
    assert!(d.offen.iter().any(|o| o.contains(text)), "{:?}", d.offen);
    assert!(d.text().starts_with("Heizfläche offen"));
}

#[test]
fn heizkoerperfront_bei_raumaenderung() {
    use crate::heizlast::heizflaeche::{Front, Lage};
    let mut neu = koerper();
    let front = Front {
        kante: [Pt::new(1., 0.3), Pt::new(2., 0.3)],
        unten: 0.2,
        hoehe: 0.6,
        quelle: quelle(),
    };
    neu.lage = Some(Lage::Setzen(front.clone()));
    let mut f = fall(55., 45., neu.clone());
    let key = f.links.clone();
    f.mit(&[setzen(&key, Some(1), koerper())]);
    assert_eq!(
        f.h.raeume[&key].heizflaechen[&1].front.as_ref(),
        Some(&front)
    );
    nah(deckung(&f).leistung, 715.028_203_938_068_9);
    let z = f.m.zonen.iter_mut().find(|z| z.key == key).unwrap();
    for p in &mut z.kontur {
        p.x += 4.;
    }
    f.rechne();
    offen_wegen(deckung(&f), "Heizkörperfront");
    assert!(anwenden(&[setzen(&key, Some(1), neu.clone())], &f.m, &f.h).is_err());
    neu.lage = Some(Lage::Entfernen);
    f.mit(&[setzen(&key, Some(1), neu)]);
    assert!(f.h.raeume[&key].heizflaechen[&1].front.is_none());
}

/// Abnahme: derselbe Raum bei 55/45 und 45/35 °C.
#[test]
fn zwei_temperaturniveaus_am_selben_raum() {
    let mut f = fall(55., 45., koerper());
    let d = deckung(&f);
    nah(d.flaechen[0].uebertemperatur, 29.720_134_119_884_62);
    nah(d.leistung, 715.028_203_938_068_9);
    nah(d.rest, 90.676_203_938_068_9);
    nah(d.anteil, 114.523_250_336_039_44);
    assert_eq!(d.deckt(), Some(true));
    assert_eq!(
        f.links().status(),
        "Heizfläche deckt die Heizlast, Reserve 90,7 W"
    );
    nah(f.links().summe, LAST);

    // Nur der Heizkreis ändert sich.
    f.mit(&[kreis(Some(1), 45., 35.)]);
    let d = deckung(&f);
    nah(d.flaechen[0].uebertemperatur, 19.576_151_889_712_175);
    nah(d.leistung, 415.530_304_306_117_6);
    nah(d.rest, -208.821_695_693_882_4);
    assert_eq!(d.deckt(), Some(false));
    assert_eq!(f.links().status(), "Heizfläche zu klein, es fehlen 208,8 W");
    nah(f.links().summe, LAST);
}

/// Grenzfall: Bei 35/28 °C reicht auch die größte sinnvolle Bodenfläche nicht.
/// Nötig wären 11,21 m², der Raum hat 10,64 m².
#[test]
fn fussbodenheizung_ist_bei_niedrigem_vorlauf_zu_klein() {
    let mut f = fall(35., 28., boden(9., 100.));
    let links = f.links.clone();
    let z = &deckung(&f).flaechen[0];
    nah(z.uebertemperatur, 11.135_704_058_598_67);
    nah(z.stromdichte, 55.678_520_292_993_35);
    assert!(
        (z.boden.unwrap() - 25.284_705).abs() < 1e-5,
        "{:?}",
        z.boden
    );
    nah(deckung(&f).leistung, 501.106_682_636_940_15);

    f.mit(&[setzen(&links, Some(1), boden(10., 100.))]);
    nah(deckung(&f).leistung, 556.785_202_929_933_5);
    nah(deckung(&f).rest, -67.566_797_070_066_5);
    assert_eq!(deckung(&f).deckt(), Some(false));

    // Mehr Fläche als Boden geht nicht in die Rechnung.
    f.mit(&[setzen(&links, Some(1), boden(11.25, 100.))]);
    offen_wegen(deckung(&f), "belegt 11,25 m², der Raum hat nur 10,64 m²");

    // Derselbe Raum bei 42/36 °C.
    f.mit(&[
        kreis(Some(1), 42., 36.),
        setzen(&links, Some(1), boden(9., 100.)),
    ]);
    let d = deckung(&f);
    nah(d.flaechen[0].stromdichte, 94.205_208_067_835_22);
    nah(d.leistung, 847.846_872_610_517);
    assert_eq!(d.deckt(), Some(true));
    assert!(f
        .links()
        .hinweise
        .iter()
        .any(|h| h.contains("Wärme nach unten")));
}

/// Über der Grenze des Herstellers oder der Bodentemperatur zählt nichts mehr.
#[test]
fn grenzwaermestromdichte_und_bodentemperatur_begrenzen_die_leistung() {
    let mut f = fall(55., 45., boden(9., 90.));
    let links = f.links.clone();
    let z = &deckung(&f).flaechen[0];
    nah(z.stromdichte, 90.);
    nah(z.leistung, 810.);
    assert!(z.hinweise[0].contains("Der Hersteller lässt höchstens 90,0 W/m² zu"));
    assert!(z.hinweise[0].contains("148,6 W/m²"));

    // 29 °C Boden bei 20 °C Raumluft: 8,92 · 9^1,1.
    let mut mit_boden = boden(9., 120.);
    mit_boden.werte.insert(Groesse::Bodentemperatur, 29.);
    f.mit(&[setzen(&links, Some(1), mit_boden.clone())]);
    let z = &deckung(&f).flaechen[0];
    nah(z.stromdichte, 100.007_279_832_333_75);
    nah(z.boden, 29.);
    assert!(z.hinweise[0].contains("Die zulässige Bodentemperatur lässt"));

    mit_boden.werte.insert(Groesse::Bodentemperatur, 19.);
    f.mit(&[setzen(&links, Some(1), mit_boden)]);
    offen_wegen(deckung(&f), "nicht über der Raumtemperatur");
}

/// Jede fehlende Angabe nennt ihren Grund. Nichts wird als null gerechnet.
#[test]
fn fehlende_angaben_bleiben_offen() {
    for vorlage in [koerper(), boden(9., 100.)] {
        for g in vorlage.art.noetig() {
            let mut a = vorlage.clone();
            a.werte.remove(g);
            let f = fall(55., 45., a);
            offen_wegen(deckung(&f), &format!("{} fehlt", g.name()));
            nah(f.links().summe, LAST);
        }
    }
    let mut ohne = koerper();
    ohne.kreis = None;
    let mut f = fall(55., 45., ohne);
    let links = f.links.clone();
    offen_wegen(deckung(&f), "Heizkreis mit Vorlauf und Rücklauf fehlt");

    // Eine offene Heizfläche macht auch die Summe mit einer zweiten offen.
    f.mit(&[setzen(&links, None, koerper())]);
    let d = deckung(&f);
    offen_wegen(d, "Heizkreis");
    nah(d.flaechen[1].leistung, 715.028_203_938_068_9);

    // Der Rücklauf ist so kalt wie der Raum.
    let f = fall(35., 20., koerper());
    offen_wegen(
        deckung(&f),
        "Der Rücklauf mit 20 °C ist nicht wärmer als der Raum",
    );

    // Ohne Heizlast gibt es die Leistung der Fläche, aber keinen Vergleich.
    let mut f = fall(55., 45., koerper());
    let fenster = bauteile(&f.m, Art::Fenster).remove(0);
    f.mit(&[Auftrag::BauteilLeeren { bauteil: fenster }]);
    let d = deckung(&f);
    nah(d.flaechen[0].leistung, 715.028_203_938_068_9);
    offen_wegen(d, "Heizlast des Raums ist ungeklärt");
}

#[test]
fn heizkreis_wirkt_auf_alle_seine_heizflaechen() {
    let mut f = fall(55., 45., koerper());
    let (links, rechts) = (f.links.clone(), f.rechts.clone());
    f.mit(&[
        setzen(&links, None, koerper()),
        setzen(&rechts, None, koerper()),
    ]);
    nah(deckung(&f).leistung, 2. * 715.028_203_938_068_9);
    let vorher = f.rechts().deckung.clone().unwrap().leistung.unwrap();
    f.mit(&[kreis(Some(1), 45., 35.)]);
    nah(deckung(&f).leistung, 2. * 415.530_304_306_117_6);
    assert!(f.rechts().deckung.clone().unwrap().leistung.unwrap() < vorher);

    let weg = |f: &Fall| anwenden(&[Auftrag::HeizkreisEntfernen { nr: 1 }], &f.m, &f.h);
    assert!(weg(&f).unwrap_err().contains("versorgt noch 3 Heizflächen"));
    let raus = |raum: &str, nr| Auftrag::HeizflaecheEntfernen {
        raum: raum.into(),
        nr,
    };
    f.mit(&[raus(&links, 1), raus(&links, 2), raus(&rechts, 1)]);
    assert!(f.links().deckung.is_none());
    assert_eq!(f.links().status(), "gerechnet");
    assert!(weg(&f).unwrap().0.kreise.is_empty());
}

/// Der rechte Raum erhält 72 W vom wärmeren Nachbarn. Reicht die Heizfläche
/// nur damit, sagt der Raum das.
#[test]
fn deckung_nur_mit_nachbarwaerme_wird_genannt() {
    let mut f = fall(55., 45., koerper());
    let rechts = f.rechts.clone();
    // 400 W liegen zwischen 379,528 W und 451,528 W. Prüfung und Betrieb haben
    // dieselben Temperaturen, die Leistung ist damit die Normleistung.
    let mut a = koerper();
    a.werte.extend([
        (Groesse::Normleistung, 400.),
        (Groesse::Pruefvorlauf, 55.),
        (Groesse::Pruefruecklauf, 45.),
        (Groesse::Pruefraum, 16.),
    ]);
    f.mit(&[setzen(&rechts, None, a)]);
    let d = f.rechts().deckung.clone().unwrap();
    nah(d.leistung, 400.);
    nah(d.rest, 400. - 379.528);
    assert!(
        d.hinweise.iter().any(|h| h.contains("fehlen 51,5 W")),
        "{:?}",
        d.hinweise
    );
}

/// Gegenrechnung ohne Logarithmus: Entlang der Heizfläche fällt die
/// Übertemperatur exponentiell vom Vorlauf zum Rücklauf. Ihr Mittel kommt hier
/// aus der Simpsonregel.
#[test]
fn gegenrechnung_mit_temperaturverlauf() {
    let mittel = |v: f64, r: f64, i: f64| {
        let n = 400;
        let an = |k: usize| (v - i) * ((r - i) / (v - i)).powf(k as f64 / f64::from(n));
        let summe: f64 = (0..=n as usize)
            .map(|k| match k {
                0 => an(k),
                k if k == n as usize => an(k),
                k if k % 2 == 1 => 4. * an(k),
                k => 2. * an(k),
            })
            .sum();
        summe / (3. * f64::from(n))
    };
    let pruefung = mittel(75., 65., 20.);
    let mut f = fall(55., 45., koerper());
    let links = f.links.clone();
    f.mit(&[setzen(&links, None, boden(8., 1000.))]);
    for (v, r) in [(70., 55.), (60., 40.), (50., 30.), (38., 32.), (33., 24.)] {
        f.mit(&[kreis(Some(1), v, r)]);
        let dt = mittel(v, r, 20.);
        let soll = [1400. * (dt / pruefung).powf(1.3), 8. * 5. * dt];
        let d = deckung(&f);
        nah(d.flaechen[0].leistung, soll[0]);
        nah(d.flaechen[1].leistung, soll[1]);
        nah(d.rest, soll[0] + soll[1] - LAST);
    }
    for l in &f.stand.archiv {
        assert!(reproduziere(l, VERFAHREN).unwrap().is_empty());
    }
}

#[test]
fn quelle_nummern_und_grenzen_werden_geprueft() {
    let f = fall(55., 45., koerper());
    let fehler = |a: Auftrag| anwenden(&[a], &f.m, &f.h).unwrap_err();
    assert!(fehler(kreis(None, 45., 45.)).contains("wärmer als der Rücklauf"));
    assert!(fehler(kreis(Some(7), 55., 45.)).contains("Heizkreis fehlt"));
    assert!(fehler(setzen(&f.links, Some(7), koerper())).contains("Heizfläche fehlt"));
    assert!(fehler(setzen("X", None, koerper())).contains("fehlt im Modell"));
    let mut a = koerper();
    a.quelle = None;
    assert!(fehler(setzen(&f.links, None, a.clone())).contains("Quelle fehlt"));
    a.quelle = Some(quelle());
    a.kreis = Some(9);
    assert!(fehler(setzen(&f.links, None, a)).contains("Heizkreis fehlt"));
    let mut a = koerper();
    a.werte.insert(Groesse::Waermekennwert, 5.);
    assert!(fehler(setzen(&f.links, None, a)).contains("gehört nicht zu Heizkörper"));

    // Ein geänderter Wert erhält die neue Quelle, die anderen behalten ihre.
    let mut a = koerper();
    a.werte.insert(Groesse::Normleistung, 1500.);
    a.quelle = Some(Quelle {
        titel: "Neues Datenblatt".into(),
        stand: "Index B".into(),
    });
    let (h, _) = anwenden(&[setzen(&f.links, Some(1), a)], &f.m, &f.h).unwrap();
    let werte = &h.raeume[&f.links].heizflaechen[&1].werte;
    assert_eq!(werte[&Groesse::Normleistung].quelle.stand, "Index B");
    assert_eq!(werte[&Groesse::Exponent].quelle, quelle());
}

/// Der Agent nutzt dieselbe Vorschau. Übernahme, Rücknahme und Speichern
/// behandeln Heizkreis und Heizfläche zusammen als einen Schritt.
#[test]
fn agent_vorschau_ruecknahme_und_speichern() {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.replace(zeichnung(3.), "HEI-02");
    let raum = Raumhuelle::lesen(&p.doc, &p.book).zonen[0].key.clone();
    let q = serde_json::json!({"titel": "Beispielvorgabe", "stand": "Index A"});
    for a in [
        serde_json::json!({"auftrag": "heizkreis", "name": "Wohnen",
            "vorlauf": 55., "ruecklauf": 45., "quelle": q}),
        serde_json::json!({"auftrag": "heizflaeche", "raum": raum, "heizflaeche": {
            "art": "heizkoerper", "name": "Heizkörper 1", "kreis": 1,
            "werte": {"normleistung": 1400., "exponent": 1.3, "pruefvorlauf": 75.,
                "pruefruecklauf": 65., "pruefraum": 20.},
            "quelle": q}}),
    ] {
        p.heizlast_json(&a.to_string()).unwrap();
    }
    assert!(p.book.heizung.is_empty() && p.heizlast.pending());
    p.heizlast_uebernehmen().unwrap();
    assert_eq!(p.book.heizung.eingabe, 1, "ein Schritt, eine Revision");
    let gesetzt = p.book.heizung.clone();
    assert_eq!(gesetzt.raeume[&raum].heizflaechen[&1].werte.len(), 5);
    p.history(false);
    assert!(p.book.heizung.is_empty());
    p.history(true);
    let datei = encode(&p.doc, &p.book);
    assert_eq!(decode(datei.as_bytes()).unwrap().1.heizung, gesetzt);
}

/// Projektdateien aus HEI-01 kennen weder Heizkreise noch Heizflächen und
/// bleiben beim Speichern unverändert.
#[test]
fn aeltere_heizlast_ohne_heizflaechen_bleibt_lesbar() {
    let f = Fall::referenz();
    let text = serde_json::to_string(&f.h).unwrap();
    assert!(!text.contains("kreise") && !text.contains("heizflaechen"));
    assert_eq!(serde_json::from_str::<Heizung>(&text).unwrap(), f.h);
    assert!(f.links().deckung.is_none());
    assert_eq!(f.links().status(), "gerechnet");
}

#[test]
fn tabelle_nennt_heizflaeche_und_deckung() {
    let f = fall(45., 35., koerper());
    let t = f.b.text();
    assert!(t.contains("Heizkörper 1\tHeizkörper\tWohnen · 45/35 °C\t19,6\t415,5\t"));
    assert!(t.contains("Deckung\tHeizfläche zu klein, es fehlen 208,8 W"));
}
