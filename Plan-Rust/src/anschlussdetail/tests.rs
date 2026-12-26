//! DET-03 · Abnahmefälle. Alle Beispiele sind synthetisch, die Sollmaße sind
//! in `Test/DET-03/Abdichtung.md` von Hand nachgerechnet.
use super::{
    verlauf::{ableiten, Ebene, Stelle, Stellenart, Verlauf},
    *,
};
use crate::{
    anschlusskante::{Befehl as Freiraumbefehl, Freiraum},
    app::Plan,
    baukoerper::wandform::{Profile, Splay},
    detail::{material::System, Cut},
    detailauftrag::Durch,
    detailstufe::{zeichne, zeichne_mit, Stufe},
    kern::{Op, Pt},
    oeffnung::{vorlage, Ausstattung, Seite, Verschattung, Verschattungsart, Wandseite},
    papier::{Bild, Mark},
};
use eframe::egui::Context;

pub(super) const Q: &str = "Synthetischer Prüfwert";

pub(super) fn nah(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < 0.01, "{was}: {ist} statt {soll}");
}
/// Raum 6 × 4 m, 2,75 m hoch, Wände 36 cm. Öffnung 10 liegt mittig in Wand 1.
pub(super) fn raum(kind: Kind, breite: f64, hoehe: f64, bruestung: f64, dicke: f64) -> Doc {
    let ecken = [(0., 0.), (6., 0.), (6., 4.), (0., 4.)];
    let mut items: Vec<Item> = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(a.0, a.1),
                b: Pt::new(b.0, b.1),
                thick: dicke,
                height: 2.75,
                ..Item::default()
            }
        })
        .collect();
    let mut f = Item { id: 10, kind, host: 1, thick: dicke, height: hoehe, sill: bruestung, ..Item::default() };
    f.set_opening_span(&items[0], 3., breite);
    items.push(f);
    let d = Doc { items };
    crate::kern::validate(&d).unwrap();
    d
}
/// Fenster 1,20 × 1,30 m, Brüstung 0,90 m.
pub(super) fn fenster() -> Doc {
    raum(Kind::Window, 1.2, 1.3, 0.9, 0.36)
}
/// 10 Putz, 160 Mineralwolle, 175 Mauerwerk, 15 Putz. Rahmen 155 bis 237.
pub(super) fn mauerwerk() -> Spec {
    Spec { outside: 10., insulation: 160., core: 175., inside: 15., frame: 82., recess: 155., ..Spec::default() }
}
/// 12 mm Fuge und 28 mm Anschlag mit Quelle, damit die Grundlagen geklärt sind.
pub(super) fn freiraum() -> Freiraum {
    Freiraum {
        fuge_seitlich: Some(12.),
        fuge_oben: Some(12.),
        fuge_unten: Some(12.),
        anschlag_seitlich: Some(28.),
        anschlag_oben: Some(28.),
        quelle: Q.into(),
    }
}
/// Fenstertyp mit 80 mm Rahmentiefe. Außen liegt wie im Wandaufbau.
pub(super) fn typ() -> Ausstattung {
    let mut a = vorlage("fenster_dk").unwrap().ausstattung();
    a.aussen = Wandseite::Minus;
    a
}
/// Buch mit gespeichertem Aufbau und belegten Freiräumen.
pub(super) fn buch(doc: &Doc, s: Spec) -> Book {
    let mut book = Book::default();
    book.walls.insert(1, s);
    Freiraumbefehl::Setzen { teil: 10, freiraum: freiraum() }.anwenden(doc, &book).unwrap().0
}
pub(super) fn grundlage(s: Spec) -> Grundlage {
    let doc = fenster();
    Grundlage::neu(&doc, &buch(&doc, s), 10).unwrap()
}
pub(super) fn angabe(text: &str) -> Angabe {
    Angabe { text: text.into(), quelle: Q.into() }
}
fn band(breite: f64, auf_rahmen: f64, auf_bauteil: f64) -> Band {
    Band {
        bezeichnung: "Probeband".into(),
        breite: Some(breite),
        auf_rahmen: Some(auf_rahmen),
        auf_bauteil: Some(auf_bauteil),
        quelle: Q.into(),
    }
}
/// Vollständige Angaben für alle drei Anschlüsse.
pub(super) fn vollstaendig() -> Abdichtung {
    let alle = |b: Band| ANSCHLUESSE.into_iter().map(|a| (a, b.clone())).collect::<BTreeMap<_, _>>();
    let f = Anforderung { vorgabe: "Vorgabe".into(), quelle: Q.into(), nachweis: "Beleg 1".into() };
    Abdichtung {
        innen: alle(band(100., 30., 50.)),
        aussen: alle(band(100., 30., 40.)),
        fugendaemmung: angabe("Fugendämmung"),
        luftdichte_ebene: angabe("Innenputz"),
        anforderungen: Anforderungsart::ALLE.into_iter().map(|a| (a, f.clone())).collect(),
        ..Abdichtung::default()
    }
}
fn finde(v: &Verlauf, art: Stellenart, ebene: Option<Ebene>) -> Vec<&Stelle> {
    v.stellen.iter().filter(|s| s.art == art && s.ebene == ebene).collect()
}
fn eine(v: &Verlauf, art: Stellenart, ebene: Ebene) -> &Stelle {
    let s = finde(v, art, Some(ebene));
    assert_eq!(s.len(), 1, "{art:?} {ebene:?}: {:#?}", v.stellen);
    s[0]
}
fn weg(v: &Verlauf, ebene: Ebene) -> Vec<[f64; 2]> {
    v.zuege.iter().find(|z| z.ebene == ebene).unwrap().punkte.clone()
}

