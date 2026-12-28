//! BIM-24 · Abnahme am Satteldach 10 × 8 m mit 3 : 4 Neigung und am Flachdach
//! mit Attika. Die Sollwerte sind von Hand gerechnet, siehe
//! Plan-Rust/Test/BIM-24/Dacheinbau.md. Maße, Abstände und Kennwerte sind frei
//! gewählte Prüfwerte.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{
    daecher, neu_erzeugen, signed, Ablauf, Aenderung, Attika, Dach, Form as Dachform, Gaube, Gaubenart, Kante, Teil,
    FLACH, TYPEN,
};
use crate::baukoerper::{Body, Cut, Face};
use eframe::egui::Context;

mod agent;
mod bedienung;
pub(crate) mod platte;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
#[track_caller]
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn beleg(quelle: &str) -> Beleg {
    Beleg { quelle: quelle.into(), stand: "Prüfung".into() }
}
/// Der Kosinus der Dachneigung ist genau 0,8. Die untere Dachfläche gehört zur
/// Kante 2, reicht im Plan von y = 4 bis 8,5 und fällt nach unten.
fn satteldach() -> Dach {
    let (t, g) = (Kante::Traufe, Kante::Giebel);
    let ring = vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)];
    Dach {
        id: "sattel".into(),
        name: "Satteldach".into(),
        level: "0".into(),
        traufe: 3.,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form: Dachform::Sattel,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![t, g, t, g], neigung: 0.75f64.atan().to_degrees(), profil: None }],
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
/// Flachdach 12 × 8 m mit Attika, innen 11,28 × 7,28 m, 2 % geneigt.
fn flachdach() -> Dach {
    let g = Kante::Giebel;
    let ring = vec![pt(0., 0.), pt(12., 0.), pt(12., 8.), pt(0., 8.)];
    Dach {
        id: "flach".into(),
        name: "Flachdach".into(),
        form: Dachform::Flach,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![Kante::Traufe, g, g, g], neigung: FLACH, profil: None }],
        attika: Some(Attika { hoehe: 0.25, breite: 0.36, abdeckung: None }),
        ..satteldach()
    }
}
/// Öffnung waagerecht 2 × 2 m, x = 9 − mitte bis 11 − mitte, y = 5 bis 7.
fn gaube(mitte: f64) -> Gaube {
    Gaube {
        id: "gaube".into(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 2,
        mitte,
        abstand: 1.,
        breite: 2.,
        hoehe: 1.,
        neigung: 0.25f64.atan().to_degrees(),
    }
}
fn buch(mut d: Dach) -> Book {
    let mut b = Book::default();
    d.level = b.identity.part("storey", 0);
    let id = d.id.clone();
    b.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    neu_erzeugen(&mut b, &id).unwrap();
    b
}
fn dach_mut(b: &mut Book) -> &mut Dach {
    &mut b.volumes.fit.as_mut().unwrap().daecher[0]
}
/// Dachfenster 780 × 1400 mm, im Grundriss 0,78 × 1,12 m.
fn fenster(id: &str, x: f64, y: f64) -> Einbau {
    Einbau {
        id: format!("fenster-{id}"),
        name: format!("Dachfenster {id}"),
        art: Art::Dachfenster,
        dach: "sattel".into(),
        flaeche: Bezug::default(),
        ort: pt(x, y),
        breite: 0.78,
        laenge: 1.4,
        rund: false,
        hoehe: 0.1,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    }
}
/// Rundes Lüftungsrohr mit 200 mm Durchmesser.
fn luefter(x: f64, y: f64) -> Einbau {
    Einbau {
        id: "luefter".into(),
        name: "Lüfter 1".into(),
        art: Art::Luefter,
        breite: 0.2,
        laenge: 0.2,
        rund: true,
        hoehe: 0.5,
        ..fenster("", x, y)
    }
}
fn kamin(x: f64, y: f64) -> Einbau {
    Einbau {
        id: "kamin".into(),
        name: "Kamin 1".into(),
        art: Art::Kamin,
        breite: 0.4,
        laenge: 0.4,
        hoehe: 1.2,
        ..fenster("", x, y)
    }
}
fn kuppel(x: f64, y: f64) -> Einbau {
    Einbau {
        id: "kuppel".into(),
        name: "Lichtkuppel 1".into(),
        art: Art::Lichtkuppel,
        dach: "flach".into(),
        breite: 1.2,
        laenge: 1.2,
        hoehe: 0.3,
        ..fenster("", x, y)
    }
}
fn setzen(einbau: Einbau) -> Vorgang {
    Vorgang::Setzen { einbau }
}
#[track_caller]
fn mit(b: &Book, liste: &[Einbau]) -> Book {
    liste.iter().fold(b.clone(), |b, e| setzen(e.clone()).anwenden(&b).unwrap().0)
}
fn fehler(b: &Book, e: Einbau) -> String {
    setzen(e).anwenden(b).err().expect("Der Einbau passt nicht")
}
fn stand(b: &Book, id: &str) -> Stand {
    auswerten(b).into_iter().find(|s| s.einbau.id == id).unwrap()
}
fn abstand(s: &Stand, zu: &str) -> f64 {
    s.abstaende.iter().find(|a| a.zu == zu).unwrap_or_else(|| panic!("{zu} fehlt in {:?}", s.abstaende)).meter
}
fn dachkoerper(b: &Book) -> Vec<&Body> {
    let d = &daecher(b)[0];
    b.volumes.bodies.iter().filter(|v| d.flaechen.contains(&v.id)).collect()
}
fn oeffnungen(b: &Book) -> Vec<&Cut> {
    dachkoerper(b).into_iter().flat_map(|v| &v.cuts).collect()
}
/// Rauminhalt eines geschlossenen Netzes nach dem Satz von Gauß.
fn inhalt(f: &[Face]) -> f64 {
    let v = |(p, z): (Pt, f64)| [p.x, p.y, z];
    f.iter()
        .map(|t| {
            let [a, b, c] = t.points.map(v);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.
        })
        .sum()
}
fn vieleck(p: &[[f64; 2]]) -> f64 {
    signed(&p.iter().map(|q| pt(q[0], q[1])).collect::<Vec<_>>()).abs()
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.replace(crate::beispiel::haus(), "BIM-24");
    p
}
fn mit_dach(d: Dach) -> Box<Plan> {
    let mut p = plan();
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..d })).unwrap();
    p
}
/// Setzt ein Dachfenster in das Dach „sattel“. Auch für den Test der
/// 3D-Ansicht.
pub(crate) fn im_satteldach(p: &mut Plan) {
    p.dacheinbau_setzen(&[setzen(fenster("a", 2., 6.))]).unwrap();
}

