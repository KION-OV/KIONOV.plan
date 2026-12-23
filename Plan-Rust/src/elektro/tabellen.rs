//! Tabellen des Arbeitsbereichs: Verteilung mit Phasensummen und alle
//! Verbraucher mit Ort, Stromkreis und Quelle.
use super::ansicht::{Auswahl, Editor};
use super::rechnung::{kreis_schritt, verteiler_schritt, Bilanz};
use super::*;
use crate::app::{bold, txt, GUT, INK, RED, SUB, TEAL, WARNUNG};
use eframe::egui::*;

/// Mehr Zeilen zeigt die Liste erst nach dem Filtern.
pub(super) const ZEILEN: usize = 300;

/// Rechtsbündiger Zahlenwert in fester Spaltenbreite.
pub(super) fn zahl(ui: &mut Ui, breite: f32, text: String, farbe: Color32) {
    let (r, a) = ui.allocate_exact_size(vec2(breite, 20.), Sense::hover());
    ui.painter().text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        &text,
        FontId::proportional(13.),
        farbe,
    );
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text.clone()));
}
pub(super) fn watt(v: f64) -> String {
    format!("{} W", komma(v, 1))
}

fn bilanzzeile(ui: &mut Ui, b: Option<&Bilanz>, g: Option<&Beleg>) {
    let Some(b) = b else {
        ui.label(txt("Rechnung prüfen").color(RED));
        return;
    };
    zahl(ui, 78., watt(b.anschluss), INK);
    zahl(
        ui,
        52.,
        g.map_or_else(|| "offen".into(), |g| komma(g.wert, 2)),
        if g.is_some() { INK } else { WARNUNG },
    );
    for v in &b.nach[..3] {
        zahl(ui, 74., watt(*v), INK);
    }
    zahl(
        ui,
        74.,
        watt(b.nach[3]),
        if b.luecken[2] > 0 { WARNUNG } else { SUB },
    );
    zahl(ui, 82., watt(b.summe), TEAL);
    if b.geklaert() {
        ui.label(txt("belegt").color(GUT));
    } else {
        let n: usize = b.luecken.iter().sum();
        ui.label(txt(format!("ungeklärt · {n}")).color(WARNUNG))
            .on_hover_text(b.warnungen.join("\n"));
    }
}

pub(super) fn verteilung(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    let mut wahl = None;
    if e.entwurf.verteiler.is_empty() {
        ui.label(bold("Noch keine Verteilung", 16.));
        ui.label(txt(
            "Übernimm Zentralen und Gruppen aus dem Modell oder lege rechts einen Verteiler an.",
        ));
        return None;
    }
    Grid::new("elektro.verteilung")
        .striped(true)
        .min_col_width(30.)
        .spacing(vec2(12., 8.))
        .show(ui, |ui| {
            for t in [
                "Verteiler und Stromkreis",
                "Phase",
                "Anschluss",
                "Gleichz.",
                "L1",
                "L2",
                "L3",
                "ohne Phase",
                "Summe",
                "Stand",
            ] {
                ui.label(bold(t, 13.));
            }
            ui.end_row();
            for (&id, v) in &e.entwurf.verteiler {
                let a = Auswahl::Verteiler(id);
                if ui
                    .selectable_label(e.auswahl == a, bold(&v.name, 14.))
                    .clicked()
                {
                    wahl = Some(a);
                }
                ui.label(txt(
                    match v.einspeisung.and_then(|x| e.entwurf.verteiler.get(&x)) {
                        Some(vor) => format!("aus {}", vor.name),
                        None => String::new(),
                    },
                ));
                bilanzzeile(
                    ui,
                    Bilanz::lies(&e.stand, &verteiler_schritt(id)).as_ref(),
                    v.gleichzeitigkeit.as_ref(),
                );
                ui.end_row();
                for (&nr, k) in e.entwurf.kreise.iter().filter(|(_, k)| k.verteiler == id) {
                    let a = Auswahl::Kreis(nr);
                    if ui
                        .selectable_label(
                            e.auswahl == a,
                            txt(format!("    {}  {}", kreisname(nr), k.name)).color(INK),
                        )
                        .clicked()
                    {
                        wahl = Some(a);
                    }
                    match k.phase {
                        Some(p) => ui.label(txt(p.titel()).color(INK)),
                        None => ui.label(txt("offen").color(WARNUNG)),
                    };
                    bilanzzeile(
                        ui,
                        Bilanz::lies(&e.stand, &kreis_schritt(nr)).as_ref(),
                        k.gleichzeitigkeit.as_ref(),
                    );
                    ui.end_row();
                }
            }
        });
    wahl
}