#[test]
fn mehrschichtige_wand_mit_vollstaendigen_angaben_ist_freigabefaehig() {
    let g = grundlage(mauerwerk());
    let a = vollstaendig();
    for anschluss in ANSCHLUESSE {
        let v = ableiten(&g, &a, anschluss);
        assert_eq!(v.sperren(&a), Vec::<String>::new(), "{anschluss:?}");
        assert!(v.zuege.iter().all(|z| z.belegt));
        // Innen: Innenseite Mauerwerk 345, Rahmen 237, Fuge 12.
        assert_eq!(weg(&v, Ebene::Innen), [[345., 0.], [237., 0.], [237., 12.]]);
        // Außen: Mauerwerk beginnt bei 170, der Rahmen schon bei 155.
        assert_eq!(weg(&v, Ebene::Aussen), [[170., 0.], [170., 12.], [155., 12.]]);
        // Dämmschicht 10 bis 170, Mitte 90. Der Rahmen liegt von 155 bis 170 darin.
        assert_eq!(weg(&v, Ebene::Daemmung), [[90., 0.], [162.5, 0.], [162.5, 12.]]);
    }
    // 28 mm Anschlag, davon 10 mm Putz.
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert_eq!(v.zuege[0].text, "Mineralwolle, 18 mm auf dem Rahmen");
}

#[test]
fn unbekannte_abdichtung_bleibt_offen_und_ist_nicht_freigebbar() {
    let doc = fenster();
    let book = buch(&doc, mauerwerk());
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let leer = Abdichtung::default();
    let v = ableiten(&g, &leer, Anschluss::Laibung);
    for ebene in [Ebene::Daemmung, Ebene::Aussen] {
        // Links und rechts gleich, deshalb eine Stelle ohne Seite.
        assert_eq!(eine(&v, Stellenart::Offen, ebene).seite, None);
    }
    // Band und luftdichte Ebene der Wand.
    assert_eq!(finde(&v, Stellenart::Offen, Some(Ebene::Innen)).len(), 2);
    assert!(v.zuege.iter().all(|z| !z.belegt));
    let offen: Vec<_> = leer.offene_anforderungen().into_iter().map(|(a, _)| a).collect();
    assert_eq!(offen, Anforderungsart::ALLE);
    let e = freigeben(v.stand.clone(), Anschluss::Laibung).anwenden(&doc, &book).unwrap_err();
    // Fuge, Band innen, luftdichte Ebene, Band außen und drei Anforderungen.
    assert!(e.starts_with("Noch nicht freigabefähig, 7 offen."), "{e}");

    // Eine Angabe ohne Quelle klärt nichts.
    let mut a = vollstaendig();
    a.fugendaemmung.quelle.clear();
    a.innen.get_mut(&Anschluss::Laibung).unwrap().quelle = "  ".into();
    a.anforderungen.get_mut(&Anforderungsart::Schlagregen).unwrap().nachweis.clear();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert_eq!(eine(&v, Stellenart::Offen, Ebene::Innen).text, "Angaben fehlen: Quelle.");
    eine(&v, Stellenart::Offen, Ebene::Daemmung);
    let sperren = v.sperren(&a);
    assert_eq!(sperren.len(), 3, "{sperren:?}");
    assert!(sperren[2].starts_with("Schlagregen: Nachweis fehlt."), "{sperren:?}");
}
pub(super) fn freigeben(stand: String, anschluss: Anschluss) -> Befehl {
    Befehl::Freigeben {
        teil: 10,
        paket: Paket::Abdichtung,
        anschluss,
        stand,
        name: "Probe Person".into(),
        durch: Durch::Hand,
    }
}

