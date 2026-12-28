//! BIM-36 · Abnahme des Tonnendachs als Kreisbogen. Grundriss 10 × 8 m, an der
//! Traufe 53,1301°, also Radius 5 m und Stich 2 m. Die Sollwerte sind von Hand
//! gerechnet, siehe Plan-Rust/Test/BIM-36/Tonnendach.md und Gegenpruefung.py.
use super::flaechen::{linien, Art};
use super::formtest::{erstes, fenster, form, projekt, pt, tonnendach, wieder_geoeffnet, T};
use super::tonne::{dachflaechen, ganzes, netz, stuecke, FEIN};
use super::wandtest::{near, plan};
use super::*;
use crate::app::Plan;
use crate::baukoerper::Face;
use crate::dacheinbau::{auswerten, koerper, Farbe, Vorgang};
use crate::ifc_schema::Schema;

const FLAECHE: f64 = 92.729_522;
const INHALT: f64 = 111.823_805;
/// Dachfenster 780 × 1400 mm, Mitte 2,030041 m hinter der Traufe.
const OEFFNUNG: f64 = 1.097_638;

fn art(d: &Dach, art: Art) -> f64 {
    d.mengen().unwrap().linien.iter().find(|l| l.0 == art).map_or(0., |l| l.1)
}
/// Höhe über der Traufe auf dem Kreis um (4 | −3) mit 5 m Radius.
fn kreis(y: f64) -> f64 {
    (25. - (y - 4.).powi(2)).sqrt() - 3.
}
fn mit_fenster() -> Plan {
    let mut p = projekt(tonnendach());
    let einbau = fenster(&erstes(&p).id);
    p.dacheinbau_setzen(&[Vorgang::Setzen { einbau }]).unwrap();
    p
}
/// Zeilen der Bauteilmengen zum Dach: Name, Brutto, Abzug, Netto, Volumen.
fn mengenzeilen(p: &Plan) -> Vec<(String, [f64; 4])> {
    let zahl = |t: &String| t.replace(',', ".").parse::<f64>().unwrap();
    let t = &crate::mengen::tables(&p.doc, &p.book, &p.book.meta)[1];
    let dach = t.rows.iter().filter(|r| r[1].contains("Dach 1"));
    dach.map(|r| (r[1].clone(), [4, 5, 6, 7].map(|i| zahl(&r[i])))).collect()
}

#[test]
fn masse_kommen_aus_dem_kreis() {
    let d = tonnendach();
    let m = d.mengen().unwrap();
    near(m.dach, FLAECHE, 1e-5);
    near(m.inhalt, INHALT, 1e-5);
    near(m.first, 2., 1e-9);
    near(m.schichten[0].1, FLAECHE, 1e-5);
    // Zwei Giebel mit je 2 · 5 · arcsin 0,8.
    near(art(&d, Art::Ortgang), 18.545_904, 1e-5);
    near(art(&d, Art::First), 10., 1e-6);
    near(art(&d, Art::Traufe), 20., 1e-6);
    assert_eq!(d.masszeile().unwrap(), "Radius 5,00 m, Stich 2,00 m");
    near(d.traufneigung(), 0.8f64.asin().to_degrees(), 1e-9);

    // 45° an der Traufe: Radius 4 · √2, Winkel über dem ganzen Bogen 90°.
    let m = form(Form::Tonne, 45., Formmasse::default()).mengen().unwrap();
    near(m.dach, 88.857_659, 1e-5);
    near(m.inhalt, 91.327_412, 1e-5);
    near(m.first, 1.656_854, 1e-6);

    // Der Überstand läuft geradeaus weiter: 11 · (9,272952 + 2 · 0,5 / 0,6).
    let d = Dach { ueberstand: 0.5, ..tonnendach() };
    let m = d.mengen().unwrap();
    near(m.grund, 99., 1e-6);
    near(m.dach, 120.335_807, 1e-5);
    near(m.inhalt, INHALT, 1e-5);
    near(art(&d, Art::Ortgang), 21.879_238, 1e-5);
    assert_eq!(d.flaechen().unwrap().len(), 16, "Der Überstand ist keine eigene Dachfläche");
}

