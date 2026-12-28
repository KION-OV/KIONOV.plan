//! BIM-13 · Fenster im Giebel, Innenwände unter First und Kehle und die
//! Fläche der Satteldachgaube. Die Sollwerte sind von Hand gerechnet.
use super::flaechen::{hoehe, innen};
use super::giebel::{self, Giebelart, Giebeloeffnung, STURZ};
use super::wand::{dreiecke, koepfe, schnitt, Wandkopf};
use super::wandtest::{dach, geschlossen, near, plan, rechteck};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::kern::{Item, Kind as ItemKind};
use serde_json::json;

fn t35() -> f64 {
    35f64.to_radians().tan()
}
/// Rechteckhaus unter einem Satteldach mit 35°. Wand 4 ist der Westgiebel
/// und läuft von (0 | 6) nach (0 | 0). Der First liegt über ihrer Mitte.
fn giebelhaus() -> (Plan, Dach, f64) {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Pt::new(5., 3.), Form::Sattel, TYPEN[0].key);
    let krone = wand::auflager(&p.doc, &p.book, 0);
    (p, d, krone)
}
/// Fenster 1,00 × 1,00 m unter dem First, 50 cm über der Wandkrone.
fn fenster(d: &Dach, krone: f64) -> Giebeloeffnung {
    Giebeloeffnung {
        id: String::new(),
        dach: d.id.clone(),
        wand: 4,
        name: String::new(),
        art: Giebelart::Fenster,
        mitte: 3.,
        unten: krone + 0.5,
        breite: 1.,
        hoehe: 1.,
        sturz: STURZ,
    }
}
fn setzen(p: &mut Plan, o: Giebeloeffnung) -> Result<String, String> {
    p.dach_setzen(Aenderung::Giebel { dach: o.dach.clone(), oeffnung: o })
}
fn kopf(p: &Plan, wand: u32) -> Wandkopf {
    koepfe(&p.doc, &p.book).into_iter().find(|k| k.wand == wand).unwrap()
}

#[test]
fn giebelflaeche_mit_fenster_stimmt_mit_der_handrechnung() {
    let (mut p, d, krone) = giebelhaus();
    let ohne = p.book.clone();
    // Außen 6,36 m breit, Gehrung an beiden Enden. In der Tiefe q steht über
    // der Krone tan 35° · (3,18² − q²). Über 36 cm Wanddicke gemittelt:
    let brutto = t35() * (3.18 * 3.18 - 0.36 * 0.36 / 3.);
    let (a, ab) = kopf(&p, 4).flaechen();
    near(a, brutto, 0.0005 * 6. + 1e-3);
    assert_eq!(ab, 0.);
    let schritte = p.back.len();
    let s = setzen(&mut p, fenster(&d, krone)).unwrap();
    assert!(s.contains("Giebelfenster 1") && s.contains("1,00 × 1,00 m"), "{s}");
    assert_eq!(p.back.len(), schritte + 1, "Ein Schritt im Verlauf");
    let k = kopf(&p, 4);
    let (b, ab) = k.flaechen();
    near(b, a, 1e-9);
    near(ab, 1., 1e-9);
    near(k.volumen(), 0.36 * (a - 1.), 1e-9);
    assert!(geschlossen(&k), "Der Giebel bleibt ein geschlossener Körper");
    // Das Netz hat denselben Inhalt wie die Körper.
    let netz: f64 = dreiecke(&k.huelle, 0., [0; 3])
        .iter()
        .map(|f| {
            let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.
        })
        .sum();
    near(netz.abs(), k.volumen(), 1e-6);
    // Jede Schicht verliert dieselbe Fläche.
    near(k.teile.iter().map(|t| t.volumen()).sum(), k.volumen(), 1e-6);
    // Im Schnitt durch die Fenstermitte bleiben Brüstung und Sturz stehen.
    let mitte = |k: &Wandkopf| -> f64 {
        k.huelle
            .iter()
            .flat_map(|t| schnitt(t, Pt::new(-1., 2.9), Pt::new(1., 2.9)))
            .filter(|s| s.0 < 1. && s.1 > 1.)
            .map(|s| 0.5 * (s.3 + s.4) - s.2)
            .sum()
    };
    near(mitte(&k), (2.9 + 0.18) * t35() - 1., 2e-3);
    // Rahmen und Glas füllen die Öffnung ohne die Fuge und ragen nicht vor.
    let teile = &k.fenster[0].teile;
    assert!(teile.iter().any(|t| t.1) && teile.iter().any(|t| !t.1));
    for (t, _) in teile {
        assert!(t.unten >= krone + 0.5 - 1e-9 && t.oben.c <= krone + 1.5 + 1e-9);
        assert!(t.ring.iter().all(|q| q.x.abs() <= 0.18 + 1e-9 && (2.5 - 1e-9..=3.5 + 1e-9).contains(&q.y)));
    }
    // Strg+Z stellt den Stand her. Ohne Eintrag bleibt die Datei gleich.
    p.history(false);
    assert_eq!(p.book, ohne);
    let text = serde_json::to_string(&p.book.volumes).unwrap();
    // „giebel“ ist auch eine Kantenart, deshalb zählt hier das Feld.
    assert!(!text.contains("\"giebel\":") && !text.contains("\"innenwaende\":"));
    p.history(true);
    let id = giebel::alle(&p.book)[0].id.clone();
    let text = serde_json::to_string(&p.book.volumes).unwrap();
    assert_eq!(serde_json::from_str::<crate::baukoerper::Volumes>(&text).unwrap(), p.book.volumes);
    p.dach_setzen(Aenderung::GiebelEntfernen { dach: d.id, id }).unwrap();
    assert_eq!(p.book.volumes, ohne.volumes);
}