#[test]
fn dachfenster_oeffnet_die_dachflaeche() {
    let leer = buch(satteldach());
    let brutto: f64 = dachkoerper(&leer).iter().map(|v| v.net()).sum();
    // Zwei Flächen zu 11 × 5,625 m.
    near(brutto, 123.75, 1e-9);
    let b = mit(&leer, &[fenster("a", 5., 6.)]);
    let s = stand(&b, "fenster-a");
    assert!(s.gueltig(), "{:?}", s.gruende);
    assert_eq!(s.einbau.flaeche, Bezug { teil: 0, kante: 2 });
    near(s.neigung, 36.87, 0.01);
    near(s.flaeche, 0.78 * 1.4, 1e-9);
    // Die Öffnung liegt achsparallel und bleibt ein einfaches Rechteck.
    let [c] = oeffnungen(&b)[..] else { panic!("Genau eine Öffnung") };
    assert!(c.form.is_empty());
    assert_eq!(c.id, "fenster-a-o");
    for (ist, soll) in [(c.lo.x, 4.61), (c.hi.x, 5.39), (c.lo.y, 5.44), (c.hi.y, 6.56)] {
        near(ist, soll, 1e-9);
    }
    // Abstände in der Dachfläche: First 1,44/0,8, Traufe 1,94/0,8.
    near(abstand(&s, "First"), 1.8, 1e-9);
    near(abstand(&s, "Traufe"), 2.425, 1e-9);
    near(abstand(&s, "Ortgang"), 5.11, 1e-9);
    // Netto-Dachfläche und Schichten folgen, die Grundfläche bleibt.
    near(dachkoerper(&b).iter().map(|v| v.net()).sum(), 122.658, 1e-9);
    let d = &daecher(&b)[0];
    let (vorher, m) = (d.mengen().unwrap(), d.mengen_im(&b).unwrap());
    near(m.dach, 122.658, 1e-9);
    near(m.abzug - vorher.abzug, 1.092, 1e-9);
    assert_eq!(m.schichten.len(), vorher.schichten.len());
    for (a, n) in vorher.schichten.iter().zip(&m.schichten) {
        near(n.1, a.1 * 122.658 / 123.75, 1e-9);
        near(n.2, a.2 * 122.658 / 123.75, 1e-9);
    }
    let bericht = d.bericht(&b).unwrap();
    assert!(bericht.contains("Dachfenster a · 780 × 1400 mm · Öffnung 1,092 m²"), "{bericht}");
}

