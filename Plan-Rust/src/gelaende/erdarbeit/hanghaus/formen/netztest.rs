//! LAND-02 · Abnahme und Grenzfälle am Geländenetz. Die Sollwerte sind von
//! Hand gerechnet, siehe `Test/LAND-02/Gelaendemodell.md`.
use super::{
    abfrage::{profil, stelle},
    dialog::Tool,
    netz::{self, Eingriff},
    *,
};
use crate::agent::fachauftraege::probe;
use crate::einstieg::Action;
use eframe::egui::{
    pos2, vec2, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Shape, Vec2,
};
use serde_json::json;

const CSV: &str = include_str!("../../../../../Test/LAND-02/Boeschung-Hof.csv");
const GRUBE: [[f64; 2]; 4] = [[14., 21.], [26., 21.], [26., 27.], [14., 27.]];

pub(super) fn standort(csv: &str, datum: f64) -> Site {
    Site {
        land: Some(Terrain::parse(csv, "Prüfgelände".into()).unwrap()),
        datum,
        show_land: true,
        ..Default::default()
    }
}
/// Böschung mit Hof, noch ohne Aussparung.
fn hof() -> Site {
    let csv = CSV
        .lines()
        .filter(|l| !l.starts_with('L') && !l.starts_with("P;G"))
        .collect::<Vec<_>>()
        .join("\n");
    standort(&csv, 100.)
}
struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
    text: String,
    w: Option<netz::Wirkung>,
}
impl Fall {
    fn neu(base: Site) -> Self {
        let mut forms = base.forms();
        forms.reference = None;
        let s = Study::prepare(&base, &forms).unwrap();
        Self {
            base,
            forms,
            s,
            text: String::new(),
            w: None,
        }
    }
    fn tu(&mut self, e: Eingriff) -> R<()> {
        let (forms, s, text, w) = self.s.mit(&self.base, &self.forms, &e)?;
        netz_pruefen(&s);
        (self.forms, self.s, self.text, self.w) = (forms, s, text, Some(w));
        Ok(())
    }
    #[track_caller]
    fn fehler(&mut self, e: Eingriff, soll: &str) {
        let m = self.tu(e).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
    }
    fn z(&self, x: f64, y: f64) -> f64 {
        stelle(&self.s.surface, &self.s.tin, Pt::new(x, y))
            .unwrap()
            .hoehe
    }
}
fn loch(ring: &[[f64; 2]]) -> Eingriff {
    Eingriff::AussparungSetzen {
        ring: ring.to_vec(),
    }
}
fn quer(von: &str, bis: &str, quer: f64, zug: bool) -> Eingriff {
    Eingriff::KanteVersetzen {
        von: von.into(),
        bis: bis.into(),
        quer,
        dz: 0.,
        zug,
    }
}
fn zwinge(von: &str, bis: &str, verbinden: bool) -> Eingriff {
    Eingriff::KanteErzwingen {
        von: von.into(),
        bis: bis.into(),
        verbinden,
    }
}
fn punkt(x: f64, y: f64, hoehe: Option<f64>) -> Eingriff {
    Eingriff::PunktSetzen { x, y, hoehe }
}
fn ruecke(code: &str, dx: f64, dy: f64, dz: f64) -> Eingriff {
    Eingriff::PunkteVersetzen {
        punkte: vec![code.into()],
        dx,
        dy,
        dz,
    }
}
#[track_caller]
pub(super) fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}

/// Unabhängig von der Triangulation: Die Dreiecke füllen genau das Gelände.
/// Kein Rasterpunkt in einer Aussparung liegt in einem Dreieck, außerhalb
/// liegt jeder in mindestens einem. Alle Kanten des Netzes sind erhalten.
fn netz_pruefen(s: &Study) {
    let t = &s.surface;
    let flaeche = |v: &[Pt]| {
        let n = v.len();
        (0..n)
            .map(|i| v[i].x * v[(i + 1) % n].y - v[(i + 1) % n].x * v[i].y)
            .sum::<f64>()
            .abs()
            / 2.
    };
    let ist = s
        .tin
        .iter()
        .map(|t3| flaeche(&t3.map(|i| t.points[i].p)))
        .sum::<f64>();
    let soll = flaeche(&t.plot()) - t.hole_rings().iter().map(|r| flaeche(r)).sum::<f64>();
    assert!((ist - soll).abs() < 1e-6, "Fläche {ist} statt {soll}");
    let innen = |p: Pt, ring: &[Pt]| {
        let mut drin = false;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
                drin = !drin;
            }
        }
        drin
    };
    let (o, w, h, _) = bounds(t);
    for i in 0..60 {
        for j in 0..60 {
            // Krumme Schritte, damit kein Rasterpunkt auf einer Kante liegt.
            let p = Pt::new(
                o[0] - w / 2. + w * (i as f64 + 0.4137) / 60.,
                o[1] - h / 2. + h * (j as f64 + 0.3719) / 60.,
            );
            let gelaende = innen(p, &t.plot()) && !t.hole_rings().iter().any(|r| innen(p, r));
            let da = s
                .tin
                .iter()
                .filter(|t3| innen(p, &t3.map(|i| t.points[i].p)))
                .count();
            assert_eq!(da, usize::from(gelaende), "Raster {p:?}");
        }
    }
}

