//! CAD-12 · Abnahme der Rückgabe aus Blender. Nur synthetische Werte.
//! Der Weg durch Blender ist nachgebildet: Kommentare entfallen, Zahlen
//! laufen durch einfache Genauigkeit, Flächen tragen Normalenverweise.
//! Bericht: Plan-Rust/Test/CAD-12/Blender-Rueckgabe.md
use super::abgabe::{angebote, vorbereiten};
use super::rueckgabe::{pruefen, Pruefung, Stand};
use super::vorgang::Vorgang;
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind};
use eframe::egui::Context;
use geometriekern::koerper::{Form, Motion};
use geometriekern::{Path, Point, Profile};
mod fehler;
mod oberflaeche;

pub(super) const BANK: &str = "koerper-1";
pub(super) const SOCKEL: &str = "koerper-2";
const DATEI: &str = "Rueckgabe.obj";

/// Ein Objekt, wie Blender es führt. Flächen tragen ihr Material.
#[derive(Clone, Debug)]
pub(super) struct Ding {
    pub name: String,
    pub punkte: Vec<V>,
    pub flaechen: Vec<(String, Vec<usize>)>,
}

/// Quader mit Ecke, Länge, Breite und Höhe als Profilkörper.
fn quader(b: &mut Book, id: &str, name: &str, [x, y, z]: V, [l, w, h]: V, ebene: usize) {
    let skizze = format!("{id}-profil");
    let ecken = [
        Point::new(x, y),
        Point::new(x + l, y),
        Point::new(x + l, y + w),
        Point::new(x, y + w),
    ];
    let form = Form {
        base: z,
        motion: Motion::Extrude {
            height: h,
            offset: Point::new(0., 0.),
        },
    };
    let floor = b.identity.part("storey", ebene);
    b.sketches.0.insert(
        skizze.clone(),
        crate::profil::Drawing {
            title: format!("{name} · Kontur"),
            floor,
            z,
            shape: Profile::new(Path::polygon(&ecken).unwrap()),
            source: None,
        },
    );
    let koerper = serde_json::json!({"name": name, "sketch": skizze, "form": form});
    b.solids
        .0
        .insert(id.into(), serde_json::from_value(koerper).unwrap());
}
fn wand() -> Item {
    Item {
        id: 101,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(12., 0.),
        thick: 0.3,
        height: 2.8,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
/// Eine Wand, eine Bank 4 × 2 × 1 m und ein Sockel mit 1 m Kantenlänge.
pub(super) fn projekt_in(c: &Context) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.load_project(
        Doc {
            items: vec![wand()],
        },
        Book::default(),
        "CAD-12 Blender",
    );
    let mut b = p.book.clone();
    quader(&mut b, BANK, "Bank süd", [2., 3., 0.], [4., 2., 1.], 0);
    quader(&mut b, SOCKEL, "Sockel", [8., 3., 0.], [1.; 3], 0);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    p
}
pub(super) fn projekt() -> Box<Plan> {
    projekt_in(&Context::default())
}
fn pfad() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("kionov-cad12-{}.obj", crate::baukoerper::uid()))
}
/// Gibt alle Freiformteile über eine echte Datei ab und liest deren Text.
pub(super) fn abgeben(p: &mut Plan) -> String {
    let wahl = angebote(&p.book)
        .into_iter()
        .map(|a| a.quelle)
        .collect::<BTreeSet<Quelle>>();
    let ziel = pfad();
    p.blender_abgeben(&wahl, &ziel).unwrap();
    let text = std::fs::read_to_string(&ziel).unwrap();
    std::fs::remove_file(&ziel).unwrap();
    text
}
/// Unabhängig vom Leser des Programms, damit ein Fehler dort auffällt.
pub(super) fn oeffnen(text: &str) -> Vec<Ding> {
    let mut out: Vec<Ding> = Vec::new();
    let (mut gesamt, mut ab) = (0usize, 0usize);
    let mut mat = String::new();
    for z in text.lines() {
        let (art, rest) = z.split_once(' ').unwrap_or((z, ""));
        match art {
            "o" => {
                ab = gesamt;
                out.push(Ding {
                    name: rest.into(),
                    punkte: vec![],
                    flaechen: vec![],
                });
            }
            "v" => {
                let mut n = rest.split(' ').map(|t| t.parse::<f64>().unwrap());
                let v = std::array::from_fn(|_| n.next().unwrap());
                out.last_mut().unwrap().punkte.push(v);
                gesamt += 1;
            }
            "usemtl" => mat = rest.into(),
            "f" => {
                let f = rest
                    .split(' ')
                    .map(|t| t.parse::<usize>().unwrap() - 1 - ab)
                    .collect();
                out.last_mut().unwrap().flaechen.push((mat.clone(), f));
            }
            _ => {}
        }
    }
    out
}
pub(super) fn exportieren(d: &[Ding]) -> String {
    use std::fmt::Write;
    let mut s = String::from("# Blender\n# www.blender.org\nmtllib Rueckgabe.mtl\n");
    let mut ab = 1usize;
    for o in d {
        writeln!(s, "o {}", o.name).unwrap();
        for v in &o.punkte {
            let [x, y, z] = v.map(|n| n as f32);
            writeln!(s, "v {x:.6} {y:.6} {z:.6}").unwrap();
        }
        s.push_str("vn 0.0000 0.0000 1.0000\ns 0\n");
        let mut mat = "";
        for (m, f) in &o.flaechen {
            if m != mat {
                writeln!(s, "usemtl {m}").unwrap();
                mat = m;
            }
            let ecken = f
                .iter()
                .map(|i| format!("{}//1", i + ab))
                .collect::<Vec<String>>();
            writeln!(s, "f {}", ecken.join(" ")).unwrap();
        }
        ab += o.punkte.len();
    }
    s
}
pub(super) fn zurueck(p: &Plan, d: &[Ding]) -> R<Pruefung> {
    pruefen(&p.book, p.revision.current(), DATEI, &exportieren(d))
}
/// Reihenfolge der Datei: Bezugskörper, Bank, Sockel.
pub(super) fn bezug_bank_sockel(p: &mut Plan) -> Vec<Ding> {
    let d = oeffnen(&abgeben(p));
    assert_eq!(d.len(), 3);
    assert!(d[0].name.ends_with("-REF"), "{}", d[0].name);
    assert!(d[1].name.ends_with("-001_Bank_sued"), "{}", d[1].name);
    assert!(d[2].name.ends_with("-002_Sockel"), "{}", d[2].name);
    d
}
/// Hebt die Oberkante der Bank an ihrem rechten Ende um `h`.
pub(super) fn heben(o: &mut Ding, h: f64) {
    let hoch = o.punkte.iter().fold(f64::MIN, |m, p| m.max(p[2]));
    let rechts = o.punkte.iter().fold(f64::MIN, |m, p| m.max(p[0]));
    let mut n = 0;
    for p in &mut o.punkte {
        if p[2] == hoch && p[0] == rechts {
            p[2] += h;
            n += 1;
        }
    }
    assert_eq!(n, 2);
}
pub(super) fn nah(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} statt {b}");
}

