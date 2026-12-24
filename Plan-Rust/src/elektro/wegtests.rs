//! Rechenproben ELT-05. Handliste, Grenzfälle und Gegenrechnung stehen in
//! `Test/ELT-05/Verlegeweg.md`.
use super::laengen::{aktualisiere, leitung_schritt, Laenge, NETZ_SCHRITT, VERFAHREN};
use super::leitungsansicht::querschnitt;
use super::tests::{haus, klick, leuchten, nah, ort, referenz, vorgaenge, REIHUM};
use super::wege::{verlege, Verlegung};
use super::*;
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Kind},
    rechnung::{reproduziere, Rechenstand, Zustand},
};
use eframe::egui;

const PLANUNG: &str = "Synthetische Elektroplanung";

fn angabe(text: &str) -> Option<Angabe> {
    Some(Angabe {
        text: text.into(),
        quelle: PLANUNG.into(),
        stand: "Probe 1".into(),
    })
}
fn mm2(wert: f64) -> Option<Beleg> {
    Some(Beleg {
        wert,
        quelle: PLANUNG.into(),
        stand: "Probe 1".into(),
    })
}
/// Frei gewählte Bezeichnungen ohne Bezug zu einer Norm oder einem Produkt.
fn angaben(nr: u16) -> [Vorgang; 3] {
    [
        Vorgang::LeitungstypSetzen {
            kreis: nr,
            angabe: angabe("Prüfleitung dreiadrig"),
        },
        Vorgang::QuerschnittSetzen {
            kreis: nr,
            beleg: mm2(1.5),
        },
        Vorgang::VerlegeartSetzen {
            kreis: nr,
            angabe: angabe("Prüfverlegung auf Trasse"),
        },
    ]
}
fn rechne(e: &Elektro, m: &Modellstand) -> (Verlegung, Rechenstand) {
    let v = verlege(e, m);
    let mut s = Rechenstand::default();
    aktualisiere(&mut s, e, m, &v).expect("Leitungslängen");
    for (k, x) in &s.ergebnisse {
        assert_eq!(x.zustand, Zustand::Gueltig, "{k}");
    }
    (v, s)
}
fn laenge(s: &Rechenstand, nr: u16) -> Laenge {
    Laenge::lies(s, nr).unwrap_or_else(|| panic!("Stromkreis {nr} ohne gültige Länge"))
}
fn netzwert(s: &Rechenstand, name: &str) -> f64 {
    s.wert(&format!("{NETZ_SCHRITT}.{name}")).unwrap()
}
/// Strecke, die im genannten Geschoss beginnt und ins nächste steigt.
fn steigstrecke(b: &Book, m: &Modellstand, ix: usize) -> u32 {
    let name = b.level_name(ix);
    *m.netz
        .strecken
        .iter()
        .find(|(_, s)| s.geschosse == 1 && m.netz.punkte[&s.von].ebenenname == name)
        .expect("Steigstrecke")
        .0
}

/// Synthetisches Netz ohne die Punkte des Wohnhauses. Lage in Geschoss, X, Y
/// und Höhe über FFB.
pub(super) struct Probe {
    pub d: Doc,
    pub b: Book,
}
impl Probe {
    pub fn neu() -> Self {
        let (d, mut b) = haus();
        b.network = Default::default();
        Self { d, b }
    }
    pub fn punkt(&mut self, rolle: &str, lage: (usize, f64, f64, f64)) -> u32 {
        let mut n = std::mem::take(&mut self.b.network);
        let id = n.probe_punkt(&self.b, rolle, lage);
        self.b.network = n;
        id
    }
    pub fn strecke(&mut self, von: u32, nach: u32) -> u32 {
        let mut n = std::mem::take(&mut self.b.network);
        let id = n.probe_strecke(&self.b, von, nach);
        self.b.network = n;
        id
    }
    pub fn modell(&self) -> Modellstand {
        Modellstand::lies(&self.d, &self.b)
    }
}
/// Verteiler 1 an der Zentrale, dazu je Eintrag ein Stromkreis.
pub(super) fn verteilen(m: &Modellstand, zentrale: Option<u32>, kreise: &[&[u32]]) -> Elektro {
    let mut liste = vec![Vorgang::VerteilerSetzen {
        verteiler: 1,
        name: "Prüfverteiler".into(),
        netzpunkt: zentrale,
        einspeisung: None,
    }];
    for (i, punkte) in kreise.iter().enumerate() {
        let nr = i as u16 + 1;
        liste.push(Vorgang::KreisSetzen {
            kreis: nr,
            name: format!("Prüfkreis {nr}"),
            verteiler: 1,
            phase: Some(Phase::L1),
        });
        liste.push(Vorgang::Zuordnen {
            verbraucher: punkte.iter().map(|p| format!("net/{p}")).collect(),
            kreis: nr,
            phase: None,
        });
    }
    Vorgang::alle(&liste, &Elektro::default(), m)
        .expect("Prüfverteilung")
        .0
}

