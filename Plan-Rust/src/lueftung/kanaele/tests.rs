//! LUE-04 · Prüffälle. Alle Maße, Beiwerte und Reibungsangaben sind frei
//! gewählte Beispielzahlen ohne Bezug zu einer Norm oder Tabelle. Die
//! Referenzwerte sind von Hand gerechnet, die Gegenrechnung nutzt andere
//! Formeln als der Rechenkern.
use super::aufbau::aufbau;
use super::auftrag::{anwenden, Kanalauftrag};
use super::auswertung::{Auswertung, Ort};
use super::eingabe::{zahl_lesen, Felder};
use super::netz::Lage;
use super::rechnen::VERFAHREN;
use super::*;
use crate::app::Plan;
use crate::detail::{decode, encode, Book};
use crate::kern::Pt;
use crate::lueftung::grundlage::{kurz, Geschossort, Modell, Raumort};
use crate::netze::luftkanal::pruefstrang;
use crate::rechnung::{reproduziere, Rechenstand};
use eframe::egui::Context;

fn quelle() -> Quelle {
    Quelle {
        titel: "Beispieldatenblatt".into(),
        stand: "Index A".into(),
    }
}
fn nah(ist: Option<f64>, soll: f64) {
    let ist = ist.unwrap_or_else(|| panic!("offen statt {soll}"));
    assert!((ist - soll).abs() < 1e-9, "{ist} statt {soll}");
}

/// Strang aus Punkten (Nummer, Art, Lage) und Strecken (Nummer, von, nach,
/// Länge). Die Länge ist frei wählbar, damit die Handrechnung glatt bleibt.
fn netz(punkte: &[(u32, Punktart, f64, f64)], strecken: &[(u32, u32, u32, f64)]) -> Kanalnetz {
    Kanalnetz {
        kennung: "zu-1".into(),
        name: "Zuluft 01".into(),
        zuluft: true,
        punkte: punkte
            .iter()
            .map(|(id, art, x, y)| {
                let p = Punkt {
                    name: format!("{art:?} {id}"),
                    art: *art,
                    bogen: false,
                    geschoss: 0,
                    ort: Pt::new(*x, *y),
                    hoehe: 2.5,
                    menge: None,
                    hinweis: None,
                };
                (*id, p)
            })
            .collect(),
        strecken: strecken
            .iter()
            .map(|(id, von, nach, laenge)| {
                let s = Strecke {
                    von: *von,
                    nach: *nach,
                    laenge: *laenge,
                    aussen: [400., 400.],
                };
                (*id, s)
            })
            .collect(),
    }
}
/// Quadratische Räume mit zwei Metern Kantenlänge um die genannten Punkte.
fn lage(n: Kanalnetz, raeume: &[(&str, f64, f64)]) -> Lage {
    Lage {
        netze: vec![n],
        modell: Modell {
            kennung: "PRUEFMODELL".into(),
            index: "A".into(),
            geschosse: vec![Geschossort {
                name: "EG".into(),
                teil: "teil-0".into(),
            }],
            raeume: raeume
                .iter()
                .map(|(name, x, y)| Raumort {
                    ix: 0,
                    key: name.to_string(),
                    kurz: kurz(name),
                    name: name.to_string(),
                    flaeche: 4.,
                    mitte: Pt::new(*x, *y),
                    kontur: vec![
                        Pt::new(x - 1., y - 1.),
                        Pt::new(x + 1., y - 1.),
                        Pt::new(x + 1., y + 1.),
                        Pt::new(x - 1., y + 1.),
                    ],
                })
                .collect(),
            tueren: vec![],
        },
    }
}
/// Zuluft je Raum wie aus LUE-03.
fn luft(raeume: &[(&str, f64)]) -> Lueftung {
    let mut l = Lueftung {
        eingabe: 1,
        ..Default::default()
    };
    for (name, wert) in raeume {
        l.raeume.insert(
            name.to_string(),
            Raumluft {
                name: name.to_string(),
                zuluft: Some(Sollwert {
                    wert: *wert,
                    quelle: quelle(),
                    eingabe: 1,
                    flaeche: None,
                }),
                abluft: None,
            },
        );
    }
    l
}