#[test]
fn mengen_ifc_ansicht_und_3d_zeigen_dieselbe_oeffnung() {
    for haus in [false, true] {
        let mut p = plan(rechteck(), haus);
        let d = dach(&mut p, Pt::new(5., 3.), Form::Sattel, TYPEN[0].key);
        let krone = wand::auflager(&p.doc, &p.book, 0);
        let ohne = p.book.clone();
        setzen(&mut p, fenster(&d, krone)).unwrap();
        // Mengenliste: 1,00 m² Abzug am Giebel und eine Zeile bei den Öffnungen.
        let zeilen = |b: &Book, was: &str| -> Vec<Vec<String>> {
            let t = crate::mengen::tables(&p.doc, b, &b.meta);
            t.iter().flat_map(|t| t.rows.clone()).filter(|r| r.iter().any(|c| c.contains(was))).collect()
        };
        assert!(zeilen(&ohne, "Giebelfenster").is_empty());
        let z = zeilen(&p.book, "Giebelfenster 1");
        assert_eq!(z.len(), 1);
        assert_eq!(z[0][2], "W-04");
        let abzug = |b: &Book| -> f64 {
            crate::schichten::mengen(&p.doc, b).iter().filter(|m| m.wall == 4).map(|m| m.volume).sum()
        };
        near(abzug(&ohne) - abzug(&p.book), 0.36, 1e-6);
        let [_, vorher, ab0] = crate::mengen::totals(&p.doc, &ohne, &p.book.meta, 3);
        let [_, nachher, ab1] = crate::mengen::totals(&p.doc, &p.book, &p.book.meta, 3);
        assert_ne!((vorher, ab0), (nachher, ab1));
        // IFC: eine Öffnung mit Fenster im Wandkopf.
        let ifc = |b: &Book| crate::ifc::write(&p.doc, b, &b.meta).unwrap();
        let (alt, neu) = (ifc(&ohne), ifc(&p.book));
        for art in ["IFCOPENINGELEMENT(", "IFCRELVOIDSELEMENT(", "IFCWINDOW(", "IFCRELFILLSELEMENT("] {
            assert_eq!(neu.matches(art).count(), alt.matches(art).count() + 1, "{art}");
        }
        assert!(neu.contains("'Giebelfenster 1'"));
        // Ansicht von der Seite: beide Giebel, in einem das Fenster.
        let z0 = wand::hoehe_von(&p.book, 0);
        let a = giebel_ansicht(&p.doc, &p.book, |q| (q.y, -q.x));
        assert_eq!(a.len(), 2);
        // Der Westgiebel reicht bis zur Außenkante der 36 cm dicken Wände.
        let [links, rechts, unten] = a.iter().find(|t| t.wand == (0, 4)).unwrap().umfang();
        near(links, -0.18, 1e-9);
        near(rechts, 6.18, 1e-9);
        near(unten, z0 + krone, 1e-9);
        let o: Vec<_> = a.iter().flat_map(|t| &t.oeffnungen).collect();
        assert_eq!(o.len(), 1);
        let ([u, v], fenster) = o[0];
        assert!(*fenster);
        near(u[0].min(v[0]), 2.5, 1e-9);
        near(u[0].max(v[0]), 3.5, 1e-9);
        near(u[1], z0 + krone + 0.5, 1e-9);
        near(v[1], z0 + krone + 1.5, 1e-9);
        // 3D: von Westen ist das Fenster zu sehen, von Osten nicht.
        let bild = |b: &Book, yaw: f32| crate::raum::gebaeude(&p.doc, b, None, yaw, 0.2, 320, 240, 0., true).pixels;
        assert!(bild(&p.book, -1.2) != bild(&ohne, -1.2), "Fenster fehlt in 3D");
        assert!(bild(&p.book, 1.2) == bild(&ohne, 1.2), "Fenster scheint durch das Haus");
    }
}

