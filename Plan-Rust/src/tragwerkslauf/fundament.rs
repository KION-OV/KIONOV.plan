//! Die Achse bleibt im Schwerpunkt des tatsächlichen Fundamentkörpers.
//! Bezug, Zuschnitt und Höhe kommen aus dem Gründungsplan von PLAN.
use super::{Annahmen, Book, Doc, Gebaeude, R};
use crate::baukoerper::gruendung::{self, Base, Form};
use tragwerk::lauf::{stab, streifen};

pub(super) fn lesen(p: &mut Gebaeude, doc: &Doc, b: &Book) -> R<()> {
    if b.volumes.footings.items.is_empty() {
        return Ok(());
    }
    gruendung::tragwerk::pruefen(doc, b)?;
    for v in &b.volumes.footings.items {
        let id = format!("fundament/{}", v.id);
        let datum = v.base.resolve(b)?;
        let ziel = match &v.base {
            Base::Floor { .. } => p
                .geschosse
                .get(datum.level)
                .ok_or("Gründung ohne Geschossplatte.")?
                .platte
                .clone(),
            Base::Body { key } => format!("koerper/{key}"),
            Base::Level { .. } => continue, // explizite Sperre aus dem Import bleibt
        };
        if v.form != Form::Strip || !v.steps.is_empty() || v.drop != 0. {
            continue;
        }
        let z = v.top(b)? - v.depth / 2.;
        let f = p.klimaeinheit;
        let linie = [v.a, v.b].map(|q| [q.x * f, q.y * f, z * f]);
        p.streifen(
            id,
            format!("Streifenfundament {}", v.label),
            datum.level,
            ziel,
            linie,
            v.width * f,
            v.depth * f,
        )?;
    }
    Ok(())
}

pub(super) fn unter_grundplatte(p: &Gebaeude) -> bool {
    p.geschosse.first().is_some_and(|g| {
        p.teile
            .iter()
            .any(|t| t.art == streifen::ART && t.bezug.as_ref() == Some(&g.platte))
    })
}

pub(super) fn probe(p: &Gebaeude, a: &mut Annahmen) {
    for t in p.teile.iter().filter(|v| v.art == streifen::ART) {
        let Some(ziel) = t.bezug.as_ref() else {
            continue;
        };
        if let Some(d) = a.flaechen.get_mut(ziel).filter(|d| d.bettung > 0.) {
            d.bettung = 0.;
            d.quelle
                .push_str(" Vertikallager ausschließlich unter den Streifen.");
            // Die freie Platte kann vor der Geschossplatte enden. Dann
            // bildet die anschließende Wand den gemeinsamen Rand.
            if let Some(w) = p.teile.iter().find(|w| {
                w.art == "Wand"
                    && w.geschoss == t.geschoss
                    && w.dicke >= a.trennwand_unter
                    && [w.a, w.b].iter().all(|q| {
                        super::annahmen::im_ring(
                            &p.teile[p.index(ziel).unwrap()].fach.kontur,
                            [q.x, q.y, 0.],
                        )
                    })
            }) {
                d.ziel = w.token.clone();
            }
        }
        let Ok(kontakt) = streifen::kontakt(p, t) else {
            continue;
        };
        let quelle=format!("{} Gebetteter Rechteckstab, starrer Plattenanschluss über die Achsüberdeckung. Zug und Druck. Keine Prüfung des Baugrunds.",a.quelle);
        a.staebe.insert(
            t.token.clone(),
            stab::Eingabe {
                quelle,
                material: a.material.clone(),
                e_gpa: a.e_modul,
                nu: a.querdehnzahl,
                wichte: a.wichte,
                sohle: Some(streifen::Ansatz {
                    ks: a.bettung,
                    kontakt,
                }),
                ..Default::default()
            },
        );
    }
    if a.staebe.values().any(|d| d.sohle.is_some()) {
        // Lange Plattenränder, Wandzüge und Streifen vor der Triangulation
        // gemeinsam unterteilen. Kein nachträgliches Zusammenlegen von
        // Knoten neben den schmalen Stegen der Treppenöffnungen.
        a.zielweite = Some(1.5);
    }
    if unter_grundplatte(p) {
        a.bettung = 0.;
    }
}