#[test]
fn unveraenderte_rueckgabe_bleibt_bitgleich() {
    let mut p = projekt();
    let d = bezug_bank_sockel(&mut p);
    let q = zurueck(&p, &d).unwrap();
    assert!(q.sperren.is_empty() && q.hinweise.is_empty(), "{q:?}");
    for (z, t) in q.zeilen.iter().zip(&p.book.blender.abgaben[0].teile) {
        assert_eq!(z.stand, Stand::Unveraendert);
        assert!(z.fehler.is_empty() && z.hinweise.is_empty(), "{z:?}");
        assert_eq!(z.netz.as_ref(), Some(&t.netz));
        assert!(!q.uebernehmbar(z.nr));
    }
    // Von Hand: 4 · 2 · 1 = 8 m³ und 1 m³.
    nah(q.zeilen[0].vorher.volumen, 8., 1e-9);
    nah(q.zeilen[1].vorher.volumen, 1., 1e-9);
    let vor = p.book.clone();
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    assert!(p.blender_ausfuehren(&v, Some(&q)).is_err());
    assert!(p.book == vor);
}

#[test]
fn abgabe_nennt_einheit_achsen_und_herkunft() {
    let mut p = projekt();
    let text = abgeben(&mut p);
    let a = &p.book.blender.abgaben[0];
    // Hüllquader X 2 bis 9, Y 3 bis 5, Z ab 0. 5,5 rundet auf 6.
    assert_eq!(a.ursprung, [6., 4., 0.]);
    assert_eq!(a.teile[0].quelle, Quelle::Koerper(BANK.into()));
    assert_eq!(a.teile[1].quelle, Quelle::Koerper(SOCKEL.into()));
    assert!(text.contains(&format!("Abgabe {}", a.id)));
    assert!(text.contains("Einheit m"));
    assert!(text.contains("Vorwärts Y, Oben Z"));
    let d = oeffnen(&text);
    // Keil mit 1, 2 und 3 m entlang X, Y und Z.
    let k = &d[0].punkte;
    assert_eq!(k.len(), 4);
    for i in 0..3 {
        let mut soll = k[0];
        soll[i] += i as f64 + 1.;
        assert_eq!(k[i + 1], soll);
    }
    // Projekt-Y zeigt nach unten, in Blender nach oben.
    let y = d[1].punkte.iter().fold(f64::MIN, |m, p| m.max(p[1]));
    assert_eq!(y, 1.);
    assert!(d.iter().all(|o| o.name.len() < 63 && o.name.is_ascii()));
}

