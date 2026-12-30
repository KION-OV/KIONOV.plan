//! Sollwerte: Plan-Rust/Test/STR-02/Handrechnung.md und
//! Plan-Rust/Test/STR-05/Handrechnung.md, vor dem ersten Lauf festgelegt.
use super::*;
use crate::{
    betontraeger::ueberschlag::balken,
    plan::{Bauteil, Pt},
    ueberschlag::{Decke, Durchstanzen, Wand},
};

#[track_caller]
fn nah(ist: f64, soll: f64, toleranz: f64) {
    assert!((ist - soll).abs() <= toleranz, "{ist} statt {soll}");
}
/// Höchstens 1 % neben der Handrechnung ohne Längsdehnung.
#[track_caller]
fn prozent(ist: f64, soll: f64) {
    nah(ist, soll, 0.01 * soll.abs());
}
fn teil(token: &str, art: &str, [a, b]: [Punkt; 2], [dicke, hoehe]: P2) -> Bauteil {
    let mut fach = crate::bilanz::Quelle { titel: Some(token.to_uppercase()), ..Default::default() };
    if matches!(art, "Stütze" | "Träger") {
        fach.linie = Some([a, b]);
        fach.material = Some("B".into());
    }
    Bauteil {
        token: token.into(),
        fach,
        art: art.into(),
        geschoss: 0,
        a: Pt { x: a[0], y: a[1] },
        b: Pt { x: b[0], y: b[1] },
        dicke,
        hoehe,
        bezug: None,
    }
}
/// Kleines Modell aus Beton mit dem zugehörigen Überschlag.
struct Haus {
    plan: Plan,
    u: Ergebnis,
    a: Angaben,
}
impl Haus {
    fn neu() -> Self {
        Self { plan: Plan::neu(), u: Ergebnis::default(), a: Angaben::default() }
    }
    fn stuetze(mut self, x: f64, y: f64, oben: f64) -> Self {
        let nr = self.anzahl("Stütze") + 1;
        self.plan.teile.push(teil(&format!("stuetze/{nr}"), "Stütze", [[x, y, 0.], [x, y, oben]], [0.3; 2]));
        self
    }
    fn traeger(mut self, a: P2, b: P2, z: f64) -> Self {
        let nr = self.anzahl("Träger") + 1;
        let achse = [[a[0], a[1], z], [b[0], b[1], z]];
        self.plan.teile.push(teil(&format!("traeger/{nr}"), "Träger", achse, [0.3, 0.5]));
        self
    }
    /// Zwei Meter breite Wand quer zur X-Achse.
    fn wand(mut self, x: f64) -> Self {
        let token = format!("wand/{}", self.anzahl("Wand") + 1);
        self.plan.teile.push(teil(&token, "Wand", [[x, -1., 0.], [x, 1., 0.]], [0.2, 3.]));
        self.u.waende.push(Wand {
            token,
            geschoss: 0,
            tragend: true,
            laenge: 2.,
            fuss: [0.; 2],
            ohne_auflager: 0.,
            auf_trennwand: None,
        });
        self
    }
    fn decke(mut self) -> Self {
        let mut t = teil("decke/1", "Decke", [[0.; 3]; 2], [0.2, 0.2]);
        t.fach.kontur = [[-1., -9.], [20., -9.], [20., 9.], [-1., 9.]].map(|[x, y]| [x, y, 4.]).to_vec();
        self.plan.teile.push(t);
        self.u.decken.push(Decke {
            token: "decke/1".into(),
            geschoss: 0,
            dach: false,
            holz: false,
            dicke: 0.2,
            flaeche: 1.,
            g: 0.,
            q: 0.,
            felder: vec![],
            lose: vec![],
            last: [0.; 2],
            reaktion: [0.; 2],
            kraefte: vec![],
            bemessung: None,
            holzlage: None,
            durchstanzen: Durchstanzen::default(),
            offen: None,
        });
        self
    }
    fn anzahl(&self, art: &str) -> usize {
        self.plan.teile.iter().filter(|t| t.art == art).count()
    }
    fn steif(mut self, token: &str, enden: [bool; 2]) -> Self {
        self.a.enden.insert(token.into(), enden);
        self
    }
    fn modelle(&self) -> Vec<Modell> {
        rechnen(&self.plan, &self.u, &self.a, &AtomicBool::new(false)).unwrap().unwrap()
    }
    fn modell(&self) -> Modell {
        let mut m = self.modelle();
        assert_eq!(m.len(), 1);
        m.remove(0)
    }
    /// Dasselbe Modell nur mit den angegebenen Lasten.
    fn mit(&self, lasten: Vec<Einwirkung>) -> Modell {
        let mut m = self.modell();
        m.lasten = lasten;
        m.zustand = rechnung::rechnen(&mut m, &AtomicBool::new(false));
        nachweis::ergaenzen(&mut m, &self.plan, &self.u);
        m
    }
}
/// Streckenlast nach unten auf jedem Stab des ersten Trägers.
fn strecke(m: &Modell, [g, q]: P2) -> Vec<Einwirkung> {
    let staebe = m.staebe.iter().filter(|s| s.bauteil == "traeger/1");
    staebe
        .flat_map(|s| [(false, g), (true, q)].map(|(q, w)| (s.id.clone(), q, w)))
        .filter(|(.., w)| *w != 0.)
        .map(|(stab, veraenderlich, w)| Einwirkung {
            stab,
            veraenderlich,
            wert: [0., 0., -w],
            punkt: None,
            quelle: "Handrechnung".into(),
        })
        .collect()
}
fn werte(m: &Modell) -> &Werte {
    m.werte().unwrap_or_else(|| panic!("{:?}", m.zustand))
}
/// Schnittgrößen des Bauteils an der Stelle `x`, unmittelbar davor.
#[track_caller]
fn bei(m: &Modell, bauteil: &str, x: f64, fall: usize) -> Schnitt {
    let v = &werte(m).verlaeufe[bauteil];
    v.ufer(x, true).unwrap_or_else(|| panic!("keine Station bei {x}")).werte[fall]
}
/// Auflagerkraft nach oben in kN an der Stelle x.
fn auflager(m: &Modell, x: f64, fall: usize) -> f64 {
    let hier = m.lager.iter().zip(&werte(m).reaktionen).filter(|(l, _)| (l.ort[0] - x).abs() < 1e-6);
    hier.map(|(_, r)| r[fall][2]).sum()
}