#[test]
fn bim20_mit_streifen_bis_zum_baugrund() -> R<()> {
    use crate::{app::Plan, referenzwohnhaus::GEBAEUDE};
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.show_reference(&GEBAEUDE, crate::referenzgebaeude::bauen(&GEBAEUDE)?);
    p.switch_floor(1);
    let (m, _) = p.tragbild()?;
    let a = super::modell::probe(&m, false);
    assert!(unter_grundplatte(&m));
    assert_eq!(a.staebe.values().filter(|v| v.sohle.is_some()).count(), 7);
    // Der globale Plattenmodul ist hier nicht aktiv.
    assert!(a
        .staebe
        .values()
        .all(|v| v.sohle.as_ref().is_some_and(|b| b.ks == 20.)));
    assert_eq!(a.bettung, 0.);
    let f = &p.book.volumes.footings.items[0];
    let id = format!("fundament/{}", f.id);
    let mut offen = a.clone();
    offen.staebe.get_mut(&id).unwrap().sohle = None;
    let grund = p.tragwerkslauf_starten(offen, None).unwrap_err();
    assert!(
        grund.contains(&id) && p.tragwerkslauf.auswahl == id,
        "{grund}"
    );
    assert_eq!(a.flaechen.len(), 4);
    assert!(a
        .flaechen
        .values()
        .all(|d| d.funktion == tragwerk::lauf::flaechen::Funktion::Schale && d.bettung == 0.));
    let mut doppelt = a.clone();
    let freie = m
        .teile
        .iter()
        .filter(|t| t.art == streifen::ART)
        .filter_map(|t| t.bezug.as_ref())
        .find(|k| a.flaechen.contains_key(*k))
        .ok_or("Streifen unter freier Platte fehlen.")?;
    doppelt.flaechen.get_mut(freie).unwrap().bettung = 20.;
    let fehler = super::annahmen::ableiten(&m, &doppelt, &p.book.tragangaben)
        .err()
        .ok_or("Doppelte Bettung zugelassen.")?;
    assert!(
        fehler.contains(freie) && fehler.contains("Doppellagerung"),
        "{fehler}"
    );
    p.tragwerkslauf_starten(a, None)?;
    p.tragwerkslauf_abwarten()?;
    let e = p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .ok_or("BIM-20 · Lauf ungültig.")?;
    let mut fein = e.annahmen.clone();
    fein.teilung *= 2;
    let zweites = super::rechnen(
        &p.doc,
        &p.book,
        &fein,
        &std::sync::atomic::AtomicBool::new(false),
    )?;
    assert!(zweites.knoten > e.knoten && zweites.elemente > e.elemente);
    for f in &zweites.faelle {
        let v = e.faelle.iter().find(|x| x.name == f.name).unwrap();
        assert!(f.verbindungen.len() > v.verbindungen.len());
        for (x, y) in v
            .resultierende
            .iter()
            .flatten()
            .zip(f.resultierende.iter().flatten())
        {
            assert!(
                (x - y).abs() < 1e-5,
                "{} · Last oder Reaktion {x} → {y}",
                f.name
            );
        }
    }
    for e in [e.as_ref(), &zweites] {
        assert!(e.ecklager.is_empty() && e.nicht_enthalten.is_empty());
        assert_eq!(e.bilanz.len(), 4);
        assert_eq!(e.faelle.len(), 12);
        assert!(e.faelle.iter().any(|f| f.name == "G"));
        let eigenlast = p
            .book
            .volumes
            .footings
            .items
            .iter()
            .map(|v| 25. * v.width * v.length() * v.depth)
            .sum::<f64>();
        assert!((eigenlast - 403.325).abs() < 1e-6, "{eigenlast} kN");
        for f in &e.faelle {
            assert_eq!(f.boden.len(), 7);
            let mut sum = 0.;
            let mut fl = 0.;
            for v in &p.book.volumes.footings.items {
                let key = format!("fundament/{}", v.id);
                let b = &f.boden[&key];
                assert!(f.staebe.contains_key(&key));
                assert_eq!(e.protokoll.eingaben[&key].herkunft.objekt, key);
                assert!((b.flaeche_m2 - v.width * v.length()).abs() < 1e-7 && b.rest_kn < 1e-5);
                assert!(f.verbindungen.iter().filter(|x| x.0 == key).count() >= 2);
                let eigenlast = if f.name == "G" {
                    25. * v.width * v.depth * v.length()
                } else {
                    0.
                };
                if matches!(f.name.as_str(), "G" | "Q") {
                    let anschluss = f
                        .verbindungen
                        .iter()
                        .filter(|x| x.0 == key)
                        .map(|x| x.4[2])
                        .sum::<f64>();
                    assert!(
                        (anschluss + b.kraft_kn - eigenlast).abs() < 1e-5,
                        "{} · {key} · Anschluss {anschluss}, Sohle {}, Eigenlast {eigenlast}",
                        f.name,
                        b.kraft_kn
                    );
                }
                fl += b.flaeche_m2;
                sum += b.kraft_kn;
            }
            // UG 2 × (10,65 + 8,35), Anbau 2 × (4 - 0,18 - 0,325) + 4,65 m.
            assert!((fl - 32.266).abs() < 1e-6);
            assert!((sum + f.last).abs() < 1e-5 && (sum - f.reaktion).abs() < 1e-5);
            if f.name == "G" {
                let min = f
                    .boden
                    .values()
                    .map(|b| b.druck_kpa[0])
                    .fold(f64::INFINITY, f64::min);
                let max = f
                    .boden
                    .values()
                    .map(|b| b.druck_kpa[1])
                    .fold(f64::NEG_INFINITY, f64::max);
                println!("BIM-20 · {} Knoten, {} Elemente, {} Arme · G {:.8} kN, Bettung {sum:.8} kN auf {fl:.6} m², Rest {:.2e} · Pressung {min:.6} bis {max:.6} kPa",e.knoten,e.elemente,f.verbindungen.len(),f.last,e.restfehler);
            }
        }
    }
    p.traglauf_ablegen(true)?;
    // Im Menü-Wohnhaus muss auch die native Projektdatei die Sohlwerte
    // mit den Eingaben desselben Fundaments wieder zusammenführen.
    let vorher = p.book.rechenarchiv.clone();
    let datei = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("STR-14-BIM-20-{}.kplan", crate::ausgabe::uid()));
    p.save_to(&datei, "kplan")?;
    drop(p);
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.request_path(datei.clone());
    assert_eq!(
        p.files.project_path(),
        Some(datei.as_path()),
        "{:?}",
        p.notice
    );
    p.traglauf_laden()?;
    assert!(p.book.rechenarchiv == vorher);
    {
        let stand = crate::rechnung::Rechenstand::aus_projekt(&p.book, super::beleg::FACH)?;
        assert_eq!(stand.archiv.len(), 1);
        let lauf = &stand.archiv[0];
        assert!(lauf.freigabe.is_none());
        assert!(!lauf.eingaben.contains_key("tragwerk/annahmen#Bettung"));
        let mut flaeche = 0.;
        let mut reaktion = 0.;
        for v in &p.book.volumes.footings.items {
            let key = format!("fundament/{}", v.id);
            let ks = &lauf.eingaben[&format!("{key}#Bettung")];
            assert_eq!(ks.herkunft.objekt, key);
            assert_eq!((ks.wert, ks.einheit.as_str()), (20_000., "kN/m³"));
            let (a, u) = &lauf.werte[&format!("G/{key}/boden/flaeche")];
            assert_eq!(u, "m²");
            flaeche += a;
            let (r, u) = &lauf.werte[&format!("G/{key}/boden/reaktion")];
            assert_eq!(u, "kN");
            reaktion += r;
        }
        assert!((flaeche - 32.266_f64).abs() < 1e-6);
        assert!((reaktion + lauf.werte["G/last/Fz"].0).abs() < 1e-5);
        println!(
            "BIM-20 · sieben Sohlreaktionen aus {} · {reaktion:.6} kN",
            datei.display()
        );
    }
    let mut b = p.book.clone();
    b.volumes.footings.items[0].depth += 0.01;
    p.try_commit_all(p.doc.clone(), b, false)?;
    assert!(p
        .tragwerkslauf
        .gueltig(p.tragwerkslauf_revision())
        .is_none());
    assert!(p.traglauf_laden().unwrap_err().contains(&id));
    assert!(p.book.rechenarchiv == vorher);
    drop(p);
    std::fs::remove_file(datei).map_err(|e| e.to_string())?;
    Ok(())
}
