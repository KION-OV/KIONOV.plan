//! Kopfzeile und Spalte: Ortungen, offene Punkte und alle Teile.
use super::super::pruefung::{deckung, gefaelle};
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::bestand::ansicht::heute;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Leitungen & Hausanschlüsse"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            let hilfe = "Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)";
            if u.zurueck && ui.add(knopf("Rückgängig", false)).on_hover_text(hilfe).clicked() {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    let Some(b) = &e.bild else { return tat };
    ui.horizontal_wrapped(|ui| {
        let l = &u.book.aussenleitungen;
        for (name, n) in [("Leitungen", l.leitungen.len()), ("Schächte", l.schaechte.len())] {
            ui.label(bold(format!("{name} {n}"), 13.));
            ui.separator();
        }
        match b.ergebnis.bedarf.len() {
            0 => {}
            1 => {
                ui.label(bold("1 Ortung nötig", 13.).color(WARNUNG));
                ui.separator();
            }
            n => {
                ui.label(bold(format!("{n} Ortungen nötig"), 13.).color(WARNUNG));
                ui.separator();
            }
        }
        match b.ergebnis.offen() {
            0 if l.leer() => {}
            0 => {
                ui.label(bold("Keine offenen Punkte", 13.).color(GUT));
            }
            1 => {
                ui.label(bold("1 offener Punkt", 13.).color(RED));
            }
            n => {
                ui.label(bold(format!("{n} offene Punkte"), 13.).color(RED));
            }
        }
    });
    tat
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}
fn stelle(p: Pt) -> String {
    format!("{} | {}", zahl(p.x, 2), zahl(p.y, 2))
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let (l, r) = (&u.book.aussenleitungen, &bild.ergebnis);
    let mut tat = None;
    let leer = l.leer();
    if leer {
        ui.label(
            txt("Vorhandene Leitungen aus den Unterlagen der Betreiber eintragen, geplante Anschlüsse bis zur Straße weiterführen.")
                .size(14.),
        );
    }
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("Vorhandene Leitung …", leer)).clicked() {
            tat = Some(Tat::Formular(Box::new(Formular::leitung_neu(Zustand::Bestand))));
        }
        if ui.add(knopf("Neue Leitung …", false)).clicked() {
            tat = Some(Tat::Formular(Box::new(Formular::leitung_neu(Zustand::Geplant))));
        }
        if ui.add(knopf("Schacht …", false)).clicked() {
            tat = Some(Tat::Formular(Box::new(Formular::schacht_neu())));
        }
    });
    if let Some(grund) = r.ohne_gelaende.as_ref().filter(|_| !leer) {
        ui.label(txt(format!("Ohne Gelände keine Überdeckung. {grund}")).size(13.).color(WARNUNG));
    }

    if !l.ortungen.is_empty() {
        abschnitt(ui, "Angeforderte Ortungen");
        for (nr, o) in &l.ortungen {
            ui.push_id(("ortung", nr), |ui| {
                let teil = Teil::Leitung(o.leitung);
                ui.label(bold(format!("Ortung {nr} · {} · {}", teil.kennung(), stelle(o.ort)), 13.));
                ui.label(txt(format!("{} · angefordert am {}", o.grund, o.angefordert)).color(SUB));
                ui.horizontal_wrapped(|ui| {
                    if ui.add(knopf("Messung eintragen …", true)).clicked() {
                        tat = Some(Tat::Formular(Box::new(Formular::messung(o.leitung, Some(o.ort)))));
                    }
                    if ui.button("Streichen").clicked() {
                        tat = Some(Tat::Vorgang(Vorgang::OrtungStreichen { nummer: *nr }));
                    }
                });
            });
            ui.add_space(4.);
        }
    }
    let frei = r.bedarf.iter().filter(|b| {
        !l.ortungen.values().any(|o| o.leitung == b.leitung && o.ort.dist(b.ort) < 0.5)
    });
    for (i, b) in frei.enumerate() {
        if i == 0 {
            abschnitt(ui, "Hier orten lassen");
            ui.label(txt("An diesen Stellen entscheidet die Tiefe über das Ergebnis. Bis zur Messung rechnet PLAN dort nichts.").color(SUB));
        }
        ui.push_id(("bedarf", i), |ui| {
            let teil = Teil::Leitung(b.leitung);
            ui.label(bold(format!("{} · Station {} m", teil.kennung(), zahl(b.station, 2)), 13.));
            ui.label(txt(format!("{} · {}", stelle(b.ort), b.grund)).color(SUB));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ortung anfordern").clicked() {
                    tat = Some(Tat::Vorgang(Vorgang::OrtungAnfordern {
                        teil,
                        ort: b.ort,
                        grund: b.grund.clone(),
                        datum: heute(),
                    }));
                }
                if ui.button("Messung eintragen …").clicked() {
                    tat = Some(Tat::Formular(Box::new(Formular::messung(b.leitung, Some(b.ort)))));
                }
            });
        });
        ui.add_space(4.);
    }

    if r.offen() > 0 {
        abschnitt(ui, "Offene Punkte");
        for b in r.befunde.iter().filter(|b| b.urteil != Urteil::Gut) {
            befund(ui, b);
        }
    }
    if !leer {
        abschnitt(ui, "Leitungen und Schächte");
    }
    for t in l.liste() {
        let gewaehlt = e.wahl == Some(t);
        ui.push_id(("teil", t), |ui| {
            if ui.add(SelectableLabel::new(gewaehlt, bold(l.titel(t), 14.))).clicked() {
                tat = Some(Tat::Waehlen((!gewaehlt).then_some(t)));
            }
            for (name, wert) in werte(l, r, t) {
                ui.label(txt(format!("{name}: {wert}")).color(SUB));
            }
            if gewaehlt {
                for b in r.zu(t).filter(|b| b.urteil == Urteil::Gut) {
                    ui.label(txt(b.text.as_str()).color(GUT));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    tat = Formular::vorhanden(l, t).map(|f| Tat::Formular(Box::new(f)));
                }
                if let Teil::Leitung(i) = t {
                    if l.leitungen[&i].vorhanden() && ui.button("Messung …").clicked() {
                        tat = Some(Tat::Formular(Box::new(Formular::messung(i, None))));
                    }
                }
                if ui.button("Entfernen …").clicked() {
                    let titel = format!("{} entfernen", l.titel(t));
                    tat = Some(Tat::Formular(Box::new(Formular::bestaetigen(titel, "Entfernen", Vorgang::Entfernen { teil: t }))));
                }
            });
        });
        ui.add_space(6.);
    }
    if !leer {
        ui.add_space(6.);
        ui.label(txt("Geprüft werden Geometrie und die eingetragenen Vorgaben. Das ersetzt weder Leitungsauskunft noch Suchschachtung.").color(SUB));
    }
    tat
}