#[test]
fn gelaendenetz_kante_der_boeschung_versetzen() {
    let mut f = Fall::neu(hof());
    f.tu(loch(&GRUBE)).unwrap();
    // 40 × 30 m abzüglich 12 × 6 m.
    nahe(f.s.surface.net_area(), 1128.);
    assert_eq!(f.text, "Aussparung 1 mit 72,00 m² gesetzt");
    // 4 m Höhe auf 8 m Breite: 104 − 3/8 · 4 und 50 %.
    let ort = Pt::new(20., 13.);
    let q = stelle(&f.s.surface, &f.s.tin, ort).unwrap();
    nahe(q.hoehe, 102.5);
    nahe(q.gefaelle[0].prozent, 50.);
    nahe(q.gefaelle[0].richtung.unwrap(), 180.);
    assert_eq!(q.gefaelle[0].text(), "50,00 % · 26,57° · bergab nach S");

    // Oberkante 2 m nach Norden, also nach links in Richtung O2 → O3.
    f.tu(quer("O2", "O3", -2., false)).unwrap();
    let q = stelle(&f.s.surface, &f.s.tin, ort).unwrap();
    nahe(q.hoehe, 102.);
    nahe(q.gefaelle[0].prozent, 40.);
    // Mitte 20 m · 2 m · 4 m / 2, dazu zwei Enden mit je 13 1/3 m³.
    let w = f.w.clone().unwrap();
    nahe(w.abtrag, 80. + 80. / 3.);
    nahe(w.auftrag, 0.);
    nahe(w.tiefer, -0.8);
    nahe(f.s.site.masses().unwrap().cut, 80. + 80. / 3.);
    nahe(f.s.surface.net_area(), 1128.);
    assert_eq!(f.s.site.land, f.base.land, "Der Bestand bleibt unverändert");

    // Kontrollschnitt quer durch Böschung, Hof und Aussparung.
    let linie = [Pt::new(20., 0.), Pt::new(20., 30.)];
    let neu = profil(&f.s.surface, &f.s.tin, &linie).unwrap();
    let land = f.base.land.as_ref().unwrap();
    let alt = profil(land, &land.triangulate().unwrap(), &linie).unwrap();
    nahe(neu.laenge, 30.);
    for (s, a, b) in [
        (4., 104., 104.),
        (10., 104., 103.2),
        (13., 102.5, 102.),
        (18., 100., 100.),
    ] {
        nahe(alt.hoehe(s).unwrap(), a);
        nahe(neu.hoehe(s).unwrap(), b);
    }
    let l = neu.luecken();
    assert_eq!(l.len(), 1);
    nahe(l[0][0], 21.);
    nahe(l[0][1], 27.);
    assert!(neu.hoehe(24.).is_none() && alt.luecken().is_empty());
    nahe(neu.steilste(), 40.);
    nahe(alt.steilste(), 50.);

    // Der ganze Kantenzug nimmt die Enden mit, sie liegen aber am Rand fest.
    let mut g = Fall::neu(hof());
    g.tu(quer("O2", "O3", -2., true)).unwrap();
    assert!(g.text.contains("fest bleiben") && g.text.contains("O1") && g.text.contains("O4"));
    nahe(g.w.clone().unwrap().abtrag, 80. + 80. / 3.);
    // Nur die Höhe: 0,50 m tiefer an O2 und O3.
    let e = Eingriff::KanteVersetzen {
        von: "O2".into(),
        bis: "O3".into(),
        quer: 0.,
        dz: -0.5,
        zug: false,
    };
    g.tu(e).unwrap();
    nahe(g.z(20., 8.), 103.5);
}

#[test]
fn gelaendenetz_uebernahme_datei_und_ruecknahme() {
    let mut f = Fall::neu(standort(CSV, 100.));
    nahe(f.s.surface.net_area(), 1128.);
    f.tu(quer("O2", "O3", -2., false)).unwrap();
    f.fehler(
        Eingriff::AussparungEntfernen { nummer: 1 },
        "Ausgangsgelände",
    );
    let mut p = Plan::new(&Default::default());
    p.book.site = f.base.clone();
    let vorher = p.book.site.clone();
    let trial = panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: f.s.site.clone(),
    };
    trial.apply(&mut p).unwrap();
    let path =
        std::env::temp_dir().join(format!("kionov-gelaendenetz-{}.kplan", std::process::id()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.site, f.s.site);
    // Das geöffnete Projekt lässt sich weiter bearbeiten.
    let mut weiter = Fall::neu(geladen.site);
    weiter.tu(quer("O2", "O3", 2., false)).unwrap();
    assert!(
        weiter.forms.moves.is_empty(),
        "Zurück an der gemessenen Lage"
    );
    nahe(weiter.z(20., 13.), 102.5);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, vorher);
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.site, f.s.site);
}

#[test]
fn gelaendenetz_alte_dateien_bleiben_gleich() {
    // Ohne die neuen Funktionen steht auch nichts Neues in der Datei.
    let text = serde_json::to_string(&Forms::stages()).unwrap();
    for feld in ["moves", "holes", "joined", "zone"] {
        assert!(!text.contains(feld), "{feld}");
    }
    let t = hof().land.unwrap();
    assert!(!serde_json::to_string(&t).unwrap().contains("holes"));
    assert!(!t.csv().contains("\nL"));
    // Mit Aussparung überlebt sie den Austausch.
    let t = standort(CSV, 100.).land.unwrap();
    let neu = Terrain::parse(&t.csv(), t.source.clone()).unwrap();
    assert_eq!(neu, t);
}

#[test]
fn gelaendenetz_doppelte_punkte() {
    let doppelt = CSV.replace("B;O1;O2", "P;X;10;10;104\nB;O1;O2");
    let m = Terrain::parse(&doppelt, "x".into()).unwrap_err();
    assert!(m.contains("derselben Stelle") && m.contains("O2"), "{m}");
    let kennung = CSV.replace("B;O1;O2", "P;O2;12;12;103\nB;O1;O2");
    assert!(Terrain::parse(&kennung, "x".into())
        .unwrap_err()
        .contains("Doppelte Punktkennung"));
    let mut f = Fall::neu(hof());
    f.fehler(punkt(10., 10., None), "bereits Punkt O2");
    f.fehler(punkt(10.004, 10., None), "bereits Punkt O2");
    f.fehler(ruecke("U2", 0., -8., 0.), "derselben Stelle");
    f.fehler(ruecke("U9", 0., 1., 0.), "U9");
    f.fehler(ruecke("O1", 1., 0., 0.), "Grundstücksgrenze");
    f.fehler(ruecke("O2", f64::NAN, 0., 0.), "Koordinaten");
    // Ein neuer Punkt übernimmt die Höhe der Fläche oder die Angabe.
    f.tu(punkt(20., 13., None)).unwrap();
    nahe(f.z(20., 13.), 102.5);
    f.tu(punkt(20., 24., Some(101.))).unwrap();
    nahe(f.z(20., 24.), 101.);
    let zurueck = f.forms.clone();
    f.tu(punkt(22., 24., None)).unwrap();
    f.tu(Eingriff::PunktLoeschen {
        punkt: "NEU3".into(),
    })
    .unwrap();
    assert_eq!(f.forms, zurueck);
    f.fehler(
        Eingriff::PunktLoeschen { punkt: "O2".into() },
        "Ausgangsgelände",
    );
}