#[test]
fn unterbrochene_daemmung_steht_an_der_genauen_stelle() {
    // Rahmen 200 bis 282 im Mauerwerk, die Dämmung endet bei 170.
    let s = Spec { recess: 200., ..mauerwerk() };
    let doc = fenster();
    let mut book = buch(&doc, s);
    // Anschlag 10 mm ist nur der Putz.
    let frei = Freiraum { anschlag_seitlich: Some(10.), ..freiraum() };
    book = Freiraumbefehl::Setzen { teil: 10, freiraum: frei }.anwenden(&doc, &book).unwrap().0;
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let v = ableiten(&g, &vollstaendig(), Anschluss::Laibung);
    let st = eine(&v, Stellenart::Unterbrechung, Ebene::Daemmung);
    assert_eq!((st.von, st.bis, st.mm), ([170., 0.], [200., 12.], Some(30.)));
    assert_eq!(st.ort(&g, Anschluss::Laibung), "beidseitig, 170 bis 200 mm ab Außenfläche, 0 bis 12 mm ab Rohbaukante");
    // Am Sturz überdeckt die Laibungsdämmung den Rahmen weiter um 18 mm.
    let v = ableiten(&g, &vollstaendig(), Anschluss::Sturz);
    assert!(finde(&v, Stellenart::Unterbrechung, Some(Ebene::Daemmung)).is_empty(), "{:#?}", v.stellen);
    assert_eq!(weg(&v, Ebene::Daemmung), [[90., 0.], [90., 21.], [200., 21.]]);
}

#[test]
fn fehlende_ueberdeckung_wird_gemessen() {
    let g = grundlage(mauerwerk());
    let mut a = vollstaendig();
    // 30 Rahmen + 12 Fuge + 50 Bauteil = 92 mm.
    a.innen.insert(Anschluss::Sturz, band(92., 30., 50.));
    assert!(ableiten(&g, &a, Anschluss::Sturz).sperren(&a).is_empty(), "Grenzfall reicht genau");
    a.innen.insert(Anschluss::Sturz, band(90., 30., 50.));
    let v = ableiten(&g, &a, Anschluss::Sturz);
    let st = eine(&v, Stellenart::Ueberdeckung, Ebene::Innen);
    nah(st.mm.unwrap(), 2., "Breite");
    // Unterkante Sturz roh 2200, Fuge 12.
    assert_eq!(st.ort(&g, Anschluss::Sturz), "237 mm ab Außenfläche, Höhe 2188 bis 2200 mm über Fertigboden");

    // Hinter dem Rahmen sind 345 − 237 = 108 mm Laibung frei.
    a.innen.insert(Anschluss::Sturz, band(200., 30., 120.));
    let v = ableiten(&g, &a, Anschluss::Sturz);
    let st = eine(&v, Stellenart::Ueberdeckung, Ebene::Innen);
    nah(st.mm.unwrap(), 12., "Laibung");
    assert_eq!((st.von, st.bis), ([237., 0.], [345., 0.]));

    // 50 + 40 = 90 mm passen nicht auf 82 mm Rahmentiefe.
    a.innen.insert(Anschluss::Sturz, band(150., 50., 50.));
    a.aussen.insert(Anschluss::Sturz, band(150., 40., 40.));
    let v = ableiten(&g, &a, Anschluss::Sturz);
    let st = finde(&v, Stellenart::Ueberdeckung, None);
    nah(st[0].mm.unwrap(), 8., "Rahmenfläche");
}

