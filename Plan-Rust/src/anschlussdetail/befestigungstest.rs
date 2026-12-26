//! DET-04 · Abnahmefälle. Alle Beispiele sind synthetisch, die Sollmaße sind
//! in `Test/DET-04/Befestigung.md` von Hand nachgerechnet.
use super::{
    bedientest::Ui,
    befestigung::{ableiten, verteilen, Befestigungsplan},
    tests::{angabe, buch, fenster, freiraum, grundlage, mauerwerk, nah, plan, raum, texte, typ, vollstaendig, Q},
    verlauf::{self, Stelle, Stellenart},
    *,
};
use crate::{
    anschlusskante::{Befehl as Freiraumbefehl, Freiraum},
    app::Plan,
    baukoerper::wandform::{Profile, Splay},
    detail::{material::System, Cut},
    detailauftrag::Durch,
    detailstufe::{zeichne_mit, Stufe},
    oeffnung::{Kasten, Kastenlage, Seite, Verschattung, Verschattungsart},
};

/// Achse 50 mm im Rahmen, Eckabstand 150, größter Abstand 500, Rand 30, Tiefe 60.
pub(super) fn mittel() -> Mittel {
    Mittel {
        entfaellt: false,
        bezeichnung: "Rahmendübel".into(),
        achse: Some(50.),
        eckabstand: Some(150.),
        abstand: Some(500.),
        randabstand: Some(30.),
        verankerung: Some(60.),
        quelle: Q.into(),
    }
}
pub(super) fn mit(m: Mittel) -> Befestigung {
    Befestigung {
        mittel: ANSCHLUESSE.into_iter().map(|a| (a, m.clone())).collect(),
        tragfaehigkeit: Anforderung { vorgabe: "Lasten".into(), quelle: Q.into(), nachweis: "Beleg 2".into() },
        ..Befestigung::default()
    }
}
pub(super) fn komplett() -> Befestigung {
    mit(mittel())
}
/// Aufbau mit Sturz 240 mm hoch und 175 mm Auflager.
pub(super) fn mit_sturz(mut s: Spec) -> Spec {
    s.set_door_lintel(10, Some([240, 175]));
    s
}
fn finde(p: &Befestigungsplan, art: Stellenart) -> Vec<&Stelle> {
    p.stellen.iter().filter(|s| s.art == art).collect()
}
fn eine(p: &Befestigungsplan, art: Stellenart) -> &Stelle {
    let s = finde(p, art);
    assert_eq!(s.len(), 1, "{art:?}: {:#?}", p.stellen);
    s[0]
}
fn ort(s: &Stelle, von: [f64; 2], bis: [f64; 2]) {
    for (ist, soll) in [(s.von, von), (s.bis, bis)] {
        nah(ist[0], soll[0], &s.text);
        nah(ist[1], soll[1], &s.text);
    }
}
fn fehlmass(s: &Stelle, soll: f64) {
    nah(s.mm.expect("Maß"), soll, &s.text);
}

#[test]
fn punkte_halten_eckabstand_und_groessten_abstand_ein() {
    // 1176 − 2 × 150 = 876 mm, bei höchstens 500 mm zwei Felder zu 438 mm.
    assert_eq!(verteilen(1176., 150., 500.), Some(vec![150., 588., 1026.]));
    assert_eq!(verteilen(1176., 150., 438.).unwrap().len(), 3, "Grenzfall reicht genau");
    // 437 mm reichen nicht: drei Felder zu 292 mm.
    assert_eq!(verteilen(1176., 150., 437.), Some(vec![150., 442., 734., 1026.]));
    assert_eq!(verteilen(1000., 150., 800.), Some(vec![150., 850.]));
    assert_eq!(verteilen(300., 150., 500.), Some(vec![150.]), "Beide Eckabstände treffen sich");
    assert_eq!(verteilen(299., 150., 500.), None);
}