/// Kreis mit 0,2 m Durchmesser: 0,0314159 m², in der Dachfläche geteilt
/// durch 0,8.
#[test]
fn runder_luefter_und_kamin_stehen_lotrecht() {
    let b = mit(&buch(satteldach()), &[luefter(2., 6.), kamin(8., 6.)]);
    let l = stand(&b, "luefter");
    near(l.flaeche, 0.0392699, 1e-7);
    assert_eq!(l.umriss.len(), 24);
    let rund = oeffnungen(&b).into_iter().find(|c| c.id == "luefter-o").unwrap();
    assert_eq!(rund.form.len(), 24);
    near(rund.area(), 0.0314159, 1e-7);
    let k = stand(&b, "kamin");
    near(k.flaeche, 0.2, 1e-9);
    near(dachkoerper(&b).iter().map(|v| v.net()).sum(), 123.75 - 0.2 - 0.0392699, 1e-6);
    // Oberkante: Dachfläche in der Mitte 4,5 m, dazu 1,2 m.
    let u = umrisse(&b, "sattel");
    assert_eq!(u.len(), 2);
    near(u[1].oben, 5.7, 1e-9);
    assert!(u[1].gueltig && u[1].art == Art::Kamin && u[1].flaeche.kante == 2);
    near(signed(&u[1].ring), 0.16, 1e-9);
    assert!(umrisse(&b, "fehlt").is_empty());
}

/// Netz des Dachkörpers: Nettofläche mal Dicke, auch mit rundem Durchbruch.
#[test]
fn dachkoerper_ist_mit_oeffnungen_geschlossen() {
    let b = mit(&buch(satteldach()), &[fenster("a", 5., 6.), luefter(2., 6.)]);
    for v in dachkoerper(&b) {
        near(inhalt(&v.mesh(0.)).abs(), v.net() * v.depth, 1e-6);
    }
    // Eine Linie quer durch das Rohr trifft das Dach links und rechts davon.
    let v = dachkoerper(&b).into_iter().find(|v| v.cuts.len() == 2).unwrap();
    let laenge = |y: f64| {
        let s = v.sections(0., pt(1., y), pt(3., y));
        s.iter().map(|s| s.x1 - s.x0).sum::<f64>()
    };
    near(laenge(7.5), 2., 1e-9);
    // Das 24-Eck ist an der breitesten Stelle 2·r·cos 7,5° breit.
    near(laenge(6.), 2. - 0.2 * 1.005_75 * 7.5f64.to_radians().cos(), 1e-5);
}

#[test]
fn einfache_koerper_haben_den_erwarteten_inhalt() {
    let b = mit(&buch(satteldach()), &[fenster("a", 5., 6.), kamin(8., 6.)]);
    let k = koerper(&stand(&b, "fenster-a"));
    let volumen = |f: Farbe| -> f64 {
        k.iter().filter(|k| k.farbe == f).map(|k| inhalt(&k.dreiecke(0.))).sum()
    };
    // Rahmen 60 mm breit und 100 mm hoch, Glas 25 mm.
    near(volumen(Farbe::Rahmen), (0.78 * 1.4 - 0.66 * 1.28) * 0.1, 1e-9);
    near(volumen(Farbe::Glas), 0.66 * 1.28 * 0.025, 1e-9);
    // Obere Rahmenecke: 4,5 + 0,7·0,6 + 0,1·0,8.
    near(umrisse(&b, "sattel")[0].oben, 5., 1e-9);
    let s = stand(&b, "kamin");
    let k = koerper(&s);
    near(inhalt(&k[0].dreiecke(0.)), 0.16 * (1.2 + s.dicke), 1e-9);
    near(s.dicke, daecher(&b)[0].dachtyp().dicke() / 0.8, 1e-9);
}

#[test]
fn schnitt_zeigt_rahmen_und_glas_in_wahrer_groesse() {
    let b = mit(&buch(satteldach()), &[fenster("a", 5., 6.), kamin(8., 6.)]);
    let mut f: Vec<f64> = schnitt(&b, pt(5., 0.), pt(5., 8.)).iter().map(|s| vieleck(&s.0)).collect();
    f.sort_by(f64::total_cmp);
    assert_eq!(f.len(), 3);
    for (ist, soll) in f.iter().zip([0.006, 0.006, 1.28 * 0.025]) {
        near(*ist, soll, 1e-9);
    }
    let k = schnitt(&b, pt(8., 0.), pt(8., 8.));
    assert_eq!(k.len(), 1);
    let rand = |i: usize, f: fn(f64, f64) -> f64| k[0].0.iter().map(|q| q[i]).reduce(f).unwrap();
    near(rand(0, f64::min), 5.8, 1e-9);
    near(rand(0, f64::max), 6.2, 1e-9);
    near(rand(1, f64::max), 5.7, 1e-9);
    // Eine kürzere Schnittlinie endet am Kamin.
    near(schnitt(&b, pt(8., 0.), pt(8., 6.))[0].0.iter().map(|q| q[0]).fold(0., f64::max), 6., 1e-9);
    assert!(schnitt(&b, pt(1., 0.), pt(1., 8.)).is_empty());
}

