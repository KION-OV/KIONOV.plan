//! Rechenproben ELT-04 am synthetischen Wohnhaus. Handrechnung und Grenzen
//! stehen in `Test/ELT-04/Verteilung.md`.
use super::rechnung::{
    aktualisiere, kreis_schritt, verteiler_schritt, Bilanz, FREI_SCHRITT, VERFAHREN,
};
use super::*;
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Pt},
    rechnung::{reproduziere, Rechenstand, Zustand},
};
use eframe::egui;

const QUELLE: &str = "Synthetische Leuchtenliste";
const STAND: &str = "Probe 1";

pub(super) fn haus() -> (Doc, Book) {
    crate::wohnhaus::project().expect("Wohnhaus")
}
fn beleg(wert: f64) -> Beleg {
    Beleg {
        wert,
        quelle: "Synthetische Annahme zur Nutzung".into(),
        stand: STAND.into(),
    }
}
pub(super) fn leuchten(m: &Modellstand, ebene: usize) -> Vec<String> {
    m.verbraucher
        .iter()
        .filter(|(_, v)| v.ebene == ebene && matches!(v.ziel, Ziel::Bauteil(..)))
        .map(|(k, _)| k.clone())
        .collect()
}
fn kreis(nr: u16, name: &str, phase: Option<Phase>) -> Vorgang {
    Vorgang::KreisSetzen {
        kreis: nr,
        name: name.into(),
        verteiler: 1,
        phase,
    }
}
fn zuordnen(verbraucher: Vec<String>, kreis: u16, phase: Option<Phase>) -> Vorgang {
    Vorgang::Zuordnen {
        verbraucher,
        kreis,
        phase,
    }
}
/// Je Geschoss ein Lichtkreis mit belegten Werten. Gleichzeitigkeit
/// 0,5 / 0,8 / 0,5 und am Verteiler 0,75.
pub(super) fn vorgaenge(m: &Modellstand, phasen: [Phase; 3]) -> Vec<Vorgang> {
    let mut out = vec![Vorgang::VerteilerSetzen {
        verteiler: 1,
        name: "Unterverteilung".into(),
        netzpunkt: m.zentralen.keys().next().copied(),
        einspeisung: None,
    }];
    for (ix, (name, g)) in [("Licht UG", 0.5), ("Licht EG", 0.8), ("Licht OG", 0.5)]
        .into_iter()
        .enumerate()
    {
        let nr = ix as u16 + 1;
        out.push(kreis(nr, name, Some(phasen[ix])));
        out.push(zuordnen(leuchten(m, ix), nr, None));
        out.push(Vorgang::LeistungBelegen {
            verbraucher: leuchten(m, ix),
            quelle: QUELLE.into(),
            stand: STAND.into(),
        });
        out.push(Vorgang::KreisGleichzeitigkeit {
            kreis: nr,
            beleg: Some(beleg(g)),
        });
    }
    out.push(Vorgang::VerteilerGleichzeitigkeit {
        verteiler: 1,
        beleg: Some(beleg(0.75)),
    });
    out
}
pub(super) const REIHUM: [Phase; 3] = [Phase::L1, Phase::L2, Phase::L3];

pub(super) fn referenz(m: &Modellstand, phasen: [Phase; 3]) -> Elektro {
    Vorgang::alle(&vorgaenge(m, phasen), &Elektro::default(), m)
        .expect("Referenzverteilung")
        .0
}
fn rechne(e: &Elektro, m: &Modellstand) -> Rechenstand {
    let mut s = Rechenstand::default();
    aktualisiere(&mut s, e, m).expect("Rechnung");
    for (k, v) in &s.ergebnisse {
        assert_eq!(v.zustand, Zustand::Gueltig, "{k}");
    }
    s
}
fn bilanz(s: &Rechenstand, schritt: &str) -> Bilanz {
    Bilanz::lies(s, schritt).unwrap_or_else(|| panic!("{schritt} ohne gültiges Ergebnis"))
}
pub(super) fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-9, "{ist} statt {soll}");
}
fn nah4(ist: [f64; 4], soll: [f64; 4]) {
    for (a, b) in ist.into_iter().zip(soll) {
        nah(a, b);
    }
}
/// Verbraucher des Leitungsnetzes ohne Bezug zur Zeichnung.
fn verbraucher_im_netz(b: &mut Book, name: &str, last: Option<f64>, faktor: f64) -> String {
    let mut n = std::mem::take(&mut b.network);
    let id = n.probe_verbraucher(b, name, 0, Pt { x: 1., y: 1. }, last, faktor);
    b.network = n;
    format!("net/{id}")
}