#[test]
fn gelaendenetz_kreuzende_bruchkanten() {
    let kreuz = CSV.replace("L;G1", "B;A;G3\nL;G1");
    assert!(Terrain::parse(&kreuz, "x".into()).is_err());
    let mut f = Fall::neu(hof());
    f.tu(punkt(20., 5., None)).unwrap();
    f.tu(punkt(20., 25., None)).unwrap();
    let vorher = f.forms.clone();
    // Die Kante läge am Schnitt mit O2–O3 auf 103, die Oberkante auf 104 m.
    f.fehler(
        zwinge("NEU1", "NEU2", false),
        "Dort liegt sie auf 104,00 m, die neue Kante auf 103,00 m",
    );
    f.tu(zwinge("NEU1", "NEU2", true)).unwrap();
    assert!(
        f.text.ends_with("2 Kreuzungen mit gemeinsamem Punkt"),
        "{}",
        f.text
    );
    let ort = |f: &Fall, c: &str| {
        let n = f.s.surface.points.iter().find(|n| n.code == c).unwrap();
        (n.p, n.z)
    };
    // Vorhandene Kanten geben die Höhe vor.
    assert_eq!(ort(&f, "K1"), (Pt::new(20., 10.), 104.));
    assert_eq!(ort(&f, "K2"), (Pt::new(20., 18.), 100.));
    f.fehler(ruecke("K1", 0., 1., 0.), "Schnittpunkt");
    f.fehler(zwinge("NEU2", "NEU1", true), "gibt es bereits");
    // Der Schnittpunkt wandert mit der Oberkante.
    f.tu(quer("O2", "O3", -1., false)).unwrap();
    let (p, z) = ort(&f, "K1");
    nahe(p.y, 9.);
    nahe(z, 104.);
    f.tu(quer("O2", "O3", 1., false)).unwrap();
    f.tu(Eingriff::KanteLoesen {
        von: "NEU2".into(),
        bis: "NEU1".into(),
    })
    .unwrap();
    assert_eq!(f.forms, vorher);
    f.fehler(
        Eingriff::KanteLoesen {
            von: "O2".into(),
            bis: "O3".into(),
        },
        "Ausgangsgelände",
    );
    // Eine Kante über die andere hinweg zu ziehen, ergibt kein Netz.
    assert!(f.tu(quer("O2", "O3", 9., false)).is_err());
}

#[test]
fn gelaendenetz_aussparung_grenzfaelle() {
    // Am Rand, außerhalb, am Randpunkt, überschlagen und zu klein.
    for (l, soll) in [
        ("L;U1;G1;G4", "Rand"),
        ("L;G1;G3;G2;G4", "Aussparung 1"),
        ("L;G1;G2;G3;G4\nL;G1;G2;U3", "Aussparung 2"),
    ] {
        let m = Terrain::parse(&CSV.replace("L;G1;G2;G3;G4", l), "x".into()).unwrap_err();
        assert!(m.contains(soll), "{l}: {m}");
    }
    let mut f = Fall::neu(hof());
    f.fehler(
        loch(&[[0., 20.], [5., 20.], [5., 25.], [0., 25.]]),
        "nicht innerhalb des Grundstücks",
    );
    f.fehler(
        loch(&[[35., 20.], [45., 20.], [45., 25.]]),
        "nicht innerhalb des Grundstücks",
    );
    f.fehler(
        loch(&[[0., 18.], [5., 20.], [5., 25.]]),
        "innerhalb des Grundstücks",
    );
    f.fehler(loch(&[[5., 20.], [8., 20.]]), "3 bis 64");
    f.fehler(
        loch(&[[5., 20.], [8., 20.], [8.001, 20.]]),
        "denselben Punkt",
    );
    assert!(f
        .tu(loch(&[[5., 20.], [9., 24.], [9., 20.], [5., 24.]]))
        .is_err());
    let leer = f.forms.clone();
    // Einspringende Ecke: 12 · 8 − 6 · 4 = 72 m².
    f.tu(loch(&[
        [14., 20.],
        [26., 20.],
        [26., 24.],
        [20., 24.],
        [20., 28.],
        [14., 28.],
    ]))
    .unwrap();
    nahe(f.s.surface.net_area(), 1128.);
    nahe(f.z(23., 26.), 100.);
    f.fehler(loch(&[[18., 26.], [30., 26.], [30., 29.]]), "Aussparung");
    f.fehler(punkt(16., 22., None), "Aussparung");
    // Ein Punkt darf in die Aussparung wandern. Seine Kanten enden am Rand.
    let davor = f.forms.clone();
    f.tu(ruecke("U3", -8., 4., 0.)).unwrap();
    nahe(f.s.surface.net_area(), 1128.);
    assert!(f.s.surface.points.iter().any(|n| n.code == "K1"));
    f.tu(ruecke("U3", 8., -4., 0.)).unwrap();
    assert_eq!(f.forms, davor);
    // Eine zweite ist möglich, ihr Entfernen räumt ihre Punkte auf.
    let eine = f.forms.clone();
    f.tu(loch(&[[32., 22.], [36., 22.], [36., 25.]])).unwrap();
    nahe(f.s.surface.net_area(), 1122.);
    f.tu(Eingriff::AussparungEntfernen { nummer: 2 }).unwrap();
    assert_eq!(f.forms, eine);
    f.tu(Eingriff::AussparungEntfernen { nummer: 1 }).unwrap();
    assert_eq!(f.forms, leer);
    // Quer über die Unterkante: die Kante endet beidseits am Loch.
    f.tu(loch(&[[15., 14.], [25., 14.], [25., 22.], [15., 22.]]))
        .unwrap();
    nahe(f.s.surface.net_area(), 1120.);
    let k =
        f.s.surface
            .points
            .iter()
            .filter(|n| n.code.starts_with('K'))
            .collect::<Vec<_>>();
    assert_eq!(k.len(), 2);
    for n in k {
        nahe(n.p.y, 18.);
        nahe(n.z, 100.);
    }
    nahe(f.z(12., 16.), 101.);
    // Mauer und Baugrube brauchen Gelände.
    let mut mit = f.forms.clone();
    mit.wall = vec![Wall {
        a: Pt::new(12., 20.),
        b: Pt::new(28., 20.),
        ..Default::default()
    }];
    let m = Study::prepare(&f.base, &mit).err().unwrap();
    assert!(m.contains("Aussparung"), "{m}");
    let mut mit = f.forms.clone();
    mit.pit = vec![Pit {
        center: Pt::new(26., 24.),
        width: 4.,
        length: 4.,
        depth: 1.,
        run: 0.5,
        reference: Some(100.),
        ..Pit::default()
    }];
    let m = Study::prepare(&f.base, &mit).err().unwrap();
    assert!(m.contains("Aussparung"), "{m}");
}

