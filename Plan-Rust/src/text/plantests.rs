//! PLN-07 · Abnahme: keine Überlagerung in den fünf Referenzgebäuden, ein
//! versetzter Text am Referenzwohnhaus, Agent, Speichern und Zeichenzeit.
//! Handrechnung und Sollwerte stehen unter `Test/PLN-07`.
use super::schild::{Ansicht, Handlage, Sichtbar};
use super::Auftrag;
use crate::{
    agent::fachauftraege,
    app::Plan,
    kern::{Item, Kind, Op, Pt},
    planblatt::{grundriss, width, Drawing, Mark},
    planbuch::schnittblatt,
    querschnitt::Axis,
    referenzgebaeude::{bauen, geschoss, wand, LISTE},
};
use eframe::egui::{pos2, vec2, Context, Pos2, RawInput, Rect};
use serde_json::{json, Value};

// ---- Eigener Prüfer. Er liest nur die fertigen Marken und nutzt weder die
// ---- Felder noch die Trennachsen der Anordnung.

/// Ecken des Schriftkörpers: Versalhöhe mit Unterlänge, ohne Durchschuss.
pub(crate) fn koerper(m: &Mark) -> Option<(&str, [Pos2; 4])> {
    let Mark::Text(p, t, fs, _, fett, w) = m else { return None };
    if t.trim().is_empty() {
        return None;
    }
    let (sin, cos) = w.sin_cos();
    let (a, b) = (width(t, *fs, *fett) * 0.5, fs * 0.42);
    let ecke = |x: f32, y: f32| *p + vec2(x * cos - y * sin, x * sin + y * cos);
    Some((t, [ecke(-a, -b), ecke(a, -b), ecke(a, b), ecke(-a, b)]))
}
/// Fläche des gemeinsamen Vielecks, durch Abschneiden an jeder Kante.
fn gemeinsam(a: &[Pos2; 4], b: &[Pos2; 4]) -> f32 {
    let kreuz = |o: Pos2, p: Pos2, q: Pos2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let mut rest = a.to_vec();
    for i in 0..4 {
        let (u, v) = (b[i], b[(i + 1) % 4]);
        let alt = std::mem::take(&mut rest);
        for k in 0..alt.len() {
            let (p, q) = (alt[k], alt[(k + 1) % alt.len()]);
            let (dp, dq) = (kreuz(u, v, p), kreuz(u, v, q));
            if dp >= 0. {
                rest.push(p);
            }
            if (dp > 0. && dq < 0.) || (dp < 0. && dq > 0.) {
                rest.push(p + (q - p) * (dp / (dp - dq)));
            }
        }
        if rest.len() < 3 {
            return 0.;
        }
    }
    let null = Pos2::ZERO;
    (0..rest.len()).map(|i| kreuz(null, rest[i], rest[(i + 1) % rest.len()])).sum::<f32>().abs() * 0.5
}
/// Alle Paare, deren Schriftkörper sich um mehr als 0,01 mm² überdecken.
pub(crate) fn ueberdeckt(d: &Drawing) -> Vec<String> {
    let t: Vec<_> = d.marks.iter().filter_map(koerper).collect();
    let rahmen: Vec<Rect> = t.iter().map(|x| Rect::from_points(&x.1)).collect();
    let mut out = Vec::new();
    for i in 0..t.len() {
        for k in i + 1..t.len() {
            if rahmen[i].intersects(rahmen[k]) && gemeinsam(&t[i].1, &t[k].1) > 0.01 {
                out.push(format!("„{}“ und „{}“ bei {:?}", t[i].0, t[k].0, rahmen[i].center()));
            }
        }
    }
    out
}