#[test]
fn wohnhaus_nach_handrechnung() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    assert_eq!([0, 1, 2].map(|ix| leuchten(&m, ix).len()), [4, 5, 4]);
    let e = referenz(&m, REIHUM);
    let s = rechne(&e, &m);
    // Stromkreise: 96 · 0,5 = 48 W, 120 · 0,8 = 96 W, 96 · 0,5 = 48 W.
    for (nr, inst, nach) in [
        (1, [96., 0., 0., 0.], [48., 0., 0., 0.]),
        (2, [0., 120., 0., 0.], [0., 96., 0., 0.]),
        (3, [0., 0., 96., 0.], [0., 0., 48., 0.]),
    ] {
        let q = bilanz(&s, &kreis_schritt(nr));
        nah4(q.inst, inst);
        nah4(q.nach, nach);
        assert!(q.geklaert(), "{:?}", q.warnungen);
    }
    // Verteiler: jeweils · 0,75. Summe 192 · 0,75 = 144 W.
    let v = bilanz(&s, &verteiler_schritt(1));
    nah4(v.inst, [96., 120., 96., 0.]);
    nah4(v.nach, [36., 72., 36., 0.]);
    nah(v.anschluss, 312.);
    nah(v.summe, 144.);
    nah(v.schieflast, 36.);
    assert!(v.geklaert() && v.warnungen.is_empty());
    // Zwischenwert vor der Gleichzeitigkeit steht im Laufprotokoll.
    let lauf = s.ergebnisse[&kreis_schritt(2)].gueltig().unwrap();
    assert_eq!(lauf.zwischenwerte["vor_gleichzeitigkeit_l2"].1, "W");
    nah(lauf.zwischenwerte["vor_gleichzeitigkeit_l2"].0, 120.);
    assert!(lauf
        .eingaben
        .values()
        .any(|x| x.herkunft.stand == format!("{QUELLE} · {STAND}")));
}

/// Gegenrechnung ohne das Modul: Werte aus der CSV-Liste der Technik,
/// ganzzahlig in Hundertstel Watt und Tausendstel der Faktoren.
#[test]
fn unabhaengige_gegenrechnung_aus_der_technikliste() {
    let (d, b) = haus();
    let csv = b.tech.csv(&d, &b);
    let mut zentiwatt: BTreeMap<String, i64> = BTreeMap::new();
    for zeile in csv.lines() {
        let f: Vec<&str> = zeile.split(';').collect();
        if f.len() < 8 || f[6] != "W" || f[5].is_empty() {
            continue;
        }
        let ziffern: String = f[5].chars().filter(char::is_ascii_digit).collect();
        *zentiwatt.entry(f[0].to_string()).or_default() += ziffern.parse::<i64>().unwrap();
    }
    let promille = [500_i64, 800, 500];
    let soll: Vec<i64> = (0..3)
        .map(|ix| zentiwatt[&b.level_name(ix)] * promille[ix] * 750)
        .collect();
    // 1 W entspricht 100 · 1000 · 1000 Einheiten.
    assert_eq!(soll, [3_600_000_000, 7_200_000_000, 3_600_000_000]);

    let m = Modellstand::lies(&d, &b);
    let s = rechne(&referenz(&m, REIHUM), &m);
    let v = bilanz(&s, &verteiler_schritt(1));
    let ist: Vec<i64> = v.nach[..3]
        .iter()
        .map(|w| (w * 1e8).round() as i64)
        .collect();
    assert_eq!(ist, soll);
    assert_eq!((v.summe * 1e8).round() as i64, soll.iter().sum::<i64>());
}

