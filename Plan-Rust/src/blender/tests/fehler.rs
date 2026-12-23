//! Verlorene und doppelte Kennungen, geänderte Einheiten und Achsen,
//! ungültige Netze und veraltete Stände.
use super::super::netz::{kreuz, laenge, minus, zerlegen};
use super::super::obj::{Kennung, Marke};
use super::*;

fn klar(t: &[String], teil: &str) {
    assert!(
        t.iter().any(|z| z.contains(teil)),
        "„{teil}“ fehlt in {t:?}"
    );
}

#[test]
fn kennungen_lesen() {
    let k = Kennung::lesen("KV-0123abcd-007_Bank").unwrap();
    assert_eq!((k.abgabe.as_str(), k.marke), ("0123abcd", Marke::Teil(7)));
    assert!(!k.kopie);
    assert!(Kennung::lesen("KV-0123abcd-007_Bank.001").unwrap().kopie);
    assert_eq!(
        Kennung::lesen("KV-0123abcd-REF").unwrap().marke,
        Marke::Bezug
    );
    for falsch in [
        "",
        "Cube",
        "KV-0123ABCD-007",
        "KV-0123abcd-07",
        "KV-0123abcd-0071",
        "KV-0123abc-007",
        "KV-ü123abcd-007",
        "KV-0123abcd-REFERENZ",
    ] {
        assert!(Kennung::lesen(falsch).is_none(), "{falsch}");
    }
}

#[test]
fn verlorene_kennung_betrifft_nur_ein_teil() {
    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    // Name geändert, Material erhalten: weiter zugeordnet, mit Hinweis.
    let mut e = d.clone();
    e[1].name = "Neue Bank".into();
    let q = zurueck(&p, &e).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Unveraendert);
    klar(&q.zeilen[0].hinweise, "über das Material");
    // Name und Material verloren.
    for f in &mut e[1].flaechen {
        f.0 = "Holz".into();
    }
    let q = zurueck(&p, &e).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Fehlt);
    klar(&q.zeilen[0].hinweise, "fehlt in der Rückgabe");
    klar(&q.hinweise, "Neue Bank");
    assert_eq!(q.zeilen[1].stand, Stand::Unveraendert);
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    assert!(p.blender_ausfuehren(&v, Some(&q)).is_err());
    // Gar keine Kennung in der Datei.
    let nur = [e[1].clone()];
    assert!(zurueck(&p, &nur)
        .unwrap_err()
        .contains("keine KIONOV-Kennung"));
}

#[test]
fn doppelte_kennung_sperrt_das_teil() {
    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    let mut e = d.clone();
    let mut kopie = d[1].clone();
    kopie.name.push_str(".001");
    e.push(kopie.clone());
    let q = zurueck(&p, &e).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Gesperrt);
    klar(&q.zeilen[0].fehler, "2-mal");
    assert_eq!(q.zeilen[1].stand, Stand::Unveraendert);
    // Nur die Kopie ist übrig: eindeutig, aber mit Hinweis.
    let mut e = d.clone();
    e[1] = kopie;
    let q = zurueck(&p, &e).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Unveraendert);
    klar(&q.zeilen[0].hinweise, "umbenannt");
    // Zwei Bezugskörper sperren die ganze Datei.
    let mut e = d.clone();
    e.push(d[0].clone());
    let q = zurueck(&p, &e).unwrap();
    klar(&q.sperren, "2-mal");
    assert_eq!(q.anzahl(Stand::Gesperrt), 2);
}

#[test]
fn zusammengefuegte_objekte_werden_erkannt() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    let sockel = d.pop().unwrap();
    let ab = d[1].punkte.len();
    d[1].punkte.extend(sockel.punkte);
    d[1].flaechen.extend(
        sockel
            .flaechen
            .into_iter()
            .map(|(m, f)| (m, f.into_iter().map(|i| i + ab).collect())),
    );
    let q = zurueck(&p, &d).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Gesperrt);
    klar(&q.zeilen[0].fehler, "-002");
    assert_eq!(q.zeilen[1].stand, Stand::Fehlt);
}

fn umrechnen(d: &[Ding], f: impl Fn(V) -> V) -> Vec<Ding> {
    let mut d = d.to_vec();
    for p in d.iter_mut().flat_map(|o| &mut o.punkte) {
        *p = f(*p);
    }
    d
}