#[test]
fn mehrschichtige_wand_mit_vollstaendigen_angaben_ist_freigabefaehig() {
    let g = grundlage(mit_sturz(mauerwerk()));
    let (a, b) = (Abdichtung::default(), komplett());
    for anschluss in ANSCHLUESSE {
        let p = ableiten(&g, &a, &b, anschluss);
        assert_eq!(p.sperren(&b), Vec::<String>::new(), "{anschluss:?}");
        // Achse 155 + 50 = 205 im Mauerwerk von 170 bis 345.
        let grund = p.grund.clone().unwrap();
        assert_eq!((grund.name.as_str(), grund.von, grund.bis), ("Mauerwerk", 170., 345.));
        let seiten = if anschluss == Anschluss::Laibung { 2 } else { 1 };
        assert_eq!(p.achsen.len(), seiten);
        assert!(p.achsen.iter().all(|x| x.punkte == [[205., -60.], [205., 12.]]), "{:?}", p.achsen);
        // Stock 1176 × 1276 mm.
        let soll = if anschluss == Anschluss::Laibung { [150., 638., 1126.] } else { [150., 588., 1026.] };
        assert_eq!(p.punkte, soll);
    }
    let p = ableiten(&g, &a, &b, Anschluss::Sturz);
    assert_eq!(p.punkte_text().unwrap(), "3 Punkte bei 150, 588, 1026 mm ab Stockecke");
}

#[test]
fn fehlende_angaben_und_tragfaehigkeit_bleiben_offen() {
    let doc = fenster();
    let book = buch(&doc, mauerwerk());
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let a = Abdichtung::default();
    let leer = Befestigung::default();
    let p = ableiten(&g, &a, &leer, Anschluss::Laibung);
    // Links und rechts gleich, deshalb eine Stelle ohne Seite.
    assert_eq!(eine(&p, Stellenart::Offen).seite, None);
    assert!(p.punkte.is_empty() && p.achsen.is_empty() && p.grund.is_none(), "Keine Vorgabewerte");
    let e = freigeben(p.stand, Anschluss::Laibung).anwenden(&doc, &book).unwrap_err();
    assert!(e.starts_with("Noch nicht freigabefähig, 2 offen."), "{e}");

    // Maße ohne Quelle werden gezeigt, klären aber nichts.
    let b = mit(Mittel { quelle: " ".into(), ..mittel() });
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    assert_eq!(eine(&p, Stellenart::Offen).text, "Angaben fehlen: Quelle.");
    assert_eq!(p.punkte.len(), 3);

    // Der Nachweis fehlt.
    let mut b = komplett();
    b.tragfaehigkeit.nachweis.clear();
    let sperren = ableiten(&g, &a, &b, Anschluss::Laibung).sperren(&b);
    assert_eq!(sperren, ["Tragfähigkeit: Nachweis fehlt. Er kommt aus Zulassung oder Tragwerksplanung."]);

    // Auch der Verzicht braucht eine Quelle.
    let mut b = mit(Mittel { entfaellt: true, ..Mittel::default() });
    let p = ableiten(&g, &a, &b, Anschluss::Fensterbank);
    assert_eq!(eine(&p, Stellenart::Offen).text, "Angaben fehlen: Quelle.");
    b.mittel.get_mut(&Anschluss::Fensterbank).unwrap().quelle = Q.into();
    let p = ableiten(&g, &a, &b, Anschluss::Fensterbank);
    assert!(p.sperren(&b).is_empty() && p.punkte.is_empty(), "{:#?}", p.stellen);
}

#[test]
fn achse_im_rahmen_und_abstaende_werden_gemessen() {
    let g = grundlage(mit_sturz(mauerwerk()));
    let a = Abdichtung::default();
    let bei = |m: Mittel, anschluss| ableiten(&g, &a, &mit(m), anschluss);
    // 100 mm Achse im 82 mm tiefen Rahmen.
    let p = bei(Mittel { achse: Some(100.), ..mittel() }, Anschluss::Laibung);
    fehlmass(eine(&p, Stellenart::Konflikt), 18.);
    assert!(p.achsen.is_empty());
    // Achse 175 liegt 5 mm hinter der Vorderkante 170.
    let p = bei(Mittel { achse: Some(20.), ..mittel() }, Anschluss::Laibung);
    let s = eine(&p, Stellenart::Randabstand);
    fehlmass(s, 25.);
    ort(s, [175., 0.], [170., 0.]);
    // Achse 165 liegt noch in der Dämmung, die bis 170 reicht.
    let p = bei(Mittel { achse: Some(10.), ..mittel() }, Anschluss::Laibung);
    let s = eine(&p, Stellenart::KeinGrund);
    fehlmass(s, 5.);
    ort(s, [165., 0.], [170., 0.]);
    assert!(p.grund.is_none());
    // 2 × 600 mm passen nicht auf 1176 mm Stockbreite, wohl aber auf 1276 mm Höhe.
    let ecke = Mittel { eckabstand: Some(600.), ..mittel() };
    fehlmass(eine(&bei(ecke.clone(), Anschluss::Sturz), Stellenart::Platz), 24.);
    assert_eq!(bei(ecke, Anschluss::Laibung).punkte, [600., 676.]);
    // 250 mm Verankerung im 240 mm hohen Sturz.
    let p = bei(Mittel { verankerung: Some(250.), ..mittel() }, Anschluss::Sturz);
    let s = eine(&p, Stellenart::Platz);
    fehlmass(s, 10.);
    ort(s, [205., -250.], [205., -240.]);
}