#[test]
fn einseitige_belastung_bleibt_auf_einer_phase() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, [Phase::L1; 3]);
    let v = bilanz(&rechne(&e, &m), &verteiler_schritt(1));
    nah4(v.inst, [312., 0., 0., 0.]);
    nah4(v.nach, [144., 0., 0., 0.]);
    // Größte Schieflast: die gesamte Leistung.
    nah(v.schieflast, v.summe);
}

#[test]
fn drehstromverbraucher_zu_je_einem_drittel() {
    let (d, mut b) = haus();
    let wp = verbraucher_im_netz(&mut b, "Wärmepumpe", Some(9000.), 0.5);
    let pumpe = verbraucher_im_netz(&mut b, "Pumpe", Some(300.), 1.);
    let m = Modellstand::lies(&d, &b);
    assert!(m.verbraucher[&wp].name.starts_with("Wärmepumpe"));
    let e = referenz(&m, REIHUM);
    // Am einphasigen Stromkreis ist er unzulässig.
    let f = zuordnen(vec![wp.clone()], 1, Some(Phase::Drehstrom))
        .anwenden(&e, &m)
        .unwrap_err();
    assert!(f.contains("Drehstromkreis"), "{f}");
    let belegen = |key: &String| Vorgang::LeistungBelegen {
        verbraucher: vec![key.clone()],
        quelle: QUELLE.into(),
        stand: STAND.into(),
    };
    let liste = [
        kreis(4, "Wärmeerzeugung", Some(Phase::Drehstrom)),
        zuordnen(vec![wp.clone()], 4, Some(Phase::Drehstrom)),
        zuordnen(vec![pumpe.clone()], 4, Some(Phase::L2)),
        belegen(&wp),
        belegen(&pumpe),
        Vorgang::KreisGleichzeitigkeit {
            kreis: 4,
            beleg: Some(beleg(0.8)),
        },
    ];
    let (e, _) = Vorgang::alle(&liste, &e, &m).unwrap();
    let q = bilanz(&rechne(&e, &m), &kreis_schritt(4));
    // Der Faktor 0,5 aus dem Netz ist noch nicht belegt.
    assert_eq!(q.luecken, [0, 1, 0]);
    let (e, _) = Vorgang::FaktorBelegen {
        verbraucher: vec![wp],
        quelle: QUELLE.into(),
        stand: STAND.into(),
    }
    .anwenden(&e, &m)
    .unwrap();
    let s = rechne(&e, &m);
    let q = bilanz(&s, &kreis_schritt(4));
    // 9000 / 3 = 3000 W je Phase, dazu 300 W auf L2.
    nah4(q.inst, [3000., 3300., 3000., 0.]);
    // 3000 · 0,5 · 0,8 = 1200 W und 300 · 0,8 = 240 W.
    nah4(q.nach, [1200., 1440., 1200., 0.]);
    nah(q.summe, 3840.);
    nah(q.schieflast, 240.);
    assert!(q.geklaert());
    // Am Verteiler: (48 + 1200, 96 + 1440, 48 + 1200) · 0,75.
    let v = bilanz(&s, &verteiler_schritt(1));
    nah4(v.nach, [936., 1152., 936., 0.]);
}

#[test]
fn phasenwechsel_verschiebt_keine_last_unbemerkt() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let alt = referenz(&m, REIHUM);
    let vorher = bilanz(&rechne(&alt, &m), &verteiler_schritt(1));
    // L1 zu Drehstrom: Die Leuchten bleiben an L1.
    let (dreh, _) = kreis(1, "Licht UG", Some(Phase::Drehstrom))
        .anwenden(&alt, &m)
        .unwrap();
    let nachher = bilanz(&rechne(&dreh, &m), &verteiler_schritt(1));
    nah4(nachher.nach, vorher.nach);
    assert_eq!(
        dreh.kreise[&1].gleichzeitigkeit,
        alt.kreise[&1].gleichzeitigkeit
    );
    // Eine Leuchte an L2: zurück auf L1 geht erst nach deren Änderung.
    let eine = vec![leuchten(&m, 0)[0].clone()];
    let (misch, _) = zuordnen(eine.clone(), 1, Some(Phase::L2))
        .anwenden(&dreh, &m)
        .unwrap();
    let zurueck = kreis(1, "Licht UG", Some(Phase::L1));
    assert!(zurueck
        .anwenden(&misch, &m)
        .unwrap_err()
        .contains("Zuerst die Phase ändern"));
    let (gleich, _) = zuordnen(eine, 1, Some(Phase::L1))
        .anwenden(&misch, &m)
        .unwrap();
    assert_eq!(zurueck.anwenden(&gleich, &m).unwrap().0, alt);
}

