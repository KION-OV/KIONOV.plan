//! Bearbeitung am PLAN-Objekt. Die Vorschau zeigt die idealisierten Achsen,
//! Mittelflächen und diskreten Anschlüsse in Modellkoordinaten.
use super::*;
use crate::{
    app::TEAL,
    baukoerper::{Body, Kind},
    detail::Book,
};
use tragwerk::{
    lauf::{
        flaechen::{Eingabe, Funktion},
        stab::{self, Ende},
    },
    Bauteil, Plan as Modell, Punkt,
};

fn stab(t: &Bauteil) -> bool {
    matches!(
        t.art.as_str(),
        "Stütze" | "Träger" | "Dachstab" | tragwerk::lauf::streifen::ART
    )
}
fn zahlen(ui: &mut Ui, name: &str, v: &mut [f64]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for x in v {
            ui.add(DragValue::new(x).speed(0.01).max_decimals(6));
        }
    });
}
fn feld(ui: &mut Ui, name: &str, v: &mut f64) {
    zahlen(ui, name, std::slice::from_mut(v))
}
fn ziel(ui: &mut Ui, p: &Modell, teil: &str, key: &mut String, nur_flaechen: bool) {
    let label = p
        .index(key)
        .map(|i| p.teile[i].titel())
        .unwrap_or("Ziel wählen".into());
    ComboBox::from_id_salt(ui.next_auto_id())
        .selected_text(label)
        .show_ui(ui, |ui| {
            for t in &p.teile {
                if t.token != teil
                    && (t.frei()
                        || matches!(t.art.as_str(), "Wand" | "Gründung" | "Decke" | "Dach")
                        || !nur_flaechen && stab(t))
                {
                    ui.selectable_value(key, t.token.clone(), t.titel())
                        .on_hover_text(&t.token);
                }
            }
        });
    ui.small(key.as_str());
}
fn flaeche(ui: &mut Ui, p: &Modell, t: &Bauteil, d: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        for (art, name) in [
            (Funktion::Offen, "Offen"),
            (Funktion::Schale, "Tragende Schale"),
            (Funktion::Last, "Nur Last"),
            (Funktion::Ausschluss, "Ausschließen"),
        ] {
            if ui.selectable_value(&mut d.funktion, art, name).changed() {
                if art != Funktion::Schale {
                    d.arme.clear();
                    d.verbund.clear();
                    d.nur_enden = false;
                    d.lager.clear();
                    d.bettung = 0.;
                    d.versatz_z = 0.;
                }
                if art != Funktion::Last {
                    d.einleitung = [0.; 2];
                }
                if art == Funktion::Ausschluss {
                    *d = Eingabe {
                        funktion: art,
                        richtung: [0., 0., -1.],
                        ..Default::default()
                    };
                }
            }
        }
    });
    ui.label("Quelle und Begründung");
    ui.text_edit_singleline(&mut d.quelle);
    if !matches!(d.funktion, Funktion::Schale | Funktion::Last) {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Material");
        ui.text_edit_singleline(&mut d.material);
    });
    feld(ui, "Wichte in kN/m³", &mut d.wichte);
    if t.hoehe == 0. {
        ui.small("Je m² Bauteilfläche, ohne das automatisch angesetzte Eigengewicht.");
        feld(ui, "Auflast G in kN/m²", &mut d.g);
        feld(ui, "Nutzung Q in kN/m²", &mut d.q);
        zahlen(ui, "Richtung G und Q · X Y Z", &mut d.richtung);
    }
    if d.funktion == Funktion::Schale {
        feld(ui, "E in GPa", &mut d.e_gpa);
        feld(ui, "Querdehnzahl", &mut d.nu);
        if t.hoehe == 0. {
            feld(ui, "Höhenversatz in m", &mut d.versatz_z);
            feld(ui, "Bettung in MN/m³ · 0 ohne", &mut d.bettung);
        }
        let mut weg = None;
        for (i, (q, fix)) in d.lager.iter_mut().enumerate() {
            ui.push_id(("lager", i), |ui| {
                zahlen(ui, "Lager in der Mittelfläche · X Y Z in m", q);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fest");
                    for (x, n) in fix.iter_mut().zip(["X", "Y", "Z", "φx", "φy", "φz"]) {
                        ui.checkbox(x, n);
                    }
                    if ui.button("Lager entfernen").clicked() {
                        weg = Some(i);
                    }
                });
            });
        }
        if let Some(i) = weg {
            d.lager.remove(i);
        }
        if ui.button("Punktlager hinzufügen").clicked() {
            if let Some(mut q) = t.fach.kontur.first().copied() {
                q[2] += d.versatz_z;
                d.lager.push((q, [false, false, true, false, false, false]));
            }
        }
        ui.label("Monolithische Naht oder starre Verbinder zur Fläche");
        ziel(ui, p, &t.token, &mut d.ziel, true);
        ui.small("Alle deckungsgleichen Knoten sind starr verbunden. Zusätzliche Arme verlaufen lotrecht zur Fläche oder an den oberen Wandrand.");
        let mut weg = None;
        for (i, q) in d.arme.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                zahlen(ui, "X Y in m", q);
                if ui.button("Entfernen").clicked() {
                    weg = Some(i)
                }
            });
        }
        if let Some(i) = weg {
            d.arme.remove(i);
        }
        if ui.button("Versatzarm hinzufügen").clicked() {
            d.arme.push([t.a.x, t.a.y]);
        }
        let mut entfernen = None;
        for (i, [a, b]) in d.verbund.iter_mut().enumerate() {
            ui.push_id(("linie", i), |ui| {
                zahlen(ui, "Verbund A · X Y in m", a);
                zahlen(ui, "Verbund B · X Y in m", b);
                if ui.button("Verbundlinie entfernen").clicked() {
                    entfernen = Some(i);
                }
            });
        }
        if let Some(i) = entfernen {
            d.verbund.remove(i);
        }
        if d.verbund.is_empty() {
            d.nur_enden = false;
        } else {
            ui.checkbox(
                &mut d.nur_enden,
                "An allen eingezeichneten Verbundlinien nur A und B starr koppeln",
            );
            ui.small(if d.nur_enden {
                "Zwei Einzelanschlüsse je Linie. Die Netze sind gleich geteilt, dazwischen entsteht kein zusätzlicher Verbund."
            } else {
                "Durchgehender starrer Verbund an jedem Knoten der eingezeichneten Linien."
            });
        }
        if ui.button("Verbundlinie hinzufügen").on_hover_text("Nur für parallele Linien mit konstantem Höhenversatz. Die gewählte Kopplung gilt für alle Linien dieser Fläche.").clicked(){
            d.verbund.push([[t.a.x,t.a.y],[t.b.x,t.b.y]]);
        }
    } else {
        ui.label("Lastempfänger");
        ziel(ui, p, &t.token, &mut d.ziel, true);
        zahlen(ui, "Einleitung X Y in m", &mut d.einleitung);
        ui.small("Resultierende mit Versatzmoment aus dem Flächenschwerpunkt. Lokale Spitzen am Einleitungspunkt prüfen.");
    }
}
fn achse(ui: &mut Ui, p: &Modell, t: &Bauteil, d: &mut stab::Eingabe) {
    ui.label("Quelle und Begründung des Stabansatzes");
    ui.text_edit_singleline(&mut d.quelle);
    ui.horizontal(|ui| {
        ui.label("Material");
        ui.text_edit_singleline(&mut d.material);
    });
    feld(ui, "E in GPa", &mut d.e_gpa);
    feld(ui, "Querdehnzahl", &mut d.nu);
    feld(ui, "Wichte in kN/m³", &mut d.wichte);
    if t.art == "Dachstab" {
        zahlen(ui, "Breite und Höhe in m", &mut d.dachquerschnitt);
    }
    ui.small(format!("Achse {:.3?} m", t.fach.linie));
    if t.art == tragwerk::lauf::streifen::ART {
        ui.small(format!(
            "Rechteckstab · Breite {:.3} m · Höhe {:.3} m · Länge {:.3} m · Bezug {}",
            t.dicke,
            t.hoehe,
            t.laenge(),
            t.bezug.as_deref().unwrap_or("offen")
        ));
        ui.small("Sohle über volle Breite und Länge, vertikale Federn gemäß der gewählten Integration unter Annahmen. Starre lotrechte Arme zur Platte. Keine zweite Plattenbettung.");
        ui.colored_label(
            WARNUNG,
            "Linearer Zug und Druck. Keine Prüfung von Abheben, Bodenwiderstand oder Querbiegung.",
        );
        if d.sohle.is_none() && ui.button("Verbund mit der Bezugsplatte anlegen").clicked() {
            match tragwerk::lauf::streifen::kontakt(p, t) {
                Ok(kontakt) => d.sohle = Some(tragwerk::lauf::streifen::Ansatz { kontakt, ks: 0. }),
                Err(e) => {
                    ui.colored_label(WARNUNG, e);
                }
            }
        }
        if let Some(b) = &mut d.sohle {
            feld(ui, "Bettung in MN/m³", &mut b.ks);
            zahlen(ui, "Verbund von/bis · Anteil der Achslänge", &mut b.kontakt);
            if ui.button("Überdeckung neu ermitteln").clicked() {
                match tragwerk::lauf::streifen::kontakt(p, t) {
                    Ok(kontakt) => b.kontakt = kontakt,
                    Err(e) => {
                        ui.colored_label(WARNUNG, e);
                    }
                }
            }
        }
        zahlen(ui, "G zusätzlich X Y Z in kN/m", &mut d.g);
        zahlen(ui, "Q X Y Z in kN/m", &mut d.q);
        return;
    }
    zahlen(ui, "Versatz X Y Z in m", &mut d.versatz);
    zahlen(ui, "G zusätzlich X Y Z in kN/m", &mut d.g);
    zahlen(ui, "Q X Y Z in kN/m", &mut d.q);
    for (i, e) in d.enden.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.checkbox(
                &mut d.gelenke[i],
                if i == 0 {
                    "Gelenk am Anfang A"
                } else {
                    "Gelenk am Ende B"
                },
            );
            ui.horizontal_wrapped(|ui| {
                for (typ, name) in [
                    (Ende::Frei, "Frei"),
                    (Ende::Knoten(String::new()), "Knoten"),
                    (Ende::Arm(String::new()), "Versatzarm"),
                    (
                        Ende::Lager([true, true, true, false, false, false]),
                        "Lager",
                    ),
                ] {
                    if ui
                        .selectable_label(
                            std::mem::discriminant(e) == std::mem::discriminant(&typ),
                            name,
                        )
                        .clicked()
                    {
                        *e = typ
                    }
                }
            });
            match e {
                Ende::Knoten(id) => ziel(ui, p, &t.token, id, false),
                Ende::Arm(id) => ziel(ui, p, &t.token, id, true),
                Ende::Lager(fix) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Fest");
                        for (x, n) in fix.iter_mut().zip(["X", "Y", "Z", "φx", "φy", "φz"]) {
                            ui.checkbox(x, n);
                        }
                    });
                }
                _ => (),
            }
        });
    }
    let mut weg = None;
    ui.checkbox(&mut d.durchgehend,"Durchgehender starrer Verbund").on_hover_text("Beide Enden über Versatzarme an derselben Fläche. Konstanter Höhenversatz, ohne Einzelverbinder oder Gelenke.");
    for (i, (x, id)) in d.verbund.iter_mut().enumerate() {
        ui.push_id(("verbund", i), |ui| {
            feld(ui, "Verbinder · Anteil ab A", x);
            ziel(ui, p, &t.token, id, true);
            if ui.button("Verbinder entfernen").clicked() {
                weg = Some(i)
            }
        });
    }
    if let Some(i) = weg {
        d.verbund.remove(i);
    }
    if ui
        .button("Starren Verbinder zur Fläche hinzufügen")
        .clicked()
    {
        d.verbund.push((0.5, String::new()));
    }
}
fn geometrie(ui: &mut Ui, v: &mut Body) {
    feld(ui, "Höhe ab Bezug in m", &mut v.z);
    feld(ui, "Dicke in m", &mut v.depth);
    if v.kind == Kind::Roof {
        feld(ui, "Neigung in °", &mut v.pitch);
        feld(ui, "Firstrichtung in °", &mut v.angle);
        feld(ui, "Firstlage 0 bis 1", &mut v.ridge);
    } else if v.kind == Kind::Basement {
        feld(ui, "Wanddicke in m", &mut v.wall);
        feld(ui, "Lichte Höhe in m", &mut v.clear);
    }
    for cut in &mut v.cuts {
        ui.collapsing(format!("Öffnung {}", cut.id), |ui| {
            if cut.form.is_empty() {
                for q in [&mut cut.lo, &mut cut.hi] {
                    ui.horizontal(|ui| {
                        ui.label("Ecke X Y in m");
                        ui.add(DragValue::new(&mut q.x).speed(0.01));
                        ui.add(DragValue::new(&mut q.y).speed(0.01));
                    });
                }
            } else {
                let mut form = cut.form.clone();
                for q in &mut form {
                    ui.horizontal(|ui| {
                        ui.label("Rand X Y in m");
                        ui.add(DragValue::new(&mut q.x).speed(0.01));
                        ui.add(DragValue::new(&mut q.y).speed(0.01));
                    });
                }
                if form != cut.form {
                    *cut = crate::baukoerper::Cut::aus_umriss(cut.id.clone(), form);
                }
            }
        });
    }
    for q in &mut v.ring {
        ui.horizontal(|ui| {
            ui.label("X Y in m");
            ui.add(DragValue::new(&mut q.x).speed(0.01));
            ui.add(DragValue::new(&mut q.y).speed(0.01));
        });
    }
}
fn vorschau(ui: &mut Ui, f: &mut Fenster, p: &Modell, stand: Stand) -> Option<String> {
    ui.add(
        Slider::new(&mut f.winkel, -180.0..=180.0)
            .text("3D drehen")
            .suffix("°"),
    );
    let (sn, cs) = (f.winkel + 30.).to_radians().sin_cos();
    let proj = |[x, y, z]: Punkt| {
        let (x, y, z) = (x as f32, y as f32, z as f32);
        pos2(cs * x - sn * y, 0.46 * (sn * x + cs * y) - 0.89 * z)
    };
    let mut linien = Vec::new();
    let mut rahmen = Rect::NOTHING;
    let ergebnis = f.gueltig(stand).cloned();
    let mut lager = Vec::new();
    if let Some(e) = &ergebnis {
        ui.checkbox(
            &mut f.netz_zeigen,
            "Gerechnetes FEM-Netz mit Lagern und Verbindern",
        );
        ComboBox::from_id_salt("bilanz.fall")
            .selected_text(falltitel(&e.faelle[f.fall].name))
            .show_ui(ui, |ui| {
                for (i, fall) in e.faelle.iter().enumerate() {
                    ui.selectable_value(&mut f.fall, i, falltitel(&fall.name));
                }
            });
    }
    if let Some(e) = ergebnis.as_ref().filter(|_| f.netz_zeigen) {
        ui.add(Slider::new(&mut f.ueberhoehung, 0.0..=500.).text("Verformung ×"));
        let m = &e.netz;
        let fall = &e.faelle[f.fall];
        let punkte: Vec<_> = m
            .punkte
            .iter()
            .zip(&fall.wege_mm)
            .map(|(q, u)| {
                let v = proj(std::array::from_fn(|i| {
                    q[i] + u[i] * f.ueberhoehung / 1000.
                }));
                rahmen.extend_with(v);
                v
            })
            .collect();
        for (id, elemente) in &m.elemente {
            for q in elemente {
                for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
                    linien.push((id.as_str(), punkte[i], punkte[j], false));
                    if q.len() == 2 {
                        break;
                    }
                }
            }
        }
        for (id, i, j) in &m.arme {
            linien.push((id.as_str(), punkte[*i], punkte[*j], true));
        }
        lager.extend(m.lager.iter().map(|&i| punkte[i]));
    } else {
        for t in &p.teile {
            let id = t.token.as_str();
            let delta = f.annahmen.staebe.get(id).map(|v| v.versatz).unwrap_or([
                0.,
                0.,
                f.annahmen.flaechen.get(id).map_or(0., |v| v.versatz_z),
            ]);
            let mut kante = |a: Punkt, b: Punkt| {
                let [a, b] = [a, b].map(|q| proj(std::array::from_fn(|i| q[i] + delta[i])));
                rahmen.extend_with(a);
                rahmen.extend_with(b);
                linien.push((id, a, b, false));
            };
            if let Some([a, b]) = t.fach.linie {
                kante(a, b)
            } else if t.art == "Wand" && t.fach.kontur.is_empty() {
                if let Some(g) = p.geschosse.get(t.geschoss) {
                    for z in [g.mitte, g.oben] {
                        kante([t.a.x, t.a.y, z], [t.b.x, t.b.y, z])
                    }
                    for q in [t.a, t.b] {
                        kante([q.x, q.y, g.mitte], [q.x, q.y, g.oben])
                    }
                }
            } else {
                for r in std::iter::once(&t.fach.kontur).chain(&t.fach.aussparungen) {
                    for (&a, &b) in r.iter().zip(r.iter().cycle().skip(1)) {
                        kante(a, b)
                    }
                }
            }
        }
    }
    if linien.is_empty() {
        return None;
    }
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 175.), Sense::click());
    let painter = ui.painter_at(rect);
    let scale = ((rect.width() - 20.) / rahmen.width().max(0.1))
        .min((rect.height() - 20.) / rahmen.height().max(0.1));
    let map = |q: Pos2| rect.center() + (q - rahmen.center()) * scale;
    let mut hit = None;
    let mut best = 8.;
    linien.sort_by_key(|(id, ..)| *id == f.auswahl);
    for q in lager {
        painter.circle_filled(map(q), 2., GUT);
    }
    for (id, a, b, arm) in linien {
        let (a, b) = (map(a), map(b));
        let aktiv = id == f.auswahl;
        let stab = f.annahmen.staebe.contains_key(id);
        painter.line_segment(
            [a, b],
            if aktiv {
                Stroke::new(3.0_f32, TEAL)
            } else if arm {
                Stroke::new(2.0_f32, RED)
            } else if stab {
                Stroke::new(2.0_f32, WARNUNG)
            } else {
                Stroke::new(1.0_f32, SUB.gamma_multiply(0.65))
            },
        );
        if let Some(q) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            let d = b - a;
            let u = ((q - a).dot(d) / d.length_sq().max(0.0001)).clamp(0., 1.);
            let dist = (a + d * u).distance(q);
            if dist <= best {
                best = dist;
                hit = Some(id.to_owned());
            }
        }
    }
    hit
}

