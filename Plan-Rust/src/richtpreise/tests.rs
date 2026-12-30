//! KOS-01 · Prüfungen mit dem erfundenen Prüfkatalog.
use super::{
    ablage,
    einlesen::{self, Fortschritt},
    einrichten::{geprueft, umwandeln},
    probe::{self, bauen, datei, xml, zeilen, zip},
    *,
};
use crate::{
    agent::fachauftraege::probe::{ablauf, Fall},
    app::Plan,
    detail::Book,
    kern::Doc,
    mitrechnung::mengenliste::Einheit,
};
use eframe::egui::{self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

fn katalog() -> Katalog {
    bauen(2026, &zeilen()).unwrap()
}
fn staemme(k: &Katalog, f: &Frage) -> Vec<String> {
    k.suche(f).iter().map(|p| p.stamm().to_owned()).collect()
}
fn text(t: &str) -> Frage {
    Frage { text: t.into(), ..Default::default() }
}
fn ausgabe(jahr: u16) -> Ausgabe {
    Ausgabe { land: "TST".into(), jahr, fassung: 0 }
}
/// Eigener leerer Ordner je Test, am Ende wieder entfernt.
struct Ordner(PathBuf);
impl Ordner {
    fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("kionov-rpv-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn beide_sprachen_werden_unveraendert_gelesen() {
    let k = katalog();
    assert_eq!(k.positionen().len(), 12);
    assert_eq!((k.kopf.ausgabe.clone(), k.kopf.lizenz.as_str()), (ausgabe(2026), "CC BY 3.0"));
    assert!(k.kopf.quellenangabe().contains("CC BY 3.0"));
    let p = k.position("TST26_02.01.01.01.A").unwrap();
    assert_eq!(k.position(" 02.01.01.01.A "), Some(p));
    assert_eq!(k.position("TST25_02.01.01.01.A"), None);
    assert_eq!(k.kurztext(p, Sprache::Italienisch), "Muro di prova · Resistenza uno");
    let voll = k.volltext(p, Sprache::Deutsch);
    assert_eq!(voll, "Musterbau mit Vorbemerkung\n\nBeton\n\nMusterwand\n\nErfundene Wand mit Festigkeit eins");
    let Preis::Betrag(b) = &p.preis else { panic!("{:?}", p.preis) };
    // Der Preis in der Analyse gehört zu einem Bestandteil, nicht zur Position.
    assert_eq!(b.cent, 20000);
    assert_eq!(b.netto.unwrap() + b.spesen.unwrap() + b.gewinn.unwrap(), b.cent);
    assert_eq!((b.lohn, b.lohn_anteil, b.sicherheit), (Some(6400), Some(3200), Some(347)));
    assert!(k.position("02.02.01.01.A").unwrap().umweltkriterien);
    assert_eq!(k.einheit(k.position("03.01.01.01.A").unwrap(), Sprache::Italienisch), "cad");
    let kapitel: Vec<_> = k.kapitel(Sprache::Deutsch).iter().map(|k| (k.0, k.2)).collect();
    assert_eq!(kapitel, [("01", 1), ("02", 7), ("03", 4)]);
}

#[test]
fn fehlender_preis_und_prozent_werden_nie_ein_betrag() {
    let k = katalog();
    let fehlt = k.position("02.01.01.01.B").unwrap();
    assert_eq!(fehlt.preis, Preis::Fehlt);
    assert_eq!(k.preis(fehlt, Einheit::Kubikmeter, None), Err(KeinPreis::Fehlt));
    let prozent = k.position("03.01.01.01.B").unwrap();
    assert_eq!(prozent.preis, Preis::Prozent(1680));
    for ziel in [Einheit::Stueck, Einheit::Meter, Einheit::Quadratmeter, Einheit::Kubikmeter, Einheit::Kilogramm] {
        assert_eq!(k.preis(prozent, ziel, Some(0.2)), Err(KeinPreis::Prozentansatz));
    }
}

#[test]
fn preis_in_der_einheit_der_menge() {
    let k = katalog();
    let preis = |s: &str, ziel, dicke| {
        k.preis(k.position(s).unwrap(), ziel, dicke).map(|p| (p.euro * 1e6).round() / 1e6)
    };
    // 200 €/m³ bei 25 cm, 1,25 € je m² und cm bei 16 cm, 1500 €/t.
    assert_eq!(preis("02.01.01.01.A", Einheit::Quadratmeter, Some(0.25)), Ok(50.));
    assert_eq!(preis("02.02.01.01.A", Einheit::Quadratmeter, Some(0.16)), Ok(20.));
    assert_eq!(preis("02.02.01.01.A", Einheit::Kubikmeter, None), Ok(125.));
    assert_eq!(preis("02.03.01.01.B", Einheit::Kilogramm, None), Ok(1.5));
    assert_eq!(preis("03.01.01.01.A", Einheit::Stueck, None), Ok(620.));
    for dicke in [None, Some(0.), Some(-1.), Some(f64::NAN)] {
        let e = preis("02.01.01.01.A", Einheit::Quadratmeter, dicke);
        assert_eq!(e, Err(KeinPreis::DickeFehlt));
    }
    assert_eq!(preis("01.01.01.01.A", Einheit::Meter, None), Err(KeinPreis::EinheitPasstNicht));
    assert_eq!(preis("03.03.01.01.A", Einheit::Stueck, None), Err(KeinPreis::EinheitPasstNicht));
}

#[test]
fn suche_nach_text_kodex_kapitel_und_einheit() {
    let k = katalog();
    // Beide Sprachen, mit und ohne Umlaut oder Akzent.
    for t in ["Dämmung", "daemmung", "ISOLAMENTO"] {
        assert_eq!(staemme(&k, &text(t)), ["02.02.01.01.A", "02.02.01.01.B"], "{t}");
    }
    assert_eq!(staemme(&k, &text("umidita pannello")), ["02.02.01.01.A"]);
    assert_eq!(staemme(&k, &text("platte vlies")), ["02.02.01.01.B"]);
    assert_eq!(staemme(&k, &text("02.03")), ["02.03.01.01.A", "02.03.01.01.B"]);
    assert_eq!(staemme(&k, &text("TST26_02.03.01.01.b")), ["02.03.01.01.B"]);
    assert!(staemme(&k, &text("gibtesnicht")).is_empty());
    // Die Vorbemerkung eines Kapitels trifft nicht das ganze Kapitel.
    assert!(staemme(&k, &text("Vorbemerkung")).is_empty());
    // Mit Preis steht vor ohne Preis.
    assert_eq!(staemme(&k, &text("Musterwand"))[0], "02.01.01.01.A");
    assert_eq!(staemme(&k, &Frage::default()).len(), 12);
    let f = Frage { kapitel: "02.01".into(), nur_mit_preis: true, ..Default::default() };
    assert_eq!(staemme(&k, &f), ["02.01.01.01.A", "02.01.02.01.A"]);
    // „0“ ist der Anfang jedes Kodex, aber kein Kapitel.
    assert!(staemme(&k, &Frage { kapitel: "0".into(), ..Default::default() }).is_empty());
    for e in ["St", "cad"] {
        assert_eq!(staemme(&k, &Frage { einheit: e.into(), ..Default::default() }), ["03.01.01.01.A"]);
    }
    let flaeche = |dicke| Frage { fuer: Some((Einheit::Quadratmeter, dicke)), ..Default::default() };
    assert_eq!(staemme(&k, &flaeche(None)), ["02.01.02.01.A", "02.02.01.01.B"]);
    assert_eq!(staemme(&k, &flaeche(Some(0.2))).len(), 5);
    let f = Frage { umweltkriterien: true, ..Default::default() };
    assert_eq!(staemme(&k, &f), ["02.02.01.01.A"]);
}

#[test]
fn zuordnung_uebersteht_den_wechsel_der_ausgabe() {
    let alt = katalog();
    let mut z = zeilen();
    z[1].cent = 21000;
    z[3].lang[0] = "Erfundene raue Schalung";
    z[5].einheit = ["m3", "m3"];
    z.remove(8);
    let neu = bauen(2027, &z).unwrap();
    let bezug = |s: &str| {
        let b = alt.bezug(alt.position(s).unwrap());
        b.pruefe().unwrap();
        let gespeichert = serde_json::to_string(&b).unwrap();
        assert!(!gespeichert.contains("TST26_"));
        serde_json::from_str::<Bezug>(&gespeichert).unwrap()
    };
    let beton = bezug("02.01.01.01.A");
    assert_eq!(beton.kodex(), "TST26_02.01.01.01.A");
    assert!(matches!(alt.aufloesen(&beton), Aufloesung::Gleich(_)));
    let Aufloesung::Gleich(p) = neu.aufloesen(&beton) else { panic!() };
    assert_eq!(&*p.kodex, "TST27_02.01.01.01.A");
    assert_eq!(neu.preis(p, Einheit::Kubikmeter, None).unwrap().euro, 210.);
    let schalung = bezug("02.01.02.01.A");
    assert!(matches!(neu.aufloesen(&schalung), Aufloesung::TextGeaendert(_)));
    let vlies = neu.aufloesen(&bezug("02.02.01.01.B"));
    assert!(matches!(vlies, Aufloesung::EinheitGeaendert(_)) && vlies.position().is_none());
    let fenster = neu.aufloesen(&bezug("03.01.01.01.A"));
    assert!(fenster == Aufloesung::Entfallen && fenster.hinweis().is_some());
}

#[test]
fn archiv_und_xml_ergeben_denselben_katalog() {
    let (de, it) = (xml(2026, 0, &zeilen()), xml(2026, 1, &zeilen()));
    let f = Fortschritt::default();
    // Vertauschte Reihenfolge und ein gepacktes Archiv.
    let dateien = [
        datei("it.zip", zip("it.xml", it.as_bytes())),
        datei("de.zip", zip("de.xml", de.as_bytes())),
    ];
    let k = einlesen::katalog(&dateien, &f).unwrap();
    assert_eq!(k.kopf.inhalt, katalog().kopf.inhalt);
    assert_eq!(k.kopf.quellen[0].name, "de.zip");
    assert_eq!(f.anteil(), 1.);
    // Ein geändertes Byte im gepackten Teil fällt auf.
    let mut kaputt = zip("it.xml", it.as_bytes());
    let mitte = kaputt.len() / 2;
    kaputt[mitte] ^= 0x55;
    let dateien = [datei("it.zip", kaputt), datei("de.xml", de)];
    assert!(einlesen::katalog(&dateien, &Fortschritt::default()).is_err());
}

#[test]
fn falsche_dateien_werden_mit_grund_abgelehnt() {
    let (de, it) = (xml(2026, 0, &zeilen()), xml(2026, 1, &zeilen()));
    let grund = |a: &str, b: &str| {
        let d = [datei("a.xml", a), datei("b.xml", b)];
        einlesen::katalog(&d, &Fortschritt::default()).unwrap_err()
    };
    assert!(grund(&de, &de).contains("dieselbe Sprache"));
    assert!(grund(&de, &xml(2027, 1, &zeilen())).contains("verschiedenen Ausgaben"));
    let mut teurer = zeilen();
    teurer[1].cent += 1;
    assert!(grund(&de, &xml(2026, 1, &teurer)).contains("weichen je nach Sprache ab"));
    assert!(grund(&de, &xml(2026, 1, &zeilen()[1..])).contains("nicht dieselben Positionen"));
    let mut doppelt = zeilen();
    doppelt.push(doppelt[0].clone());
    assert!(bauen(2026, &doppelt).is_err());
    assert!(grund(de.split_once("</EASY:Contenuto>").unwrap().0, &it).contains("Zeile"));
    assert!(grund("<Prezzario/>", &it).contains("kein Richtpreisverzeichnis"));
    assert!(grund("", &it).contains("beschädigt"));
    let komma = de.replace("<EASY:prezzo>200.00", "<EASY:prezzo>200,00");
    assert!(grund(&komma, &it).contains("02.01.01.01.A"));
    let f = Fortschritt::default();
    f.abbruch.store(true, std::sync::atomic::Ordering::Relaxed);
    let d = [datei("a.xml", de), datei("b.xml", it)];
    assert!(einlesen::katalog(&d, &f).unwrap_err().contains("abgebrochen"));
}

#[test]
fn einrichten_legt_je_ausgabe_eine_datei_ab() {
    let o = Ordner::neu("ablage");
    let schreiben = |jahr, name: &str, lizenz: &str| {
        [0, 1].map(|s| {
            let p = o.0.join(format!("{name}-{s}.xml"));
            std::fs::write(&p, xml(jahr, s, &zeilen()).replace("CC BY 3.0", lizenz)).unwrap();
            p
        })
    };
    let ziel = o.0.join("Richtpreise");
    let f = Fortschritt::default();
    let k = umwandeln(&schreiben(2026, "a", "CC BY 3.0"), &ziel, &f).unwrap();
    umwandeln(&schreiben(2027, "b", "CC BY 3.0"), &ziel, &f).unwrap();
    for fremd in ["Alle Rechte vorbehalten", "CC BY-NC 3.0"] {
        assert!(umwandeln(&schreiben(2028, "c", fremd), &ziel, &f).is_err());
    }
    let liste = ablage::liste(&ziel);
    assert_eq!(liste.len(), 2);
    assert_eq!(ablage::laden(&liste[0]).unwrap(), k);
    // Für erfundene Ausgaben ist keine amtliche Prüfsumme hinterlegt.
    assert_eq!(geprueft(&k.kopf), None);
    let mut bytes = std::fs::read(&liste[0]).unwrap();
    let ende = bytes.len() - 1;
    bytes[ende] ^= 1;
    assert!(ablage::lesen(&bytes).is_err());
    assert!(ablage::lesen(b"").is_err());
}

/// KOS-04 · Die Dateien neben dem Programm werden einmal eingelesen, je
/// Ausgabe ein Ordner. Alles andere dort stört nicht.
#[test]
fn beilage_wird_einmal_eingelesen() {
    let o = Ordner::neu("beilage");
    let (beilage, ablage) = (o.0.join("Richtpreise"), o.0.join("Konto"));
    let schreiben = |ordner: PathBuf, jahr| {
        std::fs::create_dir_all(&ordner).unwrap();
        for (s, name) in ["de", "it"].iter().enumerate() {
            let inhalt = xml(jahr, s, &zeilen());
            std::fs::write(ordner.join(format!("{name}.ZIP")), zip("x.xml", inhalt.as_bytes())).unwrap();
        }
    };
    assert!(beilage::einlesen(&beilage, &ablage, &[]).is_empty());
    schreiben(beilage.clone(), 2026);
    schreiben(beilage.join("2027"), 2027);
    std::fs::write(beilage.join("Quelle.txt"), "erfunden").unwrap();
    std::fs::create_dir_all(beilage.join("leer")).unwrap();
    let neu: Vec<_> = beilage::einlesen(&beilage, &ablage, &[]).into_iter().map(|k| Arc::new(k.unwrap())).collect();
    assert_eq!(neu.iter().map(|k| k.kopf.ausgabe.jahr).collect::<Vec<_>>(), [2026, 2027]);
    assert_eq!(ablage::liste(&ablage).len(), 2);
    // Beim zweiten Start ist nichts mehr zu tun, eine geänderte Datei zählt neu.
    assert!(beilage::einlesen(&beilage, &ablage, &neu).is_empty());
    let mut z = zeilen();
    z[1].cent += 100;
    for (s, name) in ["de.ZIP", "it.ZIP"].iter().enumerate() {
        std::fs::write(beilage.join(name), zip("x.xml", xml(2026, s, &z).as_bytes())).unwrap();
    }
    assert_eq!(beilage::einlesen(&beilage, &ablage, &neu).len(), 1);
    // Drei Dateien in einem Ordner sind nicht eindeutig.
    std::fs::write(beilage.join("alt.zip"), "x").unwrap();
    assert_eq!(beilage::paare(&beilage).len(), 1);
}

/// KOS-04 · Fehlt der Preis, gilt die Vorausgabe mit Zuschlag. Der Preis dort
/// ist 187,33 EUR je m³, mit 1,75 % gerundet 190,61 EUR.
#[test]
fn fehlender_preis_aus_der_vorausgabe() {
    let mut z = zeilen();
    z[2].cent = 18_733;
    let (neu, alt) = (katalog(), bauen(2025, &z).unwrap());
    let p = neu.position("02.01.01.01.B").unwrap();
    assert_eq!(p.preis, Preis::Fehlt);
    let e = vorausgabe::aus(&alt, &neu, p, (Einheit::Kubikmeter, None), 1.75).unwrap();
    assert_eq!((e.euro, e.quelle.as_str(), e.hinweis), (190.61, "2025 zuzüglich 1,75 %", None));
    // Bei 20 cm Dicke je m² ein Fünftel davon.
    let e = vorausgabe::aus(&alt, &neu, p, (Einheit::Quadratmeter, Some(0.2)), 1.75).unwrap();
    assert!((e.euro - 38.122).abs() < 1e-9);
    z[2].lang[0] = "Früher anders beschrieben";
    let anders = bauen(2025, &z).unwrap();
    assert!(vorausgabe::aus(&anders, &neu, p, (Einheit::Kubikmeter, None), 1.75).unwrap().hinweis.is_some());
    // Auch in der Vorausgabe ohne Preis bleibt die Position offen, ebenso in
    // einem Land ohne solche Regel.
    let ohne = bauen(2025, &zeilen()).unwrap();
    assert_eq!(vorausgabe::aus(&ohne, &neu, p, (Einheit::Kubikmeter, None), 1.75), None);
    assert_eq!(vorausgabe::ersatz(&neu, p, Einheit::Kubikmeter, None), None);
}

#[test]
fn gueltigkeit_mit_uebergang() {
    let g = Ausgabe { land: "BOL".into(), jahr: 2026, fassung: 0 }.gueltigkeit();
    for (tag, soll) in [
        ("2026-06-29", Geltung::NochNicht),
        ("2026-06-30", Geltung::Gueltig),
        ("2026-12-31", Geltung::Gueltig),
        ("2027-01-01", Geltung::Uebergang),
        ("2027-06-30", Geltung::Uebergang),
        ("2027-07-01", Geltung::Abgelaufen),
    ] {
        assert_eq!(g.am(tag), soll, "{tag}");
    }
    assert_eq!(ausgabe(2026).gueltigkeit().ab, None);
}

#[test]
fn projekt_merkt_sich_ausgabe_und_inhalt() {
    let (k, neu) = (Arc::new(katalog()), Arc::new(bauen(2027, &zeilen()).unwrap()));
    let leer = Projektpreise::default();
    assert_eq!(leer.stand_mit(&[]), Projektstand::OhneKatalog);
    let beide = [k.clone(), neu.clone()];
    assert_eq!(leer.stand_mit(&beide), Projektstand::Vorschlag(neu));
    let auftrag = Auftrag::Festlegen { ausgabe: ausgabe(2026) };
    let (p, _) = auftrag.anwenden(&leer, &beide).unwrap();
    // Eine neuere Ausgabe ändert am festgelegten Projekt nichts.
    assert_eq!(p.stand_mit(&beide), Projektstand::Bereit(k));
    assert_eq!(p.stand_mit(&beide[1..]), Projektstand::FehltHier(ausgabe(2026)));
    let mut z = zeilen();
    z[0].cent += 100;
    let anders = [Arc::new(bauen(2026, &z).unwrap())];
    let stand = p.stand_mit(&anders);
    assert!(matches!(stand, Projektstand::Abweichend(_)) && stand.hinweis().is_some());
    assert!(auftrag.anwenden(&p, &beide).is_err());
    assert!(auftrag.anwenden(&leer, &[]).is_err());
    // Projekte von früher kennen das Feld nicht und bleiben unverändert.
    let b = serde_json::to_value(Book::default()).unwrap();
    assert!(b.get("richtpreise").is_none());
    let kaputt = Projektpreise { inhalt: "x".into(), ..p };
    assert!(kaputt.pruefe().is_err());
}

fn plan(c: &Context) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.load_project(Doc::default(), Book::default(), "KOS-01");
    p
}
#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    probe::geladen();
    let v = ablauf(
        &mut plan(&Context::default()),
        &Fall {
            fach: &FACHAUFTRAG,
            gut: json!({"vorgang": "festlegen", "ausgabe": {"land": "TST", "jahr": 2026, "fassung": 0}}),
            unbekannt: json!({"vorgang": "festlegen", "ausgabe": {"land": "TST", "jahr": 2031, "fassung": 0}}),
            stand: |p| p.book.richtpreise.clone(),
        },
    );
    assert_eq!(v.aenderungen[0].vorher.as_deref(), Some("nicht festgelegt"));
    assert_eq!(v.aenderungen[0].nachher.as_deref(), Some("Ausgabe 2026"));
}