#[test]
fn pruefer_erkennt_ueberdeckung() {
    // Quadrate 2 × 2 um 1 versetzt: 1 × 1 gemeinsam. An der Kante: 0.
    let q = |x: f32, y: f32| [pos2(x, y), pos2(x + 2., y), pos2(x + 2., y + 2.), pos2(x, y + 2.)];
    assert!((gemeinsam(&q(0., 0.), &q(1., 1.)) - 1.).abs() < 1e-5);
    assert_eq!(gemeinsam(&q(0., 0.), &q(2., 0.)), 0.);
    // Um 45° gedreht mit gleicher Mitte: 2 × 2 abzüglich vier Ecken. Jede
    // Ecke ist ein rechtwinkliges Dreieck mit der Höhe √2 − 1.
    let r = 2f32.sqrt();
    let raute = [pos2(1. - r, 1.), pos2(1., 1. - r), pos2(1. + r, 1.), pos2(1., 1. + r)];
    let soll = 4. - 4. * (r - 1.).powi(2);
    assert!((gemeinsam(&q(0., 0.), &raute) - soll).abs() < 1e-4);
    let mut d = Drawing::default();
    for x in [0., 1.] {
        d.marks.push(Mark::Text(pos2(x, 0.), "Küche".into(), 2.5, 0, false, 0.));
    }
    assert_eq!(ueberdeckt(&d).len(), 1);
}

/// Grundrisse aller Geschosse und zwei Schnitte in 1:50 und 1:100.
fn ohne_ueberlagerung(nr: usize) {
    let mut p = bauen(&LISTE[nr]).unwrap();
    let name = LISTE[nr].name;
    let geschosse = p.book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut fehler = Vec::new();
    let mut pruefen = |wo: String, d: Drawing| {
        assert!(d.marks.iter().any(|m| koerper(m).is_some()), "{name} · {wo} ohne Text");
        fehler.extend(ueberdeckt(&d).into_iter().map(|e| format!("{wo}: {e}")));
        let eng = d.schilder.iter().filter(|s| !s.frei);
        fehler.extend(eng.map(|s| format!("{wo}: „{}“ ohne freien Platz", s.text)));
    };
    for scale in [50, 100] {
        let mut m = p.book.meta.clone();
        m.scale = scale;
        for ix in 0..geschosse {
            pruefen(format!("Geschoss {ix} 1:{scale}"), grundriss(&p.doc, &p.book, &m, ix).unwrap());
        }
        for quer in [false, true] {
            p.book.section = Some(Axis::middle(&p.doc, quer));
            let d = schnittblatt(&p.doc, &p.book, p.book.index(), scale, 0).unwrap();
            pruefen(format!("Schnitt quer={quer} 1:{scale}"), d);
        }
    }
    assert!(fehler.is_empty(), "{name}: {} Stellen\n{}", fehler.len(), fehler.join("\n"));
}
#[test]
fn wohnhaus_ohne_ueberlagerung() {
    ohne_ueberlagerung(0);
}
#[test]
fn umbau_ohne_ueberlagerung() {
    ohne_ueberlagerung(1);
}
#[test]
fn hotel_ohne_ueberlagerung() {
    ohne_ueberlagerung(2);
}
#[test]
fn buero_ohne_ueberlagerung() {
    ohne_ueberlagerung(3);
}
#[test]
fn mehrfamilienhaus_ohne_ueberlagerung() {
    ohne_ueberlagerung(4);
}

// ---- Abnahme am Referenzwohnhaus ----

const EG: usize = 1;
/// Westwand und Innenwand D des Erdgeschosses.
const WEST: (Pt, Pt) = (Pt { x: 0., y: 9. }, Pt { x: 0., y: 0. });
const D: (Pt, Pt) = (Pt { x: 4., y: 5.9 }, Pt { x: 4., y: 9. });
/// Platz südlich des Hauses, den der Anwender wählt.
const ORT: Pt = Pt { x: 2., y: 11. };