/// Das ganze Dach ist an jeder Stelle so groß wie die Summe seiner Teile, auch
/// wenn sie schräg geschnitten sind.
#[test]
fn schraege_stuecke_zaehlen_genau() {
    let d = tonnendach();
    let ganz = vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)];
    near(tonne::hautflaeche(&d, &ganz).unwrap(), FLAECHE, 1e-6);
    let haelften = [vec![pt(0., 0.), pt(10., 0.), pt(10., 8.)], vec![pt(0., 0.), pt(10., 8.), pt(0., 8.)]];
    for h in &haelften {
        near(tonne::hautflaeche(&d, h).unwrap(), FLAECHE / 2., 1e-6);
    }
    // Schräges Viereck gegen ein Raster aus Mittelpunkten.
    let v = vec![pt(1., 1.), pt(6., 2.), pt(5., 7.), pt(2., 5.)];
    let mut raster = 0.;
    for i in 0..1000 {
        for j in 0..800 {
            let q = pt((i as f64 + 0.5) * 0.01, (j as f64 + 0.5) * 0.01);
            if innen(&v, q) {
                raster += 5. / (kreis(q.y) + 3.) * 1e-4;
            }
        }
    }
    near(tonne::hautflaeche(&d, &v).unwrap(), raster, 0.01);
}

/// Gezeichnet wird in 64 Sehnen, deren Ecken auf dem Kreis liegen.
#[test]
fn sehnen_liegen_auf_dem_kreis() {
    let d = tonnendach();
    let s = stuecke(&d, &d.flaechen().unwrap()).unwrap();
    assert_eq!(s.len(), 16 * FEIN);
    let dicke = d.dachtyp().dicke();
    for (s, p) in s.iter().flat_map(|s| s.ring.iter().map(move |p| (s, *p))) {
        near(s.oben.at(p), T + kreis(p.y), 1e-9);
        // Lotrecht unter der Dachhaut um Dicke / cos der Neigung.
        near(s.unten.at(p), T + kreis(p.y) - dicke * 5. / (kreis(p.y) + 3.), 1e-9);
        let mitte = s.ring.iter().fold(Pt::default(), |a, b| a + *b) * (1. / s.ring.len() as f64);
        // Der Abstand zum Kreis zählt senkrecht zur Sehne, lotrecht ist er an der
        // Traufe um 1 / cos größer. Größter Wert 5 · (1 − cos (0,927295 / 64)).
        let lotrecht = T + kreis(mitte.y) - s.oben.at(mitte);
        let pfeil = lotrecht / s.oben.steigung().dist(Pt::default()).hypot(1.);
        assert!((-1e-9..0.000_525).contains(&pfeil), "{pfeil} m neben dem Kreis");
    }
}

fn inhalt(f: &[Face]) -> f64 {
    let spat = |f: &Face| {
        let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    f.iter().map(spat).sum::<f64>().abs() / 6.
}
/// Summe der gerichteten Dreiecksflächen. An einem geschlossenen Netz ist sie
/// null.
fn rest(f: &[Face]) -> f64 {
    let mut s = [0f64; 3];
    for f in f {
        let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
        let (u, v) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| c[i] - a[i]));
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            s[i] += (u[j] * v[k] - u[k] * v[j]) * 0.5;
        }
    }
    s.iter().map(|x| x.abs()).sum()
}

#[test]
fn netz_ist_geschlossen_und_so_gross_wie_die_mengen() {
    for ueberstand in [0., 0.5] {
        let d = Dach { ueberstand, ..tonnendach() };
        let f = netz(&d, &[], 0.);
        // Jede Dreieckskante hat genau eine Gegenkante.
        let key = |(p, z): (Pt, f64)| [p.x, p.y, z].map(|v| (v * 1e6).round() as i64);
        let mut kanten = std::collections::BTreeMap::new();
        for t in &f {
            let [a, b, c] = t.points.map(key);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *kanten.entry((p.min(q), p.max(q))).or_insert(0i32) += if p < q { 1 } else { -1 };
            }
        }
        assert!(kanten.values().all(|n| *n == 0), "Überstand {ueberstand}");
        let soll = d.mengen().unwrap().dach * d.dachtyp().dicke();
        near(inhalt(&f), soll, 0.002 * soll);
    }
    // Im Projekt mit Dachfenster: ein Netz für das ganze Dach, sonst nichts.
    let p = mit_fenster();
    let b = &p.book;
    let d = erstes(&p);
    let koerper: Vec<&Body> = b.volumes.bodies.iter().filter(|v| d.flaechen.contains(&v.id)).collect();
    assert_eq!(koerper.iter().filter(|v| ganzes(b, v).unwrap().is_some()).count(), 1);
    let f: Vec<Face> = koerper.iter().flat_map(|v| tonne::netz_im(b, v, 0.).unwrap()).collect();
    near(rest(&f), 0., 1e-6);
    let soll = d.mengen_im(b).unwrap().dach * d.dachtyp().dicke();
    near(inhalt(&f), soll, 0.002 * soll);
}