#[test]
fn fehlender_sturz_laesst_den_grund_offen() {
    let g = grundlage(mauerwerk());
    let b = komplett();
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    assert!(eine(&p, Stellenart::Offen).text.starts_with("Kein Sturzbauteil festgelegt."));
    assert_eq!(p.sperren(&b).len(), 1);
}

#[test]
fn fenster_in_der_daemmebene_braucht_eine_vorwandmontage() {
    // Rahmen 60 bis 142, Achse 101, Mauerwerk ab 170.
    let g = grundlage(Spec { recess: 60., ..mauerwerk() });
    let mut a = Abdichtung::default();
    let mut b = mit(Mittel { achse: Some(41.), ..mittel() });
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    let s = eine(&p, Stellenart::KeinGrund);
    fehlmass(s, 69.);
    ort(s, [101., 0.], [170., 0.]);
    // Ohne Quelle zählt die Zarge nicht.
    a.vorwand = Vorwand { bezeichnung: "Montagezarge".into(), tiefe: Some(120.), quelle: String::new() };
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    assert_eq!((finde(&p, Stellenart::KeinGrund).len(), finde(&p, Stellenart::Offen).len()), (1, 1));
    // Mit Quelle reicht die Zarge von 50 bis 170. Die Achse hat 51 mm Rand.
    a.vorwand.quelle = Q.into();
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    assert!(p.sperren(&b).is_empty(), "{:#?}", p.stellen);
    let grund = p.grund.unwrap();
    assert_eq!((grund.name.as_str(), grund.von, grund.bis), ("Montagezarge", 50., 170.));
    b.mittel.get_mut(&Anschluss::Laibung).unwrap().randabstand = Some(60.);
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    let s = eine(&p, Stellenart::Randabstand);
    fehlmass(s, 9.);
    ort(s, [101., 0.], [50., 0.]);
}

#[test]
fn verputzte_aussendaemmung_auf_brettsperrholz() {
    // 10 Putz, 180 Holzfaser, 120 Brettsperrholz, 15 innen. Rahmen 120 bis 202.
    let mut s =
        Spec { outside: 10., insulation: 180., core: 120., inside: 15., recess: 120., wood: true, ..mauerwerk() };
    s.assign_material(System::Clt);
    let doc = raum(Kind::Window, 1.2, 1.3, 0.9, 0.325);
    let g = Grundlage::neu(&doc, &buch(&doc, s), 10).unwrap();
    let a = Abdichtung::default();
    // Achse 170 liegt 20 mm vor dem Brettsperrholz.
    let p = ableiten(&g, &a, &komplett(), Anschluss::Laibung);
    fehlmass(eine(&p, Stellenart::KeinGrund), 20.);
    // Achse 195: 5 mm hinter der Vorderkante, nötig sind 30 mm.
    let b = mit(Mittel { achse: Some(75.), ..mittel() });
    let p = ableiten(&g, &a, &b, Anschluss::Laibung);
    fehlmass(eine(&p, Stellenart::Randabstand), 25.);
    assert_eq!(p.grund.unwrap().von, 190.);
}

