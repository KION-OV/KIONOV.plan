//! Eingaben und prüfbarer Auszug des aktuellen Tragwerkslaufs.
use super::*;

fn option<T: Default>(ui: &mut Ui, titel: &str, wert: &mut Option<Box<T>>) {
    let mut aktiv = wert.is_some();
    if ui.checkbox(&mut aktiv, titel).changed() {
        *wert = aktiv.then(Box::default);
    }
}
fn wert(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.label(name);
    ui.add(DragValue::new(v).speed(schritt).max_decimals(8));
    ui.end_row();
}
fn quelle(ui: &mut Ui, name: &str, text: &mut String) {
    ui.label(name);
    ui.text_edit_singleline(text);
    ui.end_row();
}
pub(super) fn netz(ui: &mut Ui, a: &mut Annahmen) {
    if !a.kontrollnetz {
        a.folge = None;
        return;
    }
    option(
        ui,
        "Netz weiter verfeinern und Konvergenz prüfen",
        &mut a.folge,
    );
    let Some(q) = &mut a.folge else { return };
    ui.small("Zulässige Änderung je Vergleich = absoluter Wert + relativer Anteil am größeren Betrag. Zwei vollständig geprüfte Netzpaare in Folge erforderlich.");
    if a.staebe.values().any(|d| d.sohle.is_some()) {
        ui.small("Streifen · Setzung und Pressung an denselben Sohlpunkten. Für kPa gilt nur der relative Anteil. Anschlusskräfte werden auf die festen Abschnitte des ersten Netzes bezogen.");
    }
    ui.checkbox(
        &mut q.einheitlich,
        "Alle Netzstufen im ganzen Gebäude verfeinern",
    );
    Grid::new("tl.folge").num_columns(2).show(ui, |ui| {
        let g = &mut q.grenzen;
        wert(ui, "Relativ in %", &mut g.relativ_prozent, 0.1);
        wert(ui, "Kraft in kN", &mut g.kraft_kn, 0.001);
        wert(ui, "Moment in kNm", &mut g.moment_knm, 0.001);
        wert(ui, "Weg in mm", &mut g.weg_mm, 0.0001);
        wert(ui, "Kraft in kN/m", &mut g.kraft_kn_m, 0.001);
        wert(ui, "Moment in kNm/m", &mut g.moment_knm_m, 0.001);
        quelle(ui, "Quelle der Grenzen", &mut g.quelle);
        quelle(ui, "Grund der Verfeinerung", &mut q.begruendung);
        wert(ui, "Zielanteil in %", &mut q.anteil_prozent, 0.1);
        for (titel, z, max, min) in [
            ("Netzpaare höchstens", &mut q.paare, 6, 2),
            ("Bereiche höchstens", &mut q.bereiche, 64, 1),
            (
                "Elementgrenze",
                &mut q.elementgrenze,
                tragwerk::lauf::Netzauftrag::default().elementgrenze,
                1,
            ),
        ] {
            ui.label(titel);
            ui.add(DragValue::new(z).range(min..=max));
            ui.end_row();
        }
    });
    if !q.messpunkte.is_empty() {
        ui.label("Zusätzliche Messorte aus einer früheren Rechnung");
        ui.small("Bauteil, Koordinaten, lokale Achsen und Lastfall bleiben fest. Fehlt ein eindeutiger Wert, bleibt die Netzprüfung offen.");
        q.messpunkte.retain(|p| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} · {} · {} bei {:.5?} m",
                    p.teil, p.fall, p.groesse, p.ort_m
                ));
                !ui.small_button("Entfernen").clicked()
            })
            .inner
        });
    }
    if let Err(t) = q.pruefen(a.teilung) {
        ui.colored_label(WARNUNG, t);
    }
}
pub(super) fn imperfektion(ui: &mut Ui, a: &mut Annahmen) {
    option(ui, "Zwei Imperfektionen vergleichen", &mut a.imperfektion);
    let Some(i) = &mut a.imperfektion else { return };
    ui.small("Vorzeichen in Richtung der ersten positiven Eigenform. λ = 1 entspricht dem gewählten Lastbild. Für einen idealen Vergleich eine Variante auf null setzen.");
    Grid::new("tl.imperfektion").num_columns(2).show(ui, |ui| {
        wert(ui, "A · Anfang in mm", &mut i.start_mm[0], 0.01);
        wert(ui, "B · Anfang in mm", &mut i.start_mm[1], 0.01);
        wert(ui, "Lastfaktor λ", &mut i.lastfaktor, 0.01);
        quelle(ui, "Quelle des Ansatzes", &mut i.quelle);
    });
    if let Err(t) = i.pruefen() {
        ui.colored_label(WARNUNG, t);
    }
}