#[test]
fn oeffnung_muss_mit_sturz_im_giebel_liegen() {
    let (mut p, d, krone) = giebelhaus();
    let vorher = p.book.clone();
    let mut ablehnen = |o: Giebeloeffnung, grund: &str| {
        let e = setzen(&mut p, o).unwrap_err();
        assert!(e.contains(grund), "{grund}: {e}");
        assert_eq!(p.book, vorher, "Eine abgelehnte Öffnung ändert nichts");
    };
    let gut = fenster(&d, krone);
    // 50 cm neben dem First liegt die Dachunterseite 2,68 m · tan 35° =
    // 1,877 m über der Krone. 0,70 + 1,00 + 0,20 m sind 2,4 cm zu viel.
    ablehnen(Giebeloeffnung { unten: krone + 0.7, ..gut.clone() }, "fehlen 3 cm");
    ablehnen(Giebeloeffnung { unten: krone - 0.3, ..gut.clone() }, "beginnt erst bei");
    ablehnen(Giebeloeffnung { mitte: 6.1, breite: 0.4, hoehe: 0.2, unten: krone, ..gut.clone() }, "seitlich");
    ablehnen(Giebeloeffnung { wand: 99, ..gut.clone() }, "keinen Giebel");
    ablehnen(Giebeloeffnung { breite: 0.1, ..gut.clone() }, "Breite");
    // Ohne Sturz passt dieselbe Öffnung.
    p.dach_pruefen(Aenderung::Giebel { dach: d.id.clone(), oeffnung: Giebeloeffnung { unten: krone + 0.7, sturz: 0., ..gut.clone() } })
        .unwrap();
    setzen(&mut p, gut.clone()).unwrap();
    let e = setzen(&mut p, Giebeloeffnung { mitte: 3.6, breite: 0.4, hoehe: 0.4, ..gut.clone() }).unwrap_err();
    assert!(e.contains("überschneidet „Giebelfenster 1“"), "{e}");
    // Daneben ist Platz. Die Nummer zählt weiter.
    let s = setzen(&mut p, Giebeloeffnung { mitte: 3.8, breite: 0.4, hoehe: 0.4, ..gut }).unwrap();
    assert!(s.contains("Giebelfenster 2"), "{s}");
    assert!(geschlossen(&kopf(&p, 4)));
    near(kopf(&p, 4).flaechen().1, 1.16, 1e-9);
    // Ein flacheres Dach ließe dem Fenster keinen Platz.
    let stand = p.book.clone();
    let e = p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 25. }).unwrap_err();
    assert!(e.contains("Giebelfenster 1") && e.contains("fehlen"), "{e}");
    let e = p.dach_setzen(Aenderung::Waende { dach: d.id.clone(), an: false }).unwrap_err();
    assert!(e.contains("Giebelfenster"), "{e}");
    assert_eq!(p.book, stand);
    p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 45. }).unwrap();
}