#[test]
fn staenderwand_braucht_das_profil_als_grund() {
    // Der Wandkatalog kennt keine Holzrahmenwand, siehe DET-03.
    for (system, name) in [(System::TimberComposite, "Holz-Beton-Verbund"), (System::SteelFrame, "Stahlständer")] {
        let mut s = Spec { wood: true, ..mauerwerk() };
        s.assign_material(system);
        let g = grundlage(s);
        let (mut a, b) = (Abdichtung::default(), komplett());
        let p = ableiten(&g, &a, &b, Anschluss::Laibung);
        let s = eine(&p, Stellenart::Offen);
        assert!(s.text.starts_with(name), "{}", s.text);
        ort(s, [170., 0.], [345., 0.]);
        a.laibungsprofil = angabe("Ständer an der Öffnung");
        assert!(ableiten(&g, &a, &b, Anschluss::Laibung).sperren(&b).is_empty());
    }
}

#[test]
fn schraege_laibung_verlaengert_die_achse_je_seite() {
    let doc = fenster();
    let mut book = buch(&doc, mauerwerk());
    let mut form = Profile { key: "Probe".into(), ..Profile::default() };
    form.openings.insert(10, Splay { start: 0.15, end: 0.1 });
    book.volumes.forms.0.insert(1, form);
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let p = ableiten(&g, &Abdichtung::default(), &komplett(), Anschluss::Laibung);
    assert_eq!((p.achsen[0].seite, p.achsen[1].seite), (Some(Seite::Links), Some(Seite::Rechts)));
    // Bei 205 mm Tiefe weicht der Rohbau links 150 × 155 / 360 zurück, rechts 100 × 155 / 360.
    nah(p.achsen[0].punkte[0][1], -124.583, "links");
    nah(p.achsen[1].punkte[0][1], -103.056, "rechts");
}

#[test]
fn bodentiefe_tuer_braucht_einen_unterbau() {
    let doc = raum(Kind::Door, 1.0, 2.1, 0., 0.36);
    let mut book = Book::default();
    book.walls.insert(1, mauerwerk());
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let mut b = komplett();
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Fensterbank);
    // Bodenaufbau 110, Fuge 12.
    let s = eine(&p, Stellenart::KeinGrund);
    fehlmass(s, 122.);
    ort(s, [205., -110.], [205., 12.]);
    b.unterbau = angabe("Konsole auf der Rohdecke");
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Fensterbank);
    assert!(finde(&p, Stellenart::KeinGrund).is_empty());
    assert_eq!(p.grund.unwrap().name, "Rohdecke");
}

/// Fenster mit Verschattung. `anschlag` ist die äußere Überdeckung in mm.
pub(super) fn verschattet(v: Verschattung, anschlag: f64) -> Grundlage {
    let doc = fenster();
    let book = buch(&doc, mit_sturz(mauerwerk()));
    let frei = Freiraum { anschlag_seitlich: Some(anschlag), anschlag_oben: Some(anschlag), ..freiraum() };
    let mut book = Freiraumbefehl::Setzen { teil: 10, freiraum: frei }.anwenden(&doc, &book).unwrap().0;
    let mut t = typ();
    t.verschattung = Some(v);
    book.oeffnungen.0.insert(10, t);
    Grundlage::neu(&doc, &book, 10).unwrap()
}
/// Vollständige Angaben, die zu beiden Kästen passen.
pub(super) fn sonnenschutz() -> Sonnenschutz {
    Sonnenschutz {
        einbau_hoehe: Some(230.),
        einbau_tiefe: Some(150.),
        schiene_tiefe: Some(40.),
        wartung: Some(Wartungsseite::Unten),
        wartung_raum: Some(100.),
        halterung: angabe("Konsole"),
        quelle: Q.into(),
    }
}

#[test]
fn befestigung_durch_den_aufsatzkasten_wird_verortet() {
    // Aufsatzkasten 240 mm tief, 12 bis 232 mm unter der Rohbaukante.
    let g = verschattet(Verschattung::vorgabe(Verschattungsart::Rollladen), 0.);
    let mut b = komplett();
    b.sonnenschutz = sonnenschutz();
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    let s = eine(&p, Stellenart::Kollision);
    fehlmass(s, 220.);
    ort(s, [205., 12.], [205., 232.]);
    assert_eq!(s.ort(&g, Anschluss::Sturz), "205 mm ab Außenfläche, Höhe 1968 bis 2188 mm über Fertigboden");
    // Ohne Befestigung am Sturz bleibt der Kasten frei.
    b.mittel.insert(Anschluss::Sturz, Mittel { entfaellt: true, quelle: Q.into(), ..Mittel::default() });
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    assert!(p.sperren(&b).is_empty(), "{:#?}", p.stellen);
    assert_eq!(p.koerper.iter().map(|k| k.raum).collect::<Vec<_>>(), [false, true]);
    // 250 mm nötige Höhe, 232 mm sind da.
    b.sonnenschutz.einbau_hoehe = Some(250.);
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    fehlmass(eine(&p, Stellenart::Platz), 18.);
}