/// Handliste in mm aus den Koordinaten des Übungshauses.
#[test]
fn wohnhaus_nach_handliste_mit_steigstrecken() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    // Zentrale bis Steigzone UG: √(920² + 680²) = 1144.
    let zuleitung: i32 = 1144;
    // UG bis EG: 2550 + 330 = 2880. EG bis OG: 3000 + 330 = 3330.
    let steigen: [i32; 3] = [0, 2880, 2880 + 3330];
    let leuchten: [&[i32]; 3] = [
        &[3320, 6454, 4849, 5925],
        &[3320, 6454, 4849, 7015, 8590],
        &[3320, 6454, 4849, 5925],
    ];
    let (v, s) = rechne(&referenz(&m, REIHUM), &m);
    assert!(v.befunde.is_empty(), "{:?}", v.befunde);
    let mut summe = 0.;
    for (ix, soll) in leuchten.into_iter().enumerate() {
        let l = laenge(&s, ix as u16 + 1);
        let gesamt = zuleitung + steigen[ix] + soll.iter().sum::<i32>();
        // Höchstens sieben auf 1 mm gerundete Einzelwerte.
        assert!(
            (l.gesamt * 1000. - f64::from(gesamt)).abs() < 4.,
            "Geschoss {ix} · {} m statt {gesamt} mm",
            l.gesamt
        );
        nah(l.steigstrecke, f64::from(steigen[ix]) / 1000.);
        nah(l.im_geschoss + l.steigstrecke, l.gesamt);
        let weit = zuleitung + steigen[ix] + soll.iter().max().unwrap();
        assert!((l.laengster_weg * 1000. - f64::from(weit)).abs() < 2.);
        assert_eq!(
            (l.verbraucher, l.ohne_weg, l.ohne_angabe),
            (soll.len(), 0, 3)
        );
        assert!(!l.geklaert());
        summe += l.gesamt;
    }
    // Jede Strecke des Netzes einmal: 78,678 m. Die Stromkreise nutzen die
    // Zuleitung dreimal und die Steigstrecke bis EG zweimal.
    assert_eq!(m.netz.strecken.len(), 16);
    assert!((netzwert(&s, "belegt") - 78.678).abs() < 0.006);
    nah(netzwert(&s, "frei"), 0.);
    nah(netzwert(&s, "steigstrecke"), 6.21);
    let doppelt = summe - netzwert(&s, "belegt");
    assert!((doppelt - (2. * 1.144 + 2.88)).abs() < 0.002);

    let lauf = s.ergebnisse[&leitung_schritt(2)].gueltig().unwrap();
    let steig = steigstrecke(&b, &m, 0);
    assert_eq!(
        lauf.zwischenwerte[&format!("strecke/{steig}/laenge")].1,
        "m"
    );
    nah(
        lauf.zwischenwerte[&format!("strecke/{steig}/laenge")].0,
        2.88,
    );
    assert_eq!(
        lauf.zwischenwerte
            .keys()
            .filter(|k| k.starts_with("weg/"))
            .count(),
        5
    );
}