#[test]
fn fenster_in_der_daemmebene_braucht_eine_vorwandmontage() {
    // Rahmen 60 bis 142, Mauerwerk ab 170.
    let g = grundlage(Spec { recess: 60., ..mauerwerk() });
    let mut a = vollstaendig();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    for ebene in [Ebene::Innen, Ebene::Aussen] {
        let st = eine(&v, Stellenart::NichtAngeschlossen, ebene);
        nah(st.mm.unwrap(), 28., ebene.titel());
        assert_eq!((st.von, st.bis), ([142., 12.], [170., 0.]));
    }
    // Ohne Quelle zählt die Zarge nicht.
    a.vorwand = Vorwand { bezeichnung: "Montagezarge".into(), tiefe: Some(120.), quelle: String::new() };
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert_eq!(finde(&v, Stellenart::NichtAngeschlossen, Some(Ebene::Innen)).len(), 1);
    assert!(v.stellen.iter().any(|s| s.text.starts_with("Die Vorwandmontage zählt erst")));
    // 170 − 120 = 50: fester Grund über die ganze Rahmentiefe.
    a.vorwand.quelle = Q.into();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert!(v.sperren(&a).is_empty(), "{:#?}", v.stellen);
    assert_eq!(weg(&v, Ebene::Aussen), [[50., 0.], [60., 0.], [60., 12.]]);
    // 170 − 165 = 5 liegt 5 mm vor der Dämmung im Putz.
    a.vorwand.tiefe = Some(165.);
    let v = ableiten(&g, &a, Anschluss::Laibung);
    let st = finde(&v, Stellenart::Konflikt, None);
    nah(st[0].mm.unwrap(), 5., "Vorwandmontage");
}

#[test]
fn verputzte_aussendaemmung_auf_brettsperrholz() {
    // 10 Putz, 180 Holzfaser, 120 Brettsperrholz, 15 innen. Rahmen 120 bis 202.
    let mut s =
        Spec { outside: 10., insulation: 180., core: 120., inside: 15., recess: 120., wood: true, ..mauerwerk() };
    s.assign_material(System::Clt);
    let doc = raum(Kind::Window, 1.2, 1.3, 0.9, 0.325);
    let g = Grundlage::neu(&doc, &buch(&doc, s), 10).unwrap();
    let mut a = vollstaendig();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert!(v.sperren(&a).is_empty(), "{:#?}", v.stellen);
    assert_eq!(weg(&v, Ebene::Aussen), [[190., 0.], [190., 12.], [120., 12.]]);
    assert_eq!(weg(&v, Ebene::Innen), [[310., 0.], [202., 0.], [202., 12.]]);
    // Der Rahmen liegt von 120 bis 190 in der Dämmung.
    assert_eq!(weg(&v, Ebene::Daemmung)[1], [155., 0.]);
    a.luftdichte_ebene = Angabe::default();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    assert!(eine(&v, Stellenart::Offen, Ebene::Innen).text.contains("Brettsperrholz"));
}

#[test]
fn staenderwand_braucht_das_profil_neben_der_oeffnung() {
    // Der Wandkatalog kennt keine Holzrahmenwand. Stellvertretend steht der
    // Systemraum aus Holz-Beton-Verbund mit Holzfaser.
    for (system, name) in [(System::TimberComposite, "Holz-Beton-Verbund"), (System::SteelFrame, "Stahlständer")] {
        let mut s = Spec { wood: true, ..mauerwerk() };
        s.assign_material(system);
        let g = grundlage(s);
        let mut a = vollstaendig();
        let v = ableiten(&g, &a, Anschluss::Laibung);
        let st = finde(&v, Stellenart::Offen, None);
        assert_eq!(st.len(), 1, "{:#?}", v.stellen);
        assert!(st[0].text.starts_with(name), "{}", st[0].text);
        assert_eq!((st[0].von, st[0].bis), ([170., 0.], [345., 0.]));
        a.laibungsprofil = angabe("Ständer an der Öffnung");
        assert!(ableiten(&g, &a, Anschluss::Laibung).sperren(&a).is_empty());
    }
}