#[test]
fn geloeschte_wand_und_geloeschtes_dach_nehmen_die_oeffnung_mit() {
    let (mut p, d, krone) = giebelhaus();
    setzen(&mut p, fenster(&d, krone)).unwrap();
    let vorher = p.book.clone();
    let mut doc = p.doc.clone();
    doc.items.retain(|w| w.id != 4);
    p.try_commit_all(doc, p.book.clone(), false).unwrap();
    assert!(giebel::alle(&p.book).is_empty());
    p.history(false);
    assert_eq!(p.book, vorher);
    p.dach_setzen(Aenderung::Loeschen { dach: d.id }).unwrap();
    assert!(p.book.volumes.fit.is_none());
}

#[test]
fn vorschlag_findet_platz_am_klick_und_sonst_unter_dem_first() {
    let (mut p, _, _) = giebelhaus();
    // Klick 1 m neben dem First. Am Rand eines 1 m breiten Fensters liegt
    // das Dach dort nur 1,68 m · tan 35° = 1,18 m über der Krone. Mit Sturz
    // sind 1,20 m nötig, also rückt das Fenster unter den First.
    let o = giebel::vorschlag(&p.doc, &p.book, 4, Pt::new(0., 2.)).unwrap();
    assert_eq!((o.mitte, o.breite, o.hoehe), (3., 1., 1.));
    setzen(&mut p, o).unwrap();
    // Der First ist belegt. Am Klick passen 0,80 × 0,80 m.
    let o = giebel::vorschlag(&p.doc, &p.book, 4, Pt::new(0., 2.)).unwrap();
    assert_eq!((o.mitte, o.breite, o.hoehe), (4., 0.8, 0.8));
    setzen(&mut p, o).unwrap();
    assert_eq!(giebel::alle(&p.book).len(), 2);
    // Die Traufwand steht nur 36 cm · tan 35° = 25 cm über der Krone.
    assert!(giebel::vorschlag(&p.doc, &p.book, 1, Pt::new(5., 0.)).is_none());
}

#[test]
fn innenwand_unter_dem_first_reicht_bis_zur_dachunterseite() {
    let mut doc = rechteck();
    let innenwand = |id: u32, a: Pt, b: Pt| Item { id, kind: ItemKind::Wall, a, b, thick: 0.12, ..Item::default() };
    doc.items.push(innenwand(5, Pt::new(5., 0.), Pt::new(5., 6.)));
    // Steht ganz unter der Südfläche und behält den Anschluss aus BIM-10.
    doc.items.push(innenwand(6, Pt::new(5., 4.6), Pt::new(10., 4.6)));
    let mut p = plan(doc, false);
    let d = dach(&mut p, Pt::new(2., 2.), Form::Sattel, TYPEN[0].key);
    assert_eq!(koepfe(&p.doc, &p.book).len(), 4, "Ohne Auftrag führt das Dach nur die Außenwände");
    let vorher = p.book.clone();
    let schritte = p.back.len();
    let s = p.dach_waende_fuehren(&d.id).unwrap();
    assert!(s.contains("4 Außenwände") && s.contains("2 Innenwände") && s.contains("#5, #6"), "{s}");
    assert!(!s.contains("Nicht angeschlossen"), "{s}");
    assert_eq!(p.back.len(), schritte + 1);
    let k = kopf(&p, 5);
    assert!(k.innen && geschlossen(&k));
    assert!(p.book.volumes.forms.0.get(&5).is_none_or(|f| f.head.is_none()));
    assert!(p.book.volumes.forms.0[&6].head.is_some());
    // Zwischen den Innenseiten der Außenwände, 36 cm bis 3,18 m von der
    // Traufflucht: 2 · ∫ tan 35° · y dy = tan 35° · (3,18² − 0,36²).
    let soll = t35() * (3.18 * 3.18 - 0.36 * 0.36);
    near(k.flaechen().0, soll, 0.0005 * 5.7 + 1e-3);
    // Wandmenge und Schichten folgen.
    let summe = |b: &Book| crate::schichten::mengen(&p.doc, b).iter().filter(|m| m.wall == 5).map(|m| m.volume).sum::<f64>();
    near(summe(&p.book) - summe(&vorher), 0.12 * soll, 1e-3);
    // Öffnungen über der Krone gibt es nur in Außenwänden.
    assert!(giebel::vorschlag(&p.doc, &p.book, 5, Pt::new(5., 3.)).is_none());
    // Ein zweiter Aufruf ändert nichts, eine andere Neigung wirkt sofort.
    let stand = p.book.clone();
    assert!(p.dach_waende_fuehren(&d.id).unwrap().starts_with("Keine Änderung"));
    assert_eq!(p.book, stand);
    p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 45. }).unwrap();
    near(kopf(&p, 5).flaechen().0, 3.18 * 3.18 - 0.36 * 0.36, 0.0005 * 5.7 + 1e-3);
    p.history(false);
    p.history(false);
    assert_eq!(p.book, vorher);
}

