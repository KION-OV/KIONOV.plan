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
        "Netz lokal weiter verfeinern und Konvergenz prüfen",
        &mut a.folge,
    );
    let Some(q) = &mut a.folge else { return };
    ui.small("Zulässige Änderung je Vergleich = absoluter Wert + relativer Anteil am größeren Betrag. Zwei vollständig geprüfte Netzpaare in Folge erforderlich.");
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

pub(crate) fn bericht(e: &Ergebnis) -> String {
    use std::fmt::Write;
    let mut text = format!("Tragwerk · {}\n{}\n", e.stand, HINWEIS);
    for hinweis in e.nicht_enthalten.iter().chain(&e.ungeklaert) {
        let _ = writeln!(text, "{hinweis}");
    }
    for fall in &e.faelle {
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
        for (j, v) in k.stufen.iter().enumerate() {
            let _ = writeln!(text,"\nNetzpaar {} · {} · {} Knoten · {} Elemente\n{}\nÜberschreitungen {}/{} · im Feld {}/{} · unentschieden {} · in Folge erfüllt {}",j+1,v.stand,v.knoten,v.elemente,v.grund,v.ueberschritten,v.pruefungen,v.feldueberschreitungen,v.feldpruefungen,v.unentschieden,v.in_folge);
            for t in &v.offene {
                let _ = writeln!(text, "{t}");
            }
            for p in &v.spitzen {
                let _ = writeln!(text,"{} · {} · {} bei {:.4?} m · {:.6e} → {:.6e} {} · Grenze der Änderung {:.6e} {} {}",p.teil,p.fall,p.groesse,p.ort_m,p.vorher,p.nachher,p.einheit,p.grenze,p.einheit,p.hinweis.unwrap_or(""));
            }
        }
    }
    text
}

pub(super) fn zeigen(ui: &mut Ui, f: &Fenster, revision: [u64; 2], hoehe: f32) {
    let Some(e) = f.gueltig(revision) else {
        ui.label("Mit den aktuellen Annahmen neu rechnen.");
        return;
    };
    if e.annahmen.knickfall.is_none() && e.konvergenz.is_none() {
        ui.label("Im Ergebnis den Bezugsfall wählen oder in den Annahmen die Netzfolge einschalten. Danach neu rechnen.");
        return;
    }
    let text = bericht(e);
    if ui.button("Bericht und Eingaben kopieren").clicked() {
        if let Ok(eingaben) = serde_json::to_string_pretty(&e.annahmen) {
            ui.ctx().copy_text(format!("{text}\n{eingaben}"));
        }
    }
    ScrollArea::vertical()
        .id_salt("tl.bericht")
        .max_height(hoehe)
        .show(ui, |ui| {
            ui.label(text);
        });
}
