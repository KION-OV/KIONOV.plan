//! DET-03, DET-04 · Texte in vier Sprachen. Geprüft werden Tabelle, erzeugte
//! Sätze, freie Angaben und das Fenster selbst.
use super::{
    bedientest::Ui,
    befestigung,
    befestigungstest::{komplett, mit, mit_sturz, mittel, sonnenschutz, verschattet},
    sprache::{offen, Texte, VORLAGEN, WORTE},
    tests::{angabe, buch, fenster, grundlage, mauerwerk, plan, raum, setzen, texte, vollstaendig, Q},
    verlauf, zeichnung, *,
};
use crate::{
    detail::{material::System, Cut},
    detailstufe::{zeichne_mit, Stufe},
    oeffnung::{Kasten, Kastenlage, Verschattung, Verschattungsart},
    planbuch::Sprache,
};
use std::collections::BTreeSet;

/// Lücken eines Musters in ihrer Reihenfolge.
fn luecken(muster: &str) -> Vec<&str> {
    muster.split('{').skip(1).map(|t| t.split_once('}').unwrap().0).collect()
}

#[test]
fn tabelle_ist_vollstaendig_und_eindeutig() {
    let mut schluessel = BTreeSet::new();
    for zeile in WORTE.iter().chain(VORLAGEN) {
        assert!(schluessel.insert(zeile[0]), "doppelt: {}", zeile[0]);
        assert!(zeile.iter().all(|t| !t.trim().is_empty()), "{}", zeile[0]);
    }
    assert!(WORTE.iter().flatten().all(|t| !t.contains('{')));
    for zeile in VORLAGEN {
        let arten = luecken(zeile[0]);
        assert!(!arten.is_empty(), "{}", zeile[0]);
        assert!(arten.iter().all(|a| ["z", "b", "k", "n", "l", "f", "s"].contains(a)), "{}", zeile[0]);
        let soll: BTreeSet<String> = (0..arten.len()).map(|i| i.to_string()).collect();
        for t in &zeile[1..] {
            let ist = luecken(t);
            assert_eq!(ist.len(), arten.len(), "Jede Lücke genau einmal: {t}");
            assert_eq!(ist.into_iter().map(str::to_owned).collect::<BTreeSet<_>>(), soll, "{t}");
        }
    }
}