#[test]
fn einfeldtraeger() {
    let h = Haus::neu().wand(0.).wand(6.).traeger([0., 0.], [6., 0.], 3.);
    let m = h.mit(strecke(&h.modell(), [30., 10.]));
    for x in [0., 6.] {
        nah(auflager(&m, x, 0), 90., 1e-6);
        nah(auflager(&m, x, 1), 30., 1e-6);
        nah(auflager(&m, x, GEBRAUCH), 120., 1e-6);
        nah(auflager(&m, x, TRAGFAEHIGKEIT), 166.5, 1e-6);
    }
    nah(bei(&m, "traeger/1", 0., GEBRAUCH).v[0], 120., 1e-6);
    nah(bei(&m, "traeger/1", 6., GEBRAUCH).v[0], -120., 1e-6);
    let mitte = bei(&m, "traeger/1", 3., GEBRAUCH);
    nah(mitte.m[0], 180., 1e-6);
    nah(mitte.w, 6.968, 0.001);
    let viertel = bei(&m, "traeger/1", 1.5, GEBRAUCH);
    nah(viertel.m[0], 135., 1e-6);
    nah(viertel.w, 4.965, 0.001);
    nah(bei(&m, "traeger/1", 3., TRAGFAEHIGKEIT).m[0], 249.75, 1e-6);
    // Summe der Lasten und der einzelnen Auflagerkräfte.
    let w = werte(&m);
    nah(w.last[GEBRAUCH][2], -240., 1e-9);
    nah(w.reaktion[GEBRAUCH][2], 240., 1e-6);

    // Übergabe an die Nachweise von LIVE-05.
    let felder = nachweis::felder(&m, "traeger/1", &w.verlaeufe["traeger/1"], &m.auflagerstellen["traeger/1"]);
    assert_eq!(felder.len(), 1);
    let b = balken(0.3, 0.5, &felder[0]).unwrap();
    nah(b.biegung, 0.79, 0.01);
    nah(b.querkraft, 0.52, 0.01);
    nah(b.schlankheit, 0.915, 0.01);
    let n = &w.nachweise[0];
    nah(n.wert.auslastung.unwrap(), 0.915, 0.01);
    nah(n.wert.last, 333., 1e-6);
    assert!(n.hinweise.is_empty(), "{:?}", n.hinweise);
}