#[test]
fn einbau_muss_ganz_in_einer_flaeche_liegen() {
    let b = buch(satteldach());
    for (e, grund) in [
        (fenster("a", 5., 4.5), "reicht über First"),
        (fenster("a", 5., 8.), "reicht über Traufe"),
        (fenster("a", 10.2, 6.), "reicht über Ortgang"),
        (fenster("a", 5., 7.6), "liegt im Dachüberstand statt über dem Gebäude"),
        (fenster("a", 5., 12.), "liegt außerhalb der Dachflächen"),
        (Einbau { hoehe: 0.05, ..luefter(5., 6.) }, "endet unter der Dachfläche"),
        (Einbau { dach: "sattel".into(), ..kuppel(5., 6.) }, "braucht ein Flachdach bis 5°"),
    ] {
        let f = fehler(&b, e);
        assert!(f.contains(grund), "{f} statt {grund}");
    }
    // Ein Lüfter darf im Überstand sitzen.
    assert!(setzen(luefter(5., 8.2)).anwenden(&b).is_ok());
}

/// Walmdach mit Graten unter 45° und Quergiebel mit Kehlen.
#[test]
fn grat_und_kehle_begrenzen_die_flaeche() {
    let mut d = satteldach();
    d.form = Dachform::Walm;
    d.teile[0].kanten = vec![Kante::Traufe; 4];
    let f = fehler(&buch(d), fenster("a", 1.7, 6.5));
    assert!(f.contains("reicht über Grat"), "{f}");

    let mut d = satteldach();
    d.umriss = [(0., 0.), (10., 0.), (10., 8.), (7., 8.), (7., 12.), (3., 12.), (3., 8.), (0., 8.)]
        .map(|(x, y)| pt(x, y))
        .to_vec();
    d.teile.push(Teil {
        ring: vec![pt(3., 4.), pt(7., 4.), pt(7., 12.), pt(3., 12.)],
        kanten: vec![Kante::Anschluss, Kante::Traufe, Kante::Giebel, Kante::Traufe],
        neigung: d.teile[0].neigung,
        profil: None,
    });
    let mut b = Book::default();
    b.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    b.dacheinbauten.liste.push(fenster("a", 6.4, 6.5));
    let s = stand(&b, "fenster-a");
    assert!(s.gruende.iter().any(|g| g.contains("Kehle")), "{:?}", s.gruende);
}

#[test]
fn flachdach_nimmt_kuppel_und_ausstieg_auf() {
    let b = buch(flachdach());
    let b = mit(&b, &[kuppel(6., 4.)]);
    let s = stand(&b, "kuppel");
    near(s.flaeche, 1.44, 1e-9);
    // 3,64 m bis zur Innenkante der Attika, in der 2 % geneigten Ebene.
    near(abstand(&s, "Attika"), 3.64 * 1.0004f64.sqrt() - 0.6, 1e-6);
    assert!(s.offen.iter().any(|o| o == "Öffnungsart"));
    let ausstieg = Einbau {
        id: "ausstieg".into(),
        name: "Dachausstieg 1".into(),
        art: Art::Dachausstieg,
        breite: 0.7,
        oeffnung: Some(Oeffnung::Klapp),
        ..kuppel(3., 4.)
    };
    let b = mit(&b, &[ausstieg]);
    // Kuppel ab x = 5,4, Ausstieg bis x = 3,35.
    near(abstand(&stand(&b, "ausstieg"), "Lichtkuppel 1"), 2.05, 1e-9);
    // Rund: gleiche Fläche wie der Kreis mit 1,2 m Durchmesser.
    let rund = Einbau { rund: true, ..kuppel(6., 4.) };
    near(stand(&mit(&b, &[rund]), "kuppel").flaeche, std::f64::consts::PI * 0.36, 1e-9);
    let f = fehler(&b, Einbau { dach: "flach".into(), ..fenster("a", 9., 4.) });
    assert!(f.contains("braucht mehr als 5° Dachneigung"), "{f}");
    let f = fehler(&b, kuppel(11.5, 4.));
    assert!(f.contains("reicht über Attika"), "{f}");
}