#[test]
fn schraege_laibung_verbreitert_die_fuge_je_seite() {
    let doc = fenster();
    let mut book = buch(&doc, mauerwerk());
    let mut form = Profile { key: "Probe".into(), ..Profile::default() };
    form.openings.insert(10, Splay { start: 0.15, end: 0.1 });
    book.volumes.forms.0.insert(1, form);
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let mut a = vollstaendig();
    // Bei 237 mm Tiefe: links 12 + 150 × 123 / 360 = 63,25, rechts 46,17 mm.
    let v = ableiten(&g, &a, Anschluss::Laibung);
    let st = finde(&v, Stellenart::Ueberdeckung, Some(Ebene::Innen));
    let seiten: Vec<_> = st.iter().map(|s| (s.seite, s.mm.unwrap())).collect();
    assert_eq!(seiten.len(), 2, "{:#?}", v.stellen);
    assert_eq!((seiten[0].0, seiten[1].0), (Some(Seite::Links), Some(Seite::Rechts)));
    // 30 + 63,25 + 50 − 100 und 30 + 46,167 + 50 − 100.
    nah(seiten[0].1, 43.25, "links");
    nah(seiten[1].1, 26.167, "rechts");
    // Die schräge Laibung ist länger: 108 × 13 / 12 = 117 mm links.
    a.innen.insert(Anschluss::Laibung, band(300., 30., 118.));
    let v = ableiten(&g, &a, Anschluss::Laibung);
    let links = finde(&v, Stellenart::Ueberdeckung, Some(Ebene::Innen))[0];
    nah(links.mm.unwrap(), 1., "Laibung links");
    // Sturz und Sohlbank bleiben gerade.
    assert!(ableiten(&g, &a, Anschluss::Sturz).sperren(&a).is_empty());
}

#[test]
fn bodentiefe_tuer_meldet_die_schwelle() {
    let doc = raum(Kind::Door, 1.0, 2.1, 0., 0.36);
    let mut book = Book::default();
    book.walls.insert(1, mauerwerk());
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    assert_eq!((g.kennung().as_str(), g.name(Anschluss::Fensterbank)), ("T-10", "Schwelle"));
    let mut a = vollstaendig();
    let v = ableiten(&g, &a, Anschluss::Fensterbank);
    let st = finde(&v, Stellenart::NichtAngeschlossen, None);
    // Bodenaufbau 60 + 35 + 15 = 110, Fuge 12.
    nah(st[0].mm.unwrap(), 122., "Schwelle");
    assert_eq!((st[0].von, st[0].bis), ([237., 12.], [237., -110.]));
    assert_eq!(st[0].ort(&g, Anschluss::Fensterbank), "237 mm ab Außenfläche, Höhe -110 bis 12 mm über Fertigboden");
    a.schwelle = angabe("Schwellenanschluss");
    let v = ableiten(&g, &a, Anschluss::Fensterbank);
    assert!(finde(&v, Stellenart::NichtAngeschlossen, None).is_empty());
    assert!(v.zuege.iter().all(|z| z.belegt && z.text == "Schwellenanschluss"));
    // Die Fuge der Tür hat noch keine Quelle.
    assert_eq!(finde(&v, Stellenart::Offen, None).len(), 1, "{:#?}", v.stellen);
    // Laibung und Sturz rechnen wie beim Fenster.
    assert_eq!(weg(&ableiten(&g, &a, Anschluss::Laibung), Ebene::Innen)[1], [237., 0.]);
}

#[test]
fn innentuer_hat_keinen_aeusseren_anschluss() {
    let doc = raum(Kind::Door, 0.9, 2.1, 0., 0.175);
    let mut s = Spec { core: 145., inside: 15., ..Spec::default() };
    s.set_partition(true);
    let mut book = Book::default();
    book.walls.insert(1, s);
    let e = Grundlage::neu(&doc, &book, 10).unwrap_err();
    assert!(e.contains("Innenwand"), "{e}");
    assert!(Grundlage::neu(&doc, &book, 1).is_err(), "Eine Wand ist keine Öffnung");
    assert!(Grundlage::neu(&doc, &book, 99).is_err());
}