/// Referenzwohnhaus mit einem mitlaufenden Maß von der Westwand zur Wand D
/// auf der Linie y = 8 m. Liefert die Nummern von Maß und Wand D.
fn wohnhaus() -> (Box<Plan>, u32, u32) {
    let mut p = bauen(&LISTE[0]).unwrap();
    geschoss(&mut p, EG).unwrap();
    let (west, d) = (wand(&p, WEST).unwrap(), wand(&p, D).unwrap());
    let mut doc = p.doc.clone();
    let mut book = p.book.clone();
    let haus = p.book.house.as_ref().unwrap();
    let hoechste = (0..haus.levels.len()).flat_map(|i| haus.doc(&p.doc, i).items.iter().map(|x| x.id)).max().unwrap();
    let mass = hoechste + 1;
    let (a, b) = (Pt::new(0., 8.), Pt::new(4., 8.));
    doc.items.push(Item { id: mass, kind: Kind::Dim, a, b, ..Item::default() });
    let anker = |id: u32| json!({"id": id, "key": book.identity.part("item", id), "kind": Kind::Wall, "host": 0, "feature": "axis"});
    // Mitte der Westwand bei y = 4,5, Richtung nach Norden: 4,5 − 8 = −3,5.
    let link = json!([{"no": 1, "a": anker(west), "b": anker(d), "mode": "read", "distance": 0.0, "offset": -3.5, "dim": mass}]);
    let bindung = serde_json::from_value(link).unwrap();
    book.constraints = bindung;
    book.sync(&doc);
    p.try_commit_all(doc, book, false).unwrap();
    (p, mass, d)
}
fn blatt(p: &Plan) -> Drawing {
    grundriss(&p.doc, &p.book, &p.book.meta, EG).unwrap()
}
fn schild(d: &Drawing, schluessel: &str) -> Sichtbar {
    let gleich: Vec<_> = d.schilder.iter().filter(|s| s.schluessel.as_deref() == Some(schluessel)).collect();
    assert_eq!(gleich.len(), 1, "{schluessel}");
    gleich[0].clone()
}
fn nahe(a: Pt, b: Pt) {
    assert!(a.dist(b) < 2e-3, "{a:?} statt {b:?}");
}
fn versetzen(p: &mut Plan, mass: u32) -> u32 {
    let s = schild(&blatt(p), &format!("mass:{mass}"));
    let lage = Handlage {
        ansicht: Ansicht::Grundriss { ebene: EG },
        schild: s.schluessel.unwrap(),
        anker: s.anker,
        ort: ORT,
    };
    Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(p).unwrap()
}

#[test]
fn wand_verschieben_mass_folgt_text_bleibt() {
    let (mut p, mass, d) = wohnhaus();
    let name = format!("mass:{mass}");
    let vorher = schild(&blatt(&p), &name);
    assert_eq!((vorher.text.as_str(), vorher.hand), ("4,00", None));
    nahe(vorher.anker, Pt::new(2., 8.));
    let id = versetzen(&mut p, mass);
    let gesetzt = schild(&blatt(&p), &name);
    assert_eq!((gesetzt.text.as_str(), gesetzt.hand), ("4,00", Some(id)));
    nahe(gesetzt.ort, ORT);
    // Wand D um 50 cm nach Osten: 4,00 + 0,50 = 4,50 m, Mitte bei 2,25 m.
    assert!(p.execute(&[Op::Move { id: d, dx: 0.5, dy: 0. }]), "{:?}", p.notice);
    let blatt_neu = blatt(&p);
    let neu = schild(&blatt_neu, &name);
    assert_eq!((neu.text.as_str(), neu.hand), ("4,50", Some(id)));
    nahe(neu.anker, Pt::new(2.25, 8.));
    nahe(neu.ort, ORT);
    // Lesbar: frei, nicht überdeckt und mit Hinweislinie verbunden.
    assert!(neu.frei);
    assert_eq!(ueberdeckt(&blatt_neu), Vec::<String>::new());
    let null = blatt_neu.schilder.iter().find(|s| s.schluessel.as_deref() == Some(name.as_str())).unwrap().feld;
    let linie = blatt_neu.marks.iter().any(|m| matches!(m, Mark::Path(q, 0x536b79, w) if *w > 0. && q.iter().any(|x| null.weiter(0.5).enthaelt(*x))));
    assert!(linie, "Hinweislinie fehlt");
    // Zwei Schritte zurück: erst die Wand, dann das Versetzen.
    p.history(false);
    assert_eq!(schild(&blatt(&p), &name).text, "4,00");
    p.history(false);
    assert!(p.book.texte.lagen.is_empty());
    nahe(schild(&blatt(&p), &name).ort, vorher.ort);
    p.history(true);
    assert_eq!(p.book.texte.lagen.len(), 1);
}

