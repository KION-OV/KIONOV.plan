//! Spalte ohne Formular: das gewählte Vorkommen mit seinen Abweichungen,
//! darunter alle Typen mit ihren Teilen und Vorkommen.
use super::*;
use crate::app::{GUT, WARNUNG};

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let rt = &u.book.raumtypen;
    let mut tat = None;
    if rt.typen.is_empty() {
        ui.label(RichText::new("Einen Raum oder ein Geschoss einmal zeichnen, als Typ anlegen und mehrfach einsetzen. Änderungen am Typ wirken auf alle Vorkommen.").size(14.));
        ui.add_space(8.);
    }
    if ui.add(knopf("Typ anlegen …", rt.typen.is_empty())).clicked() {
        tat = Some(Tat::Formular(Formular::anlegen(None)));
    }
    if let Some((id, v)) = e.wahl.and_then(|id| Some((id, rt.vorkommen.get(&id)?))) {
        ui.add_space(12.);
        tat = vorkommen(ui, rt, id, v).or(tat);
    }
    for (nr, t) in &rt.typen {
        ui.add_space(14.);
        ui.separator();
        tat = typ(ui, u, e, *nr, t).or(tat);
    }
    tat
}

fn vorkommen(ui: &mut Ui, rt: &Raumtypen, id: u32, v: &Vorkommen) -> Option<Tat> {
    let typ = rt.typen.get(&v.typ)?;
    let mut tat = None;
    ui.label(bold(v.name.as_str(), 16.));
    let lage = if typ.art == Art::Raum { format!("{} · {}", typ.name, v.lage.text()) } else { typ.name.clone() };
    ui.label(txt(lage));
    let abweichungen = rt.abweichungen(id);
    if abweichungen.is_empty() {
        ui.label(bold("Folgt dem Typ vollständig", 13.).color(GUT));
    }
    for (teil, text) in &abweichungen {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("≠ {text}"), 13.).color(WARNUNG));
            if ui.small_button("Zurücksetzen …").clicked() {
                tat = Some(Tat::Formular(Formular::Fest(Auftrag::Zuruecksetzen { vorkommen: id, teil: Some(*teil) })));
            }
        });
    }
    let anschluesse = v.teile.values().filter(|b| b.anschluss).count();
    if anschluesse > 0 {
        ui.label(txt(format!("{anschluesse} Teile gemeinsam mit Nachbarn oder Bestand")));
    }
    ui.horizontal_wrapped(|ui| {
        let mut fest = |ui: &mut Ui, text: &str, a: Auftrag| {
            if ui.add(knopf(text, false)).clicked() {
                tat = Some(Tat::Formular(Formular::Fest(a)));
            }
        };
        if !abweichungen.is_empty() {
            fest(ui, "In den Typ übernehmen …", Auftrag::Uebernehmen { vorkommen: id, dazu: None });
            fest(ui, "Alles zurücksetzen …", Auftrag::Zuruecksetzen { vorkommen: id, teil: None });
        }
        fest(ui, "Vom Typ lösen …", Auftrag::Loesen { vorkommen: id });
        fest(ui, "Entfernen …", Auftrag::Entfernen { vorkommen: id });
        if typ.art == Art::Raum && ui.add(knopf("Versetzen …", false)).clicked() {
            tat = Formular::versetzen(rt, id).map(Tat::Formular);
        }
    });
    tat
}

fn typ(ui: &mut Ui, u: &Umfeld, e: &Editor, nr: u32, t: &Typ) -> Option<Tat> {
    let rt = &u.book.raumtypen;
    let mut tat = None;
    let alle: Vec<(u32, &Vorkommen)> = rt.von(nr).collect();
    let abweichend = alle.iter().filter(|(_, v)| v.abweichend()).count();
    ui.label(bold(t.name.as_str(), 16.));
    let (lo, hi) = t.rahmen();
    let mut angaben = vec![t.art.titel().to_owned()];
    if t.art == Art::Raum {
        angaben.push(format!("{} × {} m", zahl(hi.x - lo.x, 2), zahl(hi.y - lo.y, 2)));
    }
    angaben.push(format!("{} Vorkommen", alle.len()));
    if abweichend > 0 {
        angaben.push(format!("{abweichend} mit Abweichungen"));
    }
    ui.label(txt(angaben.join(" · ")));
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("Einsetzen …", e.wahl.is_none() && rt.typen.len() == 1)).clicked() {
            let f = match t.art {
                Art::Raum => Formular::einsetzen(rt, nr),
                Art::Geschoss => Formular::Geschosse { typ: nr, ziele: BTreeSet::new(), neue: "1".into() },
            };
            tat = Some(Tat::Formular(f));
        }
        if ui.add(knopf("Umbenennen …", false)).clicked() {
            tat = Some(Tat::Formular(Formular::Umbenennen { typ: nr, name: t.name.clone() }));
        }
        if ui.add(knopf("Typ entfernen …", false)).clicked() {
            tat = Some(Tat::Formular(Formular::Fest(Auftrag::TypEntfernen { typ: nr })));
        }
    });
    let salz = ("raumtyp-teile", nr);
    CollapsingHeader::new(format!("Teile ({})", t.teile.len())).id_salt(salz).show(ui, |ui| {
        for (k, teil) in &t.teile {
            ui.horizontal(|ui| {
                ui.label(RichText::new(teil.titel(*k)).size(13.));
                if let Some(i) = teil.item() {
                    let masse = if teil.oeffnung() {
                        format!("{} × {} m, Brüstung {} m", zahl(i.a.dist(i.b), 2), zahl(i.height, 2), zahl(i.sill, 2))
                    } else {
                        format!("{} m", zahl(i.a.dist(i.b), 2))
                    };
                    ui.label(txt(masse));
                }
                if let Some(f) = Formular::teil(rt, nr, *k) {
                    if ui.small_button("Ändern …").clicked() {
                        tat = Some(Tat::Formular(f));
                    }
                }
            });
        }
    });
    CollapsingHeader::new(format!("Vorkommen ({})", alle.len())).id_salt(("raumtyp-vorkommen", nr)).default_open(alle.len() <= 12).show(ui, |ui| {
        for (id, v) in alle {
            let ort = ebene(u.book, &v.geschoss).map(|ix| u.book.level_name(ix)).unwrap_or_default();
            let mut text = format!("{} · {ort}", v.name);
            if v.lage.gespiegelt {
                text += " · gespiegelt";
            }
            if v.abweichend() {
                text += " · ≠ weicht ab";
            }
            if ui.selectable_label(e.wahl == Some(id), text).clicked() {
                tat = Some(Tat::Waehlen(Some(id)));
            }
        }
    });
    tat
}
