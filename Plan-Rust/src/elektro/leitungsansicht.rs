//! ELT-05 · Ansicht „Leitungen“: Längen je Stromkreis, offene Stellen mit
//! Sprung ins Leitungsnetz und die Angaben zur Leitung.
use super::ansicht::{Auswahl, Editor};
use super::eingaben::{sprung, Angabefeld, Folge};
use super::laengen::{Laenge, NETZ_SCHRITT};
use super::leitung::QUERSCHNITT_MAX;
use super::schmal::{self, Stand};
use super::tabellen::{zahl, ZEILEN};
use super::*;
use crate::app::{bold, txt, GUT, INK, RED, SUB, TEAL, WARNUNG};
use eframe::egui::*;

pub(super) fn meter(v: f64) -> String {
    format!("{} m", komma(v, 2))
}

/// Querschnitt aus dem Textfeld, mit Komma oder Punkt.
pub(super) fn querschnitt(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| *v > 0. && *v <= QUERSCHNITT_MAX)
}

fn angabe(ui: &mut Ui, text: Option<String>, quelle: Option<String>) {
    match text {
        Some(t) => {
            let feld = ui.label(txt(t).color(INK));
            if let Some(q) = quelle {
                feld.on_hover_text(q);
            }
        }
        None => {
            ui.label(txt("offen").color(WARNUNG));
        }
    }
}

/// Alle Stromkreise mit Länge, darunter die offenen Stellen.
pub(super) fn leitungen(
    e: &Editor,
    ui: &mut Ui,
    schmal: bool,
    stelle: &mut Option<Ziel>,
) -> Option<Auswahl> {
    let mut wahl = None;
    if e.entwurf.kreise.is_empty() {
        ui.label(bold("Noch keine Stromkreise", 16.));
        ui.label(txt(
            "Übernimm Zentralen und Gruppen aus dem Modell. Die Wege folgen dann dem Leitungsnetz.",
        ));
    } else if schmal {
        wahl = schmal::leitungen(e, ui);
    } else {
        wahl = tabelle(e, ui);
    }
    // Die Tabelle scrollt auch quer. Der Text darunter bricht trotzdem im
    // sichtbaren Bereich um. Ohne Querscrollen reicht der Ausschnitt über die
    // Liste hinaus, dann zählt ihr eigener Platz.
    let breite = if schmal {
        ui.available_width()
    } else {
        ui.clip_rect().width() - 16.
    };
    ui.scope(|ui| {
        ui.set_max_width(breite);
        unter_der_tabelle(e, ui, stelle);
    });
    wahl
}
fn unter_der_tabelle(e: &Editor, ui: &mut Ui, stelle: &mut Option<Ziel>) {
    let wert = |n: &str| e.wegstand.wert(&format!("{NETZ_SCHRITT}.{n}"));
    ui.add_space(8.);
    if let (Some(belegt), Some(frei)) = (wert("belegt"), wert("frei")) {
        ui.label(txt(format!(
            "Leitungsnetz {} · davon belegt {} · ohne vollständigen Weg {}",
            meter(belegt + frei),
            meter(belegt),
            meter(frei)
        )))
        .on_hover_text("Jede Strecke zählt hier einmal, auch wenn mehrere Stromkreise sie nutzen.");
    } else {
        ui.label(txt(
            "Im Leitungsnetz gibt es noch keine Strecken für Elektro.",
        ));
    }
    ui.add_space(8.);
    let befunde = &e.verlegung.befunde;
    ui.label(bold(format!("Offene Stellen · {}", befunde.len()), 14.));
    if befunde.is_empty() {
        ui.label(txt("Alle zugeordneten Verbraucher haben einen durchgehenden Weg.").color(GUT));
    }
    for b in befunde.iter().take(ZEILEN) {
        ui.horizontal(|ui| {
            let knopf = ui
                .add_enabled(!e.pending() && b.ziel.is_some(), Button::new("Zeigen"))
                .on_disabled_hover_text(if b.ziel.is_some() {
                    "Zuerst die Vorschau übernehmen oder verwerfen."
                } else {
                    "Kein Ort im Modell."
                });
            if knopf.clicked() {
                *stelle = b.ziel;
            }
            ui.vertical(|ui| {
                ui.label(txt(&b.text).color(if b.kreis.is_some() { RED } else { WARNUNG }));
                ui.label(txt(&b.ort));
            });
        });
    }
    if befunde.len() > ZEILEN {
        ui.label(txt(format!(
            "{} weitere offene Stellen. Behebe zuerst die gezeigten.",
            befunde.len() - ZEILEN
        )));
    }
}

