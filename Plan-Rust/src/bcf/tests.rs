//! Prüffälle für IFC-11. Die Pakete unter `Test/IFC-11` erzeugt ein
//! Python-Skript, das den Programmcode nicht kennt.
use super::{
    baum::Dokument,
    bezug::{kennung, zuordnen},
    blick::{Kamera, Projektion},
    paket::{Aenderung, NeuesThema, Paket, Urheber, Version},
};
use crate::{app::Plan, kern::Kind, referenzen::austausch};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::{FRAC_PI_2, FRAC_PI_4},
};

const A: &str = "11111111-1111-4111-8111-111111111111";
const B: &str = "22222222-2222-4222-8222-222222222222";
const WAND: &str = "0PruefWand000000000001";
const TUER: &str = "0PruefTuer000000000001";
const FENSTER: &str = "0PruefFenster000000001";
const BEIDE: [Version; 2] = [Version::V21, Version::V30];

pub(super) fn fremd(v: Version) -> &'static [u8] {
    match v {
        Version::V21 => include_bytes!("../../Test/IFC-11/Fremd-2.1.bcfzip"),
        Version::V30 => include_bytes!("../../Test/IFC-11/Fremd-3.0.bcf"),
    }
}
fn wer() -> Urheber {
    Urheber {
        name: "Prüfung".into(),
        zeit: "2026-12-23T10:00:00Z".into(),
    }
}
fn status(thema: &str, status: &str) -> Aenderung {
    Aenderung::Status {
        thema: thema.into(),
        status: status.into(),
    }
}
fn text(dateien: &BTreeMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(dateien[name].clone()).unwrap()
}
/// Kennungen durch reine Textsuche, ohne den geprüften XML-Leser.
fn kennungen(dateien: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut alle = Vec::new();
    for name in dateien
        .keys()
        .filter(|n| n.ends_with(".bcf") || n.ends_with(".bcfv"))
    {
        let t = text(dateien, name);
        for a in [
            "IfcGuid=\"",
            "IfcProject=\"",
            "IfcSpatialStructureElement=\"",
        ] {
            for (i, _) in t.match_indices(a) {
                let ab = i + a.len();
                alle.push(format!("{name} {a}{}", &t[ab..ab + 22]));
            }
        }
    }
    alle
}
fn thema<'a>(p: &'a Paket, guid: &str) -> &'a super::paket::Thema {
    p.themen().iter().find(|t| t.guid() == guid).unwrap()
}

