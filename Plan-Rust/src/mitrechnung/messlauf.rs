//! LIVE-01 · Messung am Referenzwohnhaus. Aufruf mit `--mitrechnung-test`.
//!
//! Gemessen werden die Kopie des Projekts, jedes Fach für sich, der ganze Weg
//! vom Schritt bis zum Ergebnis und die Bilder der Oberfläche, während ein
//! künstlich langsames Fach rechnet. Der Bericht nennt die Güte je Fach: Ein
//! Fach ohne Ergebnis hat sein Zeitziel nicht belegt.
use super::{
    dienst::Dienst,
    prueffach::{Art, Prueffach},
    Abbruch, Fach, Guete, Modellstand,
};
use crate::{
    app::Plan,
    referenzgebaeude::bauen,
    referenzwohnhaus::GEBAEUDE,
};
use eframe::egui::{vec2, Context, Pos2, RawInput, Rect};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;

/// Zielwerte in Millisekunden.
pub(super) const ZIEL_KOSTEN: f64 = 300.;
pub(super) const ZIEL_UEBERSCHLAG: f64 = 2000.;
/// Eine Bildlänge bei 60 Bildern je Sekunde. Länger darf die Kopie die
/// Oberfläche nicht anhalten.
pub(super) const ZIEL_KOPIE: f64 = 16.;
const GEDULD: Duration = Duration::from_secs(20);

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e5).round() / 100.
}
/// Median, 95-%-Wert und Höchstwert in Millisekunden.
fn auswerten(mut v: Vec<f64>) -> [f64; 3] {
    v.sort_by(f64::total_cmp);
    let an = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    [an(0.5), an(0.95), an(1.)]
}
fn zeile([median, p95, hoechstens]: [f64; 3], ziel: f64) -> Value {
    json!({"median_ms": median, "p95_ms": p95, "max_ms": hoechstens, "ziel_ms": ziel, "erreicht": p95 <= ziel})
}
fn ziel(f: Fach) -> f64 {
    if f == Fach::Kosten { ZIEL_KOSTEN } else { ZIEL_UEBERSCHLAG }
}
fn bild(c: &Context, p: &mut Plan) {
    let eingabe = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
        focused: true,
        ..Default::default()
    };
    let _ = c.run(eingabe, |c| p.ui(c));
}

pub(super) fn messen(laeufe: usize) -> R<Value> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.show_reference(&GEBAEUDE, bauen(&GEBAEUDE)?);
    p.perspective = false;
    let revision = p.modellrevision();

    let kopien = (0..laeufe.max(1) * 4).map(|_| {
        let t = Instant::now();
        let k = std::hint::black_box((p.doc.clone(), p.book.clone()));
        let dauer = ms(t.elapsed());
        drop(k);
        dauer
    });
    let kopie = auswerten(kopien.collect());

    let modell = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision };
    let mut faecher = serde_json::Map::new();
    for r in super::rechner() {
        let mut zeiten = vec![];
        let mut guete = Guete::Offen;
        for _ in 0..laeufe.max(1) {
            let t = Instant::now();
            let s = r.rechne(&modell, &Abbruch::default())?.ok_or("Ein Fach brach ohne Anlass ab.")?;
            zeiten.push(ms(t.elapsed()));
            guete = s.guete;
        }
        let mut v = zeile(auswerten(zeiten), ziel(r.fach()));
        v["guete"] = json!(format!("{guete:?}"));
        faecher.insert(format!("{:?}", r.fach()), v);
    }

    // Vom Schritt bis zum letzten Ergebnis, einschließlich der Ruhezeit.
    p.mitrechnung.dienst = Dienst::default();
    let beginn = Instant::now();
    while !p.mitrechnung.dienst.fertig(revision) {
        if beginn.elapsed() > GEDULD {
            return Err("Der Rechendienst wird nicht fertig.".into());
        }
        p.mitrechnung.dienst.takt(revision, &p.doc, &p.book, None);
        std::thread::sleep(Duration::from_millis(2));
    }
    let gesamt = ms(beginn.elapsed());

    // Bilder ohne und mit laufender Rechnung am selben Modell.
    let bilder = |p: &mut Plan| {
        (0..40)
            .map(|_| {
                let t = Instant::now();
                bild(&c, p);
                ms(t.elapsed())
            })
            .collect::<Vec<_>>()
    };
    for _ in 0..5 {
        bild(&c, &mut p);
    }
    let ruhig = auswerten(bilder(&mut p));
    let langsam = Prueffach::neu(Fach::Tragwerk, Art::Zaehlen, GEDULD);
    p.mitrechnung.dienst = Dienst::mit(vec![std::sync::Arc::new(langsam.clone())]);
    p.mitrechnung.dienst.ruhe = Duration::ZERO;
    let belastet = auswerten(bilder(&mut p));
    if p.mitrechnung.dienst.laeufe() != 1 {
        return Err("Das langsame Prüffach lief nicht während der Bildmessung.".into());
    }
    // Ein neuer Schritt bricht den langsamen Lauf ab.
    p.projektschritt(false);
    if p.modellrevision() == revision {
        return Err("Der letzte Schritt lässt sich nicht zurücknehmen.".into());
    }
    let t = Instant::now();
    let abbrueche = &langsam.zaehler.abgebrochen;
    while super::prueffach::Zaehler::lesen(abbrueche) == 0 {
        if t.elapsed() > GEDULD {
            return Err("Der alte Lauf bricht nicht ab.".into());
        }
        bild(&c, &mut p);
    }
    let abbruch = ms(t.elapsed());

    Ok(json!({
        "modell": GEBAEUDE.name,
        "bauteile": p.book.house.as_ref().map_or(p.doc.items.len(), |h| {
            (0..h.levels.len()).map(|i| h.doc(&p.doc, i).items.len()).sum()
        }),
        "optimiert": !cfg!(debug_assertions),
        "kopie": zeile(kopie, ZIEL_KOPIE),
        "faecher": faecher,
        "alle_faecher_ms": gesamt,
        "bild_ohne_rechnung_ms": ruhig,
        "bild_mit_langsamer_rechnung_ms": belastet,
        "abbruch_nach_schritt_ms": abbruch,
    }))
}

/// Schreibt den Bericht und meldet verfehlte Ziele als Fehler.
pub(crate) fn run() -> R<()> {
    let v = messen(10)?;
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/LIVE-01");
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    std::fs::write(ordner.join("Messung.json"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    super::energie::messung::run()?; // LIVE-03: alle Referenzgebäude
    match verfehlt(&v) {
        z if z.is_empty() => Ok(()),
        z => Err(format!("Zeitziel verfehlt: {}.", z.join(", "))),
    }
}
pub(super) fn verfehlt(v: &Value) -> Vec<String> {
    let mut z = vec![];
    if v["kopie"]["erreicht"] != true {
        z.push("Kopie".to_owned());
    }
    for (name, f) in v["faecher"].as_object().into_iter().flatten() {
        if f["erreicht"] != true {
            z.push(name.clone());
        }
    }
    z
}
