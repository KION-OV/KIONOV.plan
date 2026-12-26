//! SAN-06 · Prüffälle zum Strangschema. Das Netz ist von Hand angelegt und
//! der Erwartungswert steht im Bericht `Test/SAN-06/Strangschema.md`.
use super::ableitung::{Medium, Zuordnung};
use super::beispiel::{nennweite, vorgaenge, wahl};
use super::blatt::{Blatt, Wahl};
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::netze::trinkwasser::strangbeispiel;
use crate::trinkwasser::block::Stufe;
use eframe::egui::Context;

mod agent;
mod bedienung;

/// Wohnhaus mit UG, EG und OG und dem Strangbeispiel, noch ohne Angaben.
fn haus() -> (Doc, Book) {
    let (d, mut b) = crate::wohnhaus::project().unwrap();
    b.network = strangbeispiel(&b).unwrap();
    let warm = b.trinkwasser.warm.entry(2).or_default();
    warm.kreis.bezug = [45, 46, 47].map(|n: u32| n.to_string()).into();
    (d, b)
}
/// Mit allen Angaben des Beispiels.
fn haus_mit_angaben() -> (Doc, Book) {
    let (d, b) = haus();
    let (b, _) = Vorgang::alle(&vorgaenge(), &d, &b).unwrap();
    (d, b)
}
fn plan((d, b): (Doc, Book)) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.show_residence(d, b);
    p.entry.open = false;
    p.konto.ohne_ki();
    p
}
/// Strang der Entnahmestelle über seine kleinste Strecke, `None` für direkt.
fn zu(s: &Schema, id: u32) -> Result<Option<u32>, String> {
    let p = s.stellen.iter().find(|p| p.id == id).unwrap();
    match &p.zuordnung {
        Zuordnung::Strang(i, _) => Ok(Some(s.straenge[*i].anker())),
        Zuordnung::Direkt => Ok(None),
        Zuordnung::Offen(grund) => Err(grund.clone()),
    }
}
fn strang(s: &Schema, strecke: u32) -> &super::ableitung::Strang {
    &s.straenge[s.teil(strecke).unwrap().0]
}
fn offen(s: &Schema) -> Vec<&str> {
    let m = s.meldungen.iter().filter(|m| m.stufe == Stufe::Offen);
    m.map(|m| m.text.as_str()).collect()
}
fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// Jede Entnahmestelle im Geschoss steht am richtigen Strang.
#[test]
fn handfall_entnahmestellen_am_richtigen_strang() {
    let (d, b) = haus_mit_angaben();
    let s = Schema::neu(&d, &b);
    let soll: [(u32, usize, Option<u32>); 11] = [
        // Kalt: Strang A ab Strecke 33, Strang B ab Strecke 36.
        (9, 0, None),
        (10, 1, Some(33)),
        // 0,80 m neben Strang A und 2,20 m neben Strang B, aber an B angeschlossen.
        (11, 1, Some(36)),
        // Hinter dem Verzug, weiterhin Strang B.
        (12, 1, Some(36)),
        (13, 2, Some(33)),
        (14, 2, Some(36)),
        // Warm: ein Strang ab Strecke 46.
        (20, 1, Some(46)),
        (21, 2, Some(46)),
        // Schmutzwasser: Falleitung ab Strecke 52, Bodenablauf an der Sammelleitung.
        (28, 1, Some(52)),
        (29, 2, Some(52)),
        (30, 0, None),
    ];
    for (id, geschoss, anker) in soll {
        assert_eq!(zu(&s, id), Ok(anker), "Entnahmestelle {id}");
        let p = s.stellen.iter().find(|p| p.id == id).unwrap();
        assert_eq!(p.geschoss, geschoss, "Entnahmestelle {id}");
        assert_eq!(p.ebene, b.level_name(geschoss));
    }
    // Nicht angeschlossen: offen mit Grund und als Befund.
    assert_eq!(zu(&s, 15), Err("nicht mit Übergabe verbunden".into()));
    assert!(offen(&s)
        .iter()
        .any(|t| t.contains("Entnahmestelle 15 Außenzapfstelle")));
    assert_eq!(s.stellen.len(), 12);
    assert_eq!(s.straenge.len(), 4);
}

