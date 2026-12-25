//! Reiter „Höhen“: Längsschnitt vom Gegenstand bis zum Kanal, Sohlhöhen je
//! Strecke und die Eingaben dazu.
use super::fenster::{Fenster, Tat};
use super::*;
use crate::app::{bold, sem, txt, EDGE, INK, RED, SOFT, SUB, TEAL, WARNUNG, WHITE};
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::inhalt::{gekuerzt, kopf, kurz, rechts, wert, ZEILEN};
use crate::trinkwasser::zahl;
use eframe::egui::*;

/// Gegenstand, dessen Weg der Schnitt zeigt: der gewählte, sonst der tiefste.
/// Er ist bei Gefälle und Rückstau meist maßgebend.
pub(super) fn gegenstand(f: &Fenster, a: &Auswertung) -> Option<u32> {
    let da = |id: &u32| a.netz.entnahmen().any(|(p, _)| p == *id);
    f.gegenstand.filter(da).or_else(|| {
        a.netz
            .entnahmen()
            .min_by(|x, y| x.1.hoehe.total_cmp(&y.1.hoehe))
            .map(|(id, _)| id)
    })
}

pub(super) fn hoehen(
    ui: &mut Ui,
    f: &mut Fenster,
    a: &Auswertung,
    s: &Strang,
    taten: &mut Vec<Tat>,
) {
    if let Some(id) = gegenstand(f, a).filter(|_| !a.ordnung.gesperrt()) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Längsschnitt", 13.));
            let name = |id: u32| format!("{id} · {}", kurz(&a.netz.punkte[&id].name, 28));
            ComboBox::from_id_salt("abwasser.schnitt")
                .selected_text(name(id))
                .width(230.)
                .show_ui(ui, |ui| {
                    for (p, _) in a.netz.entnahmen() {
                        if ui.selectable_label(p == id, name(p)).clicked() && p != id {
                            taten.push(Tat::Gegenstand(p));
                        }
                    }
                });
        });
        schnitt(ui, a, s, id);
    }
    tabelle(ui, f, a, s, taten);
    ui.separator();
    ui.label(txt(
        "Alle Höhen in Metern im Höhensystem des Leitungsnetzes. An einer Strecke eingetragene Werte gehen vor.",
    ));
    let m = &mut f.maske;
    let nr = a.netz.strang;
    m.laden(&format!("hoehen/{nr}"), &HOEHEN, Some(&s.hoehen));
    m.zeigen(ui, &HOEHEN, &[], &[]);
}

fn tabelle(ui: &mut Ui, f: &Fenster, a: &Auswertung, s: &Strang, taten: &mut Vec<Tat>) {
    ui.add_space(6.);
    ui.label(bold("Sohlhöhen liegender Leitungen", 13.));
    let liegend: Vec<u32> = a
        .leitungen
        .iter()
        .filter(|(_, l)| l.fuehrt && !l.lotrecht)
        .map(|(id, _)| *id)
        .collect();
    Grid::new("abwasser.hoehen")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Strecke", "Verlegung"],
                &[
                    ("Sohle oben m", 88.),
                    ("Sohle unten m", 92.),
                    ("Gefälle %", 64.),
                    ("Deckung m", 74.),
                    ("In Decke mm", 82.),
                ],
            );
            for id in liegend.iter().take(ZEILEN) {
                let l = &a.leitungen[id];
                let name = format!("{id} · {} > {}", l.von, l.nach);
                if ui.selectable_label(f.strecke == Some(*id), name).clicked() {
                    taten.push(Tat::Strecke(*id));
                }
                let lage = s.lage(*id);
                ui.label(
                    LAGE.iter()
                        .find(|x| Some(x.0) == lage)
                        .map_or("nicht gewählt", |x| x.1),
                );
                wert(ui, 88., a.wert(&format!("sohle_{id}.sohle_oben")), 3);
                wert(ui, 92., a.wert(&format!("sohle_{id}.sohle_unten")), 3);
                wert(ui, 64., a.wert(&format!("gefaelle_{id}.gefaelle")), 2);
                if lage == Some("erde") {
                    wert(ui, 74., a.wert(&format!("deckung_{id}.ueberdeckung")), 2);
                    rechts(ui, 82., "", INK, false);
                } else {
                    rechts(ui, 74., "", INK, false);
                    wert(ui, 82., a.wert(&format!("decke_{id}.tiefe")), 0);
                }
                ui.end_row();
            }
        });
    gekuerzt(ui, liegend.len());
}

