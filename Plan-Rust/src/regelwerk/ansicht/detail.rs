//! Listen und Einzelansichten für Profile und eingefrorene Stände.
use super::super::stand::akteur_name;
use super::*;
use crate::rechnung::Akteur;

fn eintrag(
    ui: &mut Ui,
    aktiv: bool,
    titel: String,
    unten: String,
    stand: (String, Color32),
) -> bool {
    let klick = ui
        .selectable_label(aktiv, bold(titel, 14.))
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked();
    ui.horizontal_wrapped(|ui| {
        ui.add_space(9.);
        ui.label(txt(unten));
        ui.label(txt(stand.0).color(stand.1));
    });
    ui.add_space(6.);
    klick
}

pub(super) fn liste_profile(
    ui: &mut Ui,
    rw: &Regelwerk,
    gezeigt: Option<&RuleProfile>,
) -> Option<(String, String)> {
    let mut wahl = None;
    for p in &rw.profile {
        let offen = p.sperren(&rw.bezug).len();
        let stand = if offen == 0 {
            ("Freigabefähig".to_string(), GUT)
        } else {
            (format!("Gesperrt · {}", gruende(offen)), WARNUNG)
        };
        let gewaehlt = if rw.gewaehlt(p) { "Gewählt · " } else { "" };
        if eintrag(
            ui,
            gezeigt == Some(p),
            p.titel.clone(),
            format!("{gewaehlt}Fassung {}", p.fassung),
            stand,
        ) {
            wahl = Some((p.kennung.clone(), p.fassung.clone()));
        }
    }
    wahl
}

pub(super) fn liste_staende(
    ui: &mut Ui,
    rw: &Regelwerk,
    gezeigt: Option<&Regelstand>,
) -> Option<u32> {
    let mut wahl = None;
    for s in rw.staende.iter().rev() {
        let titel = if leer(&s.bezeichnung) {
            format!("Regelstand {}", s.nummer)
        } else {
            format!("Regelstand {} · {}", s.nummer, s.bezeichnung)
        };
        if eintrag(
            ui,
            gezeigt.is_some_and(|g| g.nummer == s.nummer),
            titel,
            s.datum.clone(),
            zustand(s),
        ) {
            wahl = Some(s.nummer);
        }
    }
    wahl
}

fn zeile(ui: &mut Ui, name: &str, wert: &str) {
    ui.label(txt(name));
    if leer(wert) {
        ui.label(bold("fehlt", 13.).color(WARNUNG));
    } else {
        ui.label(RichText::new(wert).size(14.));
    }
    ui.end_row();
}
/// Angaben mit Trennpunkt verbinden und leere auslassen.
fn verbunden(teile: &[&str]) -> String {
    teile
        .iter()
        .filter(|t| !leer(t))
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
}
fn tabelle(ui: &mut Ui, salt: &str, inhalt: impl FnOnce(&mut Ui)) {
    let breite = (ui.available_width() - 150.).max(220.);
    Grid::new(salt)
        .num_columns(2)
        .spacing(vec2(16., 6.))
        .max_col_width(breite)
        .show(ui, inhalt);
}

fn profilangaben(ui: &mut Ui, p: &RuleProfile) {
    zeile(ui, "Kennung", &p.schluessel());
    if !leer(&p.thema) {
        zeile(ui, "Thema", &p.thema);
    }
    zeile(
        ui,
        "Quelle",
        &verbunden(&[
            &p.quelle.bezeichnung,
            &p.quelle.stelle,
            &p.quelle.fundstelle,
        ]),
    );
    zeile(
        ui,
        "Lizenz",
        &verbunden(&[p.lizenz.status.titel(), &p.lizenz.nachweis]),
    );
    zeile(ui, "Gebiet", &p.gebiet.text());
    let gueltig = if p.gueltig_ab.is_empty() {
        String::new()
    } else if p.gueltig_bis.is_empty() {
        format!("ab {}", p.gueltig_ab)
    } else {
        format!("{} bis {}", p.gueltig_ab, p.gueltig_bis)
    };
    zeile(ui, "Gültigkeit", &gueltig);
    let methode = p
        .pruefmethode
        .as_ref()
        .map(|m| format!("{} · Version {}", m.name, m.version))
        .unwrap_or_default();
    zeile(ui, "Prüfmethode", &methode);
    zeile(
        ui,
        "Verantwortlich",
        &verbunden(&[&p.verantwortlich.name, &p.verantwortlich.rolle]),
    );
    let pruefung = p
        .pruefung
        .as_ref()
        .map(|v| format!("{} · {} · {}", v.datum, v.person, v.faelle))
        .unwrap_or_default();
    zeile(ui, "Prüfung", &pruefung);
    if p.ausnahmen.is_empty() {
        zeile(ui, "Ausnahmen", "keine");
    }
    for (i, a) in p.ausnahmen.iter().enumerate() {
        zeile(
            ui,
            &format!("Ausnahme {}", i + 1),
            &verbunden(&[&a.gegenstand, &a.begruendung, &a.beleg]),
        );
    }
}