/// Längen, Höhen und Verzug gegen die Handrechnung aus dem Bericht.
#[test]
fn handfall_straenge_hoehen_und_verzug() {
    let (d, b) = haus_mit_angaben();
    let s = Schema::neu(&d, &b);
    let h = b.house.as_ref().unwrap();
    let z = [h.z(0), h.z(1), h.z(2)];
    let ebenen: Vec<f64> = s.ebenen.iter().map(|e| e.oben).collect();
    assert_eq!(ebenen, z);

    let a = strang(&s, 34);
    assert_eq!((a.kennzeichen.as_str(), a.fest), ("K-A", true));
    assert_eq!(a.strecken(), [33, 34]);
    assert!(a.verzuege.is_empty() && a.ueber.is_none());
    assert!(nah(a.unten(), z[0] + 1.6) && nah(a.oben(), z[2] + 0.3));

    let k = strang(&s, 38);
    assert_eq!((k.kennzeichen.as_str(), k.fest), ("PWC 01.1", false));
    assert_eq!(k.strecken(), [36, 37, 38]);
    assert_eq!(k.teile.len(), 2);
    assert_eq!(k.verzuege.len(), 1);
    // Verzug von x = 10,40 nach x = 11,40 auf gleicher Höhe.
    assert!(nah(k.verzuege[0].laenge, 1.));
    assert!(nah(k.verzuege[0].hoehe, z[1] + 0.3));
    assert_eq!(k.verzuege[0].ebene, b.level_name(1));

    // Zirkulation nur im gewählten Umlauf 45, 46, 47.
    let rueck: Vec<u32> = s
        .leitungen
        .iter()
        .filter(|l| l.1.ruecklauf.is_some())
        .map(|l| *l.0)
        .collect();
    assert_eq!(rueck, [45, 46, 47]);

    let f = strang(&s, 54);
    assert_eq!(f.kennzeichen, "S-1");
    assert_eq!(f.strecken(), [52, 53, 54, 55]);
    assert!(f.lueftung);
    assert!(nah(f.unten(), z[0] - 0.7) && nah(f.oben(), z[2] + 4.));
    // Seitlich 1,00 m, in der Höhe 0,02 m.
    assert!(nah(f.verzuege[0].laenge, 1f64.hypot(0.02)));

    let medien: Vec<Medium> = s.netze.iter().map(|n| n.medium).collect();
    assert_eq!(medien, [Medium::Kalt, Medium::Warm, Medium::Schmutz]);
}

/// Was fehlt, steht als offen da. Gezeichnetes Maß ist kein Beleg.
#[test]
fn fehlende_angaben_bleiben_offen() {
    let (d, b) = haus();
    let s = Schema::neu(&d, &b);
    assert_eq!(s.netze[0].medium, Medium::Offen);
    assert!(offen(&s).iter().any(|t| t.contains("Medium offen")));
    assert!(s
        .leitungen
        .values()
        .all(|l| l.mass.dn.is_none() && l.gezeichnet > 0.));
    assert_eq!(s.leitungen[&33].mass.kurz(), "DN offen");
    assert!(s.straenge.iter().all(|x| !x.fest));
    let namen: Vec<&str> = s.straenge.iter().map(|x| x.kennzeichen.as_str()).collect();
    assert_eq!(namen, ["PW 01.1", "PW 01.2", "PWH 02.1", "SW 01.1"]);

    let (d, b) = haus_mit_angaben();
    let s = Schema::neu(&d, &b);
    let m = &s.leitungen[&46];
    assert_eq!(m.mass.kurz(), "DN 20");
    assert!(m.mass.text().contains("Synthetischer Prüfwert"));
    assert_eq!(m.ruecklauf.as_ref().unwrap().kurz(), "DN 12");
    // Strecke 44 und der Rücklauf an 45 sind im Beispiel absichtlich offen.
    assert_eq!(s.leitungen[&44].mass.kurz(), "DN offen");
    let texte = offen(&s);
    assert!(texte.contains(&"Trinkwasser 01 · Nennweite offen an Strecke 44."));
    assert!(texte.contains(&"Trinkwasser 02 · Nennweite der Zirkulation offen an Strecke 45."));
}