#[test]
fn speichern_oeffnen_und_alte_dateien() {
    let leer = {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(
            Doc {
                items: vec![wand()],
            },
            Book::default(),
            "Alt",
        );
        crate::detail::encode(&p.doc, &p.book)
    };
    assert!(!leer.contains("\"blender\""));
    let (_, b) = crate::detail::decode(leer.as_bytes()).unwrap();
    assert!(b.blender.is_empty());

    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d).unwrap();
    let v = Vorgang::Uebernehmen { teile: vec![1] };
    p.blender_ausfuehren(&v, Some(&q)).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.blender, p.book.blender);
    assert!(b.solids == p.book.solids && b.sketches == p.book.sketches);
}

#[test]
fn abgabe_ueberschreibt_keine_datei() {
    let mut p = projekt();
    let ziel = pfad();
    std::fs::write(&ziel, "fremd").unwrap();
    let vor = p.book.clone();
    let wahl = BTreeSet::from([Quelle::Koerper(BANK.into())]);
    assert!(p.blender_abgeben(&wahl, &ziel).is_err());
    assert_eq!(std::fs::read_to_string(&ziel).unwrap(), "fremd");
    std::fs::remove_file(&ziel).unwrap();
    assert!(p.book == vor);
    // Leere und unbekannte Auswahl.
    assert!(vorbereiten(&p.book, &BTreeSet::new(), "2026-12-23", 0).is_err());
    let fremd = BTreeSet::from([Quelle::Koerper("koerper-9".into())]);
    assert!(vorbereiten(&p.book, &fremd, "2026-12-23", 0).is_err());
}

#[test]
fn fenster_zeichnet_alle_drei_schritte() {
    use super::fenster::Seite;
    use eframe::egui::{vec2, Pos2, RawInput, Rect};
    let c = Context::default();
    let mut p = projekt_in(&c);
    let mut d = bezug_bank_sockel(&mut p);
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d);
    p.open_blender();
    p.blender.laden(q);
    assert!(p.blender.pending());
    assert_eq!(p.blender.nehmen, BTreeSet::from([1]));
    for groesse in [vec2(1280., 720.), vec2(640., 480.)] {
        for s in [Seite::Abgeben, Seite::Pruefen, Seite::Varianten] {
            p.blender.seite = s;
            let mut formen = 0;
            for _ in 0..2 {
                let ein = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse)),
                    ..Default::default()
                };
                formen = c.run(ein, |c| p.blender_ui(c)).shapes.len();
            }
            assert!(formen > 5, "{s:?}: {formen} Formen");
            assert!(p.blender.open);
        }
    }
}

/// Eingang des KI-Agenten: dieselbe Fachoperation, dieselbe Prüfung.
#[test]
fn agent_uebernimmt_nur_die_gepruefte_rueckgabe() {
    let mut p = projekt();
    let mut d = bezug_bank_sockel(&mut p);
    let auftrag = r#"{"vorgang":"uebernehmen","teile":[1]}"#;
    assert!(p.blender_json(auftrag).is_err());
    heben(&mut d[1], 0.5);
    let q = zurueck(&p, &d);
    p.open_blender();
    p.blender.laden(q);
    p.blender_json(auftrag).unwrap();
    let id = p.book.blender.varianten[0].id.clone();
    let um = format!(r#"{{"vorgang":"umbenennen","variante":"{id}","name":"Bank geneigt"}}"#);
    p.blender_json(&um).unwrap();
    assert_eq!(p.book.blender.varianten[0].name, "Bank geneigt");
    assert!(p.blender_json(r#"{"vorgang":"loeschen"}"#).is_err());
}