#[test]
fn gelaendenetz_bearbeitungsgrenze_schuetzt_aussen() {
    let mut f = Fall::neu(hof());
    f.tu(loch(&GRUBE)).unwrap();
    let ohne = f.forms.clone();
    let ring = vec![[5., 5.], [35., 5.], [35., 28.], [5., 28.]];
    f.tu(Eingriff::GrenzeSetzen { ring }).unwrap();
    assert_eq!(f.text, "Bearbeitungsgrenze um 690,00 m² gesetzt");
    nahe(
        f.w.clone().unwrap().abtrag + f.w.clone().unwrap().auftrag,
        0.,
    );
    let punkte = |f: &Fall| {
        let mut v = vec![];
        for i in 0..80 {
            for j in 0..60 {
                let p = Pt::new(0.25 + 0.5 * i as f64, 0.25 + 0.5 * j as f64);
                if p.x < 5. || p.x > 35. || p.y < 5. || p.y > 28. {
                    v.push(f.z(p.x, p.y));
                }
            }
        }
        v
    };
    let aussen = punkte(&f);
    // Enden jetzt je 5 m breit. Wo die Diagonale O1–U2 die Grenze kreuzt,
    // hält ein Punkt bei (5|14|102) das Netz außerhalb fest. Damit gehen je
    // Ende 10 m³ ab, zwischen 6 2/3 und 13 1/3 m³ der beiden Teilungen.
    f.tu(quer("O2", "O3", -2., false)).unwrap();
    nahe(f.w.clone().unwrap().abtrag, 80. + 2. * 10.);
    for (a, b) in aussen.iter().zip(punkte(&f)) {
        nahe(*a, b);
    }
    f.fehler(quer("O2", "O3", -4., false), "Bearbeitungsgrenze verlassen");
    f.fehler(punkt(2., 2., None), "Bearbeitungsgrenze");
    f.fehler(
        loch(&[[34., 22.], [37., 22.], [37., 25.]]),
        "Bearbeitungsgrenze",
    );
    let bg =
        f.s.surface
            .points
            .iter()
            .find(|n| n.code.starts_with("BG"))
            .unwrap()
            .code
            .clone();
    f.fehler(ruecke(&bg, 1., 1., 0.), "Bearbeitungsgrenze");
    f.tu(quer("O2", "O3", 2., false)).unwrap();
    f.tu(Eingriff::GrenzeAufheben {}).unwrap();
    assert_eq!(f.forms, ohne);
    f.fehler(Eingriff::GrenzeAufheben {}, "keine Bearbeitungsgrenze");
    // Durch die Aussparung lässt sich keine Grenze legen.
    let ring = vec![[5., 5.], [35., 5.], [35., 24.], [5., 24.]];
    f.fehler(Eingriff::GrenzeSetzen { ring }, "schneidet Aussparung 1");
}

#[test]
fn gelaendenetz_grenze_am_hanghaus() {
    let (_, b) = project().unwrap();
    let mut f = Fall::neu(b.site);
    let kanten = f.s.surface.breaks.len();
    let ring = vec![[1., 1.], [9., 1.], [9., 9.], [1., 9.]];
    f.tu(Eingriff::GrenzeSetzen { ring }).unwrap();
    assert!(
        f.s.surface.breaks.len() >= kanten,
        "Die Rasterlinien gelten weiter"
    );
    let k = (0..f.s.ansprechbar)
        .find(|&k| f.forms.gesperrt(&f.s, k).is_none())
        .unwrap();
    let code = f.s.surface.points[k].code.clone();
    f.tu(ruecke(&code, 0.2, 0.1, 0.3)).unwrap();
    assert!(f.w.clone().unwrap().auftrag > 0.);
    assert_eq!(f.s.site.hill_cm(), Some(0));
    f.s.site.validate().unwrap();
}

#[test]
fn gelaendenetz_hoehenlinien() {
    // Ebene z = 100 + 0,1 · x. Bei X 13 also 101,30 m, Neigung 10 %.
    let csv = "P;A;0;0;100\nP;B;20;0;102\nP;C;20;20;102\nP;D;0;20;100\nH;100,5;5;2;5;10;5;18\nH;101,5;15;3;15;17\nG;A;B;C;D";
    let mut f = Fall::neu(standort(csv, 100.));
    assert_eq!(f.s.surface.points.len(), 9);
    assert_eq!(f.s.surface.breaks.len(), 3);
    nahe(f.z(13., 7.), 101.3);
    let q = stelle(&f.s.surface, &f.s.tin, Pt::new(13., 7.)).unwrap();
    nahe(q.gefaelle[0].prozent, 10.);
    assert!(q.gefaelle[0].text().ends_with("bergab nach W"));
    let falsch = csv.replace("H;101,5;15;3", "H;101,5;5;2");
    assert!(Terrain::parse(&falsch, "x".into())
        .unwrap_err()
        .contains("trifft Punkt"));
    // Quer über eine Höhenlinie anderer Höhe geht nicht, auf ihr schon.
    let h = |hoehe, linie: &[[f64; 2]], geschlossen| Eingriff::Hoehenlinie {
        hoehe,
        linie: linie.to_vec(),
        geschlossen,
    };
    f.fehler(h(101., &[[3., 5.], [10., 5.]], false), "Kreuzt");
    f.fehler(h(101., &[[5., 2.], [10., 5.]], false), "trifft Punkt H1.1");
    f.tu(h(101., &[[10., 2.], [10., 18.]], false)).unwrap();
    nahe(
        f.w.clone().unwrap().auftrag + f.w.clone().unwrap().abtrag,
        0.,
    );
    // Eine Kuppe ohne Höhenpunkt bleibt oben flach und wird gemeldet.
    f.tu(h(103., &[[7., 7.], [9., 7.], [9., 9.], [7., 9.]], true))
        .unwrap();
    assert_eq!(f.s.waagrechte(), 2);
    nahe(f.z(8., 8.1), 103.);
    f.tu(punkt(8., 8., Some(103.4))).unwrap();
    assert_eq!(f.s.waagrechte(), 0);
    nahe(f.z(8., 8.5), 103.2);
}