#[test]
fn schnitt_folgt_dem_bogen_und_laesst_das_fenster_offen() {
    let p = mit_fenster();
    let dach = |x: f64| -> Vec<crate::baukoerper::Span> {
        let mut s = p.book.volumes.sections(&p.book, pt(x, -1.), pt(x, 9.));
        s.retain(|s| s.kind == BodyKind::Roof);
        s
    };
    let s = dach(2.);
    assert_eq!(s.len(), 16 * FEIN);
    near(s[0].x0, 1., 1e-7);
    near(s[s.len() - 1].x1, 9., 1e-7);
    for w in s.windows(2) {
        near(w[0].x1, w[1].x0, 1e-7);
        near(w[0].z1, w[1].z0, 1e-7);
    }
    for s in &s {
        near(s.z0, T + kreis(s.x0 - 1.), 1e-6);
        near(s.z1, T + kreis(s.x1 - 1.), 1e-6);
    }
    // Durch das Fenster fehlen 2,613339 − 1,326579 m.
    let s = dach(5.);
    let breite: f64 = s.iter().map(|s| s.x1 - s.x0).sum();
    near(breite, 8. - 1.286_760, 1e-5);
    let luecken: Vec<_> = s.windows(2).filter(|w| w[1].x0 - w[0].x1 > 1e-6).collect();
    assert_eq!(luecken.len(), 1);
    near(luecken[0][0].x1, 1. + 1.386_661, 1e-5);
    near(luecken[0][1].x0, 1. + 2.673_421, 1e-5);
}

/// Mengenliste, Summen und Bericht nennen dieselben Werte, eine Zeile je
/// Traufe. Kein Streifen zählt daneben noch einmal.
#[test]
fn mengen_zaehlen_je_traufe_einmal() {
    let leer = plan(crate::beispiel::haus(), false);
    let p = mit_fenster();
    let (b, d) = (&p.book, erstes(&p));
    let dicke = d.dachtyp().dicke();
    let z = mengenzeilen(&p);
    assert_eq!(z.len(), 2, "{z:?}");
    assert!(z[0].0.ends_with("Dach 1 · Teil 1 · Traufe 1") && z[1].0.ends_with("Dach 1 · Teil 1 · Traufe 3"), "{z:?}");
    let summe = |i: usize| z.iter().map(|z| z.1[i]).sum::<f64>();
    near(summe(0), FLAECHE, 2e-4);
    near(summe(1), OEFFNUNG, 2e-4);
    near(summe(2), FLAECHE - OEFFNUNG, 2e-4);
    near(summe(3), (FLAECHE - OEFFNUNG) * dicke, 2e-4);
    near(z[1].1[0], FLAECHE / 2., 1e-4);

    let m = d.mengen_im(b).unwrap();
    near(m.dach, FLAECHE - OEFFNUNG, 1e-5);
    near(m.abzug, OEFFNUNG, 1e-5);
    let s = |p: &Plan| crate::mengen::summen(&p.doc, &p.book, 2);
    near(s(&p).plattenflaeche - s(&leer).plattenflaeche, m.dach, 1e-4);
    near(s(&p).plattenvolumen - s(&leer).plattenvolumen, m.dach * dicke, 1e-4);
    let f = dachflaechen(b, d);
    // Die Kennung ist die des untersten Streifens.
    assert_eq!(f.iter().map(|f| &f.id).collect::<Vec<_>>(), [&d.flaechen[0], &d.flaechen[1]]);
    let bericht = d.bericht(b).unwrap();
    for t in ["Radius 5,00 m, Stich 2,00 m", "Dachfläche 91,63 m²", "First 2,00 m", "Rauminhalt darunter 111,82 m³", "Ortgang 18,55 m"] {
        assert!(bericht.contains(t), "{t} fehlt:\n{bericht}");
    }
    assert!(!bericht.contains("Streifen"), "{bericht}");

    // Entwässerung je Traufe mit der halben Dachfläche.
    let ablauf = |n: usize, y: f64| Ablauf { id: format!("a{n}"), name: format!("Ablauf {n}"), ort: pt(5., y), durchmesser: None };
    let d = Dach { ablaeufe: vec![ablauf(1, 0.1), ablauf(2, 7.9)], ..tonnendach() };
    for e in d.mengen().unwrap().einzuege {
        assert_eq!(e.teile.len(), 1);
        near(e.grund, 40., 1e-6);
        near(e.dach, FLAECHE / 2., 1e-5);
    }
}

