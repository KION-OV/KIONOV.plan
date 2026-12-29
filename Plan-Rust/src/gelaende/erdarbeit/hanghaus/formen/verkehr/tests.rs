//! LAND-08 · Abnahme am synthetischen Hang. Die Sollwerte sind von Hand
//! gerechnet, siehe `Test/LAND-08/Handrechnung.md`.
use super::{
    super::{
        hang::{
            vorgang::{Ecke, Vorgang},
            Art,
        },
        netztest::{nahe, standort, Tisch},
    },
    pruefung::{Befund, Umfeld, Urteil},
    schlepp::{nachlauf, Schlepp},
    vorgang::Wegvorgang,
    *,
};
use crate::agent::fachauftraege::probe;
use crate::barrierefrei::{Hindernis, Hindernisart, Hindernisteil};
use eframe::egui::{vec2, Context};
use serde_json::json;

const CSV: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");

struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
}
impl Fall {
    fn neu(base: Site) -> Self {
        let mut forms = base.forms();
        forms.reference = None;
        let s = Study::prepare(&base, &forms).unwrap();
        Self { base, forms, s }
    }
    fn tu(&mut self, v: &[Wegvorgang]) -> R<()> {
        let (f, s, _) = self.s.wege_aendern(&self.base, &self.forms, v)?;
        (self.forms, self.s) = (f, s);
        Ok(())
    }
    fn hang(&mut self, v: &[Vorgang]) {
        let (f, s, _) = self.s.koppeln_alle(&self.base, &self.forms, v).unwrap();
        (self.forms, self.s) = (f, s);
    }
    #[track_caller]
    fn fehler(&mut self, v: Wegvorgang, soll: &str) {
        let vorher = self.forms.clone();
        let m = self.tu(&[v]).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
        assert_eq!(self.forms, vorher);
    }
    fn befund(&self, u: &Umfeld) -> Befund {
        self.s.wege_pruefen(u).remove(0)
    }
    fn z(&self, x: f64, y: f64) -> f64 {
        let s = &self.s;
        s.surface.height(&s.tin, Pt::new(x, y)).unwrap()
    }
}
fn hanggrund() -> Site {
    standort(CSV, 100.64)
}
fn strecke(name: &str, nutzung: Nutzung, knoten: Vec<Knoten>) -> Strecke {
    Strecke {
        name: name.into(),
        nutzung,
        knoten,
        borde: Borde::default(),
        schwelle: Some(Schwelle::Eg { versatz: 0. }),
        oeffnung: None,
        grenzen: Grenzen::default(),
        stufenlos: false,
        gelaende: true,
    }
}
fn zugang() -> Strecke {
    strecke(
        "Zugang",
        Nutzung::Gang,
        vec![Knoten::neu(12., 0., 2.), Knoten::neu(12., 8., 2.)],
    )
}
fn zufahrt() -> Strecke {
    let mut s = strecke(
        "Zufahrt",
        Nutzung::Fahrt,
        vec![
            Knoten::neu(3., 0., 3.),
            Knoten::neu(3., 12., 3.),
            Knoten::neu(8., 12., 3.),
        ],
    );
    s.knoten[1].radius = 4.5;
    s.schwelle = Some(Schwelle::Eg { versatz: -0.2 });
    s
}
fn setze(strecke: Strecke) -> Wegvorgang {
    Wegvorgang::StreckeSetzen { strecke }
}
fn hoehe(nummer: usize, hoehe: f64) -> Wegvorgang {
    Wegvorgang::KnotenAendern {
        strecke: "Zufahrt".into(),
        nummer,
        ort: None,
        breite: None,
        radius: None,
        hoehe: Some(hoehe),
        gleichmaessig: false,
        quer: None,
    }
}
fn hat(b: &Befund, urteil: Urteil, text: &str) -> bool {
    b.punkte
        .iter()
        .any(|p| p.urteil == urteil && p.text.contains(text))
}
/// Straße und Eingang wie in LAND-05.
fn eingang() -> Vec<Vorgang> {
    let setze = |name: &str, art, punkte: [&str; 2], bauteil| Vorgang::AnschlussSetzen {
        name: name.into(),
        anschluss: art,
        punkte: punkte.iter().map(|c| Ecke::Punkt((*c).into())).collect(),
        bauteil,
        kopplung: None,
        gefaelle: None,
    };
    vec![
        setze("Straße", Art::Strasse, ["S1", "S2"], None),
        setze("Eingang", Art::Eingang, ["H1", "H2"], Some(0.)),
    ]
}
fn heben(folgen: &[&str]) -> Vorgang {
    Vorgang::EgHeben {
        variante: None,
        dz: 0.3,
        folgen: Some(folgen.iter().map(|n| (*n).into()).collect()),
    }
}