/// Verschiedene Wände, Einbaulagen, Kästen und Lücken in den Angaben.
fn faelle() -> Vec<(Grundlage, Abdichtung, Befestigung)> {
    let mut grundlagen = vec![
        grundlage(mauerwerk()),
        grundlage(mit_sturz(mauerwerk())),
        grundlage(Spec { recess: 60., ..mauerwerk() }),
        grundlage(Spec { recess: 280., ..mauerwerk() }),
    ];
    for system in [System::TimberComposite, System::SteelFrame, System::Reinforced, System::Clt] {
        let mut s = Spec { wood: true, ..mauerwerk() };
        s.assign_material(system);
        grundlagen.push(grundlage(s));
    }
    // Ohne gespeicherten Aufbau und ohne Quelle der Freiräume.
    grundlagen.push(Grundlage::neu(&fenster(), &Book::default(), 10).unwrap());
    // Wandaufbau und Wanddicke passen nicht zusammen.
    let doc = raum(Kind::Window, 1.2, 1.3, 0.9, 0.3);
    grundlagen.push(Grundlage::neu(&doc, &buch(&doc, mauerwerk()), 10).unwrap());
    // Bodentief als Tür und als Fenster.
    let mut book = Book::default();
    book.walls.insert(1, mauerwerk());
    for kind in [Kind::Door, Kind::Window] {
        grundlagen.push(Grundlage::neu(&raum(kind, 1.0, 2.1, 0., 0.36), &book, 10).unwrap());
    }
    for art in Verschattungsart::ALLE {
        for anschlag in [0., 28.] {
            grundlagen.push(verschattet(Verschattung::vorgabe(art), anschlag));
        }
    }
    let raffstore = Verschattung::vorgabe(Verschattungsart::Raffstore);
    for lage in Kastenlage::ALLE {
        let kasten = Some(Kasten { lage, hoehe: 0.24, tiefe: 0.2 });
        grundlagen.push(verschattet(Verschattung { kasten, ..raffstore }, 28.));
    }

    let mut knapp = vollstaendig();
    for b in knapp.innen.values_mut().chain(knapp.aussen.values_mut()) {
        (b.breite, b.auf_rahmen, b.auf_bauteil) = (Some(62.5), Some(60.), Some(300.));
    }
    let halb = Abdichtung {
        innen: BTreeMap::from([(Anschluss::Laibung, Band { breite: Some(100.), ..Band::default() })]),
        vorwand: Vorwand { bezeichnung: "Montagezarge".into(), tiefe: Some(120.), quelle: String::new() },
        ..Abdichtung::default()
    };
    let vorwand = Vorwand { bezeichnung: "Montagezarge".into(), tiefe: Some(200.), quelle: Q.into() };
    let vorn = Abdichtung { vorwand, schwelle: angabe("Winkel"), kasten: angabe("Dämmkeil"), ..vollstaendig() };
    let dichtungen = [Abdichtung::default(), vollstaendig(), knapp, halb, vorn];

    let wartung = |seite| Sonnenschutz {
        einbau_hoehe: Some(900.),
        einbau_tiefe: Some(900.),
        schiene_tiefe: Some(200.),
        wartung: Some(seite),
        wartung_raum: Some(300.),
        ..sonnenschutz()
    };
    let mut befestigungen = vec![
        Befestigung::default(),
        Befestigung { sonnenschutz: sonnenschutz(), unterbau: angabe("Konsole"), ..komplett() },
        mit(Mittel { bezeichnung: String::new(), quelle: String::new(), ..mittel() }),
        mit(Mittel { achse: Some(10.), ..mittel() }),
        mit(Mittel { achse: Some(20.), ..mittel() }),
        mit(Mittel { achse: Some(390.), eckabstand: Some(700.), ..mittel() }),
        mit(Mittel { verankerung: Some(500.), eckabstand: Some(588.), ..mittel() }),
        Befestigung { mittel: BTreeMap::from([(Anschluss::Laibung, Mittel::default())]), ..Befestigung::default() },
    ];
    befestigungen
        .extend(Wartungsseite::ALLE.map(|seite| Befestigung { sonnenschutz: wartung(seite), ..komplett() }));

    let mut out = Vec::new();
    for g in &grundlagen {
        for (i, b) in befestigungen.iter().enumerate() {
            out.push((g.clone(), dichtungen[i % dichtungen.len()].clone(), b.clone()));
        }
        out.extend(dichtungen.iter().map(|a| (g.clone(), a.clone(), Befestigung::default())));
    }
    out
}

/// Jeder Satz des Fachkerns findet seine Übersetzung.
#[test]
fn erzeugte_texte_haben_einen_eintrag_in_der_tabelle() {
    let mut saetze = BTreeSet::new();
    for (g, a, b) in faelle() {
        for anschluss in ANSCHLUESSE {
            let (v, p) = (verlauf::ableiten(&g, &a, anschluss), befestigung::ableiten(&g, &a, &b, anschluss));
            for s in v.stellen.iter().chain(&p.stellen) {
                saetze.extend([s.titel(), s.text.clone(), s.ort(&g, anschluss)]);
            }
            saetze.extend(v.sperren(&a));
            saetze.extend(p.sperren(&b));
            saetze.extend(p.punkte_text());
            saetze.extend(p.koerper.iter().map(|k| k.name.clone()));
            saetze.extend(p.grund.iter().map(|x| format!("Befestigungsgrund: {}", x.name)));
            saetze.insert(g.name(anschluss).to_owned());
            for f in [Freigabestand::Offen, Freigabestand::Gueltig(Q.into()), Freigabestand::Veraltet(Q.into())] {
                saetze.insert(zeichnung::schluss("Abdichtung", v.sperren(&a).len(), &f));
                saetze.insert(zeichnung::schluss("Befestigung", p.sperren(&b).len(), &f));
            }
        }
        saetze.extend(g.typ.iter().filter_map(|t| t.verschattung).map(|v| v.text()));
    }
    assert!(saetze.len() > 100, "Nur {} verschiedene Sätze", saetze.len());
    let fehlt: Vec<_> = saetze.iter().filter(|t| offen(t).iter().any(|o| o != "Montagezarge")).collect();
    assert!(fehlt.is_empty(), "{fehlt:#?}");
    for t in &saetze {
        assert_eq!(&Sprache::neu(0).satz(t), t, "Deutsch bleibt wortgleich");
    }
}