#[test]
fn dachfenster_beruehrt_den_bogen() {
    let p = mit_fenster();
    let s = &auswerten(&p.book)[0];
    assert!(s.gueltig(), "{:?}", s.gruende);
    // sin der Neigung ist der Abstand zum Scheitel durch den Radius.
    near(s.neigung, 23.203_110, 1e-5);
    near(s.flaeche, OEFFNUNG, 1e-6);
    // Abstände auf dem Bogen, nicht in der Ebene des Fensters.
    let abstand = |zu: &str| s.abstaende.iter().find(|a| a.zu == zu).unwrap_or_else(|| panic!("{zu}: {:?}", s.abstaende)).meter;
    near(abstand("First"), 1.342_657, 1e-5);
    near(abstand("Traufe"), 1.886_590, 1e-5);
    // Der Rahmen reicht mit jeder Ecke bis unter die Dachhaut.
    assert!((0.057..0.12).contains(&s.tiefer), "{}", s.tiefer);
    for (p, z) in koerper(s).iter().filter(|k| k.farbe == Farbe::Rahmen).flat_map(|k| &k.unten) {
        let h = z - T - kreis(p.y);
        assert!((-0.15..0.).contains(&h), "{h} m über der Dachhaut");
    }
}

/// Dachfenster setzen, Neigung ändern, zurücknehmen und erneut öffnen.
#[test]
fn aenderung_ist_ein_schritt_und_haelt_die_kennungen() {
    let mut p = mit_fenster();
    let (id, kennungen) = (erstes(&p).id.clone(), erstes(&p).flaechen.clone());
    assert_eq!(kennungen.len(), 16);
    let vorher = p.book.clone();
    let bericht = p.dach_setzen(Aenderung::Neigung { dach: id.clone(), grad: 45. }).unwrap();
    // Der Wechsel in einen anderen Streifen ist keine Meldung wert.
    assert!(!bericht.contains("liegt jetzt in"), "{bericht}");
    let s = &auswerten(&p.book)[0];
    assert!(s.gueltig(), "{:?}", s.gruende);
    near(s.neigung, (1.969_959 / (4. * 2f64.sqrt())).asin().to_degrees(), 1e-5);
    near(erstes(&p).mengen_im(&p.book).unwrap().dach, 88.857_659 - s.flaeche, 1e-5);
    assert_eq!(erstes(&p).flaechen, kennungen);
    let neu = p.book.clone();
    assert_eq!(wieder_geoeffnet(&neu), neu);
    p.history(false);
    assert_eq!(p.book, vorher);
    let p2 = wieder_geoeffnet(&p.book);
    assert_eq!(p2, vorher);
    near(daecher(&p2)[0].mengen_im(&p2).unwrap().dach, FLAECHE - OEFFNUNG, 1e-5);
    p.dach_setzen(Aenderung::Ueberstand { dach: id, meter: 0.5 }).unwrap();
    assert_eq!(erstes(&p).flaechen, kennungen);
}