#[test]
fn gelaendenetz_agent_und_hand_mit_gleicher_wirkung() {
    let plan = || {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.entry.open = false;
        p.konto.ohne_ki();
        p.book.site = standort(CSV, 100.);
        p
    };
    let auftrag = json!({"vorgang": "kante_versetzen", "von": "O2", "bis": "O3", "quer": -2.0});
    let mut p = plan();
    let vorher = p.book.site.clone();
    let fall = probe::Fall {
        fach: &fachauftrag::FACHAUFTRAG,
        gut: auftrag.clone(),
        unbekannt: json!({"vorgang": "kante_versetzen", "von": "O2", "bis": "X99", "quer": -2.0}),
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut p, &fall);
    assert!(
        v.aenderungen
            .iter()
            .any(|z| z.nachher.as_deref() == Some("106,67 m³")),
        "{v:?}"
    );
    // Der Agent nennt, wovon die Menge noch abhängt, und kann es festlegen.
    let mut p = plan();
    let v = (fachauftrag::FACHAUFTRAG.vorschau)(&p, &auftrag.to_string()).unwrap();
    assert!(
        v.unsicher.iter().any(|m| m.contains("2 freien Diagonalen")),
        "{v:?}"
    );
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let drehen = json!({"vorgang": "diagonale_drehen", "von": "O1", "bis": "U2"});
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &drehen.to_string()).unwrap();
    nahe(p.book.site.masses().unwrap().cut, 80. + 80. / 3. + 40. / 3.);
    assert!(p.apply_step(false).unwrap());
    nahe(p.book.site.masses().unwrap().cut, 80. + 80. / 3.);

    let mut p = plan();
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let agent = p.book.site.clone();
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, vorher);
    let mut hand = Fall::neu(vorher);
    hand.tu(quer("O2", "O3", -2., false)).unwrap();
    assert_eq!(hand.s.site, agent);

    // Auskünfte ändern nichts und nennen dieselben Werte wie der Editor.
    let frage = |a: serde_json::Value| (fachauftrag::FACHAUFTRAG.vorschau)(&p, &a.to_string());
    let v = frage(json!({"vorgang": "hoehe_abfragen", "x": 20.0, "y": 13.0})).unwrap();
    assert!(
        v.auskunft && v.aenderungen[0].nachher.as_deref() == Some("102,50 m"),
        "{v:?}"
    );
    let v =
        frage(json!({"vorgang": "profil_abfragen", "linie": [[20.0, 0.0], [20.0, 30.0]]})).unwrap();
    assert!(v.unsicher[0].contains("21,00 bis 27,00"), "{v:?}");
    assert!(frage(json!({"vorgang": "hoehe_abfragen", "x": 20.0, "y": 24.0})).is_err());
    let a = json!({"vorgang": "hoehe_abfragen", "x": 20.0, "y": 13.0}).to_string();
    assert!((fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &a).is_err());
    // Eine offene Vorschau im Editor hat Vorrang.
    p.open_terrain_tools();
    assert!(
        (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string())
            .unwrap_err()
            .contains("schließen")
    );
}

/// Fenster mit Maus und Tastatur, gezeichnet über die echte Oberfläche.
pub(super) struct Tisch {
    pub(super) p: Box<Plan>,
    c: Context,
    size: Vec2,
    time: f64,
}
impl Tisch {
    pub(super) fn neu(site: Site, size: Vec2) -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        p.book.site = site;
        p.run_entry_action(Action::TerrainTools);
        let mut t = Self {
            p,
            c,
            size,
            time: 0.,
        };
        t.bild(vec![]);
        t
    }
    fn bild(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 1. / 30.;
        let modifiers = events
            .iter()
            .find_map(|e| match e {
                Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(input, |c| self.p.ui(c))
    }
    fn maus(&mut self, pos: Pos2, pressed: bool) {
        self.bild(vec![Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        }]);
    }
    pub(super) fn klick(&mut self, pos: Pos2) {
        self.bild(vec![Event::PointerMoved(pos)]);
        self.maus(pos, true);
        self.maus(pos, false);
        self.bild(vec![]);
    }
    fn zieh(&mut self, a: Pos2, b: Pos2) {
        self.bild(vec![Event::PointerMoved(a)]);
        self.maus(a, true);
        self.bild(vec![Event::PointerMoved(a + (b - a) * 0.5)]);
        self.bild(vec![Event::PointerMoved(b)]);
        self.maus(b, false);
        self.bild(vec![]);
    }
    fn taste(&mut self, key: Key) {
        let modifiers = Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        for pressed in [true, false] {
            self.bild(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }
    /// Klickt eine sichtbare Beschriftung an.
    pub(super) fn waehle(&mut self, text: &str) {
        for _ in 0..3 {
            self.bild(vec![]);
        }
        let ganz = Rect::from_min_size(Pos2::ZERO, self.size);
        let out = self.bild(vec![]);
        let at = out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text
                && s.clip_rect.expand(1.).contains_rect(r)
                && ganz.contains_rect(r))
            .then_some(r.center())
        });
        let at = at.unwrap_or_else(|| panic!("Nicht sichtbar bei {:?} · {text}", self.size));
        self.klick(at);
    }
    pub(super) fn e(&mut self) -> &mut Editor {
        self.p.land_tools.as_mut().unwrap()
    }
    pub(super) fn ort(&mut self, x: f64, y: f64) -> Pos2 {
        self.bild(vec![]);
        let e = self.e();
        let z = e
            .current
            .surface
            .height(&e.current.tin, Pt::new(x, y))
            .unwrap_or(100.);
        e.ort_im_bild([x, y, z])
    }
}