fn feldpunkt(x: &tragwerk::lauf::Feldpunkt) -> String {
    let ort = [
        "Einleitung",
        "Rand oder Naht",
        "Innenfeld",
        "Vorgegebener Messort",
    ]
    .get(x.zone)
    .copied()
    .unwrap_or("Lage offen");
    let paar = match x.werte {
        None => "Ort, Achsen, Fall oder Feldwert nicht eindeutig verfügbar · offen".to_owned(),
        Some([a, b]) => format!(
            "{a:.5} → {b:.5} {} · Grenze {:.5}{}{}",
            x.einheit,
            x.grenze,
            if a * b < 0. {
                " · Vorzeichenwechsel"
            } else {
                ""
            },
            if (b - a).abs() > x.grenze {
                " · über Ziel"
            } else {
                " · im Ziel"
            }
        ),
    };
    let [a, b] = x
        .sprung
        .map(|v| v.map_or_else(|| "offen".into(), |h| format!("{h:.5}")));
    format!(
        "{ort} · {} bei {:.5?} m · {paar} · Kantensprung {a} → {b} {}",
        x.groesse, x.ort_m, x.einheit
    )
}

pub(crate) fn bericht(e: &Ergebnis) -> String {
    use std::fmt::Write;
    let mut text = format!("Tragwerk · {}\n{}\n", e.stand, HINWEIS);
    if let Some(h) = e.annahmen.zielweite {
        let _ = writeln!(
            text,
            "Zielweite {h:.4} m · {}",
            if e.annahmen.achsraster {
                "Gleichgerichtete Innenreihen an der ersten Konturkante"
            } else {
                "Versetzte Innenreihen"
            }
        );
    }
    if !e.konvergenz.as_ref().is_some_and(|k| k.erreicht) {
        let _=writeln!(text,"Werte am Ausgangsnetz. Lokale Wege und Schnittgrößen sind nicht als netzunabhängig belegt. Stabilität separat prüfen.");
    }
    for hinweis in e.nicht_enthalten.iter().chain(&e.ungeklaert) {
        let _ = writeln!(text, "{hinweis}");
    }
    let _ = writeln!(
        text,
        "{} · {} · {} · {}\nQuelle {} · Stand {:?}",
        e.protokoll.methode.name,
        e.protokoll.regel.regelwerk,
        e.protokoll.regel.stand,
        e.protokoll.eingabe_hash,
        e.annahmen.quelle,
        e.protokoll.fachmodell
    );
    for (id, d) in &e.annahmen.flaechen {
        for [a, b] in &d.verbund {
            let _ = writeln!(
                text,
                "{id} · Verbund mit {} von {a:.5?} bis {b:.5?} m im Grundriss · {}",
                d.ziel,
                if d.nur_enden {
                    "Zwei Einzelanschlüsse"
                } else {
                    "Durchgehend starr"
                }
            );
        }
    }
    for (id, b) in &e.bilanz {
        let _=writeln!(text,"{id} · {} · {:?} · {} · {:.3} m² · {:.3} m · Ziel {} · Anschlüsse {:.4?} m · Kräfte und Momente um den Ursprung {:.4?} kN, kNm",b.titel,b.funktion,b.quelle,b.flaeche,b.dicke,b.ziel,b.knoten,b.lasten);
    }
    if e.annahmen.staebe.values().any(|v| v.sohle.is_some()) {
        let _ = writeln!(
            text,
            "Sohlbettung · {}",
            if e.annahmen.integriert {
                "Linear integrierte Setzungen über die Streifenlänge. Die örtliche Pressung folgt aus der Setzung."
            } else {
                "Knotenfedern aus halben Nachbarfeldern."
            }
        );
    }
    for (id, v) in &e.annahmen.staebe {
        if let Some(b) = &v.sohle {
            let _=writeln!(text,"{id} · Streifen als Rechteckstab, Verbund {:.4?} der Achslänge, Bettung {:.3} MN/m³. Volle Breite, Zug und Druck. Querbiegung, Abheben und Bodenwiderstand offen. {}",b.kontakt,b.ks,v.quelle);
        }
    }
    for fall in &e.faelle {
        let _ = writeln!(
            text,
            "{} · Last {:.6} kN · Auflager {:.6} kN",
            fall.name, fall.last, fall.reaktion
        );
        for (id, b) in &fall.boden {
            let _=writeln!(text,"{id} · {:.3} m² · vertikal {:.6} kN · min/max {:.4?} kPa bei {:.4?} m · Zug {:.4} kN · Knotenrest {:.2e} kN",b.flaeche_m2,b.kraft_kn,b.druck_kpa,b.orte_m,b.zug_kn,b.rest_kn);
            if b.zug_kn > 0. {
                let _ = writeln!(
                    text,
                    "Lineare Bettung unter Zug. Kontakt und Rückhaltung gesondert klären."
                );
            }
        }
        if let Some(v) = &fall.vergleich {
            for w in &v.werte {
                if w.teil_grob != w.teil_fein || w.ort_grob != w.ort_fein {
                    let _=writeln!(text,"{} · Maximum verlagert von {} {:.4?} nach {} {:.4?} m. Größte Änderung am selben Ort {} {}",w.name,w.teil_grob,w.ort_grob,w.teil_fein,w.ort_fein,w.differenz_am_selben_ort.map_or("offen".into(),|x|format!("{x:.6}")),w.einheit);
                }
            }
        }
        for (teil, abgleich) in &fall.schub {
            match abgleich {
                Err(t) => {
                    let _ = writeln!(text, "{} · {teil} · Schubkontrolle offen · {t}", fall.name);
                }
                Ok(v) => {
                    let ziel = match v.ueber_ziel {
                        Some(true) => "über Ziel",
                        Some(false) => "im Ziel",
                        None => "ohne Rechenziel",
                    };
                    let _=writeln!(text,"{} · {teil} · Schubkontrolle Q / Q* · {ziel} · größte Differenz bei {:.4?} m · {:.4?} / {:.4?} kN/m · RMS der Differenz {:.5} kN/m · Rest {:.2e} kN",fall.name,v.ort_m,v.roh,v.ausgeglichen,v.rms_delta_kn_m,v.rest_kn);
                }
            }
        }
        let Some(s) = &fall.stabilitaet else { continue };
        let _ = writeln!(text, "Bezugsfall {} · ideales System", fall.name);
        let s = match s {
            Ok(s) => s,
            Err(t) => {
                let _ = writeln!(text, "{t}");
                continue;
            }
        };
        let _ = writeln!(
            text,
            "αcr {:.7} · Rest {:.2e}\n{}\n{}\nOrt {:.5?} m · Richtung {:.6?}",
            s.faktor, s.rest, s.verfahren, s.grenzen, s.ort_m, s.richtung
        );
        for (i, m) in s.formen.iter().enumerate() {
            let _ = writeln!(
                text,
                "Form {} · α {:.6} · {} · {:.4?} m · Arbeitsanteile Stäbe, Schalen, Arme {:.4?}",
                i + 1,
                m.faktor,
                m.teile.join(", "),
                m.ort_m,
                m.arbeit
            );
        }
        for t in &s.hinweise {
            let _ = writeln!(text, "{t}");
        }
        if let (Some(i), Some(v)) = (&e.annahmen.imperfektion, &fall.imperfektion) {
            let _ = writeln!(text,"Imperfektionen · {} · λ {}\nElastischer Anteil der ersten Eigenform bei proportionaler Last. Keine nichtlineare Traglastrechnung.",i.quelle,i.lastfaktor);
            match v {
                Err(t) => {
                    let _ = writeln!(text, "{t}");
                }
                Ok(w) => {
                    let _ = writeln!(
                        text,
                        "λ/αcr {:.6} · Vergrößerung {:.6}",
                        w.anteil, w.vergroesserung
                    );
                    for (j, name) in ["A", "B"].iter().enumerate() {
                        let _ = writeln!(text,"{name} · Anfang {} mm · zusätzlich {:+.6} mm · gesamt {:+.6} mm · XYZ {:.6?} mm",i.start_mm[j],w.zusatz_mm[j],w.gesamt_mm[j],w.versatz_mm[j]);
                    }
                }
            }
        }
    }
    if let (Some(q), Some(k)) = (&e.annahmen.folge, &e.konvergenz) {
        let _ = writeln!(
            text,
            "Netzfolge · {} · {}\nLastfälle {}\n{} · {}",
            q.begruendung,
            q.grenzen.quelle,
            k.faelle.join(", "),
            if k.erreicht {
                "Rechenziele erreicht"
            } else {
                "Konvergenz offen"
            },
            k.ende
        );
        let mut alt = e
            .faelle
            .iter()
            .find_map(|f| f.stabilitaet.as_ref()?.as_ref().ok().map(|s| s.faktor));
        for (j, v) in k.stufen.iter().enumerate() {
            if let Some(r) = &v.stabilitaet {
                match r {
                    Ok(s) => {
                        let delta = alt.map_or("Vorwert offen".into(), |x| {
                            format!("Δ {:+.4} %", 100. * (s.faktor / x - 1.))
                        });
                        let _=writeln!(text,"{} Knoten · αcr {:.7} · {delta} · Rest {:.2e} · Maximum {:.4?} m · Modenzuordnung offen",v.knoten,s.faktor,s.rest,s.ort_m);
                        let _=writeln!(text,"MAC der globalen Translationen an {} gemeinsamen Knoten · Zeilen vorher, Spalten nachher · {:.4?}",v.gemeinsam,v.mac);
                        for (i, m) in s.formen.iter().enumerate() {
                            let _=writeln!(text,"Form {} · α {:.6} · {} · {:.4?} m · Arbeitsanteile Stäbe, Schalen, Arme {:.4?}",i+1,m.faktor,m.teile.join(", "),m.ort_m,m.arbeit);
                        }
                        alt = Some(s.faktor);
                    }
                    Err(t) => {
                        alt = None;
                        let _ = writeln!(text, "αcr offen · {t}");
                    }
                }
            }
            let _ = writeln!(text,"\nNetzpaar {} · {} · {} Knoten · {} Elemente\n{}\nÜberschreitungen {}/{} · im Feld {}/{} · unentschieden {} · in Folge erfüllt {}",j+1,v.stand,v.knoten,v.elemente,v.grund,v.ueberschritten,v.pruefungen,v.feldueberschreitungen,v.feldpruefungen,v.unentschieden,v.in_folge);
            let _ = writeln!(
                text,
                "Durchgehend verfeinert · {}. Auffällige Felder {}.",
                if v.durchgehend_feiner { "ja" } else { "nein" },
                v.felder.len()
            );
            let _=writeln!(text,"Gleicher Messort auf demselben Bauteil. Schalenkräfte und Momente in übereinstimmenden lokalen Achsen, Wege in globalen Achsen. Dreiecke mit punktueller Einleitung oder starrem Verbinder zuerst erfasst, dann Rand und Naht.");
            let _ = writeln!(
                text,
                "Kanten von {:.4} bis {:.4} m · kleinster Winkel {:.2}° · größte Formzahl {:.2}",
                v.kanten_m[0], v.kanten_m[1], v.kleinster_winkel_grad, v.formzahl_max
            );
            let a = &v.abgleich;
            if !a.streifen.is_empty() {
                let _=writeln!(text,"Streifen · {} von {} über Ziel. Sohlpressung nur relativ, Setzung positiv nach unten. Globale Verbundkräfte bis zu den benachbarten Stationen des Ausgangsnetzes. Verbund mit linearer Gewichtung, Stabverbund mit kubischer Biegelinie und zugehöriger Drehung. Endkräfte des diskreten Stabs lokal am positiven Ufer. Der zusätzliche Freischnitt zieht den äquivalenten Knotenanteil der linear verteilten Sohlpressung ab.",a.streifen.iter().filter(|x|x.ueber()).count(),a.streifen.len());
                let mut spitzen = std::collections::BTreeMap::new();
                for x in &a.streifen {
                    let d = (x.werte[1] - x.werte[0]).abs() - x.grenze;
                    let typ: &str = if x.groesse.starts_with("Stabverbund") {
                        if x.einheit == "kN" {
                            "Stabkraft"
                        } else {
                            "Stabmoment"
                        }
                    } else if x.bereich.is_some() {
                        if x.einheit == "kN" {
                            "Kraft"
                        } else {
                            "Moment"
                        }
                    } else if x.groesse.starts_with("Ende") {
                        if x.einheit == "kN" {
                            "Endkraft"
                        } else {
                            "Endmoment"
                        }
                    } else {
                        &x.groesse
                    };
                    let alt = spitzen.entry((&x.teil, typ)).or_insert((d, x));
                    if d > alt.0 {
                        *alt = (d, x);
                    }
                }
                for (_, (_, x)) in spitzen {
                    let _ = writeln!(
                        text,
                        "{} · {} · {} bei {:.5?} m · {:.6} → {:.6} {} · Grenze {:.6} · {}",
                        x.teil,
                        x.fall,
                        x.groesse,
                        x.ort_m,
                        x.werte[0],
                        x.werte[1],
                        x.einheit,
                        x.grenze,
                        if x.ueber() { "über Ziel" } else { "im Ziel" }
                    );
                }
            }
            let _ = writeln!(
                text,
                "Zusätzliche Koppelstellen im durchgehenden Verbund · {:?}",
                a.linienarme
            );
            for (id, ziel, orte, laengen) in &a.verbund_m {
                let _ = writeln!(
                    text,
                    "{id} → {ziel} · Verbund bei {orte:.4?} m · Netzlängen {laengen:.5?} m"
                );
            }
            if a.arbeit.len() != e.faelle.len() {
                let _ = writeln!(text, "Arbeitsbilanz nicht für alle Fälle verfügbar.");
            }
            for (fall, [x, y]) in &a.arbeit {
                let _=writeln!(text,"{fall} · Verformungsenergie {:.6} → {:.6} kNm · Rest der Arbeit {:.2e} kNm · starre Arme {:.2e} kNm, {:.2e} m, {:.2e} rad",0.5*x.aussen,0.5*y.aussen,y.rest(),y.arme,y.kinematik_m,y.drehung_rad);
            }
            for id in e.bilanz.keys() {
                for (fall, [x, y]) in &a.arbeit {
                    if let (Some(u), Some(v)) = (x.anteile.get(id), y.anteile.get(id)) {
                        let _=writeln!(text,"{fall} · {id} · Energie in Membran, Biegung und Querschub in kNm · {:.6?} → {:.6?}",u.map(|q|q/2.),v.map(|q|q/2.));
                    }
                }
            }
            let _=writeln!(text,"Wege X, Y, Z je [geprüft, über Ziel] · identische Knoten {:?} · neue Schalenknoten gegenüber interpoliertem Vorwert {:?}.",a.gemeinsam_xyz,a.neu_xyz);
            let _=writeln!(text,"Lagerknoten {:?} · vertikale Federsteifigkeit {:.4?} kN/m · Nahtknoten {:?} · {} unveränderte Arme. Max. Änderung Fx, Fy, Fz, Mx, My, Mz in kN bzw. kNm · Lasten {:?} · Reaktionen {:?} · Rest {:?}",a.lager,a.bettung_kn_m,a.nahtpunkte,a.arme,a.last_delta,a.lager_delta,a.rest);
            let laenge = a
                .naehte_m
                .iter()
                .fold([0.; 2], |[x, y], (_, _, l)| [x + l[0], y + l[1]]);
            let _ = writeln!(
                text,
                "{} Paarungen mit gemeinsamer Kante · summierte Nahtlänge je Bauteilpaar {:.5?} m",
                a.naehte_m.len(),
                laenge
            );
            for (i, j, l) in &a.naehte_m {
                if (l[1] - l[0]).abs() > 1e-8 {
                    let _ = writeln!(text, "{i} · {j} · Kopplung prüfen · {:.9?} m", l);
                }
            }
            for (nr, (art, zone)) in [
                "Einleitung oder Punktlager",
                "Naht oder Rand",
                "Übriges Feld",
            ]
            .iter()
            .zip(&v.zonen)
            .enumerate()
            {
                let anzahl = zone.values().map(|n| n[0]).sum::<usize>();
                let ueber = zone.values().map(|n| n[1]).sum::<usize>();
                let offen = zone.values().map(|n| n[2]).sum::<usize>();
                let _ = writeln!(
                    text,
                    "{art} · {ueber} von {anzahl} über Ziel, {offen} unentschieden"
                );
                for (gruppe, namen) in [
                    ("Membran", &["Nx", "Ny", "Nxy"][..]),
                    ("Biegung", &["Mx", "My", "Mxy"][..]),
                    ("Querkraft", &["Qx", "Qy"][..]),
                    ("Querkraftausgleich", &["Q*x", "Q*y"][..]),
                ] {
                    let mut sum = [0_usize; 4];
                    for &key in namen {
                        if let Some(q) = zone.get(key) {
                            for l in 0..3 {
                                sum[l] += q[l];
                            }
                            sum[3] += v.wechsel[nr].get(key).copied().unwrap_or(0);
                        }
                    }
                    if sum[0] > 0 && !v.wechsel[nr].is_empty() {
                        let _=writeln!(text,"{gruppe} · {} von {} über Ziel, davon {} mit Gegenzeichen am maßgebenden Prüfpunkt, {} unentschieden.",sum[1],sum[0],sum[3],sum[2]);
                    }
                }
            }
            if !v.messorte.is_empty() {
                let _=writeln!(text,"Feste Messorte · Zusätzlich zu übernommenen Orten die größte absolute Änderung je Kraftgruppe und Lage an den Zellenschwerpunkten des ersten Paars. Die Lage bleibt auf dieses Paar bezogen. Kantensprung ist die größte Differenz an einer Kantenmitte zum Nachbarelement desselben Teils in gleichen Achsen. Er dient der Diagnose.");
                for x in &v.messorte {
                    let _ = writeln!(text, "{} · {} · {}", x.teil, x.fall, feldpunkt(x));
                }
            }
            if !v.alle_felder {
                let _ = writeln!(text, "Nur der maßgebende Fall ist einzeln gespeichert.");
            }
            for t in &v.offene {
                let _ = writeln!(text, "{t}");
            }
            for p in &v.spitzen {
                let _ = writeln!(
                    text,
                    "Feldvergleich am selben Ort · {}",
                    p.merkmale.join(", ")
                );
                let _ = writeln!(text,"{} · {} · {} bei {:.4?} m · {:.6e} → {:.6e} {} · Grenze der Änderung {:.6e} {} {}",p.teil,p.fall,p.groesse,p.ort_m,p.vorher,p.nachher,p.einheit,p.grenze,p.einheit,p.hinweis.as_deref().unwrap_or(""));
            }
        }
    }
    text
}