/// Alle Verbraucher des Modells und Zuordnungen, deren Objekt fehlt.
pub(super) fn verbraucherliste(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    let mut wahl = None;
    let suche = e.suche.trim().to_lowercase();
    let mut verdeckt = 0;
    let mut gezeigt = 0;
    let schluessel: BTreeSet<&String> = e
        .modell
        .verbraucher
        .keys()
        .chain(e.entwurf.verbraucher.keys())
        .collect();
    Grid::new("elektro.verbraucher")
        .striped(true)
        .min_col_width(30.)
        .spacing(vec2(12., 8.))
        .show(ui, |ui| {
            for t in [
                "Verbraucher",
                "Ort",
                "Leistung",
                "Faktor",
                "Stromkreis",
                "Phase",
                "Quelle der Leistung",
            ] {
                ui.label(bold(t, 13.));
            }
            ui.end_row();
            for key in schluessel {
                let v = e.modell.verbraucher.get(key);
                let z = e.entwurf.verbraucher.get(key);
                let name = v.map_or("Objekt fehlt", |v| v.name.as_str());
                let ort = v.map_or_else(String::new, |v| v.ort());
                let kreis = z.map_or_else(|| "offen".to_string(), |z| kreisname(z.kreis));
                if !suche.is_empty()
                    && !format!("{name} {ort} {kreis}")
                        .to_lowercase()
                        .contains(&suche)
                {
                    continue;
                }
                if gezeigt == ZEILEN {
                    verdeckt += 1;
                    continue;
                }
                gezeigt += 1;
                let a = Auswahl::Verbraucher(key.clone());
                if ui
                    .selectable_label(
                        e.auswahl == a,
                        txt(name).color(if v.is_some() { INK } else { RED }),
                    )
                    .clicked()
                {
                    wahl = Some(a);
                }
                ui.label(txt(ort));
                match v.and_then(|v| v.leistung) {
                    Some(p) => zahl(ui, 78., watt(p), INK),
                    None => zahl(ui, 78., "fehlt".into(), RED),
                }
                zahl(
                    ui,
                    46.,
                    v.map_or_else(String::new, |v| komma(v.faktor, 2)),
                    INK,
                );
                ui.label(txt(kreis).color(if z.is_some() { INK } else { WARNUNG }));
                match z.and_then(|z| e.entwurf.phase(z)) {
                    Some(p) => ui.label(txt(p.titel()).color(INK)),
                    None => ui.label(txt("offen").color(WARNUNG)),
                };
                let beleg = z.and_then(|z| z.leistung.as_ref());
                match beleg {
                    Some(b) if v.and_then(|v| v.leistung) == Some(b.wert) => {
                        ui.label(txt(b.text()))
                    }
                    Some(_) => ui.label(txt("Beleg passt nicht mehr").color(WARNUNG)),
                    None => ui.label(txt("offen").color(WARNUNG)),
                };
                ui.end_row();
            }
        });
    if gezeigt == 0 {
        ui.label(txt(if suche.is_empty() {
            "Im Modell gibt es noch keine Leuchten oder Verbraucher. Setze sie in der Technik oder im Leitungsnetz."
        } else {
            "Kein Treffer. Suche nach Name, Geschoss, Raum oder Stromkreis."
        }));
    }
    if verdeckt > 0 {
        ui.label(txt(format!(
            "{verdeckt} weitere Verbraucher. Grenze die Liste mit dem Filter ein."
        )));
    }
    wahl
}