#[test]
fn wege_geaenderte_schwelle_aktualisiert_das_laengsprofil() {
    let u = Umfeld::default();
    for (folgen, ende, prozent, absatz) in [
        (&["Eingang"][..], 100.9, -1.25, 0.04),
        (&[][..], 100.6, -5., 0.34),
    ] {
        let mut f = Fall::neu(hanggrund());
        f.hang(&eingang());
        let mut s = zugang();
        s.schwelle = Some(Schwelle::Anschluss {
            name: "Eingang".into(),
        });
        s.borde.anfang = 0.03;
        f.tu(&[setze(s)]).unwrap();
        let b = f.befund(&u);
        nahe(b.laenge, 8.);
        nahe(b.nach, 100.6);
        nahe(b.laengs[0], -5.);
        nahe(b.absatz().unwrap(), 0.04);
        nahe(b.profil[0][1], 100.97);
        nahe(b.profil[1][1], 101.);
        nahe(b.profil.last().unwrap()[1], 100.64);
        // Nur das Haus ändert sich, die Strecke bleibt unberührt.
        f.hang(&[heben(folgen)]);
        let b = f.befund(&u);
        nahe(b.nach, ende);
        nahe(b.laengs[0], prozent);
        nahe(b.absatz().unwrap(), absatz);
        nahe(b.profil.last().unwrap()[1], 100.94);
        nahe(f.z(12., 4.), (101. + ende) / 2.);
        assert_eq!(f.s.site.land, f.base.land);
        f.s.site.validate().unwrap();
    }
}

#[test]
fn wege_zufahrt_zur_garage() {
    let u = Umfeld::default();
    let mut f = Fall::neu(hanggrund());
    f.tu(&[setze(zufahrt())]).unwrap();
    let b = f.befund(&u);
    let laenge = 7.5 + 4.5 * std::f64::consts::FRAC_PI_2 + 0.5;
    nahe(b.laenge, laenge);
    nahe(b.nach, 100.4);
    nahe(b.laengs[0], -60. / laenge);
    assert!((b.laengs[0] + 3.982).abs() < 0.001);
    nahe(b.absatz().unwrap(), 0.04);
    nahe(b.quer[0], 5.);
    nahe(f.z(8., 10.5), 100.475);
    nahe(f.z(8., 13.5), 100.325);
    assert!(hat(&b, Urteil::Abweichung, "Kurvenradius 4,50 m"));
    f.s.site.validate().unwrap();

    // Das Haus liegt 30 cm höher, die Zufahrt endet auf 100,70 m.
    let mut f = Fall::neu(standort(CSV, 100.94));
    f.tu(&[setze(zufahrt())]).unwrap();
    nahe(f.befund(&u).absatz().unwrap(), 0.34);
    f.tu(&[hoehe(3, 100.7)]).unwrap();
    let b = f.befund(&u);
    nahe(b.laengs[0], -30. / laenge);
    nahe(b.absatz().unwrap(), 0.04);
    nahe(f.z(8., 10.5), 100.7);
    nahe(f.z(8., 13.5), 100.7);
    f.s.site.validate().unwrap();
    // Die Straße bleibt fest.
    f.fehler(hoehe(1, 101.2), "Grundstücksgrenze");
}