#[test]
fn verschattungskasten_unterbricht_den_sturz() {
    let doc = fenster();
    for (art, soll, ort) in [
        // Aufsatzkasten 220 mm auf dem Stock: 12 bis 232 mm unter der Rohbaukante.
        (Verschattungsart::Rollladen, Stellenart::Unterbrechung, [12., 232.]),
        // Vorbaukasten 240 mm vor dem Stock.
        (Verschattungsart::Raffstore, Stellenart::Offen, [12., 252.]),
    ] {
        let mut book = buch(&doc, mauerwerk());
        let mut t = typ();
        t.verschattung = Some(Verschattung::vorgabe(art));
        book.oeffnungen.0.insert(10, t);
        let g = Grundlage::neu(&doc, &book, 10).unwrap();
        let mut a = vollstaendig();
        let v = ableiten(&g, &a, Anschluss::Sturz);
        let st = eine(&v, soll, Ebene::Daemmung);
        assert_eq!((st.von, st.bis), ([155., ort[0]], [155., ort[1]]), "{art:?}");
        a.kasten = angabe("Kasten gedämmt und eingebunden");
        assert!(ableiten(&g, &a, Anschluss::Sturz).sperren(&a).is_empty());
    }
}

#[test]
fn fehlender_aufbau_und_fehlende_quellen_bleiben_offen() {
    let doc = fenster();
    let g = Grundlage::neu(&doc, &Book::default(), 10).unwrap();
    let a = vollstaendig();
    let v = ableiten(&g, &a, Anschluss::Laibung);
    let texte: Vec<_> = finde(&v, Stellenart::Offen, None).iter().map(|s| s.text.as_str()).collect();
    assert!(texte.iter().any(|t| t.starts_with("Für die Wand ist kein Aufbau")), "{texte:?}");
    assert!(texte.iter().any(|t| t.starts_with("Fuge seitlich")), "{texte:?}");
    assert!(texte.iter().any(|t| t.starts_with("Anschlag seitlich")), "{texte:?}");
    // Der Aufbau passt nicht zur Wand.
    let mut book = buch(&doc, mauerwerk());
    book.walls.insert(1, Spec { insulation: 140., ..mauerwerk() });
    let v = ableiten(&Grundlage::neu(&doc, &book, 10).unwrap(), &a, Anschluss::Laibung);
    assert_eq!(finde(&v, Stellenart::Konflikt, None)[0].text, "Der Aufbau ergibt 340 mm, die Wand ist 360 mm dick.");
}

pub(super) fn plan() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.ng.auto = false;
    p.linked = false;
    p.replace(fenster(), "DET-03");
    let mut book = p.book.clone();
    book.walls.insert(1, mauerwerk());
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    p.freiraum(&Freiraumbefehl::Setzen { teil: 10, freiraum: freiraum() }).unwrap();
    p
}
pub(super) fn gelesen(p: &Plan) -> (Grundlage, Detail) {
    (Grundlage::neu(&p.doc, &p.book, 10).unwrap(), p.book.anschlussdetails.zu(10).cloned().unwrap_or_default())
}
pub(super) fn setzen(p: &Plan, abdichtung: Abdichtung) -> Befehl {
    Befehl::Abdichtung { teil: 10, stand: gelesen(p).0.stand(), abdichtung }
}
pub(super) fn stand(p: &Plan, a: Anschluss) -> Freigabestand {
    let (g, d) = gelesen(p);
    ableiten(&g, &d.abdichtung, a).freigabe(Some(&d))
}

#[test]
fn uebernahme_ist_ein_schritt_und_laesst_sich_zuruecknehmen() {
    let mut p = plan();
    let befehl = setzen(&p, vollstaendig());
    // Die Vorschau ändert nichts.
    let (vorschau, _) = befehl.anwenden(&p.doc, &p.book).unwrap();
    assert!(p.book.anschlussdetails.is_empty() && !vorschau.anschlussdetails.is_empty());
    p.anschlussdetail(&befehl).unwrap();
    assert_eq!(gelesen(&p).1.abdichtung, vollstaendig());
    assert!(p.anschlussdetail(&befehl).unwrap_err().contains("Keine Änderung"));
    p.history(false);
    assert!(p.book.anschlussdetails.is_empty());
    p.history(true);
    assert_eq!(gelesen(&p).1.abdichtung, vollstaendig());
    let weg = Befehl::Zuruecksetzen { teil: 10, paket: Paket::Abdichtung };
    p.anschlussdetail(&weg).unwrap();
    assert!(p.book.anschlussdetails.is_empty());
    assert!(p.anschlussdetail(&weg).is_err());
}