#[test]
fn kasten_kollidiert_mit_laibung_rahmen_oder_tragschicht() {
    let raffstore = Verschattung::vorgabe(Verschattungsart::Raffstore);
    let mit_kasten = |lage, hoehe, tiefe| Verschattung { kasten: Some(Kasten { lage, hoehe, tiefe }), ..raffstore };
    let b = Befestigung { sonnenschutz: sonnenschutz(), ..komplett() };
    let am_sturz =
        |v, anschlag, b: &Befestigung| ableiten(&verschattet(v, anschlag), &Abdichtung::default(), b, Anschluss::Sturz);
    // Vorbaukasten 130 mm tief vor dem Rahmen bei 155.
    let p = am_sturz(raffstore, 0., &b);
    assert!(p.sperren(&b).is_empty(), "{:#?}", p.stellen);
    // 28 mm Anschlag und 12 mm Fuge decken den Kasten von 12 bis 40 mm.
    let p = am_sturz(raffstore, 28., &b);
    let s = eine(&p, Stellenart::Kollision);
    fehlmass(s, 28.);
    ort(s, [0., 12.], [130., 40.]);
    // 170 mm Kastentiefe reichen 15 mm in den Rahmen.
    let p = am_sturz(mit_kasten(Kastenlage::Vorbau, 0.24, 0.17), 0., &b);
    let s = eine(&p, Stellenart::Kollision);
    fehlmass(s, 15.);
    ort(s, [155., 12.], [170., 252.]);
    // Sturzkasten 200 mm tief, das Mauerwerk beginnt bei 170.
    let p = am_sturz(mit_kasten(Kastenlage::Sturz, 0.24, 0.2), 0., &b);
    let s = eine(&p, Stellenart::Kollision);
    fehlmass(s, 30.);
    ort(s, [170., -240.], [200., 0.]);
}

#[test]
fn einbau_und_wartungsraum_werden_geprueft() {
    let g = verschattet(Verschattung::vorgabe(Verschattungsart::Raffstore), 0.);
    let mut b = Befestigung { sonnenschutz: sonnenschutz(), ..komplett() };
    // Vor dem Rahmen sind 155 mm frei.
    b.sonnenschutz.einbau_tiefe = Some(160.);
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    fehlmass(eine(&p, Stellenart::Platz), 5.);
    // Von innen versperrt der 80 mm tiefe Rahmen den Zugang.
    b.sonnenschutz = Sonnenschutz { wartung: Some(Wartungsseite::Innen), wartung_raum: Some(300.), ..sonnenschutz() };
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    let s = eine(&p, Stellenart::Kollision);
    assert_eq!(s.text, "Wartung von innen: Rahmen ragt 80 mm in den Wartungsraum.");
    ort(s, [155., 12.], [235., 252.]);
    // Ohne Angaben bleibt jeder Punkt offen.
    b.sonnenschutz = Sonnenschutz::default();
    let p = ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz);
    assert_eq!(
        eine(&p, Stellenart::Offen).text,
        "Vorbaukasten, Angaben fehlen: Einbauhöhe, Einbautiefe, Wartungsseite, Wartungsraum, Halterung mit Quelle, Quelle."
    );
}