#[test]
fn fehlende_angaben_bleiben_offen_und_zaehlen_nicht_als_null() {
    let (d, mut b) = haus();
    let ohne = verbraucher_im_netz(&mut b, "Lüftungsgerät", None, 1.);
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    // Ohne Leistung lässt sich keine Quelle ansetzen.
    let (e, _) = zuordnen(vec![ohne.clone()], 1, None)
        .anwenden(&e, &m)
        .unwrap();
    let f = Vorgang::LeistungBelegen {
        verbraucher: vec![ohne],
        quelle: QUELLE.into(),
        stand: STAND.into(),
    };
    assert!(f.anwenden(&e, &m).is_err());
    let s = rechne(&e, &m);
    let q = bilanz(&s, &kreis_schritt(1));
    nah(q.summe, 48.);
    assert_eq!(q.luecken, [1, 0, 0]);
    let v = bilanz(&s, &verteiler_schritt(1));
    assert_eq!(v.luecken, [1, 0, 0]);
    assert!(!v.geklaert() && !v.warnungen.is_empty());

    // Offene Phase: Leistung steht getrennt und nicht in L1 bis L3.
    let (offen, _) = kreis(2, "Licht EG", None).anwenden(&e, &m).unwrap();
    let v = bilanz(&rechne(&offen, &m), &verteiler_schritt(1));
    nah4(v.nach, [36., 0., 36., 72.]);
    assert_eq!(v.luecken, [1, 0, 5]);
    nah(v.summe, 144.);

    // Ohne belegte Gleichzeitigkeit wird nichts abgemindert.
    let (ohne_g, _) = Vorgang::KreisGleichzeitigkeit {
        kreis: 2,
        beleg: None,
    }
    .anwenden(&e, &m)
    .unwrap();
    let q = bilanz(&rechne(&ohne_g, &m), &kreis_schritt(2));
    nah(q.summe, 120.);
    assert_eq!(q.luecken, [0, 1, 0]);
}

#[test]
fn geaenderte_leistung_entwertet_den_beleg() {
    let (d, mut b) = haus();
    let key = verbraucher_im_netz(&mut b, "Pumpe", Some(200.), 1.);
    let id: u32 = key.strip_prefix("net/").unwrap().parse().unwrap();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    let (e, _) = Vorgang::alle(
        &[
            zuordnen(vec![key.clone()], 3, None),
            Vorgang::LeistungBelegen {
                verbraucher: vec![key.clone()],
                quelle: QUELLE.into(),
                stand: STAND.into(),
            },
        ],
        &e,
        &m,
    )
    .unwrap();
    let mut s = rechne(&e, &m);
    assert!(bilanz(&s, &kreis_schritt(3)).geklaert());
    b.network.probe_last(id, Some(250.));
    let neu = Modellstand::lies(&d, &b);
    let gerechnet = aktualisiere(&mut s, &e, &neu).unwrap();
    assert_eq!(gerechnet, [kreis_schritt(3), verteiler_schritt(1)]);
    let q = bilanz(&s, &kreis_schritt(3));
    nah(q.anschluss, 346.);
    assert_eq!(q.luecken, [0, 1, 0]);

    // Fehlt das Objekt, bleibt die Zuordnung sichtbar offen.
    let mut fehlt = neu;
    fehlt.verbraucher.remove(&key);
    let q = bilanz(&rechne(&e, &fehlt), &kreis_schritt(3));
    nah(q.anschluss, 96.);
    assert_eq!(q.luecken, [1, 0, 0]);
}