pub(super) fn befund(ui: &mut Ui, b: &Befund) {
    let (wort, farbe) = match b.urteil {
        Urteil::Abweichung => ("Abweichung", RED),
        Urteil::Offen => ("Offen", WARNUNG),
        Urteil::Gut => ("Erfüllt", GUT),
    };
    ui.label(bold(format!("{} · {wort}", b.teil.kennung()), 13.).color(farbe));
    ui.label(txt(b.text.as_str()).size(13.).color(INK));
    if !b.hilfe.is_empty() {
        ui.label(txt(b.hilfe.as_str()).color(SUB));
    }
    ui.add_space(4.);
}

/// Kennwerte eines Teils als Text, auch für den KI-Agenten.
pub(in crate::aussenleitungen) fn werte(l: &Aussenleitungen, r: &Ergebnis, t: Teil) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    match t {
        Teil::Leitung(i) => {
            let (Some(d), Some(lauf)) = (l.leitungen.get(&i), r.lauf(i)) else { return out };
            out.push(("Art", format!("{}, {}", d.sparte.titel(), d.zustand.titel())));
            if !d.betreiber.is_empty() {
                out.push(("Betreiber", d.betreiber.clone()));
            }
            out.push(("Lage", d.lage.kurz()));
            let dm = |v: Option<f64>| v.map_or("unbekannt".into(), |v| format!("{} mm", zahl(v * 1000., 0)));
            out.push(("Durchmesser außen", dm(d.aussen)));
            let (lang, ganz) = lauf.rohrlaenge();
            let zusatz = if ganz { "" } else { " im Grundriss" };
            out.push(("Länge", format!("{} m{zusatz}", zahl(lang, 2))));
            let g: Vec<f64> = gefaelle(lauf).into_iter().filter_map(|x| x.1).collect();
            if let (true, Some(min), Some(max)) = (
                d.sparte.freispiegel(),
                g.iter().copied().min_by(f64::total_cmp),
                g.iter().copied().max_by(f64::total_cmp),
            ) {
                let text = if max - min < 0.005 {
                    format!("{} %", zahl(min, 2))
                } else {
                    format!("{} bis {} %", zahl(min, 2), zahl(max, 2))
                };
                out.push(("Gefälle", text));
            }
            let boden = r.profile.get(&i).map(|p| if d.vorhanden() { &p.bestand } else { &p.planung });
            let text = match boden.and_then(|b| deckung(lauf, b)) {
                Some([s, v]) => format!("{} m bei Station {} m", zahl(v, 2), zahl(s, 2)),
                None => "offen".into(),
            };
            out.push(("Kleinste Überdeckung", text));
        }
        Teil::Schacht(i) => {
            let Some(s) = l.schaechte.get(&i) else { return out };
            out.push(("Art", format!("{}, {}", s.sparte.titel(), s.zustand.titel())));
            if !s.betreiber.is_empty() {
                out.push(("Betreiber", s.betreiber.clone()));
            }
            out.push(("Lage", s.lage.kurz()));
            let z = |k: &Option<Kote>| k.as_ref().map_or("unbekannt".into(), |k| format!("{} m", zahl(k.z, 2)));
            out.push(("Deckel", z(&s.deckel)));
            out.push(("Sohle", z(&s.sohle)));
            if let Some(t) = s.tiefe() {
                out.push(("Tiefe", format!("{} m", zahl(t, 2))));
            }
        }
    }
    out
}