#[test]
fn fuehrungsschiene_und_laden_an_der_laibung() {
    let raffstore = Verschattung::vorgabe(Verschattungsart::Raffstore);
    let mut b = Befestigung { sonnenschutz: sonnenschutz(), ..komplett() };
    let an = |g: &Grundlage, b: &Befestigung| ableiten(g, &Abdichtung::default(), b, Anschluss::Laibung);
    let p = an(&verschattet(raffstore, 0.), &b);
    assert!(p.sperren(&b).is_empty(), "{:#?}", p.stellen);
    assert_eq!(p.koerper.len(), 2);
    // Schiene 25 mm breit und 40 mm tief, die Laibung deckt bis 40 mm.
    let g = verschattet(raffstore, 28.);
    let p = an(&g, &b);
    let s = eine(&p, Stellenart::Kollision);
    fehlmass(s, 25.);
    assert_eq!(s.ort(&g, Anschluss::Laibung), "beidseitig, 115 bis 155 mm ab Außenfläche, 12 bis 37 mm ab Rohbaukante");
    // 160 mm tiefe Schiene vor dem Rahmen bei 155.
    b.sonnenschutz.schiene_tiefe = Some(160.);
    fehlmass(eine(&an(&verschattet(raffstore, 0.), &b), Stellenart::Platz), 5.);
    // Ein Fensterladen hat keinen Kasten, seine Halterung bleibt zu klären.
    let g = verschattet(Verschattung::vorgabe(Verschattungsart::Fensterladen), 0.);
    b.sonnenschutz = Sonnenschutz::default();
    let p = an(&g, &b);
    assert_eq!(eine(&p, Stellenart::Offen).text, "Fensterladen, Angaben fehlen: Halterung mit Quelle.");
    assert!(ableiten(&g, &Abdichtung::default(), &b, Anschluss::Sturz).sperren(&b).is_empty());
}

fn freigeben(stand: String, anschluss: Anschluss) -> Befehl {
    Befehl::Freigeben {
        teil: 10,
        paket: Paket::Befestigung,
        anschluss,
        stand,
        name: "Probe Person".into(),
        durch: Durch::Hand,
    }
}
fn gelesen(p: &Plan) -> (Grundlage, Detail) {
    (Grundlage::neu(&p.doc, &p.book, 10).unwrap(), p.book.anschlussdetails.zu(10).cloned().unwrap_or_default())
}
fn setzen(p: &Plan, befestigung: Befestigung) -> Befehl {
    Befehl::Befestigung { teil: 10, stand: gelesen(p).0.stand(), befestigung }
}
fn abdichten(p: &Plan, abdichtung: Abdichtung) -> Befehl {
    Befehl::Abdichtung { teil: 10, stand: gelesen(p).0.stand(), abdichtung }
}
fn lies(p: &Plan, a: Anschluss) -> (String, Freigabestand) {
    let (g, d) = gelesen(p);
    let plan = ableiten(&g, &d.abdichtung, &d.befestigung, a);
    let f = plan.freigabe(Some(&d));
    (plan.stand, f)
}

#[test]
fn untergrundwechsel_macht_die_betroffene_freigabe_ungueltig() {
    let mut p = plan();
    p.anschlussdetail(&setzen(&p, komplett())).unwrap();
    let beide = [Anschluss::Fensterbank, Anschluss::Laibung];
    for a in beide {
        let stand = lies(&p, a).0;
        p.anschlussdetail(&freigeben(stand, a)).unwrap();
        assert_eq!(lies(&p, a).1, Freigabestand::Gueltig("Probe Person".into()));
    }
    let gueltig = |p: &Plan| beide.map(|a| matches!(lies(p, a).1, Freigabestand::Gueltig(_)));

    // Dickere Dämmung verschiebt den Befestigungsgrund von 170 auf 190.
    let mut book = p.book.clone();
    book.walls.insert(1, Spec { insulation: 180., core: 155., ..mauerwerk() });
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    assert_eq!(gueltig(&p), [false, false]);
    p.history(false);
    assert_eq!(gueltig(&p), [true, true]);

    // Dichtbänder berühren die Befestigung nicht, eine Vorwandmontage schon.
    p.anschlussdetail(&abdichten(&p, vollstaendig())).unwrap();
    assert_eq!(gueltig(&p), [true, true]);
    let vorwand = Vorwand { bezeichnung: "Montagezarge".into(), tiefe: Some(100.), quelle: Q.into() };
    p.anschlussdetail(&abdichten(&p, Abdichtung { vorwand, ..vollstaendig() })).unwrap();
    assert_eq!(gueltig(&p), [false, false]);
    p.history(false);

    // Ein anderer Abstand an der Laibung lässt die Sohlbank gültig.
    let mut b = komplett();
    b.mittel.get_mut(&Anschluss::Laibung).unwrap().abstand = Some(400.);
    p.anschlussdetail(&setzen(&p, b)).unwrap();
    assert_eq!(gueltig(&p), [true, false]);
}