/// Zeichnet das Fenster und gibt die sichtbaren Texte mit ihrer Mitte zurück.
fn bild(p: &mut Plan, c: &Context, groesse: egui::Vec2, events: Vec<Event>) -> Vec<(String, Pos2)> {
    let raum = Rect::from_min_size(Pos2::ZERO, groesse);
    let eingabe = RawInput { screen_rect: Some(raum), events, ..Default::default() };
    let aus = c.run(eingabe, |c| p.richtpreise_ui(c));
    aus.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => {
                let r = Rect::from_min_size(t.pos, t.galley.size());
                s.clip_rect
                    .intersect(raum)
                    .contains(r.center())
                    .then(|| (t.galley.text().to_owned(), r.center()))
            }
            _ => None,
        })
        .collect()
}
fn klick(p: &mut Plan, c: &Context, groesse: egui::Vec2, ziel: &str) {
    for _ in 0..4 {
        bild(p, c, groesse, vec![]);
    }
    let texte = bild(p, c, groesse, vec![]);
    let pos = texte
        .iter()
        .find(|t| t.0 == ziel)
        .unwrap_or_else(|| panic!("Nicht sichtbar bei {groesse:?}: {ziel} · {texte:?}"))
        .1;
    bild(p, c, groesse, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        let e = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        bild(p, c, groesse, vec![e]);
    }
    bild(p, c, groesse, vec![]);
}
#[test]
fn auswahl_fuer_ein_anderes_fach_im_fenster() {
    probe::geladen();
    for groesse in [egui::vec2(1440., 900.), egui::vec2(720., 640.)] {
        let c = Context::default();
        let mut p = plan(&c);
        p.richtpreise.waehlen(Auswahl {
            zweck: "wand-1".into(),
            titel: "Außenwand 1".into(),
            frage: Frage {
                text: "Musterwand".into(),
                fuer: Some((Einheit::Quadratmeter, Some(0.25))),
                ..Default::default()
            },
        });
        for _ in 0..4 {
            bild(&mut p, &c, groesse, vec![]);
        }
        let texte = bild(&mut p, &c, groesse, vec![]);
        let da = |t: &str| texte.iter().any(|x| x.0.contains(t));
        assert!(da("Position wählen für Außenwand 1") && da("200,00 € / m3"), "{texte:?}");
        // Der fehlende Preis steht als Text da und nie als null.
        assert!(da("Kein Preis · m3"), "{texte:?}");
        assert!(!texte.iter().any(|x| x.0.starts_with("0,00")), "{texte:?}");
        klick(&mut p, &c, groesse, "Position übernehmen");
        assert!(!p.richtpreise.open);
        assert_eq!(p.richtpreise.antwort("anderes"), None);
        let b = p.richtpreise.antwort("wand-1").expect("Antwort");
        assert_eq!(b.stamm, "02.01.01.01.A");
        assert_eq!(p.richtpreise.antwort("wand-1"), None);
    }
}
#[test]
fn ausgabe_im_fenster_festlegen_und_zuruecknehmen() {
    probe::geladen();
    let c = Context::default();
    let mut p = plan(&c);
    p.open_richtpreise();
    klick(&mut p, &c, egui::vec2(1440., 900.), "Für das Projekt festlegen");
    assert_eq!(p.book.richtpreise.ausgabe, Some(ausgabe(2026)));
    p.history(false);
    assert!(p.book.richtpreise.is_empty());
}

