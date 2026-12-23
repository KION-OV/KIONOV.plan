use super::*;
use crate::ids::Pruefung;
use std::time::Instant;

fn bild(c: &Context, mut add: impl FnMut(&Context)) {
    let _ = c.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
            focused: true,
            ..Default::default()
        },
        |c| add(c),
    );
}
/// Zeichnet, bis der Hintergrundlauf fertig ist.
fn ergebnis(p: &mut Pruefung, m: &Model) -> String {
    let c = Context::default();
    let _ = Plan::new(&c);
    let start = Instant::now();
    while p.kurzfassung().is_none() {
        assert!(start.elapsed() < Duration::from_secs(60));
        bild(&c, |c| {
            CentralPanel::default().show(c, |ui| {
                p.ui(ui, Some((m.fingerprint.as_str(), &m.fakten)), true);
            });
        });
        std::thread::sleep(Duration::from_millis(5));
    }
    p.kurzfassung().unwrap()
}
fn pruefe(m: &Model, rules: &[Rule]) -> String {
    let mut p = Pruefung::default();
    p.laden("Probe", write(rules).as_bytes()).unwrap();
    ergebnis(&mut p, m)
}

#[test]
fn genau_fuenf_fehlende_einzelwerte_mit_guid_und_ids_rueckweg() {
    let bytes = include_bytes!("../../../Test/IFC-02/04-Achsen-verschachtelt.ifc");
    let model = modell::read(bytes.to_vec(), &AtomicBool::new(false)).unwrap();
    let rules = profile(true);
    assert_eq!(read(write(&rules).as_bytes()).unwrap(), rules);
    // Fünf Eigenschaften der einzigen Wand #27 fehlen, sonst nichts.
    let text = pruefe(&model, &rules);
    assert_eq!(text.lines().count(), 5, "{text}");
    assert!(text
        .lines()
        .all(|z| z.starts_with(&format!("Fehlt {:022} ", 27))));
    if std::env::var_os("KIONOV_IFC_BELEGE").is_some() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Koordination");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Wandprofil.ids"), write(&rules)).unwrap();
    }
}
#[test]
fn fensterprofil_am_eigenen_export_mit_datentyp_und_sollwert() {
    let d = crate::beispiel::haus();
    let mut b = Book::default();
    b.meta.lang = 3;
    let raw = crate::ifc::write(&d, &b, &b.meta).unwrap();
    let m = modell::read(raw.into_bytes(), &AtomicBool::new(false)).unwrap();
    let mut rules = profile(false);
    let text = pruefe(&m, &rules);
    assert!(text.lines().count() >= 3);
    assert!(text.lines().all(|z| z.starts_with("Erfüllt ")), "{text}");
    rules[0].needs[0].value = Some("999".into());
    assert!(pruefe(&m, &rules).contains("Verletzt "));
    rules[0].needs[0].value = None;
    rules[0].needs[0].data_type = "IFCBOOLEAN".into();
    assert!(pruefe(&m, &rules).contains("Verletzt "));
}
#[test]
fn projektprofil_bleibt_eng_die_pruefung_liest_mehr() {
    let xml = write(&profile(true));
    let optional = xml.replace("cardinality=\"required\"", "cardinality=\"optional\"");
    let material = xml.replace("ids:property ", "ids:material ");
    assert!(read(optional.as_bytes()).is_err());
    assert!(read(material.as_bytes()).is_err());
    let mut e = Editor::default();
    e.ids_laden("Optional", optional.as_bytes()).unwrap();
    assert!(e.pruefung.geladen());
    assert!(e.settings.requirements.rules.is_empty());
    assert!(e.hint.contains("laufende Sitzung"));
    // Eine einfache IDS wird zusätzlich für das Projekt vorgemerkt.
    e.ids_laden("Wand", xml.as_bytes()).unwrap();
    assert_eq!(e.settings.requirements.rules, profile(true));
    assert!(e.hint.is_empty());
    // Eine beschädigte Datei lässt die geladene Prüfung stehen.
    assert!(e.ids_laden("Kaputt", b"<ids").is_err());
    assert!(e.pruefung.geladen());
}
#[test]
fn gegenprobe_je_programm_getrennt() {
    let mut req = Requirements::default();
    req.trials[0].version = "Synthetische Eingabe".into();
    req.trials[0].values[0] = "6000".into();
    assert_eq!(req.trials[1], Trial::default());
    assert_eq!(MEASURES.len(), 10);
}
#[test]
fn sprung_zum_bauteil_waehlt_es_im_grundriss_und_behaelt_die_ids() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.doc = crate::beispiel::haus();
    p.select(None);
    let wand = p
        .doc
        .items
        .iter()
        .find(|i| i.kind == crate::kern::Kind::Wall)
        .unwrap()
        .id;
    let book = &p.book;
    let guid = crate::ifc::global_id(
        &book.meta.uid,
        "WALL",
        &book.identity.key(&format!("item/{wand}")),
    );
    p.open_references();
    p.references
        .ids_laden("Wand", write(&profile(true)).as_bytes())
        .unwrap();
    p.references.tab = 5;
    // Eine vorgemerkte Vereinbarung darf der Sprung nicht verwerfen.
    p.references.sprung = Some(guid.clone());
    bild(&c, |c| p.references_ui(c));
    assert!(p.references.open);
    assert!(p.references.error.contains("übernehmen oder verwerfen"));
    assert_eq!(p.sel, None);

    p.references.settings = p.book.references.clone();
    p.references.sprung = Some("0000000000000000000027".into());
    bild(&c, |c| p.references_ui(c));
    assert!(p.references.open);
    assert!(p.references.error.contains("kein auswählbares Bauteil"));

    p.references.sprung = Some(guid);
    bild(&c, |c| p.references_ui(c));
    assert!(!p.references.open);
    assert_eq!(p.sel, Some(wand));
    assert!(p.fit);
    p.open_references();
    assert!(p.references.pruefung.geladen());
    assert_eq!(p.references.tab, 5);
}
#[test]
fn bauteil_ohne_koerper_bleibt_ohne_leere_ansicht() {
    let mut e = Editor::default();
    e.sample().unwrap();
    let vorher = e.selection.clone();
    e.ids_zeigen(0, "0000000000000000000016".into());
    assert_eq!(e.selection, vorher);
    assert!(e.hint.contains("keine eigene Geometrie"));
    e.ids_zeigen(0, "0000000000000000000027".into());
    assert!(e.view.solo && e.view.layer == 1);
    assert!(e.selection.ends_with("27") && e.hint.is_empty());
}