/// Stand der Länge mit den offenen Punkten als Erklärung.
pub(super) fn laengenstand(l: Option<&Laenge>) -> Stand {
    match l {
        Some(l) if l.geklaert() => Stand::neu("vollständig", GUT),
        Some(l) if l.verbraucher + l.ohne_weg == 0 => Stand::neu("ohne Verbraucher", WARNUNG),
        Some(l) => Stand {
            hinweis: l.warnungen.join("\n"),
            ..Stand::neu(
                format!("ungeklärt · {}", l.ohne_weg + l.ohne_angabe),
                WARNUNG,
            )
        },
        None => Stand::neu("Rechnung prüfen", RED),
    }
}

fn tabelle(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    let mut wahl = None;
    Grid::new("elektro.leitungen")
        .striped(true)
        .min_col_width(30.)
        .spacing(vec2(12., 8.))
        .show(ui, |ui| {
            for t in [
                "Stromkreis",
                "Länge",
                "Steigstrecke",
                "Längster Weg",
                "Leitungstyp",
                "Querschnitt",
                "Verlegeart",
                "Stand",
            ] {
                ui.label(bold(t, 13.));
            }
            ui.end_row();
            for (&nr, k) in &e.entwurf.kreise {
                let a = Auswahl::Kreis(nr);
                if ui
                    .selectable_label(
                        e.auswahl == a,
                        txt(format!("{}  {}", kreisname(nr), k.name)).color(INK),
                    )
                    .clicked()
                {
                    wahl = Some(a);
                }
                let laenge = Laenge::lies(&e.wegstand, nr);
                for (breite, wert) in [
                    (70., laenge.as_ref().map(|l| l.gesamt)),
                    (82., laenge.as_ref().map(|l| l.steigstrecke)),
                    (88., laenge.as_ref().map(|l| l.laengster_weg)),
                ] {
                    match wert {
                        Some(v) => zahl(ui, breite, meter(v), INK),
                        None => zahl(ui, breite, "prüfen".into(), RED),
                    }
                }
                let l = &k.leitung;
                angabe(
                    ui,
                    l.typ.as_ref().map(|a| a.text.clone()),
                    l.typ.as_ref().map(Angabe::herkunft),
                );
                angabe(
                    ui,
                    l.querschnitt.as_ref().map(flaeche),
                    l.querschnitt.as_ref().map(Beleg::text),
                );
                angabe(
                    ui,
                    l.verlegeart.as_ref().map(|a| a.text.clone()),
                    l.verlegeart.as_ref().map(Angabe::herkunft),
                );
                laengenstand(laenge.as_ref()).zeige(ui);
                ui.end_row();
            }
        });
    wahl
}

fn flaeche(b: &Beleg) -> String {
    // Alle eingegebenen Stellen zeigen, nichts runden.
    format!("{} mm²", b.wert.to_string().replace('.', ","))
}

/// Eingabe mit eigener Quelle. `Some(true)` setzt sie, `Some(false)` nimmt
/// sie zurück.
fn eingabe(
    ui: &mut Ui,
    titel: &str,
    hinweis: &str,
    f: &mut Angabefeld,
    gesetzt: bool,
    gueltig: bool,
) -> Option<bool> {
    let mut out = None;
    ui.push_id(titel, |ui| {
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(txt(titel).color(INK));
            if !gesetzt {
                ui.label(txt("offen").color(WARNUNG));
            }
        });
        ui.add(
            TextEdit::singleline(&mut f.text)
                .char_limit(96)
                .desired_width(292.)
                .hint_text(hinweis),
        );
        super::eingaben::quellenfelder(ui, &mut f.quelle, &mut f.stand);
        ui.horizontal(|ui| {
            let vollstaendig = gueltig && text_ok(&f.quelle, 120) && text_ok(&f.stand, 40);
            if ui
                .add_enabled(vollstaendig, Button::new(format!("{titel} ansetzen")))
                .on_disabled_hover_text("Wert, Quelle und Stand angeben.")
                .clicked()
            {
                out = Some(true);
            }
            if gesetzt && ui.button("Zurücknehmen").clicked() {
                out = Some(false);
            }
        });
    });
    out
}
pub(super) fn als_angabe(f: &Angabefeld) -> Angabe {
    Angabe {
        text: f.text.trim().into(),
        quelle: f.quelle.trim().into(),
        stand: f.stand.trim().into(),
    }
}