/// Abwicklung des Fließwegs. Der Kanal liegt links, die Höhe ist überhöht.
fn schnitt(ui: &mut Ui, a: &Auswertung, s: &Strang, gegenstand: u32) {
    let mut weg = a.fliessweg(gegenstand);
    weg.reverse();
    if weg.is_empty() {
        return;
    }
    // Punkte vom Kanal aus: Entfernung und Achshöhe.
    let hoehe = |p: u32| a.netz.punkte[&p].hoehe;
    let start = a.leitungen[&weg[0]].nach;
    let mut punkte = vec![(start, 0., hoehe(start))];
    let mut x = 0.;
    for id in &weg {
        let l = &a.leitungen[id];
        x += l.waagrecht;
        punkte.push((l.von, x, hoehe(l.von)));
    }
    let ebenen = [
        ("Rückstauebene", s.hoehen.wert("rueckstau"), RED),
        ("Gelände", s.hoehen.wert("gelaende"), SUB),
        ("Kanalsohle", s.hoehen.wert("kanal"), INK),
    ];
    let alle = punkte
        .iter()
        .map(|p| p.2)
        .chain(ebenen.iter().filter_map(|e| e.1));
    let (tief, hoch) = alle.fold((f64::INFINITY, f64::NEG_INFINITY), |(t, h), z| {
        (t.min(z), h.max(z))
    });
    let rand = ((hoch - tief) * 0.08).max(0.15);
    let (tief, hoch) = (tief - rand, hoch + rand);

    let breite = ui.available_width().clamp(280., 660.);
    let (flaeche, antwort) = ui.allocate_exact_size(vec2(breite, 210.), Sense::hover());
    antwort.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Other,
            true,
            format!("Längsschnitt vom Kanal bis Gegenstand {gegenstand}"),
        )
    });
    let p = ui.painter_at(flaeche);
    p.rect_filled(flaeche, 4, WHITE);
    let bild = flaeche.shrink2(vec2(14., 10.));
    let laenge = x.max(0.1);
    let ort = |x: f64, z: f64| {
        pos2(
            bild.left() + (x / laenge) as f32 * bild.width(),
            bild.bottom() - ((z - tief) / (hoch - tief)) as f32 * bild.height(),
        )
    };
    let text = |m: Pos2, anker: Align2, t: String, farbe: Color32| {
        p.text(m, anker, t, sem(11.), farbe);
    };
    for d in &a.decken {
        if d.oben < tief || d.unten > hoch {
            continue;
        }
        // Nur dort, wo der Fließweg im Grundriss über oder unter ihr verläuft.
        let mut stuecke: Vec<(f64, f64)> = Vec::new();
        for (i, id) in weg.iter().enumerate() {
            let l = &a.leitungen[id];
            let (von, bis) = (punkte[i].1, punkte[i + 1].1);
            let (n, v) = (&a.netz.punkte[&l.nach], &a.netz.punkte[&l.von]);
            for (t, u) in d.abschnitte(n.ort, v.ort) {
                let (t, u) = (von + (bis - von) * t, von + (bis - von) * u);
                match stuecke.last_mut() {
                    Some(s) if t - s.1 < 1e-6 => s.1 = u,
                    _ => stuecke.push((t, u)),
                }
            }
        }
        stuecke.retain(|s| s.1 - s.0 > 1e-6);
        for (n, (von, bis)) in stuecke.into_iter().enumerate() {
            let r = Rect::from_two_pos(ort(von, d.unten.max(tief)), ort(bis, d.oben.min(hoch)));
            p.rect(r, 0, SOFT, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
            if n == 0 {
                text(
                    r.left_top() + vec2(4., 1.),
                    Align2::LEFT_TOP,
                    format!("Decke unter {}", d.geschoss),
                    SUB,
                );
            }
        }
    }
    for (name, z, farbe) in ebenen {
        let Some(z) = z else {
            continue;
        };
        let linie = [ort(0., z), ort(laenge, z)];
        p.extend(Shape::dashed_line(
            &linie,
            Stroke::new(1.4_f32, farbe),
            7.,
            4.,
        ));
        let t = format!("{name} {} m", zahl(z, 2));
        text(linie[1] - vec2(2., 1.), Align2::RIGHT_BOTTOM, t, farbe);
    }
    for (i, id) in weg.iter().enumerate() {
        let stufe = a
            .meldungen
            .iter()
            .filter(|m| m.ort == Some(*id))
            .map(|m| m.stufe)
            .filter(|t| *t != Stufe::Hinweis)
            .max();
        let farbe = match stufe {
            Some(Stufe::Warnung) => RED,
            Some(_) => WARNUNG,
            None => TEAL,
        };
        let (u, v) = (&punkte[i], &punkte[i + 1]);
        let linie = [ort(u.1, u.2), ort(v.1, v.2)];
        p.line_segment(linie, Stroke::new(4_f32, farbe));
        let mitte = linie[0] + (linie[1] - linie[0]) * 0.5;
        let mut t = format!("{id}");
        if let Some(g) = a.wert(&format!("gefaelle_{id}.gefaelle")) {
            t.push_str(&format!(" · {} %", zahl(g, 1)));
        }
        text(mitte + vec2(4., -4.), Align2::LEFT_BOTTOM, t, farbe);
    }
    for (id, x, z) in &punkte {
        let m = ort(*x, *z);
        p.circle(m, 3., WHITE, Stroke::new(1.6_f32, INK));
        let anker = if m.x > bild.center().x {
            Align2::RIGHT_TOP
        } else {
            Align2::LEFT_TOP
        };
        let t = format!("{id}: {}", zahl(*z, 2));
        text(m + vec2(0., 5.), anker, t, INK);
    }
    ui.label(txt(format!(
        "Kanal links, Gegenstand rechts, {} m abgewickelt. Zahlen an den Punkten sind Achshöhen. Höhen sind überhöht dargestellt.",
        zahl(x, 2)
    )));
}