#[test]
fn status_aendern_und_ohne_verlust_wieder_einlesen() {
    for v in BEIDE {
        let vorher = austausch::unzip(fremd(v)).unwrap();
        let mut p = Paket::lesen(fremd(v)).unwrap();
        assert_eq!(p.version, v);
        assert!(p.hinweise.is_empty(), "{:?}", p.hinweise);
        assert_eq!(p.themen().len(), 2);
        let ziel = match v {
            Version::V21 => "Closed",
            Version::V30 => "Geprüft",
        };
        p.anwenden(&status(A, ziel), &wer()).unwrap();
        let roh = p.schreiben().unwrap();
        p.gegenprobe(&roh).unwrap();

        let nachher = austausch::unzip(&roh).unwrap();
        let markup = format!("{A}/markup.bcf");
        assert!(vorher.keys().eq(nachher.keys()));
        for (name, daten) in vorher.iter().filter(|(n, _)| **n != markup) {
            assert_eq!(&nachher[name], daten, "{name} verändert");
        }
        // Zwei Bauteile, ein Bauteil mit Farbe und Ausnahme, Projekt, Geschoss.
        let bezuege = kennungen(&vorher);
        assert_eq!(bezuege.len(), 7);
        assert_eq!(bezuege, kennungen(&nachher));

        let t = text(&nachher, &markup);
        assert!(t.contains(&format!("TopicStatus=\"{ziel}\"")));
        assert!(t.contains("<ModifiedAuthor>Prüfung</ModifiedAuthor>"));
        let ort = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} fehlt"));
        assert!(ort("</CreationAuthor>") < ort("<ModifiedDate>"));
        assert!(ort("<ModifiedDate>") < ort("<ModifiedAuthor>"));
        assert!(ort("<ModifiedAuthor>") < ort("<Description>"));
        // Unbekannte Elemente samt gemischtem Inhalt.
        ort("stufe=\"2\">Fach <pruef:Nr>7</pruef:Nr> <![CDATA[a < b & c]]></pruef:Ablage>");
        ort("https://example.org/aufgabe?a=1&amp;b=2");
        match v {
            Version::V21 => {
                ort("<!-- Synthetisches Prüfpaket -->");
                ort("pruef:Rang=\"3\"");
                ort("<pruef:Anhang xmlns:pruef=\"urn:beispiel:pruefung\"/>");
                ort("xsi:noNamespaceSchemaLocation=\"markup.xsd\"");
            }
            Version::V30 => {
                ort("ServerAssignedId=\"PH-12\"");
            }
        }

        let neu = Paket::lesen(&roh).unwrap();
        let t = thema(&neu, A);
        assert_eq!(t.status(), ziel);
        assert_eq!(t.titel(), "Türlaibung & Wand abstimmen");
        assert_eq!(t.modelle(v), ["Pruefhaus.ifc"]);
        assert_eq!(t.kommentare(v).len(), 2);
        assert_eq!(t.kommentare(v)[1].text, "Zweite Zeile\nfolgt hier.");
        assert_eq!(t.blicke().len(), 2);
        assert_eq!(t.blicke()[0].objekte, [WAND, TUER]);
        assert_eq!(t.blicke()[1].objekte, [FENSTER]);
        assert_eq!(t.blicke()[1].weitere, 2);
        assert!(t.blicke().iter().all(|b| b.hinweis.is_none()));
        assert_eq!(p.bezuege().unwrap(), neu.bezuege().unwrap());
    }
}
#[test]
fn unveraendertes_paket_behaelt_alle_dateien_bytegleich() {
    for v in BEIDE {
        let roh = Paket::lesen(fremd(v)).unwrap().schreiben().unwrap();
        assert_eq!(
            austausch::unzip(fremd(v)).unwrap(),
            austausch::unzip(&roh).unwrap()
        );
    }
}
#[test]
fn gegenprobe_erkennt_verlorene_bezuege() {
    for v in BEIDE {
        let p = Paket::lesen(fremd(v)).unwrap();
        let mut dateien = austausch::unzip(fremd(v)).unwrap();
        let name = format!("{A}/viewpoint.bcfv");
        let ohne = text(&dateien, &name).replace(TUER, "0PruefTuer000000000009");
        dateien.insert(name, ohne.into_bytes());
        let roh = austausch::zip(dateien.into_iter().collect()).unwrap();
        assert!(p.gegenprobe(&roh).is_err());
    }
}
#[test]
fn kommentar_steht_an_der_stelle_des_schemas() {
    for v in BEIDE {
        let mut p = Paket::lesen(fremd(v)).unwrap();
        for (guid, anzahl) in [(A, 3), (B, 1)] {
            let blickpunkt = thema(&p, guid).blicke().first().map(|b| b.guid.clone());
            let a = Aenderung::Kommentar {
                thema: guid.into(),
                text: "Laibung < 10 cm & fertig".into(),
                blickpunkt,
            };
            p.anwenden(&a, &wer()).unwrap();
            assert_eq!(thema(&p, guid).kommentare(v).len(), anzahl);
        }
        let roh = p.schreiben().unwrap();
        p.gegenprobe(&roh).unwrap();
        let dateien = austausch::unzip(&roh).unwrap();
        for guid in [A, B] {
            let t = text(&dateien, &format!("{guid}/markup.bcf"));
            let neu = t.find("Laibung &lt; 10 cm &amp; fertig").unwrap();
            let ende = t.find("</Topic>").unwrap();
            match v {
                Version::V21 => {
                    assert!(neu > ende);
                    assert!(t.find("<Viewpoints").is_none_or(|i| neu < i));
                }
                Version::V30 => {
                    let auf = t.find("<Comments>").unwrap();
                    let zu = t.find("</Comments>").unwrap();
                    assert!(auf < neu && neu < zu && zu < ende);
                }
            }
        }
        let neu = Paket::lesen(&roh).unwrap();
        let k = thema(&neu, A).kommentare(v);
        assert_eq!(k[2].text, "Laibung < 10 cm & fertig");
        assert_eq!(k[2].autor, "Prüfung");
    }
}
#[test]
fn ungueltige_aenderung_laesst_das_paket_unveraendert() {
    for v in BEIDE {
        let mut p = Paket::lesen(fremd(v)).unwrap();
        let vorher = p.schreiben().unwrap();
        let kommentar = |text: &str, blick: Option<&str>| Aenderung::Kommentar {
            thema: A.into(),
            text: text.into(),
            blickpunkt: blick.map(Into::into),
        };
        let aktuell = thema(&p, A).status().to_string();
        for a in [
            status("33333333-0000-4000-8000-000000000000", "Closed"),
            status(A, " "),
            status(A, &aktuell),
            kommentar("  ", None),
            kommentar("Steuerzeichen \u{1}", None),
            kommentar("Text", Some(B)),
        ] {
            assert!(p.anwenden(&a, &wer()).is_err(), "{a:?}");
        }
        assert_eq!(p.schreiben().unwrap(), vorher);
    }
}
#[test]
fn statuswerte_folgen_der_werteliste_des_pakets() {
    let p = Paket::lesen(fremd(Version::V21)).unwrap();
    assert_eq!(p.statuswerte(), ["Open", "In Progress", "Closed", "Active"]);
    let mut p = Paket::lesen(fremd(Version::V30)).unwrap();
    assert_eq!(p.statuswerte(), ["Offen", "In Bearbeitung", "Geprüft"]);
    assert!(p.anwenden(&status(A, "Closed"), &wer()).is_err());
    assert_eq!(thema(&p, A).status(), "Offen");
}
#[test]
fn neues_paket_je_version() {
    for v in BEIDE {
        let kamera = Kamera::aus_ansicht(-0.65, 0.69, [4.25, -2.5, 1.35], 5.2);
        let mut p = Paket::neu(v);
        assert!(p.schreiben().is_err(), "Leeres Paket geschrieben");
        let mut neu = NeuesThema {
            titel: "Sturz prüfen".into(),
            beschreibung: "Höhe & Auflager klären.".into(),
            objekte: vec![WAND.into()],
            kamera: Some(kamera),
            modell: "Pruefhaus.ifc".into(),
            projekt: "0PruefProjekt000000001".into(),
        };
        p.anwenden(&Aenderung::Thema(neu.clone()), &wer()).unwrap();
        let roh = p.schreiben().unwrap();
        p.gegenprobe(&roh).unwrap();
        let q = Paket::lesen(&roh).unwrap();
        assert_eq!(q.version, v);
        let t = &q.themen()[0];
        assert_eq!(t.status(), "Open");
        assert_eq!(t.beschreibung(), "Höhe & Auflager klären.");
        assert_eq!(t.modelle(v), ["Pruefhaus.ifc"]);
        assert_eq!(t.blicke()[0].objekte, [WAND]);
        assert_eq!(t.blicke()[0].kamera, Some(kamera));
        let dateien = austausch::unzip(&roh).unwrap();
        let blick = text(&dateien, &format!("{}/viewpoint.bcfv", t.guid()));
        assert_eq!(blick.contains("<AspectRatio>"), v == Version::V30);
        assert_eq!(dateien.contains_key("extensions.xml"), v == Version::V30);
        // Ein Bauteilbezug ohne gültige Kennung oder Blickpunkt entsteht nicht.
        neu.objekte = vec!["zu-kurz".into()];
        assert!(p.anwenden(&Aenderung::Thema(neu.clone()), &wer()).is_err());
        neu.objekte = vec![WAND.into()];
        neu.kamera = None;
        assert!(p.anwenden(&Aenderung::Thema(neu), &wer()).is_err());
        assert_eq!(p.themen().len(), 1);
    }
}