#[test]
fn gelaendenetz_bedienung_am_einstieg() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut t = Tisch::neu(standort(CSV, 100.), size);
        let vorher = t.p.book.site.clone();
        t.waehle("Lageplan");
        t.waehle("Bruchkante");
        let mitte = t.ort(20., 10.);
        t.klick(mitte);
        assert_eq!(t.e().netz.kante, Some(["O2".into(), "O3".into()]));
        t.e().netz.quer = -2.;
        t.waehle("Kante versetzen");
        assert_eq!(t.e().params.moves.len(), 2, "{}", t.e().error);
        let neu = t.e().params.clone();
        t.waehle("Rückgängig");
        assert!(t.e().params.moves.is_empty());
        t.waehle("Wiederholen");
        assert_eq!(t.e().params, neu);
        t.taste(Key::Z);
        assert!(!t.e().pending());
        t.taste(Key::Y);
        assert_eq!(t.e().params, neu);
        // Zwei Klicks ergeben ein Profil über Böschung und Aussparung.
        t.waehle("Abfrage");
        for (x, y) in [(20., 2.), (20., 29.)] {
            let at = t.ort(x, y);
            t.klick(at);
        }
        assert_eq!(t.e().netz.messung.len(), 2);
        assert!(t.e().zeigt_profil());
        t.waehle("Höhenlinien");
        assert!(!t.e().netz.isolinien.is_empty());
        t.waehle("Änderungen prüfen");
        t.waehle("Gelände übernehmen");
        assert!(t.p.land_tools.is_none(), "{size:?}");
        let danach = t.p.book.site.clone();
        nahe(danach.masses().unwrap().cut, 80. + 80. / 3.);
        assert!(t.p.apply_step(false).unwrap());
        assert_eq!(t.p.book.site, vorher);
        assert!(t.p.apply_step(true).unwrap());
        assert_eq!(t.p.book.site, danach);
    }
}