#[test]
fn innenwaende_unter_grat_und_kehle_im_l_haus() {
    for (form, haus) in [Form::Sattel, Form::Walm, Form::Kombiniert].into_iter().flat_map(|f| [(f, false), (f, true)]) {
        let mut p = plan(crate::beispiel::haus(), haus);
        let d = dach(&mut p, Pt::new(4., 4.), form, TYPEN[0].key);
        let s = p.dach_waende_fuehren(&d.id).unwrap();
        assert!(!s.contains("Nicht angeschlossen"), "{form:?} {haus}: {s}");
        let f = d.flaechen().unwrap();
        let dicke = d.dachtyp().dicke() / d.neigung().to_radians().cos();
        let start = wand::auflager(&p.doc, &p.book, 0);
        let alle = koepfe(&p.doc, &p.book);
        for w in 7..=12 {
            let am_dach = p.book.volumes.forms.0.get(&w).is_some_and(|f| f.head.is_some());
            let k = alle.iter().find(|k| k.wand == w);
            assert!(am_dach != k.is_some(), "{form:?} {haus}: Wand {w} ist genau einmal angeschlossen");
            let Some(k) = k else { continue };
            assert!(k.innen && geschlossen(k), "{form:?} {haus} Wand {w}");
            near(k.teile.iter().map(|t| t.volumen()).sum(), k.volumen(), 1e-5);
            // Ein Raster mit 5 mm liest die Höhe direkt aus den Dachflächen.
            // Die krummen Versätze halten die Punkte von First, Grat und
            // Kehle fern, auch auf den Diagonalen.
            let (lo, hi) = k.huelle.iter().flat_map(|t| &t.ring).fold((Pt::new(99., 99.), Pt::new(-99., -99.)), |(l, h), q| {
                (Pt::new(l.x.min(q.x), l.y.min(q.y)), Pt::new(h.x.max(q.x), h.y.max(q.y)))
            });
            let schritt = 0.005;
            let mut soll = 0.;
            for i in 0..((hi.x - lo.x) / schritt).ceil() as usize {
                for j in 0..((hi.y - lo.y) / schritt).ceil() as usize {
                    let q = Pt::new(lo.x + (i as f64 + 0.4713) * schritt, lo.y + (j as f64 + 0.5921) * schritt);
                    if k.huelle.iter().any(|t| innen(&t.ring, q)) {
                        soll += (hoehe(&f, q).unwrap() - dicke - start).max(0.) * schritt * schritt;
                    }
                }
            }
            near(k.volumen(), soll, 0.01 * soll.max(0.1));
        }
    }
}