#[test]
fn medium_widerspricht_den_warmwasserangaben() {
    let (d, b) = haus();
    let v = Vorgang::Medium {
        netz: 2,
        angabe: wahl("medium", "kalt"),
    };
    let s = Schema::neu(&d, &v.anwenden(&d, &b).unwrap().0);
    assert_eq!(s.netze[1].medium, Medium::Offen);
    assert!(offen(&s).iter().any(|t| t.contains("Als kalt gewählt")));
}

/// Ein Kennzeichen hinter dem Verzug trennt den Strang dort.
#[test]
fn eigenes_kennzeichen_trennt_am_verzug() {
    let (d, b) = haus_mit_angaben();
    let v = Vorgang::Kennzeichen {
        strecke: 38,
        angabe: wahl("kennzeichen", "K-C"),
    };
    let (neu, _) = v.anwenden(&d, &b).unwrap();
    let s = Schema::neu(&d, &neu);
    assert_eq!(strang(&s, 36).strecken(), [36]);
    let c = strang(&s, 38);
    assert_eq!((c.kennzeichen.as_str(), c.strecken()), ("K-C", vec![38]));
    let davor = &s.straenge[c.ueber.unwrap()];
    assert_eq!(davor.anker(), 36);
    // Die Spüle hängt am Verzug und damit noch am unteren Strang.
    assert_eq!(zu(&s, 12), Ok(Some(36)));
    assert_eq!(zu(&s, 14), Ok(Some(38)));
    // Dasselbe Kennzeichen geht nur einmal, auch in anderer Schreibweise.
    let v = Vorgang::Kennzeichen {
        strecke: 36,
        angabe: wahl("kennzeichen", "k-a"),
    };
    assert!(v.anwenden(&d, &b).unwrap_err().contains("schon vergeben"));
}

/// Ring, schräger Geschosswechsel und Übergabe: lieber offen als geraten.
#[test]
fn uneindeutige_wege_bleiben_offen() {
    let (d, b) = haus_mit_angaben();
    // Beide Stränge im EG verbunden: Der Weg nach oben ist zweideutig.
    let mut ring = b.clone();
    let id = ring.network.probe_verbinden(3, 6, &b);
    let s = Schema::neu(&d, &ring);
    assert!(
        offen(&s).iter().any(|t| t.to_lowercase().contains("ring")),
        "{:?}",
        offen(&s)
    );
    assert!(s.leitungen.contains_key(&id));

    // Zwischen EG und OG 1,50 m seitlich versetzt: kein Strangteil.
    let mut schraeg = b.clone();
    schraeg.network.probe_versetzen(4, 8.9, 1.6, 0.3);
    let s = Schema::neu(&d, &schraeg);
    assert_eq!(
        zu(&s, 13),
        Err("Strecke 34 wechselt das Geschoss schräg".into())
    );
    assert_eq!(zu(&s, 10), Ok(Some(33)));

    // Ohne Übergabe ist jede Entnahmestelle des Netzes offen.
    let mut ohne = b.clone();
    ohne.network.probe_entfernen(1);
    let s = Schema::neu(&d, &ohne);
    for id in [9, 10, 11, 12, 13, 14] {
        assert_eq!(zu(&s, id), Err("Übergabe fehlt".into()));
    }
    // Die anderen Netze bleiben davon unberührt.
    assert_eq!(zu(&s, 21), Ok(Some(46)));

    // Getrennte Anschlussleitung.
    let mut ab = b.clone();
    ab.network.probe_trennen(41);
    let s = Schema::neu(&d, &ab);
    assert_eq!(zu(&s, 11), Err("nicht mit Übergabe verbunden".into()));
}

/// Eine Anschlussleitung durch genau eine Decke ist kein Strang.
#[test]
fn anschluss_durch_die_decke_ist_kein_strang() {
    let (d, mut b) = haus();
    // Entnahmestelle im EG lotrecht über der Übergabe, ohne weiteren Abzweig.
    let ort = (1, crate::kern::Pt::new(7.4, 2.6), 0.6);
    let mut g = b.network.clone();
    let id = g
        .entnahme_anschliessen(&b, 1, 1, ort, "Direkt über der Übergabe")
        .unwrap();
    b.network = g;
    let s = Schema::neu(&d, &b);
    assert_eq!(zu(&s, id), Ok(None));
    assert_eq!(s.straenge.len(), 4);
}