/// Gegenrechnung ohne Leitungsnetz und ohne Rechenschritte: Leuchten aus der
/// Zeichnung, Höhen aus dem Geschossaufbau, Koordinaten ganzzahlig in mm.
#[test]
fn unabhaengige_gegenrechnung_aus_zeichnung_und_geschossaufbau() {
    let (d, b) = haus();
    let h = b.house.as_ref().unwrap();
    let mm = |v: f64| (v * 1000.).round() as i64;
    let hypotenuse = |a: i64, b: i64| ((a * a + b * b) as f64).sqrt();
    let (_, s) = {
        let m = Modellstand::lies(&d, &b);
        rechne(&referenz(&m, REIHUM), &m)
    };
    let mut steigen = 0;
    for ix in 0..3 {
        if ix > 0 {
            let boden = &h.levels[ix].plate;
            steigen += mm(h.levels[ix - 1].clear) + mm(boden.slab) + mm(boden.finish);
        }
        // Zentrale (6,12 | 2,50 | 1,60), Steigzone (6,12 | 1,58 | 2,28).
        let mut soll = hypotenuse(2500 - 1580, 2280 - 1600) + steigen as f64;
        for i in h.doc(&d, ix).items.iter().filter(|i| i.kind == Kind::Light) {
            soll += hypotenuse(mm(i.a.x) - 6120, mm(i.a.y) - 1580);
        }
        nah(laenge(&s, ix as u16 + 1).gesamt, soll / 1000.);
    }
}

#[test]
fn grenzfall_senkrechte_und_schraege_steigstrecke() {
    let mut p = Probe::neu();
    let z = p.punkt("Zentrale", (0, 2., 2., 1.));
    // Senkrecht über zwei Geschosse, ohne waagerechten Anteil.
    let oben = p.punkt("Verbraucher", (2, 2., 2., 1.));
    // 6 m und 8 m im Grundriss, gleiche Höhe: 10 m.
    let eben = p.punkt("Verbraucher", (0, 8., 10., 1.));
    // Schräg ins EG: 3,84 m waagerecht und 2,88 m hoch ergeben 4,80 m.
    let schraeg = p.punkt("Verbraucher", (1, 5.84, 2., 1.));
    for ziel in [oben, eben, schraeg] {
        p.strecke(z, ziel);
    }
    let m = p.modell();
    let e = verteilen(&m, Some(z), &[&[oben], &[eben], &[schraeg]]);
    let (v, s) = rechne(&e, &m);
    let [a, b, c] = [1, 2, 3].map(|nr| laenge(&s, nr));
    nah(a.gesamt, 6.21);
    nah(a.steigstrecke, 6.21);
    nah(b.gesamt, 10.);
    nah(b.steigstrecke, 0.);
    nah(c.gesamt, 4.8);
    nah(c.steigstrecke, 4.8);
    for l in [a, b, c] {
        nah(l.laengster_weg, l.gesamt);
    }
    // Die Leuchten des Hauses sind keinem Stromkreis zugeordnet. Sie erzeugen
    // hier keinen Befund, sie stehen unter „ohne Stromkreis“.
    assert!(v.befunde.is_empty());
}

#[test]
fn unterbrochene_steigstrecke_wird_am_abbruch_verortet() {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    let steig = steigstrecke(&b, &m, 0);
    let abbruch = m.netz.strecken[&steig].nach;
    b.network.probe_trennen(steig);
    let m = Modellstand::lies(&d, &b);
    let (v, s) = rechne(&e, &m);
    // UG bleibt vollständig, EG und OG haben keinen Weg.
    assert_eq!((laenge(&s, 1).verbraucher, laenge(&s, 1).ohne_weg), (4, 0));
    for (nr, n) in [(2, 5), (3, 4)] {
        let l = laenge(&s, nr);
        assert_eq!((l.verbraucher, l.ohne_weg), (0, n));
        nah(l.gesamt, 0.);
        assert!(!l.geklaert() && !l.warnungen.is_empty());
        let stellen: Vec<_> = v.befunde.iter().filter(|x| x.kreis == Some(nr)).collect();
        assert_eq!(stellen.len(), 1);
        assert_eq!(stellen[0].ziel, Some(Ziel::Netzpunkt(abbruch)));
        assert!(stellen[0].text.contains("fehlt die Zuleitung"));
        assert!(
            stellen[0].ort.contains(&b.level_name(1)),
            "{}",
            stellen[0].ort
        );
        assert!(stellen[0].ort.contains("X 6,12 m, Y 1,58 m, Höhe 2,28 m"));
    }
    // Steigstrecke EG bis OG, fünf Leuchten im EG und vier im OG.
    let frei: Vec<_> = v.befunde.iter().filter(|x| x.kreis.is_none()).collect();
    assert_eq!((frei.len(), v.frei.len()), (10, 10));
    assert!(
        frei.iter()
            .all(|x| x.text.contains("unterbrochenen Weg")
                && matches!(x.ziel, Some(Ziel::Strecke(_))))
    );
    nah(netzwert(&s, "anzahl_frei"), 10.);
    nah(netzwert(&s, "belegt"), laenge(&s, 1).gesamt);
}

