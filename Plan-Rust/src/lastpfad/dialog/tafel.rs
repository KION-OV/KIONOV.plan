//! Inhalte des Fensters. Zeigt nur an und sammelt, was danach zu tun ist.
use super::super::achsen::abstaende;
use super::super::ansicht::strich;
use super::super::auftrag::{kennzahlen, verwaist};
use super::super::bauteile::Ziel;
use super::super::{zahl, Auftrag, Auswertung};
use super::{Sprung, Taten, Werkzeug};
use crate::app::{bold, txt, GUT, INK, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::*;

fn meter(v: f64) -> String {
    format!("{} m", zahl(v, 2))
}

fn uebersicht(ui: &mut Ui, a: &Auswertung) {
    for k in kennzahlen(a) {
        ui.label(txt(format!("{}: {}", k.titel, zahl(k.wert, 0))).color(SUB));
    }
}

pub(super) fn befunde(ui: &mut Ui, book: &Book, a: &Auswertung, t: &mut Taten) {
    let mut sichtbar = book.lastpfade.sichtbar;
    if ui
        .checkbox(
            &mut sichtbar,
            txt("Pfade auch bei geschlossenem Fenster zeigen"),
        )
        .changed()
    {
        t.sofort = Some(Auftrag::Anzeigen { sichtbar });
    }
    uebersicht(ui, a);
    ui.separator();
    if a.bild.befunde.is_empty() {
        let (text, farbe) = if a.wert("gesamt.waende_ohne_angabe") > 0. {
            (
                "Noch kein Ergebnis für das ganze Tragwerk. Zu Wänden fehlt die Angabe, ob sie tragen.",
                WARNUNG,
            )
        } else if a.wert("gesamt.angeschlossen") > 0. {
            (
                "Kein fehlendes oder versetztes Auflager gefunden. Das sagt nichts über die Tragfähigkeit.",
                GUT,
            )
        } else {
            (
                "Noch nichts zu verfolgen. Stützen, Träger oder Angaben zu tragenden Wänden und eine Gründung ergänzen.",
                SUB,
            )
        };
        ui.label(txt(text).color(farbe));
    }
    for b in &a.bild.befunde {
        let farbe = if b.art.unterbrechung() { RED } else { WARNUNG };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("{} · {}", b.kennung(), b.art.titel()), 12.5).color(farbe));
            if ui
                .button(txt(format!("{} zeigen", b.kennung())))
                .on_hover_text("Geschoss wechseln, Bauteil wählen und Stelle in die Mitte rücken")
                .clicked()
            {
                t.sprung = Some(Sprung::zum_befund(a, b));
            }
        });
        ui.label(txt(b.text.as_str()));
        ui.label(
            txt(format!(
                "{} · x {} · y {} · Höhe {}",
                book.level_name(b.ebene),
                meter(b.ort.x),
                meter(b.ort.y),
                meter(b.z)
            ))
            .size(11.)
            .color(SUB),
        );
        ui.add_space(4.);
    }
    if !a.bild.modell.hinweise.is_empty() {
        ui.separator();
        ui.label(bold("Hinweise", 12.5).color(SUB));
    }
    for h in &a.bild.modell.hinweise {
        let text = txt(format!("{} · {}", book.level_name(h.ebene), h.text)).color(SUB);
        match h.ort {
            Some(ort) => {
                if ui
                    .add(Label::new(text).sense(Sense::click()))
                    .on_hover_text("Stelle zeigen")
                    .clicked()
                {
                    t.sprung = Some(Sprung {
                        ebene: h.ebene,
                        ort,
                        ziel: h.ziel,
                        teil: None,
                    });
                }
            }
            None => {
                ui.label(text);
            }
        }
    }
    ui.add_space(4.);
    ui.label(
        txt(format!("Eingaberevision {}", a.eingaberevision))
            .size(11.)
            .color(SUB),
    );
}

