//! Die Simulation und der manuell belegte Wert für einen Anschlusstyp sind
//! getrennte Arbeitsschritte. Ein Sprung aus der Hülle schaltet keinen davon ein.
use super::*;
use bp::junctions::{Inventory, Rule};
use bp::library::joints::{Kind, Line};
mod oeffnungsbild;

fn messwert(l: &Line) -> String {
    format!("{:.3} m", l.metres).replace('.', ",")
}
fn benennung(l: &Line) -> String {
    l.parts
        .iter()
        .map(|t| {
            let Some((a, b)) = t.split_once('-') else {
                return t.clone();
            };
            if matches!(a, "W" | "F" | "T") {
                if let Ok(i) = b.parse::<u32>() {
                    return format!("{a}{i}");
                }
            }
            t.clone()
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn kennwert(
    ui: &mut Ui,
    c: &mut Case,
    inv: &Inventory,
    k: usize,
    plan: &Planwerte,
    links: &mut Bindungen,
) {
    let Some(key) = inv.keys.get(k) else { return };
    let l = &inv.graph.lines[k];
    let anzahl = inv.keys.iter().filter(|v| *v == key).count();
    let laenge: f64 = inv
        .graph
        .lines
        .iter()
        .zip(&inv.keys)
        .filter(|(_, v)| *v == key)
        .map(|(l, _)| l.metres)
        .sum();
    let umfang = if anzahl == 1 {
        "1 Linie".to_owned()
    } else {
        format!("{anzahl} Linien")
    };
    ui.label(format!(
        "{} · Geschoss {} · {umfang} · {laenge:.3} m insgesamt",
        l.label(),
        l.floor
    ));
    if let Some(typ) = links.get(key) {
        if let Some(r) = c.bridges.values.get(key) {
            ui.label(format!(
                "Aus PLAN · {:.4} W/(mK) · {:.4} W/K",
                r.psi,
                r.psi * laenge
            ));
            ui.small(&r.source);
        }
        ui.small(format!(
            "Verknüpft mit {typ}. Änderungen der Quelle gelten beim nächsten Laden."
        ));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Als eigenen Wert bearbeiten").clicked() {
                links.remove(key);
                if let Some(r) = c.bridges.values.get_mut(key) {
                    r.source.clear();
                }
            }
            if ui.button("Zuordnung entfernen").clicked() {
                c.bridges.values.remove(key);
                links.remove(key);
            }
        });
        return;
    }
    if let Some(r) = c.bridges.values.get_mut(key) {
        feld(ui, "ψ [W/(mK)]", &mut r.psi, 0.001);
        ui.label("Quelle und Maßbezug");
        ui.text_edit_singleline(&mut r.source);
        if r.source.trim().is_empty() {
            ui.colored_label(
                crate::app::RED,
                "Bitte die Quelle und den Maßbezug ergänzen.",
            );
        } else {
            ui.label(format!("Leitwert für den Typ   {:.4} W/K", laenge * r.psi));
        }
        if ui.button("Zuordnung entfernen").clicked() {
            c.bridges.values.remove(key);
        }
    } else {
        if !plan.text.is_empty() {
            match plan.angebot(inv, key) {
                Ok((typ, regel)) => {
                    ui.label(format!(
                        "In PLAN belegt · {:.4} W/(mK) · {:.4} W/K",
                        regel.psi,
                        laenge * regel.psi
                    ));
                    ui.small(&regel.source);
                    if ui.button("Mit dem PLAN-Kennwert verknüpfen")
                        .on_hover_text("Gilt für alle genannten Linien in dieser Variante. Beim Öffnen wird die Quelle erneut geprüft.")
                        .clicked()
                    {
                        c.bridges.values.insert(key.clone(), regel.clone());
                        links.insert(key.clone(), typ.into());
                    }
                }
                Err(grund) => {
                    ui.small(grund);
                }
            }
        }
        if !links.contains_key(key) && ui.button("ψ für diesen Typ eingeben").clicked() {
            c.bridges.values.insert(key.clone(), Rule::default());
        }
    }
}

fn raumbezug(c: &Case, l: &Line, z: usize) -> Option<(usize, Option<u32>)> {
    let raum = if l.zones.contains(&z) {
        z
    } else {
        *l.zones.first()?
    };
    c.model.zones.get(raum)?;
    let objekt = l.parts.iter().find_map(|k| {
        let (art, id) = k.split_once('-')?;
        if !matches!(art, "F" | "T") {
            return None;
        }
        let id = id.parse::<u32>().ok()?;
        c.model
            .openings()
            .any(|(f, o)| f.from == raum && o.id == id)
            .then_some(id)
    });
    Some((raum, objekt))
}