/// Jede Modelländerung, die das Schema betrifft, macht den Stand veraltet.
#[test]
fn modellaenderung_macht_den_stand_sofort_veraltet() {
    let (d, b) = haus_mit_angaben();
    let (b, _) = Vorgang::Festhalten.anwenden(&d, &b).unwrap();
    let vergleich = |d: &Doc, b: &Book| {
        let k = &b.strangschema;
        Vergleich::neu(k.stand.as_ref(), &Schema::neu(d, b).zeilen())
    };
    assert_eq!(vergleich(&d, &b), Vergleich::Aktuell);
    assert!(Vorgang::Festhalten
        .anwenden(&d, &b)
        .unwrap_err()
        .contains("schon aktuell"));

    let abweichungen = |b: &Book| match vergleich(&d, b) {
        Vergleich::Veraltet(l) => l,
        v => panic!("{v:?}"),
    };
    // Höhe einer Entnahmestelle um 10 cm.
    let mut x = b.clone();
    x.network.probe_versetzen(11, 8.2, 1.6, 0.6);
    let l = abweichungen(&x);
    assert!(
        l.iter()
            .any(|t| t.starts_with("Entnahmestelle 11 · bisher:")),
        "{l:?}"
    );
    assert!(l.iter().any(|t| t.starts_with("Strecke 41 ·")), "{l:?}");
    // Entnahmestelle entfernt.
    let mut x = b.clone();
    x.network.probe_entfernen(11);
    let l = abweichungen(&x);
    assert!(
        l.iter()
            .any(|t| t.starts_with("Entnahmestelle 11 · entfallen:")),
        "{l:?}"
    );
    // Eine neue Nennweite ändert genau eine Zeile.
    let v = Vorgang::Nennweite {
        strecke: 44,
        angabe: nennweite(&[("dn", 15.)]),
    };
    assert_eq!(abweichungen(&v.anwenden(&d, &b).unwrap().0).len(), 1);
    // Eine Änderung ohne Bezug zum Schema lässt den Stand gültig.
    let mut fremd = d.clone();
    fremd.items.pop();
    assert_eq!(vergleich(&fremd, &b), Vergleich::Aktuell);
}