#[test]
fn nur_betroffene_schritte_und_alte_laeufe_wiederholbar() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let e = referenz(&m, REIHUM);
    let mut s = rechne(&e, &m);
    assert!(aktualisiere(&mut s, &e, &m).unwrap().is_empty());
    let alt = s.ergebnisse[&kreis_schritt(2)].gueltig().unwrap().clone();
    let (neu, _) = Vorgang::KreisGleichzeitigkeit {
        kreis: 2,
        beleg: Some(beleg(1.)),
    }
    .anwenden(&e, &m)
    .unwrap();
    assert_eq!(
        aktualisiere(&mut s, &neu, &m).unwrap(),
        [kreis_schritt(2), verteiler_schritt(1)]
    );
    nah(bilanz(&s, &kreis_schritt(2)).summe, 120.);
    let aktuell = s.ergebnisse[&kreis_schritt(2)].gueltig().unwrap();
    assert_ne!(aktuell.eingabe_hash, alt.eingabe_hash);
    assert!(s.archiv.iter().any(|l| l.id == alt.id));
    assert!(reproduziere(&alt, VERFAHREN).unwrap().is_empty());
    s.pruefe().unwrap();
}

#[test]
fn unterverteiler_ring_und_unzulaessige_eingaben() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let setzen = |id: u32, vor: Option<u32>| Vorgang::VerteilerSetzen {
        verteiler: id,
        name: format!("Verteiler {id}"),
        netzpunkt: None,
        einspeisung: vor,
    };
    let e = referenz(&m, REIHUM);
    let (e, _) = Vorgang::alle(
        &[
            setzen(2, None),
            setzen(1, Some(2)),
            Vorgang::VerteilerGleichzeitigkeit {
                verteiler: 2,
                beleg: Some(beleg(0.5)),
            },
        ],
        &e,
        &m,
    )
    .unwrap();
    let s = rechne(&e, &m);
    // Unterverteiler (36, 72, 36) · 0,5.
    let v = bilanz(&s, &verteiler_schritt(2));
    nah4(v.nach, [18., 36., 18., 0.]);
    nah(v.anschluss, 312.);
    assert!(setzen(2, Some(1))
        .anwenden(&e, &m)
        .unwrap_err()
        .contains("Ring"));
    let g = |b: Beleg| {
        Vorgang::KreisGleichzeitigkeit {
            kreis: 1,
            beleg: Some(b),
        }
        .anwenden(&e, &m)
    };
    assert!(g(beleg(1.2)).is_err());
    assert!(g(beleg(f64::NAN)).is_err());
    for quelle in ["", "ohne Quelle"] {
        assert!(g(Beleg {
            quelle: quelle.into(),
            ..beleg(0.4)
        })
        .is_err());
    }
    assert!(Vorgang::KreisEntfernen { kreis: 1 }
        .anwenden(&e, &m)
        .is_err());
    assert!(Vorgang::VerteilerEntfernen { verteiler: 1 }
        .anwenden(&e, &m)
        .is_err());
    assert!(zuordnen(vec!["item/unbekannt".into()], 1, None)
        .anwenden(&e, &m)
        .is_err());
}

#[test]
fn aus_dem_modell_ohne_erfundene_phase_oder_gleichzeitigkeit() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let mut s = Rechenstand::default();
    aktualisiere(&mut s, &Elektro::default(), &m).unwrap();
    assert_eq!(s.wert(&format!("{FREI_SCHRITT}.anzahl")), Some(13.));
    nah(s.wert(&format!("{FREI_SCHRITT}.anschluss")).unwrap(), 312.);
    let (e, _) = Vorgang::AusModell {}
        .anwenden(&Elektro::default(), &m)
        .unwrap();
    assert_eq!((e.verteiler.len(), e.verbraucher.len()), (1, 13));
    assert!(e
        .kreise
        .values()
        .all(|k| k.phase.is_none() && k.gleichzeitigkeit.is_none()));
    aktualisiere(&mut s, &e, &m).unwrap();
    assert!(!s.ergebnisse.contains_key(FREI_SCHRITT));
    let id = *e.verteiler.keys().next().unwrap();
    let v = bilanz(&s, &verteiler_schritt(id));
    nah4(v.nach, [0., 0., 0., 312.]);
    assert_eq!((v.luecken[0], v.luecken[2]), (0, 13));
    // Ein zweiter Aufruf ändert nichts.
    assert!(Vorgang::AusModell {}.anwenden(&e, &m).is_err());
}