/// Liest die amtlichen Dateien, wenn sie auf dem Rechner liegen. Aufruf mit
/// `KIONOV_RICHTPREISE` als Ordner der beiden ZIP-Archive und `--ignored`.
#[test]
#[ignore = "braucht die amtlichen Dateien, sie liegen nicht im Repository"]
fn amtliche_ausgabe_2026() {
    let ordner = PathBuf::from(std::env::var_os("KIONOV_RICHTPREISE").expect("KIONOV_RICHTPREISE"));
    let pfade = ["de", "it"].map(|s| ordner.join(format!("2026-ambito-provinciale-xml-{s}.zip")));
    let o = Ordner::neu("amtlich");
    let t = std::time::Instant::now();
    let k = umwandeln(&pfade, &o.0, &Fortschritt::default()).unwrap();
    println!("Einlesen und Ablegen: {:?}", t.elapsed());
    assert_eq!(geprueft(&k.kopf), Some(true));
    assert_eq!(k.positionen().len(), 21_681);
    let zahl = |f: fn(&Preis) -> bool| k.positionen().iter().filter(|p| f(&p.preis)).count();
    assert_eq!(zahl(|p| *p == Preis::Fehlt), 5_520);
    assert_eq!(zahl(|p| matches!(p, Preis::Prozent(_))), 7);
    assert_eq!(k.kapitel(Sprache::Deutsch).len(), 41);
    assert_eq!(k.einheiten.len(), 26);
    let datei = &ablage::liste(&o.0)[0];
    println!("Ablage: {} Bytes", std::fs::metadata(datei).unwrap().len());
    let t = std::time::Instant::now();
    assert_eq!(ablage::laden(datei).unwrap(), k);
    println!("Laden: {:?}", t.elapsed());
    for frage in ["", "beton", "wärmedämmung fassade", "02.04", "calcestruzzo armato parete"] {
        let t = std::time::Instant::now();
        let n = k.suche(&text(frage)).len();
        println!("Suche „{frage}“: {n} Treffer in {:?}", t.elapsed());
        assert!(n > 0);
    }
}