#[test]
fn traeger_ueber_zwei_felder() {
    let h = Haus::neu().wand(0.).wand(5.).wand(10.).traeger([0., 0.], [10., 0.], 3.);
    let m = h.mit(strecke(&h.modell(), [20., 0.]));
    for (x, soll) in [(0., 37.5), (5., 125.), (10., 37.5)] {
        nah(auflager(&m, x, 0), soll, 0.01);
    }
    nah(bei(&m, "traeger/1", 5., 0).m[0], -62.5, 0.01);
    let v = &werte(&m).verlaeufe["traeger/1"];
    let feld = v.stationen.iter().map(|s| s.werte[0].m[0]).fold(0., f64::max);
    nah(feld, 35.16, 0.01);
    let felder = nachweis::felder(&m, "traeger/1", v, &m.auflagerstellen["traeger/1"]);
    assert_eq!(felder.len(), 2);
    nah(felder[0].rand[1][0], -62.5, 0.01);
    nah(felder[1].rand[0][0], -62.5, 0.01);
    assert!(nachweis::stimmt(&felder, v, &[0., 5., 10.]));
    assert!(werte(&m).nachweise[0].wert.auslastung.is_some());
    // Ohne Endmomente entsteht ein anderer Verlauf. Der Vergleich merkt das.
    let mut falsch = felder.clone();
    falsch[0].rand = Default::default();
    assert!(!nachweis::stimmt(&falsch, v, &[0., 5., 10.]));
}

fn portal() -> Haus {
    Haus::neu().stuetze(0., 0., 4.).stuetze(6., 0., 4.).traeger([0., 0.], [6., 0.], 4.)
}

#[test]
fn kinematische_kette_wird_benannt() {
    let m = portal().modell();
    let Zustand::Beweglich(b) = &m.zustand else { panic!("{:?}", m.zustand) };
    assert_eq!(b.bauteile, ["stuetze/1", "stuetze/2", "traeger/1"]);
    assert!(b.richtung[0] && !b.richtung[2]);
    assert!(b.text.contains("STUETZE/1, STUETZE/2 und TRAEGER/1 können waagrecht"), "{}", b.text);
    assert!(b.rat.contains("einspannen"), "{}", b.rat);
    assert!(m.werte().is_none());
    // Die Decke hält die Köpfe.
    let gehalten = portal().decke().modell();
    nah(werte(&gehalten).reaktion[0][2], 22.5 + 2. * 9., 1e-6);
    // Oder die Füße sind eingespannt.
    let fuss = portal().steif("stuetze/1", [true, false]).steif("stuetze/2", [true, false]).modell();
    werte(&fuss);
    // Hält die Decke nur in einer Richtung, bleibt die andere beweglich.
    let mut halb = portal().decke();
    halb.a.frei.insert(0, [false, true]);
    let m = halb.modell();
    let Zustand::Beweglich(b) = &m.zustand else { panic!("{:?}", m.zustand) };
    assert_eq!(b.richtung, [false, true, false]);
    assert!(b.text.contains("in Y-Richtung"), "{}", b.text);
}

#[test]
fn traeger_mit_einem_auflager_kippt() {
    let m = Haus::neu().wand(0.).traeger([0., 0.], [6., 0.], 3.).modell();
    let Zustand::Beweglich(b) = &m.zustand else { panic!("{:?}", m.zustand) };
    assert!(b.richtung[2] && b.text.contains("TRAEGER/1 ist nicht ausreichend gelagert"), "{}", b.text);
    // Biegesteif angeschlossen ist es ein Kragarm: 3,75 · 6² / 2.
    let m = Haus::neu().wand(0.).traeger([0., 0.], [6., 0.], 3.).steif("traeger/1", [true, false]).modell();
    nah(bei(&m, "traeger/1", 0., 0).m[0], -67.5, 1e-6);
    assert!(werte(&m).nachweise[0].wert.offen.is_some());
}