#[test]
fn modellaenderung_macht_vorschlag_und_freigabe_veraltet() {
    let mut p = plan();
    p.anschlussdetail(&setzen(&p, vollstaendig())).unwrap();
    for a in ANSCHLUESSE {
        let (g, d) = gelesen(&p);
        p.anschlussdetail(&freigeben(ableiten(&g, &d.abdichtung, a).stand, a)).unwrap();
        assert_eq!(stand(&p, a), Freigabestand::Gueltig("Probe Person".into()));
    }
    let alter = setzen(&p, Abdichtung { schwelle: angabe("neu"), ..vollstaendig() });

    // Verschieben entlang der Wand ändert keinen Schnitt.
    assert!(p.execute(&[Op::Move { id: 10, dx: 0.5, dy: 0. }]), "{:?}", p.notice);
    assert!(ANSCHLUESSE.iter().all(|a| matches!(stand(&p, *a), Freigabestand::Gueltig(_))));

    // 20 mm mehr Dämmung betreffen alle drei Anschlüsse.
    let mut book = p.book.clone();
    book.walls.insert(1, Spec { insulation: 180., core: 155., ..mauerwerk() });
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    assert!(ANSCHLUESSE.iter().all(|a| matches!(stand(&p, *a), Freigabestand::Veraltet(_))));
    assert!(p.anschlussdetail(&alter).unwrap_err().contains("älteren Modellstand"));
    p.history(false);
    assert!(ANSCHLUESSE.iter().all(|a| matches!(stand(&p, *a), Freigabestand::Gueltig(_))));

    // Eine geänderte Angabe am Sturz lässt die anderen Freigaben gültig.
    let mut a = vollstaendig();
    a.innen.insert(Anschluss::Sturz, band(120., 30., 50.));
    p.anschlussdetail(&setzen(&p, a)).unwrap();
    assert!(matches!(stand(&p, Anschluss::Sturz), Freigabestand::Veraltet(_)));
    assert!(matches!(stand(&p, Anschluss::Laibung), Freigabestand::Gueltig(_)));

    // Mit dem Fenster verschwinden auch seine Angaben.
    assert!(p.execute(&[Op::Delete { id: 10 }]));
    assert!(p.book.anschlussdetails.is_empty());
}