#[test]
fn handlage_gilt_in_jedem_massstab_und_laesst_sich_loesen() {
    let (mut p, mass, _) = wohnhaus();
    let id = versetzen(&mut p, mass);
    for scale in [20, 50, 100, 200] {
        p.book.meta.scale = scale;
        let d = blatt(&p);
        let s = schild(&d, &format!("mass:{mass}"));
        assert!(s.ort.dist(ORT) < 2e-3 && s.frei, "1:{scale} {s:?}");
    }
    // Ein zweites Versetzen ändert dieselbe Handlage.
    assert_eq!(versetzen(&mut p, mass), id);
    Auftrag::SchildLoesen { id }.ausfuehren(&mut p).unwrap();
    assert!(p.book.texte.is_empty());
    assert!(Auftrag::SchildLoesen { id }.ausfuehren(&mut p).is_err());
}

#[test]
fn speichern_und_altes_projekt() {
    let (mut p, mass, _) = wohnhaus();
    // Ein Projekt ohne Handlage bekommt kein neues Feld.
    assert!(!serde_json::to_string(&p.book).unwrap().contains("\"lagen\""));
    versetzen(&mut p, mass);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.texte, p.book.texte);
    let d = grundriss(&doc, &book, &book.meta, EG).unwrap();
    nahe(schild(&d, &format!("mass:{mass}")).ort, ORT);
    // Texte aus der Zeit vor PLN-07 bleiben lesbar.
    let alt: super::Texte = serde_json::from_value(json!({})).unwrap();
    assert!(alt.is_empty());
}

#[test]
fn agent_versetzt_ueber_denselben_auftrag() {
    let (mut p, mass, _) = wohnhaus();
    let f = fachauftraege::finde("beschriftung").unwrap();
    let ansicht = json!({"grundriss": {"ebene": EG}});
    let lage = |schild: &str| json!({"op": "schild_versetzen", "lage": {"ansicht": ansicht, "schild": schild,
        "anker": {"x": 2.0, "y": 8.0}, "ort": {"x": ORT.x, "y": ORT.y}}});
    let auftrag = lage(&format!("mass:{mass}")).to_string();
    let daten: Value = (f.auszug)(&p).unwrap();
    assert!(daten["grundriss"]["eintraege"].as_array().is_some_and(|l| !l.is_empty()), "{daten}");
    let vor = p.book.clone();
    let v = (f.vorschau)(&p, &auftrag).unwrap();
    assert_eq!(v.betroffen, ["4,00"]);
    assert_eq!(p.book, vor, "Die Vorschau ändert nichts");
    (f.ausfuehren)(&mut p, &auftrag).unwrap();
    let id = *p.book.texte.lagen.keys().next().unwrap();
    // Dasselbe Ergebnis wie von Hand.
    let vom_agenten = p.book.texte.clone();
    p.history(false);
    versetzen(&mut p, mass);
    assert_eq!(p.book.texte.lagen.len(), 1);
    nahe(p.book.texte.lagen[&id].ort, vom_agenten.lagen[&id].ort);
    nahe(p.book.texte.lagen[&id].anker, vom_agenten.lagen[&id].anker);
    // Unbekannte Beschriftungen und fremde Vorgänge weist er zurück.
    assert!((f.vorschau)(&p, &lage("mass:999999").to_string()).is_err());
    assert!((f.vorschau)(&p, r#"{"op":"loeschen","id":1}"#).is_err());
}

// ---- Bildschirm ----

fn bild(c: &Context, p: &mut Plan) {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.));
    let _ = c.run(RawInput { screen_rect: Some(screen), ..Default::default() }, |c| p.ui(c));
}