fn rahmen() -> Haus {
    let mut h = portal();
    for token in ["stuetze/1", "stuetze/2"] {
        h = h.steif(token, [true, false]);
    }
    h.steif("traeger/1", [true; 2])
}

#[test]
fn rahmen_verschiebt_sich() {
    let h = rahmen();
    let last = Einwirkung {
        stab: "traeger/1#1".into(),
        veraenderlich: false,
        wert: [20., 0., 0.],
        punkt: Some([0., 0., 4.]),
        quelle: "Handrechnung".into(),
    };
    let m = h.mit(vec![last]);
    for s in ["stuetze/1", "stuetze/2"] {
        prozent(bei(&m, s, 0., 0).m[0].abs(), 21.02);
        prozent(bei(&m, s, 4., 0).m[0].abs(), 18.98);
        prozent(bei(&m, s, 0., 0).n.abs(), 6.33);
        prozent(bei(&m, s, 0., 0).v[0].abs(), 10.);
        prozent(bei(&m, s, 4., 0).w, 2.941);
    }
    let w = werte(&m);
    nah(w.last[0][0], 20., 1e-9);
    nah(w.reaktion[0][0], -20., 1e-6);
    nah(w.reaktion[0][2], 0., 1e-6);
    // Momentensumme um den linken Fuß: 20 · 4.
    let fuss: f64 = w.reaktionen.iter().map(|r| r[0][4]).sum();
    let paar = w.reaktionen.iter().zip(&m.lager).map(|(r, l)| -r[0][2] * l.ort[0]).sum::<f64>();
    nah((fuss + paar).abs(), 80., 1e-5);
    // Ein verschiebliches Geschoss bekommt keinen Knicknachweis.
    assert!(w.nachweise.iter().filter(|n| n.wert.stuetze).all(|n| n.wert.auslastung.is_none() && n.wert.offen.is_some()));
}

#[test]
fn rahmen_unter_gleichlast() {
    let h = rahmen();
    let m = h.mit(strecke(&h.modell(), [40., 0.]));
    prozent(bei(&m, "traeger/1", 0., 0).m[0], -47.19);
    prozent(bei(&m, "traeger/1", 3., 0).m[0], 132.8);
    for s in ["stuetze/1", "stuetze/2"] {
        prozent(bei(&m, s, 0., 0).m[0].abs(), 23.59);
        prozent(bei(&m, s, 0., 0).v[0].abs(), 17.69);
        nah(bei(&m, s, 0., 0).n, -120., 1e-6);
    }
    let w = werte(&m);
    nah(w.reaktion[0][2], 240., 1e-6);
    nah(w.reaktion[0][0], 0., 1e-6);
}

#[test]
fn modell_aus_stuetzen_und_traeger() {
    let m = portal().decke().modell();
    let art = |a: Lagerart| m.lager.iter().filter(|l| l.art == a).count();
    assert_eq!((m.staebe.len(), art(Lagerart::Fuss), art(Lagerart::Decke), m.lager.len()), (3, 2, 2, 4));
    let kopf = m.lager.iter().find(|l| l.art == Lagerart::Decke).unwrap();
    assert_eq!(kopf.fix, [true, true, false, false, false, false]);
    let eigen: Vec<&Einwirkung> = m.lasten.iter().filter(|l| l.stab == "traeger/1#1").collect();
    assert_eq!((eigen.len(), eigen[0].quelle.as_str()), (1, "Eigengewicht"));
    nah(eigen[0].wert[2], -3.75, 1e-9);
    assert!(m.pruefwert.starts_with("sha256:"));

    // Träger 30 cm neben den Stützen.
    let daneben = Haus::neu()
        .stuetze(0., 0., 4.)
        .stuetze(6., 0., 4.)
        .traeger([0., 0.3], [6., 0.3], 4.)
        .decke()
        .modell();
    assert_eq!(daneben.staebe.last().unwrap().von, [0., 0., 4.]);
    assert!(daneben.annahmen.iter().any(|a| a.contains("30 cm")), "{:?}", daneben.annahmen);

    // Stütze in Feldmitte: der Träger läuft durch.
    let drei = portal().stuetze(3., 0., 4.).decke().modell();
    assert_eq!(drei.staebe.len(), 5);
    assert_eq!(drei.auflagerstellen["traeger/1"], [0., 3., 6.]);
    let gelenke: Vec<[bool; 2]> = drei.staebe.iter().filter(|s| !s.stuetze).map(|s| s.gelenke).collect();
    assert_eq!(gelenke, [[true, false], [false, true]]);
    // Die Mittelstütze staucht sich stärker als die äußeren und gibt etwas Last
    // ab: starr 14,0625 kN, mit Stauchung 13,772 kN, dazu 9 kN Eigengewicht.
    let (starr, last) = (1.25 * 3.75 * 3., 3.75 * 6.);
    let weich = (48. * 96_875. / 216.) / (31e6 * 0.09 / 4.);
    nah(auflager(&drei, 3., 0), (starr + weich * last / 2.) / (1. + 1.5 * weich) + 9., 0.001);
    assert!(werte(&drei).nachweise.iter().all(|n| n.wert.auslastung.is_some()));
}