#[test]
fn nicht_eindeutige_und_fremde_wege_bleiben_offen() {
    let mut p = Probe::neu();
    let z = p.punkt("Zentrale", (0, 1., 1., 1.));
    let fremd = p.punkt("Zentrale", (0, 9., 1., 1.));
    // Zwei Zuleitungen am selben Verbraucher.
    let [a, b] = [(0, 1., 4., 1.), (0, 4., 1., 1.)].map(|o| p.punkt("Abzweig", o));
    let doppelt = p.punkt("Verbraucher", (0, 4., 4., 1.));
    for (von, nach) in [(z, a), (z, b), (a, doppelt), (b, doppelt)] {
        p.strecke(von, nach);
    }
    // Ring ohne Zentrale.
    let ring = [(0, 6., 6., 1.), (0, 8., 6., 1.), (0, 8., 7., 1.)].map(|o| p.punkt("Abzweig", o));
    let im_ring = p.punkt("Verbraucher", (0, 10., 7., 1.));
    for (von, nach) in [
        (ring[0], ring[1]),
        (ring[1], ring[2]),
        (ring[2], ring[0]),
        (ring[2], im_ring),
    ] {
        p.strecke(von, nach);
    }
    let anderer = p.punkt("Verbraucher", (0, 9., 3., 1.));
    p.strecke(fremd, anderer);
    // Strecke vom Verbraucher zur Zentrale statt umgekehrt.
    let verkehrt = p.punkt("Verbraucher", (0, 2., 1., 1.));
    p.strecke(verkehrt, z);
    let lose = p.punkt("Verbraucher", (0, 2., 6., 1.));
    let ende = p.punkt("Offenes Ende", (0, 1., 7., 1.));
    let offen = p.strecke(a, ende);

    let m = p.modell();
    let faelle = [doppelt, im_ring, anderer, verkehrt, lose];
    let kreise: Vec<&[u32]> = faelle.iter().map(std::slice::from_ref).collect();
    let e = verteilen(&m, Some(z), &kreise);
    let (v, s) = rechne(&e, &m);
    let erwartet = [
        ("Mehrere Zuleitungen", Some(doppelt)),
        ("bilden einen Ring", Some(ring[2])),
        ("der Stromkreis gehört zu „Prüfverteiler“", Some(fremd)),
        ("fehlt die Zuleitung", Some(verkehrt)),
        ("fehlt die Zuleitung", Some(lose)),
    ];
    for (i, (grund, punkt)) in erwartet.into_iter().enumerate() {
        let nr = i as u16 + 1;
        let x = v.befunde.iter().find(|x| x.kreis == Some(nr)).unwrap();
        assert!(x.text.contains(grund), "{}", x.text);
        assert_eq!(x.ziel, punkt.map(Ziel::Netzpunkt), "{}", x.text);
        let l = laenge(&s, nr);
        assert_eq!((l.gesamt, l.verbraucher, l.ohne_weg), (0., 0, 1));
    }
    let x = v
        .befunde
        .iter()
        .find(|x| x.ziel == Some(Ziel::Strecke(offen)))
        .unwrap();
    assert!(x.text.contains("Offenes Ende"));

    // Ohne Zentrale am Verteiler gibt es keinen Anfang.
    let e = verteilen(&m, None, &[&[anderer]]);
    let v = verlege(&e, &m);
    assert!(v.befunde[0].text.contains("keine Zentrale"));
    // Ein Punkt ohne gültiges Geschoss hat keine messbare Strecke.
    let mut ohne = m.clone();
    ohne.netz.punkte.get_mut(&anderer).unwrap().fehler = Some("Das Geschoss fehlt.".into());
    let e = verteilen(&ohne, Some(fremd), &[&[anderer]]);
    let (v, _) = rechne(&e, &ohne);
    assert_eq!(v.kreise[&1].offen.len(), 1);
    assert!(v.befunde.iter().any(|x| x.text.contains("Länge offen")));
}