#[test]
fn wege_quergefaelle_treppe_rampe_und_engstelle() {
    let mut f = Fall::neu(hanggrund());
    let mut s = zugang();
    s.knoten.insert(
        1,
        Knoten {
            quer: 2.,
            ..Knoten::neu(12., 4., 2.)
        },
    );
    f.tu(&[setze(s)]).unwrap();
    nahe(f.z(11., 4.), 100.78);
    nahe(f.z(13., 4.), 100.82);

    // Zwei Stufen vor der Schwelle.
    let mut s = zugang();
    s.stufenlos = true;
    s.knoten.insert(
        1,
        Knoten {
            hoehe: Some(100.56),
            weiter: Bauart::Treppe { stufen: 2 },
            ..Knoten::neu(12., 7.7, 2.)
        },
    );
    s.knoten[2].hoehe = Some(100.9);
    f.tu(&[setze(s)]).unwrap();
    nahe(f.z(12., 4.), 101. - 0.44 * 4. / 7.7);
    let b = f.befund(&Umfeld::default());
    nahe(b.laengs[0], -44. / 7.7);
    assert!(hat(&b, Urteil::Gut, "je 17 cm hoch, Auftritt 30 cm"), "{b:?}");
    assert!(hat(&b, Urteil::Abweichung, "Treppe unterbricht"));
    // 100,64 liegt unter dem Ende auf 100,90.
    assert!(hat(&b, Urteil::Abweichung, "26 cm über der Schwelle"));

    // Rampe mit drei Läufen und zwei Podesten.
    let mut f = Fall::neu(hanggrund());
    let mut s = strecke(
        "Rampe",
        Nutzung::Gang,
        vec![Knoten::neu(20., 2., 2.), Knoten::neu(20., 16., 2.)],
    );
    s.schwelle = None;
    s.knoten[0].weiter = Bauart::Rampe {
        lauf: 6.,
        podest: 1.5,
    };
    f.tu(&[setze(s)]).unwrap();
    let b = f.befund(&Umfeld::default());
    nahe(b.laengs[0], -70. / 11.);
    assert!(hat(&b, Urteil::Gut, "Rampe mit 2 Podesten"));
    let auf_podest = 2. + 11. / 3. + 0.75;
    nahe(f.z(20., auf_podest), 100.9 - 0.7 / 3.);

    // Eine Wand ragt 40 cm in den Zugang.
    let mut f = Fall::neu(hanggrund());
    f.tu(&[setze(zugang())]).unwrap();
    let wand = [(12.6, 3.), (12.9, 3.), (12.9, 5.), (12.6, 5.)];
    let u = Umfeld {
        hindernisse: vec![Hindernis {
            art: Hindernisart::Wand,
            id: "W1".into(),
            teile: vec![Hindernisteil::Polygon(
                wand.map(|(x, y)| Pt::new(x, y)).to_vec(),
            )],
        }],
        ..Umfeld::default()
    };
    let b = f.befund(&u);
    nahe(b.breite[0], 1.6);
    assert!((3. ..=5.).contains(&b.breite[1]));
    assert!(hat(&b, Urteil::Gut, "Engste Stelle 1,60 m"));
}

#[test]
fn wege_stufenlos_mit_grenzwerten_des_projekts() {
    let mut f = Fall::neu(hanggrund());
    let mut s = zugang();
    s.stufenlos = true;
    s.borde.anfang = 0.03;
    f.tu(&[setze(s)]).unwrap();
    // Ohne Grenzwert im Projekt bleibt das Urteil offen.
    let b = f.befund(&Umfeld::default());
    assert_eq!(b.urteil(), Urteil::Offen, "{b:?}");
    let u = Umfeld {
        stufe: Ok(0.035),
        steigung: Ok(0.05),
        breite: Ok(1.5),
        ..Umfeld::default()
    };
    let b = f.befund(&u);
    assert!(hat(&b, Urteil::Gut, "Bordstein an der Straße stufenlos"));
    assert!(hat(&b, Urteil::Abweichung, "Schwelle 4 cm"));
    assert!(hat(&b, Urteil::Gut, "Steigung für den stufenlosen Weg"));
    let steil = Umfeld {
        steigung: Ok(0.04),
        ..u
    };
    assert!(hat(&f.befund(&steil), Urteil::Abweichung, "Steigung 5,00 %"));
    // Bewegungsfläche auf dem Weg.
    f.tu(&[Wegvorgang::FlaecheSetzen {
        flaeche: Bewegungsflaeche {
            name: "Vor der Tür".into(),
            mitte: Pt::new(12., 6.),
            winkel: 0.,
            form: Form::Rechteck {
                breite: 1.5,
                tiefe: 1.5,
            },
            hoechstens: Some(3.),
        },
    }])
    .unwrap();
    let q = f.s.flaechen_pruefen(&Umfeld::default()).remove(0);
    nahe(q.gefaelle, 5.);
    assert_eq!(q.punkte[0].urteil, Urteil::Abweichung);
}