#[test]
fn gelaendenetz_zeichnen_und_ziehen_mit_der_maus() {
    let mut t = Tisch::neu(hof(), vec2(1440., 900.));
    t.waehle("Lageplan");
    t.waehle("Aussparung");
    t.waehle("Aussparung zeichnen");
    for [x, y] in GRUBE {
        let at = t.ort(x, y);
        t.klick(at);
    }
    t.waehle("Aussparung setzen");
    assert_eq!(t.e().params.holes.len(), 1, "{}", t.e().error);
    let flaeche = t.e().current.surface.net_area();
    assert!((flaeche - 1128.).abs() < 0.2, "{flaeche}");
    // Punkt O2 im Lageplan um rund 2 m nach Norden.
    t.waehle("Höhenpunkt");
    let (a, b) = (t.ort(10., 10.), t.ort(10., 8.));
    t.zieh(a, b);
    let p = t.e().params.moves[&5];
    assert_eq!(t.e().current.surface.points[5].code, "O2");
    assert!(p.dist(Pt::new(10., 8.)) < 0.06, "{p:?}");
    // Eine Bewegung ist ein Schritt.
    t.taste(Key::Z);
    assert!(t.e().params.moves.is_empty() && t.e().params.holes.len() == 1);
    // Kreuzende Kante: erst abgewiesen, dann mit gemeinsamem Punkt.
    t.waehle("Bruchkante");
    let (a, b) = (t.ort(10., 10.), t.ort(30., 18.));
    t.klick(a);
    t.klick(b);
    assert_eq!(t.e().params.edges.len(), 1);
    let (a, b) = (t.ort(30., 10.), t.ort(10., 18.));
    t.klick(a);
    t.klick(b);
    assert_eq!(t.e().params.edges.len(), 1);
    t.waehle("Mit gemeinsamem Punkt verbinden");
    assert_eq!(t.e().params.edges.len(), 2);
    let k = t.e().current.surface.points.last().unwrap().clone();
    assert_eq!(k.code, "K1");
    nahe(k.p.dist(Pt::new(20., 14.)), 0.);
    nahe(k.z, 102.);
    // Esc beendet erst das Zeichnen, der Stand bleibt.
    t.waehle("Bearbeitungsgrenze");
    t.waehle("Grenze zeichnen");
    t.bild(vec![Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(t.e().drawing.is_none() && t.e().netz.art.is_none());
    assert!(t.e().tool == Tool::Zone && t.e().params.edges.len() == 2);
    // Im 3D zieht derselbe Griff die Höhe.
    t.waehle("3D");
    t.waehle("Höhenpunkt");
    let a = t.ort(30., 18.);
    t.zieh(a, pos2(a.x, a.y - 20.));
    assert!(t.e().params.changes.values().all(|mm| *mm > 0) && t.e().params.changes.len() == 1);
}

#[test]
fn gelaendenetz_freie_diagonalen() {
    let drehe = |von: &str, bis: &str| Eingriff::DiagonaleDrehen {
        von: von.into(),
        bis: bis.into(),
    };
    let mut f = Fall::neu(hof());
    f.tu(quer("O2", "O3", -2., false)).unwrap();
    // Viereck O1 (0|10|104), O2 (10|8|104), U2 (10|18|100), U1 (0|18|100).
    // Tetraeder aus den vier Ecken: |−80| / 6 = 13 1/3 m³. Rechts ebenso.
    let w = f.w.clone().unwrap();
    assert_eq!(w.diagonalen.len(), 2, "{:?}", w.diagonalen);
    for d in &w.diagonalen {
        nahe(d.volumen, -40. / 3.);
    }
    let text = w.offen(&f.s).unwrap();
    assert!(
        text.contains("2 freien Diagonalen") && text.contains("26,67"),
        "{text}"
    );
    // Links gilt O1–U2. Gedreht liegt das Gelände dort tiefer.
    nahe(f.z(5., 14.), 102.);
    let vorher = f.forms.clone();
    f.tu(drehe("O1", "U2")).unwrap();
    assert_eq!(f.text, "Diagonale O1–U2 gedreht, jetzt gilt U1–O2");
    let w = f.w.clone().unwrap();
    nahe(w.abtrag, 40. / 3.);
    nahe(w.auftrag, 0.);
    // Ebene O2, U2, U1: 104 − 0,4 · 6.
    nahe(f.z(5., 14.), 101.6);
    nahe(f.s.site.masses().unwrap().cut, 80. + 40.);
    // Festhalten statt drehen: Die Höhen bleiben, die Diagonale ist fest.
    f.tu(zwinge("O4", "U3", false)).unwrap();
    nahe(f.w.clone().unwrap().abtrag, 0.);
    f.fehler(drehe("O4", "U3"), "keine freie Diagonale");
    f.fehler(drehe("O2", "O3"), "keine freie Diagonale");
    f.fehler(drehe("A", "B"), "keine freie Diagonale");
    f.tu(Eingriff::KanteLoesen {
        von: "O4".into(),
        bis: "U3".into(),
    })
    .unwrap();
    f.tu(Eingriff::KanteLoesen {
        von: "U1".into(),
        bis: "O2".into(),
    })
    .unwrap();
    assert_eq!(f.forms, vorher);
    // Eine ebene Fläche kennt keine Diagonale mit Einfluss.
    let eben = Fall::neu(hof());
    assert!(netz::diagonale::freie(&eben.s.surface, &eben.s.tin)
        .iter()
        .all(|d| d.volumen.abs() < 1e-9));
}

/// Höhen in einem Raster außerhalb des Rings.
fn aussen(f: &Fall, ring: &[[f64; 2]]) -> Vec<f64> {
    let ring = ring.iter().map(|&[x, y]| Pt::new(x, y)).collect::<Vec<_>>();
    let mut v = vec![];
    for i in 0..60 {
        for j in 0..60 {
            let p = Pt::new(0.13 + i as f64 * 0.66, 0.17 + j as f64 * 0.49);
            if !terrain::inside(p, &ring) {
                v.push(f.z(p.x, p.y));
            }
        }
    }
    v
}

#[test]
fn gelaendenetz_grenze_haelt_das_aussennetz() {
    // Verwundenes Gelände: Die Enden sind keine Ebenen mehr.
    let mut f = Fall::neu(hof());
    f.tu(quer("O2", "O3", -2., false)).unwrap();
    f.tu(ruecke("U2", 0., 0., 0.7)).unwrap();
    f.tu(zwinge("O2", "U3", false)).unwrap();
    f.tu(zwinge("O3", "U2", true)).unwrap();
    assert!(f.s.surface.points.iter().any(|n| n.code == "K1"));
    let ohne = f.forms.clone();
    // Die Grenze läuft schräg durch das verwundene linke Ende und lässt
    // den berechneten Punkt K1 außerhalb.
    let ring = [[3., 6.], [17., 5.], [15., 24.], [4., 22.5]];
    let vorher = aussen(&f, &ring);
    f.tu(Eingriff::GrenzeSetzen {
        ring: ring.to_vec(),
    })
    .unwrap();
    for (a, b) in vorher.iter().zip(aussen(&f, &ring)) {
        nahe(*a, b);
    }
    // Hilfskanten sind weder Bruchkanten noch Griffe.
    let sichtbar = f.forms.bruchkanten(&f.s.surface).len();
    assert!(sichtbar < f.s.surface.breaks.len());
    assert!(!f.forms.hilfspunkte().is_empty());
    let mit = f.forms.clone();
    for e in [
        ruecke("O2", 1., 1.5, -0.8),
        ruecke("U2", 0.5, -1., 0.4),
        punkt(9., 12., Some(103.)),
    ] {
        f.tu(e).unwrap();
        for (a, b) in vorher.iter().zip(aussen(&f, &ring)) {
            nahe(*a, b);
        }
    }
    f.s.site.validate().unwrap();
    // Eine neue Grenze übernimmt den Stand, den die alte geschützt hat.
    let neu = [[5., 7.], [16., 7.], [14., 23.], [6., 21.]];
    let jetzt = aussen(&f, &neu);
    f.tu(Eingriff::GrenzeSetzen { ring: neu.to_vec() }).unwrap();
    for (a, b) in jetzt.iter().zip(aussen(&f, &neu)) {
        nahe(*a, b);
    }
    f.s.site.validate().unwrap();
    // Nach dem Aufheben bleibt kein Hilfspunkt zurück, auch keiner der
    // ersten Grenze.
    f.tu(Eingriff::GrenzeAufheben {}).unwrap();
    assert!(f.forms.nodes.iter().all(|n| !n.code.starts_with("BG")));
    f.s.site.validate().unwrap();
    let mut g = Fall::neu(f.base.clone());
    g.s = Study::prepare(&g.base, &mit).unwrap();
    g.forms = mit;
    g.tu(Eingriff::GrenzeAufheben {}).unwrap();
    assert_eq!(g.forms, ohne);
    // Knapp an einem Punkt vorbei gibt es keine saubere Grenze.
    let mut h = Fall::neu(hof());
    let ring = vec![[5., 9.9995], [35., 9.9995], [35., 20.], [5., 20.]];
    h.fehler(Eingriff::GrenzeSetzen { ring }, "1 mm an Punkt");
}

#[test]
fn gelaendenetz_grenze_schuetzt_mauern_und_gruben() {
    let mauer = |x0: f64, x1: f64| Wall {
        a: Pt::new(x0, 22.),
        b: Pt::new(x1, 22.),
        height: 1.,
        width: 0.3,
        bauphase: None,
    };
    // Sohle 2 × 2 m, 1 m tief, Flanken 1 : 1. Oben also 4 × 4 m.
    let grube = |x: f64| Pit {
        center: Pt::new(x, 26.),
        width: 2.,
        length: 2.,
        depth: 1.,
        run: 1.,
        ..Pit::default()
    };
    let mut f = Fall::neu(hof());
    f.forms.wall = vec![mauer(2., 8.)];
    f.forms.pit = vec![grube(4.)];
    f.s = Study::prepare(&f.base, &f.forms).unwrap();
    let ring = vec![[5., 5.], [35., 5.], [35., 29.], [5., 29.]];
    f.tu(Eingriff::GrenzeSetzen { ring }).unwrap();
    assert!(f.forms.schuetzt_bauten());
    let base = f.base.clone();
    let geht = |forms: &Forms| Study::prepare(&base, forms).map(|_| ());
    let nicht = |forms: &Forms, soll: &str| {
        let m = geht(forms).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
    };
    // Was hinausreicht, bleibt. Der Nachweis zur Grube ist keine Lage.
    let mut n = f.forms.clone();
    n.wall[0].height = 1.2;
    nicht(&n, "Eine Stützmauer reicht");
    n.wall.clear();
    nicht(&n, "Eine Stützmauer reicht");
    let mut n = f.forms.clone();
    n.pit[0].depth = 1.1;
    nicht(&n, "Eine Baugrube reicht");
    // Neues muss ganz hinein, bei der Grube zählen die Flanken.
    let mut n = f.forms.clone();
    n.wall.push(mauer(20., 30.));
    geht(&n).unwrap();
    n.wall[1] = mauer(20., 34.95);
    geht(&n).unwrap();
    n.wall[1] = mauer(20., 35.2);
    nicht(&n, "Stützmauer 2");
    let mut n = f.forms.clone();
    n.pit.push(grube(32.9));
    geht(&n).unwrap();
    n.pit[1] = grube(33.2);
    nicht(&n, "Baugrube 2 reicht mit ihren Flanken");
    // Gespeichert gilt dieselbe Regel.
    let mut site = f.s.site.clone();
    site.validate().unwrap();
    site.work
        .as_mut()
        .unwrap()
        .forms
        .as_mut()
        .unwrap()
        .wall
        .clear();
    assert!(site.validate().is_err());
    f.tu(Eingriff::GrenzeAufheben {}).unwrap();
    f.forms.wall.clear();
    geht(&f.forms).unwrap();
}

#[test]
fn gelaendenetz_grenze_ohne_festes_netz_oeffnet_weiter() {
    // So hat die erste Fassung gespeichert: ohne das Feld „fest“.
    let mut f = Fall::neu(hof());
    let ring = vec![[5., 5.], [35., 5.], [35., 28.], [5., 28.]];
    f.tu(Eingriff::GrenzeSetzen { ring: ring.clone() }).unwrap();
    let mut alt = serde_json::to_value(&f.forms).unwrap();
    let zone = alt["zone"].as_object_mut().unwrap();
    assert!(zone.remove("fest").is_some());
    // Punkte an freien Netzkanten gab es damals nicht.
    let grund = f.s.grund.points.len();
    for k in (grund..grund + f.forms.nodes.len()).rev() {
        let k = k as u64;
        let zone = ["ring", "cuts"];
        if zone.iter().any(|z| zahlen(&alt["zone"][z]).contains(&k)) {
            continue;
        }
        alt["nodes"]
            .as_array_mut()
            .unwrap()
            .remove(k as usize - grund);
        for z in zone {
            nachruecken(&mut alt["zone"][z], k);
        }
    }
    let forms: Forms = serde_json::from_value(alt.clone()).unwrap();
    assert_eq!(serde_json::to_value(&forms).unwrap(), alt);
    let mut g = Fall::neu(hof());
    g.s = Study::prepare(&g.base, &forms).unwrap();
    g.forms = forms;
    assert!(!g.forms.schuetzt_bauten());
    g.tu(quer("O2", "O3", -2., false)).unwrap();
    nahe(g.w.clone().unwrap().abtrag, 80. + 40. / 3.);
    g.s.site.validate().unwrap();
    // Neu gezeichnet schützt sie auch die Bauten.
    g.tu(Eingriff::GrenzeSetzen { ring }).unwrap();
    assert!(g.forms.schuetzt_bauten());
}
fn nachruecken(v: &mut serde_json::Value, k: u64) {
    match v {
        serde_json::Value::Array(a) => a.iter_mut().for_each(|v| nachruecken(v, k)),
        v => {
            if let Some(i) = v.as_u64().filter(|&i| i > k) {
                *v = json!(i - 1);
            }
        }
    }
}
fn zahlen(v: &serde_json::Value) -> Vec<u64> {
    match v {
        serde_json::Value::Array(a) => a.iter().flat_map(zahlen).collect(),
        v => v.as_u64().into_iter().collect(),
    }
}

#[test]
fn gelaendenetz_grosse_aufnahme() {
    // Dieselbe Aufnahme wie im Prüfbild, 58 × 58 Punkte.
    let base = Site {
        land: Some(dialog::netzwerk::gross()),
        datum: 100.,
        ..Default::default()
    };
    let mut f = Fall::neu(base);
    assert_eq!(f.s.surface.points.len(), 3364);
    let ring = vec![[40.3, 40.1], [120.2, 41.7], [118.4, 122.9], [42.6, 119.3]];
    let zeit = std::time::Instant::now();
    f.tu(Eingriff::GrenzeSetzen { ring }).unwrap();
    println!("Grenze setzen {:?}", zeit.elapsed());
    let zeit = std::time::Instant::now();
    f.tu(ruecke("V25.25", 0.4, -0.3, 0.8)).unwrap();
    println!("Punkt versetzen {:?}", zeit.elapsed());
    assert!(f.w.clone().unwrap().auftrag > 1.);
    // Gespeichert und geprüft wie im Projekt.
    f.s.site.validate().unwrap();
}

#[test]
fn gelaendenetz_diagonale_mit_der_maus() {
    for size in [vec2(1440., 900.), vec2(720., 640.)] {
        let mut t = Tisch::neu(hof(), size);
        t.waehle("Lageplan");
        t.waehle("Bruchkante");
        let mitte = t.ort(20., 10.);
        t.klick(mitte);
        t.e().netz.quer = -2.;
        t.waehle("Kante versetzen");
        assert!(
            t.e().netz.meldung.contains("2 freien Diagonalen"),
            "{}",
            t.e().netz.meldung
        );
        // Die Diagonale O1–U2 im linken Ende anklicken und drehen.
        let at = t.ort(5., 14.);
        t.klick(at);
        assert_eq!(t.e().netz.diagonale, Some(["O1".into(), "U2".into()]));
        t.waehle("Diagonale drehen");
        let e = t.e();
        nahe(
            e.current
                .surface
                .height(&e.current.tin, Pt::new(5., 14.))
                .unwrap(),
            101.6,
        );
        // Dasselbe über die Fachoperation des Agenten.
        let mut f = Fall::neu(hof());
        f.tu(quer("O2", "O3", -2., false)).unwrap();
        f.tu(Eingriff::DiagonaleDrehen {
            von: "O1".into(),
            bis: "U2".into(),
        })
        .unwrap();
        assert_eq!(t.e().params, f.forms);
        t.taste(Key::Z);
        let e = t.e();
        nahe(
            e.current
                .surface
                .height(&e.current.tin, Pt::new(5., 14.))
                .unwrap(),
            102.,
        );
    }
}