#[test]
fn agent_schlaegt_vor_und_gibt_nicht_frei() {
    let mut p = plan();
    let stand = gelesen(&p).0.stand();
    let json = format!(
        r#"{{"befehl":"abdichtung","teil":10,"stand":"{stand}","abdichtung":{{
            "innen":{{"laibung":{{"bezeichnung":"Probeband","breite":100}}}},
            "fugendaemmung":{{"text":"Fugendämmung","quelle":"{Q}"}}}}}}"#
    );
    let b = Befehl::aus_json(&json).unwrap();
    assert_eq!(Befehl::aus_json(&serde_json::to_string(&b).unwrap()).unwrap(), b);
    p.anschlussdetail(&b).unwrap();
    let (g, d) = gelesen(&p);
    assert_eq!(d.abdichtung.innen[&Anschluss::Laibung].breite, Some(100.));
    let v = ableiten(&g, &d.abdichtung, Anschluss::Laibung);
    let mut frei = freigeben(v.stand, Anschluss::Laibung);
    if let Befehl::Freigeben { durch, .. } = &mut frei {
        *durch = Durch::Agent;
    }
    assert!(p.anschlussdetail(&frei).unwrap_err().contains("Fachperson"));
    assert!(Befehl::aus_json(r#"{"befehl":"abdichtung","teil":10,"stand":"","abdichtung":{"folie":1}}"#).is_err());
}

#[test]
fn unmoegliche_eingaben_werden_abgewiesen() {
    let p = plan();
    let fehler = |a: Abdichtung| setzen(&p, a).anwenden(&p.doc, &p.book).unwrap_err();
    for breite in [-1., 1001., f64::NAN] {
        let mut a = vollstaendig();
        a.innen.insert(Anschluss::Sturz, band(breite, 30., 50.));
        assert!(fehler(a).starts_with("Breite"));
    }
    let mut a = vollstaendig();
    a.aussen.insert(Anschluss::Sockel, band(100., 30., 50.));
    assert!(fehler(a).contains("Sockel"));
    assert!(fehler(Abdichtung { kasten: angabe(&"x".repeat(301)), ..vollstaendig() }).starts_with("Kasten"));
    let mut ohne = freigeben("0".into(), Anschluss::Laibung);
    assert!(ohne.anwenden(&p.doc, &p.book).unwrap_err().contains("geändert"));
    if let Befehl::Freigeben { anschluss, .. } = &mut ohne {
        *anschluss = Anschluss::Sockel;
    }
    assert!(ohne.anwenden(&p.doc, &p.book).is_err());
}

#[test]
fn angaben_werden_gespeichert_und_alte_projekte_bleiben_gleich() {
    let mut p = plan();
    let alt = crate::detail::encode(&p.doc, &p.book);
    assert!(!alt.contains("anschlussdetails"));
    let (doc, book) = crate::detail::decode(alt.as_bytes()).unwrap();
    assert!(book.anschlussdetails.is_empty());
    let z = zusatz(&doc, &book, 10, Cut::Jamb, Default::default());
    assert!(z.is_none(), "Ohne Angaben bleibt das Blatt unverändert");

    p.anschlussdetail(&setzen(&p, vollstaendig())).unwrap();
    let (g, d) = gelesen(&p);
    p.anschlussdetail(&freigeben(ableiten(&g, &d.abdichtung, Anschluss::Sturz).stand, Anschluss::Sturz)).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, book) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(book.anschlussdetails, p.book.anschlussdetails);
    assert_eq!(book.anschlussdetails.zu(10).unwrap().freigabe_abdichtung.len(), 1);
}

pub(super) fn texte(b: &Bild) -> Vec<&str> {
    b.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}

#[test]
fn zeichnung_zeigt_verlauf_und_fundstellen_nach_massstab() {
    let mut p = plan();
    let mut a = vollstaendig();
    a.innen.remove(&Anschluss::Laibung);
    p.anschlussdetail(&setzen(&p, a)).unwrap();
    let (g, _) = gelesen(&p);
    let z = zusatz(&p.doc, &p.book, 10, Cut::Jamb, Default::default()).unwrap();
    assert_eq!((z.linien.len(), z.funde.len()), (6, 1));
    assert_eq!(z.schluss, "Abdichtung: 1 offen");
    let bild = |m: u32| zeichne_mit(&g.daten, &g.spec, Cut::Jamb, Stufe::neu(m).unwrap(), Some(&z)).unwrap();
    for m in [100, 50, 20, 10, 5, 1] {
        let b = bild(m);
        let t = texte(&b);
        assert!(t.iter().any(|t| t.contains("Abdichtung: 1 offen")), "1:{m} {t:?}");
        // Im Schnitt steht die Nummer an beiden Laibungen, im Knoten an einer.
        let nummern = t.iter().filter(|t| **t == "1").count();
        assert_eq!(
            nummern,
            if m > 20 {
                0
            } else if m == 20 {
                2
            } else {
                1
            },
            "1:{m}"
        );
        assert_eq!(t.contains(&"1 · Offen"), m <= 10, "1:{m}");
        assert_eq!(t.contains(&"Äußere Abdichtung"), m <= 10, "1:{m}");
        assert!(!t.contains(&"Verlauf schematisch"), "1:{m}");
    }
    // Der Verlauf ohne Festlegung ist gestrichelt und hat mehr Striche.
    let striche = |belegt: bool| {
        let mut z = z.clone();
        z.linien.iter_mut().for_each(|l| l.belegt = belegt);
        zeichne_mit(&g.daten, &g.spec, Cut::Jamb, Stufe::neu(1).unwrap(), Some(&z)).unwrap().marks.len()
    };
    assert!(striche(false) > striche(true));
    // Ohne Ergänzung bleibt der bisherige Hinweis stehen.
    let ohne = zeichne(&g.daten, &g.spec, Cut::Jamb, Stufe::neu(5).unwrap()).unwrap();
    assert!(texte(&ohne).contains(&"Verlauf schematisch"));
}