#[test]
fn wege_schleppkurve() {
    // Vollkreis der Vorderachse mit 5 m Radius, zwei Runden.
    let n = 4000;
    let at = |i: usize| {
        let w = 2. * std::f64::consts::TAU * i as f64 / n as f64;
        Pt::new(w.cos(), w.sin()) * 5.
    };
    let weg = (0..=n).map(at).collect::<Vec<_>>();
    let w = *nachlauf(&weg, std::f64::consts::FRAC_PI_2, 3.)
        .last()
        .unwrap();
    let hinten = weg[n] - Pt::new(w.cos(), w.sin()) * 3.;
    let r = hinten.dist(Pt::default());
    assert!((r - 4.).abs() < 0.001, "{r}");
    // Gerade mit 30° Anfangswinkel.
    let weg = (0..=300)
        .map(|i| Pt::new(i as f64 / 100., 0.))
        .collect::<Vec<_>>();
    let w = nachlauf(&weg, 30_f64.to_radians(), 3.)[300].to_degrees();
    assert!((w - 11.259).abs() < 0.005, "{w}");

    // Dreiviertelkreis nach rechts auf 3 m breiter Fahrbahn.
    let mut s = strecke(
        "Kreis",
        Nutzung::Fahrt,
        [(5., 0.), (10., 0.), (10., 10.), (0., 10.), (0., 5.)]
            .map(|(x, y)| Knoten::neu(x, y, 3.))
            .to_vec(),
    );
    for k in &mut s.knoten[1..4] {
        k.radius = 5.;
    }
    let a = Achse::neu(&s, |_| Some(0.)).unwrap();
    nahe(a.laenge, 7.5 * std::f64::consts::PI);
    let f = Fahrzeug {
        breite: 1.8,
        radstand: 3.,
        ..Fahrzeug::default()
    };
    let q = Schlepp::neu(&a, &f, &[]).unwrap();
    assert!((q.rechts[0] - 0.4).abs() < 0.005, "{:?}", q.rechts);
    assert!((q.links[0] - (6.2626 - 6.5)).abs() < 0.005, "{:?}", q.links);
}

#[test]
fn wege_grenzfaelle() {
    let mut f = Fall::neu(hanggrund());
    let mut s = zugang();
    s.knoten[0].x = 0.5;
    f.fehler(setze(s), "liegt die Strecke nicht ganz auf dem Gelände");
    let mut s = zufahrt();
    s.knoten[1].radius = 6.;
    f.fehler(setze(s), "brauchen mehr Platz");
    let mut s = zugang();
    s.knoten.truncate(1);
    f.fehler(setze(s), "Knoten angeben");
    let mut s = zugang();
    s.knoten[0].weiter = Bauart::Treppe { stufen: 0 };
    f.fehler(setze(s), "1 bis 60 Stufen");
    f.fehler(
        Wegvorgang::Entfernen {
            name: "Zugang".into(),
        },
        "gibt es",
    );
    f.tu(&[setze(zugang())]).unwrap();
    // Ein zweiter Weg quer darüber auf anderer Höhe.
    let mut quer = strecke(
        "Querweg",
        Nutzung::Gang,
        vec![Knoten::neu(9., 4., 1.), Knoten::neu(15., 4., 1.)],
    );
    for k in &mut quer.knoten {
        k.hoehe = Some(101.);
    }
    f.fehler(setze(quer), "Überdeckt „Zugang“");
    // Punkte im Weg gehören zur Strecke, gesperrte Punkte bleiben stehen.
    let e = netz::Eingriff::PunkteVersetzen {
        punkte: vec!["M".into()],
        dx: 0.,
        dy: 0.,
        dz: 0.1,
    };
    let m = f.s.mit(&f.base, &f.forms, &e).err().unwrap();
    assert!(m.contains("Verkehrsfläche"), "{m}");
    let mut f = Fall::neu(hanggrund());
    f.hang(&[Vorgang::PunkteSperren {
        punkte: vec!["M".into()],
    }]);
    let mut s = zugang();
    s.knoten.insert(
        1,
        Knoten {
            hoehe: Some(100.9),
            ..Knoten::neu(12., 4., 2.)
        },
    );
    f.fehler(setze(s), "Punkt M ist auf 100,80 m fest");
    // Ein Stellplatz, auf den das Fahrzeug nicht passt.
    f.tu(&[Wegvorgang::StellplatzSetzen {
        stellplatz: Stellplatz {
            name: "P1".into(),
            a: Pt::new(18., 10.),
            b: Pt::new(20., 10.),
            tiefe: 4.5,
            gefaelle: 2.,
        },
    }])
    .unwrap();
    let q = f.s.flaechen_pruefen(&Umfeld::default()).remove(0);
    assert!(q.punkte[0].text.contains("passt nicht"));
    nahe(q.gefaelle, 2.);
    nahe(f.z(19., 14.5), 100.5 - 0.09);
    // Ohne Verkehrsflächen steht nichts Neues in der Datei.
    let text = serde_json::to_string(&Forms::stages()).unwrap();
    assert!(!text.contains("verkehr"));
}