#[test]
fn meldungen_haben_einen_eintrag_in_der_tabelle() {
    let mut p = plan();
    let mut meldungen = Vec::new();
    let befehl = setzen(&p, vollstaendig());
    meldungen.push(p.anschlussdetail(&befehl).unwrap());
    meldungen.push(p.anschlussdetail(&befehl).unwrap_err());
    let frei = |stand: &str, name: &str, anschluss| Befehl::Freigeben {
        teil: 10,
        paket: Paket::Abdichtung,
        anschluss,
        stand: stand.into(),
        name: name.into(),
        durch: Default::default(),
    };
    let g = Grundlage::neu(&p.doc, &p.book, 10).unwrap();
    let stand = verlauf::ableiten(&g, &vollstaendig(), Anschluss::Laibung).stand;
    meldungen.push(p.anschlussdetail(&frei("alt", Q, Anschluss::Laibung)).unwrap_err());
    meldungen.push(p.anschlussdetail(&frei(&stand, " ", Anschluss::Laibung)).unwrap_err());
    meldungen.push(p.anschlussdetail(&frei(&stand, Q, Anschluss::Sockel)).unwrap_err());
    meldungen.push(p.anschlussdetail(&frei(&stand, Q, Anschluss::Laibung)).unwrap());
    meldungen.push(p.anschlussdetail(&Befehl::Zuruecksetzen { teil: 10, paket: Paket::Abdichtung }).unwrap());
    meldungen.push(p.anschlussdetail(&Befehl::Zuruecksetzen { teil: 10, paket: Paket::Abdichtung }).unwrap_err());
    let stand = verlauf::ableiten(&g, &Abdichtung::default(), Anschluss::Laibung).stand;
    meldungen.push(p.anschlussdetail(&frei(&stand, Q, Anschluss::Laibung)).unwrap_err());
    let alt = Befehl::Abdichtung { teil: 10, stand: "alt".into(), abdichtung: vollstaendig() };
    meldungen.push(p.anschlussdetail(&alt).unwrap_err());
    let lang = Abdichtung { kasten: angabe(&"x".repeat(301)), ..vollstaendig() };
    meldungen.push(p.anschlussdetail(&setzen(&p, lang)).unwrap_err());
    let mut breit = vollstaendig();
    breit.innen.get_mut(&Anschluss::Laibung).unwrap().breite = Some(5000.);
    meldungen.push(p.anschlussdetail(&setzen(&p, breit)).unwrap_err());
    meldungen.push(Grundlage::neu(&p.doc, &p.book, 999).unwrap_err());
    for t in &meldungen {
        assert_eq!(offen(t), Vec::<String>::new(), "{t}");
        for lang in 1..4 {
            assert_ne!(&Sprache::neu(lang).satz(t), t);
        }
    }
}

#[test]
fn saetze_werden_ganz_uebersetzt() {
    let satz = "Die Achse bei 162,5 mm liegt in der Schicht Mineralwolle. Fester Grund reicht von 170 bis 345 mm.";
    let soll = [
        satz,
        "L’asse a 162,5 mm si trova nello strato lana minerale. Il supporto solido va da 170 a 345 mm.",
        "The axis at 162.5 mm lies in the layer mineral wool. Solid substrate extends from 170 to 345 mm.",
        "L’axe à 162,5 mm se trouve dans la couche laine minérale. Le support solide s’étend de 170 à 345 mm.",
    ];
    for (lang, soll) in soll.into_iter().enumerate() {
        assert_eq!(Sprache::neu(lang).satz(satz), soll);
    }
    let satz = "Kollision: Wartung von innen: Mauerwerk ragt 145 mm in den Wartungsraum.";
    let soll = [
        satz,
        "Collisione: Manutenzione dall’interno: muratura sporge di 145 mm nello spazio di manutenzione.",
        "Clash: Maintenance from inside: masonry projects 145 mm into the maintenance space.",
        "Collision : Entretien par l’intérieur : maçonnerie dépasse de 145 mm dans l’espace d’entretien.",
    ];
    for (lang, soll) in soll.into_iter().enumerate() {
        assert_eq!(Sprache::neu(lang).satz(satz), soll);
    }
    let ort = "beidseitig, 115 bis 155 mm ab Außenfläche, 12 bis 37,5 mm ab Rohbaukante";
    assert_eq!(
        Sprache::neu(2).satz(ort),
        "both sides, 115 to 155 mm from the outer face, 12 to 37.5 mm from the structural edge"
    );
    // Eigene Zahlenform bei deutscher Beschriftung.
    assert_eq!(Sprache { lang: 0, zahlen: 2 }.satz("Fuge oben 12,5 mm ohne Quelle."), "Fuge oben 12.5 mm ohne Quelle.");
}