#[test]
fn verbraucher_ohne_netzpunkt_oder_objekt_werden_genannt() {
    let (d, mut b) = haus();
    let voll = Modellstand::lies(&d, &b);
    let e = referenz(&voll, REIHUM);
    b.network = Default::default();
    // Ohne Netz: Zuordnung bleibt, der Verteiler verweist ins Leere.
    let m = Modellstand::lies(&d, &b);
    let (v, s) = rechne(&e, &m);
    assert_eq!(laenge(&s, 2).ohne_weg, 5);
    assert!(!s.ergebnisse.contains_key(NETZ_SCHRITT));
    let x = v.befunde.iter().find(|x| x.kreis == Some(2)).unwrap();
    assert!(x.text.contains("5 Verbraucher") && x.text.contains("Kein Punkt"));
    assert!(matches!(x.ziel, Some(Ziel::Bauteil(1, _))));

    let mut fehlt = voll;
    let key = leuchten(&fehlt, 0)[0].clone();
    fehlt.verbraucher.remove(&key);
    let (v, s) = rechne(&e, &fehlt);
    assert_eq!((laenge(&s, 1).verbraucher, laenge(&s, 1).ohne_weg), (3, 1));
    let x = v.befunde.iter().find(|x| x.kreis == Some(1)).unwrap();
    assert!(x.text.contains("Objekt fehlt") && x.ziel.is_none());
}

#[test]
fn leitungsangaben_brauchen_quelle_und_bleiben_beim_kreis() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    let (e, text) = Vorgang::alle(&angaben(2), &e, &m).unwrap();
    assert!(text.contains("1,50 mm² aus Synthetische Elektroplanung"));
    let (_, s) = rechne(&e, &m);
    let l = laenge(&s, 2);
    assert!(l.geklaert() && l.warnungen.is_empty());
    assert_eq!(laenge(&s, 1).ohne_angabe, 3);
    let lauf = s.ergebnisse[&leitung_schritt(2)].gueltig().unwrap();
    let q = &lauf.eingaben["leitung/002/angabe/querschnitt"];
    assert_eq!((q.wert, q.einheit.as_str()), (1.5, "mm²"));
    assert_eq!(q.herkunft.stand, format!("{PLANUNG} · Probe 1"));
    assert_eq!(
        lauf.eingaben["leitung/002/angabe/typ"].herkunft.objekt,
        "Leitungstyp Prüfleitung dreiadrig"
    );
    // Umbenennen lässt die Angaben stehen.
    let (neu, _) = Vorgang::KreisSetzen {
        kreis: 2,
        name: "Licht Erdgeschoss".into(),
        verteiler: 1,
        phase: Some(Phase::L2),
    }
    .anwenden(&e, &m)
    .unwrap();
    assert_eq!(neu.kreise[&2].leitung, e.kreise[&2].leitung);
    let (weg, _) = Vorgang::VerlegeartSetzen {
        kreis: 2,
        angabe: None,
    }
    .anwenden(&e, &m)
    .unwrap();
    assert!(weg.kreise[&2].leitung.verlegeart.is_none());

    for wert in [0., -1.5, f64::NAN, f64::INFINITY, 2000.1] {
        let v = Vorgang::QuerschnittSetzen {
            kreis: 1,
            beleg: mm2(wert),
        };
        assert!(v.anwenden(&e, &m).is_err(), "{wert}");
    }
    for (text, quelle) in [
        ("", PLANUNG),
        ("Prüfleitung", ""),
        ("Prüfleitung", "ohne Quelle"),
    ] {
        let v = Vorgang::LeitungstypSetzen {
            kreis: 1,
            angabe: Some(Angabe {
                text: text.into(),
                quelle: quelle.into(),
                stand: "Probe 1".into(),
            }),
        };
        assert!(v.anwenden(&e, &m).is_err(), "{text} · {quelle}");
    }
    let fehlt = Vorgang::QuerschnittSetzen {
        kreis: 77,
        beleg: mm2(1.5),
    };
    assert!(fehlt
        .anwenden(&e, &m)
        .unwrap_err()
        .contains("gibt es nicht"));
    assert_eq!(querschnitt(" 2,5 "), Some(2.5));
    for text in ["", "0", "-1", "zwei", "NaN", "inf", "2000,1"] {
        assert_eq!(querschnitt(text), None, "{text}");
    }
}

