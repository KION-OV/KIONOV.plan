//! STR-01 · Abnahme Tragangaben. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/STR-01/Tragangaben.md
//!
//! Prüfhaus, Achsmaße in m, zwei Geschosse mit je fünf Wänden, unten 1 bis 5,
//! oben 6 bis 10. Dazu im Obergeschoss Stütze S-01, Träger T-01, Decke D-01
//! und ein Satteldach.
use super::auftrag::Zahlen;
use super::bauteile::{bauteile, Bauteil};
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach;
use crate::gebaeude::House;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::platte::boden::Foot;
use crate::platte::decke as platte_decke;
use crate::stuetze;
use eframe::egui;

mod eingabe;

fn wandteil(id: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        thick: 0.2,
        height: 3.,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn rechteck(a: (f64, f64), b: (f64, f64)) -> Vec<Pt> {
    vec![
        Pt::new(a.0, a.1),
        Pt::new(b.0, a.1),
        Pt::new(b.0, b.1),
        Pt::new(a.0, b.1),
    ]
}
/// Zwei Geschosse, nur Wände und Platten.
pub(crate) fn rohbau() -> Box<Plan> {
    let doc = Doc {
        items: vec![
            wandteil(1, (0., 0.), (10., 0.)),
            wandteil(2, (10., 0.), (10., 6.)),
            wandteil(3, (10., 6.), (0., 6.)),
            wandteil(4, (0., 6.), (0., 0.)),
            wandteil(5, (4., 0.), (4., 6.)),
        ],
    };
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let book = Book {
        house: Some(h),
        ..Default::default()
    };
    let mut p = Box::new(Plan::new(&egui::Context::default()));
    p.load_project(doc, book, "STR-01 Prüfhaus");
    p
}
fn stuetze_setzen(p: &mut Plan) {
    stuetze::Auftrag::Stuetzen {
        ebene: 1,
        typ: "S-STB30".into(),
        punkte: vec![Pt::new(7., 3.)],
        drehung: 0.,
    }
    .ausfuehren(p)
    .unwrap();
}
/// Prüfhaus mit allen Bauteilarten.
fn haus() -> Box<Plan> {
    let mut p = rohbau();
    stuetze_setzen(&mut p);
    stuetze::Auftrag::Traeger {
        ebene: 1,
        typ: "T-STB30-50".into(),
        a: Pt::new(4., 3.),
        b: Pt::new(10., 3.),
        unter_decke: 0.,
    }
    .ausfuehren(&mut p)
    .unwrap();
    platte_decke::Auftrag::Anlegen {
        ebene: 1,
        typ: "GD01@1".into(),
        kontur: rechteck((1., 1.), (3., 5.)),
        unterkante: 0.,
    }
    .ausfuehren(&mut p)
    .unwrap();
    let ring = rechteck((-0.1, -0.1), (10.1, 6.1));
    let d = dach::Dach {
        id: "dach-probe".into(),
        name: "Probedach".into(),
        level: p.book.identity.part("storey", 1),
        traufe: 3.4,
        ueberstand: 0.5,
        typ: dach::TYPEN[0].key.into(),
        form: dach::Form::Sattel,
        umriss: ring.clone(),
        teile: vec![dach::Teil {
            ring,
            kanten: vec![
                dach::Kante::Traufe,
                dach::Kante::Giebel,
                dach::Kante::Traufe,
                dach::Kante::Giebel,
            ],
            neigung: 30.,
            profil: None,
        }],
        gauben: vec![],
        ablaeufe: vec![],
        flaechen: vec![],
        waende: false,
        attika: None,
        traufholz: Default::default(),
    };
    p.dach_setzen(dach::Aenderung::Neu(d)).unwrap();
    p
}
fn teile(p: &Plan) -> Vec<Bauteil> {
    bauteile(&p.doc, &p.book)
}
fn zahlen(p: &Plan) -> Zahlen {
    Zahlen::aus(&teile(p), &p.book.tragangaben)
}
fn angeben(teile: &[String], tragend: bool, quelle: &str, stand: &str) -> Auftrag {
    Auftrag::Angeben {
        teile: teile.to_vec(),
        tragend,
        quelle: quelle.into(),
        stand: stand.into(),
    }
}
fn belegt(teile: &[String], tragend: bool) -> Auftrag {
    angeben(teile, tragend, "Synthetischer Tragwerksplan", "Index B")
}

/// Wände, Decken, Stütze, Träger und Dach stehen je einmal in der Liste.
/// Ohne Angabe ist alles ungeklärt, auch eine tragend geplante Wand.
#[test]
fn alles_beginnt_ungeklaert() {
    let mut p = haus();
    let mut book = p.book.clone();
    book.feet.insert(1, Foot::Tragabsicht);
    let doc = p.doc.clone();
    p.try_commit_all(doc, book, false).unwrap();
    let t = teile(&p);
    let mut titel: Vec<&str> = t.iter().map(|t| t.titel.as_str()).collect();
    titel.sort_unstable();
    let decke = format!("Decke über {}", p.book.level_name(0));
    let mut soll: Vec<String> = (1..=10).map(|i| format!("Wand {i}")).collect();
    soll.extend(
        [
            "Unterste Platte",
            decke.as_str(),
            "Dachplatte",
            "Decke D-01",
            "Stütze S-01",
            "Träger T-01",
            "Probedach",
        ]
        .map(String::from),
    );
    soll.sort_unstable();
    assert_eq!(titel, soll);
    let mut keys: Vec<_> = t.iter().map(|t| &t.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), t.len(), "Kennungen sind eindeutig");
    let z = zahlen(&p);
    assert_eq!((z.offen, z.tragend, z.nicht), (17, 0, 0));
    let geplant: Vec<_> = t.iter().filter(|t| t.geplant).collect();
    assert_eq!(geplant.len(), 1);
    assert_eq!(geplant[0].key, wand(&p.book, 1));
}