/// Produkte und Personen gleichen manchmal einem Fachbegriff. Sie bleiben, wie
/// sie eingegeben sind.
#[test]
fn freie_angaben_bleiben_im_wortlaut() {
    let s = Sprache::neu(2);
    assert_eq!(s.satz("Abdichtung: freigegeben von Sturz"), "Sealing: approved by Sturz");
    assert_eq!(s.name_mit_mass("Dämmung · Außen 2,5 · 92,5 mm"), "Dämmung · Außen 2,5 · 92.5 mm");
    assert_eq!(s.name_mit_mass("Konsole · Rohdecke 1,2"), "Konsole · Rohdecke 1,2");
    let breit = "Dämmung ist 80 mm breit. Nötig sind 30 + 12 + 50 = 92 mm für Rahmen, Fuge und Bauteil.";
    assert!(s.satz(breit).starts_with("Dämmung is 80 mm wide."));

    let mut p = plan();
    let mut a = vollstaendig();
    a.innen.get_mut(&Anschluss::Laibung).unwrap().bezeichnung = "Innenputz".into();
    p.anschlussdetail(&setzen(&p, a)).unwrap();
    let stand = Grundlage::neu(&p.doc, &p.book, 10).unwrap().stand();
    let befestigung = mit(Mittel { bezeichnung: "Laibung".into(), ..mittel() });
    p.anschlussdetail(&Befehl::Befestigung { teil: 10, stand, befestigung }).unwrap();
    let g = Grundlage::neu(&p.doc, &p.book, 10).unwrap();
    for lang in 0..4 {
        let z = zusatz(&p.doc, &p.book, 10, Cut::Jamb, Sprache::neu(lang)).unwrap();
        let b = zeichne_mit(&g.daten, &g.spec, Cut::Jamb, Stufe::neu(10).unwrap(), Some(&z)).unwrap();
        let t = texte(&b);
        let ebene = ["Innere Abdichtung", "Sigillatura interna", "Inner seal", "Étanchéité intérieure"][lang];
        let grund =
            ["Mauerwerk · 3 Punkte", "Muratura · 3 punti", "Masonry · 3 points", "Maçonnerie · 3 points"][lang];
        for soll in ["Innenputz · 100 mm", "Laibung", ebene, grund] {
            assert!(t.contains(&soll), "{lang} {soll}: {t:?}");
        }
    }
}

/// Das Fenster zeigt beide Pakete an allen Anschlüssen in jeder Sprache. Ein
/// fester Text ohne Eintrag bricht den Test in `Texte::wort` ab.
#[test]
fn fenster_laeuft_in_vier_sprachen() {
    for lang in 0..4 {
        let mut ui = Ui::neu();
        ui.plan.book.sheets.bedienung_setzen(lang);
        ui.oeffnen();
        for paket in Paket::ALLE {
            ui.druecke(paket.titel());
            for a in ANSCHLUESSE {
                ui.druecke(a.name());
            }
        }
        ui.druecke("Laibung");
        ui.druecke("Dämmung und Abdichtung");
        ui.tippe("Innere Abdichtung", "Probeband");
        ui.druecke("Übernehmen");
        let d = ui.plan.book.anschlussdetails.zu(10).expect("übernommen");
        assert_eq!(d.abdichtung.innen[&Anschluss::Laibung].bezeichnung, "Probeband");
        let soll = ["übernommen", "applicato", "applied", "appliqué"][lang];
        let notiz = ui.plan.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
        assert!(notiz.contains(soll), "{lang}: {notiz}");
    }
}