#[test]
fn nur_betroffene_laengen_werden_neu_gerechnet() {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    let mut s = rechne(&e, &m).1;
    let alt = s.ergebnisse[&leitung_schritt(3)].gueltig().unwrap().clone();
    // Eine andere Phase ändert keine Länge.
    let (phase, _) = Vorgang::KreisSetzen {
        kreis: 2,
        name: "Licht EG".into(),
        verteiler: 1,
        phase: Some(Phase::L3),
    }
    .anwenden(&e, &m)
    .unwrap();
    let v = verlege(&phase, &m);
    assert!(aktualisiere(&mut s, &phase, &m, &v).unwrap().is_empty());
    let (typ, _) = angaben(2)[0].anwenden(&phase, &m).unwrap();
    assert_eq!(
        aktualisiere(&mut s, &typ, &m, &v).unwrap(),
        [leitung_schritt(2)]
    );
    // Ohne die Steigstrecke zum OG ändern sich nur dieser Kreis und das Netz.
    let steig = steigstrecke(&b, &m, 1);
    b.network.probe_trennen(steig);
    let kurz = Modellstand::lies(&d, &b);
    let v = verlege(&typ, &kurz);
    assert_eq!(
        aktualisiere(&mut s, &typ, &kurz, &v).unwrap(),
        [leitung_schritt(3), NETZ_SCHRITT.to_string()]
    );
    let neu = s.ergebnisse[&leitung_schritt(3)].gueltig().unwrap();
    assert_ne!(neu.eingabe_hash, alt.eingabe_hash);
    assert!(s.archiv.iter().any(|l| l.id == alt.id));
    assert!(reproduziere(&alt, VERFAHREN).unwrap().is_empty());
    s.pruefe().unwrap();
}

#[test]
fn leitungsangaben_speichern_laden_und_alte_verteilung() {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    b.elektro = referenz(&m, REIHUM);
    // Eine Verteilung ohne Leitungsangaben bleibt in der bisherigen Form.
    let alt = serde_json::to_string(&b.elektro).unwrap();
    assert!(!alt.contains("\"leitung\""));
    assert_eq!(serde_json::from_str::<Elektro>(&alt).unwrap(), b.elektro);
    b.elektro = Vorgang::alle(&angaben(3), &b.elektro, &m).unwrap().0;
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, b.elektro);
    let soll = laenge(&rechne(&b.elektro, &m).1, 3);
    let m2 = Modellstand::lies(&d2, &b2);
    assert_eq!(laenge(&rechne(&b2.elektro, &m2).1, 3), soll);
    let l = &mut b.elektro.kreise.get_mut(&3).unwrap().leitung;
    l.querschnitt.as_mut().unwrap().wert = 0.;
    assert!(crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).is_err());
}

/// Wohnhaus mit übernommener Verteilung. `getrennt` entfernt die Steigstrecke
/// vom UG ins EG. Liefert auch den Punkt, an dem der Weg dann abbricht.
fn plan(c: &egui::Context, getrennt: bool) -> (Plan, u32) {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    b.elektro = referenz(&m, REIHUM);
    let steig = steigstrecke(&b, &m, 0);
    if getrennt {
        b.network.probe_trennen(steig);
    }
    let mut p = Plan::new(c);
    p.load_project(d, b, "Wohnhaus");
    (p, m.netz.strecken[&steig].nach)
}

