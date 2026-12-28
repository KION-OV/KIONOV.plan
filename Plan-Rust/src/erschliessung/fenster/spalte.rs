//! Kopfzeile und Spalte: erreichbare Ebenen, offene Punkte und Bauteile.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Erschließung"));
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
        let r = &u.book.erschliessung;
        let aufzuege = r.schaechte.values().filter(|s| s.angabe.aufzug.is_some()).count();
        for (name, n) in [("Rampen", r.rampen.len()), ("Aufzüge", aufzuege), ("Schächte", r.schaechte.len() - aufzuege)] {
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
    if b.house.as_ref().is_none_or(|h| h.levels.len() < 2) {
        ui.label(txt("Ein Schacht braucht mindestens zwei Geschosse. Im Grundriss zuerst ein Geschoss anlegen.").size(14.));
    }
    ui.horizontal_wrapped(|ui| {
        let leer = b.erschliessung.is_empty();
        formular(ui, knopf("Neue Rampe …", leer), &|| Some(Formular::rampe_neu(b, e.ebene, None)));
        formular(ui, knopf("Neuer Aufzug …", leer), &|| Some(Formular::schacht_neu(b, e.ebene, true, None)));
        formular(ui, knopf("Neuer Schacht …", leer), &|| Some(Formular::schacht_neu(b, e.ebene, false, None)));
    });

    let mut ebene = None;
    if !bild.stand.is_empty() {
        abschnitt(ui, "Erreichbare Ebenen");
        ui.label(txt(befund::luecken(b, &bild.stand)).size(14.).color(INK));
        for s in bild.stand.iter().rev() {
            ui.horizontal_wrapped(|ui| {
                let name = bold(befund::geschoss(b, s.ebene), 13.);
                if ui.add(SelectableLabel::new(s.ebene == e.ebene, name)).clicked() {
                    ebene = Some(s.ebene);
                }
                let (text, farbe) = match (s.erreichbar, s.stufenlos) {
                    (false, _) => ("nicht erreichbar", RED),
                    (_, false) => ("nur über Stufen", WARNUNG),
                    _ => ("stufenlos", GUT),
                };
                ui.label(txt(text).color(farbe));
                let mut wege = s.halte.clone();
                wege.extend(s.hinauf.iter().map(|v| format!("{v} nach oben")));
                ui.label(txt(wege.join(", ")).color(SUB));
            });
        }
        ui.label(txt("Ab Erdgeschoss über gezeichnete Treppen, Rampen und Aufzüge. Türen und Wege im Geschoss prüft die Barrierefreiheit.").color(SUB));
    }

    if !bild.befunde.is_empty() {
        abschnitt(ui, "Offene Punkte");
        for x in &bild.befunde {
            let farbe = if x.nachfuehrbar { WARNUNG } else { RED };
            ui.label(txt(format!("{} · {}.", x.bauteil.kennung(), x.text)).size(13.).color(farbe));
        }
        if bild.befunde.iter().any(|x| x.nachfuehrbar) {
            let nach = || {
                let titel = "Öffnungen und Steigung nachführen".to_owned();
                Some(Formular::auftrag(titel, "Nachführen", Auftrag::Nachfuehren { bauteil: None }))
            };
            formular(ui, knopf("Nachführen …", true), &nach);
        }
    }

    let mut wahl = None;
    let liste = b.erschliessung.liste();
    if !liste.is_empty() {
        abschnitt(ui, "Bauteile");
    }
    for (x, titel) in liste {
        let gewaehlt = e.wahl == Some(x);
        ui.push_id(("erschliessung", x), |ui| {
            if ui.add(SelectableLabel::new(gewaehlt, bold(titel.as_str(), 14.))).clicked() {
                wahl = Some((!gewaehlt).then_some(x));
            }
            kennwerte(ui, b, x);
            ui.horizontal_wrapped(|ui| {
                formular(ui, Button::new("Ändern …"), &|| Formular::vorhanden(b, x));
                let weg = || {
                    let titel = format!("{titel} entfernen");
                    Some(Formular::auftrag(titel, "Entfernen", Auftrag::Entfernen { bauteil: x }))
                };
                formular(ui, Button::new("Entfernen …"), &weg);
            });
        });
        ui.add_space(6.);
    }
    tat.or(ebene.map(Tat::Ebene)).or(wahl.map(Tat::Waehlen))
}

/// Maße und abgeleitete Werte eines Bauteils.
pub(super) fn kennwerte(ui: &mut Ui, b: &Book, x: Bauteil) {
    for (name, wert) in werte(b, x) {
        ui.label(txt(format!("{name} {wert}")).color(SUB));
    }
}

/// Dieselben Werte als Text, auch für den Agenten.
pub(in crate::erschliessung) fn werte(b: &Book, x: Bauteil) -> Vec<(&'static str, String)> {
    let h = Hoehen::aus(b);
    let e = &b.erschliessung;
    let oeffnung = e.bereich(x).and_then(|id| b.teilebenen.bereiche.get(&id));
    let mut out = Vec::new();
    match x {
        Bauteil::Rampe(id) => {
            let Some(a) = e.rampen.get(&id).map(|r| &r.angabe) else { return out };
            out.push(("Ab", befund::geschoss(b, a.von)));
            let Ok(v) = a.verlauf(&h) else { return out };
            out.push(("Höhe", format!("{} m", zahl(v.hoehe, 2))));
            out.push(("Steigung", format!("{} %", zahl(v.steigung * 100., 2))));
            out.push(("Lauflänge", format!("{} m in {} Läufen", zahl(v.lauflaenge, 2), v.laeufe)));
            out.push(("Podeste", v.podeste.to_string()));
            out.push(("Breite", format!("{} m", zahl(a.breite, 2))));
        }
        Bauteil::Schacht(id) => {
            let Some(a) = e.schaechte.get(&id).map(|s| &s.angabe) else { return out };
            out.push(("Art", a.art().into()));
            out.push(("Von", format!("{} bis {}", befund::geschoss(b, a.von), befund::geschoss(b, a.bis))));
            if let Some(k) = &a.aufzug {
                out.push(("Kabine", format!("{} × {} m", zahl(k.kabine_breite, 2), zahl(k.kabine_tiefe, 2))));
                out.push(("Tür", format!("{} × {} m, {}", zahl(k.tuer_breite, 2), zahl(k.tuer_hoehe, 2), a.seitenname(k.tuerseite))));
                out.push(("Halte", k.halte.len().to_string()));
                if let Some(g) = a.grube(b, &h) {
                    let dick = |was: &str, d: Option<f64>| match d {
                        Some(d) => format!("{was} {} m", zahl(d, 2)),
                        None => format!("{was} offen"),
                    };
                    let mut t = vec![format!("{} m tief", zahl(k.grube, 2)), dick("Sohle", g.dicke)];
                    if g.wand != Some(0.) {
                        t.push(dick("Wände", g.wand));
                    }
                    let flaeche = zahl(crate::platte::flaeche(&g.kontur), 2);
                    t.push(format!("Ausschnitt der Platte {flaeche} m²"));
                    out.push(("Schachtgrube", t.join(", ")));
                }
            }
        }
    }
    if let Some(o) = oeffnung {
        out.push(("Deckenöffnung", format!("{} m²", zahl(o.flaeche(), 2))));
    }
    out
}