fn mit(v: Version, name: &str, daten: &[u8]) -> Result<Paket, String> {
    let mut dateien = austausch::unzip(fremd(v)).unwrap();
    dateien.insert(name.into(), daten.to_vec());
    Paket::lesen(&austausch::zip(dateien.into_iter().collect())?)
}
#[test]
fn feindliche_pakete_werden_abgewiesen() {
    for v in BEIDE {
        for name in [
            "../aussen.txt",
            "a/../../aussen.txt",
            "/aussen.txt",
            "C:aussen.txt",
            "a\\aussen.txt",
            "BCF.VERSION",
        ] {
            assert!(mit(v, name, b"x").is_err(), "{name} angenommen");
        }
        assert!(mit(v, "gross.bin", &vec![0; 4 * 1024 * 1024 + 1]).is_err());
        for alt in ["2.0", "1.0", "3.1", ""] {
            let kopf = format!("<Version VersionId=\"{alt}\"/>");
            assert!(mit(v, "bcf.version", kopf.as_bytes()).is_err());
        }
        let dateien = austausch::unzip(fremd(v)).unwrap();
        let doppelt = &dateien[&format!("{A}/markup.bcf")];
        assert!(mit(v, "Kopie/markup.bcf", doppelt).is_err());
        assert!(mit(v, "Leer/markup.bcf", b"<Markup/>").is_err());
        // Abgeschnitten, verfälscht, kein Archiv.
        let roh = fremd(v);
        assert!(Paket::lesen(&roh[..roh.len() - 30]).is_err());
        let mut falsch = roh.to_vec();
        falsch[60] ^= 0x55;
        assert!(Paket::lesen(&falsch).is_err());
        assert!(Paket::lesen(b"kein Paket").is_err());
    }
}
#[test]
fn xml_grenzen() {
    let lesen = |s: &str| Dokument::lesen(s.as_bytes());
    assert!(lesen("<a><b/></a>").is_ok());
    for s in [
        "<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>",
        "<!DOCTYPE a SYSTEM \"file:///aussen\"><a/>",
        "<a>&unbekannt;</a>",
        "<a><b></a></b>",
        "<a/><b/>",
        "",
    ] {
        assert!(lesen(s).is_err(), "{s} angenommen");
    }
    let tief = |n: usize| format!("{}{}", "<a>".repeat(n), "</a>".repeat(n));
    assert!(lesen(&tief(40)).is_ok());
    assert!(lesen(&tief(60)).is_err());
    assert!(lesen(&format!("<a>{}</a>", "<b/>".repeat(30_001))).is_err());
    let viele: String = (0..90).map(|i| format!(" a{i}=\"1\"")).collect();
    assert!(lesen(&format!("<a{viele}/>")).is_err());
    assert!(lesen(&format!("<a>{}</a>", " ".repeat(2 * 1024 * 1024))).is_err());
    assert!(Dokument::lesen(&[0xff, 0xfe, b'<', 0]).is_err());
    assert!(lesen("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><a/>").is_err());
}
#[test]
fn baum_kommt_nach_dem_schreiben_gleich_zurueck() {
    let s = "<?xml version=\"1.0\"?>\r\n<!-- vorn --><?ziel daten?><a xmlns=\"urn:a\" xmlns:p=\"urn:p\" p:x=\"1 &lt; 2&#10;3\">\r\n  <p:b>ä&amp;<![CDATA[<x>&]]>z</p:b><c xmlns=\"\"/><c xmlns:p=\"urn:q\" p:y=\"&quot;\"/>&#13;</a><!-- hinten -->";
    let d = Dokument::lesen(s.as_bytes()).unwrap();
    let aus = d.schreiben();
    assert_eq!(Dokument::lesen(&aus).unwrap(), d);
    let t = String::from_utf8(aus).unwrap();
    for teil in [
        "<!-- vorn -->",
        "<!-- hinten -->",
        "<?ziel daten?>",
        "xmlns=\"urn:a\"",
        "<c xmlns=\"\"/>",
        "xmlns:p=\"urn:q\"",
        "<![CDATA[<x>&]]>",
        "&#13;",
    ] {
        assert!(t.contains(teil), "{teil} fehlt in {t}");
    }
}
#[test]
fn unlesbarer_blickpunkt_bleibt_im_paket() {
    for v in BEIDE {
        let name = format!("{A}/viewpoint.bcfv");
        let mut p = mit(v, &name, b"<kaputt").unwrap();
        assert!(thema(&p, A).blicke()[0].hinweis.is_some());
        let ziel = p.statuswerte()[1].clone();
        p.anwenden(&status(A, &ziel), &wer()).unwrap();
        let roh = p.schreiben().unwrap();
        p.gegenprobe(&roh).unwrap();
        assert_eq!(austausch::unzip(&roh).unwrap()[&name], b"<kaputt");
    }
}

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}
fn nah3(a: [f64; 3], b: [f64; 3]) {
    a.into_iter().zip(b).for_each(|(a, b)| nah(a, b));
}
fn kamera(richtung: [f64; 3], oben: [f64; 3]) -> Kamera {
    Kamera {
        pos: [4., -10., 10.],
        richtung,
        oben,
        art: Projektion::Parallel { hoehe: 8. },
    }
}
/// Von Hand gerechnet. Blick nach Norden, 45 Grad abwärts. Der Fokus (4, −1, 1)
/// liegt genau auf dem Sehstrahl, 9·√2 m vor der Kamera.
#[test]
fn blickpunkt_aus_dem_paket_in_die_3d_ansicht() {
    for v in BEIDE {
        let p = Paket::lesen(fremd(v)).unwrap();
        let blicke = thema(&p, A).blicke();
        let a = blicke[0].kamera.unwrap().ansicht(Some([4., -1., 1.]));
        nah(a.yaw, 0.);
        nah(a.pitch, FRAC_PI_4);
        nah3(a.mitte, [4., -1., 1.]);
        nah(a.hoehe, 8.);
        assert!(a.hinweise.is_empty(), "{:?}", a.hinweise);
        // 60 Grad aus 10 m Höhe: 2 · 10 · tan 30° = 11,547 m.
        let a = blicke[1].kamera.unwrap().ansicht(Some([0., 0., 0.]));
        nah(a.pitch, FRAC_PI_2);
        nah(a.yaw, 0.);
        nah(a.hoehe, 11.547005383792515);
        assert_eq!(a.hinweise.len(), 1);
    }
}
#[test]
fn grenzfaelle_der_kamera() {
    let ost = kamera([1., 0., -1.], [1., 0., 1.]).ansicht(None);
    nah(ost.yaw, -FRAC_PI_2);
    nah(ost.pitch, FRAC_PI_4);
    nah3(ost.mitte, [4., -10., 10.]);
    assert!(ost.hinweise.is_empty(), "{:?}", ost.hinweise);
    // Senkrecht, Osten zeigt im Bild nach oben.
    let lot = kamera([0., 0., -2.], [1., 0., 0.]).ansicht(None);
    nah(lot.yaw, -FRAC_PI_2);
    nah(lot.pitch, FRAC_PI_2);
    assert!(lot.hinweise.is_empty(), "{:?}", lot.hinweise);
    // Von unten und gerollt wird genähert und benannt.
    let unten = kamera([0., 1., 1.], [0., -1., 1.]).ansicht(None);
    nah(unten.pitch, 0.06);
    assert_eq!(unten.hinweise.len(), 1);
    let gerollt = kamera([0., 1., -1.], [1., 0., 0.]).ansicht(None);
    nah(gerollt.pitch, FRAC_PI_4);
    assert_eq!(gerollt.hinweise.len(), 1);
}
#[test]
fn eigene_ansicht_kommt_gleich_zurueck() {
    let mitte = [3.5, -7.25, 1.4];
    for yaw in [-3., -0.65, 0., 1.2, 2.9] {
        for pitch in [0.06, 0.3, 0.69, 1.4, FRAC_PI_2] {
            let a = Kamera::aus_ansicht(yaw, pitch, mitte, 6.5).ansicht(Some(mitte));
            nah(a.yaw, yaw);
            nah(a.pitch, pitch);
            nah3(a.mitte, mitte);
            nah(a.hoehe, 6.5);
            assert!(a.hinweise.is_empty(), "{yaw} {pitch} {:?}", a.hinweise);
        }
    }
}