#[test]
fn traeger_auf_traeger_und_ueberstand() {
    // Der Nebenträger liegt in Feldmitte auf und bringt die Hälfte seiner Last.
    let mut h = Haus::neu().wand(0.).wand(6.).traeger([-1.5, 0.], [6., 0.], 3.).traeger([3., 0.], [3., 4.], 3.).stuetze(3., 4., 3.);
    h = h.decke();
    let m = h.modell();
    let v = &werte(&m).verlaeufe["traeger/1"];
    let lager = &m.auflagerstellen["traeger/1"];
    assert_eq!(lager.as_slice(), [1.5, 7.5]);
    let f = nachweis::felder(&m, "traeger/1", v, lager);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].einzeln.len(), 1);
    nah(f[0].einzeln[0].0, 4.5, 1e-6);
    nah(f[0].einzeln[0].1[0], 7.5, 1e-3);
    assert!(nachweis::stimmt(&f, v, lager));
    // Kragmoment 3,75 · 1,5² / 2.
    nah(bei(&m, "traeger/1", 1.5, 0).m[0], -4.219, 0.001);
}

#[test]
fn zusatzlast_mit_quelle_und_pruefwert() {
    let mut h = portal().decke();
    let ohne = h.modell();
    h.a.lasten.push(Zusatzlast {
        name: "Klimagerät".into(),
        bauteil: "traeger/1".into(),
        stelle: 3.,
        kraft: [0., 0., 40.],
        veraenderlich: true,
        quelle: "Datenblatt".into(),
    });
    let mit = h.modell();
    assert_ne!(ohne.pruefwert, mit.pruefwert);
    assert_eq!(mit.pruefwert, h.modell().pruefwert);
    assert!(mit.lasten.iter().any(|l| l.quelle == "Klimagerät, Datenblatt" && l.veraenderlich));
    let schnitt = |m: &Modell, f| bei(m, "traeger/1", 3., f);
    nah(schnitt(&mit, 1).m[0], 60., 1e-6);
    nah(schnitt(&mit, GEBRAUCH).m[0] - 3.75 * 36. / 8., 60., 1e-6);
    nah(schnitt(&mit, 1).w, 1.858, 0.001);
    nah(werte(&mit).reaktion[1][2], 40., 1e-6);
}

#[test]
fn stuetze_mit_ecke_traegt_biegung() {
    let mut h = rahmen().decke();
    h.a.lasten.push(Zusatzlast {
        name: "Maschine".into(),
        bauteil: "traeger/1".into(),
        stelle: 3.,
        kraft: [0., 0., 200.],
        veraenderlich: true,
        quelle: String::new(),
    });
    let mit = h.modell();
    h.a.enden.clear();
    let ohne = h.modell();
    let eta = |m: &Modell| {
        let n = werte(m).nachweise.iter().find(|n| n.wert.stuetze).unwrap();
        (n.wert.auslastung.unwrap_or_else(|| panic!("{n:?}")), n.hinweise.len())
    };
    let ((biegung, hinweise), (mittig, keine)) = (eta(&mit), eta(&ohne));
    assert!(biegung > 2. * mittig, "{biegung} und {mittig}");
    assert!(hinweise >= 1 && keine == 0);
}