/// Wände und Platten verwenden die Kennung aus der Projektdatei, damit ein
/// Leser die Angabe ohne Umrechnung zuordnen kann.
#[test]
fn kennungen_stimmen_mit_der_projektdatei_ueberein() {
    let p = haus();
    let eintraege = serde_json::to_value(p.book.identity.entries(&p.doc, &p.book)).unwrap();
    let kennung = |slot: String| {
        eintraege
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["slot"] == slot.as_str())
            .unwrap_or_else(|| panic!("{slot} fehlt"))["token"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let t = teile(&p);
    let hat = |titel: &str, slot: &str| {
        let b = t.iter().find(|t| t.titel == titel).unwrap();
        assert_eq!(b.key, kennung(slot.into()), "{titel}");
    };
    for i in 1..=10 {
        hat(&format!("Wand {i}"), &format!("item/{i}"));
    }
    hat("Unterste Platte", "slab/0");
    hat("Dachplatte", "roof-slab");
}

/// Hand und Agent nehmen denselben Weg. Jeder Auftrag ist ein Schritt.
#[test]
fn auftrag_json_und_ruecknahme() {
    let mut p = haus();
    let keys: Vec<String> = teile(&p).into_iter().map(|t| t.key).collect();
    let eins = belegt(&keys[..3], true);
    let mut q = haus();
    q.tragangabe_json(&serde_json::to_string(&eins).unwrap())
        .unwrap();
    eins.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.tragangaben, q.book.tragangaben);
    assert_eq!((zahlen(&p).tragend, zahlen(&p).offen), (3, 14));
    belegt(&keys[..1], false).ausfuehren(&mut p).unwrap();
    assert_eq!((zahlen(&p).tragend, zahlen(&p).nicht), (2, 1));
    Auftrag::Loesen {
        teile: keys[1..2].to_vec(),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let ende = p.book.tragangaben.clone();
    assert_eq!(zahlen(&p).offen, 15);
    for offen in [14, 14, 17] {
        p.history(false);
        assert_eq!(zahlen(&p).offen, offen);
    }
    assert!(p.book.tragangaben.is_empty());
    for _ in 0..3 {
        p.history(true);
    }
    assert_eq!(p.book.tragangaben, ende);
}

/// Ohne Quelle und Stand gibt es keine Angabe. Ungültiges ändert nichts.
#[test]
fn ungueltige_auftraege_aendern_nichts() {
    let mut p = haus();
    let w = vec![wand(&p.book, 1)];
    belegt(&w, true).ausfuehren(&mut p).unwrap();
    let vorher = p.book.tragangaben.clone();
    for falsch in [
        belegt(&[], true),
        belegt(&["item/99".into()], true),
        angeben(&w, true, " ", "Index B"),
        angeben(&w, true, "Statik", ""),
        angeben(&w, true, "Statik\nzwei", "Index B"),
        angeben(&w, true, &"x".repeat(97), "Index B"),
        belegt(&w, true),
        Auftrag::Loesen {
            teile: vec![wand(&p.book, 2)],
        },
    ] {
        assert!(falsch.ausfuehren(&mut p).is_err(), "{falsch:?}");
        assert_eq!(p.book.tragangaben, vorher);
    }
    for falsch in [
        r#"{"auftrag":"freigeben","teile":["item/1"]}"#,
        r#"{"auftrag":"angeben","teile":["item/1"],"tragend":true}"#,
        r#"{"auftrag":"loesen","teile":["item/1"],"immer":true}"#,
    ] {
        assert!(p.tragangabe_json(falsch).is_err(), "{falsch}");
    }
    assert_eq!(p.book.tragangaben, vorher);
}

#[test]
fn vorschau_aendert_nichts() {
    let p = haus();
    let t = teile(&p);
    let keys: Vec<String> = t.iter().map(|t| t.key.clone()).collect();
    let v = belegt(&keys, false)
        .vorschau(&t, &p.book.tragangaben)
        .unwrap();
    assert_eq!((v.vorher.offen, v.nachher.offen), (17, 0));
    assert_eq!(v.nachher.nicht, 17);
    assert!(p.book.tragangaben.is_empty());
}

/// Eine neu gezeichnete Wand oder Stütze mit alter Nummer beginnt ungeklärt.
/// Die Rücknahme des Löschens bringt die Angabe zurück.
#[test]
fn alte_nummer_uebernimmt_keine_angabe() {
    let mut p = rohbau();
    stuetze_setzen(&mut p);
    let teil = stuetze::Teil::Stuetze(1);
    let keys = vec![wand(&p.book, 5), stab(teil)];
    belegt(&keys, true).ausfuehren(&mut p).unwrap();

    stuetze::Auftrag::Entfernen { teil }
        .ausfuehren(&mut p)
        .unwrap();
    assert!(p.book.tragangaben.zu(&keys[1]).is_none());
    p.history(false);
    assert!(p.book.tragangaben.zu(&keys[1]).is_some());
    p.history(true);
    stuetze_setzen(&mut p);
    assert!(p.book.tragwerk.stuetzen.contains_key(&1));
    assert!(p.book.tragangaben.zu(&keys[1]).is_none());

    let wand5 = p.doc.items.iter().find(|i| i.id == 5).unwrap().clone();
    let mut doc = p.doc.clone();
    doc.items.retain(|i| i.id != 5);
    let book = p.book.clone();
    p.try_commit_all(doc, book, false).unwrap();
    let mut doc = p.doc.clone();
    doc.items.push(wand5);
    let book = p.book.clone();
    p.try_commit_all(doc, book, false).unwrap();
    let neu = wand(&p.book, 5);
    assert_ne!(neu, keys[0]);
    assert!(p.book.tragangaben.zu(&neu).is_none());
    p.history(false);
    p.history(false);
    let alt = wand(&p.book, 5);
    assert!(p.book.tragangaben.zu(&alt).is_some());
}

/// Speichern und erneut öffnen. Ältere Projekte haben das Feld nicht.
#[test]
fn speichern_oeffnen_und_alter_bestand() {
    let mut p = haus();
    let keys: Vec<String> = teile(&p).into_iter().map(|t| t.key).collect();
    belegt(&keys[..9], true).ausfuehren(&mut p).unwrap();
    belegt(&keys[9..12], false).ausfuehren(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.tragangaben, p.book.tragangaben);
    let t = bauteile(&doc, &book);
    assert_eq!(t, teile(&p));
    let z = Zahlen::aus(&t, &book.tragangaben);
    assert_eq!((z.tragend, z.nicht, z.offen), (9, 3, 5));

    let ohne = serde_json::to_string(&Book::default()).unwrap();
    assert!(!ohne.contains("tragangaben"));
    let alt: Book = serde_json::from_str(&ohne).unwrap();
    assert!(alt.tragangaben.is_empty());
}

/// Eine Angabe ohne Quelle fällt auch beim Öffnen auf.
#[test]
fn unbelegte_angabe_im_projekt_wird_abgelehnt() {
    let mut t = Tragangaben::default();
    t.pruefe().unwrap();
    let mut a = Angabe {
        tragend: true,
        quelle: "Statik".into(),
        stand: "Index B".into(),
    };
    t.liste.insert("item/1".into(), a.clone());
    t.pruefe().unwrap();
    a.quelle.clear();
    t.liste.insert("item/2".into(), a);
    assert!(t.pruefe().unwrap_err().contains("item/2"));
}

/// Der Sprung wechselt das Geschoss, wählt das Bauteil und trifft die Stelle.
#[test]
fn sprung_zum_bauteil() {
    let mut p = haus();
    assert_eq!(p.book.index(), 0);
    let vorher = p.book.tragangaben.clone();
    p.tragangabe_zeigen("stuetze/1").unwrap();
    assert_eq!(p.book.index(), 1);
    assert_eq!(p.stuetze.gewaehlt, Some(stuetze::Teil::Stuetze(1)));
    assert!(p.stuetze.fenster && p.sel.is_none());
    assert!((p.center.x - 7.).abs() < 1e-9 && (p.center.y - 3.).abs() < 1e-9);

    p.tragangabe_zeigen("decke/1").unwrap();
    assert_eq!((p.decke.gewaehlt, p.stuetze.gewaehlt), (Some(1), None));
    assert!(p.decke.fenster);

    let unten = wand(&p.book, 5);
    p.tragangabe_zeigen(&unten).unwrap();
    assert_eq!((p.book.index(), p.sel), (0, Some(5)));
    assert_eq!(p.decke.gewaehlt, None);
    assert!((p.center.x - 4.).abs() < 1e-9);

    let alle: Vec<String> = teile(&p).into_iter().map(|t| t.key).collect();
    for key in &alle {
        p.tragangabe_zeigen(key).unwrap();
    }
    assert!(p.tragangabe_zeigen("item/99").is_err());
    assert_eq!(p.book.tragangaben, vorher, "Der Sprung ändert keine Angabe");
}

/// Tragangaben gehören zum Fachmodell Tragwerk.
#[test]
fn schreibrecht_tragwerk() {
    use crate::fachmodelle::{fuer_feld, Fachmodell};
    assert_eq!(fuer_feld("tragangaben"), Fachmodell::Tragwerk);
}