fn dichte(wert: f64) -> Kanalauftrag {
    Kanalauftrag::Dichte {
        strang: "zu-1".into(),
        wert,
        quelle: Some(quelle()),
    }
}
fn rund(strecke: u32, d: f64, frei: Option<f64>) -> Kanalauftrag {
    Kanalauftrag::Querschnitt {
        strecke,
        form: Querschnitt::Rund { d },
        frei,
        quelle: Some(quelle()),
    }
}
fn eckig(strecke: u32, b: f64, h: f64) -> Kanalauftrag {
    Kanalauftrag::Querschnitt {
        strecke,
        form: Querschnitt::Rechteck { b, h },
        frei: None,
        quelle: Some(quelle()),
    }
}
fn gefaelle(strecke: u32, wert: f64, menge: f64) -> Kanalauftrag {
    Kanalauftrag::Reibung {
        strecke,
        angabe: Reibwert::Druckgefaelle { wert, menge },
        quelle: Some(quelle()),
    }
}
fn reibungszahl(strecke: u32, wert: f64) -> Kanalauftrag {
    Kanalauftrag::Reibung {
        strecke,
        angabe: Reibwert::Reibungszahl { wert },
        quelle: Some(quelle()),
    }
}
fn teil(
    strecke: u32,
    anzahl: u16,
    name: &str,
    beiwert: f64,
    bezug: Option<f64>,
    punkt: Option<u32>,
) -> Kanalauftrag {
    Kanalauftrag::Formteil {
        strecke,
        nummer: None,
        name: name.into(),
        anzahl,
        beiwert,
        bezug,
        punkt,
        quelle: Some(quelle()),
    }
}
fn eigene_menge(punkt: u32, menge: f64) -> Kanalauftrag {
    Kanalauftrag::Auslass {
        punkt,
        menge: Some(menge),
        quelle: Some(quelle()),
    }
}

struct Fall {
    lage: Lage,
    l: Lueftung,
    stand: Rechenstand,
    w: Auswertung,
}
impl Fall {
    fn neu(lage: Lage, l: Lueftung, liste: &[Kanalauftrag]) -> Self {
        let mut f = Self {
            lage,
            l,
            stand: Rechenstand::default(),
            w: Auswertung::default(),
        };
        f.weiter(liste);
        f
    }
    fn weiter(&mut self, liste: &[Kanalauftrag]) {
        self.l = anwenden(liste, &self.lage, &self.l).unwrap().0;
        self.rechne();
    }
    fn rechne(&mut self) {
        self.w = Auswertung::neu(&self.lage, "zu-1", &self.l, &mut self.stand).unwrap();
        self.stand.pruefe().unwrap();
    }
    fn offen(&self, strecke: u32) -> &str {
        let z = self.w.strecke(strecke).unwrap();
        z.offen.as_deref().unwrap_or("gerechnet")
    }
    fn befund(&self, offen: bool, text: &str) -> bool {
        let passt = |b: &super::auswertung::Befund| b.offen == offen && b.text.contains(text);
        self.w.befunde.iter().any(passt)
    }
}

use Punktart::{Auslass, Formteil as Teil, Geraet, Offen};

/// Gerät 1, Abzweig 2 und die Auslässe 3 (Arbeiten) und 4 (Gäste).
fn referenznetz() -> Kanalnetz {
    netz(
        &[
            (1, Geraet, 0., 0.),
            (2, Teil, 6., 0.),
            (3, Auslass, 6., 4.),
            (4, Auslass, 9., 0.),
        ],
        &[(5, 1, 2, 6.), (6, 2, 3, 4.), (7, 2, 4, 3.)],
    )
}
fn referenzauftraege() -> Vec<Kanalauftrag> {
    vec![
        dichte(1.2),
        eckig(5, 200., 125.),
        gefaelle(5, 0.5, 180.),
        teil(5, 2, "Bogen", 0.3, None, None),
        eckig(6, 100., 100.),
        reibungszahl(6, 0.025),
        teil(6, 1, "Abzweig", 1., None, Some(2)),
        teil(6, 1, "Gitter", 2., Some(0.005), Some(3)),
        rund(7, 160., Some(0.015)),
        gefaelle(7, 0.4, 108.),
        teil(7, 1, "Durchgang", 0.5, None, Some(2)),
    ]
}
fn referenz() -> Fall {
    Fall::neu(
        lage(referenznetz(), &[("Arbeiten", 6., 4.), ("Gäste", 9., 0.)]),
        luft(&[("Arbeiten", 72.), ("Gäste", 108.)]),
        &referenzauftraege(),
    )
}