#[test]
fn speichern_laden_und_fremde_felder() {
    let (d, b) = haus_mit_angaben();
    let (b, _) = Vorgang::Festhalten.anwenden(&d, &b).unwrap();
    let name = format!("{}.kplan", crate::ausgabe::uid());
    let path = std::env::temp_dir().join(name);
    crate::modellkern::save(&path, &d, &b, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (d2, b2, _) = geladen.unwrap();
    assert_eq!(b2.strangschema, b.strangschema);
    assert_eq!(Schema::neu(&d2, &b2), Schema::neu(&d, &b));
    let v = Vergleich::neu(
        b2.strangschema.stand.as_ref(),
        &Schema::neu(&d2, &b2).zeilen(),
    );
    assert_eq!(v, Vergleich::Aktuell);
    // Ein Projekt ohne Angaben bekommt kein neues Feld.
    let (_, leer) = haus();
    assert!(!serde_json::to_string(&leer)
        .unwrap()
        .contains("\"strangschema\""));
    assert!(serde_json::from_str::<Strangschema>(r#"{"unsinn":1}"#).is_err());
}

#[test]
fn aufraeumen_entfernt_nur_verwaiste_angaben() {
    let (d, b) = haus_mit_angaben();
    assert!(Vorgang::Aufraeumen.anwenden(&d, &b).is_err());
    let mut x = b.clone();
    x.network.probe_entfernen(11);
    let s = Schema::neu(&d, &x);
    assert!(s
        .meldungen
        .iter()
        .any(|m| m.text.contains("Nennweite an Strecke 41")));
    let (neu, _) = Vorgang::Aufraeumen.anwenden(&d, &x).unwrap();
    assert!(!neu.strangschema.strecken.contains_key(&41));
    assert_eq!(
        neu.strangschema.strecken.len(),
        b.strangschema.strecken.len() - 1
    );
    assert_eq!(neu.strangschema.straenge, b.strangschema.straenge);
}

/// Ein Fehler in einem Vorgang verwirft alle. Ein Schritt nimmt alle zurück.
#[test]
fn mehrere_vorgaenge_sind_ein_ruecknehmbarer_schritt() {
    let mut p = plan(haus());
    let (vorher, schritte) = (p.book.clone(), p.back.len());
    let mut falsch = vorgaenge();
    falsch.push(Vorgang::Nennweite {
        strecke: 999,
        angabe: nennweite(&[("dn", 15.)]),
    });
    assert!(p
        .strangschema_ausfuehren(&falsch)
        .unwrap_err()
        .contains("Strecke 999"));
    assert_eq!(p.book, vorher);
    p.strangschema_ausfuehren(&vorgaenge()).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_ne!(p.book, vorher);
    p.history(false);
    assert_eq!(p.book, vorher);
}

/// Zeichnung: Jeder Strang, jede Strecke des Strangs und jede Entnahmestelle
/// ist anklickbar, und die Klickstelle führt zu ihr.
#[test]
fn zeichnung_zeigt_alles_und_trifft_richtig() {
    let (d, b) = haus_mit_angaben();
    let s = Schema::neu(&d, &b);
    let blatt = Blatt::neu(&s);
    for p in &s.stellen {
        let feld = blatt.felder.iter().find(|f| f.1 == Wahl::Stelle(p.id));
        let (r, w) = feld.unwrap_or_else(|| panic!("Entnahmestelle {} fehlt", p.id));
        assert_eq!(blatt.treffer(r.center()), Some(*w));
    }
    // Entnahmestellen überdecken sich nicht.
    let felder: Vec<_> = blatt
        .felder
        .iter()
        .filter(|f| matches!(f.1, Wahl::Stelle(_)))
        .collect();
    for (i, a) in felder.iter().enumerate() {
        for b in &felder[i + 1..] {
            assert!(!a.0.shrink(1.).intersects(b.0), "{:?} über {:?}", a.1, b.1);
        }
    }
    for x in &s.straenge {
        assert!(blatt.felder.iter().any(|f| f.1 == Wahl::Strang(x.anker())));
    }
    let flaeche = eframe::egui::Rect::from_min_size(Default::default(), blatt.groesse);
    assert!(blatt.felder.iter().all(|f| flaeche.contains_rect(f.0)));
    // Auch eine Strecke ohne eigenes Feld ist zu finden, hier an Entnahmestelle 14.
    let ort = |w| blatt.orte(&s, w);
    assert_eq!(ort(Wahl::Strecke(44)), ort(Wahl::Stelle(14)));
    assert_eq!(ort(Wahl::Strang(38)), ort(Wahl::Strang(36)));
    for id in s.leitungen.keys() {
        assert!(!ort(Wahl::Strecke(*id)).is_empty(), "Strecke {id}");
    }
    let svg = blatt.svg("Titel <1>", "Stand", false);
    assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
    assert!(svg.contains("Titel &lt;1&gt;"));
    for text in [
        "K-A",
        "S-1",
        "PWC 01.1",
        "DN 25",
        "DN offen",
        "Z DN 12",
        "Verzug 1,00 m",
    ] {
        assert!(svg.contains(text), "{text}");
    }
    // Ein leeres Modell ergibt ein leeres Blatt.
    assert!(Blatt::neu(&Schema::default()).formen.is_empty());
}

#[test]
fn ausgabepaket_enthaelt_bericht_und_zeichnung() {
    let (d, b) = haus();
    let mut leer = b.clone();
    leer.strangschema = Default::default();
    assert!(dateien(&d, &leer).is_empty());
    let (d, b) = haus_mit_angaben();
    let (b, _) = Vorgang::Festhalten.anwenden(&d, &b).unwrap();
    let files = dateien(&d, &b);
    let namen: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(namen, ["Strangschema.txt", "Strangschema.svg"]);
    let text = String::from_utf8(files[0].1.clone()).unwrap();
    for t in [
        "Festgehaltener Stand ist aktuell",
        "Außenzapfstelle",
        "nicht zugeordnet, nicht mit Übergabe verbunden",
        "Keine Bemessung und keine fachliche Freigabe",
    ] {
        assert!(text.contains(t), "{t}\n{text}");
    }
}