pub(in crate::analyse::bauphysik) fn hinweis(l: &Line) -> Option<&'static str> {
    match l.kind {
        Kind::Corner | Kind::Reentrant | Kind::Partition | Kind::Slab | Kind::Roof => None,
        Kind::Head | Kind::Jamb | Kind::Sill | Kind::DoorHead | Kind::DoorJamb | Kind::Threshold =>
            Some("Für den automatischen 2D-Schnitt fehlen die Einbaudetails der Öffnung. Einen belegten ψ-Wert zuordnen oder unter „Temperaturfeld · FEM“ den Schnitt selbst eingeben."),
        _ => Some("Für diese Anschlussart gibt es keinen automatischen 2D-Schnitt. Einen belegten ψ-Wert zuordnen oder einen eigenen FEM-Schnitt eingeben."),
    }
}

pub(super) fn waehlen(
    ui: &mut Ui,
    c: &mut Case,
    z: usize,
    sel: &mut Option<String>,
    linie: &mut usize,
    grenze: &mut Option<&'static str>,
    plan: &Planwerte,
    links: &mut Bindungen,
) -> Option<(usize, Option<u32>)> {
    let inv = c.junctions();
    let liste = &inv.graph.lines;
    let treffer = sel.as_deref().and_then(|id| {
        let passt = |l: &Line| bp::store::fingerprint(l) == id;
        if liste.get(*linie).is_some_and(passt) {
            Some(*linie)
        } else {
            liste.iter().position(passt)
        }
    });
    let mut ziel = None;
    *grenze = Some("Zuerst eine Anschlusslinie auswählen.");
    if let Some(k) = treffer {
        *linie = k;
        let l = &liste[k];
        *grenze = hinweis(l);
        ui.strong(format!(
            "{} · {} · {}",
            l.kind.name(false),
            benennung(l),
            messwert(l)
        ))
        .on_hover_text(l.label());
        ui.horizontal_wrapped(|ui| {
            let namen = l
                .zones
                .iter()
                .filter_map(|&j| c.model.zones.get(j).map(|r| r.name.as_str()))
                .collect::<Vec<_>>()
                .join(" · ");
            ui.label(namen);
            if ui.button("Raum auswählen").clicked() {
                ziel = raumbezug(c, l, z);
            }
        });
        let (a, b, _) = super::super::planstrecke(l);
        ui.monospace(
            format!(
                "A  {:.3} / {:.3} / {:.3} m\nB  {:.3} / {:.3} / {:.3} m",
                a[0], a[1], a[2], b[0], b[1], b[2]
            )
            .replace('.', ","),
        )
        .on_hover_text("Koordinaten in PLAN · X rechts, Y unten, Z oben");
        if let Some(j) = oeffnungsbild::zeigen(ui, c, liste, k) {
            let wahl = &liste[j];
            *sel = Some(bp::store::fingerprint(wahl));
            *linie = j;
            *grenze = hinweis(wahl);
            ziel = raumbezug(c, wahl, z);
            ui.ctx().request_repaint();
        }
        if let Some(t) = *grenze {
            ui.label(t);
        } else {
            ui.label("Der 2D-Schnitt verwendet die zugeordneten Schichten. Die Rechnung ändert keine Kennwerte der Hülle.");
        }
        if !plan.text.is_empty() {
            ui.small(&plan.text);
        }
        ui.checkbox(
            &mut c.bridges.active,
            "Einzelwerte je Anschlusstyp in dieser Variante verwenden",
        );
        if c.bridges.active {
            kennwert(ui, c, &inv, k, plan, links);
        } else {
            ui.small("Aktuell gilt der pauschale Ansatz. Die Umstellung auf Einzelwerte betrifft alle Anschlüsse dieser Variante.");
        }
    } else if sel.is_some() {
        ui.colored_label(
            crate::app::RED,
            "Die gespeicherte Linie ist nicht mehr im Modell. Bitte erneut wählen.",
        );
    } else {
        ui.label("Eine Anschlusslinie im Modell auswählen.");
    }
    ui.separator();
    ui.strong(format!("Anschlusslinien ({})", liste.len()));
    let mut scroll = ScrollArea::vertical()
        .id_salt("detail_liste")
        .max_height(202.);
    let id = ui.id().with("sichtbare_detail_linie");
    if let Some(k) = treffer {
        if ui.data_mut(|d| d.get_temp::<usize>(id)) != Some(k) {
            let schritt = 22. + ui.spacing().item_spacing.y;
            scroll = scroll.vertical_scroll_offset((k as f32 * schritt - 86.).max(0.));
            ui.data_mut(|d| d.insert_temp(id, k));
        }
    }
    scroll.show_rows(ui, 22., liste.len(), |ui, range| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        for k in range {
            let l = &liste[k];
            let t = format!(
                "{} · {} · {} · {}",
                k + 1,
                l.kind.name(false),
                benennung(l),
                messwert(l)
            );
            if ui
                .selectable_label(treffer == Some(k), &t)
                .on_hover_text(&t)
                .clicked()
            {
                *sel = Some(bp::store::fingerprint(l));
                *linie = k;
                *grenze = hinweis(l);
                ziel = raumbezug(c, l, z);
            }
        }
    });
    ziel
}