/// Handrechnung mit Luftdichte 1,2 kg/m³. Alle drei Strecken führen Luft mit
/// 2 m/s, der Staudruck beträgt jeweils 1,2 · 2² / 2 = 2,4 Pa.
///
/// - 5: 180 m³/h, 200 × 125 mm = 0,025 m². 0,5 Pa/m · 6 m = 3,0 Pa.
///   Zwei Bögen 2 · 0,3 · 2,4 = 1,44 Pa. Summe 4,44 Pa.
/// - 6: 72 m³/h, 100 × 100 mm = 0,01 m², dh 0,1 m. 0,025 / 0,1 · 2,4 =
///   0,6 Pa/m, auf 4 m 2,4 Pa. Abzweig 2,4 Pa. Gitter mit 0,005 m²: 4 m/s,
///   9,6 Pa, mal 2 = 19,2 Pa. Summe 24,0 Pa.
/// - 7: 108 m³/h bei 0,015 m² freiem Querschnitt. 0,4 · 3 = 1,2 Pa und
///   0,5 · 2,4 = 1,2 Pa. Summe 2,4 Pa.
/// - Auslass 3: 4,44 + 24,0 = 28,44 Pa. Auslass 4: 4,44 + 2,4 = 6,84 Pa.
#[test]
fn referenzstrang_mit_handrechnung() {
    let f = referenz();
    #[allow(clippy::type_complexity)]
    let soll: [(u32, f64, f64, f64, f64, f64); 3] = [
        (5, 180., 0.025, 3., 1.44, 4.44),
        (6, 72., 0.01, 2.4, 21.6, 24.),
        (7, 108., 0.015, 1.2, 1.2, 2.4),
    ];
    for (id, menge, frei, reibung, einzel, gesamt) in soll {
        let z = f.w.strecke(id).unwrap();
        assert_eq!(z.offen, None, "Strecke {id}");
        nah(z.menge, menge);
        nah(z.frei, frei);
        nah(z.v, 2.);
        nah(z.reibung, reibung);
        nah(z.einzel, einzel);
        nah(z.gesamt, gesamt);
    }
    // Der runde Kanal behält seine Fläche aus den Innenmaßen.
    nah(
        f.w.strecke(7).unwrap().flaeche,
        std::f64::consts::PI * 0.0064,
    );
    nah(f.w.auslass(3).unwrap().verlust, 28.44);
    nah(f.w.auslass(4).unwrap().verlust, 6.84);
    assert!(!f.w.befunde.iter().any(|b| b.offen), "{:?}", f.w.befunde);
    assert!(f.befund(false, "Kein Einzelwiderstand am Auslass erfasst"));

    // Zwischenwerte, Einheiten und Herkunft stehen im Lauf.
    let l = f.stand.ergebnisse["druck_s6"].gueltig().unwrap();
    let zwischen = |n: &str| l.zwischenwerte[n].clone();
    assert_eq!(zwischen("staudruck").1, "Pa");
    nah(Some(zwischen("staudruck").0), 2.4);
    assert_eq!(zwischen("druckgefaelle").1, "Pa/m");
    nah(Some(zwischen("druckgefaelle").0), 0.6);
    nah(Some(zwischen("f1").0), 2.4);
    nah(Some(zwischen("f2").0), 19.2);
    assert_eq!(zwischen("v_f2").1, "m/s");
    nah(Some(zwischen("v_f2").0), 4.);
    assert_eq!(
        l.eingaben["strecke/s6/f1/beiwert"].herkunft.stand,
        "Beispieldatenblatt · Index A · Eingabe 2"
    );
    let l = f.stand.ergebnisse["geschwindigkeit_s6"].gueltig().unwrap();
    nah(Some(l.zwischenwerte["luft"].0), 20.);
    let text = f.w.text();
    assert!(text.contains("200 × 125 mm") && text.contains("28,44") && text.contains(HINWEIS));
}