#[test]
fn wege_wohnhaus_h1() {
    let (doc, b) = project().unwrap();
    let u = Umfeld::aus(&doc, &b);
    let mut f = Fall::neu(b.site);
    f.hang(&hang::beispiel::anschluesse(None));
    f.tu(&beispiel::vorgaenge(true)).unwrap();
    let v = f.s.wege_pruefen(&u);
    for (b, soll) in v.iter().zip([-12.375, -9.44]) {
        assert!((b.laengs[0] - soll).abs() < 0.02, "{b:?}");
        nahe(b.absatz().unwrap(), 0.04);
    }
    f.hang(&hang::beispiel::varianten());
    f.hang(&[Vorgang::VarianteWaehlen {
        name: hang::beispiel::A.into(),
    }]);
    let v = f.s.wege_pruefen(&u);
    for (b, soll) in v.iter().zip([-8.625, -6.94]) {
        assert!((b.laengs[0] - soll).abs() < 0.02, "{b:?}");
        nahe(b.absatz().unwrap(), 0.04);
    }

    // Übernehmen, speichern, laden, zurücknehmen.
    let mut p = Plan::new(&Default::default());
    p.book.site = f.base.clone();
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: f.s.site.clone(),
    }
    .apply(&mut p)
    .unwrap();
    let path = std::env::temp_dir().join(format!("kionov-aussenwege-{}.kplan", std::process::id()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.site, f.s.site);
    assert_eq!(Fall::neu(geladen.site).forms, f.forms);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, f.base);
}

#[test]
fn wege_belaege_bleiben_nach_dem_koppeln() {
    use super::belag::{ASPHALT, PFLASTER, STELLPLATZ};
    const TERRASSE: [u8; 3] = [196, 159, 117];
    let gross = |p: [Pt; 3]| {
        let (a, b) = (p[1] - p[0], p[2] - p[0]);
        (a.x * b.y - a.y * b.x).abs() / 2.
    };
    // Fläche je Farbe im Editor und im Hausmodell.
    let soll = |s: &Study, werte: &[([u8; 3], f64)]| {
        for &(farbe, m2) in werte {
            let editor = s.terrain.iter().filter(|f| f.rgb == farbe);
            let editor = editor.map(|f| gross(f.v.map(|q| Pt::new(q[0], q[1]))));
            nahe(editor.sum::<f64>(), m2);
            let haus = s.site.mesh().into_iter().filter(|f| f.color == farbe);
            nahe(haus.map(|f| gross(f.points.map(|q| q.0))).sum::<f64>(), m2);
        }
    };
    let h1 = [(ASPHALT, 32.), (PFLASTER, 18.6), (TERRASSE, 15.75)];
    let (_, b) = project().unwrap();
    let mut f = Fall::neu(b.site);
    soll(&f.s, &h1);
    f.hang(&hang::beispiel::anschluesse(None));
    soll(&f.s, &h1);
    f.hang(&hang::beispiel::varianten());
    soll(&f.s, &h1);
    f.tu(&beispiel::vorgaenge(true)).unwrap();
    soll(&f.s, &h1);

    // Ein anderes Grundstück bekommt nur seine eigenen Beläge.
    let mut f = Fall::neu(hanggrund());
    soll(&f.s, &[(ASPHALT, 0.), (PFLASTER, 0.), (TERRASSE, 0.)]);
    f.tu(&[
        setze(zugang()),
        Wegvorgang::StellplatzSetzen {
            stellplatz: Stellplatz {
                name: "P1".into(),
                a: Pt::new(18., 10.),
                b: Pt::new(20.5, 10.),
                tiefe: 5.,
                gefaelle: 2.,
            },
        },
    ])
    .unwrap();
    soll(&f.s, &[(PFLASTER, 16.), (STELLPLATZ, 12.5), (TERRASSE, 0.)]);
}