/// Vorhandene Projekte speichern die Zahl der Streifen. Das bleibt lesbar.
#[test]
fn bisheriges_profil_bleibt_lesbar() {
    let d = tonnendach();
    let text = serde_json::to_string(&d).unwrap();
    assert!(text.contains(r#""profil":{"tonne":{"streifen":8}}"#), "{text}");
    let alt: Dach = serde_json::from_str(&text.replace(r#""streifen":8"#, r#""streifen":6"#)).unwrap();
    alt.pruefen().unwrap();
    assert_eq!(alt.flaechen().unwrap().len(), 12);
    // Die Teilung ändert an den Maßen nichts.
    near(alt.mengen().unwrap().dach, FLAECHE, 1e-5);
    near(alt.mengen().unwrap().inhalt, INHALT, 1e-5);
    assert!(linien(&alt.flaechen().unwrap()).iter().all(|l| l.art != Art::Knick));
}

#[test]
fn fachauftraege_nennen_eine_flaeche_je_traufe() {
    let p = mit_fenster();
    for (name, fach) in [
        ("Dacheinbau", &crate::dacheinbau::FACHAUFTRAG),
        ("Absturzsicherung", &crate::dachsicherheit::FACHAUFTRAG),
        ("Solar", &crate::solar::FACHAUFTRAG),
    ] {
        let v = (fach.auszug)(&p).unwrap();
        assert!(!v.to_string().contains("Streifen"), "{name}: {v}");
        let flaechen = v["daecher"][0]["flaechen"].as_array().unwrap();
        let namen: Vec<_> = flaechen.iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(namen, ["Teil 1 · Traufe 1", "Teil 1 · Traufe 3"], "{name}");
    }
    // Der Dachrand steht als zwei Traufen und zwei ganze Giebel im Auszug. Mit
    // 16 Stücken je Giebel war er zu lang, und das Dach fehlte darin.
    let v = (crate::dachsicherheit::FACHAUFTRAG.auszug)(&p).unwrap();
    let rand = v["daecher"][0]["rand"].as_array().unwrap();
    assert_eq!(rand.len(), 4, "{rand:?}");
    for (name, soll) in [("Traufe", 10.), ("Ortgang", 8.)] {
        let hier: Vec<_> = rand.iter().filter(|r| r["name"] == name).collect();
        assert_eq!(hier.len(), 2, "{rand:?}");
        for r in hier {
            let weg = |k: &str| r["bis"][k].as_f64().unwrap() - r["von"][k].as_f64().unwrap();
            near(weg("x").hypot(weg("y")), soll, 1e-9);
        }
    }
}

/// Die IFC-Datei enthält ein Dach mit zwei Kreisbögen, in dem das Fenster
/// seine Öffnung hat.
#[test]
fn ifc_enthaelt_ein_dach_mit_kreisbogen() {
    let schreiben = |p: &Plan, s| crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap().0;
    let zeile = |t: &str| t.lines().find(|z| z.contains(".BARREL_ROOF.")).unwrap().to_owned();
    let guid = |t: &str| zeile(t).split('\'').nth(1).unwrap().to_owned();
    let (ohne, mit) = (projekt(tonnendach()), mit_fenster());
    for s in Schema::ALLE {
        let t = schreiben(&ohne, s);
        assert_eq!(t.matches(".BARREL_ROOF.").count(), 1);
        assert_eq!(t.matches("IFCARCINDEX(").count(), 2);
        assert!(zeile(&t).contains(&format!("'{}'", erstes(&ohne).flaechen[0])), "{}", zeile(&t));
        // Der Körper steht am richtigen Ort und hat die Größe des Dachs. In der
        // Datei stehen echte Bögen. Der Leser zeichnet jeden mit 5 Sehnen, je
        // angefangene 11,25° eine. Aus 10 Sehnen oben und 64 unten folgt von
        // Hand 34,783418 m³ statt 36,071784 m³, siehe Tonnendach.md.
        let modell = crate::ifc_modell::reference_mesh(t.clone().into_bytes(), &Default::default()).unwrap();
        let (_, tri) = modell.bodies.iter().find(|b| b.0 == guid(&t)).expect("Dach im Modell");
        let spanne = |i: usize| {
            let v = tri.iter().flatten().map(|p| p[i]);
            v.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))
        };
        let d = erstes(&ohne);
        let dicke = d.dachtyp().dicke();
        for (i, soll) in [(0, 10.), (1, 8.), (2, 2. + dicke / 0.6)] {
            let (a, b) = spanne(i);
            near(b - a, soll, 1e-3);
        }
        let netz: Vec<Face> = tri.iter().map(|t| Face { points: t.map(|p| (pt(p[0], p[1]), p[2])), color: [0; 3] }).collect();
        near(dicke, 0.389, 1e-9);
        near(inhalt(&netz), 34.783_418, 1e-3);

        let f = schreiben(&mit, s);
        assert_eq!(f.matches(".BARREL_ROOF.").count(), 1);
        for klasse in ["IFCWINDOW(", "IFCOPENINGELEMENT(", "IFCRELVOIDSELEMENT("] {
            assert_eq!(f.matches(klasse).count() - t.matches(klasse).count(), 1, "{klasse}");
        }
    }
    // Ein schräger Giebel lässt sich nicht ziehen. Das Dach bleibt ein Bauteil.
    let umriss = vec![pt(0., 0.), pt(10., 0.), pt(12., 8.), pt(0., 8.)];
    let teile = umriss::teile_mit(&umriss, Form::Tonne, 53., &Formmasse::default()).unwrap();
    let p = projekt(Dach { umriss, teile, ..tonnendach() });
    let t = schreiben(&p, Schema::Ifc4);
    assert_eq!(t.matches(".BARREL_ROOF.").count(), 1);
    assert_eq!(t.matches("IFCARCINDEX(").count(), 0);
}