#[test]
fn speichern_laden_und_alte_datei() {
    let (d, mut b) = haus();
    let alt = crate::detail::encode(&d, &b);
    assert!(!alt.contains("\"elektro\":"));
    assert!(crate::detail::decode(alt.as_bytes())
        .unwrap()
        .1
        .elektro
        .is_empty());
    let m = Modellstand::lies(&d, &b);
    b.elektro = referenz(&m, REIHUM);
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, b.elektro);
    let v = bilanz(
        &rechne(&b2.elektro, &Modellstand::lies(&d2, &b2)),
        &verteiler_schritt(1),
    );
    nah4(v.nach, [36., 72., 36., 0.]);
    b.elektro.kreise.get_mut(&1).unwrap().verteiler = 9;
    assert!(crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).is_err());
}

fn plan(c: &egui::Context) -> Plan {
    let (d, b) = haus();
    let mut p = Plan::new(c);
    p.load_project(d, b, "Wohnhaus");
    p
}

#[test]
fn agent_vorschau_uebernahme_und_ruecknahme() {
    let mut p = plan(&egui::Context::default());
    let m = Modellstand::lies(&p.doc, &p.book);
    let json = serde_json::to_string(&vorgaenge(&m, REIHUM)).unwrap();
    assert!(p.elektro_vorschlag("{\"vorgang\":\"unbekannt\"}").is_err());
    p.elektro_vorschlag(&json).unwrap();
    // Nur Vorschau, der Plan ist unverändert.
    assert!(p.elektro.pending() && p.book.elektro.is_empty());
    let ziel = m.verbraucher[&leuchten(&m, 2)[0]].ziel;
    assert!(p.elektro_zeigen(ziel).is_err());
    p.elektro_uebernehmen().unwrap();
    assert!(!p.elektro.pending());
    let soll = referenz(&m, REIHUM);
    assert_eq!(p.book.elektro, soll);
    p.history(false);
    assert!(p.book.elektro.is_empty());
    p.history(true);
    assert_eq!(p.book.elektro, soll);
}

#[test]
fn sprung_zum_bauteil_und_zum_netzpunkt() {
    let mut p = plan(&egui::Context::default());
    let m = Modellstand::lies(&p.doc, &p.book);
    let ziel = m.verbraucher[&leuchten(&m, 2)[0]].ziel;
    let Ziel::Bauteil(ebene, id) = ziel else {
        panic!("Leuchte ohne Bauteil")
    };
    p.open_elektro();
    p.elektro_zeigen(ziel).unwrap();
    assert!(!p.elektro.open);
    assert_eq!((p.book.index(), p.sel), (ebene, Some(id)));
    let zentrale = *m.zentralen.keys().next().unwrap();
    p.open_elektro();
    p.elektro_zeigen(Ziel::Netzpunkt(zentrale)).unwrap();
    assert!(p.network.open && !p.elektro.open);
    assert!(p.elektro_zeigen(Ziel::Netzpunkt(u32::MAX)).is_err());
}