/// Vollständiger Weg im Projekt: Leitungsnetz, Raumwert aus LUE-03, Vorschau,
/// Übernahme, Rücknahme sowie Speichern und Laden.
#[test]
fn strang_im_projekt_mit_vorschau_und_ruecknahme() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(crate::beispiel::haus(), Book::default(), "Haus am Hof");
    p.sample_rooms();
    let m = Modell::lesen(&p.doc, &p.book);
    let raum = |n: &str| m.raeume.iter().find(|r| r.name.contains(n)).unwrap();
    let (a, g) = (raum("Arbeitszimmer"), raum("Gästezimmer"));
    // Schwerpunkte liegen bei beiden Räumen innerhalb der Kontur.
    let abzweig = (a.mitte + g.mitte) * 0.5 + Pt::new(0.37, 0.53);
    let start = abzweig + Pt::new(2., 0.);
    let mut book = p.book.clone();
    book.network = pruefstrang(&book, start, abzweig, &[a.mitte, g.mitte]);
    book.lueftung = luft(&[(a.key.as_str(), 30.), (g.key.as_str(), 50.)]);
    // Raumschlüssel können länger sein als ein Raumname.
    for r in book.lueftung.raeume.values_mut() {
        r.name = "Raum".into();
    }
    let doc = p.doc.clone();
    p.try_commit_all(doc, book, false).unwrap();

    p.kanal_oeffnen();
    p.kanal_vormerken(vec![
        dichte(1.2),
        eckig(5, 200., 100.),
        gefaelle(5, 0.5, 80.),
        teil(5, 1, "ohne Formteil", 0., None, None),
    ])
    .unwrap();
    assert!(p.book.lueftung.kanaele.is_empty() && p.luft.pending());
    p.luft.kanaele.aktualisiere(&p.doc, &p.book, [0, 0]);
    let bild = p.luft.kanaele.bild.clone().unwrap();
    assert_eq!(bild.texte.len(), 4);
    let w = bild.werte.as_ref().unwrap();
    let z = w.strecke(5).unwrap();
    assert_eq!((z.enden, z.offen.as_deref()), ([1, 2], None));
    nah(z.menge, 80.);
    nah(z.v, 80. / 3600. / 0.02);
    nah(z.gesamt, 0.5 * z.laenge);
    assert!((z.laenge - 2.).abs() < 1e-9);
    assert_eq!(w.auslass(3).unwrap().raum.as_deref(), Some(a.name.as_str()));
    nah(w.auslass(3).unwrap().menge, 30.);
    nah(w.auslass(4).unwrap().menge, 50.);
    let bisher = bild.bisher.as_ref().unwrap();
    assert_eq!(bisher.strecke(5).unwrap().gesamt, None);

    // Ein Auftrag des Agenten landet im selben Entwurf, ein unpassender nicht.
    p.kanal_json(r#"{"auftrag":"reibung","strecke":6,"angabe":{"reibungszahl":{"wert":0.02}}}"#)
        .unwrap();
    assert!(p
        .kanal_json(r#"{"auftrag":"strecke_leeren","strecke":7}"#)
        .is_err());
    assert_eq!(p.luft.kanaele.entwurf.len(), 5);
    assert!(p.book.lueftung.kanaele.is_empty());

    p.kanal_uebernehmen().unwrap();
    assert!(!p.luft.pending());
    assert_eq!(p.book.lueftung.eingabe, 2, "ein Schritt, eine Revision");
    let gesetzt = p.book.lueftung.clone();
    p.history(false);
    assert!(p.book.lueftung.kanaele.is_empty());
    p.history(true);
    assert_eq!(p.book.lueftung, gesetzt);
    let (_, geladen) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(geladen.lueftung, gesetzt);

    // Eine gelöschte Strecke löscht keine Angaben.
    let mut book = p.book.clone();
    book.network.probe_strecke_entfernen(5);
    let doc = p.doc.clone();
    p.try_commit_all(doc, book, false).unwrap();
    assert_eq!(p.book.lueftung, gesetzt);
    let lage = Lage::lesen(&p.doc, &p.book);
    let mut stand = Rechenstand::default();
    let w = Auswertung::neu(&lage, "zu-1", &p.book.lueftung, &mut stand).unwrap();
    let hat = |t: &str| w.befunde.iter().any(|b| b.offen && b.text.contains(t));
    assert!(hat("Strecke 5 fehlt im Leitungsnetz"));
    assert!(hat("Ohne Verbindung zur Zentrale"));
}

/// Grenzfall: Ohne Quelle bleibt das Ergebnis ungeklärt, auch wenn alle
/// Zahlen vorhanden sind.
#[test]
fn ohne_quelle_bleibt_das_ergebnis_offen() {
    let mut f = referenz();
    let ohne = Kanalauftrag::Formteil {
        strecke: 5,
        nummer: Some(1),
        name: "Bogen".into(),
        anzahl: 2,
        beiwert: 0.3,
        bezug: None,
        punkt: None,
        quelle: None,
    };
    f.weiter(&[ohne]);
    let z = f.w.strecke(5).unwrap();
    nah(z.v, 2.);
    assert_eq!((z.reibung, z.einzel, z.gesamt), (None, None, None));
    assert_eq!(f.offen(5), "Offen: Quelle zu Beiwert „Bogen“.");
    // Beide Auslässe liegen hinter dieser Strecke.
    assert_eq!(f.w.auslass(3).unwrap().verlust, None);
    assert_eq!(f.w.auslass(4).unwrap().verlust, None);
    nah(f.w.strecke(6).unwrap().gesamt, 24.);

    // Innenmaß ohne Quelle sperrt schon die Geschwindigkeit.
    let mut f = referenz();
    f.weiter(&[Kanalauftrag::Querschnitt {
        strecke: 6,
        form: Querschnitt::Rechteck { b: 100., h: 100. },
        frei: None,
        quelle: None,
    }]);
    let z = f.w.strecke(6).unwrap();
    assert_eq!((z.frei, z.v, z.gesamt), (None, None, None));
    nah(z.menge, 72.);
    assert_eq!(f.offen(6), "Offen: Quelle zu Innenmaß.");
}

/// Grenzfall: Fehlende Angaben werden einzeln genannt und nie ersetzt.
#[test]
fn fehlende_angaben_werden_genannt() {
    let mut f = Fall::neu(
        lage(referenznetz(), &[("Arbeiten", 6., 4.), ("Gäste", 9., 0.)]),
        luft(&[("Arbeiten", 72.), ("Gäste", 108.)]),
        &[eckig(6, 100., 100.)],
    );
    nah(f.w.strecke(6).unwrap().v, 2.);
    let t = f.offen(6).to_string();
    for was in [
        "Luftdichte",
        "Reibungsangabe",
        "Einzelwiderstände",
        "Einzelwiderstand an Formteil 2 (Punkt 2)",
    ] {
        assert!(t.contains(was), "{was} fehlt in {t}");
    }
    assert_eq!(f.offen(5), "keine Angaben");
    assert!(f.befund(true, "Noch ohne Angaben: Strecke 5, 7"));

    // Am Abzweig braucht jede weiterführende Strecke ihren Beiwert.
    f.weiter(&[
        dichte(1.2),
        reibungszahl(6, 0.025),
        teil(6, 1, "ohne Bezug zum Abzweig", 1., None, None),
    ]);
    assert_eq!(
        f.offen(6),
        "Offen: Einzelwiderstand an Formteil 2 (Punkt 2)."
    );
    f.weiter(&[teil(6, 1, "Abzweig", 1., None, Some(2))]);
    nah(f.w.strecke(6).unwrap().gesamt, 7.2);

    // Ohne Raumwert gibt es keine Luftmenge.
    f.l.raeume.remove("Arbeiten");
    f.rechne();
    assert_eq!(f.w.strecke(6).unwrap().menge, None);
    assert!(f.befund(true, "Luftmenge des Raums fehlt"));
    nah(f.w.auslass(4).unwrap().menge, 108.);
}

/// Grenzfall: Ein Druckgefälle gilt nur für seine Luftmenge. Ändert sich der
/// Raumwert, darf der alte Wert nicht still weitergelten.
#[test]
fn druckgefaelle_gilt_nur_fuer_seine_luftmenge() {
    let mut f = referenz();
    f.l.raeume
        .get_mut("Gäste")
        .unwrap()
        .zuluft
        .as_mut()
        .unwrap()
        .wert = 90.;
    f.rechne();
    assert_eq!(
        f.offen(7),
        "Das Druckgefälle ist für 108,0 m³/h belegt, die Strecke führt 90,0 m³/h."
    );
    assert!(f.offen(5).contains("180,0") && f.offen(5).contains("162,0"));
    // Der andere Zweig ist nicht betroffen.
    nah(f.w.strecke(6).unwrap().gesamt, 24.);

    // Ohne Luft entsteht kein Druckverlust, aber auch kein Fehler.
    let mut f = referenz();
    f.l.raeume
        .get_mut("Arbeiten")
        .unwrap()
        .zuluft
        .as_mut()
        .unwrap()
        .wert = 0.;
    f.rechne();
    let z = f.w.strecke(6).unwrap();
    nah(z.v, 0.);
    nah(z.gesamt, 0.);
}

/// Grenzfall: Zwei Auslässe im selben Raum. Ohne eigene Angabe ist die
/// Verteilung nicht eindeutig.
#[test]
fn mehrere_auslaesse_im_raum_brauchen_eigene_mengen() {
    let mut f = Fall::neu(
        lage(referenznetz(), &[("Wohnen", 6., 4.), ("Wohnen", 9., 0.)]),
        luft(&[("Wohnen", 180.)]),
        &[dichte(1.2)],
    );
    assert_eq!(f.w.auslass(3).unwrap().menge, None);
    assert!(f.befund(true, "Mehrere Auslässe ohne eigene Luftmenge"));
    let meldungen =
        f.w.befunde
            .iter()
            .filter(|b| b.offen && matches!(b.ort, Ort::Punkt(_)))
            .count();
    assert_eq!(meldungen, 1, "ein Befund je Raum");

    f.weiter(&[eigene_menge(3, 72.)]);
    nah(f.w.auslass(3).unwrap().menge, 72.);
    nah(f.w.auslass(4).unwrap().menge, 108.);
    nah(f.w.strecke(5).unwrap().menge, 180.);

    f.weiter(&[eigene_menge(3, 200.)]);
    assert!(f.befund(true, "ergeben 200,0 m³/h, der Raum braucht nur 180,0 m³/h"));
    f.weiter(&[eigene_menge(3, 72.), eigene_menge(4, 100.)]);
    assert!(f.befund(true, "ergeben 172,0 m³/h, der Raum braucht 180,0 m³/h"));
    f.weiter(&[Kanalauftrag::Auslass {
        punkt: 4,
        menge: None,
        quelle: None,
    }]);
    nah(f.w.auslass(4).unwrap().menge, 108.);
}

/// Grenzfall: offenes Ende, Ring, zweite Zentrale und loser Punkt.
#[test]
fn unklarer_verlauf_wird_nicht_gerechnet() {
    let raeume = [("A", 6., 4.)];
    let l = || luft(&[("A", 50.)]);
    let angaben = [dichte(1.2), eckig(5, 200., 125.)];

    // Offenes Ende hinter dem Abzweig. Nur der Weg dorthin bleibt offen.
    let n = netz(
        &[
            (1, Geraet, 0., 0.),
            (2, Teil, 6., 0.),
            (3, Auslass, 6., 4.),
            (4, Offen, 9., 0.),
        ],
        &[(5, 1, 2, 6.), (6, 2, 3, 4.), (7, 2, 4, 3.)],
    );
    let f = Fall::neu(lage(n, &raeume), l(), &angaben);
    assert!(f.offen(5).contains("Offenes Ende an Offen 4 (Punkt 4)"));
    nah(f.w.strecke(6).unwrap().menge, 50.);
    nah(f.w.strecke(5).unwrap().frei, 0.025);

    let punkte = [
        (1, Geraet, 0., 0.),
        (2, Teil, 6., 0.),
        (3, Auslass, 6., 4.),
        (4, Teil, 9., 0.),
    ];
    let ring = netz(
        &punkte,
        &[(5, 1, 2, 6.), (6, 2, 3, 4.), (7, 2, 4, 3.), (8, 4, 3, 5.)],
    );
    let lose = netz(&punkte, &[(5, 1, 2, 6.), (6, 2, 3, 4.)]);
    let mut zwei = referenznetz();
    zwei.punkte.get_mut(&4).unwrap().art = Geraet;
    for (n, text) in [
        (ring, "mehrere Zuleitungen"),
        (lose, "Ohne Verbindung zur Zentrale: Punkte 4."),
        (zwei, "Mehrere Zentralen im Strang: Punkte 1, 4."),
    ] {
        let f = Fall::neu(lage(n, &raeume), l(), &angaben);
        assert!(f.befund(true, text), "{:?}", f.w.befunde);
        let z = f.w.strecke(5).unwrap();
        nah(z.frei, 0.025);
        assert_eq!((z.menge, z.v, z.gesamt), (None, None, None));
        assert_eq!(f.w.auslass(3).unwrap().verlust, None);
    }
}

/// Ein Richtungswechsel im Verlauf braucht einen Einzelwiderstand, ein
/// gerader Durchgang nicht. Er darf an einer der beiden Strecken stehen.
#[test]
fn richtungswechsel_wird_erkannt() {
    let bau = |y: f64| {
        let n = netz(
            &[(1, Geraet, 0., 0.), (2, Teil, 5., 0.), (3, Auslass, 10., y)],
            &[(4, 1, 2, 5.), (5, 2, 3, 5.)],
        );
        Fall::neu(
            lage(n, &[("A", 10., y)]),
            luft(&[("A", 90.)]),
            &[
                dichte(1.2),
                eckig(4, 100., 100.),
                reibungszahl(4, 0.02),
                teil(4, 1, "ohne Formteil", 0., None, None),
                eckig(5, 100., 100.),
                reibungszahl(5, 0.02),
                teil(5, 1, "ohne Formteil", 0., None, None),
            ],
        )
    };
    let gerade = bau(0.);
    assert_eq!(gerade.offen(5), "gerechnet");
    let mut knick = bau(5.);
    assert!(knick.offen(5).contains("Einzelwiderstand an"));
    knick.weiter(&[teil(4, 1, "Bogen", 0.4, None, Some(2))]);
    assert_eq!(knick.offen(5), "gerechnet");
}

/// Einfacher wiederholbarer Zahlengeber.
struct Zahl(u64);
impl Zahl {
    fn bis(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
    fn von_bis(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.bis(10_001) as f64 / 10_000.
    }
}

/// Unabhängige Gegenrechnung an 24 zufälligen Strängen. Reibung und
/// Einzelwiderstand entstehen direkt aus der Luftmenge ohne Geschwindigkeit:
/// rund 8 λ l ρ Q² / (π² d⁵), eckig λ l ρ Q² (b + h) / (4 b³ h³), einzeln
/// ζ ρ Q² / (2 A²). Die Wege prüft die Leistungsbilanz: Σ Q · Δp der Auslässe
/// ist gleich Σ Q · Δp der Strecken.
#[test]
fn gegenrechnung_mit_leistungsbilanz() {
    let mut z = Zahl(20_261_223);
    let mut grosse = 0;
    for _ in 0..24 {
        let innen = 1 + z.bis(6);
        // Punkt 1 ist das Gerät, dahinter Abzweige. Jeder Abzweig ohne
        // Fortsetzung und einige weitere erhalten einen Auslass.
        let mut punkte = vec![(1_u32, Geraet, 0., 0.)];
        let mut strecken: Vec<(u32, u32, u32, f64)> = Vec::new();
        let mut eltern: BTreeMap<u32, u32> = BTreeMap::new();
        for i in 0..innen {
            let id = 2 + i as u32;
            let vater = 1 + z.bis(i + 1) as u32;
            punkte.push((id, Teil, 10. * f64::from(id), 100.));
            eltern.insert(id, vater);
        }
        let mut raeume = Vec::new();
        for i in 0..innen {
            let knoten = 2 + i as u32;
            let blatt = !eltern.values().any(|v| *v == knoten);
            if blatt || z.bis(2) == 0 {
                let id = 50 + i as u32;
                let x = 10. * f64::from(id);
                punkte.push((id, Auslass, x, 0.));
                eltern.insert(id, knoten);
                raeume.push((format!("Raum {id}"), x, id, z.von_bis(10., 200.)));
            }
        }
        for (kind, vater) in &eltern {
            strecken.push((100 + kind, *vater, *kind, z.von_bis(0.5, 12.)));
        }
        let rho = z.von_bis(1., 1.3);
        let menge: BTreeMap<u32, f64> = raeume.iter().map(|r| (r.2, r.3)).collect();
        // Luftmenge je Punkt rekursiv von den Auslässen her.
        fn durch(p: u32, eltern: &BTreeMap<u32, u32>, menge: &BTreeMap<u32, f64>) -> f64 {
            let kinder = eltern.iter().filter(|(_, v)| **v == p);
            menge.get(&p).copied().unwrap_or(0.)
                + kinder.map(|(k, _)| durch(*k, eltern, menge)).sum::<f64>()
        }
        let mut auftraege = vec![dichte(rho)];
        let mut soll: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
        for (id, vater, kind, l) in &strecken {
            let q = durch(*kind, &eltern, &menge) / 3600.;
            let (lambda, zeta) = (z.von_bis(0.01, 0.05), z.von_bis(-0.2, 3.));
            let anzahl = 1 + z.bis(3);
            let (reibung, a) = if z.bis(2) == 0 {
                let d = z.von_bis(80., 400.);
                auftraege.push(rund(*id, d, None));
                let d = d / 1000.;
                let pi2 = std::f64::consts::PI.powi(2);
                (
                    8. * lambda * l * rho * q * q / (pi2 * d.powi(5)),
                    pi2.sqrt() * d * d / 4.,
                )
            } else {
                let (b, h) = (z.von_bis(80., 400.), z.von_bis(80., 400.));
                auftraege.push(eckig(*id, b, h));
                let (b, h) = (b / 1000., h / 1000.);
                (
                    lambda * l * rho * q * q * (b + h) / (4. * (b * h).powi(3)),
                    b * h,
                )
            };
            auftraege.push(reibungszahl(*id, lambda));
            auftraege.push(teil(
                *id,
                anzahl as u16,
                "Formteil",
                zeta,
                None,
                Some(*vater),
            ));
            let einzel = anzahl as f64 * zeta * rho * q * q / (2. * a * a);
            soll.insert(*id, (q, reibung + einzel));
        }
        let orte: Vec<(&str, f64, f64)> = raeume.iter().map(|r| (r.0.as_str(), r.1, 0.)).collect();
        let werte: Vec<(&str, f64)> = raeume.iter().map(|r| (r.0.as_str(), r.3)).collect();
        let f = Fall::neu(
            lage(netz(&punkte, &strecken), &orte),
            luft(&werte),
            &auftraege,
        );
        let gleich = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.);
        let mut strecken_leistung = 0.;
        for (id, (q, dp)) in &soll {
            let z = f.w.strecke(*id).unwrap();
            assert_eq!(z.offen, None);
            assert!(gleich(z.menge.unwrap() / 3600., *q));
            assert!(gleich(z.gesamt.unwrap(), *dp), "{:?} statt {dp}", z.gesamt);
            strecken_leistung += q * dp;
        }
        let auslass_leistung: f64 =
            f.w.auslaesse
                .iter()
                .map(|a| a.menge.unwrap() / 3600. * a.verlust.unwrap())
                .sum();
        assert!(gleich(strecken_leistung, auslass_leistung));
        grosse += usize::from(strecken.len() >= 6);
    }
    assert!(grosse > 3, "auch verzweigte Stränge sind dabei");
}

#[test]
fn aenderung_rechnet_nur_betroffene_strecken_neu() {
    let mut f = referenz();
    let (neu, _) = anwenden(&[reibungszahl(6, 0.03)], &f.lage, &f.l).unwrap();
    let netz = f.lage.netz("zu-1").unwrap();
    let betroffen = f
        .stand
        .clone()
        .uebernehme(aufbau(&f.lage, netz, &neu).modell)
        .unwrap();
    let liste: Vec<&str> = betroffen.iter().map(String::as_str).collect();
    assert_eq!(
        liste,
        [
            "abgleich_p3",
            "abgleich_p4",
            "anforderung",
            "druck_s6",
            "unguenstig",
            "weg_p3"
        ]
    );
    f.l = neu;
    f.rechne();
    nah(f.w.strecke(6).unwrap().reibung, 2.88);
    // Jeder archivierte Lauf lässt sich bitgleich wiederholen.
    assert!(f.stand.archiv.len() > 15);
    for l in &f.stand.archiv {
        assert!(
            reproduziere(l, VERFAHREN).unwrap().is_empty(),
            "{}",
            l.schritt
        );
    }
}

#[test]
fn eingaben_werden_geprueft() {
    let f = referenz();
    let fehler = |a: Kanalauftrag| anwenden(&[a], &f.lage, &f.l).unwrap_err();
    // Fläche aus 100 × 100 mm sind 0,01 m².
    let zu_frei = Kanalauftrag::Querschnitt {
        strecke: 6,
        form: Querschnitt::Rechteck { b: 100., h: 100. },
        frei: Some(0.02),
        quelle: Some(quelle()),
    };
    assert!(fehler(zu_frei).contains("höchstens bei 0,0100 m²"));
    assert!(fehler(rund(6, 0., None)).contains("Innenmaße"));
    assert!(fehler(rund(99, 100., None)).contains("Strecke 99"));
    assert!(fehler(reibungszahl(6, 0.)).contains("Reibungszahl"));
    assert!(fehler(gefaelle(6, f64::NAN, 72.)).contains("Druckgefälle"));
    assert!(fehler(teil(6, 0, "Bogen", 1., None, None)).contains("Anzahl"));
    assert!(fehler(teil(6, 1, "Bogen", 1., Some(0.), None)).contains("Bezugsquerschnitt"));
    assert!(fehler(teil(6, 1, "Bogen", 1., None, Some(4))).contains("Punkt 2 oder 3"));
    assert!(fehler(dichte(0.)).contains("Luftdichte"));
    assert!(fehler(eigene_menge(2, 10.)).contains("kein Zu- oder Abluftauslass"));
    assert!(fehler(eigene_menge(3, -1.)).contains("Luftmenge"));

    // Eine neu gezeichnete Strecke mit gleicher Nummer übernimmt nichts.
    let mut f = referenz();
    let s = f.lage.netze[0].strecken.get_mut(&7).unwrap();
    s.von = 1;
    f.rechne();
    assert!(f.offen(7).contains("ersetzt"));
    assert!(anwenden(&[rund(7, 100., None)], &f.lage, &f.l)
        .unwrap_err()
        .contains("ersetzt"));
    f.weiter(&[Kanalauftrag::StreckeLeeren { strecke: 7 }]);
    assert_eq!(f.offen(7), "keine Angaben");
}

#[test]
fn hinweise_sperren_kein_ergebnis() {
    let mut f = referenz();
    f.lage.netze[0].strecken.get_mut(&5).unwrap().aussen = [150., 100.];
    f.lage.netze[0].punkte.get_mut(&4).unwrap().menge = Some(100.);
    f.weiter(&[reibungszahl(7, 0.02)]);
    assert!(f.befund(false, "größer als der Platz im Leitungsnetz (150 × 100 mm)"));
    assert!(f.befund(false, "Das Leitungsnetz nennt 100,0 m³/h"));
    assert!(f.befund(false, "hydraulischen Durchmesser"));
    assert!(!f.w.befunde.iter().any(|b| b.offen));
    // 0,02 / 0,16 m · 2,4 Pa · 3 m = 0,9 Pa mit dem Innendurchmesser.
    nah(f.w.strecke(7).unwrap().reibung, 0.9);
}

#[test]
fn agent_und_felder_nutzen_dieselben_auftraege() {
    let json = r#"{"auftrag":"querschnitt","strecke":6,"form":{"rechteck":{"b":100.0,"h":100.0}},"quelle":{"titel":"Beispieldatenblatt","stand":"Index A"}}"#;
    assert_eq!(Kanalauftrag::aus_json(json).unwrap(), eckig(6, 100., 100.));
    assert!(Kanalauftrag::aus_json(r#"{"auftrag":"freigeben"}"#).is_err());
    for a in referenzauftraege() {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(Kanalauftrag::aus_json(&text).unwrap(), a);
    }

    assert_eq!(zahl_lesen("0,25", "Wert").unwrap(), Some(0.25));
    assert_eq!(zahl_lesen("−0,5", "Wert").unwrap(), Some(-0.5));
    assert_eq!(zahl_lesen(" ", "Wert").unwrap(), None);
    for t in ["1.200", "viel", "inf"] {
        assert!(zahl_lesen(t, "Wert").is_err(), "{t}");
    }
    let f = referenz();
    let mut felder = Felder::default();
    felder.strecke_laden(6, &f.l.kanaele);
    assert_eq!(felder.quelle().unwrap(), Some(quelle()));
    assert_eq!(felder.querschnitt(6).unwrap(), eckig(6, 100., 100.));
    assert_eq!(felder.reibung(6).unwrap(), reibungszahl(6, 0.025));
    felder.teil = "Abzweig".into();
    felder.beiwert = "1".into();
    felder.punkt = Some(2);
    assert_eq!(
        felder.formteil(6).unwrap(),
        teil(6, 1, "Abzweig", 1., None, Some(2))
    );
    felder.titel.clear();
    assert!(felder.quelle().is_err(), "halbe Quelle");
    felder.stand.clear();
    assert_eq!(felder.quelle().unwrap(), None);
}

/// Abluft strömt zum Gerät. Die Rechnung bleibt gleich, nur die Richtung in
/// der Anzeige dreht sich.
#[test]
fn abluft_nutzt_abluftwerte_und_zeigt_zum_geraet() {
    let mut n = referenznetz();
    n.zuluft = false;
    let mut l = luft(&[("Arbeiten", 5.), ("Gäste", 5.)]);
    for (k, wert) in [("Arbeiten", 72.), ("Gäste", 108.)] {
        let r = l.raeume.get_mut(k).unwrap();
        r.abluft = r.zuluft.clone().map(|s| Sollwert { wert, ..s });
    }
    let f = Fall::neu(
        lage(n, &[("Arbeiten", 6., 4.), ("Gäste", 9., 0.)]),
        l,
        &referenzauftraege(),
    );
    let z = f.w.strecke(6).unwrap();
    assert_eq!(z.enden, [3, 2]);
    nah(z.menge, 72.);
    nah(f.w.auslass(3).unwrap().verlust, 28.44);
}

#[test]
fn projekte_ohne_kanaele_bleiben_unveraendert() {
    let l = luft(&[("A", 30.)]);
    let text = serde_json::to_string(&l).unwrap();
    assert!(!text.contains("kanaele"));
    let gelesen: Lueftung = serde_json::from_str(&text).unwrap();
    assert_eq!(gelesen, l);
    assert!(Lueftung::default().is_empty());
}

mod abgleichen; // LUE-07
mod bedienung;
mod druckverlust; // LUE-05
mod geraetewahl; // LUE-06
mod schall; // LUE-08