fn grund(b: &Book, t: &Bauteil, a: &Annahmen) -> Option<String> {
    if t.frei() {
        let beleg = b
            .tragangaben
            .zu(&t.token)
            .or_else(|| b.tragangaben.zu(t.kennung()))
            .map(|x| x.tragend);
        a.flaechen
            .get(&t.token)
            .cloned()
            .unwrap_or_default()
            .ansatz(t, beleg)
            .err()
    } else if b.tragangaben.zu(&t.token).is_some_and(|x| !x.tragend) {
        Some("Als nicht tragend belegt.".into())
    } else {
        a.staebe
            .get(&t.token)
            .cloned()
            .unwrap_or_default()
            .ansatz(t)
            .err()
    }
}
pub(super) fn offen(p: &Modell, b: &Book, a: &Annahmen) -> Option<(String, String)> {
    p.teile
        .iter()
        .filter(|t| t.frei() || stab(t))
        .find_map(|t| {
            let ursache = grund(b, t, a)?;
            Some((
                t.token.clone(),
                format!("{} · {} · {ursache}", t.token, t.titel()),
            ))
        })
}
pub(super) fn zeigen(
    ui: &mut Ui,
    f: &mut Fenster,
    p: &Modell,
    b: &Book,
    stand: Stand,
    h: f32,
    vorgaben: &[tragwerk::Vorgabe],
) -> Option<Tat> {
    let mut tat = None;
    if let Some(e) = &f.fehler {
        ui.colored_label(RED, e);
    }
    let teile: Vec<_> = p.teile.iter().filter(|t| t.frei() || stab(t)).collect();
    let fehler = |t: &Bauteil, a: &Annahmen| grund(b, t, a);
    let offen = teile
        .iter()
        .filter(|t| fehler(t, &f.annahmen).is_some())
        .count();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} Flächen und Stäbe · {offen} offen", teile.len()));
        if ui.button("Zu den Annahmen").clicked() {
            f.reiter = Reiter::Annahmen
        }
    });
    ScrollArea::vertical()
        .id_salt("tl.bilanz")
        .max_height(h)
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 12.);
            if let Some(id) = vorschau(ui, f, p, stand) {
                tat = Some(Tat::Zeigen(id));
            }
            let verwaist = f
                .annahmen
                .flaechen
                .keys()
                .chain(f.annahmen.staebe.keys())
                .filter(|key| p.index(key).is_none())
                .cloned()
                .collect::<Vec<_>>();
            for key in verwaist {
                ui.colored_label(WARNUNG, format!("{key} · Bauteil fehlt"));
                if ui
                    .add_enabled(!f.laeuft(), Button::new("Verwaisten Ansatz entfernen"))
                    .clicked()
                {
                    f.annahmen.flaechen.remove(&key);
                    f.annahmen.staebe.remove(&key);
                }
            }
            for t in &teile {
                let zustand = if fehler(t, &f.annahmen).is_some() {
                    "Offen".into()
                } else if stab(t) {
                    "Stab".into()
                } else {
                    format!("{:?}", f.annahmen.flaechen[&t.token].funktion)
                };
                if ui
                    .selectable_label(f.auswahl == t.token, format!("{} · {zustand}", t.titel()))
                    .on_hover_text(&t.token)
                    .clicked()
                {
                    tat = Some(Tat::Zeigen(t.token.clone()));
                }
            }
            let Some(t) = p
                .index(&f.auswahl)
                .map(|i| &p.teile[i])
                .or_else(|| p.teile_zu(&f.auswahl).next())
                .or_else(|| teile.first().copied())
            else {
                return;
            };
            ui.separator();
            ui.label(bold(t.titel(), 15.));
            ui.small(&t.token);
            if let Some(e) = f.gueltig(stand) {
                if !e.konvergenz.as_ref().is_some_and(|k|k.erreicht){
                    ui.colored_label(super::WARNUNG,"Ausgangsnetz · Netzunabhängigkeit örtlicher Werte und Spitzen offen. Keine Freigabe.");
                }
                if let Some(w) = e.faelle.get(f.fall).and_then(|v| v.werte.get(&t.token)) {
                    ui.label(format!(
                        "{} · {:.3} mm bei {:.3?} m",
                        e.faelle[f.fall].name, w.weg_mm, w.ort
                    ));
                }
                if let Some(b)=e.faelle.get(f.fall).and_then(|v|v.boden.get(&t.token)){
                    ui.label(format!("Sohle {:.3} m² · {:.4} kN · Pressung {:.4?} kPa bei {:.3?} m",b.flaeche_m2,b.kraft_kn,b.druck_kpa,b.orte_m));
                    if !b.streifen.is_empty() {
                        ui.collapsing("Lastweg von der Platte zur Sohle",|ui|{
                            let mut last=0.;
                            for (_,ziel,ende,_,kraft,_) in e.faelle[f.fall].verbindungen.iter().filter(|v|v.0==t.token){
                                last+=kraft[2];
                                ui.label(format!("{ziel} → Stab bei {ende:.3?} m · Fz {:.4} kN",kraft[2]));
                            }
                            ui.label(format!("Anschlüsse zusammen {last:.4} kN · mit Bettung {:.4} kN vor Eigengewicht und Streckenlasten",last+b.kraft_kn));
                            for (q,a,r,d) in &b.streifen{
                                ui.label(format!("{q:.3?} m · {a:.4} m² · {r:.4} kN · {d:.4} kPa"));
                            }
                        });
                    }
                    if b.zug_kn>0. {ui.colored_label(WARNUNG,format!("{:.3} kN Zug · Abheben prüfen.",b.zug_kn));}
                }
                if let Some(basis) = e.netz.achsen.get(&t.token) {
                    ui.small(format!(
                        "Lokale Achsen X, Y, Z in Modellkoordinaten · {basis:.4?}"
                    ));
                }
                if let Some(paare) = e.faelle.get(f.fall).and_then(|v|v.staebe.get(&t.token)) {
                    ui.collapsing("Stabschnitte am positiven Ufer", |ui| {
                        ui.small("N, Qy, Qz in kN · T, My, Mz in kNm");
                        for s in paare.iter().flatten() {
                            ui.label(format!("{:.3?} m · {:.3?}", s.ort, s.wert));
                        }
                    });
                }
                if let Some(werte) = e.faelle.get(f.fall).and_then(|v| v.schalen.get(&t.token)) {
                    ui.collapsing("Schnittgrößen in der Elementmitte", |ui| {
                        ui.small("Nx, Ny, Nxy in kN/m · Mx, My, Mxy in kNm/m · Qx, Qy in kN/m");
                        for (q, v) in werte {
                            ui.label(format!("{q:.3?} m · {v:.3?}"));
                        }
                    });
                }
                if let Some(b) = e.bilanz.get(&t.token) {
                    ui.label(format!(
                        "{:.3} m² · {} Anschlussknoten",
                        b.flaeche,
                        b.knoten.len()
                    ));
                    for (fall, v) in &b.lasten {
                        ui.label(format!("{fall} · Fz {:.3} kN", v[2]));
                    }
                }
            }
            if !t.frei() && !stab(t) {
                ui.label(
                    "Im Modell bearbeiten. Die gemeinsamen Materialwerte stehen unter Annahmen.",
                );
                return;
            }
            if let Some(e) = fehler(t, &f.annahmen) {
                ui.colored_label(WARNUNG, e);
            }
            ui.add_enabled_ui(!f.laeuft(), |ui| {
                ui.push_id(&t.token, |ui| {
                    for v in vorgaben
                        .iter()
                        .filter(|v| v.bauteil == t.kennung() || v.bauteil == t.token)
                    {
                        use tragwerk::Angabe;
                        let wert = match &v.angabe {
                            Angabe::Frage(q) => format!("Offene Frage · {q}"),
                            Angabe::Auflast(g) => format!("Auflast {g} kN/m²"),
                            Angabe::Tragfunktion(true) => "Tragend".into(),
                            Angabe::Tragfunktion(false) => {
                                "Nicht tragend · Lastweg oder Ausschluss klären".into()
                            }
                            Angabe::Gelenkig(g) => {
                                if *g {
                                    "Beide Stabenden gelenkig".into()
                                } else {
                                    "Beide Stabenden biegesteif".into()
                                }
                            }
                            Angabe::Material(m) => format!("Material {m}"),
                            Angabe::Bodenplatte => "Flächig gelagerte Bodenplatte".into(),
                            Angabe::Nutzungskategorie(k) => format!("Nutzungskategorie {k}"),
                        };
                        ui.label(format!("KI-Agent · {wert}"));
                        ui.small(format!(
                            "{} · {}",
                            v.quelle.as_deref().unwrap_or("Annahme ohne Quelle"),
                            v.begruendung
                        ));
                        if !v.gilt {
                            ui.colored_label(WARNUNG, "Bauteil geändert. Vorgabe erneut prüfen.");
                        } else if let Some(neu) = f.annahmen.vorbelegen(t, v) {
                            if ui
                                .button("Für dieses Teil in den Entwurf übernehmen")
                                .clicked()
                            {
                                f.annahmen = neu;
                            }
                        }
                    }
                    if t.frei() {
                        ui.label(format!("{} · {:.3} m dick", t.art, t.dicke));
                        if let Some(v) = b.volumes.bodies.iter().find(|k| {
                            let id = format!("koerper/{}", k.id);
                            t.token == id || t.token.starts_with(&format!("{id}/"))
                        }) {
                            ui.collapsing("Geometrie im Modell bearbeiten", |ui| {
                                if f.geometrie.as_ref().is_none_or(|(alt, _)| alt.id != v.id) {
                                    f.geometrie = Some((v.clone(), v.clone()));
                                }
                                if let Some((_, neu)) = &mut f.geometrie {
                                    geometrie(ui, neu);
                                    if ui.button("Modell ändern").clicked() {
                                        tat = Some(Tat::Geometrie)
                                    }
                                }
                                if ui.button("Entwurf verwerfen").clicked() {
                                    f.geometrie = None
                                }
                            });
                        }
                        let mut d = f
                            .annahmen
                            .flaechen
                            .get(&t.token)
                            .cloned()
                            .unwrap_or(Eingabe {
                                richtung: [0., 0., -1.],
                                ..Default::default()
                            });
                        let alt = d.clone();
                        flaeche(ui, p, t, &mut d);
                        if alt != d {
                            f.annahmen.flaechen.insert(t.token.clone(), d);
                        }
                    } else {
                        let mut d = f.annahmen.staebe.get(&t.token).cloned().unwrap_or_default();
                        let alt = d.clone();
                        if t.art==tragwerk::lauf::streifen::ART && ui.button("Geometrie im Gründungsplan bearbeiten").clicked(){
                            tat=Some(Tat::Gruendung(t.token.clone()));
                        }
                        achse(ui, p, t, &mut d);
                        if alt != d {
                            f.annahmen.staebe.insert(t.token.clone(), d);
                        }
                    }
                });
            });
        });
    tat
}