fn bild(
    c: &egui::Context,
    p: &mut Plan,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    c.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            focused: true,
            ..Default::default()
        },
        |c| p.ui(c),
    )
}
/// Mitte eines vollständig sichtbaren Textes.
pub(super) fn ort(
    c: &egui::Context,
    p: &mut Plan,
    size: egui::Vec2,
    text: &str,
) -> Option<egui::Pos2> {
    for _ in 0..4 {
        bild(c, p, size, vec![]);
    }
    bild(c, p, size, vec![]).shapes.iter().rev().find_map(|s| {
        let egui::Shape::Text(t) = &s.shape else {
            return None;
        };
        // Rechtsbündiger Text beginnt links von `pos`.
        let r = t.galley.rect.translate(t.pos.to_vec2());
        (t.galley.text() == text
            && s.clip_rect.expand(1.).contains_rect(r)
            && egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(r))
        .then_some(r.center())
    })
}
pub(super) fn klick(c: &egui::Context, p: &mut Plan, size: egui::Vec2, text: &str) {
    let pos = ort(c, p, size, text).unwrap_or_else(|| panic!("Nicht sichtbar · {text}"));
    bild(c, p, size, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        bild(
            c,
            p,
            size,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    bild(c, p, size, vec![]);
}

/// Mit dem Mausrad durch die Eigenschaften rollen, bis der Text ganz sichtbar
/// ist. Sie stehen am rechten Rand des Bereichs.
pub(super) fn rolle(c: &egui::Context, p: &mut Plan, size: egui::Vec2, text: &str) {
    let feld = crate::bereich::feld(c);
    let zeiger = egui::pos2(feld.right() - 170., feld.center().y);
    // Zuerst ganz nach oben, danach schrittweise abwärts.
    for delta in std::iter::once(4000.).chain([-60.; 40]) {
        if ort(c, p, size, text).is_some() {
            return;
        }
        let rad = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., delta),
            modifiers: egui::Modifiers::NONE,
        };
        bild(c, p, size, vec![egui::Event::PointerMoved(zeiger), rad]);
        // Das Rollen läuft über mehrere Bilder aus.
        for _ in 0..20 {
            bild(c, p, size, vec![]);
        }
    }
    panic!("Auch nach dem Rollen nicht sichtbar · {text}");
}
/// Zum Text rollen und ihn anklicken.
pub(super) fn rollklick(c: &egui::Context, p: &mut Plan, size: egui::Vec2, text: &str) {
    rolle(c, p, size, text);
    klick(c, p, size, text);
}

/// Zum Feld mit diesem Hinweistext rollen, hineinklicken und schreiben.
pub(super) fn tippe(c: &egui::Context, p: &mut Plan, size: egui::Vec2, hinweis: &str, text: &str) {
    rollklick(c, p, size, hinweis);
    bild(c, p, size, vec![egui::Event::Text(text.into())]);
}

#[test]
fn bereich_passt_in_die_fenstergroessen() {
    for size in [
        egui::vec2(1440., 900.),
        egui::vec2(1280., 720.),
        egui::vec2(1024., 620.),
    ] {
        let c = egui::Context::default();
        let mut p = plan(&c);
        let m = Modellstand::lies(&p.doc, &p.book);
        p.elektro_vorschlag(&serde_json::to_string(&vorgaenge(&m, REIHUM)).unwrap())
            .unwrap();
        for text in [
            "Verbraucher und Verteilung",
            "Unterverteilung",
            "Aus dem Modell ergänzen",
            "Verwerfen",
            "Übernehmen",
        ] {
            assert!(
                ort(&c, &mut p, size, text).is_some(),
                "{text} sichtbar bei {size:?}"
            );
        }
    }
    // Im schmalen Fenster scrollt der Bereich, der Titel bleibt sichtbar.
    let c = egui::Context::default();
    let mut p = plan(&c);
    p.open_elektro();
    let size = egui::vec2(720., 640.);
    assert!(ort(&c, &mut p, size, "Verbraucher und Verteilung").is_some());
}