pub(super) fn zeigen(
    ui: &mut Ui,
    f: &mut Fenster,
    revision: super::Stand,
    titel: &std::collections::HashMap<String, String>,
    hoehe: f32,
) -> Option<String> {
    let Some(e) = f.gueltig(revision).cloned() else {
        ui.label("Mit den aktuellen Annahmen neu rechnen.");
        return None;
    };
    if e.annahmen.knickfall.is_none()
        && e.konvergenz.is_none()
        && e.bilanz.is_empty()
        && e.faelle.iter().all(|v| v.schub.is_empty())
    {
        ui.label("Im Ergebnis den Bezugsfall wählen oder in den Annahmen die Netzfolge einschalten. Danach neu rechnen.");
        return None;
    }
    let text = bericht(&e);
    if let (Some(stufe), Some(q)) = (
        e.konvergenz.as_ref().and_then(|k| k.stufen.first()),
        f.annahmen.folge.as_mut(),
    ) {
        let neu = stufe
            .messorte
            .iter()
            .filter(|x| x.zone != 3 && x.fall == e.faelle[f.fall].name)
            .map(tragwerk::lauf::Messpunkt::from)
            .filter(|p| !q.messpunkte.contains(p))
            .collect::<Vec<_>>();
        if !neu.is_empty() && ui.add_enabled(q.messpunkte.len()+neu.len()<=24,Button::new(format!("{} Messorte in die Annahmen übernehmen",neu.len()))).on_hover_text("Für eine weitere Modellvariante am selben Ort rechnen. Der Auftrag ändert sich. Einzelne Orte unter Annahmen entfernen. Höchstens 24 Orte.").clicked(){
            q.messpunkte.extend(neu);
            f.reiter=Reiter::Annahmen;
            return None;
        }
    }
    let mut auswahl = None;
    if ui.button("Bericht und Eingaben kopieren").clicked() {
        if let Ok(eingaben) = serde_json::to_string_pretty(&e.annahmen) {
            ui.ctx().copy_text(format!("{text}\n{eingaben}"));
        }
    }
    ScrollArea::vertical()
        .id_salt("tl.bericht")
        .max_height(hoehe)
        .show(ui, |ui| {
            if let Some(k)=&e.konvergenz{
                for (i,v) in k.stufen.iter().enumerate(){
                    ui.collapsing(format!("Netzpaar {} · örtliche Abweichungen für {}",i+1,e.faelle[f.fall].name),|ui|{
                        for x in v.messorte.iter().filter(|x|x.fall==e.faelle[f.fall].name) {
                            if ui.selectable_label(f.auswahl==x.teil,format!("{} · {}",titel.get(&x.teil).unwrap_or(&x.teil),feldpunkt(x))).on_hover_text(format!("{} · Lokale Achsen {:.5?} · Zum Bauteil wechseln",x.teil,x.achsen)).clicked(){auswahl=Some(x.teil.clone());}
                        }
                        for id in e.faelle[f.fall].boden.keys().filter(|id|e.annahmen.staebe.contains_key(*id)){
                            let werte=v.abgleich.streifen.iter().filter(|x|&x.teil==id && x.fall==e.faelle[f.fall].name).collect::<Vec<_>>();
                            ui.push_id((i,id),|ui|{
                                let name=titel.get(id).unwrap_or(id);
                                if werte.is_empty(){
                                    ui.colored_label(WARNUNG,format!("{name} · Streifenprüfung fehlt."));
                                    return;
                                }
                                ui.collapsing(format!("{name} · {} von {} über Ziel",werte.iter().filter(|x|x.ueber()).count(),werte.len()),|ui|{
                                    ui.small("Sohle mit Setzung positiv nach unten und Pressung nur relativ. Verbund gewichtet Kräfte und Momente linear im festen Bereich. Stabverbund berücksichtigt zusätzlich die Arbeit der Momente an der Neigung der kubischen Biegelinie. Ende zeigt die diskrete Schnittkraft, Freischnitt berücksichtigt die Verteilung der Sohlpressung.");
                                    if ui.link(format!("{id} im Modell zeigen")).clicked(){auswahl=Some(id.clone());}
                                    for x in werte {
                                        let bereich=x.bereich.map(|r|format!(" · Bereich {:.4?} m",r)).unwrap_or_default();
                                        if ui.selectable_label(f.auswahl==x.teil,format!("{} · {} bei {:.4?} m · {:.6} → {:.6} {} · Grenze {:.6}",if x.ueber(){"über Ziel"}else{"im Ziel"},x.groesse,x.ort_m,x.werte[0],x.werte[1],x.einheit,x.grenze)).on_hover_text(format!("{id}{bereich} · Änderung {:.6} {} · Zum Bauteil wechseln",(x.werte[1]-x.werte[0]).abs(),x.einheit)).clicked(){auswahl=Some(x.teil.clone());}
                                    }
                                });
                            });
                        }
                        for x in v.felder.iter().filter(|x|x.fall==e.faelle[f.fall].name){
                            if ui.selectable_label(f.auswahl==x.teil,format!("{} · {} · {} Überschreitungen, {} unentschieden · {:.4?} m · {:.5} → {:.5} {} · Grenze {:.5}",x.teil,x.groesse,x.ueberschritten,x.unentschieden,x.ort_m,x.vorher,x.nachher,x.einheit,x.grenze)).on_hover_text(format!("Über die gesamte Bauteilfläche · RMS vorher {:.6}, nachher {:.6}, örtliche Differenz als RMS {:.6} {}. Zum Bauteil wechseln.",x.rms[0],x.rms[1],x.rms[2],x.einheit)).clicked(){
                                auswahl=Some(x.teil.clone());
                            }
                        }
                    });
                }
            }
            ui.label(text);
        });
    auswahl
}