#[test]
fn einheit_achsen_und_spiegelung_werden_erkannt() {
    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    let faelle: [(&str, Vec<Ding>); 7] = [
        ("Millimetern statt", umrechnen(&d, |v| v.map(|n| n * 1000.))),
        ("Zentimetern statt", umrechnen(&d, |v| v.map(|n| n * 100.))),
        ("Zoll statt", umrechnen(&d, |v| v.map(|n| n / 0.0254))),
        (
            "Meter wurden als Millimeter",
            umrechnen(&d, |v| v.map(|n| n * 0.001)),
        ),
        // Voreinstellung vieler Programme: Y oben, −Z vorwärts.
        (
            "X liegt auf X, Y auf −Z, Z auf Y",
            umrechnen(&d, |[x, y, z]| [x, z, -y]),
        ),
        ("gespiegelt", umrechnen(&d, |[x, y, z]| [-x, y, z])),
        ("verschoben", umrechnen(&d, |[x, y, z]| [x + 0.01, y, z])),
    ];
    for (text, e) in &faelle {
        let q = zurueck(&p, e).unwrap();
        klar(&q.sperren, text);
        assert_eq!(q.anzahl(Stand::Gesperrt), 2, "{text}");
        assert!(q.zeilen.iter().all(|z| z.netz.is_none()));
        let v = Vorgang::Uebernehmen { teile: vec![1] };
        assert!(p.blender_ausfuehren(&v, Some(&q)).is_err());
    }
    // Ungleich skaliert und verzogen.
    let q = zurueck(&p, &umrechnen(&d, |[x, y, z]| [x, y, z * 1.5])).unwrap();
    klar(&q.sperren, "ungleich skaliert");
    let q = zurueck(&p, &umrechnen(&d, |[x, y, z]| [x + 0.2 * y, y, z])).unwrap();
    klar(&q.sperren, "Bezugskörper wurde verändert");
}

#[test]
fn ohne_bezugskoerper_zaehlen_unveraenderte_punkte() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    d.remove(0);
    heben(&mut d[0], 0.5);
    let q = zurueck(&p, &d).unwrap();
    assert!(q.sperren.is_empty(), "{:?}", q.sperren);
    klar(&q.hinweise, "Bezugskörper fehlt");
    assert_eq!(q.zeilen[0].stand, Stand::Geaendert);
    // Ohne Bezugskörper und mit anderer Einheit fehlt jeder Nachweis.
    let q = zurueck(&p, &umrechnen(&d, |v| v.map(|n| n * 1000.))).unwrap();
    klar(&q.sperren, "nicht belegt");
    assert_eq!(q.anzahl(Stand::Gesperrt), 2);
}

#[test]
fn ungueltige_netze_werden_gesperrt() {
    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    let fall = |f: &dyn Fn(&mut Ding)| {
        let mut e = d.clone();
        f(&mut e[1]);
        let q = zurueck(&p, &e).unwrap();
        assert_eq!(q.zeilen[0].stand, Stand::Gesperrt, "{:?}", q.zeilen[0]);
        assert_eq!(q.zeilen[1].stand, Stand::Unveraendert);
        q.zeilen[0].fehler.clone()
    };
    // Ein fehlendes Dreieck öffnet genau drei Kanten.
    klar(&fall(&|o| drop(o.flaechen.pop())), "offen, 3 Randkanten");
    klar(
        &fall(&|o| o.flaechen.push(o.flaechen[0].clone())),
        "liegen doppelt",
    );
    klar(
        &fall(&|o| o.flaechen[0].1.reverse()),
        "An 3 Kanten wechselt die Flächenrichtung",
    );
    klar(
        &fall(&|o| o.flaechen.iter_mut().for_each(|f| f.1.reverse())),
        "zeigen nach innen",
    );
    // Zwei Ecken einer Kante fallen zusammen.
    klar(
        &fall(&|o| {
            let (a, b) = (o.flaechen[0].1[0], o.flaechen[0].1[1]);
            o.punkte[a] = o.punkte[b];
        }),
        "keine Fläche",
    );
    klar(&fall(&|o| o.flaechen.clear()), "Netz ist leer");
}