/// „Hochpunkt“ und „Tiefpunkt“ standen im Kellerplan nur zum Teil im Bild.
#[test]
fn kellertexte_stehen_vollstaendig_im_bild() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    let (doc, book) = crate::fensterprobe::kellerbild::am_hang();
    p.load_project(doc, book, "Keller");
    p.perspective = false;
    for v in crate::fensterprobe::kellerbild::auftraege() {
        crate::fensterprobe::kellerbild::tu(&mut p, &v);
    }
    p.fit = true;
    for _ in 0..4 {
        bild(&c, &mut p);
    }
    let blick = p.blick(Ansicht::Grundriss { ebene: 0 }).expect("Grundriss");
    for wort in ["Hochpunkt", "Tiefpunkt"] {
        let s = blick.schilder.iter().find(|s| s.text.starts_with(wort)).expect(wort);
        assert!(s.frei && p.area.contains_rect(s.feld.rahmen()), "{wort}: {:?} in {:?}", s.feld, p.area);
    }
    let frei: Vec<_> = blick.schilder.iter().filter(|s| s.frei).collect();
    for (i, a) in frei.iter().enumerate() {
        for b in &frei[i + 1..] {
            assert!(!a.feld.trifft(&b.feld), "„{}“ und „{}“", a.text, b.text);
        }
    }
}

/// Vor dem ersten Lauf festgelegt: Ein Bild bei 60 Hz dauert 16,7 ms. Die
/// Anordnung darf davon im Median 4 ms brauchen, keine Ansicht mehr als 8 ms.
/// Läuft allein, weil gleichzeitige Tests die Messung verfälschen:
/// `cargo test --release referenzhotel_bleibt_fluessig -- --ignored`
#[test]
#[ignore = "Zeitmessung, einzeln ausführen"]
fn referenzhotel_bleibt_fluessig() {
    let c = Context::default();
    // Lädt die Schriften in den Bildschirm dieses Tests.
    drop(Box::new(Plan::new(&c)));
    let mut p = bauen(&LISTE[2]).unwrap();
    p.perspective = false;
    let mut mediane = Vec::new();
    for ix in 0..p.book.house.as_ref().unwrap().levels.len() {
        geschoss(&mut p, ix).unwrap();
        p.fit = true;
        for _ in 0..3 {
            bild(&c, &mut p);
        }
        let mut t: Vec<f64> = (0..21)
            .map(|_| {
                super::bildschirm::DAUER.set(0.);
                bild(&c, &mut p);
                super::bildschirm::DAUER.get()
            })
            .collect();
        t.sort_by(f64::total_cmp);
        assert!(t[10] > 0., "Geschoss {ix} wurde nicht angeordnet");
        let texte = p.blick(Ansicht::Grundriss { ebene: ix }).map_or(0, |b| b.schilder.len());
        println!("Geschoss {ix}: {texte} Texte, Median {:.2} ms, längste {:.2} ms", t[10], t[20]);
        mediane.push(t[10]);
    }
    mediane.sort_by(f64::total_cmp);
    // Ohne Optimierung sagt die Zeit nichts über das ausgelieferte Programm.
    if !cfg!(debug_assertions) {
        assert!(mediane[mediane.len() / 2] <= 4., "Median {mediane:?} ms");
        assert!(mediane[mediane.len() - 1] <= 8., "Langsamste Ansicht {mediane:?} ms");
    }
}

/// Auf dem Papier wandert ein Text höchstens so weit, dass die Hinweislinie
/// noch zuzuordnen ist.
#[test]
fn hinweislinien_bleiben_im_hotel_kurz() {
    let p = bauen(&LISTE[2]).unwrap();
    let mut m = p.book.meta.clone();
    m.scale = 100;
    for ix in 0..p.book.house.as_ref().unwrap().levels.len() {
        let d = grundriss(&p.doc, &p.book, &m, ix).unwrap();
        let weit: Vec<f64> = d.schilder.iter().map(|s| s.ort.dist(s.anker) * 10.).collect();
        let lang = weit.iter().filter(|w| **w > 60.).count();
        // Höchstens jeder zwanzigste Text steht mehr als 6 cm vom Bezug entfernt.
        assert!(lang * 20 <= weit.len(), "Geschoss {ix}: {lang} von {}", weit.len());
    }
}