#[test]
fn ablauf_gaube_und_nachbar_halten_abstand() {
    let mut d = flachdach();
    d.ablaeufe = vec![Ablauf { id: "ablauf-a".into(), name: "Ablauf 1".into(), ort: pt(6., 6.), durchmesser: None }];
    let b = buch(d);
    near(abstand(&stand(&mit(&b, &[kuppel(6., 4.)]), "kuppel"), "Ablauf 1"), 2. * 1.0004f64.sqrt() - 0.6, 1e-6);
    let f = fehler(&b, kuppel(6., 5.8));
    assert!(f.contains("liegt auf Ablauf 1"), "{f}");

    let mut d = satteldach();
    d.gauben.push(gaube(5.));
    let b = buch(d);
    // Gaube bis x = 6, Fenster ab x = 7,11.
    near(abstand(&stand(&mit(&b, &[fenster("a", 7.5, 6.)]), "fenster-a"), "Schleppgaube"), 1.11, 1e-9);
    let f = fehler(&b, fenster("a", 6.2, 6.));
    assert!(f.contains("überschneidet die Schleppgaube"), "{f}");

    // Zwischen beiden Fenstern bleiben 1,5 − 0,78 = 0,72 m.
    let b = mit(&buch(satteldach()), &[fenster("a", 3., 6.)]);
    near(abstand(&stand(&mit(&b, &[fenster("b", 4.5, 6.)]), "fenster-b"), "Dachfenster a"), 0.72, 1e-9);
    let f = fehler(&b, fenster("b", 3.5, 6.));
    assert!(f.contains("überschneidet Dachfenster a"), "{f}");
}

#[test]
fn mindestabstand_gilt_nur_mit_quelle_und_in_beide_richtungen() {
    let b = buch(satteldach());
    let verlangt = |e: Einbau| Einbau {
        abstand: Some(Mindestabstand { meter: 0.8, beleg: beleg("Synthetische Festlegung") }),
        ..e
    };
    let eins = mit(&b, &[fenster("a", 3., 6.)]);
    let f = fehler(&eins, verlangt(fenster("b", 4.5, 6.)));
    assert!(f.contains("hält zu Dachfenster a 0,72 m statt 0,80 m"), "{f}");
    // Umgekehrt schützt der Mindestabstand auch den vorhandenen Einbau.
    let eins = mit(&b, &[verlangt(fenster("a", 3., 6.))]);
    let f = fehler(&eins, fenster("b", 4.5, 6.));
    assert!(f.contains("Danach passt ein anderer Einbau nicht mehr: Dachfenster a"), "{f}");
    assert!(setzen(fenster("b", 4.6, 6.)).anwenden(&eins).is_ok());
    let mut ohne = verlangt(fenster("a", 3., 6.));
    ohne.abstand.as_mut().unwrap().beleg.quelle.clear();
    assert!(fehler(&b, ohne).contains("Mindestabstand · Quelle fehlt"));
}

#[test]
fn angaben_werden_geprueft() {
    let b = buch(satteldach());
    let e = || fenster("a", 5., 6.);
    let produkt = |g: f64, quelle: &str| {
        Some(Produkt {
            hersteller: "Probehersteller".into(),
            bezeichnung: "Muster 1".into(),
            u_wert: Some(1.1),
            g_wert: Some(g),
            schall: None,
            beleg: beleg(quelle),
        })
    };
    for (e, grund) in [
        (Einbau { name: " ".into(), ..e() }, "Name des Einbaus fehlt"),
        (Einbau { breite: 0.1, ..e() }, "Breite von 200 bis 6000 mm"),
        (Einbau { laenge: f64::NAN, ..e() }, "Länge von"),
        (Einbau { hoehe: 2., ..e() }, "Höhe des Aufkeilrahmens von 0 bis 1500 mm"),
        (Einbau { rund: true, laenge: 0.78, ..e() }, "nur rechteckig"),
        (Einbau { laenge: 0.3, ..luefter(5., 6.) }, "nur einen Durchmesser"),
        (Einbau { oeffnung: Some(Oeffnung::Aufstellbar), ..e() }, "passt nicht zu Dachfenster"),
        (Einbau { produkt: produkt(1.2, "Datenblatt"), ..e() }, "g-Wert von 0 bis 1"),
        (Einbau { produkt: produkt(0.5, ""), ..e() }, "Produktdaten · Quelle fehlt"),
        (Einbau { produkt: produkt(0.5, "Datenblatt"), ..luefter(5., 6.) }, "gibt es nur bei Fenster"),
        (Einbau { dach: "fehlt".into(), ..e() }, "Das Dach fehlt"),
        (Einbau { id: "ä".into(), ..e() }, "Kennung"),
    ] {
        let f = fehler(&b, e);
        assert!(f.contains(grund), "{f} statt {grund}");
    }
    let gut = mit(&b, &[Einbau { produkt: produkt(0.5, "Synthetisches Datenblatt"), ..e() }]);
    let s = stand(&gut, "fenster-a");
    assert_eq!(s.einbau.produkt.unwrap().text(), "Probehersteller Muster 1 · U-Wert 1,1 W/(m²K) · g-Wert 0,5");
    assert_eq!(s.offen, ["Mindestabstand", "Öffnungsart"]);
}