/// Vier- und Vielecke sowie eine andere Punktfolge sind gültige Rückgaben.
#[test]
fn vielecke_und_andere_punktfolge() {
    // L-Form mit einem Punkt mitten auf der Unterkante. 4 · 2 + 2 · 2 = 12 m².
    let q = [
        [0., 0.],
        [2., 0.],
        [4., 0.],
        [4., 2.],
        [2., 2.],
        [2., 4.],
        [0., 4.],
    ]
    .map(|[x, y]| [x, y, 1.]);
    let ring = (0..7).collect::<Vec<u32>>();
    let f = zerlegen(&q, &ring).unwrap();
    assert_eq!(f.len(), 5);
    let mut summe = 0.;
    for t in &f {
        let [a, b, c] = t.map(|i| q[i as usize]);
        let n = kreuz(minus(b, a), minus(c, a));
        assert!(n[2] > 0., "Umlaufsinn");
        summe += laenge(n) * 0.5;
    }
    nah(summe, 12., 1e-12);
    // Entartet oder mit wiederholter Ecke.
    assert!(zerlegen(&q, &[0, 1, 2, 1]).is_none());
    let linie = [[0.; 3], [1., 0., 0.], [2., 0., 0.], [3., 0., 0.]];
    assert!(zerlegen(&linie, &[0, 1, 2, 3]).is_none());

    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    let mut e = d.clone();
    let n = e[1].punkte.len();
    e[1].punkte.reverse();
    for f in &mut e[1].flaechen {
        for i in &mut f.1 {
            *i = n - 1 - *i;
        }
    }
    let q = zurueck(&p, &e).unwrap();
    assert_eq!(q.zeilen[0].stand, Stand::Unveraendert, "{:?}", q.zeilen[0]);
    klar(&q.zeilen[0].hinweise, "Punktreihenfolge");

    // Das obere Rechteck als ein Viereck, Umlaufsinn von oben gesehen.
    let mut e = d.clone();
    let o = &mut e[1];
    let hoch = o.punkte.iter().fold(f64::MIN, |m, p| m.max(p[2]));
    let oben = |i: usize| o.punkte[i][2] == hoch;
    let material = o.flaechen[0].0.clone();
    let mut ecken = (0..o.punkte.len())
        .filter(|&i| oben(i))
        .collect::<Vec<usize>>();
    assert_eq!(ecken.len(), 4);
    let mitte: [f64; 2] = [0, 1].map(|k| ecken.iter().map(|&i| o.punkte[i][k]).sum::<f64>() * 0.25);
    let winkel = |i: usize| (o.punkte[i][1] - mitte[1]).atan2(o.punkte[i][0] - mitte[0]);
    ecken.sort_by(|a, b| winkel(*a).total_cmp(&winkel(*b)));
    let mut flaechen = o.flaechen.clone();
    flaechen.retain(|f| !f.1.iter().all(|&i| oben(i)));
    assert_eq!(flaechen.len(), o.flaechen.len() - 2);
    flaechen.push((material, ecken));
    o.flaechen = flaechen;
    let q = zurueck(&p, &e).unwrap();
    let z = &q.zeilen[0];
    assert!(z.fehler.is_empty(), "{:?}", z.fehler);
    nah(z.nachher.unwrap().volumen, 8., 1e-9);
}

#[test]
fn fremde_abgabe_und_veralteter_stand() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.5);
    let andere = projekt();
    assert!(zurueck(&andere, &d).unwrap_err().contains("gehört nicht"));
    // Eine zweite Abgabe in derselben Datei.
    let mut gemischt = d.clone();
    gemischt[2].name = "KV-00000000-002_Sockel".into();
    assert!(zurueck(&p, &gemischt)
        .unwrap_err()
        .contains("mehrere Abgaben"));

    let q = zurueck(&p, &d).unwrap();
    let mut b = p.book.clone();
    b.solids.0.get_mut(BANK).unwrap().form.motion = Motion::Extrude {
        height: 1.2,
        offset: Point::new(0., 0.),
    };
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    let e = p.blender_ausfuehren(&v, Some(&q)).unwrap_err();
    assert!(e.contains("seit der Prüfung geändert"), "{e}");
    // Neu geprüft: möglich, mit Hinweis auf das geänderte Original.
    let q = zurueck(&p, &d).unwrap();
    klar(&q.zeilen[0].hinweise, "Original wurde seit der Abgabe");
    assert!(q.zeilen[1].hinweise.is_empty());
    p.blender_ausfuehren(&v, Some(&q)).unwrap();
}

#[test]
fn projektdaten_werden_vollstaendig_geprueft() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d).unwrap();
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    p.blender_ausfuehren(&v, Some(&q)).unwrap();
    let gut = p.book.blender.clone();
    gut.pruefe().unwrap();
    let faelle: [&dyn Fn(&mut Austausch); 7] = [
        &|a| a.varianten.push(a.varianten[0].clone()),
        &|a| a.abgaben.push(a.abgaben[0].clone()),
        &|a| a.abgaben.clear(),
        &|a| a.varianten[0].quelle = Quelle::Freiform,
        &|a| a.varianten[0].netz.flaechen[0][0] = 9999,
        &|a| a.varianten[0].netz.punkte[0][0] = f64::NAN,
        &|a| a.abgaben[0].teile[1].nr = 1,
    ];
    for (i, f) in faelle.iter().enumerate() {
        let mut a = gut.clone();
        f(&mut a);
        assert!(a.pruefe().is_err(), "Fall {i}");
        let mut b = p.book.clone();
        b.blender = a;
        assert!(p.try_commit_all(p.doc.clone(), b, false).is_err());
        assert_eq!(p.book.blender, gut);
    }
}