/// Die Kennungen müssen dieselben sein, die der IFC-Export schreibt.
#[test]
fn bauteile_ueber_die_globalid_des_ifc_exports() {
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.sample_house();
    let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    let haus = p.book.house.as_ref().unwrap();
    let mut faelle = Vec::new();
    for ix in 0..haus.levels.len() {
        for (kind, art) in [(Kind::Wall, "WALL"), (Kind::Window, "WINDOW")] {
            let i = haus.doc(&p.doc, ix).items.iter().find(|i| i.kind == kind);
            let i = i.unwrap();
            let guid = kennung(&p.book, art, &format!("item/{}", i.id));
            let zeile = ifc.lines().find(|l| l.contains(&format!("'{guid}'")));
            let zeile = zeile.unwrap_or_else(|| panic!("{art} {} fehlt im IFC", i.id));
            assert!(zeile.contains(&format!("=IFC{art}")), "{zeile}");
            let hoehe = haus.z(ix) + i.sill + i.height * 0.5;
            faelle.push((guid, ix, i.id, hoehe, i.height));
        }
    }
    assert!(faelle.iter().any(|f| f.1 == 1), "Obergeschoss fehlt");
    let mut gesucht: BTreeSet<String> = faelle.iter().map(|f| f.0.clone()).collect();
    gesucht.insert(WAND.into());
    let orte = zuordnen(&p.doc, &p.book, &gesucht);
    assert_eq!(orte.len(), faelle.len());
    assert!(!orte.contains_key(WAND), "Fremde Kennung zugeordnet");
    for (guid, ix, id, hoehe, eigen) in faelle {
        let ort = orte[&guid].clone();
        assert_eq!((ort.ebene, ort.id), (ix, Some(id)));
        let mitte = ort.mitte.unwrap();
        nah(mitte[2], hoehe);
        p.bcf_waehlen(&ort).unwrap();
        assert_eq!((p.book.index(), p.sel), (ix, Some(id)));
        assert_eq!(p.bcf_auswahl().unwrap().0, guid);
        // Blickpunkt aus der Auswahl und zurück in die Ansicht.
        (p.view.yaw, p.view.pitch) = (0.8, 0.5);
        let k = p.bcf_kamera().unwrap();
        (p.view.yaw, p.view.pitch) = (0., 1.);
        assert!(p.bcf_blick(&k, Some(mitte)).is_empty());
        assert!(p.perspective);
        assert!((p.view.yaw - 0.8).abs() < 1e-4 && (p.view.pitch - 0.5).abs() < 1e-4);
        let t = p.view.target.unwrap();
        nah(t.point.x, mitte[0]);
        nah(t.point.y, -mitte[1]);
        let i = crate::app::find(p.current(), id).unwrap();
        assert!((t.height as f64 - (i.sill + eigen * 0.5)).abs() < 1e-3);
    }
}