pub(super) fn waende(
    ui: &mut Ui,
    doc: &Doc,
    book: &Book,
    auswahl: Option<u32>,
    a: &Auswertung,
    w: &mut Werkzeug,
    t: &mut Taten,
) {
    let ebene = book.index();
    let alle = &a.bild.modell.waende;
    // Gelöschte Wände nicht weiter mitführen.
    w.wahl.retain(|id| alle.iter().any(|x| x.id == *id));
    ui.label(
        txt("Ob eine Wand trägt, steht in Plan, Statik oder Untersuchung. Ohne Quelle bleibt sie ungeklärt und zählt nicht als Auflager.")
            .color(SUB),
    );
    eingabe(ui, w, t);
    ui.separator();
    ui.label(bold(format!("Wände in {}", book.level_name(ebene)), 12.5).color(SUB));
    ui.horizontal_wrapped(|ui| {
        if ui.button(txt("Ohne Angabe wählen")).clicked() {
            w.wahl.extend(
                alle.iter()
                    .filter(|x| x.ebene == ebene && x.angabe.is_none())
                    .map(|x| x.id),
            );
        }
        let im_plan = auswahl.filter(|id| alle.iter().any(|x| x.id == *id));
        if ui
            .add_enabled(im_plan.is_some(), Button::new(txt("Aus dem Plan")))
            .on_hover_text("Die im Plan gewählte Wand aufnehmen")
            .clicked()
        {
            w.wahl.extend(im_plan);
        }
        if ui
            .add_enabled(!w.wahl.is_empty(), Button::new(txt("Auswahl leeren")))
            .clicked()
        {
            w.wahl.clear();
        }
    });
    for x in alle.iter().filter(|x| x.ebene == ebene) {
        let (status, farbe) = match (&x.angabe, x.absicht) {
            (Some(b), _) => (format!("{} · {}", b.titel(), b.herkunft()), INK),
            (None, true) => ("tragend geplant, Quelle fehlt".into(), WARNUNG),
            (None, false) => ("ungeklärt".to_string(), WARNUNG),
        };
        let mut drin = w.wahl.contains(&x.id);
        let zeigen = ui.small_button(txt(format!("Wand {} zeigen", x.id)));
        if zeigen.clicked() {
            t.sprung = Some(Sprung {
                ebene: x.ebene,
                ort: x.mitte,
                ziel: Ziel::Wand(x.id),
                teil: None,
            });
        }
        let text = format!(
            "Wand {} · {} · {} cm · {status}",
            x.id,
            meter(x.laenge),
            zahl(x.dicke * 100., 1)
        );
        if ui.checkbox(&mut drin, txt(text).color(farbe)).changed() {
            if drin {
                w.wahl.insert(x.id);
            } else {
                w.wahl.remove(&x.id);
            }
        }
    }
    if !alle.iter().any(|x| x.ebene == ebene) {
        ui.label(txt("In diesem Geschoss gibt es noch keine Wand.").color(SUB));
    }
    let weg = verwaist(doc, book).len();
    if weg > 0 {
        ui.separator();
        ui.label(txt(format!("Angaben zu gelöschten Wänden: {weg}")).color(WARNUNG));
        if ui.button(txt("Angaben bereinigen")).clicked() {
            t.pruefen = Some(Auftrag::Bereinigen);
        }
    }
}

fn eingabe(ui: &mut Ui, w: &mut Werkzeug, t: &mut Taten) {
    for (titel, feld, hinweis) in [
        (
            "Quelle",
            &mut w.quelle,
            "Tragwerksplan, Statik oder Sondierung",
        ),
        ("Stand", &mut w.stand, "Ausgabe, Revision oder Datum"),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized([56., 20.], Label::new(txt(titel).color(SUB)));
            ui.add(
                TextEdit::singleline(feld)
                    .hint_text(hinweis)
                    .desired_width(250.),
            );
        });
    }
    let belegt = !w.quelle.trim().is_empty() && !w.stand.trim().is_empty();
    let gewaehlt: Vec<u32> = w.wahl.iter().copied().collect();
    ui.label(txt(format!("Gewählte Wände: {}", gewaehlt.len())).color(SUB));
    ui.horizontal_wrapped(|ui| {
        for (titel, tragend) in [("Tragend prüfen", true), ("Nicht tragend prüfen", false)] {
            if ui
                .add_enabled(belegt && !gewaehlt.is_empty(), Button::new(txt(titel)))
                .on_disabled_hover_text("Wände wählen, Quelle und Stand angeben")
                .clicked()
            {
                t.pruefen = Some(Auftrag::Angeben {
                    waende: gewaehlt.clone(),
                    tragend,
                    quelle: w.quelle.clone(),
                    stand: w.stand.clone(),
                });
            }
        }
        if ui
            .add_enabled(!gewaehlt.is_empty(), Button::new(txt("Angabe lösen")))
            .clicked()
        {
            t.pruefen = Some(Auftrag::Loesen {
                waende: gewaehlt.clone(),
            });
        }
    });
}

