//! Kopfzeile und Spalte: offene Punkte, Projektvorgaben, Bauteile und Mengen.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Hallen und Tiefgaragen"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if u.zurueck
                && ui
                    .add(knopf("Rückgängig", false))
                    .on_hover_text("Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)")
                    .clicked()
            {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    let Some(b) = &e.bild else { return tat };
    ui.horizontal_wrapped(|ui| {
        let r = &u.book.hallenbau;
        let plaetze: usize = r.garagen.values().map(|g| g.angabe.reihen.iter().map(|r| r.anzahl).sum::<usize>()).sum();
        for (name, n) in [("Hallen", r.hallen.len()), ("Tiefgaragen", r.garagen.len()), ("Stellplätze", plaetze)] {
            ui.label(bold(format!("{name} {n}"), 13.));
            ui.separator();
        }
        match b.befunde.len() {
            0 => ui.label(bold("Keine offenen Punkte", 13.).color(GUT)),
            1 => ui.label(bold("1 offener Punkt", 13.).color(RED)),
            n => ui.label(bold(format!("{n} offene Punkte"), 13.).color(RED)),
        };
        ui.separator();
        ui.label(txt("Prüfung der Geometrie, kein Nachweis"));
    });
    tat
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let b = u.book;
    let mut tat = None;
    let mut formular = |ui: &mut Ui, knopf: Button, f: &dyn Fn() -> Option<Formular>| {
        if ui.add(knopf).clicked() {
            if let Some(f) = f() {
                tat = Some(Tat::Formular(Box::new(f)));
            }
        }
    };
    ui.horizontal_wrapped(|ui| {
        let leer = b.hallenbau.is_empty();
        formular(ui, knopf("Neue Halle …", leer), &|| Some(Formular::halle_neu(e.ebene, None)));
        formular(ui, knopf("Neue Tiefgarage …", leer), &|| Some(Formular::garage_neu(e.ebene, None)));
    });
    if b.hallenbau.is_empty() {
        ui.add_space(6.);
        ui.label(txt("Eine Halle besteht aus Rahmen im gleichen Abstand mit Wand- und Dachplatten. Eine Tiefgarage ordnet Stellplätze, Fahrgassen und Stützen an und prüft, ob Stützen im Weg stehen.").size(14.));
    }

    if !bild.befunde.is_empty() {
        abschnitt(ui, "Offene Punkte");
        for x in &bild.befunde {
            let farbe = if x.nachfuehrbar { WARNUNG } else { RED };
            ui.label(txt(format!("{} · {}.", x.bauteil.kennung(), x.text)).size(13.).color(farbe));
        }
        if bild.befunde.iter().any(|x| x.nachfuehrbar) {
            let nach = || {
                let titel = "Stützen und Binder nachführen".to_owned();
                Some(Formular::auftrag(titel, "Nachführen", Auftrag::Nachfuehren { bauteil: None }))
            };
            formular(ui, knopf("Nachführen …", true), &nach);
        }
    }

    let mut wahl = None;
    let liste = b.hallenbau.liste();
    if !liste.is_empty() {
        abschnitt(ui, "Bauteile");
    }
    for (x, titel) in liste {
        let gewaehlt = e.wahl == Some(x);
        ui.push_id(("halle", x), |ui| {
            if ui.add(SelectableLabel::new(gewaehlt, bold(titel.as_str(), 14.))).clicked() {
                wahl = Some((!gewaehlt).then_some(x));
            }
            kennwerte(ui, b, x);
            ui.horizontal_wrapped(|ui| {
                formular(ui, Button::new("Ändern …"), &|| Formular::vorhanden(b, x));
                let weg = || {
                    let titel = format!("{titel} mit Stützen und Bindern entfernen");
                    Some(Formular::auftrag(titel, "Entfernen", Auftrag::Entfernen { bauteil: x }))
                };
                formular(ui, Button::new("Entfernen …"), &weg);
            });
        });
        ui.add_space(6.);
    }
    tat.or(wahl.map(Tat::Waehlen))
}

/// Maße, Mengen und offene Projektvorgaben eines Bauteils.
pub(super) fn kennwerte(ui: &mut Ui, b: &Book, x: Bauteil) {
    for (name, wert) in werte(b, x) {
        ui.label(txt(format!("{name} {wert}")).color(SUB));
    }
    let offen = befund::offene_vorgaben(b, x);
    if !offen.is_empty() {
        ui.label(txt(format!("Offene Projektvorgaben: {}.", offen.join(", "))).color(WARNUNG));
    }
}

/// Dieselben Werte als Text, auch für den Agenten.
pub(in crate::halle) fn werte(b: &Book, x: Bauteil) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    match x {
        Bauteil::Halle(id) => {
            let Some(a) = b.hallenbau.hallen.get(&id).map(|h| &h.angabe) else { return out };
            out.push(("Geschoss", befund::geschoss(b, a.ebene)));
            out.push(("Achsmaß", format!("{} × {} m", zahl(a.laenge(), 2), zahl(a.breite, 2))));
            out.push(("Aufteilung", a.achsen.text()));
            out.push(("Stütze", format!("{} m · {}", zahl(a.hoehe, 2), a.stuetze.text())));
            out.push(("Binder", a.binder.text()));
            let Ok(f) = huelle::flaechen(a) else { return out };
            for dach in [false, true] {
                let teile = || f.iter().filter(|f| f.dach() == dach);
                let Some(erste) = teile().next() else { continue };
                let flaeche: f64 = teile().map(Bauflaeche::flaeche).sum();
                let stueck: usize = teile().map(|f| f.stuecke.len()).sum();
                let text = format!("{} · {} m² · {stueck} Stück", mengen::aufbau_text(&erste.huelle.aufbau), zahl(flaeche, 2));
                out.push((if dach { "Dach" } else { "Wand" }, text));
            }
        }
        Bauteil::Garage(id) => {
            let Some(a) = b.hallenbau.garagen.get(&id).map(|g| &g.angabe) else { return out };
            out.push(("Geschoss", befund::geschoss(b, a.ebene)));
            out.push(("Stellplätze", a.reihen.iter().map(|r| r.anzahl).sum::<usize>().to_string()));
            if !a.gassen.is_empty() {
                let text: Vec<String> = a.gassen.iter().map(|g| format!("{} m breit", zahl(g.breite, 2))).collect();
                out.push(("Fahrgassen", text.join(", ")));
            }
            out.push(("Stützen", a.stuetzen.iter().map(|s| s.anzahl).sum::<usize>().to_string()));
            let h = lichte_hoehe(b, a);
            out.push(("Lichte Höhe", format!("{} m {}", zahl(h.licht, 2), h.ort)));
            if let Some(r) = a.rampe {
                out.push(("Zufahrt", r.kennung()));
            }
        }
    }
    out
}