#[test]
fn vorgaenge_sind_json_und_melden_unveraenderte_angaben() {
    let b = mit(&buch(satteldach()), &[fenster("a", 5., 6.)]);
    let v = Vorgang::aus_json(r#"{"vorgang":"versetzen","id":"fenster-a","ort":{"x":3.0,"y":6.0}}"#).unwrap();
    let (neu, text) = v.anwenden(&b).unwrap();
    assert_eq!(text, "Dachfenster a versetzt");
    near(oeffnungen(&neu)[0].lo.x, 2.61, 1e-9);
    let text = serde_json::to_string(&setzen(fenster("a", 5., 6.))).unwrap();
    assert_eq!(Vorgang::aus_json(&text).unwrap(), setzen(fenster("a", 5., 6.)));
    let e = Vorgang::aus_json(&text).unwrap().anwenden(&b).err().unwrap();
    assert!(e.contains("unverändert"), "{e}");
    assert!(Vorgang::aus_json(r#"{"vorgang":"entfernen","id":"a","mehr":1}"#).is_err());
    let weg = Vorgang::Entfernen { id: "fenster-a".into() };
    let (leer, _) = weg.anwenden(&neu).unwrap();
    assert!(oeffnungen(&leer).is_empty() && leer.dacheinbauten.is_empty());
    assert!(weg.anwenden(&leer).is_err());
}

/// Ohne Einbauten ändert sich die Datei nicht, alte Dateien bleiben lesbar.
#[test]
fn dateien_ohne_einbauten_bleiben_gleich() {
    let mut d = satteldach();
    d.gauben.push(gaube(5.));
    let b = buch(d);
    let alt = serde_json::to_string(&b).unwrap();
    assert!(!alt.contains("dacheinbauten") && !alt.contains("\"form\":[]"), "{alt}");
    let neu = mit(&b, &[fenster("a", 2., 6.), luefter(8., 6.)]);
    let text = serde_json::to_string(&neu).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), neu);
    let weg = |b: &Book, id: &str| Vorgang::Entfernen { id: id.into() }.anwenden(b).unwrap().0;
    assert_eq!(serde_json::to_string(&weg(&weg(&neu, "fenster-a"), "luefter")).unwrap(), alt);
}

#[test]
fn dachaenderung_zeigt_ungueltige_einbauten_sofort() {
    let mut p = mit_dach(satteldach());
    p.dacheinbau_setzen(&[setzen(fenster("a", 5., 6.)), setzen(kamin(8.5, 6.))]).unwrap();
    assert_eq!(oeffnungen(&p.book).len(), 2);
    let vorher = p.book.clone();
    let text = p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    assert!(text.contains("Dacheinbau prüfen: Dachfenster a überschneidet die Schleppgaube"), "{text}");
    // Die Lage bleibt, nur die Öffnung fehlt.
    let s = stand(&p.book, "fenster-a");
    assert!(!s.gueltig() && s.einbau.ort == pt(5., 6.));
    assert!(koerper(&s).iter().all(|k| k.farbe == Farbe::Ungueltig));
    assert!(!oeffnungen(&p.book).iter().any(|c| c.id == "fenster-a-o"));
    assert!(!umrisse(&p.book, "sattel")[0].gueltig);
    p.history(false);
    assert_eq!(p.book, vorher);

    // Flacher als 5° ist es kein Platz mehr für ein Dachfenster, der Kamin
    // bleibt. Steiler bleiben beide, die Öffnung folgt der Neigung.
    let text = p.dach_setzen(Aenderung::Neigung { dach: "sattel".into(), grad: 4. }).unwrap();
    assert!(text.contains("braucht mehr als 5° Dachneigung"), "{text}");
    assert!(stand(&p.book, "kamin").gueltig());
    p.dach_setzen(Aenderung::Neigung { dach: "sattel".into(), grad: 60. }).unwrap();
    let c = oeffnungen(&p.book).into_iter().find(|c| c.id == "fenster-a-o").unwrap();
    near(c.hi.y - c.lo.y, 0.7, 1e-9);

    let text = p.dach_setzen(Aenderung::Loeschen { dach: "sattel".into() }).unwrap();
    assert!(text.contains("2 Dacheinbauten mit entfernt"), "{text}");
    assert!(p.book.dacheinbauten.is_empty());
}

/// Dieselbe Dachfläche mit anderer Nummer: Der Einbau folgt seiner Stelle.
#[test]
fn einbau_folgt_der_flaeche_an_seiner_stelle() {
    let mut b = mit(&buch(satteldach()), &[fenster("a", 5., 6.)]);
    let t = &mut dach_mut(&mut b).teile[0];
    t.ring.rotate_left(1);
    t.kanten.rotate_left(1);
    neu_erzeugen(&mut b, "sattel").unwrap();
    assert_eq!(b.dacheinbauten.liste[0].flaeche, Bezug { teil: 0, kante: 1 });
    assert!(stand(&b, "fenster-a").gueltig());
    assert_eq!(oeffnungen(&b).len(), 1);
}

#[test]
fn einbau_ohne_dach_bleibt_lesbar_und_ungueltig() {
    let mut b = Book::default();
    b.dacheinbauten.liste.push(fenster("a", 5., 6.));
    b.dacheinbauten.pruefe().unwrap();
    let s = stand(&b, "fenster-a");
    assert_eq!(s.meldung().unwrap(), "Dachfenster a hat kein Dach mehr");
    assert!(koerper(&s).is_empty());
    let mut zuviel = Dacheinbauten::default();
    for i in 0..=JE_DACH {
        assert!(zuviel.pruefe().is_ok());
        zuviel.liste.push(fenster(&i.to_string(), 5., 6.));
    }
    assert!(zuviel.pruefe().unwrap_err().contains("64"));
}

#[test]
fn ein_schritt_mit_ruecknahme_und_veralteter_vorschau() {
    let mut p = mit_dach(satteldach());
    let vorher = p.book.clone();
    let w = p.dacheinbau_pruefen(&[setzen(fenster("a", 5., 6.)), setzen(luefter(2., 6.))]).unwrap();
    assert_eq!(p.book, vorher, "Die Vorschau ändert nichts");
    p.dacheinbau_uebernehmen(w).unwrap();
    assert_eq!(p.dacheinbau_stand().len(), 2);
    p.history(false);
    assert_eq!(p.book, vorher);
    let w = p.dacheinbau_pruefen(&[setzen(fenster("a", 5., 6.))]).unwrap();
    p.dach_setzen(Aenderung::Ueberstand { dach: "sattel".into(), meter: 0.6 }).unwrap();
    assert!(p.dacheinbau_uebernehmen(w).unwrap_err().contains("geändert"));
}

/// Eine Innenwand mit Dachanschluss braucht das Dach über sich.
#[test]
fn oeffnung_ueber_angeschlossener_wand_wird_abgelehnt() {
    use crate::baukoerper::dach::vorgabe;
    let mut p = plan();
    let v = vorgabe(&p, Dachform::Kombiniert);
    p.dach_aus_gebaeude(pt(4., 4.), &v).unwrap();
    let dach = daecher(&p.book)[0].id.clone();
    p.dach_waende_fuehren(&dach).unwrap();
    assert!(p.book.volumes.forms.0.get(&11).is_some_and(|f| f.head.is_some()));
    let w = p.doc.items.iter().find(|w| w.id == 11).unwrap();
    let (mitte, u) = ((w.a + w.b) * 0.5, (w.b - w.a) * (1. / w.a.dist(w.b)));
    let quer = pt(-u.y, u.x);
    let rohr = |q: Pt| setzen(Einbau { dach: dach.clone(), ..luefter(q.x, q.y) });
    let f = p.dacheinbau_pruefen(&[rohr(mitte)]).err().expect("Öffnung über der Wand");
    assert!(f.contains("Öffnung"), "{f}");
    assert!(p.dacheinbau_pruefen(&[rohr(mitte + quer * 0.6)]).is_ok());
}

#[test]
fn mengentabelle_nennt_oeffnung_und_offenes() {
    let mut p = mit_dach(satteldach());
    assert!(tabelle(&p.book, &p.book.meta).is_none());
    p.dacheinbau_setzen(&[setzen(fenster("a", 5., 6.)), setzen(luefter(2., 6.))]).unwrap();
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows.len(), 2);
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    assert_eq!(&t.rows[0][3..8], ["780 × 1400 mm", "1,092", "100", "36,9", "offen"]);
    assert_eq!(&t.rows[1][2..5], ["Lüfter", "Ø 200 mm", "0,039"]);
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows[0][4], "–");
    assert!(t.rows[0][9].starts_with("ungültig"));
}

