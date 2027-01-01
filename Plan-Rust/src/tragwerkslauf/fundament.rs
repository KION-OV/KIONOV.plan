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
    // Identische Geometrie, Lasten, Teilungen und Grenzen. Zuerst
    // die Bettung ändern, dann beide Schalenansätze auf beiden Rastern. Die stärkste
    // Änderung der vertikalen Verbundkraft aus dem ersten Paar bleibt
    // bei allen Gegenproben als physischer Messort erhalten.
    let mut messort = None;
    for (integriert, innen, raster) in [
        (false, false, false),
        (true, false, false),
        (true, true, false),
        (true, false, true),
        (true, true, true),
    ] {
        let mut v = a.clone();
        v.integriert = integriert;
        v.innenrotation = innen;
        v.achsraster = raster;
        v.kontrollnetz = true;
        v.knickfall = Some("G".into());
        v.folge = Some(Box::new(netzauftrag()));
        let beginn = std::time::Instant::now();
        p.tragwerkslauf_starten(v, None)?;
        p.tragwerkslauf_abwarten()?;
        let e = p
            .tragwerkslauf
            .gueltig(p.tragwerkslauf_revision())
            .ok_or("BIM-20 · Vergleich veraltet.")?;
        assert_eq!(e.protokoll.methode.version, 3);
        println!(
            "Zeit Haus mit Netzfolge und Stabilität {:.3} s",
            beginn.elapsed().as_secs_f64()
        );
        let reihe = e.konvergenz.as_ref().ok_or("Netzfolge fehlt.")?;
        let fall = e.faelle.iter().find(|f| f.name == "G").unwrap();
        let faktor = fall.stabilitaet.as_ref().unwrap();
        println!(
            "BIM-20 integriert={integriert} innen={innen} raster={raster} · {} Knoten · α {:?} · {} · G {:.8} kN",
            e.knoten,
            faktor.as_ref().map(|s| (s.faktor, s.ort_m)),
            reihe.ende,
            fall.last
        );
        assert!(super::fenster::pruefwerte::bericht(e).contains("Sohlpressung"));
        let mut vorher = e.knoten;
        for (index, stufe) in reihe.stufen.iter().enumerate() {
            let z = &stufe.abgleich;
            let fest = &reihe.stufen[0].messorte;
            assert_eq!(fest.len(), stufe.messorte.len());
            assert!(fest.iter().any(|q| q.zone == 2));
            for (anfang, q) in fest.iter().zip(&stufe.messorte) {
                assert_eq!(
                    (
                        &anfang.teil,
                        &anfang.fall,
                        &anfang.groesse,
                        anfang.ort_m,
                        anfang.achsen
                    ),
                    (&q.teil, &q.fall, &q.groesse, q.ort_m, q.achsen)
                );
                if index == 1 {
                    assert_eq!(anfang.werte.unwrap()[1], q.werte.unwrap()[0]);
                }
                println!(
                    "Feldort {} · {} · {} · {} bei {:.6?} · {:.6?} · Sprung {:.6?} · Grenze {:.6}",
                    q.zone, q.fall, q.teil, q.groesse, q.ort_m, q.werte, q.sprung, q.grenze
                );
            }
            for (i, zone) in stufe.zonen.iter().enumerate() {
                for keys in [
                    &["Nx", "Ny", "Nxy"][..],
                    &["Mx", "My", "Mxy"][..],
                    &["Qx", "Qy"][..],
                    &["Q*x", "Q*y"][..],
                ] {
                    let sum = keys
                        .iter()
                        .filter_map(|&key| zone.get(key))
                        .fold([0_usize; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
                    let wechsel = keys
                        .iter()
                        .filter_map(|&key| stufe.wechsel[i].get(key))
                        .sum::<usize>();
                    assert!(wechsel <= sum[1]);
                    if sum[0] > 0 {
                        println!(
                            "Zone {i} {} · geprüft/über/offen {sum:?} · Wechsel {wechsel}",
                            keys[0]
                        );
                    }
                }
            }
            let alpha = stufe.stabilitaet.as_ref().unwrap();
            println!("{} Knoten · {} Elemente · Feld {}/{} · {} offen · uz {:?} · Linien {:?} · α {:?} · MAC {:?}",stufe.knoten,stufe.elemente,stufe.feldueberschreitungen,stufe.feldpruefungen,stufe.unentschieden,z.gemeinsam_xyz[2],z.linienarme,alpha.as_ref().map(|s|(s.faktor,s.ort_m)),stufe.mac.first());
            println!(
                "Offene Stellen {:?} · Kanten {:?} · Winkel {:.4} · Arbeit G {:?} · Rest {:?}",
                stufe.offene,
                stufe.kanten_m,
                stufe.kleinster_winkel_grad,
                z.arbeit["G"]
                    .each_ref()
                    .map(|w| (w.staebe, w.schalen, w.federn, w.rest())),
                z.rest
            );
            for x in stufe.spitzen.iter().take(3) {
                println!(
                    "{} · {} · {} bei {:.5?} m · {:.8} → {:.8} {} · Grenze {:.8} · {:?}",
                    x.fall,
                    x.teil,
                    x.groesse,
                    x.ort_m,
                    x.vorher,
                    x.nachher,
                    x.einheit,
                    x.grenze,
                    x.merkmale
                );
            }
            assert!(
                stufe.durchgehend_feiner
                    && stufe.knoten > vorher
                    && z.linienarme[1] > z.linienarme[0]
            );
            vorher = stufe.knoten;
            assert!(z.bettung_kn_m.iter().all(|v| (v - 645_320.).abs() < 1e-5));
            assert!(z
                .last_delta
                .iter()
                .chain(&z.lager_delta)
                .all(|v| v.abs() < 1e-5));
            assert!(z.arbeit["G"].iter().all(|w| w.rest().abs() < 1e-6));
            let kontakt = |x: &&tragwerk::lauf::streifen::Messung| x.bereich.is_some();
            if index > 0 {
                let alt = &reihe.stufen[index - 1].abgleich.streifen;
                let mittel = alt.iter().filter(kontakt).collect::<Vec<_>>();
                assert_eq!(mittel.len(), z.streifen.iter().filter(kontakt).count());
                for (u, v) in mittel.into_iter().zip(z.streifen.iter().filter(kontakt)) {
                    assert_eq!(
                        (&u.teil, &u.fall, &u.groesse, u.ort_m, u.bereich),
                        (&v.teil, &v.fall, &v.groesse, v.ort_m, v.bereich)
                    );
                    assert_eq!(u.werte[1], v.werte[0]);
                }
            }
            for f in &e.faelle {
                for key in f.boden.keys() {
                    let alle = z
                        .streifen
                        .iter()
                        .filter(|x| &x.teil == key && x.fall == f.name)
                        .collect::<Vec<_>>();
                    if matches!(f.name.as_str(), "G" | "Q") {
                        let v = p
                            .book
                            .volumes
                            .footings
                            .items
                            .iter()
                            .find(|q| format!("fundament/{}", q.id) == *key)
                            .unwrap();
                        let g = if f.name == "G" {
                            25. * v.width * v.depth * v.length()
                        } else {
                            0.
                        };
                        let druck = alle
                            .iter()
                            .copied()
                            .filter(|x| x.groesse == "Sohlpressung")
                            .collect::<Vec<_>>();
                        // Die Folge steht schon in Achsrichtung, auch bei schrägen Streifen.
                        for r in 0..2 {
                            let anschluss = alle
                                .iter()
                                .filter(|x| x.groesse == "Verbund · Fz")
                                .map(|x| x.werte[r])
                                .sum::<f64>();
                            let sohle = druck
                                .windows(2)
                                .map(|w| {
                                    let (a, b) = (w[0], w[1]);
                                    let l =
                                        (b.ort_m[0] - a.ort_m[0]).hypot(b.ort_m[1] - a.ort_m[1]);
                                    l * v.width * (a.werte[r] + b.werte[r]) * 0.5
                                })
                                .sum::<f64>();
                            assert!(
                                (anschluss + sohle - g).abs() < 1e-5,
                                "{key} · Anschluss {anschluss}, Sohle {sohle}, Eigenlast {g}"
                            );
                        }
                    }
                    for art in [
                        "Setzung",
                        "Sohlpressung",
                        "Ende A · Qz",
                        "Ende B · Qz",
                        "Verbund · Fz",
                    ] {
                        assert!(
                            alle.iter().any(|x| x.groesse == art),
                            "{key} · {} · {art} fehlt",
                            f.name
                        );
                    }
                }
            }
            for art in [
                "Setzung",
                "Sohlpressung",
                "Verbund · Fz",
                "Stabverbund · Fz",
            ] {
                let alle = z.streifen.iter().filter(|x| x.groesse == art);
                let n = alle.clone().count();
                println!(
                    "Alle Fälle · {art} · {}/{n} über Ziel",
                    alle.filter(|x| x.ueber()).count()
                );
            }
            for art in [
                "Setzung",
                "Sohlpressung",
                "Verbund · Fz",
                "Stabverbund · Fz",
                "Stabverbund · My",
                "Verbund · Mx",
                "Verbund · My",
                "Ende A · Qz",
                "Ende B · Qz",
            ] {
                let werte = z
                    .streifen
                    .iter()
                    .filter(|x| x.fall == "G" && x.groesse == art)
                    .collect::<Vec<_>>();
                let delta = |v: &tragwerk::lauf::streifen::Messung| (v.werte[1] - v.werte[0]).abs();
                let x = werte
                    .iter()
                    .max_by(|a, b| delta(a).total_cmp(&delta(b)))
                    .unwrap();
                if art == "Verbund · Fz" {
                    let ort = messort.get_or_insert_with(|| (x.teil.clone(), x.ort_m, x.bereich));
                    let name = p
                        .book
                        .volumes
                        .footings
                        .items
                        .iter()
                        .find(|f| format!("fundament/{}", f.id) == ort.0)
                        .unwrap();
                    for pruefung in [
                        "Verbund · Fz",
                        "Stabverbund · Fz",
                        "Verbund · My",
                        "Stabverbund · My",
                    ] {
                        let m = z
                            .streifen
                            .iter()
                            .find(|q| {
                                q.teil == ort.0
                                    && q.ort_m == ort.1
                                    && q.bereich == ort.2
                                    && q.fall == "G"
                                    && q.groesse == pruefung
                            })
                            .ok_or("Messort im Verbund verloren.")?;
                        println!("Fest · {} bei {:.5?} m · {pruefung} · {:.6?} {} · Δ {:.6} · Grenze {:.6}",name.label,m.ort_m,m.werte,m.einheit,delta(m),m.grenze);
                    }
                }
                let nr = p
                    .book
                    .volumes
                    .footings
                    .items
                    .iter()
                    .find(|v| format!("fundament/{}", v.id) == x.teil)
                    .unwrap();
                println!("G · {art} · {}/{} über Ziel · {} bei {:.5?} m · {:.8?} {} · Δ {:.8} · Grenze {:.8}",werte.iter().filter(|v|v.ueber()).count(),werte.len(),nr.label,x.ort_m,x.werte,x.einheit,delta(x),x.grenze);
            }
            if integriert {
                let mut n = 0;
                for x in z
                    .streifen
                    .iter()
                    .filter(|x| x.groesse.starts_with("Freischnitt") && x.groesse.ends_with("Qz"))
                {
                    if z.streifen.iter().any(|q| {
                        q.teil == x.teil
                            && q.bereich.is_some()
                            && q.ort_m
                                .iter()
                                .zip(x.ort_m)
                                .all(|(a, b)| (a - b).abs() < 1e-8)
                    }) {
                        continue;
                    }
                    assert!(x.werte.iter().all(|v| v.abs() < 1e-5), "{x:?}");
                    n += 1;
                }
                assert_eq!(n, 6 * e.faelle.len());
                println!("{n} freie Enden über alle Fälle mit linear verteilter Bettung im Gleichgewicht.");
            }
            assert!(
                !reihe.erreicht
                    || (stufe.ueberschritten == 0
                        && stufe.feldueberschreitungen == 0
                        && stufe.unentschieden == 0
                        && stufe.offene.is_empty()
                        && z.streifen.iter().all(|v| !v.ueber()))
            );
            assert!(
                alpha.is_ok()
                    && stufe
                        .mac
                        .first()
                        .and_then(|v| v.first())
                        .is_some_and(Option::is_some),
                "Stabilität oder Modenzuordnung fehlt · {:?}",
                alpha.as_ref().err()
            );
        }
        assert_eq!(reihe.stufen.len(), 2, "{}", reihe.ende);
        assert!(faktor.is_ok());
    }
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

#[cfg(test)]
fn netzauftrag() -> tragwerk::lauf::Netzauftrag {
    tragwerk::lauf::Netzauftrag {
        paare: 2,
        einheitlich: true,
        begruendung: "Synthetische Prüfung der Streifengründung im BIM-20-Haus".into(),
        grenzen: tragwerk::lauf::Grenzen {
            relativ_prozent: 1.,
            kraft_kn: 0.01,
            moment_knm: 0.01,
            weg_mm: 0.001,
            kraft_kn_m: 0.01,
            moment_knm_m: 0.01,
            quelle: "Synthetische Prüfziele STR-03".into(),
        },
        ..Default::default()
    }
}

/// Den Einfluss der Punktstützung vom Einfluss der zusätzlichen
/// Dreieckskanten trennen. Beide Paare haben dieselben Messstellen wie
/// die erste Untersuchung des unveränderten BIM-20-Hauses.
#[test]
fn bim20_traufanschluss_auf_identischen_dreiecken() -> R<()> {
    use crate::{app::Plan, referenzwohnhaus::GEBAEUDE};
    use tragwerk::lauf::{flaechen::projektion, Messpunkt};
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.show_reference(&GEBAEUDE, crate::referenzgebaeude::bauen(&GEBAEUDE)?);
    p.switch_floor(1);
    let (m, _) = p.tragbild()?;
    let mut a = super::modell::probe(&m, false);
    a.integriert = true;
    a.innenrotation = true;
    let mut traufen = vec![];
    for (id, d) in &mut a.flaechen {
        if d.arme.is_empty() {
            continue;
        }
        let xy = std::mem::take(&mut d.arme);
        println!("Traufe {id} bei {xy:?}");
        assert_eq!(xy.len(), 2);
        d.verbund.push([xy[0], xy[1]]);
        d.quelle
            .push_str(" Synthetischer Vergleich beider Traufen auf denselben Dreiecken.");
        traufen.push(id.clone());
    }
    assert_eq!(traufen.len(), 2);
    let teil = traufen
        .iter()
        .find(|id| a.flaechen[*id].verbund[0][0][1] > 7.)
        .unwrap();
    let ring = &m.teile[m.index(teil).unwrap()].fach.kontur;
    let mut q = netzauftrag();
    let system =
        |a: &Annahmen| super::annahmen::ableiten(&m, a, &p.book.tragangaben).map(|t| t.system);
    let mut punkte = a.clone();
    for id in &traufen {
        punkte.flaechen.get_mut(id).unwrap().nur_enden = true;
    }
    for n in [1, 2, 4] {
        let netz = |v: &Annahmen| {
            let mut s = system(v)?;
            s.teilung = n;
            s.netz(&m)
        };
        let u = netz(&punkte)?;
        let v = netz(&a)?;
        assert_eq!(u.punkte, v.punkte);
        assert_eq!(u.schalen, v.schalen);
        assert_eq!(u.staebe, v.staebe);
        assert_eq!(u.lager, v.lager);
        assert_eq!(u.lasten.len(), v.lasten.len());
        let lasten = |m: &[(usize, usize, f64, usize)]| {
            let mut l = std::collections::BTreeMap::new();
            for &(i, j, x, k) in m {
                *l.entry((i, j, k)).or_insert(0.) += x;
            }
            l
        };
        let l = lasten(&u.lasten);
        let r = lasten(&v.lasten);
        assert_eq!(l.len(), r.len());
        assert!(l.iter().all(|(k, f)| (f - r[k]).abs() < 1e-8));
        let zahl = u.arme.iter().filter(|z| traufen.contains(&z.id)).count();
        let gebunden = v.arme.iter().filter(|z| traufen.contains(&z.id)).count();
        assert_eq!(zahl, 4);
        assert!(gebunden > zahl);
        println!(
            "Teilung {n} · {} Knoten, {} Dreiecke · {zahl} bzw. {gebunden} Traufarme",
            u.punkte.len(),
            u.schalen.len()
        );
        if n == 1 {
            let i = u.schalen.iter().position(|f| f.2 == *teil).unwrap();
            let achsen = *u.basis(i, teil).unwrap();
            for (groesse, xy) in [
                ("Nx", [1.002962962963, 7.7375]),
                ("My", [1.423703703704, 8.385]),
                ("Qy", [1.634074074074, 8.06125]),
            ] {
                q.messpunkte.push(Messpunkt {
                    teil: teil.clone(),
                    fall: "G".into(),
                    groesse: groesse.into(),
                    ort_m: projektion(ring, xy).unwrap(),
                    achsen,
                });
            }
        }
    }
    for (punkt, mut v) in [(true, punkte), (false, a)] {
        v.kontrollnetz = true;
        v.knickfall = Some("G".into());
        v.folge = Some(Box::new(q.clone()));
        let start = std::time::Instant::now();
        p.tragwerkslauf_starten(v, None)?;
        p.tragwerkslauf_abwarten()?;
        let e = p
            .tragwerkslauf
            .gueltig(p.tragwerkslauf_revision())
            .ok_or("Ergebnis fehlt.")?;
        let g = e.faelle.iter().find(|x| x.name == "G").unwrap();
        let serie = e.konvergenz.as_ref().unwrap();
        let fz = g
            .verbindungen
            .iter()
            .filter(|x| traufen.contains(&x.0))
            .map(|x| x.4[2])
            .sum::<f64>();
        println!(
            "Punkt {punkt} · {:.3} s · G {:.8} kN · Traufkraft {fz:.6} · α {:?} · {}",
            start.elapsed().as_secs_f64(),
            g.last,
            g.stabilitaet
                .as_ref()
                .unwrap()
                .as_ref()
                .map(|s| (s.faktor, s.ort_m)),
            serie.ende
        );
        assert!((g.last + 7967.27566664).abs() < 1e-5);
        assert_eq!(serie.stufen.len(), 2);
        for (i, s) in serie.stufen.iter().enumerate() {
            let z = &s.abgleich;
            println!("Punkt {punkt} · {} Knoten · Feld {}/{} · {} offen · uz {:?} · α {:?} · MAC {:?} · Dacharbeit {:?}",s.knoten,s.feldueberschreitungen,s.feldpruefungen,s.unentschieden,z.gemeinsam_xyz[2],s.stabilitaet.as_ref().unwrap().as_ref().map(|x|(x.faktor,x.ort_m)),s.mac.first().and_then(|v|v.first()),z.arbeit["G"].each_ref().map(|x|x.anteile.get(teil)));
            assert!(
                s.durchgehend_feiner
                    && z.last_delta
                        .iter()
                        .chain(&z.lager_delta)
                        .all(|x| x.abs() < 1e-5)
            );
            assert!(z.arbeit["G"].iter().all(|x| x.rest().abs() < 1e-6));
            assert_eq!(z.arme, if punkt { 4 } else { 0 });
            for (j, m) in q.messpunkte.iter().enumerate() {
                let x = &s.messorte[j];
                assert_eq!(&Messpunkt::from(x), m);
                println!(
                    "{} {:.7?} · {:.8?} · Sprung {:.6?} · Grenze {:.7}",
                    x.groesse, x.ort_m, x.werte, x.sprung, x.grenze
                );
                if i == 1 && x.werte.is_some() {
                    assert_eq!(
                        serie.stufen[0].messorte[j].werte.unwrap()[1],
                        x.werte.unwrap()[0]
                    );
                }
                if x.werte.is_none_or(|[u, v]| (u - v).abs() > x.grenze) {
                    assert!(!serie.erreicht);
                }
            }
        }
    }
    Ok(())
}