#[test]
fn agent_setzt_leitungsangaben_mit_vorschau_und_ruecknahme() {
    let (mut p, _) = plan(&egui::Context::default(), false);
    let vorher = p.book.elektro.clone();
    p.elektro_vorschlag(
        r#"[{"vorgang":"leitungstyp_setzen","kreis":1,"angabe":{"text":"Prüfleitung","quelle":"Synthetische Elektroplanung","stand":"Probe 1"}},
            {"vorgang":"querschnitt_setzen","kreis":1,"beleg":{"wert":2.5,"quelle":"Synthetische Elektroplanung","stand":"Probe 1"}},
            {"vorgang":"verlegeart_setzen","kreis":1,"angabe":{"text":"Prüfverlegung","quelle":"Synthetische Elektroplanung","stand":"Probe 1"}}]"#,
    )
    .unwrap();
    assert!(p.elektro.pending());
    assert_eq!(p.book.elektro, vorher);
    assert!(laenge(&p.elektro.wegstand, 1).geklaert());
    p.elektro_uebernehmen().unwrap();
    let l = p.book.elektro.kreise[&1].leitung.clone();
    assert_eq!(l.querschnitt.as_ref().unwrap().wert, 2.5);
    p.history(false);
    assert_eq!(p.book.elektro, vorher);
    p.history(true);
    assert_eq!(p.book.elektro.kreise[&1].leitung, l);
}

#[test]
fn sprung_zur_strecke_und_von_der_offenen_stelle_zum_netzpunkt() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let (mut p, abbruch) = plan(&c, true);
    let strecke = *Modellstand::lies(&p.doc, &p.book)
        .netz
        .strecken
        .keys()
        .next()
        .unwrap();
    p.open_elektro();
    p.elektro_zeigen(Ziel::Strecke(strecke)).unwrap();
    assert!(p.network.open && !p.elektro.open);
    assert_eq!(p.network.probe_auswahl(), Some(strecke));
    assert!(p.elektro_zeigen(Ziel::Strecke(u32::MAX)).is_err());

    let (mut p, _) = plan(&c, true);
    p.open_elektro();
    klick(&c, &mut p, size, "Leitungen");
    klick(&c, &mut p, size, "E-02  Licht EG");
    klick(&c, &mut p, size, "Im Leitungsnetz zeigen");
    assert!(p.network.open && !p.elektro.open);
    assert_eq!(p.network.probe_auswahl(), Some(abbruch));
}

#[test]
fn leitungsansicht_passt_in_die_fenstergroessen() {
    for size in [
        egui::vec2(1440., 900.),
        egui::vec2(1280., 720.),
        egui::vec2(1024., 620.),
    ] {
        let c = egui::Context::default();
        let (mut p, _) = plan(&c, false);
        p.open_elektro();
        klick(&c, &mut p, size, "Leitungen");
        klick(&c, &mut p, size, "E-01  Licht UG");
        for text in [
            "Verbraucher und Verteilung",
            "Verteilung",
            "Verbraucher",
            "Länge",
            "Steigstrecke",
            "Länge 21,69 m",
            "Aus dem Modell ergänzen",
            "Schließen",
        ] {
            assert!(
                ort(&c, &mut p, size, text).is_some(),
                "{text} sichtbar bei {size:?}"
            );
        }
    }
    // Im schmalen Fenster bleiben Titel, alle Ansichten und die Stromkreise da.
    let c = egui::Context::default();
    let size = egui::vec2(720., 640.);
    let (mut p, _) = plan(&c, false);
    p.open_elektro();
    klick(&c, &mut p, size, "Leitungen");
    for text in [
        "Verbraucher und Verteilung",
        "Verteilung",
        "Leitungen",
        "Verbraucher",
        "E-01  Licht UG",
        "Länge",
    ] {
        assert!(
            ort(&c, &mut p, size, text).is_some(),
            "{text} sichtbar bei {size:?}"
        );
    }
}

/// Dieselbe Verteilung wie in ELT-04 lässt sich weiter als Liste anlegen.
#[test]
fn vorgaenge_aus_elt_04_bleiben_lesbar() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let json = serde_json::to_string(&vorgaenge(&m, REIHUM)).unwrap();
    let liste = Vorgang::aus_json(&json).unwrap();
    let (e, _) = Vorgang::alle(&liste, &Elektro::default(), &m).unwrap();
    assert_eq!(e, referenz(&m, REIHUM));
    assert!(e.kreise.values().all(|k| k.leitung.is_empty()));
}