#[test]
fn material_und_verschattung_gehoeren_zum_stand() {
    let (a, b) = (Abdichtung::default(), komplett());
    let stand = |g: &Grundlage| ableiten(g, &a, &b, Anschluss::Laibung).stand;
    // Gleiche Dicken, anderer Baustoff.
    let mut beton = mauerwerk();
    beton.assign_material(System::Reinforced);
    assert_ne!(stand(&grundlage(mauerwerk())), stand(&grundlage(beton)));
    // Nur die Breite der Führungsschiene ändert sich.
    let v = Verschattung::vorgabe(Verschattungsart::Raffstore);
    let (schmal, breit) = (verschattet(v, 0.), verschattet(Verschattung { fuehrung: 0.03, ..v }, 0.));
    assert_ne!(stand(&schmal), stand(&breit));
    assert_ne!(schmal.stand(), breit.stand(), "Auch ein alter Vorschlag wird abgewiesen");
}

#[test]
fn uebernahme_laesst_sich_zuruecknehmen_und_alte_projekte_bleiben_gleich() {
    let mut p = plan();
    p.anschlussdetail(&abdichten(&p, vollstaendig())).unwrap();
    let alt = serde_json::to_string(&p.book.anschlussdetails).unwrap();
    assert!(!alt.contains("befestigung"), "Leere Angaben werden nicht gespeichert");
    let befehl = setzen(&p, komplett());
    // Die Vorschau ändert nichts.
    befehl.anwenden(&p.doc, &p.book).unwrap();
    assert!(gelesen(&p).1.befestigung.leer());
    p.anschlussdetail(&befehl).unwrap();
    assert!(p.anschlussdetail(&befehl).unwrap_err().contains("Keine Änderung"));
    let stand = lies(&p, Anschluss::Laibung).0;
    p.anschlussdetail(&freigeben(stand, Anschluss::Laibung)).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, book) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(book.anschlussdetails, p.book.anschlussdetails);
    // Entfernen betrifft nur dieses Paket.
    p.anschlussdetail(&Befehl::Zuruecksetzen { teil: 10, paket: Paket::Befestigung }).unwrap();
    let d = gelesen(&p).1;
    assert!(d.befestigung.leer() && d.freigabe_befestigung.is_empty());
    assert_eq!(d.abdichtung, vollstaendig());
    p.history(false);
    assert_eq!(gelesen(&p).1.befestigung, komplett());
}

#[test]
fn agent_schlaegt_vor_und_gibt_nicht_frei() {
    let mut p = plan();
    let stand = gelesen(&p).0.stand();
    let json = format!(
        r#"{{"befehl":"befestigung","teil":10,"stand":"{stand}","befestigung":{{
            "mittel":{{"laibung":{{"bezeichnung":"Rahmendübel","achse":50}}}},
            "sonnenschutz":{{"wartung":"aussen"}}}}}}"#
    );
    let b = Befehl::aus_json(&json).unwrap();
    assert_eq!(Befehl::aus_json(&serde_json::to_string(&b).unwrap()).unwrap(), b);
    p.anschlussdetail(&b).unwrap();
    assert_eq!(gelesen(&p).1.befestigung.mittel[&Anschluss::Laibung].achse, Some(50.));
    let mut frei = freigeben(lies(&p, Anschluss::Laibung).0, Anschluss::Laibung);
    if let Befehl::Freigeben { durch, .. } = &mut frei {
        *durch = Durch::Agent;
    }
    assert!(p.anschlussdetail(&frei).unwrap_err().contains("Fachperson"));
    let falsch = r#"{"befehl":"befestigung","teil":10,"stand":"","befestigung":{"last":1}}"#;
    assert!(Befehl::aus_json(falsch).is_err());
}

#[test]
fn unmoegliche_eingaben_werden_abgewiesen() {
    let p = plan();
    let fehler = |b: Befestigung| setzen(&p, b).anwenden(&p.doc, &p.book).unwrap_err();
    for achse in [-1., 401., f64::NAN] {
        assert!(fehler(mit(Mittel { achse: Some(achse), ..mittel() })).starts_with("Achse im Rahmen"));
    }
    // Ein Abstand nahe null ergäbe beliebig viele Punkte.
    assert!(fehler(mit(Mittel { abstand: Some(0.), ..mittel() })).starts_with("Größter Abstand"));
    let mut b = komplett();
    b.mittel.insert(Anschluss::Sockel, mittel());
    assert!(fehler(b).contains("Sockel"));
    let raum = Sonnenschutz { wartung_raum: Some(2001.), ..sonnenschutz() };
    assert!(fehler(Befestigung { sonnenschutz: raum, ..komplett() }).starts_with("Wartungsraum"));
}