#[test]
fn wege_agent_und_hand_mit_gleicher_wirkung() {
    let gut = json!({"vorgaenge": [
        {"vorgang": "strecke_setzen", "strecke": {"name": "Zugang", "nutzung": "gang",
            "knoten": [{"x": 12, "y": 0, "breite": 2}, {"x": 12, "y": 8, "breite": 2}],
            "schwelle": {"an": "eg", "versatz": 0}}},
        {"vorgang": "strecke_setzen", "strecke": {"name": "Zufahrt", "nutzung": "fahrt",
            "knoten": [{"x": 3, "y": 0, "breite": 3}, {"x": 3, "y": 12, "breite": 3, "radius": 4.5},
                {"x": 8, "y": 12, "breite": 3}],
            "schwelle": {"an": "eg", "versatz": -0.2}}},
        {"vorgang": "knoten_aendern", "strecke": "Zufahrt", "nummer": 3, "hoehe": 100.42},
    ]});
    let mut falsch = gut.clone();
    falsch["vorgaenge"][2]["strecke"] = json!("Hofweg");
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.book.site = hanggrund();
    let fall = probe::Fall {
        fach: &fachauftrag::FACHAUFTRAG,
        gut,
        unbekannt: falsch,
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut p, &fall);
    assert!(
        v.unsicher.iter().any(|t| t.contains("Kurvenradius 4,50 m")),
        "{v:?}"
    );
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &fall.gut.to_string()).unwrap();
    let mut hand = Fall::neu(hanggrund());
    hand.tu(&[setze(zugang()), setze(zufahrt()), hoehe(3, 100.42)])
        .unwrap();
    assert_eq!(p.book.site, hand.s.site);
    // Die Prüfung allein gibt nur Auskunft.
    let frage = json!({"pruefen": ["Zugang"]}).to_string();
    let v = (fachauftrag::FACHAUFTRAG.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft);
    let hoehen = v.aenderungen.iter().find(|z| z.titel == "Zugang · Höhen");
    assert_eq!(
        hoehen.unwrap().nachher.as_deref(),
        Some("101,00 → 100,60 m")
    );
    assert!((fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &frage).is_err());
    // Der Auszug mit Anschlüssen und Strecken passt in die Anfrage.
    let (_, b) = project().unwrap();
    let mut h1 = Fall::neu(b.site);
    h1.hang(&hang::beispiel::anschluesse(None));
    h1.tu(&beispiel::vorgaenge(true)).unwrap();
    p.book.site = h1.s.site.clone();
    let f = &fachauftrag::FACHAUFTRAG;
    crate::agent::fachauftraege::Anfrage::neu(&p, f, "Prüfe den Weg zum Eingang.").unwrap();
}

#[test]
fn wege_bedienung_am_einstieg() {
    let mut t = Tisch::neu(hanggrund(), vec2(1440., 900.));
    let vorher = t.p.book.site.clone();
    t.waehle("Lageplan");
    t.waehle("Wege & Zufahrt");
    t.waehle("Weg zeichnen");
    for (x, y) in [(12., 0.1), (12., 8.)] {
        let at = t.ort(x, y);
        t.klick(at);
    }
    let pts = t.e().wege.neu.clone().unwrap().1;
    assert_eq!(pts.len(), 2);
    assert_eq!(pts[0].y, 0., "Die Grenze fängt den Klick ein");
    t.waehle("Strecke anlegen");
    assert!(t.e().params.verkehr.is_some(), "{}", t.e().netz.meldung);
    assert_eq!(t.e().wege.gewaehlt.as_deref(), Some("Weg"));
    t.waehle("Änderungen prüfen");
    t.waehle("Gelände übernehmen");
    assert!(t.p.land_tools.is_none());
    let da = t.p.book.site.forms().verkehr.unwrap();
    assert_eq!(da.strecken[0].knoten.len(), 2);
    assert!(t.p.apply_step(false).unwrap());
    assert_eq!(t.p.book.site, vorher);
}
