//! Synthetische Rechenproben mit von Hand gebildeten Summen. Wichten und
//! Projektfaktoren sind Prüfannahmen und keine normativen Vorgaben.
use super::{
    ablauf::ansetzen,
    nutzung::vorschlag_test,
    vorschau::{doppelt, Herkunft, Vorschau},
    *,
};
use crate::{
    bilanz::Quelle,
    plan::{raumdaten::Raum, Bauteil, Geschoss, Pt},
    system::{Körper, Lager},
};
use serde_json::json;

const TEST: &str = "Synthetische Prüfannahme ohne Projektgeltung";
const G_PLATTE: f64 = 20. * 0.2 * 25.; // 100 kN
const G_BODEN: f64 = 20. * (0.015 * 22. + 0.06 * 22. + 0.03 * 1.); // 33,6 kN

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * (1. + b.abs()), "{a} statt {b}");
}
fn stoff(wichte: f64) -> Stoff {
    Stoff {
        wichte,
        quelle: TEST.into(),
    }
}
fn schale(id: &str, kontur: Vec<Punkt>, b: f64) -> Körper {
    Körper {
        id: id.into(),
        geschoss: "EG".into(),
        rolle: Rolle::Tragend,
        flaeche: true,
        kontur,
        b,
        material: "B".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        ..Default::default()
    }
}
fn teil(token: &str, art: &str, a: [f64; 2], b: [f64; 2], dicke: f64, hoehe: f64) -> Bauteil {
    Bauteil {
        token: token.into(),
        fach: Quelle::default(),
        art: art.into(),
        geschoss: 0,
        a: Pt { x: a[0], y: a[1] },
        b: Pt { x: b[0], y: b[1] },
        dicke,
        hoehe,
        bezug: None,
    }
}
fn lager(orte: &[Punkt]) -> Vec<Lager> {
    orte.iter()
        .map(|&ort| Lager {
            ort,
            fix: [true; 6],
            ..Default::default()
        })
        .collect()
}
fn rechteck(x: [f64; 2], y: [f64; 2]) -> Vec<Punkt> {
    vec![
        [x[0], y[0], 0.],
        [x[1], y[0], 0.],
        [x[1], y[1], 0.],
        [x[0], y[1], 0.],
    ]
}
/// Decke 6 × 4 m mit Loch 2 × 2 m, Bodenaufbau 15 + 60 + 30 mm, ein Raum und
/// eine leichte Wand von 3 m Länge, 2,5 m Höhe und 115 mm Dicke.
fn decke() -> (Plan, System) {
    let mut p = Plan::neu();
    p.ebenen = vec!["EG".into()];
    p.geschosse = vec![Geschoss {
        kennung: "storey/0".into(),
        ffb: 0.205,
        licht: 2.5,
        aufbau: 0.105,
        bodenlagen: Some([0.015, 0.06, 0.03]),
        platte: "platte".into(),
        mitte: 0.,
        oben: 2.8,
        dachgruppe: None,
    }];
    p.teile = vec![
        teil("platte", "Decke", [0., 0.], [6., 4.], 0.2, 0.),
        teil("boden", "Bodenaufbau", [0., 0.], [6., 4.], 0.105, 0.),
        teil("wand", "Wand", [0.5, 0.5], [3.5, 0.5], 0.115, 2.5),
    ];
    let rand = vec![[0., 0.], [6., 0.], [6., 4.], [0., 4.]];
    p.raeume = vec![Raum {
        key: "r1".into(),
        slot: "room/1".into(),
        geschoss: 0,
        nummer: "0.01".into(),
        name: "Zimmer".into(),
        nutzung: "Wohnen".into(),
        belag: String::new(),
        punkte: rand.clone(),
        achsen: rand,
        flaeche: 24.,
        waende: vec![],
        offen: String::new(),
        hinweis: String::new(),
    }];
    let mut s = System::quelle(&p);
    let mut platte = schale("platte", rechteck([0., 6.], [0., 4.]), 0.2);
    platte.aussparungen = vec![rechteck([2., 4.], [1., 3.])];
    let passiv = |id: &str| Körper {
        id: id.into(),
        geschoss: "EG".into(),
        rolle: Rolle::Nichttragend,
        grund: TEST.into(),
        ..Default::default()
    };
    s.teile = vec![platte, passiv("boden"), passiv("wand")];
    s.lasten.clear();
    s.lager = lager(&[[0., 0., 0.], [6., 0., 0.], [6., 4., 0.], [0., 4., 0.]]);
    (p, s)
}
fn eingabe() -> Eingabe {
    Eingabe {
        land: "DE".into(),
        region: "Bayern".into(),
        datum: "2026-12-24".into(),
        regel: TEST.into(),
        rc: 2,
        beleg: TEST.into(),
        querverteilung: Some(true),
        stoffe: [
            ("B", 25.),
            ("Belag", 22.),
            ("Estrich", 22.),
            ("Trittschalldämmung", 1.),
        ]
        .map(|(n, g)| (n.to_string(), stoff(g)))
        .into(),
        trennwand: Trennwand {
            art: Wandart::Zuschlag,
            wichte: 10.,
            quelle: TEST.into(),
        },
        ..Default::default()
    }
}
fn oesterreich() -> Eingabe {
    let faktor = |klasse: &str, nr: &str, gamma, psi, xi| Faktor {
        klasse: klasse.into(),
        abschnitt: format!("ÖNORM B 1990-1:2013-01-01 und ÖNORM B 1991-1-{nr} · Prüfannahme"),
        hinweis: TEST.into(),
        gamma,
        psi,
        xi,
    };
    let psi = [Some(0.7), Some(0.5), Some(0.3)];
    Eingabe {
        land: "AT".into(),
        region: "Tirol".into(),
        beleg: "ÖNORM B 1991-1-1:2020-12-01 · synthetische Prüfannahme".into(),
        nutzungen: vec![Nutzung {
            nutzung: "Wohnen".into(),
            code: "A".into(),
            klasse: "A1".into(),
            qk: Some(2.),
            einzelkn: Some(2.),
            beleg: "ÖNORM B 1991-1-1:2020-12-01 · synthetische Prüfannahme".into(),
            ..Default::default()
        }],
        trennwand: Trennwand {
            art: Wandart::Linie,
            ..eingabe().trennwand
        },
        faktoren: [
            (
                "G",
                faktor("Ständig", "1", [Some(1.), Some(1.35)], [None; 3], None),
            ),
            ("A", faktor("A1", "1", [None, Some(1.5)], psi, None)),
            (
                "S",
                faktor(
                    "Schnee",
                    "3",
                    [None, Some(1.5)],
                    [Some(0.5), Some(0.2), Some(0.)],
                    None,
                ),
            ),
        ]
        .map(|(k, f)| (k.to_string(), f))
        .into(),
        ..eingabe()
    }
}
fn summe(v: &Vorschau, fall: &str) -> Punkt {
    v.faelle
        .iter()
        .find(|f| f.fall == fall)
        .unwrap_or_else(|| panic!("{fall} fehlt: {:?}", v.stand().offen))
        .kraft
}
fn kennungen(v: &Vorschau) -> BTreeSet<&str> {
    v.stand().offen.iter().map(|o| o.kennung.as_str()).collect()
}
/// Alle begründbaren Punkte abgrenzen und den Ansatz bestätigen.
fn bestaetigt(v: Vorschau, p: &Plan) -> System {
    let mut s = v.system;
    let a = s.lastansatz.as_mut().unwrap();
    for o in &a.offen {
        assert!(!o.sperre, "{} · {}", o.kennung, o.text);
        a.eingabe.abgrenzung.insert(o.kennung.clone(), TEST.into());
    }
    bestaetigen(&mut s, p, "Prüfperson").unwrap();
    s
}
/// STR-18 · Die Decke mit bestätigtem Lastansatz für den Bemessungslauf.
pub(crate) fn decke_mit_ansatz() -> (Plan, System) {
    let (p, s) = decke();
    let v = ansetzen(&s, &p, &eingabe()).unwrap();
    let s = bestaetigt(v, &p);
    (p, s)
}
/// Lagersumme je Lastfall aus dem gemeinsamen Rechenkern.
fn lagersummen(s: &System, p: &Plan) -> BTreeMap<String, Punkt> {
    let m = s.netz(p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    m.faelle
        .iter()
        .zip(&l.faelle)
        .map(|(n, f)| {
            let r = std::array::from_fn(|i| f.lager.iter().map(|k| k[i]).sum());
            (n.clone(), r)
        })
        .collect()
}
#[test]
fn decke_mit_oeffnung_de_lastsumme_gleich_lagersumme() {
    let (p, s) = decke();
    let v = ansetzen(&s, &p, &eingabe()).unwrap();
    // Wand 0,115 · 2,5 · 10 = 2,875 kN/m, also Stufe bis 3 kN/m mit 0,8 kN/m².
    let q = "Q A2 mit Trennwänden bis 3 kN/m";
    nah(-summe(&v, G)[2], G_PLATTE + G_BODEN);
    nah(-summe(&v, q)[2], 20. * (1.5 + 0.8));
    let g = &v.bilanz["platte"];
    nah(g[&Herkunft::Eigengewicht], G_PLATTE);
    nah(g[&Herkunft::Aufbau], G_BODEN);
    assert_eq!(g.len(), 2);
    let s = bestaetigt(v, &p);
    let r = lagersummen(&s, &p);
    nah(r[G][2], 133.6);
    nah(r[q][2], 46.);
    // 1,35 · 133,6 + 1,5 · 46 = 249,36 kN als größte Auflast.
    let n = s.norm.as_ref().unwrap().bilden(&s).unwrap();
    let max = n
        .iter()
        .map(|f| f.factors.iter().map(|(k, x)| x * r[k][2]).sum::<f64>())
        .fold(0., f64::max);
    nah(max, 249.36);
}
/// Wohnen und Büro auf derselben Decke, je 10 m² neben dem Loch.
#[test]
fn zwei_nutzungen_fuehren_gemeinsam() {
    let (mut p, s) = decke();
    let feld = |a: f64, b: f64| vec![[a, 0.], [b, 0.], [b, 4.], [a, 4.]];
    let mut buero = p.raeume[0].clone();
    buero.key = "r2".into();
    buero.slot = "room/2".into();
    buero.nummer = "0.02".into();
    buero.nutzung = "Büro".into();
    p.raeume.push(buero);
    for (r, [a, b]) in p.raeume.iter_mut().zip([[0., 3.], [3., 6.]]) {
        r.punkte = feld(a, b);
        r.achsen = feld(a, b);
        r.flaeche = 12.;
    }
    let mut e = eingabe();
    e.trennwand.art = Wandart::Linie;
    let v = ansetzen(&s, &p, &e).unwrap();
    let g = 133.6 + 8.625;
    nah(-summe(&v, G)[2], g);
    nah(-summe(&v, "Q A2")[2], 10. * 1.5);
    nah(-summe(&v, "Q B1")[2], 10. * 2.);
    let n = v.system.norm.as_ref().unwrap();
    for (k, a) in &n.aktionen {
        assert_eq!(a.nutzlast, k != G, "{k}");
    }
    // Beide führen: 1,35 · 142,225 + 1,5 · (15 + 20) kN.
    let max = n
        .bilden(&v.system)
        .unwrap()
        .iter()
        .map(|f| {
            f.factors
                .iter()
                .map(|(k, x)| -x * summe(&v, k)[2])
                .sum::<f64>()
        })
        .fold(0., f64::max);
    nah(max, 1.35 * g + 1.5 * 35.);
}
#[test]
fn oesterreich_mit_linienlast_und_eigenen_faktoren() {
    let (p, s) = decke();
    let v = ansetzen(&s, &p, &oesterreich()).unwrap();
    // Wand als Linienlast: 3 m · 2,875 kN/m = 8,625 kN, kein Zuschlag in Q.
    nah(-summe(&v, G)[2], 100. + 33.6 + 8.625);
    nah(-summe(&v, "Q A A1")[2], 40.);
    nah(v.bilanz["platte"][&Herkunft::Trennwand], 8.625);
    let s = bestaetigt(v, &p);
    let r = lagersummen(&s, &p);
    nah(r[G][2], 142.225);
    nah(r["Q A A1"][2], 40.);
    let n = s.norm.as_ref().unwrap();
    assert_eq!((n.country.as_str(), n.region.as_str()), ("AT", "Tirol"));
    // Ohne belegte Faktoren entsteht in AT kein Ersatzwert.
    let (p, s) = decke();
    let mut e = oesterreich();
    e.faktoren.remove("A");
    let v = ansetzen(&s, &p, &e).unwrap();
    assert!(kennungen(&v).contains("raum/r1"));
    assert!(v.faelle.iter().all(|f| f.fall == G));
}
#[test]
fn fehlende_angaben_bleiben_mit_kennung_offen() {
    let (mut p, s) = decke();
    p.raeume[0].nutzung = "Flur".into();
    let mut e = eingabe();
    e.stoffe.remove("Estrich");
    let v = ansetzen(&s, &p, &e).unwrap();
    let offen = kennungen(&v);
    for k in ["aufbau/platte", "raum/r1", "klima/wind", "klima/schnee"] {
        assert!(offen.contains(k), "{k} fehlt in {offen:?}");
    }
    nah(-summe(&v, G)[2], G_PLATTE);
    let mut s = v.system;
    assert!(bestaetigen(&mut s, &p, "Prüfperson").is_err());
    assert!(s.netz(&p).err().unwrap().contains("bestätigen"));
    // Auch die Wichte des Tragwerks wird nicht geraten.
    let (p, s) = decke();
    let mut e = eingabe();
    e.stoffe.remove("B");
    let v = ansetzen(&s, &p, &e).unwrap();
    assert!(kennungen(&v).contains("bauteil/platte"));
    assert!(!v.bilanz["platte"].contains_key(&Herkunft::Eigengewicht));
    // A2 und A3 unterscheiden sich durch die Querverteilung.
    assert!(vorschlag_test("Wohnen", None).is_err());
    assert_eq!(vorschlag_test("Wohnen", Some(false)), Ok("A3"));
    assert!(vorschlag_test("Technik", Some(true)).is_err());
    // Land und Bundesland sind Pflicht.
    let e = Eingabe {
        region: "Tirol".into(),
        ..eingabe()
    };
    assert!(ansetzen(&s, &p, &e).is_err());
}
#[test]
fn gewicht_zaehlt_nur_einmal() {
    let (p, mut s) = decke();
    // Eigenes Eigengewicht der Platte. Der Ansatz ergänzt es kein zweites Mal.
    s.teile[0].wichte = Some(25.);
    s.lasten.push(Last {
        fall: G.into(),
        id: "platte".into(),
        eigengewicht: true,
        ..Default::default()
    });
    let e = eingabe();
    let v = ansetzen(&s, &p, &e).unwrap();
    nah(-summe(&v, G)[2], 133.6);
    // Erneuern ersetzt die eigenen Zeilen und lässt fremde stehen.
    let w = ansetzen(&v.system, &p, &e).unwrap();
    nah(-summe(&w, G)[2], 133.6);
    assert_eq!(v.zeilen.len(), w.zeilen.len());
    assert!(w.system.lasten.contains(&s.lasten[0]));
    // Zuschlag und Linienlast schließen sich für dieselbe Wand aus.
    let linie = Eingabe {
        trennwand: Trennwand {
            art: Wandart::Linie,
            ..e.trennwand.clone()
        },
        ..e
    };
    let v = ansetzen(&w.system, &p, &linie).unwrap();
    nah(-summe(&v, "Q A2")[2], 30.);
    nah(-summe(&v, G)[2], 133.6 + 8.625);
    // Eine weitere Last derselben Wand als eigener Eintrag bleibt allein stehen.
    let zeile = v
        .system
        .lasten
        .iter()
        .find(|l| l.quelle == "wand")
        .unwrap()
        .clone();
    let (_, mut s) = decke();
    s.lasten.push(zeile);
    let v = ansetzen(&s, &p, &linie).unwrap();
    nah(v.bilanz["platte"][&Herkunft::Trennwand], 8.625);
    // Zwei Wege für dieselbe Quelle werden gemeldet.
    let mut s = v.system;
    s.lasten.push(Last {
        fall: G.into(),
        id: "platte".into(),
        quelle: "platte".into(),
        v: [0., 0., -5.],
        ..Default::default()
    });
    assert!(doppelt(&s, &p).iter().any(|(k, _)| k == "doppelt/platte"));
}
#[test]
fn aenderung_macht_den_ansatz_veraltet() {
    let (p, s) = decke();
    let s = bestaetigt(ansetzen(&s, &p, &eingabe()).unwrap(), &p);
    assert!(s.netz(&p).is_ok());
    let zustand = |s: &System, p: &Plan| s.lastansatz.as_ref().unwrap().zustand(s, p);
    assert_eq!(zustand(&s, &p), Zustand::Bestaetigt);
    let mut dicker = s.clone();
    dicker.teile[0].b = 0.22;
    assert_eq!(zustand(&dicker, &p), Zustand::Veraltet);
    assert!(dicker.netz(&p).is_err());
    let mut mehr = s.clone();
    mehr.lasten[0].v[2] -= 1.;
    assert_eq!(zustand(&mehr, &p), Zustand::Veraltet);
    // STR-11 · Eine geänderte Profildrehung hebt die Bestätigung auf.
    let mut gedreht = s.clone();
    gedreht.teile[0].profildrehung = 90.;
    assert_eq!(zustand(&gedreht, &p), Zustand::Veraltet);
    // Lager und Steifigkeit gehören nicht zum Lastansatz.
    let mut steif = s.clone();
    steif.teile[0].e_gpa = 33.;
    assert_eq!(zustand(&steif, &p), Zustand::Bestaetigt);
    // Eine neue PLAN-Revision übernimmt die Angaben, aber keine Bestätigung.
    let mut neu = p.clone();
    neu.bezug.revision = "Neu".into();
    neu.bezug.digest = hash(&"neu");
    let f = s.fortschreiben(&p, &neu);
    assert_eq!(zustand(&f, &neu), Zustand::Unbestaetigt);
    assert_eq!(
        f.lastansatz.as_ref().unwrap().eingabe.stoffe,
        s.lastansatz.as_ref().unwrap().eingabe.stoffe
    );
    let v = ansetzen(&f, &neu, &eingabe()).unwrap();
    nah(-summe(&v, G)[2], 133.6);
}
#[test]
fn suchschritt_fuehrt_das_eigengewicht_nach() {
    let (p, s) = decke();
    let v = ansetzen(&s, &p, &eingabe()).unwrap();
    assert!(nachfuehren(&v.system, &v.system, &p).is_err());
    let s = bestaetigt(v, &p);
    let mut kopie = s.clone();
    kopie.teile[0].b = 0.24;
    let neu = nachfuehren(&s, &kopie, &p).unwrap();
    // 20 m² · 0,24 m · 25 kN/m³ = 120 kN statt 100 kN.
    nah(lagersummen(&neu, &p)[G][2], 120. + G_BODEN);
    assert_eq!(
        neu.lastansatz.as_ref().unwrap().zustand(&neu, &p),
        Zustand::Unbestaetigt
    );
    // Gespeichert und wieder gelesen darf die Kopie nicht mehr rechnen.
    let gelesen: System = serde_json::from_value(serde_json::to_value(&neu).unwrap()).unwrap();
    assert!(gelesen.netz(&p).is_err());
}
/// Vier Wände 3 m hoch auf 10 × 8 m und eine Dachplatte auf den Wandköpfen.
fn kasten() -> (Plan, System) {
    let mut p = Plan::neu();
    p.ebenen = vec!["EG".into()];
    let mut s = System::quelle(&p);
    let wand = |id: &str, a: [f64; 2], b: [f64; 2]| {
        schale(
            id,
            vec![
                [a[0], a[1], 0.],
                [b[0], b[1], 0.],
                [b[0], b[1], 3.],
                [a[0], a[1], 3.],
            ],
            0.2,
        )
    };
    let mut dach = schale("dach", rechteck([0., 10.], [0., 8.]), 0.2);
    for q in &mut dach.kontur {
        q[2] = 3.;
    }
    s.teile = vec![
        wand("sued", [0., 0.], [10., 0.]),
        wand("ost", [10., 0.], [10., 8.]),
        wand("nord", [10., 8.], [0., 8.]),
        wand("west", [0., 8.], [0., 0.]),
        dach,
    ];
    s.lasten.clear();
    s.lager = lager(&[[0., 0., 0.], [10., 0., 0.], [10., 8., 0.], [0., 8., 0.]]);
    (p, s)
}
fn klima(
    schnee: serde_json::Value,
    wind: serde_json::Value,
) -> Box<crate::gebaeudelasten::Eingabe> {
    let daecher = json!([{
        "id": "FREI-D", "name": "Dach", "form": "Flach", "z": 3.,
        "ring": [[0., 0.], [10., 0.], [10., 8.], [0., 8.]],
        "waende": ["sued", "ost", "nord", "west"]
    }]);
    serde_json::from_value(json!({
        "ort": "Prüfort", "hoehe": 300., "boden": 0.,
        "daecher": daecher, "schnee": schnee, "wind": wind
    }))
    .unwrap()
}
fn windangaben() -> serde_json::Value {
    let r = json!({"qp": 0.65, "qi": 0.65, "zi": 3., "innen": [-0.3, 0.2], "beleg": TEST});
    json!({
        "beleg": TEST, "grenzen": TEST, "innenbeleg": TEST, "wirksam": 24.,
        "richtung": [r, r, r, r]
    })
}
#[test]
fn schnee_und_wind_auf_dach_und_fassade() {
    let (p, s) = kasten();
    let mut e = eingabe();
    e.klima = Some(klima(
        json!({"beleg": TEST, "zone": "2", "daecher": {"FREI-D": {"beleg": TEST}}}),
        windangaben(),
    ));
    e.wartung = vec![Wartung {
        bauteil: "dach".into(),
        ort: [5., 4.],
        ..Default::default()
    }];
    let v = ansetzen(&s, &p, &e).unwrap();
    let offen = &v.stand().offen;
    assert!(offen.iter().all(|o| !o.sperre), "{offen:?}");
    assert!(!kennungen(&v).contains("klima/wind"), "{offen:?}");
    assert!(!kennungen(&v).contains("klima/schnee"), "{offen:?}");
    // sk = 0,25 + 1,91 · ((300 + 140) / 760)² = 0,8902 kN/m², μ = 0,8, 80 m².
    let sk = 0.25 + 1.91 * (440_f64 / 760.).powi(2);
    let schnee = v
        .faelle
        .iter()
        .find(|f| f.kategorie.contains("Schnee"))
        .unwrap();
    nah(-schnee.kraft[2], 0.8 * sk * 80.);
    // h/d = 0,3: cpe,D = 0,70667, cpe,E = −0,31333. Der Innendruck hebt sich auf.
    // Fx = 0,65 · (0,70667 + 0,31333) · 8 · 3 = 15,912 kN in Windrichtung.
    let wind: Vec<_> = v
        .faelle
        .iter()
        .filter(|f| f.fall.starts_with("W-XP"))
        .collect();
    assert_eq!(wind.len(), 4);
    for f in &wind {
        nah(f.kraft[0], 15.912);
        assert!(f.kraft[1].abs() < 1e-6);
    }
    // Sog mit cpi = 0,2: F 1,8 m², G 3,0 m², H 19,2 m², I 56 m².
    // 0,65 · (1,8·1,8 + 3·1,2 + 19,2·0,7 + 56·0,6 + 80·0,2) = 45,422 kN.
    let sog = wind.iter().map(|f| f.kraft[2]).fold(f64::MIN, f64::max);
    nah(sog, 45.422);
    // Keine zwei Windstellungen und kein Schnee mit Wartung in einem Fall.
    let art = |k: &str| {
        v.faelle
            .iter()
            .find(|f| f.fall == k)
            .map(|f| f.kategorie.clone())
            .unwrap_or_default()
    };
    let norm = v.system.norm.as_ref().unwrap();
    for (k, a) in &norm.aktionen {
        assert_eq!(a.nutzlast, k == "H-1", "{k}");
    }
    let n = norm.bilden(&v.system).unwrap();
    assert_eq!(n.len(), v.kombinationen);
    for f in &n {
        let aktiv: Vec<_> = f.factors.iter().filter(|(_, x)| **x != 0.).collect();
        assert!(aktiv.iter().filter(|(k, _)| k.starts_with("W-")).count() <= 1);
        let h = aktiv.iter().any(|(k, _)| *k == "H-1");
        assert!(!h || aktiv.iter().all(|(k, _)| !art(k).contains("Schnee")));
    }
    let faelle: BTreeMap<_, _> = v.faelle.iter().map(|f| (f.fall.clone(), f.kraft)).collect();
    let s = bestaetigt(v, &p);
    let r = lagersummen(&s, &p);
    for (fall, k) in faelle {
        for i in 0..3 {
            nah(r[&fall][i], -k[i]);
        }
    }
}
/// 16 Windfälle, Schnee und zehn Wartungsstellen brauchen mehr als 512 Fälle.
fn viele_stellungen() -> Eingabe {
    let mut e = eingabe();
    e.klima = Some(klima(
        json!({"beleg": TEST, "zone": "2", "daecher": {"FREI-D": {"beleg": TEST}}}),
        windangaben(),
    ));
    e.wartung = (0..10)
        .map(|i| Wartung {
            bauteil: "dach".into(),
            ort: [0.5 + 0.9 * i as f64, 4.],
            ..Default::default()
        })
        .collect();
    e
}
/// Linear rechnet das Gebäude mit überlagerten Kombinationen. Lagersumme jeder
/// Kombination gleich der Summe Faktor × Last aus der Vorschau.
#[test]
fn ueber_512_faelle_werden_linear_ueberlagert() {
    let (p, s) = kasten();
    let v = ansetzen(&s, &p, &viele_stellungen()).unwrap();
    assert!(!kennungen(&v).contains("kombinationen"));
    assert!(v.kombinationen + v.faelle.len() > crate::fem::DIREKT);
    let kraft: BTreeMap<_, _> = v.faelle.iter().map(|f| (f.fall.clone(), f.kraft)).collect();
    let s = bestaetigt(v, &p);
    let m = s.netz(&p).unwrap();
    assert!(m.verfahren().contains("überlagert"), "{}", m.verfahren());
    let r = lagersummen(&s, &p);
    for k in &m.design {
        for i in 0..3 {
            let soll: f64 = k.factors.iter().map(|(n, w)| w * kraft[n][i]).sum();
            nah(r[&k.case][i], -soll);
        }
    }
}
/// Mit einem abhebenden Lager bleibt die Grenze von 512. Der Ansatz lässt dann
/// nichts weg, sondern sperrt.
#[test]
fn zu_viele_kombinationen_sperren_den_ansatz() {
    let (p, mut s) = kasten();
    s.lager[0].kontakt = Some([0, 0, 1]);
    s.iteration = Some(Default::default());
    let v = ansetzen(&s, &p, &viele_stellungen()).unwrap();
    let offen = &v.stand().offen;
    assert!(
        offen
            .iter()
            .any(|o| o.kennung == "kombinationen" && o.sperre),
        "{offen:?}"
    );
    let text = &offen
        .iter()
        .find(|o| o.kennung == "kombinationen")
        .unwrap()
        .text;
    assert!(text.contains("keine Kombination weggelassen"), "{text}");
    assert_eq!(v.kombinationen, 0);
    // Alle Fälle bleiben sichtbar: G, Schnee, 16 Wind und 10 Wartung.
    assert_eq!(v.faelle.len(), 28);
    // Eine Begründung schließt die Sperre nicht.
    let mut s = v.system;
    let a = s.lastansatz.as_mut().unwrap();
    for o in &a.offen {
        a.eingabe.abgrenzung.insert(o.kennung.clone(), TEST.into());
    }
    assert!(bestaetigen(&mut s, &p, "Prüfperson").is_err());
    assert!(s.netz(&p).is_err());
}
#[test]
fn oertlicher_schnee_in_oesterreich_und_fehlende_zone() {
    let (p, s) = kasten();
    let mut e = oesterreich();
    let beleg = "ÖNORM B 1991-1-3:2022-05-15 · Prüfannahme";
    let form = json!({"FREI-D": {"beleg": beleg, "mu": 0.8}});
    e.klima = Some(klima(
        json!({"beleg": beleg, "sk": 2.1, "ce": 1., "ct": 1., "daecher": form}),
        serde_json::Value::Null,
    ));
    let v = ansetzen(&s, &p, &e).unwrap();
    let offen = kennungen(&v);
    assert!(
        offen.contains("klima/wind") && !offen.contains("klima/schnee"),
        "{offen:?}"
    );
    let schnee = v.faelle.iter().find(|f| f.fall != G).unwrap();
    nah(-schnee.kraft[2], 2.1 * 0.8 * 80.); // 134,4 kN
                                            // Ohne Zone und ohne sk entsteht keine Schneelast.
    let mut e = eingabe();
    e.klima = Some(klima(
        json!({"beleg": TEST, "daecher": {"FREI-D": {"beleg": TEST}}}),
        serde_json::Value::Null,
    ));
    let v = ansetzen(&s, &p, &e).unwrap();
    assert!(kennungen(&v).contains("klima/schnee"));
    assert!(v.faelle.iter().all(|f| f.fall == G));
}
#[test]
fn wandschichten_zaehlen_nur_ausserhalb_der_schale() {
    let (mut p, mut s) = decke();
    p.teile = vec![teil("item/1", "Wand", [0., 0.], [4., 0.], 0.37, 3.)];
    p.raeume.clear();
    p.geschosse.clear();
    let kopf = json!({"book": {"walls": {"1": {
        "core": 175., "insulation": 160., "inside": 15., "outside": 20.
    }}}});
    p.bild = Some(std::sync::Arc::new(crate::Abbild {
        project: serde_json::to_vec(&kopf).unwrap(),
        rows: [(
            "item/1".to_string(),
            crate::Zeile {
                floor: 0,
                local: 1,
                class: "WALL".into(),
                host: None,
                payload: vec![],
            },
        )]
        .into(),
        nummer: 1,
        digest: p.bezug.digest.clone(),
        solar: vec![],
    }));
    let kontur = vec![[0., 0., 0.], [4., 0., 0.], [4., 0., 3.], [0., 0., 3.]];
    s.teile = vec![schale("item/1", kontur, 0.175)];
    s.lager = lager(&[[0., 0., 0.], [4., 0., 0.]]);
    let mut e = eingabe();
    for (n, g) in [
        ("Außenputz", 18.),
        ("Mineralwolle", 1.5),
        ("Innenputz", 18.),
    ] {
        e.stoffe.insert(n.into(), stoff(g));
    }
    let v = ansetzen(&s, &p, &e).unwrap();
    let g = &v.bilanz["item/1"];
    // Tragschicht 12 m² · 0,175 · 25 = 52,5 kN, Schichten 12 · 0,87 = 10,44 kN.
    nah(g[&Herkunft::Eigengewicht], 52.5);
    nah(g[&Herkunft::Schichten], 10.44);
    // Mit der Gesamtdicke als Schale sind die Schichten schon enthalten.
    s.teile[0].b = 0.37;
    let v = ansetzen(&s, &p, &e).unwrap();
    assert!(kennungen(&v).contains("schichten/item/1"));
    nah(-summe(&v, G)[2], 12. * 0.37 * 25.);
}
/// BIM-22 · Zwei Modulreihen mit 1,2 und 0,8 kN auf einer geneigten Schale.
#[test]
fn solaranlage_wird_zur_streckenlast_im_staendigen_fall() {
    let (mut p, mut s) = decke();
    // Dachfläche 6 × 4 m, 3 : 4 geneigt, neben der Decke.
    let dach = vec![[0., 10., 3.], [6., 10., 3.], [6., 14., 6.], [0., 14., 6.]];
    s.teile.push(schale("koerper/dach", dach, 0.2));
    p.teile.push(teil("koerper/dach", "Dach", [0., 10.], [6., 14.], 0.2, 0.));
    s.lager.extend(lager(&[[0., 10., 3.], [6., 10., 3.], [6., 14., 6.], [0., 14., 6.]]));
    let linie = |y: f64, kn| crate::Dachlinie {
        bauteil: "koerper/dach".into(),
        name: format!("Feld 1 · Reihe {y}"),
        a: [1., y],
        b: [5., y],
        kn,
    };
    let anlage = crate::Dachlast {
        id: "f1".into(),
        name: "Feld 1".into(),
        quelle: TEST.into(),
        linien: vec![linie(11., 1.2), linie(13., 0.8)],
        offen: vec![],
    };
    let ohne = ansetzen(&s, &p, &eingabe()).unwrap();
    let mit = |p: &mut Plan, x: crate::Dachlast| {
        p.bild = Some(std::sync::Arc::new(crate::Abbild {
            project: serde_json::to_vec(&json!({"book": {"solar": {"felder": [{}]}}})).unwrap(),
            rows: Default::default(),
            nummer: 1,
            digest: p.bezug.digest.clone(),
            solar: if x.linien.is_empty() { vec![] } else { vec![x] },
        }));
        ansetzen(&s, p, &eingabe()).unwrap()
    };
    let v = mit(&mut p, anlage.clone());
    nah(summe(&ohne, G)[2] - summe(&v, G)[2], 2.);
    nah(v.bilanz["koerper/dach"][&Herkunft::Solaranlage], 2.);
    let last: Vec<_> = v.system.lasten.iter().filter(|l| l.linie.is_some() && l.id == "koerper/dach").collect();
    assert_eq!(last.len(), 2);
    // Auf der Schale: 1 m hinter der Traufe liegt sie 0,75 m höher.
    let l = last[0].linie.as_ref().unwrap();
    nah(l.a[2], 3.75);
    nah(last[0].v[2], -0.3);
    assert!(!kennungen(&v).iter().any(|k| k.starts_with("solar")));
    // Ein zweiter Ansatz ersetzt die Zeilen und zählt sie nicht doppelt.
    let noch = ansetzen(&v.system, &p, &eingabe()).unwrap();
    nah(summe(&noch, G)[2], summe(&v, G)[2]);

    // Ragt eine Reihe über die Fläche, bleibt das ganze Feld offen.
    let mut zu_lang = anlage.clone();
    zu_lang.linien[0].b[0] = 7.;
    let v = mit(&mut p, zu_lang);
    nah(summe(&ohne, G)[2], summe(&v, G)[2]);
    assert!(kennungen(&v).contains("solar/f1"));
    // Ohne übergebene Lasten fällt die Anlage im Projekt trotzdem auf.
    let v = mit(&mut p, crate::Dachlast::default());
    assert!(kennungen(&v).contains("solar"));
}