#[test]
fn zeichnung_verbindet_beide_pakete() {
    let mut p = plan();
    p.anschlussdetail(&setzen(&p, mit(Mittel { randabstand: None, ..mittel() }))).unwrap();
    let bild = |p: &Plan, m: u32| {
        let g = gelesen(p).0;
        let z = zusatz(&p.doc, &p.book, 10, Cut::Jamb, Default::default()).unwrap();
        zeichne_mit(&g.daten, &g.spec, Cut::Jamb, Stufe::neu(m).unwrap(), Some(&z)).unwrap()
    };
    // Nur Befestigung: Die Bänder bleiben als schematisch gekennzeichnet.
    let b = bild(&p, 5);
    let t = texte(&b);
    for text in ["B1 · Offen", "Rahmendübel", "Verlauf schematisch"] {
        assert!(t.contains(&text), "{text}: {t:?}");
    }
    p.anschlussdetail(&abdichten(&p, vollstaendig())).unwrap();
    let z = zusatz(&p.doc, &p.book, 10, Cut::Jamb, Default::default()).unwrap();
    // Sechs Züge aus DET-03 und zwei Achsen.
    assert_eq!((z.linien.len(), z.funde.len()), (8, 1));
    assert_eq!(z.schluss, "Abdichtung: Vorschlag, nicht freigegeben · Befestigung: 1 offen");
    assert_eq!(verlauf::ableiten(&gelesen(&p).0, &vollstaendig(), Anschluss::Laibung).zuege.len(), 6);
    for m in [100, 50, 20, 10, 5, 1] {
        let b = bild(&p, m);
        let t = texte(&b);
        assert_eq!(t.contains(&"Rahmendübel"), m <= 10, "1:{m}");
        assert_eq!(t.contains(&"B1"), m <= 20, "1:{m}");
        assert!(!t.contains(&"Verlauf schematisch"), "1:{m}");
    }
}

#[test]
fn bedienung_uebernimmt_nur_das_gezeigte_paket() {
    let mut ui = Ui::neu();
    ui.oeffnen();
    ui.tippe("Innere Abdichtung", "Probeband");
    ui.druecke("Befestigung und Sonnenschutz");
    ui.tippe("Befestigungsmittel", "Rahmendübel");
    ui.tippe("Randabstand im Grund", "30");
    ui.druecke("Übernehmen");
    let d = ui.plan.book.anschlussdetails.zu(10).expect("übernommen");
    let m = &d.befestigung.mittel[&Anschluss::Laibung];
    assert_eq!((m.bezeichnung.as_str(), m.randabstand), ("Rahmendübel", Some(30.)));
    assert!(d.abdichtung.leer(), "Der Entwurf im anderen Paket bleibt Entwurf");
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert_eq!(e.abdichtung.innen[&Anschluss::Laibung].bezeichnung, "Probeband");
    ui.zurueck();
    assert!(ui.plan.book.anschlussdetails.is_empty());
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert!(e.befestigung.bereinigt().leer(), "Der unberührte Entwurf folgt der Rücknahme");
}

#[test]
fn bedienung_gibt_nur_mit_namen_frei() {
    let mut ui = Ui::neu();
    let b = setzen(&ui.plan, komplett());
    ui.plan.anschlussdetail(&b).unwrap();
    ui.oeffnen();
    ui.druecke("Befestigung und Sonnenschutz");
    let frei = |ui: &Ui| ui.plan.book.anschlussdetails.zu(10).unwrap().freigabe_befestigung.len();
    ui.druecke("Freigeben");
    assert_eq!(frei(&ui), 0, "Ohne Namen keine Freigabe");
    ui.tippe("Name", Q);
    ui.druecke("Freigeben");
    assert_eq!(frei(&ui), 1);
    assert!(matches!(lies(&ui.plan, Anschluss::Laibung).1, Freigabestand::Gueltig(_)));
}