pub(super) fn pfad(ui: &mut Ui, book: &Book, a: &Auswertung, teil: Option<usize>, t: &mut Taten) {
    let teile = &a.bild.modell.teile;
    match teil {
        Some(i) => {
            ui.label(bold(format!("Weg von {}", teile[i].titel), 12.5).color(TEAL));
            for (n, j) in a.bild.pfad(i).into_iter().enumerate() {
                let s = strich(&a.bild, j);
                let text = format!(
                    "{}{} · {} · {}",
                    if n == 0 { "" } else { "↓ " },
                    teile[j].titel,
                    book.level_name(teile[j].ebene),
                    s.titel()
                );
                if ui
                    .selectable_label(n == 0, txt(text).color(s.farbe()))
                    .clicked()
                {
                    t.sprung = Some(Sprung::zum_teil(a, j));
                }
            }
            for b in a.bild.befunde.iter().filter(|b| b.teil == i) {
                ui.label(txt(format!("{} · {}", b.kennung(), b.text)).color(RED));
            }
        }
        None => {
            ui.label(txt("Im Plan oder in der Liste ein tragendes Bauteil wählen.").color(SUB));
        }
    }
    ui.separator();
    let ebene = book.index();
    ui.label(bold(format!("Tragteile in {}", book.level_name(ebene)), 12.5).color(SUB));
    let mut leer = true;
    for (i, x) in teile.iter().enumerate().filter(|(_, x)| x.ebene == ebene) {
        leer = false;
        let s = strich(&a.bild, i);
        let text = format!("{} · {}", x.titel, s.titel());
        if ui
            .selectable_label(teil == Some(i), txt(text).color(s.farbe()))
            .clicked()
        {
            t.sprung = Some(Sprung::zum_teil(a, i));
        }
    }
    if leer {
        ui.label(txt("In diesem Geschoss gibt es noch kein Tragteil.").color(SUB));
    }
}

pub(super) fn achsen(ui: &mut Ui, book: &Book, a: &Auswertung, w: &mut Werkzeug, t: &mut Taten) {
    ui.label(
        txt("Abgeleitet aus Stützen, Trägern und belegten tragenden Wänden. Zahlen laufen im Plan senkrecht, Buchstaben waagerecht.")
            .color(SUB),
    );
    if a.achsen.is_empty() {
        ui.label(
            txt("Noch keine Achse. Es fehlen Träger, Stützenreihen oder belegte tragende Wände.")
                .color(WARNUNG),
        );
    }
    for x in &a.achsen {
        let ebenen: Vec<String> = x.ebenen.iter().map(|e| book.level_name(*e)).collect();
        let text = format!(
            "Achse {} · {} Bauteile · {} · {}",
            x.name,
            x.teile.len(),
            meter(x.von.dist(x.bis)),
            ebenen.join(", ")
        );
        if ui.selectable_label(false, txt(text)).clicked() {
            if let Some(i) = x.teile.first() {
                t.sprung = Some(Sprung::zum_teil(a, *i));
            }
        }
    }
    for (i, j, d) in abstaende(&a.achsen) {
        ui.label(
            txt(format!(
                "{} bis {}: {}",
                a.achsen[i].name,
                a.achsen[j].name,
                meter(d)
            ))
            .color(SUB),
        );
    }
    ui.separator();
    ui.label(bold("Suchweite für versetzte Auflager", 12.5).color(SUB));
    ui.label(
        txt("Bis zu diesem seitlichen Abstand nennt ein Befund das nächste Auflager. Die Weite macht aus einer Unterbrechung kein Auflager.")
            .color(SUB),
    );
    let mut weite = w.weite.unwrap_or_else(|| book.lastpfade.weite());
    ui.horizontal(|ui| {
        if ui
            .add(
                DragValue::new(&mut weite)
                    .speed(0.05)
                    .range(0.05..=5.)
                    .max_decimals(2)
                    .suffix(" m"),
            )
            .changed()
        {
            w.weite = Some(weite);
        }
        if ui
            .add_enabled(w.weite.is_some(), Button::new(txt("Suchweite prüfen")))
            .clicked()
        {
            t.pruefen = Some(Auftrag::Suchweite {
                meter: w.weite.take(),
            });
        }
        if ui
            .add_enabled(
                book.lastpfade.suchweite.is_some(),
                Button::new(txt("Vorgabe")),
            )
            .clicked()
        {
            w.weite = None;
            t.pruefen = Some(Auftrag::Suchweite { meter: None });
        }
    });
}

pub(super) fn vorschau(ui: &mut Ui, w: &mut Werkzeug, t: &mut Taten) {
    let Some((auftrag, ergebnis)) = &w.vorschau else {
        return;
    };
    ui.label(bold("Vorschau", 12.5).color(TEAL));
    let mut schliessen = false;
    match ergebnis {
        Ok(v) => {
            ui.label(txt(v.text.as_str()));
            for n in &v.nachher {
                let alt = v
                    .vorher
                    .iter()
                    .find(|k| k.titel == n.titel)
                    .map_or_else(|| "–".to_string(), |k| zahl(k.wert, 0));
                ui.label(txt(format!("{}: {alt} → {}", n.titel, zahl(n.wert, 0))).color(SUB));
            }
        }
        Err(e) => {
            ui.label(txt(e.as_str()).color(RED));
        }
    }
    ui.horizontal(|ui| {
        if ergebnis.is_ok() && ui.button(txt("Übernehmen")).clicked() {
            t.sofort = Some(auftrag.clone());
        }
        schliessen = ui.button(txt("Verwerfen")).clicked();
    });
    ui.separator();
    if schliessen {
        w.vorschau = None;
    }
}