/// Texte der Liste, in der `anker` steht, mit ihrem Rechteck und dem
/// sichtbaren Ausschnitt der Liste.
fn liste(
    c: &egui::Context,
    p: &mut Plan,
    size: egui::Vec2,
    anker: &str,
) -> (egui::Rect, Vec<(String, egui::Rect)>) {
    for _ in 0..4 {
        bild(c, p, size, vec![]);
    }
    let texte: Vec<_> = bild(c, p, size, vec![])
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((
                s.clip_rect,
                t.galley.text().to_string(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    let feld = texte
        .iter()
        .find(|t| t.1 == anker)
        .unwrap_or_else(|| panic!("Nicht gezeichnet · {anker}"))
        .0;
    let innen = texte.into_iter().filter(|t| t.0 == feld);
    (feld, innen.map(|(_, text, r)| (text, r)).collect())
}

/// Bei 720 Punkten stehen Kennung, Absicherung, Leitung und Ergebnis ohne
/// seitliches Scrollen da, und kein Text der Liste ragt über ihren Rand.
#[test]
fn listen_passen_in_ein_schmales_fenster() {
    let kreis = "    E-01  Licht UG";
    for size in [egui::vec2(720., 640.), egui::vec2(1024., 620.)] {
        for (ansicht, anker, spalten) in [
            (
                "Verteilung",
                kreis,
                ["Stand", "Absicherung", "Leitung", "Summe"],
            ),
            (
                "Leitungen",
                "E-01  Licht UG",
                ["Stand", "Absicherung", "Leitung", "Länge"],
            ),
            (
                "Bemessung",
                kreis,
                ["Prüfungen", "Absicherung", "Leitung", "Spannungsfall"],
            ),
            (
                "Verbraucher",
                "Quelle der Leistung",
                ["Stromkreis", "Ort", "Leistung", "Phase"],
            ),
        ] {
            let c = egui::Context::default();
            let mut p = plan(&c);
            let m = Modellstand::lies(&p.doc, &p.book);
            let mut liste_neu = vorgaenge(&m, REIHUM);
            // Lange Bezeichnungen dürfen die Liste nicht verbreitern.
            liste_neu.push(Vorgang::LeitungstypSetzen {
                kreis: 1,
                angabe: Some(Angabe {
                    text: "Synthetische Leitung mit einer sehr langen Bezeichnung und fünf Adern"
                        .into(),
                    quelle: QUELLE.into(),
                    stand: STAND.into(),
                }),
            });
            liste_neu.push(kreis_lang(2));
            p.elektro_vorschlag(&serde_json::to_string(&liste_neu).unwrap())
                .unwrap();
            klick(&c, &mut p, size, ansicht);
            let (feld, texte) = liste(&c, &mut p, size, anker);
            assert!(feld.right() <= crate::bereich::feld(&c).right());
            for (text, r) in &texte {
                assert!(
                    r.left() >= feld.left() && r.right() <= feld.right(),
                    "{ansicht} · „{text}“ ragt bei {size:?} über die Liste, {r:?} in {feld:?}"
                );
            }
            for spalte in spalten {
                assert!(
                    texte
                        .iter()
                        .any(|(text, r)| text == spalte && feld.contains_rect(*r)),
                    "{ansicht} · {spalte} sichtbar bei {size:?}"
                );
            }
        }
    }
}
fn kreis_lang(nr: u16) -> Vorgang {
    kreis(
        nr,
        "Licht im Erdgeschoss mit einer ungewöhnlich langen Bezeichnung",
        Some(Phase::L2),
    )
}

/// Ab 1280 Punkten bleibt die Tabelle mit ihren Spalten.
#[test]
fn breite_fenster_behalten_die_tabelle() {
    for size in [egui::vec2(1280., 720.), egui::vec2(1440., 900.)] {
        let c = egui::Context::default();
        let mut p = plan(&c);
        let m = Modellstand::lies(&p.doc, &p.book);
        p.elektro_vorschlag(&serde_json::to_string(&vorgaenge(&m, REIHUM)).unwrap())
            .unwrap();
        for text in ["Verteiler und Stromkreis", "Phase", "Anschluss", "Gleichz."] {
            assert!(ort(&c, &mut p, size, text).is_some(), "{text} bei {size:?}");
        }
        // Die Absicherung steht nur in den mehrzeiligen Einträgen.
        assert!(ort(&c, &mut p, size, "Absicherung").is_none());
    }
}

#[test]
fn bedienung_von_der_liste_zum_bauteil() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = plan(&c);
    let m = Modellstand::lies(&p.doc, &p.book);
    let v = &m.verbraucher[&leuchten(&m, 0)[0]];
    let Ziel::Bauteil(ebene, id) = v.ziel else {
        panic!("Leuchte ohne Bauteil")
    };
    p.open_elektro();
    klick(&c, &mut p, size, "Verbraucher");
    klick(&c, &mut p, size, &v.name);
    klick(&c, &mut p, size, "Im Grundriss zeigen");
    assert!(!p.elektro.open);
    assert_eq!((p.book.index(), p.sel), (ebene, Some(id)));
}