pub(super) fn profil_detail(ui: &mut Ui, rw: &Regelwerk, p: &RuleProfile) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(p.titel.as_str(), 18.));
    if p.beispiel {
        ui.label(txt("Synthetisches Beispiel · keine echte Regel").color(WARNUNG));
    }
    ui.add_space(4.);
    sperrliste(ui, &p.sperren(&rw.bezug), false);
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        let gewaehlt = rw.gewaehlt(p);
        let text = if gewaehlt {
            "Abwählen"
        } else if rw.auswahl.contains_key(&p.kennung) {
            "Auf diese Fassung wechseln"
        } else {
            "Für das Projekt wählen"
        };
        if ui.add(knopf(text, false)).clicked() {
            tat = Some(Tat::Sofort(vec![if gewaehlt {
                Vorgang::Abwaehlen {
                    kennung: p.kennung.clone(),
                }
            } else {
                Vorgang::Waehlen {
                    kennung: p.kennung.clone(),
                    fassung: p.fassung.clone(),
                }
            }]));
        }
        if ui.add(knopf("Prüfung vermerken …", false)).clicked() {
            tat = Some(Tat::Formular(formular::pruefen(p)));
        }
        if ui.add(knopf("Profil sichern …", false)).clicked() {
            tat = Some(Tat::Sichern(p.clone()));
        }
        if ui
            .add(knopf("Entfernen", false))
            .on_hover_text("Eingefrorene Kopien bleiben erhalten.")
            .clicked()
        {
            tat = Some(Tat::Sofort(vec![Vorgang::Entfernen {
                kennung: p.kennung.clone(),
                fassung: p.fassung.clone(),
            }]));
        }
    });
    ui.add_space(8.);
    tabelle(ui, "regel-profil", |ui| profilangaben(ui, p));
    let staende = rw.verwendet_in(&p.kennung, &p.fassung);
    if !staende.is_empty() {
        let liste = staende
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        ui.add_space(6.);
        ui.label(txt(format!(
            "Eingefroren in Regelstand {liste}. Diese Kopien bleiben bei einem Profilwechsel gleich."
        )));
    }
    tat
}

pub(super) fn stand_detail(ui: &mut Ui, rw: &Regelwerk, s: &Regelstand) -> Option<Tat> {
    let mut tat = None;
    let offen = s.sperren();
    let aktuell = rw.aktuell().is_some_and(|a| a.nummer == s.nummer);
    let (text, farbe) = zustand(s);
    ui.label(bold(format!("Regelstand {}", s.nummer), 18.));
    ui.label(bold(text, 14.).color(farbe));
    ui.add_space(4.);
    sperrliste(ui, &offen, true);
    if !offen.is_empty() {
        ui.label(txt(
            "Der eingefrorene Stand bleibt, wie er ist. Behebe die Punkte im Profil und friere einen neuen Stand ein.",
        ));
    }
    ui.add_space(8.);
    match &s.freigabe {
        None => {
            let grund = if !offen.is_empty() {
                Some("Gesperrt. Die Gründe stehen oben.")
            } else if !aktuell {
                Some("Überholt. Nur der aktuelle Regelstand kann freigegeben werden.")
            } else {
                None
            };
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(grund.is_none(), knopf("Fachlich freigeben …", true))
                    .clicked()
                {
                    tat = Some(Tat::Formular(formular::freigeben(s)));
                }
                if let Some(g) = grund {
                    ui.label(txt(g).color(WARNUNG));
                }
            });
        }
        Some(f) => {
            let vermerk = verbunden(&[&f.person, &f.rolle, &f.datum, &f.vermerk]);
            ui.label(RichText::new(format!("Freigabe: {vermerk}")).size(14.));
            match &f.widerruf {
                Some(w) => {
                    let grund = verbunden(&[&w.person, &w.datum, &w.grund]);
                    ui.label(
                        RichText::new(format!("Widerruf: {grund}"))
                            .size(14.)
                            .color(RED),
                    );
                }
                None => {
                    if ui.add(knopf("Freigabe widerrufen …", false)).clicked() {
                        tat = Some(Tat::Formular(formular::widerrufen(s)));
                    }
                }
            }
        }
    }
    ui.add_space(8.);
    tabelle(ui, "regel-stand", |ui| {
        zeile(ui, "Eingefroren am", &s.datum);
        let wer = match &s.durch {
            Akteur::Person { .. } => akteur_name(&s.durch).to_string(),
            Akteur::Agent { .. } => format!("Agent {}", akteur_name(&s.durch)),
        };
        zeile(ui, "Durch", &wer);
        zeile(ui, "Projektbezug", &s.bezug.text());
        zeile(ui, "Prüfsumme", s.kennung.get(..16).unwrap_or(&s.kennung));
    });
    if let Some(vor) = rw.stand(s.nummer.saturating_sub(1)) {
        ui.add_space(6.);
        ui.label(txt(format!("Gegenüber Regelstand {}", vor.nummer)));
        for z in unterschiede(&vor.profile, &s.profile) {
            ui.label(txt(z).color(TEAL));
        }
        if vor.bezug != s.bezug {
            ui.label(txt(format!("Projektbezug vorher: {}", vor.bezug.text())).color(TEAL));
        }
    }
    ui.add_space(8.);
    ui.label(bold("Eingefrorene Profile", 15.));
    for p in &s.profile {
        CollapsingHeader::new(bold(format!("{} · {}", p.titel, p.fassung), 14.))
            .id_salt(("regel-kopie", s.nummer, p.kennung.as_str()))
            .show(ui, |ui| {
                tabelle(ui, "regel-kopie-angaben", |ui| profilangaben(ui, p));
            });
    }
    ui.label(txt("Kopien zum Zeitpunkt des Einfrierens").color(SUB));
    tat
}