#[test]
fn ifc_schreibt_oeffnung_und_bauteil() {
    use crate::ifc_schema::Schema;
    let mut p = mit_dach(satteldach());
    let mut text = Vec::new();
    for voll in [false, true] {
        if voll {
            let liste = [fenster("a", 5., 6.), luefter(2., 6.), kamin(8., 6.)].map(setzen);
            p.dacheinbau_setzen(&liste).unwrap();
        }
        text.push(Schema::ALLE.map(|s| crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap().0));
    }
    for (ohne, mit) in text[0].iter().zip(&text[1]) {
        let mehr = |klasse: &str| mit.matches(klasse).count() - ohne.matches(klasse).count();
        assert_eq!(mehr("IFCOPENINGELEMENT("), 3);
        assert_eq!(mehr("IFCRELVOIDSELEMENT("), 3);
        // Nur das Fenster füllt seine Öffnung, Rohr und Kamin gehen hindurch.
        assert_eq!(mehr("IFCRELFILLSELEMENT("), 1);
        assert_eq!(mehr("IFCWINDOW("), 1);
        assert_eq!(mehr(".SKYLIGHT."), 1);
        assert_eq!(mehr("IFCCHIMNEY("), 1);
        assert_eq!(mehr("IFCBUILDINGELEMENTPROXY("), 1);
        assert_eq!(mehr("IFCROOF("), 0);
    }
    // Ungültige Einbauten fehlen in der Datei.
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, Schema::Ifc4).unwrap();
    assert!(!t.contains(".SKYLIGHT.") && t.contains("IFCCHIMNEY("));

    let mut p = mit_dach(flachdach());
    let ausstieg = Einbau { id: "ausstieg".into(), art: Art::Dachausstieg, ..kuppel(3., 4.) };
    p.dacheinbau_setzen(&[kuppel(6., 4.), ausstieg].map(setzen)).unwrap();
    for s in Schema::ALLE {
        let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap();
        assert!(t.contains(".LIGHTDOME.") && t.contains(".TRAPDOOR."));
    }
}
/// Schreibt die Dateien für die Gegenprüfung mit IfcOpenShell, siehe
/// Test/BIM-24/Gegenpruefung.py.
#[test]
#[ignore = "schreibt Dateien in den Ordner aus KIONOV_BIM24_ZIEL"]
fn ifc_pruefdateien_schreiben() {
    use crate::ifc_schema::Schema;
    let ziel = std::path::PathBuf::from(std::env::var("KIONOV_BIM24_ZIEL").expect("KIONOV_BIM24_ZIEL nennt keinen Ordner"));
    let mut sattel = mit_dach(satteldach());
    sattel.dacheinbau_setzen(&[fenster("a", 5., 6.), luefter(2., 6.), kamin(8., 6.)].map(setzen)).unwrap();
    let mut flach = mit_dach(flachdach());
    let ausstieg = Einbau { id: "ausstieg".into(), art: Art::Dachausstieg, ..kuppel(3., 4.) };
    flach.dacheinbau_setzen(&[kuppel(6., 4.), ausstieg].map(setzen)).unwrap();
    let mut auf_platte = platte::flach_auf_platte();
    auf_platte.dacheinbau_setzen(&platte::drei()).unwrap();
    for (name, p) in [("Satteldach", &sattel), ("Flachdach", &flach), ("Plattendach", &auf_platte)] {
        for s in Schema::ALLE {
            let (text, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap();
            std::fs::write(ziel.join(format!("{name}-{}.ifc", s.kennung())), text).unwrap();
        }
    }
}

/// Dachfenster „Dachfenster a“ im Dach „sattel“, im Grundriss 0,78 × 1,12 m.
/// Für Tests anderer Fachteile.
pub(crate) fn dachfenster_in(b: &Book, x: f64, y: f64) -> Book {
    let mut b = b.clone();
    b.dacheinbauten.liste.push(fenster("a", x, y));
    b
}
/// Lichtkuppel mit diesen Maßen in der Dachfläche.
pub(crate) fn lichtkuppel_in(b: &Book, dach: &str, ort: Pt, breite: f64, laenge: f64) -> Book {
    let mut b = b.clone();
    b.dacheinbauten.liste.push(Einbau { dach: dach.into(), breite, laenge, ..kuppel(ort.x, ort.y) });
    b
}