/// Hinter den Kehlen der Satteldachgaube bleibt Hauptdach stehen.
#[test]
fn nettodachflaeche_mit_satteldachgaube() {
    let (mut p, d, _) = giebelhaus();
    let gaube = Gaube {
        id: String::new(),
        art: Gaubenart::Sattel,
        teil: 0,
        kante: 0,
        mitte: 5.,
        abstand: 0.4,
        breite: 1.8,
        hoehe: 0.6,
        neigung: 30.,
    };
    let brutto = d.mengen().unwrap().dach;
    p.dach_setzen(Aenderung::Gaube { dach: d.id.clone(), gaube }).unwrap();
    let d = daecher(&p.book)[0].clone();
    let m = d.mengen().unwrap();
    // First der Gaube 0,60 + 0,90 · tan 30° über dem Dach an der Front. In
    // der Tiefe ergibt das 1,59898 m, die Gaubentraufe endet nach 0,85689 m.
    // Aus dem Rechteck 1,80 × 1,59898 m bleiben zwei Dreiecke mit zusammen
    // ½ · 1,80 · 0,74209 m Hauptdach stehen.
    let cos = 35f64.to_radians().cos();
    let tief = (0.6 + 0.9 * 30f64.to_radians().tan()) / t35();
    let hinten = tief - 0.6 / t35();
    near(tief, 1.59898, 1e-5);
    near(hinten, 0.74209, 1e-5);
    let soll = (1.8 * tief - 0.5 * 1.8 * hinten) / cos;
    near(m.abzug, soll, 1e-6);
    near(m.dach, brutto - soll, 1e-6);
    // Dachkörper und Mengenliste nennen dieselbe Fläche.
    let koerper: f64 = p.book.volumes.bodies.iter().map(|v| v.gross() - abzug(&p.book, v)).sum();
    near(koerper, m.dach, 1e-6);
    // Die Schleppgaube hat keine Restfläche.
    let mut g = d.gauben[0].clone();
    g.art = Gaubenart::Schlepp;
    g.neigung = 10.;
    assert_eq!(g.rest(&d).unwrap(), 0.);
}

#[test]
fn agent_setzt_fenster_und_fuehrt_waende() {
    let mut p = plan(crate::beispiel::haus(), true);
    let d = dach(&mut p, Pt::new(4., 4.), Form::Sattel, TYPEN[0].key);
    // Wand 5 trägt den Südgiebel des Haupthauses. Sie läuft von (12 | 8) nach
    // (0 | 8), der First liegt bei x = 4.
    let krone = wand::auflager(&p.doc, &p.book, 0);
    let stand = |p: &Plan| p.book.volumes.clone();
    let neu = |dach: &str| {
        json!({"vorgang": "giebelfenster", "dach": dach, "wand": 5, "id": "neu", "mitte": 8, "unten": krone + 0.8,
            "breite": 1.2, "hoehe": 1.0})
    };
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: neu(&d.id), unbekannt: neu("fehlt"), stand });
    assert_eq!(v.betroffen, ["Dach 1", "Wand #5"]);
    assert!(v.unsicher[0].contains("0,20 m angenommen"), "{v:?}");
    assert!(v.aenderungen.iter().any(|z| z.titel == "Giebelfenster 1"), "{v:?}");
    let mut luecke = neu(&d.id);
    luecke.as_object_mut().unwrap().remove("hoehe");
    operation(&mut p, &FACHAUFTRAG, &neu(&d.id), Some((luecke, "Höhe der Öffnung")), stand);
    let fuehren = json!({"vorgang": "waende_fuehren", "dach": d.id});
    let v = operation(&mut p, &FACHAUFTRAG, &fuehren, None, stand);
    assert!(v.aenderungen.iter().any(|z| z.titel.starts_with("Innenwand #7")), "{v:?}");
    // Hand und Agent kommen zum selben Stand.
    let vorher = p.book.clone();
    p.dach_waende_fuehren(&d.id).unwrap();
    let hand = p.book.volumes.clone();
    p.history(false);
    assert_eq!(p.book, vorher);
    (FACHAUFTRAG.ausfuehren)(&mut p, &fuehren.to_string()).unwrap();
    assert_eq!(p.book.volumes, hand);
    // Ändern und Entfernen über die Kennung.
    (FACHAUFTRAG.ausfuehren)(&mut p, &neu(&d.id).to_string()).unwrap();
    let id = giebel::alle(&p.book)[0].id.clone();
    let breiter = json!({"vorgang": "giebelfenster", "dach": d.id, "wand": 5, "id": id, "breite": 0.8});
    let v = operation(&mut p, &FACHAUFTRAG, &breiter, None, stand);
    assert!(v.aenderungen.iter().any(|z| z.vorher.is_some() && z.nachher.as_ref().is_some_and(|t| t.contains("0,80"))), "{v:?}");
    operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "giebel_entfernen", "dach": d.id, "id": id}), None, stand);
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains(&id) && auszug.contains("Dach 1"), "{auszug}");
}