/// Eigenschaften eines Stromkreises in der Ansicht „Leitungen“.
pub(super) fn kreis(e: &mut Editor, ui: &mut Ui, nr: u16) -> Folge {
    let mut folge = Folge::default();
    let Some(k) = e.entwurf.kreise.get(&nr).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    ui.label(bold(format!("{} · {}", kreisname(nr), k.name), 16.));
    laenge(ui, Laenge::lies(&e.wegstand, nr).as_ref());
    let pending = e.pending();
    for (i, b) in e
        .verlegung
        .befunde
        .iter()
        .filter(|b| b.kreis == Some(nr))
        .take(20)
        .enumerate()
    {
        ui.push_id(("stelle", i), |ui| {
            ui.label(txt(&b.text).color(RED));
            ui.label(txt(&b.ort));
            if let Some(ziel) = b.ziel {
                sprung(ui, pending, ziel, &mut folge);
            }
        });
    }
    ui.separator();
    ui.label(bold("Angaben zur Leitung", 14.));
    ui.label(txt(
        "Werte aus deiner Planung. Das Programm prüft sie nicht auf Last, Spannungsfall oder Verlegebedingungen.",
    ));
    let l = &k.leitung;
    let [typ, flaeche, art] = &mut e.felder.leitung;
    let gueltig = text_ok(&typ.text, 96);
    if let Some(setzen) = eingabe(
        ui,
        "Leitungstyp",
        "Bezeichnung mit Aderzahl",
        typ,
        l.typ.is_some(),
        gueltig,
    ) {
        folge.vorgaenge.push(Vorgang::LeitungstypSetzen {
            kreis: nr,
            angabe: setzen.then(|| als_angabe(typ)),
        });
    }
    let wert = querschnitt(&flaeche.text);
    if let Some(setzen) = eingabe(
        ui,
        "Querschnitt",
        "Leiterquerschnitt in mm²",
        flaeche,
        l.querschnitt.is_some(),
        wert.is_some(),
    ) {
        folge.vorgaenge.push(Vorgang::QuerschnittSetzen {
            kreis: nr,
            beleg: wert.filter(|_| setzen).map(|wert| Beleg {
                wert,
                quelle: flaeche.quelle.trim().into(),
                stand: flaeche.stand.trim().into(),
            }),
        });
    }
    let gueltig = text_ok(&art.text, 96);
    if let Some(setzen) = eingabe(
        ui,
        "Verlegeart",
        "Bezeichnung aus deiner Planung",
        art,
        l.verlegeart.is_some(),
        gueltig,
    ) {
        folge.vorgaenge.push(Vorgang::VerlegeartSetzen {
            kreis: nr,
            angabe: setzen.then(|| als_angabe(art)),
        });
    }
    folge
}

fn laenge(ui: &mut Ui, l: Option<&Laenge>) {
    let Some(l) = l else {
        ui.label(txt("Kein gültiges Ergebnis.").color(RED));
        return;
    };
    ui.horizontal(|ui| {
        ui.label(bold(format!("Länge {}", meter(l.gesamt)), 15.).color(TEAL));
        ui.label(if l.geklaert() {
            txt("vollständig").color(GUT)
        } else {
            txt("ungeklärt").color(WARNUNG)
        });
    });
    Grid::new("elektro.laenge")
        .spacing(vec2(16., 5.))
        .show(ui, |ui| {
            for (t, v) in [
                ("Im Geschoss", meter(l.im_geschoss)),
                ("Steigstrecken", meter(l.steigstrecke)),
                ("Längster Weg", meter(l.laengster_weg)),
                ("Verbraucher am Weg", l.verbraucher.to_string()),
            ] {
                ui.label(txt(t).color(SUB));
                ui.label(txt(v).color(INK));
                ui.end_row();
            }
        });
    for w in &l.warnungen {
        ui.label(txt(w).color(WARNUNG));
    }
    ui.label(txt(format!("Eingabestand {}", l.eingaben)))
        .on_hover_text("Prüfsumme aller Eingaben dieses Rechenschritts");
}
